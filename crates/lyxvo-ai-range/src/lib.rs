// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai Range
//!
//! Byte range requests (RFC 9110, section 14) for Lyxvo.ai, built from
//! scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//! They let browsers seek in video and audio and resume downloads.
//!
//! ```
//! use lyxvo_ai_range::{ByteRange, Ranges, parse};
//!
//! let len = 10_000;
//! match parse("bytes=0-499", len) {
//!     Ranges::Satisfiable(ranges) => {
//!         let range = ranges[0];
//!         assert_eq!(range, ByteRange { start: 0, end: 499 });
//!         assert_eq!(range.content_range(len), "bytes 0-499/10000");
//!         // Answer 206 Partial Content with that Content-Range and range.len() bytes.
//!     }
//!     Ranges::Unsatisfiable => { /* 416, see unsatisfiable_content_range */ }
//!     Ranges::Ignore => { /* 200 with the whole body */ }
//! }
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

/// The most ranges accepted in one request; more is treated as abuse and
/// the header is ignored.
pub const MAX_RANGES: usize = 16;

/// An inclusive byte range within a representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ByteRange {
    /// First byte offset.
    pub start: u64,
    /// Last byte offset, inclusive.
    pub end: u64,
}

impl ByteRange {
    /// The number of bytes in the range.
    pub fn len(&self) -> u64 {
        self.end - self.start + 1
    }

    /// Always false: a range holds at least one byte.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The `Content-Range` value for a 206 response, such as `bytes 0-499/10000`.
    pub fn content_range(&self, complete_len: u64) -> String {
        format!("bytes {}-{}/{complete_len}", self.start, self.end)
    }

    /// The range as a slice index into the whole body.
    pub fn to_usize_range(&self) -> std::ops::Range<usize> {
        self.start as usize..self.end as usize + 1
    }
}

/// The `Content-Range` value for a 416 Range Not Satisfiable response.
pub fn unsatisfiable_content_range(complete_len: u64) -> String {
    format!("bytes */{complete_len}")
}

/// What to do with a `Range` header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ranges {
    /// Serve these ranges with 206; sorted, with overlapping and adjacent
    /// ranges joined.
    Satisfiable(Vec<ByteRange>),
    /// None of the ranges overlap the body: answer 416.
    Unsatisfiable,
    /// The header is invalid, uses another unit or asks for too many ranges:
    /// ignore it and answer 200 with the whole body.
    Ignore,
}

fn digits(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // Offsets beyond u64 are larger than any body.
    Some(text.parse().unwrap_or(u64::MAX))
}

/// Parses a `Range` header against a body of `len` bytes.
pub fn parse(header: &str, len: u64) -> Ranges {
    let Some(spec) = header.trim().strip_prefix("bytes=") else {
        return Ranges::Ignore;
    };
    let mut ranges = Vec::new();
    let mut count = 0;
    for part in spec.split(',') {
        let part = part.trim_matches([' ', '\t']);
        if part.is_empty() {
            continue;
        }
        count += 1;
        if count > MAX_RANGES {
            return Ranges::Ignore;
        }
        let Some((first, last)) = part.split_once('-') else {
            return Ranges::Ignore;
        };
        if first.is_empty() {
            // Suffix range: the last N bytes.
            let Some(suffix) = digits(last) else {
                return Ranges::Ignore;
            };
            if suffix > 0 && len > 0 {
                ranges.push(ByteRange {
                    start: len.saturating_sub(suffix),
                    end: len - 1,
                });
            }
            continue;
        }
        let Some(start) = digits(first) else {
            return Ranges::Ignore;
        };
        let end = if last.is_empty() {
            u64::MAX
        } else {
            let Some(end) = digits(last) else {
                return Ranges::Ignore;
            };
            if end < start {
                return Ranges::Ignore;
            }
            end
        };
        if start < len {
            ranges.push(ByteRange {
                start,
                end: end.min(len - 1),
            });
        }
    }
    if count == 0 {
        return Ranges::Ignore;
    }
    if ranges.is_empty() {
        return Ranges::Unsatisfiable;
    }
    ranges.sort_by_key(|r| r.start);
    let mut joined: Vec<ByteRange> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match joined.last_mut() {
            Some(last) if range.start <= last.end.saturating_add(1) => {
                last.end = last.end.max(range.end)
            }
            _ => joined.push(range),
        }
    }
    Ranges::Satisfiable(joined)
}

/// Writes a `multipart/byteranges` body for several ranges of `body`, with
/// the given `boundary` and part content type. Use it with
/// `Content-Type: multipart/byteranges; boundary=...`.
///
/// # Panics
///
/// If a range lies outside `body`.
pub fn multipart_body(
    body: &[u8],
    ranges: &[ByteRange],
    content_type: &str,
    boundary: &str,
) -> Vec<u8> {
    let mut out = Vec::new();
    for range in ranges {
        out.extend_from_slice(format!("\r\n--{boundary}\r\n").as_bytes());
        out.extend_from_slice(format!("Content-Type: {content_type}\r\n").as_bytes());
        out.extend_from_slice(
            format!(
                "Content-Range: {}\r\n\r\n",
                range.content_range(body.len() as u64)
            )
            .as_bytes(),
        );
        out.extend_from_slice(&body[range.to_usize_range()]);
    }
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}
