// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai CSRF
//!
//! Cross-site request forgery protection for Lyxvo.ai, built from scratch
//! by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library. Two layers
//! that work together:
//!
//! 1. [`origin_allowed`] rejects unsafe requests that a browser marks as
//!    coming from another site (`Sec-Fetch-Site`, `Origin`, `Referer`).
//! 2. [`Csrf`] issues signed tokens bound to the session, to put in forms
//!    and check on submit.
//!
//! ```
//! use lyxvo_ai_csrf::Csrf;
//! use std::time::{Duration, SystemTime};
//!
//! let csrf = Csrf::new(b"a secret key of at least 32 bytes!!").max_age(Duration::from_secs(3600));
//! let token = csrf.token("session-42");
//! // <input type="hidden" name="csrf" value="{token}">
//!
//! assert!(csrf.verify("session-42", &token).is_ok());
//! assert!(csrf.verify("session-43", &token).is_err());
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The shortest key accepted.
pub const MIN_KEY_LEN: usize = 32;

const NONCE_LEN: usize = 16;
const TIME_LEN: usize = 8;
const TAG_LEN: usize = 32;
const TOKEN_LEN: usize = NONCE_LEN + TIME_LEN + TAG_LEN;

/// Why a token was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The token is not a token this crate issues.
    Malformed,
    /// The signature does not match this session and key.
    BadSignature,
    /// The token is older than the maximum age.
    Expired,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Malformed => "[Lyxvo.ai] malformed CSRF token",
            Error::BadSignature => "[Lyxvo.ai] CSRF token does not match the session",
            Error::Expired => "[Lyxvo.ai] CSRF token expired",
        })
    }
}

impl std::error::Error for Error {}

/// Issues and checks CSRF tokens with a secret key.
#[derive(Clone)]
pub struct Csrf {
    key: Vec<u8>,
    max_age: Duration,
}

impl fmt::Debug for Csrf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Csrf")
            .field("key", &"[hidden]")
            .field("max_age", &self.max_age)
            .finish()
    }
}

impl Csrf {
    /// A checker with a secret key and a maximum token age of 12 hours.
    ///
    /// # Panics
    ///
    /// If the key is shorter than [`MIN_KEY_LEN`] bytes.
    pub fn new(key: &[u8]) -> Csrf {
        assert!(
            key.len() >= MIN_KEY_LEN,
            "[Lyxvo.ai] CSRF key must be at least {MIN_KEY_LEN} bytes"
        );
        Csrf {
            key: key.to_vec(),
            max_age: Duration::from_secs(12 * 3600),
        }
    }

    /// Sets how long tokens stay valid.
    pub fn max_age(mut self, max_age: Duration) -> Csrf {
        self.max_age = max_age;
        self
    }

    fn tag(&self, session: &str, nonce: &[u8], time: &[u8]) -> [u8; TAG_LEN] {
        lyxvo_ai_hmac::HmacSha256::new(&self.key)
            .chain(b"lyxvo-ai-csrf\0")
            .chain((session.len() as u64).to_be_bytes())
            .chain(session)
            .chain(nonce)
            .chain(time)
            .finalize()
    }

    /// A fresh token for the session, valid from now. Each call gives a
    /// different token, so tokens never repeat across pages.
    pub fn token(&self, session: &str) -> String {
        self.token_at(session, SystemTime::now())
    }

    /// A token issued at a given time, for tests.
    pub fn token_at(&self, session: &str, now: SystemTime) -> String {
        let nonce = lyxvo_ai_random::array::<NONCE_LEN>();
        let time = now
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .to_be_bytes();
        let mut raw = Vec::with_capacity(TOKEN_LEN);
        raw.extend_from_slice(&nonce);
        raw.extend_from_slice(&time);
        raw.extend_from_slice(&self.tag(session, &nonce, &time));
        lyxvo_ai_base64::encode_url(raw)
    }

    /// Checks a token for the session against the current time.
    pub fn verify(&self, session: &str, token: &str) -> Result<(), Error> {
        self.verify_at(session, token, SystemTime::now())
    }

    /// Checks a token against a given time, for tests.
    pub fn verify_at(&self, session: &str, token: &str, now: SystemTime) -> Result<(), Error> {
        if token.len() > 128 {
            return Err(Error::Malformed);
        }
        let raw = lyxvo_ai_base64::decode_url(token.trim()).map_err(|_| Error::Malformed)?;
        if raw.len() != TOKEN_LEN {
            return Err(Error::Malformed);
        }
        let (nonce, rest) = raw.split_at(NONCE_LEN);
        let (time, tag) = rest.split_at(TIME_LEN);
        if !lyxvo_ai_hmac::constant_time_eq(&self.tag(session, nonce, time), tag) {
            return Err(Error::BadSignature);
        }
        let issued = u64::from_be_bytes(time.try_into().expect("eight bytes"));
        let now = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        // Allow a minute of clock difference between servers.
        if issued > now.saturating_add(60) || now.saturating_sub(issued) > self.max_age.as_secs() {
            return Err(Error::Expired);
        }
        Ok(())
    }
}

/// The request headers [`origin_allowed`] looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Request<'a> {
    /// The request method.
    pub method: &'a str,
    /// `Sec-Fetch-Site`.
    pub sec_fetch_site: Option<&'a str>,
    /// `Origin`.
    pub origin: Option<&'a str>,
    /// `Referer`.
    pub referer: Option<&'a str>,
}

/// Whether a request may change state, judged by where the browser says it
/// came from. `allowed` lists this site's origins, such as
/// `https://lyxvo.ai`.
///
/// Safe methods (`GET`, `HEAD`, `OPTIONS`, `TRACE`) always pass. For other
/// methods `Sec-Fetch-Site` decides when present; otherwise `Origin`, then
/// `Referer`, must name an allowed origin. A request with none of the three
/// is refused, so non-browser clients should send `Origin`.
pub fn origin_allowed(request: &Request<'_>, allowed: &[&str]) -> bool {
    if matches!(request.method, "GET" | "HEAD" | "OPTIONS" | "TRACE") {
        return true;
    }
    if let Some(site) = request.sec_fetch_site {
        match site.trim() {
            "same-origin" | "none" => return true,
            "same-site" | "cross-site" => return false,
            _ => {}
        }
    }
    let is_allowed = |origin: &str| {
        allowed
            .iter()
            .any(|a| a.trim_end_matches('/').eq_ignore_ascii_case(origin))
    };
    if let Some(origin) = request.origin.map(str::trim).filter(|o| *o != "null") {
        return is_allowed(origin);
    }
    if let Some(referer) = request.referer {
        // The origin is the scheme, host and port: everything before the
        // first '/' after "://".
        if let Some((scheme, rest)) = referer.trim().split_once("://") {
            let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            return is_allowed(&format!("{scheme}://{host}"));
        }
    }
    false
}
