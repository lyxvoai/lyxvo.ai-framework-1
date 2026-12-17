// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Errors raised while parsing HTTP messages.

use std::fmt;

use crate::status::StatusCode;

/// What went wrong while reading an HTTP message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The request line is not `method SP target SP version`.
    InvalidRequestLine,
    /// The status line is not `version SP code SP reason`.
    InvalidStatusLine,
    /// The method is not a valid token.
    InvalidMethod,
    /// The request target contains characters that are not allowed.
    InvalidTarget,
    /// The request target is longer than [`Limits::max_target_bytes`](crate::Limits).
    TargetTooLong,
    /// The version is not `HTTP/<digit>.<digit>`.
    InvalidVersion,
    /// The version is well formed but not HTTP/1.0 or HTTP/1.1.
    UnsupportedVersion,
    /// The status code is not three digits.
    InvalidStatusCode,
    /// A header name is empty or contains characters that are not allowed,
    /// including whitespace before the colon.
    InvalidHeaderName,
    /// A header value contains control characters.
    InvalidHeaderValue,
    /// A line ends with a bare LF or contains a bare CR.
    InvalidLineEnding,
    /// A header line starts with whitespace (obsolete line folding).
    ObsoleteLineFolding,
    /// The head is larger than [`Limits::max_head_bytes`](crate::Limits).
    HeadTooLarge,
    /// There are more headers than [`Limits::max_headers`](crate::Limits).
    TooManyHeaders,
    /// An HTTP/1.1 request has no `Host` header.
    MissingHost,
    /// A request has more than one `Host` header.
    DuplicateHost,
    /// `Content-Length` is not a number, or its values disagree.
    InvalidContentLength,
    /// Both `Content-Length` and `Transfer-Encoding` are present.
    ConflictingFraming,
    /// `Transfer-Encoding` is malformed, or sent in an HTTP/1.0 request.
    InvalidTransferEncoding,
    /// `Transfer-Encoding` uses a coding other than `chunked`.
    UnsupportedTransferEncoding,
    /// A chunk of a chunked body is malformed.
    InvalidChunk,
    /// The body is larger than the allowed limit.
    BodyTooLarge,
}

/// An error raised while parsing an HTTP message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
}

impl Error {
    pub(crate) const fn new(kind: ErrorKind) -> Self {
        Error { kind }
    }

    /// What went wrong.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// The status code a server should answer with.
    pub fn status(&self) -> StatusCode {
        match self.kind {
            ErrorKind::TargetTooLong => StatusCode::URI_TOO_LONG,
            ErrorKind::UnsupportedVersion => StatusCode::HTTP_VERSION_NOT_SUPPORTED,
            ErrorKind::HeadTooLarge | ErrorKind::TooManyHeaders => {
                StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE
            }
            ErrorKind::UnsupportedTransferEncoding => StatusCode::NOT_IMPLEMENTED,
            ErrorKind::BodyTooLarge => StatusCode::CONTENT_TOO_LARGE,
            _ => StatusCode::BAD_REQUEST,
        }
    }

    fn message(&self) -> &'static str {
        match self.kind {
            ErrorKind::InvalidRequestLine => "invalid request line",
            ErrorKind::InvalidStatusLine => "invalid status line",
            ErrorKind::InvalidMethod => "invalid method",
            ErrorKind::InvalidTarget => "invalid request target",
            ErrorKind::TargetTooLong => "request target is too long",
            ErrorKind::InvalidVersion => "invalid HTTP version",
            ErrorKind::UnsupportedVersion => "HTTP version is not supported",
            ErrorKind::InvalidStatusCode => "invalid status code",
            ErrorKind::InvalidHeaderName => "invalid header name",
            ErrorKind::InvalidHeaderValue => "invalid header value",
            ErrorKind::InvalidLineEnding => "lines must end with CRLF",
            ErrorKind::ObsoleteLineFolding => "obsolete line folding is not allowed",
            ErrorKind::HeadTooLarge => "message head is too large",
            ErrorKind::TooManyHeaders => "too many headers",
            ErrorKind::MissingHost => "missing Host header",
            ErrorKind::DuplicateHost => "more than one Host header",
            ErrorKind::InvalidContentLength => "invalid Content-Length",
            ErrorKind::ConflictingFraming => {
                "both Content-Length and Transfer-Encoding are present"
            }
            ErrorKind::InvalidTransferEncoding => "invalid Transfer-Encoding",
            ErrorKind::UnsupportedTransferEncoding => "unsupported Transfer-Encoding",
            ErrorKind::InvalidChunk => "invalid chunked body",
            ErrorKind::BodyTooLarge => "body is too large",
        }
    }
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Self {
        Error::new(kind)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Lyxvo.ai] {}", self.message())
    }
}

impl std::error::Error for Error {}
