// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Incoming requests.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use lyxvo_ai_http::{HeaderMap, Method, RequestHead, Version, percent_decode};

use crate::state::StateMap;

/// Decodes one `application/x-www-form-urlencoded` component.
fn decode_form(component: &str) -> String {
    let spaced = component.replace('+', " ");
    match percent_decode(&spaced) {
        Some(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        None => spaced,
    }
}

/// A request received by a Lyxvo.ai app, with its body already read.
pub struct Request {
    head: RequestHead,
    body: Vec<u8>,
    params: Vec<(String, String)>,
    state: Arc<StateMap>,
    peer: Option<SocketAddr>,
    client_ip: Option<IpAddr>,
    secure: bool,
}

impl Request {
    pub(crate) fn new(
        head: RequestHead,
        body: Vec<u8>,
        state: Arc<StateMap>,
        peer: Option<SocketAddr>,
        client_ip: Option<IpAddr>,
        secure: bool,
    ) -> Self {
        Request {
            head,
            body,
            params: Vec::new(),
            state,
            peer,
            client_ip,
            secure,
        }
    }

    pub(crate) fn set_params(&mut self, params: Vec<(String, String)>) {
        self.params = params;
    }

    /// The request method.
    pub fn method(&self) -> &Method {
        &self.head.method
    }

    /// The protocol version.
    pub fn version(&self) -> Version {
        self.head.version
    }

    /// The path, still percent-encoded, for example `/blog/caf%C3%A9`.
    pub fn path(&self) -> &str {
        self.head.target.path()
    }

    /// The query string after `?`, still encoded.
    pub fn query_string(&self) -> Option<&str> {
        self.head.target.query()
    }

    /// The first value of a query parameter, decoded.
    ///
    /// `?q=rust+web&page=2` gives `query("q") == Some("rust web")`.
    pub fn query(&self, name: &str) -> Option<String> {
        self.queries()
            .into_iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    /// Every query parameter, decoded, in order.
    pub fn queries(&self) -> Vec<(String, String)> {
        self.query_string()
            .unwrap_or("")
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) => (decode_form(key), decode_form(value)),
                None => (decode_form(pair), String::new()),
            })
            .collect()
    }

    /// A value captured by the route, decoded. For the route
    /// `/blog/@slug`, `param("slug")` on `/blog/hello%20world` is
    /// `Some("hello world")`.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The first value of a header, if it is valid UTF-8.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.headers.get(name)?.to_str()
    }

    /// Every header.
    pub fn headers(&self) -> &HeaderMap {
        &self.head.headers
    }

    /// The request line and headers.
    pub fn head(&self) -> &RequestHead {
        &self.head
    }

    /// The body bytes.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// The body as text, if it is valid UTF-8.
    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.body).ok()
    }

    /// Takes the body out of the request.
    pub fn take_body(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.body)
    }

    /// Fields of an `application/x-www-form-urlencoded` body, decoded.
    pub fn form(&self) -> Vec<(String, String)> {
        self.text()
            .unwrap_or("")
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) => (decode_form(key), decode_form(value)),
                None => (decode_form(pair), String::new()),
            })
            .collect()
    }

    /// Shared state registered with [`App::with`](crate::App::with).
    pub fn state<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.state.get::<T>()
    }

    /// The address of the direct peer, usually the reverse proxy.
    pub fn peer_addr(&self) -> Option<SocketAddr> {
        self.peer
    }

    /// The client address, taken from `X-Forwarded-For` when the peer is
    /// a trusted proxy.
    pub fn client_ip(&self) -> Option<IpAddr> {
        self.client_ip
    }

    /// `true` when a trusted proxy reports that the client used HTTPS.
    pub fn is_secure(&self) -> bool {
        self.secure
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("method", &self.head.method)
            .field("target", &self.head.target)
            .field("params", &self.params)
            .field("body_len", &self.body.len())
            .finish_non_exhaustive()
    }
}
