// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Request and response heads, and how their bodies are framed.

use crate::error::{Error, ErrorKind};
use crate::header::{HeaderMap, HeaderValue, is_token, trim_ows};
use crate::method::Method;
use crate::status::StatusCode;
use crate::target::RequestTarget;
use crate::version::Version;

/// How the body of a message is delimited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// No body.
    Empty,
    /// Exactly this many bytes follow the head.
    Length(u64),
    /// The body uses the chunked transfer coding.
    Chunked,
    /// The body runs until the connection closes (responses only).
    CloseDelimited,
}

/// The request line and headers of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestHead {
    /// The method, for example `GET`.
    pub method: Method,
    /// The request target, for example `/blog?page=2`.
    pub target: RequestTarget,
    /// The protocol version.
    pub version: Version,
    /// The headers, in the order received.
    pub headers: HeaderMap,
}

/// The status line and headers of a response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseHead {
    /// The protocol version.
    pub version: Version,
    /// The status code.
    pub status: StatusCode,
    /// A custom reason phrase. `None` uses the standard phrase.
    pub reason: Option<String>,
    /// The headers, in order.
    pub headers: HeaderMap,
}

enum TransferCoding {
    /// Exactly `chunked`.
    Chunked,
    /// `chunked` last, after other codings.
    ChunkedAfterOthers,
    /// Codings that do not end in `chunked`.
    NotChunked,
}

fn transfer_coding(headers: &HeaderMap) -> Result<Option<TransferCoding>, Error> {
    if !headers.contains("transfer-encoding") {
        return Ok(None);
    }
    let codings: Vec<&[u8]> = headers
        .get_all("transfer-encoding")
        .flat_map(HeaderValue::split_list)
        .collect();
    if codings.is_empty() || !codings.iter().all(|coding| is_token(coding)) {
        return Err(Error::new(ErrorKind::InvalidTransferEncoding));
    }
    let is_chunked = |coding: &[u8]| coding.eq_ignore_ascii_case(b"chunked");
    let chunked_count = codings.iter().filter(|coding| is_chunked(coding)).count();
    let last_is_chunked = codings.last().is_some_and(|coding| is_chunked(coding));
    Ok(Some(
        match (last_is_chunked, chunked_count, codings.len()) {
            (true, 1, 1) => TransferCoding::Chunked,
            (true, 1, _) => TransferCoding::ChunkedAfterOthers,
            (true, _, _) => return Err(Error::new(ErrorKind::InvalidTransferEncoding)),
            (false, 0, _) => TransferCoding::NotChunked,
            (false, _, _) => return Err(Error::new(ErrorKind::InvalidTransferEncoding)),
        },
    ))
}

fn content_length(headers: &HeaderMap) -> Result<Option<u64>, Error> {
    let invalid = || Error::new(ErrorKind::InvalidContentLength);
    let mut found = None;
    for value in headers.get_all("content-length") {
        let mut any = false;
        for item in value.as_bytes().split(|&byte| byte == b',') {
            let item = trim_ows(item);
            if item.is_empty() || item.len() > 19 || !item.iter().all(u8::is_ascii_digit) {
                return Err(invalid());
            }
            let length = item.iter().try_fold(0u64, |total, &digit| {
                total.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
            });
            let length = length.ok_or_else(invalid)?;
            match found {
                Some(previous) if previous != length => return Err(invalid()),
                _ => found = Some(length),
            }
            any = true;
        }
        if !any {
            return Err(invalid());
        }
    }
    Ok(found)
}

fn keep_alive(version: Version, headers: &HeaderMap) -> bool {
    if headers.has_token("connection", "close") {
        return false;
    }
    match version {
        Version::Http11 => true,
        Version::Http10 => headers.has_token("connection", "keep-alive"),
    }
}

impl RequestHead {
    /// A head with no headers.
    pub fn new(method: Method, target: RequestTarget, version: Version) -> Self {
        RequestHead {
            method,
            target,
            version,
            headers: HeaderMap::new(),
        }
    }

    /// How the request body is delimited.
    ///
    /// Rejects every ambiguous combination: `Content-Length` together with
    /// `Transfer-Encoding`, disagreeing lengths, `Transfer-Encoding` in
    /// HTTP/1.0, and codings that do not end in `chunked`.
    pub fn framing(&self) -> Result<Framing, Error> {
        let coding = transfer_coding(&self.headers)?;
        let length = content_length(&self.headers)?;
        match (coding, length) {
            (Some(_), Some(_)) => Err(Error::new(ErrorKind::ConflictingFraming)),
            (Some(_), None) if self.version == Version::Http10 => {
                Err(Error::new(ErrorKind::InvalidTransferEncoding))
            }
            (Some(TransferCoding::Chunked), None) => Ok(Framing::Chunked),
            (Some(TransferCoding::ChunkedAfterOthers), None) => {
                Err(Error::new(ErrorKind::UnsupportedTransferEncoding))
            }
            (Some(TransferCoding::NotChunked), None) => {
                Err(Error::new(ErrorKind::InvalidTransferEncoding))
            }
            (None, Some(0) | None) => Ok(Framing::Empty),
            (None, Some(length)) => Ok(Framing::Length(length)),
        }
    }

    /// Whether the connection may serve another request afterwards.
    pub fn keep_alive(&self) -> bool {
        keep_alive(self.version, &self.headers)
    }

    /// Whether the client waits for `100 Continue` before sending the body.
    pub fn expects_continue(&self) -> bool {
        self.version == Version::Http11
            && self
                .headers
                .get("expect")
                .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"100-continue"))
    }

    /// The `Host` header, or the authority of an absolute target.
    pub fn host(&self) -> Option<&str> {
        self.target
            .authority()
            .or_else(|| self.headers.get("host").and_then(HeaderValue::to_str))
    }
}

impl ResponseHead {
    /// A head with the given status and no headers.
    pub fn new(status: StatusCode) -> Self {
        ResponseHead {
            version: Version::Http11,
            status,
            reason: None,
            headers: HeaderMap::new(),
        }
    }

    /// How the response body is delimited, given the request method.
    pub fn framing(&self, request_method: &Method) -> Result<Framing, Error> {
        let status = self.status;
        if *request_method == Method::Head
            || status.is_informational()
            || status == StatusCode::NO_CONTENT
            || status == StatusCode::NOT_MODIFIED
            || (*request_method == Method::Connect && status.is_success())
        {
            return Ok(Framing::Empty);
        }
        let coding = transfer_coding(&self.headers)?;
        let length = content_length(&self.headers)?;
        match (coding, length) {
            (Some(_), Some(_)) => Err(Error::new(ErrorKind::ConflictingFraming)),
            (Some(TransferCoding::Chunked), None) => Ok(Framing::Chunked),
            (Some(TransferCoding::ChunkedAfterOthers), None) => {
                Err(Error::new(ErrorKind::UnsupportedTransferEncoding))
            }
            (Some(TransferCoding::NotChunked), None) | (None, None) => Ok(Framing::CloseDelimited),
            (None, Some(0)) => Ok(Framing::Empty),
            (None, Some(length)) => Ok(Framing::Length(length)),
        }
    }

    /// Whether the connection may carry another request afterwards.
    pub fn keep_alive(&self) -> bool {
        keep_alive(self.version, &self.headers)
    }
}
