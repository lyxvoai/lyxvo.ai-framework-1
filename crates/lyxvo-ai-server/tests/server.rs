// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests over real TCP connections.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use lyxvo_ai_http::{
    ChunkedDecoder, Framing, Limits, Method, Parsed, ResponseHead, StatusCode, parse_response_head,
};
use lyxvo_ai_server::{App, Request, Response, Server, ServerConfig, ServerHandle};

fn app() -> App {
    App::new()
        .get("/", |_req: Request| async { "Lyxvo.ai" })
        .post("/echo", |req: Request| async move { req.body().to_vec() })
        .get("/ip", |req: Request| async move {
            format!("{:?} {}", req.client_ip(), req.is_secure())
        })
        .get("/panic", |_req: Request| async {
            if true {
                panic!("handler failure");
            }
            "unreachable"
        })
        .get("/slow", |_req: Request| async {
            lyxvo_ai_runtime::sleep(Duration::from_millis(300)).await;
            "slow done"
        })
}

fn start(config: ServerConfig) -> ServerHandle {
    Server::bind("127.0.0.1:0", app())
        .unwrap()
        .config(config)
        .start()
        .unwrap()
}

fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
}

/// Reads one response; returns its head and body. `buf` keeps extra bytes.
fn read_response(
    stream: &mut TcpStream,
    buf: &mut Vec<u8>,
    method: &Method,
) -> (ResponseHead, Vec<u8>) {
    let mut chunk = [0u8; 4096];
    let (head, consumed) = loop {
        if let Parsed::Complete { value, consumed } =
            parse_response_head(buf, &Limits::default()).unwrap()
        {
            break (value, consumed);
        }
        let count = stream.read(&mut chunk).unwrap();
        assert!(count > 0, "connection closed before the head");
        buf.extend_from_slice(&chunk[..count]);
    };
    buf.drain(..consumed);
    let body = match head.framing(method).unwrap() {
        Framing::Empty => Vec::new(),
        Framing::Length(length) => {
            while buf.len() < length as usize {
                let count = stream.read(&mut chunk).unwrap();
                assert!(count > 0, "connection closed in the body");
                buf.extend_from_slice(&chunk[..count]);
            }
            buf.drain(..length as usize).collect()
        }
        Framing::Chunked => {
            let mut decoder = ChunkedDecoder::new();
            let mut body = Vec::new();
            loop {
                let used = decoder.decode(buf, &mut body).unwrap();
                buf.drain(..used);
                if decoder.is_done() {
                    break body;
                }
                let count = stream.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..count]);
            }
        }
        Framing::CloseDelimited => {
            stream.read_to_end(buf).unwrap();
            std::mem::take(buf)
        }
    };
    (head, body)
}

fn exchange(address: SocketAddr, raw: &[u8]) -> (ResponseHead, Vec<u8>) {
    let mut stream = connect(address);
    stream.write_all(raw).unwrap();
    let method = if raw.starts_with(b"HEAD") {
        Method::Head
    } else {
        Method::Get
    };
    read_response(&mut stream, &mut Vec::new(), &method)
}

fn closed(stream: &mut TcpStream, buf: &[u8]) -> bool {
    assert!(buf.is_empty());
    let mut byte = [0u8; 1];
    matches!(stream.read(&mut byte), Ok(0) | Err(_))
}

#[test]
fn serves_a_simple_request_with_standard_headers() {
    let server = start(ServerConfig::default());
    let (head, body) = exchange(
        server.local_addr(),
        b"GET / HTTP/1.1\r\nHost: lyxvo.ai\r\n\r\n",
    );
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(body, b"Lyxvo.ai");
    assert_eq!(head.headers.get("server").unwrap().as_bytes(), b"Lyxvo.ai");
    assert_eq!(head.headers.get("content-length").unwrap().as_bytes(), b"8");
    assert!(
        head.headers
            .get("date")
            .unwrap()
            .as_bytes()
            .ends_with(b" GMT")
    );
    server.shutdown().unwrap();
}

#[test]
fn keep_alive_and_pipelining_on_one_connection() {
    let server = start(ServerConfig::default());
    let mut stream = connect(server.local_addr());
    let mut buf = Vec::new();

    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: a\r\n\r\n")
        .unwrap();
    let (_, body) = read_response(&mut stream, &mut buf, &Method::Get);
    assert_eq!(body, b"Lyxvo.ai");

    // Two requests in one write.
    stream
        .write_all(b"POST /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\n\r\nfirstGET / HTTP/1.1\r\nHost: a\r\n\r\n")
        .unwrap();
    let (_, body) = read_response(&mut stream, &mut buf, &Method::Post);
    assert_eq!(body, b"first");
    let (_, body) = read_response(&mut stream, &mut buf, &Method::Get);
    assert_eq!(body, b"Lyxvo.ai");

    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n")
        .unwrap();
    let (head, _) = read_response(&mut stream, &mut buf, &Method::Get);
    assert!(head.headers.has_token("connection", "close"));
    assert!(closed(&mut stream, &buf));
    server.shutdown().unwrap();
}

#[test]
fn chunked_request_body() {
    let server = start(ServerConfig::default());
    let (head, body) = exchange(
        server.local_addr(),
        b"POST /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nLyxvo.\r\n2\r\nai\r\n0\r\n\r\n",
    );
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(body, b"Lyxvo.ai");
    server.shutdown().unwrap();
}

#[test]
fn expect_continue_is_answered() {
    let server = start(ServerConfig::default());
    let mut stream = connect(server.local_addr());
    let mut buf = Vec::new();
    stream
        .write_all(
            b"POST /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 4\r\nExpect: 100-continue\r\n\r\n",
        )
        .unwrap();
    let (head, _) = read_response(&mut stream, &mut buf, &Method::Post);
    assert_eq!(head.status, StatusCode::CONTINUE);
    stream.write_all(b"data").unwrap();
    let (head, body) = read_response(&mut stream, &mut buf, &Method::Post);
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(body, b"data");
    server.shutdown().unwrap();
}

#[test]
fn oversized_bodies_are_refused() {
    let config = ServerConfig {
        max_body_bytes: 10,
        ..ServerConfig::default()
    };
    let server = start(config);
    let (head, _) = exchange(
        server.local_addr(),
        b"POST /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 11\r\n\r\n01234567890",
    );
    assert_eq!(head.status, StatusCode::CONTENT_TOO_LARGE);
    let (head, _) = exchange(
        server.local_addr(),
        b"POST /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n6\r\n012345\r\n6\r\n678901\r\n0\r\n\r\n",
    );
    assert_eq!(head.status, StatusCode::CONTENT_TOO_LARGE);
    let (head, _) = exchange(
        server.local_addr(),
        b"POST /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 99\r\nExpect: 100-continue\r\n\r\n",
    );
    assert_eq!(head.status, StatusCode::CONTENT_TOO_LARGE);
    server.shutdown().unwrap();
}

#[test]
fn malformed_and_smuggling_requests_get_errors_and_close() {
    let server = start(ServerConfig::default());
    let cases: [(&[u8], StatusCode); 5] = [
        (b"GET / HTTP/1.1\r\n\r\n", StatusCode::BAD_REQUEST),
        (
            b"POST /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\nTransfer-Encoding: chunked\r\n\r\n",
            StatusCode::BAD_REQUEST,
        ),
        (b"GET / HTTP/2.0\r\nHost: a\r\n\r\n", StatusCode::HTTP_VERSION_NOT_SUPPORTED),
        (
            b"POST /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip, chunked\r\n\r\n",
            StatusCode::NOT_IMPLEMENTED,
        ),
        (b"GET /\x01 HTTP/1.1\r\nHost: a\r\n\r\n", StatusCode::BAD_REQUEST),
    ];
    for (raw, status) in cases {
        let mut stream = connect(server.local_addr());
        stream.write_all(raw).unwrap();
        let mut buf = Vec::new();
        let (head, body) = read_response(&mut stream, &mut buf, &Method::Get);
        assert_eq!(head.status, status, "{:?}", String::from_utf8_lossy(raw));
        assert!(head.headers.has_token("connection", "close"));
        assert!(String::from_utf8_lossy(&body).contains("Lyxvo.ai"));
        assert!(closed(&mut stream, &buf));
    }
    server.shutdown().unwrap();
}

#[test]
fn slow_clients_time_out() {
    let config = ServerConfig {
        header_timeout: Duration::from_millis(200),
        ..ServerConfig::default()
    };
    let server = start(config);
    let mut stream = connect(server.local_addr());
    stream.write_all(b"GET / HTTP/1.1\r\nHost:").unwrap();
    let started = Instant::now();
    let (head, _) = read_response(&mut stream, &mut Vec::new(), &Method::Get);
    assert_eq!(head.status, StatusCode::REQUEST_TIMEOUT);
    assert!(started.elapsed() < Duration::from_secs(3));
    server.shutdown().unwrap();
}

#[test]
fn idle_keep_alive_connections_close() {
    let config = ServerConfig {
        keep_alive_timeout: Duration::from_millis(150),
        ..ServerConfig::default()
    };
    let server = start(config);
    let mut stream = connect(server.local_addr());
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: a\r\n\r\n")
        .unwrap();
    let mut buf = Vec::new();
    read_response(&mut stream, &mut buf, &Method::Get);
    assert!(closed(&mut stream, &buf));
    server.shutdown().unwrap();
}

#[test]
fn http10_closes_unless_keep_alive() {
    let server = start(ServerConfig::default());
    let mut stream = connect(server.local_addr());
    stream.write_all(b"GET / HTTP/1.0\r\n\r\n").unwrap();
    let mut buf = Vec::new();
    let (head, body) = read_response(&mut stream, &mut buf, &Method::Get);
    assert_eq!(body, b"Lyxvo.ai");
    assert!(head.headers.has_token("connection", "close"));
    assert!(closed(&mut stream, &buf));

    let mut stream = connect(server.local_addr());
    stream
        .write_all(b"GET / HTTP/1.0\r\nConnection: keep-alive\r\n\r\n")
        .unwrap();
    let (head, _) = read_response(&mut stream, &mut buf, &Method::Get);
    assert!(head.headers.has_token("connection", "keep-alive"));
    stream.write_all(b"GET / HTTP/1.0\r\n\r\n").unwrap();
    let (_, body) = read_response(&mut stream, &mut buf, &Method::Get);
    assert_eq!(body, b"Lyxvo.ai");
    server.shutdown().unwrap();
}

#[test]
fn head_keeps_content_length_without_body() {
    let server = start(ServerConfig::default());
    let mut stream = connect(server.local_addr());
    stream
        .write_all(b"HEAD / HTTP/1.1\r\nHost: a\r\n\r\nGET / HTTP/1.1\r\nHost: a\r\n\r\n")
        .unwrap();
    let mut buf = Vec::new();
    let (head, body) = read_response(&mut stream, &mut buf, &Method::Head);
    assert_eq!(head.headers.get("content-length").unwrap().as_bytes(), b"8");
    assert!(body.is_empty());
    // The next response starts right after the head: no stray body bytes.
    let (_, body) = read_response(&mut stream, &mut buf, &Method::Get);
    assert_eq!(body, b"Lyxvo.ai");
    server.shutdown().unwrap();
}

#[test]
fn panicking_handler_gives_500_and_server_survives() {
    let server = start(ServerConfig::default());
    let (head, body) = exchange(
        server.local_addr(),
        b"GET /panic HTTP/1.1\r\nHost: a\r\n\r\n",
    );
    assert_eq!(head.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!String::from_utf8_lossy(&body).contains("handler failure"));
    let (head, _) = exchange(server.local_addr(), b"GET / HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(head.status, StatusCode::OK);
    server.shutdown().unwrap();
}

#[test]
fn trusted_proxy_headers() {
    // 127.0.0.1 is trusted by default, so forwarded headers apply.
    let server = start(ServerConfig::default());
    let (_, body) = exchange(
        server.local_addr(),
        b"GET /ip HTTP/1.1\r\nHost: a\r\nX-Forwarded-For: 198.51.100.4, 127.0.0.1\r\nX-Forwarded-Proto: https\r\n\r\n",
    );
    assert_eq!(body, b"Some(198.51.100.4) true");
    server.shutdown().unwrap();

    // Without trust, a client cannot fake its address.
    let config = ServerConfig {
        trusted_proxies: Vec::new(),
        ..ServerConfig::default()
    };
    let server = start(config);
    let (_, body) = exchange(
        server.local_addr(),
        b"GET /ip HTTP/1.1\r\nHost: a\r\nX-Forwarded-For: 198.51.100.4\r\nX-Forwarded-Proto: https\r\n\r\n",
    );
    assert_eq!(body, b"Some(127.0.0.1) false");
    server.shutdown().unwrap();
}

#[test]
fn server_header_can_be_turned_off() {
    let config = ServerConfig {
        server_header: false,
        ..ServerConfig::default()
    };
    let server = start(config);
    let (head, _) = exchange(server.local_addr(), b"GET / HTTP/1.1\r\nHost: a\r\n\r\n");
    assert!(!head.headers.contains("server"));
    server.shutdown().unwrap();
}

#[test]
fn connection_limit_answers_503() {
    let config = ServerConfig {
        max_connections: 1,
        ..ServerConfig::default()
    };
    let server = start(config);
    let mut first = connect(server.local_addr());
    first
        .write_all(b"GET / HTTP/1.1\r\nHost: a\r\n\r\n")
        .unwrap();
    let mut buf = Vec::new();
    read_response(&mut first, &mut buf, &Method::Get);

    let (head, _) = exchange(server.local_addr(), b"GET / HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(head.status, StatusCode::SERVICE_UNAVAILABLE);
    drop(first);
    server.shutdown().unwrap();
}

#[test]
fn many_parallel_clients() {
    let server = start(ServerConfig::default());
    let address = server.local_addr();
    let ok = Arc::new(AtomicUsize::new(0));
    let threads: Vec<_> = (0..32)
        .map(|_| {
            let ok = ok.clone();
            thread::spawn(move || {
                let mut stream = connect(address);
                let mut buf = Vec::new();
                for _ in 0..20 {
                    stream
                        .write_all(b"GET / HTTP/1.1\r\nHost: a\r\n\r\n")
                        .unwrap();
                    let (head, body) = read_response(&mut stream, &mut buf, &Method::Get);
                    if head.status == StatusCode::OK && body == b"Lyxvo.ai" {
                        ok.fetch_add(1, Ordering::SeqCst);
                    }
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    assert_eq!(ok.load(Ordering::SeqCst), 32 * 20);
    server.shutdown().unwrap();
}

#[test]
fn shutdown_lets_running_requests_finish() {
    let server = start(ServerConfig::default());
    let address = server.local_addr();
    let client = thread::spawn(move || exchange(address, b"GET /slow HTTP/1.1\r\nHost: a\r\n\r\n"));
    thread::sleep(Duration::from_millis(100));
    server.shutdown().unwrap();
    let (head, body) = client.join().unwrap();
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(body, b"slow done");
    assert!(head.headers.has_token("connection", "close"));
    assert!(TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_err());
}

#[test]
fn response_framing_headers_are_controlled_by_the_server() {
    let app = App::new().get("/", |_req: Request| async {
        Response::text("abc")
            .header("content-length", "999")
            .header("transfer-encoding", "chunked")
    });
    let server = Server::bind("127.0.0.1:0", app).unwrap().start().unwrap();
    let (head, body) = exchange(server.local_addr(), b"GET / HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(head.headers.get("content-length").unwrap().as_bytes(), b"3");
    assert!(!head.headers.contains("transfer-encoding"));
    assert_eq!(body, b"abc");
    server.shutdown().unwrap();
}
