// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai HTTP
//!
//! HTTP/1.1 for Lyxvo.ai, built from scratch by PT LYXVO DIGITAL TEKNOLOGI
//! on the Rust standard library only.
//!
//! - Incremental, strict parsing of request and response heads
//!   ([`parse_request_head`], [`parse_response_head`]).
//! - Body framing that rejects ambiguous messages, the root of request
//!   smuggling ([`Framing`]).
//! - Chunked transfer coding ([`ChunkedDecoder`], [`encode_chunk`]).
//! - Serialization of heads ([`write_request_head`], [`write_response_head`])
//!   and the `Date` header format ([`http_date`]).
//!
//! ```
//! use lyxvo_ai_http::{Limits, Method, Parsed, parse_request_head};
//!
//! let raw = b"GET /blog?page=2 HTTP/1.1\r\nHost: lyxvo.ai\r\n\r\n";
//! let Parsed::Complete { value: head, consumed } =
//!     parse_request_head(raw, &Limits::default()).unwrap()
//! else {
//!     panic!("incomplete");
//! };
//! assert_eq!(consumed, raw.len());
//! assert_eq!(head.method, Method::Get);
//! assert_eq!(head.target.path(), "/blog");
//! assert_eq!(head.target.query(), Some("page=2"));
//! assert_eq!(head.headers.get("host").unwrap().as_bytes(), b"lyxvo.ai");
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod chunked;
mod date;
mod error;
mod head;
mod header;
mod method;
mod parse;
mod status;
mod target;
mod version;
mod write;

pub use chunked::{ChunkedDecoder, encode_chunk, encode_last_chunk};
pub use date::http_date;
pub use error::{Error, ErrorKind};
pub use head::{Framing, RequestHead, ResponseHead};
pub use header::{HeaderMap, HeaderName, HeaderValue};
pub use method::Method;
pub use parse::{Limits, Parsed, parse_request_head, parse_response_head};
pub use status::StatusCode;
pub use target::{RequestTarget, TargetForm, percent_decode};
pub use version::Version;
pub use write::{write_request_head, write_response_head};
