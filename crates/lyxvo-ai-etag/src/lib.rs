// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai ETag
//!
//! Entity tags and conditional requests (RFC 9110, section 13) for
//! Lyxvo.ai, built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust
//! standard library. A page that has not changed is answered with
//! `304 Not Modified` and no body, and an edit based on an old version is
//! refused with `412 Precondition Failed`.
//!
//! ```
//! use lyxvo_ai_etag::{Conditions, ETag, Outcome};
//!
//! let page = b"<h1>Lyxvo.ai</h1>";
//! let etag = ETag::from_content(page);
//!
//! // The browser sends back the tag it has.
//! let conditions = Conditions { if_none_match: Some(&etag.to_string()), ..Conditions::default() };
//! assert_eq!(conditions.evaluate("GET", Some(&etag), None), Outcome::NotModified);
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// An entity tag: an opaque version identifier for a representation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ETag {
    weak: bool,
    tag: String,
}

/// Why an entity tag could not be parsed or built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Lyxvo.ai] invalid entity tag")
    }
}

impl std::error::Error for Error {}

fn is_etagc(byte: u8) -> bool {
    byte == 0x21 || (0x23..=0x7e).contains(&byte) || byte >= 0x80
}

impl ETag {
    /// A strong tag: the representation is byte-for-byte the same.
    pub fn strong(tag: impl Into<String>) -> Result<ETag, Error> {
        ETag::build(false, tag.into())
    }

    /// A weak tag: the representation is equivalent, not identical.
    pub fn weak(tag: impl Into<String>) -> Result<ETag, Error> {
        ETag::build(true, tag.into())
    }

    fn build(weak: bool, tag: String) -> Result<ETag, Error> {
        if tag.bytes().all(is_etagc) {
            Ok(ETag { weak, tag })
        } else {
            Err(Error)
        }
    }

    /// A strong tag from the content itself: 128 bits of its SHA-256 in
    /// URL-safe base64. The same bytes always give the same tag, on every
    /// server.
    pub fn from_content(content: impl AsRef<[u8]>) -> ETag {
        let digest = lyxvo_ai_sha256::digest(content);
        ETag {
            weak: false,
            tag: lyxvo_ai_base64::encode_url(&digest[..16]),
        }
    }

    /// A weak tag from a file's size and modification time, which is cheap
    /// to compute for static files.
    pub fn from_metadata(len: u64, modified: SystemTime) -> ETag {
        let since = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
        ETag {
            weak: true,
            tag: format!("{len:x}-{:x}.{:x}", since.as_secs(), since.subsec_nanos()),
        }
    }

    /// Parses a single tag such as `"abc"` or `W/"abc"`.
    pub fn parse(text: &str) -> Result<ETag, Error> {
        match parse_one(text.trim())? {
            (etag, "") => Ok(etag),
            _ => Err(Error),
        }
    }

    /// Whether this is a weak tag.
    pub fn is_weak(&self) -> bool {
        self.weak
    }

    /// The opaque tag, without quotes or `W/`.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Strong comparison: both strong and equal (used by `If-Match` and `If-Range`).
    pub fn strong_eq(&self, other: &ETag) -> bool {
        !self.weak && !other.weak && self.tag == other.tag
    }

    /// Weak comparison: equal tags, weak or not (used by `If-None-Match`).
    pub fn weak_eq(&self, other: &ETag) -> bool {
        self.tag == other.tag
    }
}

impl fmt::Display for ETag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.weak {
            f.write_str("W/")?;
        }
        write!(f, "\"{}\"", self.tag)
    }
}

fn parse_one(text: &str) -> Result<(ETag, &str), Error> {
    let (weak, rest) = match text.strip_prefix("W/") {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let rest = rest.strip_prefix('"').ok_or(Error)?;
    let end = rest.find('"').ok_or(Error)?;
    let etag = ETag::build(weak, rest[..end].to_string())?;
    Ok((etag, &rest[end + 1..]))
}

/// A parsed `If-Match` or `If-None-Match` value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagList {
    /// `*`: any current representation.
    Any,
    /// A list of tags.
    Tags(Vec<ETag>),
}

impl TagList {
    /// Parses `*` or a comma-separated list of tags. Empty list elements are
    /// skipped, as RFC 9110 allows.
    pub fn parse(text: &str) -> Result<TagList, Error> {
        let text = text.trim();
        if text == "*" {
            return Ok(TagList::Any);
        }
        let mut tags = Vec::new();
        let mut rest = text;
        loop {
            rest = rest.trim_start_matches([' ', '\t', ',']);
            if rest.is_empty() {
                break;
            }
            let (tag, after) = parse_one(rest)?;
            tags.push(tag);
            let after = after.trim_start_matches([' ', '\t']);
            if !after.is_empty() && !after.starts_with(',') {
                return Err(Error);
            }
            rest = after;
        }
        if tags.is_empty() {
            Err(Error)
        } else {
            Ok(TagList::Tags(tags))
        }
    }
}

/// The conditional request headers, as their raw values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conditions<'a> {
    /// `If-Match`.
    pub if_match: Option<&'a str>,
    /// `If-None-Match`.
    pub if_none_match: Option<&'a str>,
    /// `If-Modified-Since`.
    pub if_modified_since: Option<&'a str>,
    /// `If-Unmodified-Since`.
    pub if_unmodified_since: Option<&'a str>,
}

/// What to do with a conditional request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Handle the request normally.
    Proceed,
    /// Answer `304 Not Modified` with the `ETag`, `Cache-Control`, `Vary`,
    /// `Expires` and `Date` headers but no body.
    NotModified,
    /// Answer `412 Precondition Failed`.
    PreconditionFailed,
}

fn truncate(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Conditions<'_> {
    /// Evaluates the conditions in the order RFC 9110, section 13.2.2 sets,
    /// for a resource whose current state has `etag` and `last_modified`
    /// (`None` when the resource does not exist or has none).
    ///
    /// Invalid header values are ignored, as the RFC requires for dates.
    pub fn evaluate(
        &self,
        method: &str,
        etag: Option<&ETag>,
        last_modified: Option<SystemTime>,
    ) -> Outcome {
        let safe = method == "GET" || method == "HEAD";
        // 1. If-Match
        if let Some(value) = self.if_match {
            let matched = match TagList::parse(value) {
                Ok(TagList::Any) => etag.is_some(),
                Ok(TagList::Tags(tags)) => {
                    etag.is_some_and(|current| tags.iter().any(|t| t.strong_eq(current)))
                }
                Err(_) => false,
            };
            if !matched {
                return Outcome::PreconditionFailed;
            }
        } else if let (Some(value), Some(modified)) = (self.if_unmodified_since, last_modified) {
            // 2. If-Unmodified-Since, only without If-Match
            if lyxvo_ai_httpdate::parse(value)
                .is_ok_and(|since| truncate(modified) > truncate(since))
            {
                return Outcome::PreconditionFailed;
            }
        }
        // 3. If-None-Match
        if let Some(value) = self.if_none_match {
            let matched = match TagList::parse(value) {
                Ok(TagList::Any) => etag.is_some(),
                Ok(TagList::Tags(tags)) => {
                    etag.is_some_and(|current| tags.iter().any(|t| t.weak_eq(current)))
                }
                Err(_) => false,
            };
            if matched {
                return if safe {
                    Outcome::NotModified
                } else {
                    Outcome::PreconditionFailed
                };
            }
        } else if let (true, Some(value), Some(modified)) =
            (safe, self.if_modified_since, last_modified)
        {
            // 4. If-Modified-Since, only for GET and HEAD without If-None-Match
            if lyxvo_ai_httpdate::parse(value)
                .is_ok_and(|since| truncate(modified) <= truncate(since))
            {
                return Outcome::NotModified;
            }
        }
        Outcome::Proceed
    }
}

/// Whether an `If-Range` value still matches, so a range request may be
/// served as `206 Partial Content`. Otherwise send the whole representation.
///
/// A tag must match strongly; a date must equal `last_modified` exactly.
pub fn if_range_matches(
    value: &str,
    etag: Option<&ETag>,
    last_modified: Option<SystemTime>,
) -> bool {
    let value = value.trim();
    if value.starts_with('"') || value.starts_with("W/") {
        return match (ETag::parse(value), etag) {
            (Ok(given), Some(current)) => given.strong_eq(current),
            _ => false,
        };
    }
    match (lyxvo_ai_httpdate::parse(value), last_modified) {
        (Ok(date), Some(modified)) => truncate(date) == truncate(modified),
        _ => false,
    }
}
