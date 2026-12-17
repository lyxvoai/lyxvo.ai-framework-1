// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Serving one connection.

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use lyxvo_ai_http::{
    ChunkedDecoder, Framing, HeaderName, HeaderValue, Method, Parsed, RequestHead, ResponseHead,
    StatusCode, Version, http_date, parse_request_head, write_response_head,
};
use lyxvo_ai_runtime::Handle;

use crate::app::AppInner;
use crate::error_page::error_page;
use crate::proxy::client_info;
use crate::request::Request;
use crate::response::Response;
use crate::server::ServerConfig;

/// State shared by all connections of a server.
pub(crate) struct Shared {
    pub(crate) app: Arc<AppInner>,
    pub(crate) runtime: Handle,
    pub(crate) config: ServerConfig,
    pub(crate) stop: Arc<AtomicBool>,
    pub(crate) active: AtomicUsize,
}

const SERVER_NAME: HeaderValue = HeaderValue::from_static("Lyxvo.ai");

/// Why reading a request stopped.
enum ReadError {
    /// The client closed the connection or stayed idle: close quietly.
    Closed,
    /// The client sent something wrong or too slowly: answer, then close.
    Respond(StatusCode),
}

impl From<io::Error> for ReadError {
    fn from(_: io::Error) -> Self {
        ReadError::Closed
    }
}

/// Reads into `buf` until the deadline. Returns the number of bytes read;
/// `Ok(0)` means the client closed the connection.
fn read_some(stream: &mut TcpStream, buf: &mut Vec<u8>, deadline: Instant) -> io::Result<usize> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    stream.set_read_timeout(Some(remaining))?;
    let mut chunk = [0u8; 16 * 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(count) => {
                buf.extend_from_slice(&chunk[..count]);
                return Ok(count);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock) => {
                return Err(io::ErrorKind::TimedOut.into());
            }
            Err(error) => return Err(error),
        }
    }
}

fn is_timeout(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}

fn read_head(
    stream: &mut TcpStream,
    buf: &mut Vec<u8>,
    config: &ServerConfig,
    first: bool,
) -> Result<(RequestHead, usize), ReadError> {
    // Wait for the first byte with the idle timeout, then give the client
    // the header timeout to finish the head.
    if buf.is_empty() {
        let idle = if first {
            config.header_timeout
        } else {
            config.keep_alive_timeout
        };
        match read_some(stream, buf, Instant::now() + idle) {
            Ok(0) => return Err(ReadError::Closed),
            Ok(_) => {}
            Err(error) if is_timeout(&error) && first => {
                return Err(ReadError::Respond(StatusCode::REQUEST_TIMEOUT));
            }
            Err(_) => return Err(ReadError::Closed),
        }
    }
    let deadline = Instant::now() + config.header_timeout;
    loop {
        match parse_request_head(buf, &config.limits) {
            Ok(Parsed::Complete { value, consumed }) => return Ok((value, consumed)),
            Ok(Parsed::Partial) => {}
            Err(error) => return Err(ReadError::Respond(error.status())),
        }
        match read_some(stream, buf, deadline) {
            Ok(0) => return Err(ReadError::Closed),
            Ok(_) => {}
            Err(error) if is_timeout(&error) => {
                return Err(ReadError::Respond(StatusCode::REQUEST_TIMEOUT));
            }
            Err(_) => return Err(ReadError::Closed),
        }
    }
}

fn read_body(
    stream: &mut TcpStream,
    buf: &mut Vec<u8>,
    framing: Framing,
    config: &ServerConfig,
) -> Result<Vec<u8>, ReadError> {
    let deadline = Instant::now() + config.body_timeout;
    let more = |stream: &mut TcpStream, buf: &mut Vec<u8>| match read_some(stream, buf, deadline) {
        Ok(0) => Err(ReadError::Closed),
        Ok(_) => Ok(()),
        Err(error) if is_timeout(&error) => Err(ReadError::Respond(StatusCode::REQUEST_TIMEOUT)),
        Err(_) => Err(ReadError::Closed),
    };

    match framing {
        Framing::Empty | Framing::CloseDelimited => Ok(Vec::new()),
        Framing::Length(length) => {
            if length > config.max_body_bytes {
                return Err(ReadError::Respond(StatusCode::CONTENT_TOO_LARGE));
            }
            let length = length as usize;
            while buf.len() < length {
                more(stream, buf)?;
            }
            Ok(buf.drain(..length).collect())
        }
        Framing::Chunked => {
            let mut decoder = ChunkedDecoder::with_limit(config.max_body_bytes);
            let mut body = Vec::new();
            loop {
                let used = decoder
                    .decode(buf, &mut body)
                    .map_err(|error| ReadError::Respond(error.status()))?;
                buf.drain(..used);
                if decoder.is_done() {
                    return Ok(body);
                }
                more(stream, buf)?;
            }
        }
    }
}

/// Serializes a response. `head_only` drops the body of `HEAD` responses
/// while keeping their `Content-Length`.
fn encode_response(
    response: Response,
    version: Version,
    keep_alive: bool,
    head_only: bool,
    config: &ServerConfig,
) -> Vec<u8> {
    let (status, mut headers, body) = response.into_parts();
    for name in ["content-length", "transfer-encoding", "connection"] {
        headers.remove(name);
    }
    let bodiless = status.is_informational()
        || status == StatusCode::NO_CONTENT
        || status == StatusCode::NOT_MODIFIED;
    if !bodiless {
        headers.insert(HeaderName::CONTENT_LENGTH, HeaderValue::from(body.len()));
    }
    if !headers.contains("date") {
        if let Ok(date) = HeaderValue::from_str_value(&http_date(SystemTime::now())) {
            headers.insert(HeaderName::DATE, date);
        }
    }
    if config.server_header && !headers.contains("server") {
        headers.insert(HeaderName::SERVER, SERVER_NAME);
    }
    if !keep_alive {
        headers.insert(HeaderName::CONNECTION, HeaderValue::from_static("close"));
    } else if version == Version::Http10 {
        headers.insert(
            HeaderName::CONNECTION,
            HeaderValue::from_static("keep-alive"),
        );
    }

    let mut head = ResponseHead::new(status);
    head.headers = headers;
    let mut out = Vec::with_capacity(256 + body.len());
    write_response_head(&head, &mut out);
    if !head_only && !bodiless {
        out.extend_from_slice(&body);
    }
    out
}

/// Answers with an error page and closes the connection.
fn send_error(stream: &mut TcpStream, status: StatusCode, config: &ServerConfig) {
    let bytes = encode_response(error_page(status), Version::Http11, false, false, config);
    let _ = stream.write_all(&bytes);
    let _ = stream.flush();
    // Let the client read the answer before the connection resets.
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut sink = [0u8; 1024];
    while matches!(stream.read(&mut sink), Ok(count) if count > 0) {}
}

/// Answers a connection that cannot be served, then closes it.
pub(crate) fn reject(mut stream: TcpStream, status: StatusCode, shared: &Shared) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
    send_error(&mut stream, status, &shared.config);
}

/// Serves requests on one connection until it closes.
pub(crate) fn serve(mut stream: TcpStream, peer: Option<SocketAddr>, shared: &Shared) {
    let config = &shared.config;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(config.body_timeout));
    let mut buf = Vec::with_capacity(8 * 1024);
    let mut first = true;

    loop {
        if shared.stop.load(Ordering::Acquire) && buf.is_empty() {
            return;
        }
        let (head, consumed) = match read_head(&mut stream, &mut buf, config, first) {
            Ok(result) => result,
            Err(ReadError::Closed) => return,
            Err(ReadError::Respond(status)) => return send_error(&mut stream, status, config),
        };
        buf.drain(..consumed);
        first = false;

        // parse_request_head has already checked the framing.
        let framing = head.framing().unwrap_or(Framing::Empty);
        if head.expects_continue() && framing != Framing::Empty {
            if matches!(framing, Framing::Length(length) if length > config.max_body_bytes) {
                return send_error(&mut stream, StatusCode::CONTENT_TOO_LARGE, config);
            }
            if stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").is_err() {
                return;
            }
        }
        let body = match read_body(&mut stream, &mut buf, framing, config) {
            Ok(body) => body,
            Err(ReadError::Closed) => return,
            Err(ReadError::Respond(status)) => return send_error(&mut stream, status, config),
        };

        let wants_keep_alive = head.keep_alive();
        let version = head.version;
        let head_only = head.method == Method::Head;
        let client = client_info(
            peer.map(|address| address.ip()),
            &head.headers,
            &config.trusted_proxies,
        );
        let request = Request::new(
            head,
            body,
            shared.app.state.clone(),
            peer,
            client.ip,
            client.secure,
        );

        let task = shared.runtime.spawn(shared.app.handle(request));
        let response = match lyxvo_ai_runtime::block_on(task) {
            Ok(response) => response,
            Err(_) => error_page(StatusCode::INTERNAL_SERVER_ERROR),
        };

        // Checked after the handler: a shutdown may have started meanwhile.
        let keep_alive = wants_keep_alive && !shared.stop.load(Ordering::Acquire);
        let bytes = encode_response(response, version, keep_alive, head_only, config);
        if stream.write_all(&bytes).is_err() || stream.flush().is_err() {
            return;
        }
        if !keep_alive {
            let _ = stream.shutdown(Shutdown::Write);
            return;
        }
    }
}
