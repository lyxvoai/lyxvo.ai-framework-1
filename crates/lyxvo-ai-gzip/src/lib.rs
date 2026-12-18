// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai gzip
//!
//! Deflate (RFC 1951), zlib (RFC 1950) and gzip (RFC 1952) for Lyxvo.ai,
//! built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard
//! library. Lyxvo.ai uses it for `Content-Encoding: gzip` responses and for
//! reading compressed request bodies.
//!
//! ```
//! use lyxvo_ai_gzip::{gzip, Level};
//!
//! let page = "<p>Lyxvo.ai</p>".repeat(100);
//! let packed = gzip::compress(page.as_bytes(), Level::DEFAULT);
//! assert!(packed.len() < page.len() / 10);
//!
//! let unpacked = gzip::decompress(&packed, 1 << 20).unwrap();
//! assert_eq!(unpacked, page.as_bytes());
//! ```
//!
//! Every decompression takes an output limit, so a small hostile input
//! cannot expand into gigabytes of memory.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod bits;
pub mod deflate;
mod error;
pub mod gzip;
mod huffman;
mod inflate;
pub mod zlib;

pub use error::Error;

/// Compression level, from 0 (store only) to 9 (smallest output).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(u8);

impl Level {
    /// No compression; data is stored in deflate blocks.
    pub const NONE: Level = Level(0);
    /// Fastest compression.
    pub const FAST: Level = Level(1);
    /// A good balance of speed and size.
    pub const DEFAULT: Level = Level(6);
    /// Smallest output.
    pub const BEST: Level = Level(9);

    /// A level from 0 to 9; larger values are capped at 9.
    pub const fn new(level: u8) -> Level {
        Level(if level > 9 { 9 } else { level })
    }

    /// The level as a number.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for Level {
    fn default() -> Level {
        Level::DEFAULT
    }
}

/// The Adler-32 checksum used by zlib.
pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}
