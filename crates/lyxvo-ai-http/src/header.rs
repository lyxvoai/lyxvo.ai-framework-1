// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Header names, values and the header map.

use std::borrow::Cow;
use std::fmt;

use crate::error::{Error, ErrorKind};

/// Returns `true` for characters allowed in an HTTP token.
pub(crate) const fn is_token_char(byte: u8) -> bool {
    matches!(byte,
        b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.'
        | b'^' | b'_' | b'`' | b'|' | b'~'
        | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z')
}

/// Returns `true` if `bytes` is a non-empty HTTP token.
pub(crate) fn is_token(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.iter().all(|&byte| is_token_char(byte))
}

/// Returns `true` for bytes allowed in a header value.
const fn is_value_char(byte: u8) -> bool {
    byte == b'\t' || (byte >= 0x20 && byte != 0x7f)
}

/// A header name, stored in lowercase. Names compare case-insensitively.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeaderName(Cow<'static, str>);

macro_rules! header_names {
    ($(($name:ident, $value:literal),)+) => {
        impl HeaderName {
            $(
                #[doc = concat!("`", $value, "`")]
                pub const $name: HeaderName = HeaderName::from_static($value);
            )+
        }
    };
}

header_names! {
    (ACCEPT, "accept"),
    (ACCEPT_ENCODING, "accept-encoding"),
    (ACCEPT_LANGUAGE, "accept-language"),
    (AUTHORIZATION, "authorization"),
    (CACHE_CONTROL, "cache-control"),
    (CONNECTION, "connection"),
    (CONTENT_ENCODING, "content-encoding"),
    (CONTENT_LENGTH, "content-length"),
    (CONTENT_TYPE, "content-type"),
    (COOKIE, "cookie"),
    (DATE, "date"),
    (ETAG, "etag"),
    (EXPECT, "expect"),
    (HOST, "host"),
    (IF_MODIFIED_SINCE, "if-modified-since"),
    (IF_NONE_MATCH, "if-none-match"),
    (LAST_MODIFIED, "last-modified"),
    (LOCATION, "location"),
    (ORIGIN, "origin"),
    (REFERER, "referer"),
    (SERVER, "server"),
    (SET_COOKIE, "set-cookie"),
    (TE, "te"),
    (TRAILER, "trailer"),
    (TRANSFER_ENCODING, "transfer-encoding"),
    (UPGRADE, "upgrade"),
    (USER_AGENT, "user-agent"),
    (VARY, "vary"),
    (X_FORWARDED_FOR, "x-forwarded-for"),
    (X_FORWARDED_PROTO, "x-forwarded-proto"),
}

impl HeaderName {
    /// Parses a header name, converting it to lowercase.
    pub fn new(name: &str) -> Result<HeaderName, Error> {
        Self::from_bytes(name.as_bytes())
    }

    /// Parses a header name from bytes, converting it to lowercase.
    pub fn from_bytes(name: &[u8]) -> Result<HeaderName, Error> {
        if !is_token(name) {
            return Err(Error::new(ErrorKind::InvalidHeaderName));
        }
        let lower: String = name
            .iter()
            .map(|&byte| byte.to_ascii_lowercase() as char)
            .collect();
        Ok(HeaderName(Cow::Owned(lower)))
    }

    /// Creates a header name from a lowercase literal.
    ///
    /// # Panics
    ///
    /// Panics, at compile time in a constant, if `name` is empty, not a
    /// token or not lowercase.
    pub const fn from_static(name: &'static str) -> HeaderName {
        let bytes = name.as_bytes();
        assert!(!bytes.is_empty(), "[Lyxvo.ai] header name is empty");
        let mut index = 0;
        while index < bytes.len() {
            let byte = bytes[index];
            assert!(
                is_token_char(byte) && !byte.is_ascii_uppercase(),
                "[Lyxvo.ai] header name must be a lowercase token"
            );
            index += 1;
        }
        HeaderName(Cow::Borrowed(name))
    }

    /// The lowercase name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for HeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for HeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A header value: visible characters, spaces and tabs, without CR, LF or
/// other control characters.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct HeaderValue(Cow<'static, [u8]>);

impl HeaderValue {
    /// Creates a value from bytes, rejecting control characters.
    /// Surrounding spaces and tabs are removed.
    pub fn from_bytes(value: &[u8]) -> Result<HeaderValue, Error> {
        let value = trim_ows(value);
        if !value.iter().all(|&byte| is_value_char(byte)) {
            return Err(Error::new(ErrorKind::InvalidHeaderValue));
        }
        Ok(HeaderValue(Cow::Owned(value.to_vec())))
    }

    /// Creates a value from a string, rejecting control characters.
    pub fn from_str_value(value: &str) -> Result<HeaderValue, Error> {
        Self::from_bytes(value.as_bytes())
    }

    /// Creates a value from a literal.
    ///
    /// # Panics
    ///
    /// Panics, at compile time in a constant, if `value` contains control
    /// characters or starts or ends with whitespace.
    pub const fn from_static(value: &'static str) -> HeaderValue {
        let bytes = value.as_bytes();
        let mut index = 0;
        while index < bytes.len() {
            assert!(
                is_value_char(bytes[index]),
                "[Lyxvo.ai] header value contains a control character"
            );
            index += 1;
        }
        if !bytes.is_empty() {
            let first = bytes[0];
            let last = bytes[bytes.len() - 1];
            assert!(
                first != b' ' && first != b'\t' && last != b' ' && last != b'\t',
                "[Lyxvo.ai] header value has surrounding whitespace"
            );
        }
        HeaderValue(Cow::Borrowed(bytes))
    }

    /// The raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The value as text, if it is valid UTF-8.
    pub fn to_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }

    /// Iterates over comma-separated elements, trimmed and non-empty.
    pub fn split_list(&self) -> impl Iterator<Item = &[u8]> {
        self.0
            .split(|&byte| byte == b',')
            .map(trim_ows)
            .filter(|item| !item.is_empty())
    }
}

impl From<u64> for HeaderValue {
    fn from(number: u64) -> Self {
        HeaderValue(Cow::Owned(number.to_string().into_bytes()))
    }
}

impl From<usize> for HeaderValue {
    fn from(number: usize) -> Self {
        HeaderValue(Cow::Owned(number.to_string().into_bytes()))
    }
}

impl fmt::Debug for HeaderValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.to_str() {
            Some(text) => fmt::Debug::fmt(text, f),
            None => fmt::Debug::fmt(&self.0, f),
        }
    }
}

/// Removes leading and trailing spaces and tabs.
pub(crate) fn trim_ows(mut bytes: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = bytes {
        bytes = rest;
    }
    while let [rest @ .., b' ' | b'\t'] = bytes {
        bytes = rest;
    }
    bytes
}

/// An ordered list of headers. Lookups ignore case; repeated names keep
/// every value in the order received.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct HeaderMap {
    entries: Vec<(HeaderName, HeaderValue)>,
}

impl HeaderMap {
    /// An empty map.
    pub fn new() -> Self {
        HeaderMap::default()
    }

    /// The first value for `name`.
    pub fn get(&self, name: &str) -> Option<&HeaderValue> {
        self.entries
            .iter()
            .find(|(key, _)| key.as_str().eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    /// Every value for `name`, in order.
    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a HeaderValue> + 'a {
        self.entries
            .iter()
            .filter(move |(key, _)| key.as_str().eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    /// Returns `true` if `name` is present.
    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Number of values for `name`.
    pub fn count(&self, name: &str) -> usize {
        self.get_all(name).count()
    }

    /// Replaces every value of `name` with `value`.
    pub fn insert(&mut self, name: HeaderName, value: HeaderValue) {
        self.remove(name.as_str());
        self.entries.push((name, value));
    }

    /// Adds a value, keeping existing values of the same name.
    pub fn append(&mut self, name: HeaderName, value: HeaderValue) {
        self.entries.push((name, value));
    }

    /// Removes every value of `name`, returning the first one.
    pub fn remove(&mut self, name: &str) -> Option<HeaderValue> {
        let mut first = None;
        self.entries.retain(|(key, value)| {
            if key.as_str().eq_ignore_ascii_case(name) {
                if first.is_none() {
                    first = Some(value.clone());
                }
                false
            } else {
                true
            }
        });
        first
    }

    /// Returns `true` if any comma-separated element of any `name` value
    /// equals `token`, ignoring case. Used for `Connection: close` and
    /// similar list headers.
    pub fn has_token(&self, name: &str, token: &str) -> bool {
        self.get_all(name)
            .flat_map(HeaderValue::split_list)
            .any(|item| item.eq_ignore_ascii_case(token.as_bytes()))
    }

    /// Total number of values.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if there are no headers.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over every name and value, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&HeaderName, &HeaderValue)> {
        self.entries.iter().map(|(name, value)| (name, value))
    }
}

impl fmt::Debug for HeaderMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}
