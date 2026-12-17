// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Outgoing responses.

use std::fmt;

use lyxvo_ai_http::{Error, HeaderMap, HeaderName, HeaderValue, StatusCode};

use crate::error_page::error_page;

/// A response: status, headers and body.
///
/// The server adds `Content-Length`, `Date` and `Server` itself, and
/// ignores any `Content-Length`, `Transfer-Encoding` or `Connection` set
/// here, so the framing is always correct.
#[derive(Clone, PartialEq, Eq)]
pub struct Response {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Response {
    /// An empty response with `status`.
    pub fn new(status: StatusCode) -> Self {
        Response {
            status,
            headers: HeaderMap::new(),
            body: Vec::new(),
        }
    }

    /// A response with a body and content type, status `200 OK`.
    pub fn bytes(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        let mut response = Response::new(StatusCode::OK);
        response.headers.insert(
            HeaderName::CONTENT_TYPE,
            HeaderValue::from_static(content_type),
        );
        response.body = body.into();
        response
    }

    /// `text/plain; charset=utf-8`, status `200 OK`.
    pub fn text(body: impl Into<String>) -> Self {
        Self::bytes("text/plain; charset=utf-8", body.into())
    }

    /// `text/html; charset=utf-8`, status `200 OK`.
    pub fn html(body: impl Into<String>) -> Self {
        Self::bytes("text/html; charset=utf-8", body.into())
    }

    /// `application/json`, status `200 OK`. The body must already be JSON.
    pub fn json_raw(body: impl Into<String>) -> Self {
        Self::bytes("application/json", body.into())
    }

    /// A redirect to `location` with `status`, for example
    /// [`StatusCode::SEE_OTHER`] after a form post or
    /// [`StatusCode::PERMANENT_REDIRECT`] for a moved page.
    ///
    /// # Panics
    ///
    /// Panics if `location` contains control characters.
    pub fn redirect(status: StatusCode, location: &str) -> Self {
        Response::new(status).header("location", location)
    }

    /// The branded Lyxvo.ai error page for `status`.
    pub fn error(status: StatusCode) -> Self {
        error_page(status)
    }

    /// Replaces the status.
    pub fn with_status(mut self, status: StatusCode) -> Self {
        self.status = status;
        self
    }

    /// Sets a header, replacing earlier values.
    ///
    /// # Panics
    ///
    /// Panics if the name is not a valid header name or the value has
    /// control characters. Use [`Response::try_header`] for untrusted
    /// input.
    pub fn header(self, name: &str, value: &str) -> Self {
        match self.try_header(name, value) {
            Ok(response) => response,
            Err(error) => panic!("{error}: {name}"),
        }
    }

    /// Sets a header, replacing earlier values, or fails on invalid input.
    pub fn try_header(mut self, name: &str, value: &str) -> Result<Self, Error> {
        let name = HeaderName::new(name)?;
        let value = HeaderValue::from_str_value(value)?;
        self.headers.insert(name, value);
        Ok(self)
    }

    /// The status.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// The headers, for changes.
    pub fn headers_mut(&mut self) -> &mut HeaderMap {
        &mut self.headers
    }

    /// The first value of a header, if it is valid UTF-8.
    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str()
    }

    /// The body.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// The body as text; invalid UTF-8 is replaced.
    pub fn text_body(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Replaces the body.
    pub fn set_body(&mut self, body: impl Into<Vec<u8>>) {
        self.body = body.into();
    }

    pub(crate) fn into_parts(self) -> (StatusCode, HeaderMap, Vec<u8>) {
        (self.status, self.headers, self.body)
    }
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("headers", &self.headers)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// Anything a handler can return.
pub trait Reply {
    /// Turns the value into a response.
    fn into_response(self) -> Response;
}

impl Reply for Response {
    fn into_response(self) -> Response {
        self
    }
}

impl Reply for &'static str {
    fn into_response(self) -> Response {
        Response::text(self)
    }
}

impl Reply for String {
    fn into_response(self) -> Response {
        Response::text(self)
    }
}

impl Reply for Vec<u8> {
    fn into_response(self) -> Response {
        Response::bytes("application/octet-stream", self)
    }
}

impl Reply for () {
    fn into_response(self) -> Response {
        Response::new(StatusCode::NO_CONTENT)
    }
}

/// A status alone: error statuses get the branded error page.
impl Reply for StatusCode {
    fn into_response(self) -> Response {
        if self.is_client_error() || self.is_server_error() {
            error_page(self)
        } else {
            Response::new(self)
        }
    }
}

impl<R: Reply> Reply for (StatusCode, R) {
    fn into_response(self) -> Response {
        self.1.into_response().with_status(self.0)
    }
}

impl<T: Reply, E: Reply> Reply for Result<T, E> {
    fn into_response(self) -> Response {
        match self {
            Ok(value) => value.into_response(),
            Err(error) => error.into_response(),
        }
    }
}
