// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai JWT
//!
//! JSON Web Tokens (RFC 7519) signed with HMAC-SHA256 for Lyxvo.ai, built
//! from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//! Validation is strict by default: the algorithm is fixed to `HS256`
//! (never `none`), `exp` is required, and issuer and audience are checked
//! when configured.
//!
//! ```
//! use lyxvo_ai_jwt::Jwt;
//! use std::time::Duration;
//!
//! let jwt = Jwt::new(b"a secret key of at least 32 bytes!!").issuer("https://lyxvo.ai");
//! let token = jwt.issue("user-42", Duration::from_secs(900));
//!
//! let claims = jwt.verify(&token).unwrap();
//! assert_eq!(claims.get("sub").and_then(|v| v.as_str()), Some("user-42"));
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

pub use lyxvo_ai_json::{Map, Value};
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The shortest key accepted (RFC 7518 requires a key at least as long as the hash).
pub const MIN_KEY_LEN: usize = 32;

/// The longest token accepted.
pub const MAX_TOKEN_LEN: usize = 8 * 1024;

const HEADER: &str = "{\"alg\":\"HS256\",\"typ\":\"JWT\"}";

/// Why a token was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Not three base64url parts of JSON objects, or too long.
    Malformed,
    /// The header names another algorithm or critical extensions.
    Algorithm,
    /// The signature does not match.
    Signature,
    /// `exp` has passed, or is missing.
    Expired,
    /// `nbf` is still in the future.
    NotYetValid,
    /// `iss` is not the configured issuer.
    Issuer,
    /// `aud` does not include the configured audience.
    Audience,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Malformed => "[Lyxvo.ai] malformed JWT",
            Error::Algorithm => "[Lyxvo.ai] JWT uses an unaccepted algorithm",
            Error::Signature => "[Lyxvo.ai] JWT signature does not match",
            Error::Expired => "[Lyxvo.ai] JWT expired or has no expiry",
            Error::NotYetValid => "[Lyxvo.ai] JWT is not valid yet",
            Error::Issuer => "[Lyxvo.ai] JWT issuer not accepted",
            Error::Audience => "[Lyxvo.ai] JWT audience not accepted",
        })
    }
}

impl std::error::Error for Error {}

/// Signs and verifies tokens with one secret key.
#[derive(Clone)]
pub struct Jwt {
    key: Vec<u8>,
    issuer: Option<String>,
    audience: Option<String>,
    leeway: u64,
}

impl fmt::Debug for Jwt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jwt")
            .field("key", &"[hidden]")
            .field("issuer", &self.issuer)
            .field("audience", &self.audience)
            .field("leeway", &self.leeway)
            .finish()
    }
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn decode_object(part: &str) -> Result<Map, Error> {
    let bytes = lyxvo_ai_base64::decode_url(part).map_err(|_| Error::Malformed)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| Error::Malformed)?;
    match lyxvo_ai_json::Parser::new().max_depth(32).parse(text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(Error::Malformed),
    }
}

impl Jwt {
    /// A signer and verifier for `key`, with 60 seconds of clock leeway.
    ///
    /// # Panics
    ///
    /// If the key is shorter than [`MIN_KEY_LEN`] bytes.
    pub fn new(key: &[u8]) -> Jwt {
        assert!(
            key.len() >= MIN_KEY_LEN,
            "[Lyxvo.ai] JWT key must be at least {MIN_KEY_LEN} bytes"
        );
        Jwt {
            key: key.to_vec(),
            issuer: None,
            audience: None,
            leeway: 60,
        }
    }

    /// Sets the issuer: added to issued tokens and required on verify.
    pub fn issuer(mut self, issuer: &str) -> Jwt {
        self.issuer = Some(issuer.to_string());
        self
    }

    /// Sets the audience: added to issued tokens and required on verify.
    pub fn audience(mut self, audience: &str) -> Jwt {
        self.audience = Some(audience.to_string());
        self
    }

    /// How much clock difference to tolerate for `exp` and `nbf`.
    pub fn leeway(mut self, leeway: Duration) -> Jwt {
        self.leeway = leeway.as_secs();
        self
    }

    fn signature(&self, signing_input: &str) -> [u8; 32] {
        lyxvo_ai_hmac::sign(&self.key, signing_input)
    }

    /// Signs arbitrary claims as they are. Prefer [`Jwt::issue`], which sets
    /// the registered claims for you.
    pub fn sign(&self, claims: &Map) -> String {
        let mut token = lyxvo_ai_base64::encode_url(HEADER);
        token.push('.');
        token.push_str(&lyxvo_ai_base64::encode_url(lyxvo_ai_json::to_string(
            &Value::Object(claims.clone()),
        )));
        let signature = self.signature(&token);
        token.push('.');
        token.push_str(&lyxvo_ai_base64::encode_url(signature));
        token
    }

    /// Issues a token for `subject`, valid for `ttl` from now.
    pub fn issue(&self, subject: &str, ttl: Duration) -> String {
        self.issue_with(subject, ttl, Map::new(), SystemTime::now())
    }

    /// Issues a token with extra claims at a given time. `sub`, `iat`,
    /// `exp` and `jti` (and `iss`, `aud` when configured) are set here and
    /// replace any given in `extra`.
    pub fn issue_with(&self, subject: &str, ttl: Duration, extra: Map, now: SystemTime) -> String {
        let now = seconds(now);
        let mut claims = extra;
        if let Some(issuer) = &self.issuer {
            claims.insert("iss", issuer.as_str());
        }
        if let Some(audience) = &self.audience {
            claims.insert("aud", audience.as_str());
        }
        claims.insert("sub", subject);
        claims.insert("iat", now);
        claims.insert("exp", now.saturating_add(ttl.as_secs()));
        claims.insert("jti", lyxvo_ai_random::token(22));
        self.sign(&claims)
    }

    /// Verifies a token now and returns its claims.
    pub fn verify(&self, token: &str) -> Result<Map, Error> {
        self.verify_at(token, SystemTime::now())
    }

    /// Verifies a token at a given time and returns its claims.
    pub fn verify_at(&self, token: &str, now: SystemTime) -> Result<Map, Error> {
        let token = token.trim();
        if token.len() > MAX_TOKEN_LEN {
            return Err(Error::Malformed);
        }
        let mut parts = token.split('.');
        let (Some(header), Some(payload), Some(signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(Error::Malformed);
        };
        let header_map = decode_object(header)?;
        if header_map.get("alg").and_then(Value::as_str) != Some("HS256")
            || header_map.contains_key("crit")
        {
            return Err(Error::Algorithm);
        }
        let signature = lyxvo_ai_base64::decode_url(signature).map_err(|_| Error::Malformed)?;
        let expected = self.signature(&token[..header.len() + 1 + payload.len()]);
        if !lyxvo_ai_hmac::constant_time_eq(&expected, &signature) {
            return Err(Error::Signature);
        }
        let claims = decode_object(payload)?;
        let now = seconds(now);
        let time = |name| {
            claims
                .get(name)
                .map(|v| {
                    v.as_f64()
                        .map(|f| f.max(0.0) as u64)
                        .ok_or(Error::Malformed)
                })
                .transpose()
        };
        match time("exp")? {
            Some(exp) if now <= exp.saturating_add(self.leeway) => {}
            _ => return Err(Error::Expired),
        }
        if time("nbf")?.is_some_and(|nbf| now.saturating_add(self.leeway) < nbf) {
            return Err(Error::NotYetValid);
        }
        if let Some(issuer) = &self.issuer {
            if claims.get("iss").and_then(Value::as_str) != Some(issuer.as_str()) {
                return Err(Error::Issuer);
            }
        }
        if let Some(audience) = &self.audience {
            let ok = match claims.get("aud") {
                Some(Value::String(aud)) => aud == audience,
                Some(Value::Array(list)) => {
                    list.iter().any(|v| v.as_str() == Some(audience.as_str()))
                }
                _ => false,
            };
            if !ok {
                return Err(Error::Audience);
            }
        }
        Ok(claims)
    }
}
