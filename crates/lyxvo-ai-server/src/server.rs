// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The TCP server.

use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use lyxvo_ai_http::{Limits, StatusCode};
use lyxvo_ai_runtime::Runtime;

use crate::app::{App, AppInner};
use crate::conn::{self, Shared};

/// Server settings. The defaults are safe for production behind a
/// reverse proxy such as Nginx.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Most connections served at once. Extra connections receive
    /// `503 Service Unavailable` and are closed. Default: 1024.
    pub max_connections: usize,
    /// Time allowed to receive a complete request head once it starts.
    /// Protects against slow clients. Default: 10 seconds.
    pub header_timeout: Duration,
    /// Time an idle keep-alive connection waits for the next request.
    /// Default: 5 seconds.
    pub keep_alive_timeout: Duration,
    /// Time allowed to receive a request body. Default: 30 seconds.
    pub body_timeout: Duration,
    /// Largest request body, in bytes. Larger bodies get
    /// `413 Content Too Large`. Default: 2 MiB.
    pub max_body_bytes: u64,
    /// Size limits for the request head.
    pub limits: Limits,
    /// Sends `Server: Lyxvo.ai` with every response. Default: on.
    pub server_header: bool,
    /// Peers allowed to set `X-Forwarded-For` and `X-Forwarded-Proto`.
    /// Default: `127.0.0.1` and `::1`, where Nginx usually runs.
    pub trusted_proxies: Vec<IpAddr>,
    /// Threads that run handlers. Default: one per CPU.
    pub worker_threads: Option<usize>,
    /// Time to wait for open connections when shutting down.
    /// Default: 5 seconds.
    pub shutdown_grace: Duration,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            max_connections: 1024,
            header_timeout: Duration::from_secs(10),
            keep_alive_timeout: Duration::from_secs(5),
            body_timeout: Duration::from_secs(30),
            max_body_bytes: 2 * 1024 * 1024,
            limits: Limits::default(),
            server_header: true,
            trusted_proxies: vec![
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                IpAddr::V6(Ipv6Addr::LOCALHOST),
            ],
            worker_threads: None,
            shutdown_grace: Duration::from_secs(5),
        }
    }
}

/// A server bound to a port, ready to run.
pub struct Server {
    listener: TcpListener,
    app: Arc<AppInner>,
    config: ServerConfig,
}

impl Server {
    /// Binds `address` for `app`.
    pub fn bind(address: impl ToSocketAddrs, app: App) -> io::Result<Server> {
        Ok(Server {
            listener: TcpListener::bind(address)?,
            app: app.into_inner(),
            config: ServerConfig::default(),
        })
    }

    /// Replaces the settings.
    pub fn config(mut self, config: ServerConfig) -> Self {
        self.config = config;
        self
    }

    /// The bound address, useful after binding port `0`.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Serves requests on the current thread until the process stops.
    pub fn run(self) -> io::Result<()> {
        let stop = Arc::new(AtomicBool::new(false));
        self.accept_loop(stop)
    }

    /// Serves requests on a background thread and returns a handle to
    /// stop it.
    pub fn start(self) -> io::Result<ServerHandle> {
        let address = self.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let loop_stop = stop.clone();
        let thread = thread::Builder::new()
            .name("lyxvo-ai-accept".to_owned())
            .spawn(move || self.accept_loop(loop_stop))?;
        Ok(ServerHandle {
            address,
            stop,
            thread: Some(thread),
        })
    }

    fn accept_loop(self, stop: Arc<AtomicBool>) -> io::Result<()> {
        let mut builder = lyxvo_ai_runtime::Builder::new();
        if let Some(workers) = self.config.worker_threads {
            builder.worker_threads(workers);
        }
        let runtime: Runtime = builder.build()?;
        let shared = Arc::new(Shared {
            app: self.app,
            runtime: runtime.handle().clone(),
            config: self.config,
            stop: stop.clone(),
            active: AtomicUsize::new(0),
        });

        for stream in self.listener.incoming() {
            if stop.load(Ordering::Acquire) {
                break;
            }
            let stream = match stream {
                Ok(stream) => stream,
                // Errors such as too many open files: keep accepting.
                Err(_) => {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                }
            };
            Self::dispatch(&shared, stream);
        }

        let deadline = Instant::now() + shared.config.shutdown_grace;
        while shared.active.load(Ordering::Acquire) > 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        drop(runtime);
        Ok(())
    }

    fn dispatch(shared: &Arc<Shared>, stream: TcpStream) {
        let peer = stream.peer_addr().ok();
        let active = shared.active.fetch_add(1, Ordering::AcqRel) + 1;
        if active > shared.config.max_connections {
            shared.active.fetch_sub(1, Ordering::AcqRel);
            conn::reject(stream, StatusCode::SERVICE_UNAVAILABLE, shared);
            return;
        }
        let connection_shared = shared.clone();
        let spawned = thread::Builder::new()
            .name("lyxvo-ai-conn".to_owned())
            .spawn(move || {
                conn::serve(stream, peer, &connection_shared);
                connection_shared.active.fetch_sub(1, Ordering::AcqRel);
            });
        if spawned.is_err() {
            shared.active.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server")
            .field("address", &self.listener.local_addr().ok())
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// Controls a server started with [`Server::start`].
pub struct ServerHandle {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<io::Result<()>>>,
}

impl ServerHandle {
    /// The address the server listens on.
    pub fn local_addr(&self) -> SocketAddr {
        self.address
    }

    /// Stops accepting connections, lets open requests finish within the
    /// grace period, and waits for the server to stop.
    pub fn shutdown(mut self) -> io::Result<()> {
        self.stop_and_join()
    }

    fn stop_and_join(&mut self) -> io::Result<()> {
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        self.stop.store(true, Ordering::Release);
        // Wake the accept loop with a connection of our own.
        let mut wake = self.address;
        if wake.ip().is_unspecified() {
            wake.set_ip(match wake.ip() {
                IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
                IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::LOCALHOST),
            });
        }
        let _ = TcpStream::connect_timeout(&wake, Duration::from_secs(1));
        thread
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("[Lyxvo.ai] server thread panicked")))
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        let _ = self.stop_and_join();
    }
}

impl fmt::Debug for ServerHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerHandle")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}
