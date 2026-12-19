// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Errors.

use crate::close_code;
use std::fmt;

/// Why a peer's bytes were rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The peer broke a framing rule; the message says which.
    Protocol(&'static str),
    /// A text message or close reason is not valid UTF-8.
    InvalidUtf8,
    /// A frame or message is larger than the configured limit.
    TooBig,
}

impl Error {
    /// The close code to send to the peer before closing.
    pub const fn close_code(self) -> u16 {
        match self {
            Error::Protocol(_) => close_code::PROTOCOL_ERROR,
            Error::InvalidUtf8 => close_code::INVALID_DATA,
            Error::TooBig => close_code::TOO_BIG,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Protocol(what) => write!(f, "[Lyxvo.ai] WebSocket protocol error: {what}"),
            Error::InvalidUtf8 => f.write_str("[Lyxvo.ai] WebSocket text is not valid UTF-8"),
            Error::TooBig => f.write_str("[Lyxvo.ai] WebSocket message exceeds the size limit"),
        }
    }
}

impl std::error::Error for Error {}
