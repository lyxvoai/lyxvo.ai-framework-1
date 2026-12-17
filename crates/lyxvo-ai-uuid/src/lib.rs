// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai uuid
//!
//! UUIDs (RFC 9562) for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_uuid::Uuid;
//!
//! let id = Uuid::new_v7();
//! assert_eq!(id.version(), 7);
//! assert_eq!(id.to_string().len(), 36);
//!
//! let parsed: Uuid = "67e55044-10b1-426f-9247-bb680e5fe0c8".parse().unwrap();
//! assert_eq!(parsed.version(), 4);
//! assert_eq!(parsed.simple(), "67e5504410b1426f9247bb680e5fe0c8");
//! ```
//!
//! Version 7 ids sort by creation time, which keeps database indexes
//! compact; ids made by one process are strictly increasing.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;
use std::str::FromStr;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// A 128-bit universally unique identifier.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Uuid([u8; 16]);

/// The variant field of a UUID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Reserved for NCS backward compatibility (`0xxx`).
    Ncs,
    /// The RFC 9562 layout (`10xx`), used by every version this crate makes.
    Rfc9562,
    /// Reserved for Microsoft backward compatibility (`110x`).
    Microsoft,
    /// Reserved for future definition (`111x`), including the max UUID.
    Future,
}

/// Why a string is not a UUID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError;

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Lyxvo.ai] invalid UUID")
    }
}

impl std::error::Error for ParseError {}

const HEX: &[u8; 16] = b"0123456789abcdef";

impl Uuid {
    /// The nil UUID, all zeros.
    pub const NIL: Uuid = Uuid([0; 16]);

    /// The max UUID, all ones.
    pub const MAX: Uuid = Uuid([0xff; 16]);

    /// Creates a UUID from its bytes, without changing them.
    pub const fn from_bytes(bytes: [u8; 16]) -> Uuid {
        Uuid(bytes)
    }

    /// Creates a UUID from a 128-bit number (big-endian byte order).
    pub const fn from_u128(value: u128) -> Uuid {
        Uuid(value.to_be_bytes())
    }

    /// The bytes.
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// The value as a 128-bit number.
    pub const fn as_u128(&self) -> u128 {
        u128::from_be_bytes(self.0)
    }

    /// Returns `true` for the nil UUID.
    pub fn is_nil(&self) -> bool {
        *self == Uuid::NIL
    }

    /// The version number (the high nibble of byte 6).
    pub const fn version(&self) -> u8 {
        self.0[6] >> 4
    }

    /// The variant.
    pub const fn variant(&self) -> Variant {
        match self.0[8] >> 5 {
            0b000..=0b011 => Variant::Ncs,
            0b100 | 0b101 => Variant::Rfc9562,
            0b110 => Variant::Microsoft,
            _ => Variant::Future,
        }
    }

    fn stamped(mut bytes: [u8; 16], version: u8) -> Uuid {
        bytes[6] = (bytes[6] & 0x0f) | (version << 4);
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Uuid(bytes)
    }

    /// A random (version 4) UUID from the OS random source.
    pub fn new_v4() -> Uuid {
        Uuid::stamped(lyxvo_ai_random::array(), 4)
    }

    /// A version 4 UUID from caller-supplied random bytes.
    pub fn from_random_bytes(bytes: [u8; 16]) -> Uuid {
        Uuid::stamped(bytes, 4)
    }

    /// A time-ordered (version 7) UUID for the current time.
    ///
    /// The 48-bit Unix millisecond timestamp is followed by a 12-bit counter
    /// that is re-seeded every millisecond, then 62 random bits. Ids made by
    /// this process never repeat and always increase, even if the clock
    /// stands still or steps back.
    pub fn new_v7() -> Uuid {
        static LAST: Mutex<(u64, u16)> = Mutex::new((0, 0));
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let random: [u8; 16] = lyxvo_ai_random::array();
        let (millis, counter) = {
            let mut last = LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if now > last.0 {
                // Start low so that many ids fit in one millisecond.
                *last = (now, u16::from_be_bytes([random[0], random[1]]) & 0x01ff);
            } else if last.1 < 0x0fff {
                last.1 += 1;
            } else {
                *last = (last.0 + 1, 0);
            }
            *last
        };
        Uuid::from_v7_parts(millis, counter, random)
    }

    /// Builds a version 7 UUID from a millisecond timestamp, a 12-bit counter
    /// and random bytes (the last 8 are used).
    pub fn from_v7_parts(unix_millis: u64, counter: u16, random: [u8; 16]) -> Uuid {
        let mut bytes = random;
        bytes[..6].copy_from_slice(&unix_millis.to_be_bytes()[2..]);
        bytes[6] = ((counter >> 8) & 0x0f) as u8;
        bytes[7] = counter as u8;
        Uuid::stamped(bytes, 7)
    }

    /// For a version 7 UUID, the Unix timestamp in milliseconds.
    pub fn timestamp_millis(&self) -> Option<u64> {
        (self.version() == 7).then(|| {
            let mut bytes = [0u8; 8];
            bytes[2..].copy_from_slice(&self.0[..6]);
            u64::from_be_bytes(bytes)
        })
    }

    /// The 32 hex digits without hyphens.
    pub fn simple(&self) -> String {
        let mut out = String::with_capacity(32);
        for byte in self.0 {
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0xf)]));
        }
        out
    }

    /// The URN form, `urn:uuid:...`.
    pub fn urn(&self) -> String {
        format!("urn:uuid:{self}")
    }

    /// Parses the hyphenated form, the 32-digit simple form, the braced form
    /// `{...}` or the URN form, in any letter case.
    pub fn parse(input: &str) -> Result<Uuid, ParseError> {
        let has_urn = input
            .get(..9)
            .is_some_and(|p| p.eq_ignore_ascii_case("urn:uuid:"));
        let text = if has_urn {
            &input[9..]
        } else if let Some(inner) = input.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            inner
        } else {
            input
        };
        let bytes = text.as_bytes();
        let hyphenated = match bytes.len() {
            36 => true,
            32 => false,
            _ => return Err(ParseError),
        };
        if hyphenated && [8, 13, 18, 23].iter().any(|&i| bytes[i] != b'-') {
            return Err(ParseError);
        }
        let mut digits = bytes
            .iter()
            .enumerate()
            .filter(|&(i, _)| !hyphenated || ![8, 13, 18, 23].contains(&i))
            .map(|(_, &b)| (b as char).to_digit(16).map(|d| d as u8));
        let mut out = [0u8; 16];
        for byte in &mut out {
            let high = digits.next().flatten().ok_or(ParseError)?;
            let low = digits.next().flatten().ok_or(ParseError)?;
            *byte = high << 4 | low;
        }
        Ok(Uuid(out))
    }
}

impl fmt::Display for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = [0u8; 36];
        let mut pos = 0;
        for (index, byte) in self.0.iter().enumerate() {
            if matches!(index, 4 | 6 | 8 | 10) {
                out[pos] = b'-';
                pos += 1;
            }
            out[pos] = HEX[usize::from(byte >> 4)];
            out[pos + 1] = HEX[usize::from(byte & 0xf)];
            pos += 2;
        }
        f.write_str(std::str::from_utf8(&out).map_err(|_| fmt::Error)?)
    }
}

impl fmt::Debug for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Uuid({self})")
    }
}

impl FromStr for Uuid {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Uuid, ParseError> {
        Uuid::parse(input)
    }
}

impl From<[u8; 16]> for Uuid {
    fn from(bytes: [u8; 16]) -> Uuid {
        Uuid(bytes)
    }
}

impl From<Uuid> for [u8; 16] {
    fn from(uuid: Uuid) -> [u8; 16] {
        uuid.0
    }
}
