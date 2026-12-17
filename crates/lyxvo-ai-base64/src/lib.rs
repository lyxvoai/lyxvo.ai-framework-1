// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai base64
//!
//! Strict base64 for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! - [`encode`] / [`decode`]: the standard alphabet (`+`, `/`) with `=`
//!   padding, as in MIME and HTTP Basic authentication.
//! - [`encode_url`] / [`decode_url`]: the URL-safe alphabet (`-`, `_`)
//!   without padding, as in cookies, tokens and URLs.
//!
//! Decoding is strict: whitespace, misplaced padding and non-zero
//! leftover bits are rejected, so every value has exactly one encoding.
//! That matters when encoded values are compared or signed.
//!
//! ```
//! assert_eq!(lyxvo_ai_base64::encode(b"Lyxvo.ai"), "THl4dm8uYWk=");
//! assert_eq!(lyxvo_ai_base64::decode("THl4dm8uYWk=").unwrap(), b"Lyxvo.ai");
//! assert_eq!(lyxvo_ai_base64::encode_url([0xfb, 0xff]), "-_8");
//! assert_eq!(lyxvo_ai_base64::decode_url("-_8").unwrap(), [0xfb, 0xff]);
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;

const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_SAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const INVALID: u8 = 0xff;

const fn reverse(alphabet: &[u8; 64]) -> [u8; 256] {
    let mut table = [INVALID; 256];
    let mut index = 0;
    while index < 64 {
        table[alphabet[index] as usize] = index as u8;
        index += 1;
    }
    table
}

const STANDARD_REVERSE: [u8; 256] = reverse(STANDARD);
const URL_SAFE_REVERSE: [u8; 256] = reverse(URL_SAFE);

fn encode_with(bytes: &[u8], alphabet: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let symbol = |value: u32| alphabet[(value & 0x3f) as usize] as char;
    let mut chunks = bytes.chunks_exact(3);
    for chunk in &mut chunks {
        let group = u32::from(chunk[0]) << 16 | u32::from(chunk[1]) << 8 | u32::from(chunk[2]);
        out.push(symbol(group >> 18));
        out.push(symbol(group >> 12));
        out.push(symbol(group >> 6));
        out.push(symbol(group));
    }
    match *chunks.remainder() {
        [a] => {
            let group = u32::from(a) << 16;
            out.push(symbol(group >> 18));
            out.push(symbol(group >> 12));
            if pad {
                out.push_str("==");
            }
        }
        [a, b] => {
            let group = u32::from(a) << 16 | u32::from(b) << 8;
            out.push(symbol(group >> 18));
            out.push(symbol(group >> 12));
            out.push(symbol(group >> 6));
            if pad {
                out.push('=');
            }
        }
        _ => {}
    }
    out
}

/// Encodes with the standard alphabet and `=` padding.
pub fn encode(bytes: impl AsRef<[u8]>) -> String {
    encode_with(bytes.as_ref(), STANDARD, true)
}

/// Encodes with the URL-safe alphabet and no padding.
pub fn encode_url(bytes: impl AsRef<[u8]>) -> String {
    encode_with(bytes.as_ref(), URL_SAFE, false)
}

/// Why base64 text could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The length is not possible for this format.
    InvalidLength,
    /// A character is outside the alphabet. Holds its byte position.
    InvalidCharacter(usize),
    /// Padding is missing, misplaced or not allowed.
    InvalidPadding,
    /// The last character carries bits that are not zero, so the text is
    /// not the canonical encoding of any value.
    NonCanonical,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::InvalidLength => f.write_str("[Lyxvo.ai] invalid base64 length"),
            DecodeError::InvalidCharacter(position) => {
                write!(
                    f,
                    "[Lyxvo.ai] invalid base64 character at position {position}"
                )
            }
            DecodeError::InvalidPadding => f.write_str("[Lyxvo.ai] invalid base64 padding"),
            DecodeError::NonCanonical => f.write_str("[Lyxvo.ai] non-canonical base64 encoding"),
        }
    }
}

impl std::error::Error for DecodeError {}

fn decode_with(text: &[u8], reverse: &[u8; 256], padded: bool) -> Result<Vec<u8>, DecodeError> {
    let data = if padded {
        if text.len() % 4 != 0 {
            return Err(DecodeError::InvalidLength);
        }
        let padding = text.iter().rev().take_while(|&&byte| byte == b'=').count();
        if padding > 2 {
            return Err(DecodeError::InvalidPadding);
        }
        &text[..text.len() - padding]
    } else {
        if text.contains(&b'=') {
            return Err(DecodeError::InvalidPadding);
        }
        text
    };
    if data.len() % 4 == 1 {
        return Err(DecodeError::InvalidLength);
    }

    let mut values = Vec::with_capacity(data.len());
    for (position, &byte) in data.iter().enumerate() {
        match reverse[usize::from(byte)] {
            INVALID if byte == b'=' => return Err(DecodeError::InvalidPadding),
            INVALID => return Err(DecodeError::InvalidCharacter(position)),
            value => values.push(u32::from(value)),
        }
    }

    let mut out = Vec::with_capacity(values.len() * 3 / 4);
    let mut chunks = values.chunks_exact(4);
    for chunk in &mut chunks {
        let group = chunk[0] << 18 | chunk[1] << 12 | chunk[2] << 6 | chunk[3];
        out.extend_from_slice(&[(group >> 16) as u8, (group >> 8) as u8, group as u8]);
    }
    match *chunks.remainder() {
        [a, b] => {
            if b & 0x0f != 0 {
                return Err(DecodeError::NonCanonical);
            }
            out.push((a << 2 | b >> 4) as u8);
        }
        [a, b, c] => {
            if c & 0x03 != 0 {
                return Err(DecodeError::NonCanonical);
            }
            let group = a << 12 | b << 6 | c;
            out.extend_from_slice(&[(group >> 10) as u8, (group >> 2) as u8]);
        }
        _ => {}
    }
    Ok(out)
}

/// Decodes standard base64 with `=` padding.
pub fn decode(text: impl AsRef<[u8]>) -> Result<Vec<u8>, DecodeError> {
    decode_with(text.as_ref(), &STANDARD_REVERSE, true)
}

/// Decodes URL-safe base64 without padding.
pub fn decode_url(text: impl AsRef<[u8]>) -> Result<Vec<u8>, DecodeError> {
    decode_with(text.as_ref(), &URL_SAFE_REVERSE, false)
}
