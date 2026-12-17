// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai form
//!
//! Parsing and serialization of `application/x-www-form-urlencoded` data,
//! the format of HTML form posts and URL query strings, built from scratch
//! by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_form::{parse, Serializer};
//!
//! let pairs: Vec<_> = parse("q=lyxvo.ai+docs&page=2&tag=rust&tag=web").collect();
//! assert_eq!(pairs[0], ("q".into(), "lyxvo.ai docs".into()));
//!
//! let body = Serializer::new()
//!     .append("name", "PT LYXVO DIGITAL TEKNOLOGI")
//!     .append("site", "https://lyxvo.ai")
//!     .finish();
//! assert_eq!(body, "name=PT+LYXVO+DIGITAL+TEKNOLOGI&site=https%3A%2F%2Flyxvo.ai");
//! ```
//!
//! Decoding follows the URL standard: `+` is a space, malformed `%`
//! sequences are kept, and invalid UTF-8 becomes U+FFFD.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::borrow::Cow;

use lyxvo_ai_percent::{ByteSet, COMPONENT, push_encoded};

/// Bytes encoded in form values: the URL standard component set plus
/// `! ' ( ) ~`. Spaces are written as `+`.
pub const FORM: ByteSet = COMPONENT.add(b'!').add(b'\'').add(b'(').add(b')').add(b'~');

/// Decodes one form-encoded name or value.
pub fn decode(input: &str) -> Cow<'_, str> {
    if input.contains('+') {
        let spaced = input.replace('+', " ");
        Cow::Owned(lyxvo_ai_percent::decode_utf8_lossy(&spaced).into_owned())
    } else {
        lyxvo_ai_percent::decode_utf8_lossy(input)
    }
}

/// Appends the form-encoded form of `input` to `out`.
pub fn push(out: &mut String, input: &str) {
    for (index, part) in input.split(' ').enumerate() {
        if index > 0 {
            out.push('+');
        }
        push_encoded(out, part, FORM);
    }
}

/// Encodes one name or value.
pub fn encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    push(&mut out, input);
    out
}

/// Iterator over decoded name-value pairs, returned by [`parse`].
#[derive(Clone, Debug)]
pub struct Parse<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Parse<'a> {
    type Item = (Cow<'a, str>, Cow<'a, str>);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.rest.is_empty() {
                return None;
            }
            let (pair, rest) = self.rest.split_once('&').unwrap_or((self.rest, ""));
            self.rest = rest;
            if pair.is_empty() {
                continue;
            }
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            return Some((decode(name), decode(value)));
        }
    }
}

/// Parses form data or a query string (without the leading `?`) into
/// name-value pairs, in order. Empty pairs (`&&`) are skipped; a pair
/// without `=` has an empty value.
pub fn parse(input: &str) -> Parse<'_> {
    Parse { rest: input }
}

/// Returns the first value for `name`, if any.
pub fn get<'a>(input: &'a str, name: &str) -> Option<Cow<'a, str>> {
    parse(input).find(|(n, _)| n == name).map(|(_, v)| v)
}

/// Returns every value for `name`, in order.
pub fn get_all<'a>(input: &'a str, name: &str) -> Vec<Cow<'a, str>> {
    parse(input)
        .filter(|(n, _)| n == name)
        .map(|(_, v)| v)
        .collect()
}

/// Builds form-encoded data one pair at a time.
#[derive(Clone, Debug, Default)]
pub struct Serializer {
    out: String,
}

impl Serializer {
    /// Creates an empty serializer.
    pub fn new() -> Self {
        Serializer::default()
    }

    /// Continues after existing encoded data, such as an existing query string.
    pub fn from_encoded(existing: impl Into<String>) -> Self {
        Serializer {
            out: existing.into(),
        }
    }

    /// Appends a name-value pair.
    pub fn append(mut self, name: &str, value: &str) -> Self {
        self.push(name, value);
        self
    }

    /// Appends a name-value pair in place.
    pub fn push(&mut self, name: &str, value: &str) -> &mut Self {
        if !self.out.is_empty() {
            self.out.push('&');
        }
        push(&mut self.out, name);
        self.out.push('=');
        push(&mut self.out, value);
        self
    }

    /// Appends every pair from an iterator.
    pub fn extend<N, V>(mut self, pairs: impl IntoIterator<Item = (N, V)>) -> Self
    where
        N: AsRef<str>,
        V: AsRef<str>,
    {
        for (name, value) in pairs {
            self.push(name.as_ref(), value.as_ref());
        }
        self
    }

    /// Returns `true` if nothing has been written.
    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }

    /// Returns the encoded data.
    pub fn finish(self) -> String {
        self.out
    }
}

/// Encodes pairs into form data in one call.
pub fn serialize<N, V>(pairs: impl IntoIterator<Item = (N, V)>) -> String
where
    N: AsRef<str>,
    V: AsRef<str>,
{
    Serializer::new().extend(pairs).finish()
}
