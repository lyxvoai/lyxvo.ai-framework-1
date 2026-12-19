// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai Cache-Control
//!
//! Builds and parses the `Cache-Control` header (RFC 9111, section 5.2,
//! and RFC 8246 / RFC 5861 extensions) for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_cache_control::CacheControl;
//!
//! // Fingerprinted assets such as /assets/app.3f9a1c.js never change.
//! assert_eq!(CacheControl::immutable().to_string(), "public, max-age=31536000, immutable");
//!
//! // Pages: shared caches keep them a minute and may serve stale while refreshing.
//! let page = CacheControl::new().public().max_age(0).s_maxage(60).stale_while_revalidate(300);
//! assert_eq!(page.to_string(), "public, max-age=0, s-maxage=60, stale-while-revalidate=300");
//!
//! let parsed = CacheControl::parse("no-cache, max-age=\"5\", x-lyxvo-ai").unwrap();
//! assert!(parsed.is_no_cache());
//! assert_eq!(parsed.get_max_age(), Some(5));
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;

/// One year, the longest `max-age` caches are expected to honour.
pub const ONE_YEAR: u32 = 31_536_000;

/// Why a `Cache-Control` value could not be parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Lyxvo.ai] invalid Cache-Control value")
    }
}

impl std::error::Error for Error {}

/// A set of cache directives, in the order they were added or parsed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheControl {
    directives: Vec<(String, Option<String>)>,
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

impl CacheControl {
    /// No directives.
    pub fn new() -> CacheControl {
        CacheControl::default()
    }

    /// `no-store`: for private data such as account pages and API tokens.
    pub fn private_data() -> CacheControl {
        CacheControl::new().no_store()
    }

    /// `no-cache`: caches may keep the response but must check it with the
    /// server (with an `ETag`, usually a cheap `304`) before each use.
    pub fn revalidate() -> CacheControl {
        CacheControl::new().no_cache()
    }

    /// `public, max-age=31536000, immutable`: for fingerprinted assets.
    pub fn immutable() -> CacheControl {
        CacheControl::new()
            .public()
            .max_age(ONE_YEAR)
            .flag("immutable")
    }

    fn set(mut self, name: &str, value: Option<String>) -> CacheControl {
        if let Some(existing) = self.directives.iter_mut().find(|(n, _)| n == name) {
            existing.1 = value;
        } else {
            self.directives.push((name.to_string(), value));
        }
        self
    }

    fn seconds(self, name: &str, seconds: u32) -> CacheControl {
        self.set(name, Some(seconds.to_string()))
    }

    fn flag(self, name: &str) -> CacheControl {
        self.set(name, None)
    }

    /// `public`: shared caches may store it, even with `Authorization`.
    pub fn public(self) -> CacheControl {
        self.flag("public")
    }

    /// `private`: only the browser may store it.
    pub fn private(self) -> CacheControl {
        self.flag("private")
    }

    /// `no-cache`: revalidate before every use.
    pub fn no_cache(self) -> CacheControl {
        self.flag("no-cache")
    }

    /// `no-store`: never store it.
    pub fn no_store(self) -> CacheControl {
        self.flag("no-store")
    }

    /// `no-transform`: intermediaries must not change the body.
    pub fn no_transform(self) -> CacheControl {
        self.flag("no-transform")
    }

    /// `must-revalidate`: never serve it stale.
    pub fn must_revalidate(self) -> CacheControl {
        self.flag("must-revalidate")
    }

    /// `immutable`: it will not change while fresh (RFC 8246).
    pub fn with_immutable(self) -> CacheControl {
        self.flag("immutable")
    }

    /// `max-age`: fresh for this many seconds.
    pub fn max_age(self, seconds: u32) -> CacheControl {
        self.seconds("max-age", seconds)
    }

    /// `s-maxage`: freshness for shared caches and CDNs.
    pub fn s_maxage(self, seconds: u32) -> CacheControl {
        self.seconds("s-maxage", seconds)
    }

    /// `stale-while-revalidate`: may be served stale while it is refreshed
    /// in the background (RFC 5861).
    pub fn stale_while_revalidate(self, seconds: u32) -> CacheControl {
        self.seconds("stale-while-revalidate", seconds)
    }

    /// `stale-if-error`: may be served stale when the server fails (RFC 5861).
    pub fn stale_if_error(self, seconds: u32) -> CacheControl {
        self.seconds("stale-if-error", seconds)
    }

    /// Any other directive, such as a CDN-specific one.
    ///
    /// # Panics
    ///
    /// If `name` is not an HTTP token.
    pub fn directive(self, name: &str, value: Option<&str>) -> CacheControl {
        assert!(is_token(name), "[Lyxvo.ai] invalid directive name: {name}");
        self.set(&name.to_ascii_lowercase(), value.map(String::from))
    }

    /// Parses a `Cache-Control` value. Names are lowercased; quoted values
    /// are unquoted. A repeated directive keeps its first value.
    pub fn parse(text: &str) -> Result<CacheControl, Error> {
        let mut out = CacheControl::new();
        let bytes = text.as_bytes();
        let mut i = 0;
        loop {
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b',') {
                i += 1;
            }
            if i == bytes.len() {
                return Ok(out);
            }
            let start = i;
            while i < bytes.len() && !matches!(bytes[i], b'=' | b',' | b' ' | b'\t') {
                i += 1;
            }
            let name = text[start..i].to_ascii_lowercase();
            if !is_token(&name) {
                return Err(Error);
            }
            let mut value = None;
            if i < bytes.len() && bytes[i] == b'=' {
                i += 1;
                if i < bytes.len() && bytes[i] == b'"' {
                    i += 1;
                    let mut quoted = String::new();
                    loop {
                        match bytes.get(i) {
                            None => return Err(Error),
                            Some(b'"') => break,
                            Some(b'\\') => {
                                i += 1;
                                let c = text[i..].chars().next().ok_or(Error)?;
                                quoted.push(c);
                                i += c.len_utf8();
                                continue;
                            }
                            Some(_) => {
                                let c = text[i..].chars().next().ok_or(Error)?;
                                quoted.push(c);
                                i += c.len_utf8();
                                continue;
                            }
                        }
                    }
                    i += 1;
                    value = Some(quoted);
                } else {
                    let start = i;
                    while i < bytes.len() && !matches!(bytes[i], b',' | b' ' | b'\t') {
                        i += 1;
                    }
                    let token = &text[start..i];
                    if !is_token(token) {
                        return Err(Error);
                    }
                    value = Some(token.to_string());
                }
            }
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                i += 1;
            }
            if i < bytes.len() && bytes[i] != b',' {
                return Err(Error);
            }
            if !out.directives.iter().any(|(n, _)| *n == name) {
                out.directives.push((name, value));
            }
        }
    }

    /// Whether the directive is present.
    pub fn has(&self, name: &str) -> bool {
        self.directives
            .iter()
            .any(|(n, _)| n.eq_ignore_ascii_case(name))
    }

    /// A directive's value, if it has one.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.directives
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .and_then(|(_, v)| v.as_deref())
    }

    fn get_seconds(&self, name: &str) -> Option<u32> {
        // Values too large for u32 are capped, as RFC 9111 advises.
        self.get(name)
            .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            .map(|v| v.parse().unwrap_or(u32::MAX))
    }

    /// `max-age` in seconds.
    pub fn get_max_age(&self) -> Option<u32> {
        self.get_seconds("max-age")
    }

    /// `s-maxage` in seconds.
    pub fn get_s_maxage(&self) -> Option<u32> {
        self.get_seconds("s-maxage")
    }

    /// Whether `no-cache` is present.
    pub fn is_no_cache(&self) -> bool {
        self.has("no-cache")
    }

    /// Whether `no-store` is present.
    pub fn is_no_store(&self) -> bool {
        self.has("no-store")
    }

    /// How long a shared cache (CDN or proxy) may treat the response as
    /// fresh, or `None` if it must not store it at all.
    pub fn shared_lifetime(&self) -> Option<u32> {
        if self.has("no-store") || self.has("private") {
            return None;
        }
        if self.has("no-cache") {
            return Some(0);
        }
        self.get_s_maxage().or(self.get_max_age())
    }

    /// The directives in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        self.directives
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_deref()))
    }
}

impl fmt::Display for CacheControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (name, value)) in self.directives.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(name)?;
            if let Some(value) = value {
                if is_token(value) {
                    write!(f, "={value}")?;
                } else {
                    f.write_str("=\"")?;
                    for c in value.chars() {
                        if c == '"' || c == '\\' {
                            f.write_str("\\")?;
                        }
                        write!(f, "{c}")?;
                    }
                    f.write_str("\"")?;
                }
            }
        }
        Ok(())
    }
}
