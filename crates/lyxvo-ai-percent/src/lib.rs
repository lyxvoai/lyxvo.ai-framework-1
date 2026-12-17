// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai percent
//!
//! Percent-encoding (RFC 3986 and the URL standard) with configurable byte
//! sets, built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust
//! standard library.
//!
//! ```
//! use lyxvo_ai_percent::{decode_utf8, encode, COMPONENT, PATH};
//!
//! assert_eq!(encode("Lyxvo.ai docs/v1?", COMPONENT), "Lyxvo.ai%20docs%2Fv1%3F");
//! assert_eq!(encode("/blog/hello world", PATH), "/blog/hello%20world");
//! assert_eq!(decode_utf8("caf%C3%A9").unwrap(), "café");
//! ```
//!
//! Bytes outside ASCII are always encoded. Input that needs no change is
//! returned borrowed, without allocating.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::fmt;
use std::str::Utf8Error;

/// A set of ASCII bytes that are percent-encoded.
///
/// Sets are built at compile time:
///
/// ```
/// use lyxvo_ai_percent::{encode, ByteSet, CONTROLS};
///
/// const SPACES_AND_HASH: ByteSet = CONTROLS.add(b' ').add(b'#');
/// assert_eq!(encode("a b#c", SPACES_AND_HASH), "a%20b%23c");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ByteSet {
    bits: u128,
}

impl ByteSet {
    /// The empty set: only non-ASCII bytes are encoded.
    pub const EMPTY: ByteSet = ByteSet { bits: 0 };

    /// Returns this set with `byte` added. `byte` must be ASCII.
    pub const fn add(self, byte: u8) -> ByteSet {
        assert!(byte < 128, "[Lyxvo.ai] ByteSet only holds ASCII bytes");
        ByteSet {
            bits: self.bits | (1 << byte),
        }
    }

    /// Returns this set with `byte` removed. `byte` must be ASCII.
    pub const fn remove(self, byte: u8) -> ByteSet {
        assert!(byte < 128, "[Lyxvo.ai] ByteSet only holds ASCII bytes");
        ByteSet {
            bits: self.bits & !(1 << byte),
        }
    }

    /// Returns the union of two sets.
    pub const fn union(self, other: ByteSet) -> ByteSet {
        ByteSet {
            bits: self.bits | other.bits,
        }
    }

    /// Returns `true` if `byte` is encoded by this set. Non-ASCII bytes always are.
    pub const fn contains(self, byte: u8) -> bool {
        byte >= 128 || self.bits & (1 << byte) != 0
    }
}

/// C0 control characters and DEL.
pub const CONTROLS: ByteSet = ByteSet {
    bits: 0xffff_ffff | (1 << 127),
};

/// The URL standard fragment set.
pub const FRAGMENT: ByteSet = CONTROLS.add(b' ').add(b'"').add(b'<').add(b'>').add(b'`');

/// The URL standard query set.
pub const QUERY: ByteSet = CONTROLS.add(b' ').add(b'"').add(b'#').add(b'<').add(b'>');

/// The URL standard special-query set (query set plus `'`).
pub const SPECIAL_QUERY: ByteSet = QUERY.add(b'\'');

/// The URL standard path set.
pub const PATH: ByteSet = QUERY.add(b'?').add(b'`').add(b'{').add(b'}');

/// The URL standard userinfo set.
pub const USERINFO: ByteSet = PATH
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'=')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'|');

/// The URL standard component set, for a value placed inside a path segment or query.
pub const COMPONENT: ByteSet = USERINFO.add(b'$').add(b'%').add(b'&').add(b'+').add(b',');

/// Everything except RFC 3986 unreserved characters (`A-Z a-z 0-9 - . _ ~`).
pub const UNRESERVED: ByteSet = {
    let mut set = ByteSet { bits: u128::MAX };
    let mut byte = 0u8;
    while byte < 128 {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            set = set.remove(byte);
        }
        byte += 1;
    }
    set
};

/// Everything except ASCII letters and digits.
pub const NON_ALPHANUMERIC: ByteSet = UNRESERVED.add(b'-').add(b'.').add(b'_').add(b'~');

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Percent-encodes every byte of `input` that is in `set`, using uppercase hex.
///
/// Returns the input borrowed when nothing needs encoding.
pub fn encode(input: &(impl AsRef<[u8]> + ?Sized), set: ByteSet) -> Cow<'_, str> {
    encode_bytes(input.as_ref(), set)
}

fn encode_bytes(input: &[u8], set: ByteSet) -> Cow<'_, str> {
    let Some(first) = input.iter().position(|&b| set.contains(b)) else {
        // Every byte is ASCII, so the input is valid UTF-8.
        return Cow::Borrowed(std::str::from_utf8(input).unwrap_or_default());
    };
    let mut out = String::with_capacity(input.len() + 16);
    for &byte in &input[..first] {
        out.push(char::from(byte));
    }
    push_encoded(&mut out, &input[first..], set);
    Cow::Owned(out)
}

/// Appends the percent-encoded form of `input` to `out`.
pub fn push_encoded(out: &mut String, input: impl AsRef<[u8]>, set: ByteSet) {
    for &byte in input.as_ref() {
        if set.contains(byte) {
            out.push('%');
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0x0f)]));
        } else {
            out.push(char::from(byte));
        }
    }
}

/// Displays `input` percent-encoded with `set`, without building a `String` first.
#[derive(Clone, Copy, Debug)]
pub struct Encoded<'a> {
    input: &'a [u8],
    set: ByteSet,
}

impl<'a> Encoded<'a> {
    /// Wraps `input` for display with `set`.
    pub fn new(input: &'a (impl AsRef<[u8]> + ?Sized), set: ByteSet) -> Self {
        Encoded {
            input: input.as_ref(),
            set,
        }
    }
}

impl fmt::Display for Encoded<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut start = 0;
        for (index, &byte) in self.input.iter().enumerate() {
            if self.set.contains(byte) {
                if start < index {
                    f.write_str(
                        std::str::from_utf8(&self.input[start..index]).unwrap_or_default(),
                    )?;
                }
                let escaped = [
                    b'%',
                    HEX[usize::from(byte >> 4)],
                    HEX[usize::from(byte & 0x0f)],
                ];
                f.write_str(std::str::from_utf8(&escaped).unwrap_or_default())?;
                start = index + 1;
            }
        }
        f.write_str(std::str::from_utf8(&self.input[start..]).unwrap_or_default())
    }
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn escape_at(input: &[u8], index: usize) -> Option<u8> {
    if input.get(index) != Some(&b'%') {
        return None;
    }
    let high = hex_value(*input.get(index + 1)?)?;
    let low = hex_value(*input.get(index + 2)?)?;
    Some(high << 4 | low)
}

/// Decodes `%XX` sequences. Malformed sequences are kept as written.
pub fn decode(input: &(impl AsRef<[u8]> + ?Sized)) -> Cow<'_, [u8]> {
    let input = input.as_ref();
    let Some(first) = (0..input.len()).find(|&i| escape_at(input, i).is_some()) else {
        return Cow::Borrowed(input);
    };
    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(&input[..first]);
    let mut index = first;
    while index < input.len() {
        match escape_at(input, index) {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(input[index]);
                index += 1;
            }
        }
    }
    Cow::Owned(out)
}

/// Decodes `%XX` sequences and checks that the result is UTF-8.
pub fn decode_utf8(input: &str) -> Result<Cow<'_, str>, Utf8Error> {
    match decode(input) {
        Cow::Borrowed(_) => Ok(Cow::Borrowed(input)),
        Cow::Owned(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(Cow::Owned(text)),
            Err(error) => Err(error.utf8_error()),
        },
    }
}

/// Decodes `%XX` sequences, replacing invalid UTF-8 with U+FFFD.
pub fn decode_utf8_lossy(input: &str) -> Cow<'_, str> {
    match decode(input) {
        Cow::Borrowed(_) => Cow::Borrowed(input),
        Cow::Owned(bytes) => Cow::Owned(String::from_utf8_lossy(&bytes).into_owned()),
    }
}
