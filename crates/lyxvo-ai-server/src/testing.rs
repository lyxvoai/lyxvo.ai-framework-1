// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Sending requests to an app without a network port.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use lyxvo_ai_http::{
    HeaderMap, HeaderName, HeaderValue, Method, RequestHead, RequestTarget, Version,
};
use lyxvo_ai_runtime::Runtime;

use crate::app::AppInner;
use crate::request::Request;
use crate::response::Response;

/// Sends requests straight to an app. Create one with
/// [`App::tester`](crate::App::tester).
///
/// ```
/// use lyxvo_ai_server::{App, Request, StatusCode};
///
/// let tester = App::new()
///     .post("/echo", |req: Request| async move { req.text().unwrap_or("").to_owned() })
///     .tester();
///
/// let response = tester.post("/echo").text("Lyxvo.ai").send();
/// assert_eq!(response.status(), StatusCode::OK);
/// assert_eq!(response.text_body(), "Lyxvo.ai");
/// assert_eq!(tester.get("/missing").send().status(), StatusCode::NOT_FOUND);
/// ```
pub struct Tester {
    app: Arc<AppInner>,
    runtime: Runtime,
}

impl Tester {
    pub(crate) fn new(app: Arc<AppInner>) -> Self {
        let runtime = lyxvo_ai_runtime::Builder::new()
            .worker_threads(2)
            .thread_name("lyxvo-ai-test")
            .build()
            .expect("[Lyxvo.ai] failed to start the test runtime");
        Tester { app, runtime }
    }

    /// Starts a request with any method.
    ///
    /// # Panics
    ///
    /// [`TestRequest::send`] panics if `target` is not a valid request
    /// target such as `/path?query`.
    pub fn request(&self, method: Method, target: &str) -> TestRequest<'_> {
        TestRequest {
            tester: self,
            method,
            target: target.to_owned(),
            headers: HeaderMap::new(),
            body: Vec::new(),
            peer: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)), 50_000),
        }
    }

    /// Starts a `GET` request.
    pub fn get(&self, target: &str) -> TestRequest<'_> {
        self.request(Method::Get, target)
    }

    /// Starts a `HEAD` request.
    pub fn head(&self, target: &str) -> TestRequest<'_> {
        self.request(Method::Head, target)
    }

    /// Starts a `POST` request.
    pub fn post(&self, target: &str) -> TestRequest<'_> {
        self.request(Method::Post, target)
    }

    /// Starts a `PUT` request.
    pub fn put(&self, target: &str) -> TestRequest<'_> {
        self.request(Method::Put, target)
    }

    /// Starts a `PATCH` request.
    pub fn patch(&self, target: &str) -> TestRequest<'_> {
        self.request(Method::Patch, target)
    }

    /// Starts a `DELETE` request.
    pub fn delete(&self, target: &str) -> TestRequest<'_> {
        self.request(Method::Delete, target)
    }
}

impl fmt::Debug for Tester {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tester").finish_non_exhaustive()
    }
}

/// A request being built by a [`Tester`].
pub struct TestRequest<'a> {
    tester: &'a Tester,
    method: Method,
    target: String,
    headers: HeaderMap,
    body: Vec<u8>,
    peer: SocketAddr,
}

impl TestRequest<'_> {
    /// Adds a header.
    ///
    /// # Panics
    ///
    /// Panics on an invalid name or value.
    pub fn header(mut self, name: &str, value: &str) -> Self {
        let name = HeaderName::new(name).expect("[Lyxvo.ai] invalid header name");
        let value = HeaderValue::from_str_value(value).expect("[Lyxvo.ai] invalid header value");
        self.headers.append(name, value);
        self
    }

    /// Sets the body.
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// Sets a text body.
    pub fn text(self, body: &str) -> Self {
        self.body(body.as_bytes())
    }

    /// Sets the address the request appears to come from.
    pub fn peer(mut self, peer: SocketAddr) -> Self {
        self.peer = peer;
        self
    }

    /// Sends the request through the middleware and router.
    pub fn send(self) -> Response {
        let target = RequestTarget::parse(self.target.as_bytes())
            .unwrap_or_else(|_| panic!("[Lyxvo.ai] invalid test target {:?}", self.target));
        let mut head = RequestHead::new(self.method, target, Version::Http11);
        head.headers = self.headers;
        if !head.headers.contains("host") {
            head.headers
                .insert(HeaderName::HOST, HeaderValue::from_static("lyxvo.ai.test"));
        }
        let head_only = head.method == Method::Head;
        let client_ip = Some(self.peer.ip());
        let request = Request::new(
            head,
            self.body,
            self.tester.app.state.clone(),
            Some(self.peer),
            client_ip,
            false,
        );
        let app = self.tester.app.clone();
        let task = self
            .tester
            .runtime
            .spawn(async move { app.handle(request).await });
        let mut response = match self.tester.runtime.block_on(task) {
            Ok(response) => response,
            Err(error) => panic!("[Lyxvo.ai] handler failed in test: {error}"),
        };
        if head_only {
            response.set_body(Vec::new());
        }
        response
    }
}

impl fmt::Debug for TestRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestRequest")
            .field("method", &self.method)
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}
