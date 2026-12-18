// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Errors.

use std::fmt;

/// Why compressed data could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The data ended too early.
    Truncated,
    /// A block or header field holds a value the format does not allow.
    Invalid(&'static str),
    /// The output would be larger than the limit given.
    TooLarge,
    /// A checksum or stored size does not match the data.
    Checksum,
    /// Bytes follow the end of the compressed stream.
    TrailingData,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Truncated => f.write_str("[Lyxvo.ai] compressed data is truncated"),
            Error::Invalid(what) => write!(f, "[Lyxvo.ai] invalid compressed data: {what}"),
            Error::TooLarge => f.write_str("[Lyxvo.ai] decompressed data exceeds the limit"),
            Error::Checksum => f.write_str("[Lyxvo.ai] compressed data failed its checksum"),
            Error::TrailingData => {
                f.write_str("[Lyxvo.ai] unexpected data after the compressed stream")
            }
        }
    }
}

impl std::error::Error for Error {}
