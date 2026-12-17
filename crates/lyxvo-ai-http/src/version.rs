// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! HTTP versions.

use std::fmt;

use crate::error::{Error, ErrorKind};

/// The HTTP versions Lyxvo.ai speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Version {
    /// HTTP/1.0
    Http10,
    /// HTTP/1.1
    Http11,
}

impl Version {
    /// The version as written on the wire, for example `HTTP/1.1`.
    pub fn as_str(self) -> &'static str {
        match self {
            Version::Http10 => "HTTP/1.0",
            Version::Http11 => "HTTP/1.1",
        }
    }

    pub(crate) fn parse(bytes: &[u8]) -> Result<Version, Error> {
        match bytes {
            b"HTTP/1.1" => Ok(Version::Http11),
            b"HTTP/1.0" => Ok(Version::Http10),
            [b'H', b'T', b'T', b'P', b'/', major, b'.', minor]
                if major.is_ascii_digit() && minor.is_ascii_digit() =>
            {
                Err(Error::new(ErrorKind::UnsupportedVersion))
            }
            _ => Err(Error::new(ErrorKind::InvalidVersion)),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
