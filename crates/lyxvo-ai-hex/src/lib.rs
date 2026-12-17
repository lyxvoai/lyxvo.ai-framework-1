// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai hex
//!
//! Strict hexadecimal (base 16) encoding and decoding for Lyxvo.ai, built
//! from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_hex::{decode, encode, encode_upper};
//!
//! assert_eq!(encode(b"Lyxvo.ai"), "4c7978766f2e6169");
//! assert_eq!(encode_upper([0xde, 0xad]), "DEAD");
//! assert_eq!(decode("4C7978766f2e6169").unwrap(), b"Lyxvo.ai");
//! assert!(decode("abc").is_err());
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;

const LOWER: &[u8; 16] = b"0123456789abcdef";
const UPPER: &[u8; 16] = b"0123456789ABCDEF";

fn encode_with(bytes: &[u8], table: &[u8; 16]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(table[usize::from(byte >> 4)] as char);
        out.push(table[usize::from(byte & 0x0f)] as char);
    }
    out
}

/// Encodes bytes as lowercase hex.
pub fn encode(bytes: impl AsRef<[u8]>) -> String {
    encode_with(bytes.as_ref(), LOWER)
}

/// Encodes bytes as uppercase hex.
pub fn encode_upper(bytes: impl AsRef<[u8]>) -> String {
    encode_with(bytes.as_ref(), UPPER)
}

/// Why hex text could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The text has an odd number of characters.
    OddLength,
    /// A character is not `0-9`, `a-f` or `A-F`. Holds its byte position.
    InvalidCharacter(usize),
    /// The output buffer has the wrong size.
    WrongLength,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::OddLength => f.write_str("[Lyxvo.ai] hex text has an odd length"),
            DecodeError::InvalidCharacter(position) => {
                write!(f, "[Lyxvo.ai] invalid hex character at position {position}")
            }
            DecodeError::WrongLength => {
                f.write_str("[Lyxvo.ai] hex text does not fit the output buffer")
            }
        }
    }
}

impl std::error::Error for DecodeError {}

fn value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Decodes hex text, upper or lower case, into `out`, which must be
/// exactly half as long as the text.
pub fn decode_to_slice(text: impl AsRef<[u8]>, out: &mut [u8]) -> Result<(), DecodeError> {
    let text = text.as_ref();
    if text.len() % 2 != 0 {
        return Err(DecodeError::OddLength);
    }
    if out.len() != text.len() / 2 {
        return Err(DecodeError::WrongLength);
    }
    for (index, pair) in text.chunks_exact(2).enumerate() {
        let high = value(pair[0]).ok_or(DecodeError::InvalidCharacter(index * 2))?;
        let low = value(pair[1]).ok_or(DecodeError::InvalidCharacter(index * 2 + 1))?;
        out[index] = (high << 4) | low;
    }
    Ok(())
}

/// Decodes hex text, upper or lower case.
pub fn decode(text: impl AsRef<[u8]>) -> Result<Vec<u8>, DecodeError> {
    let text = text.as_ref();
    if text.len() % 2 != 0 {
        return Err(DecodeError::OddLength);
    }
    let mut out = vec![0u8; text.len() / 2];
    decode_to_slice(text, &mut out)?;
    Ok(out)
}

/// Decodes hex text into a fixed-size array, for example a 32-byte hash.
///
/// ```
/// let key: [u8; 2] = lyxvo_ai_hex::decode_array("beef").unwrap();
/// assert_eq!(key, [0xbe, 0xef]);
/// ```
pub fn decode_array<const N: usize>(text: impl AsRef<[u8]>) -> Result<[u8; N], DecodeError> {
    let mut out = [0u8; N];
    decode_to_slice(text, &mut out)?;
    Ok(out)
}
