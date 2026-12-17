// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Building the `Set-Cookie` response header.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Why a cookie was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieError {
    /// The name is empty or not an RFC 6265 token.
    InvalidName,
    /// The value contains a character outside RFC 6265 cookie-octets.
    InvalidValue,
    /// The path or domain contains a control character or `;`.
    InvalidAttribute,
    /// A `__Secure-` or `__Host-` cookie breaks the rules of its prefix.
    PrefixRules,
}

impl fmt::Display for CookieError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CookieError::InvalidName => "[Lyxvo.ai] invalid cookie name",
            CookieError::InvalidValue => "[Lyxvo.ai] invalid cookie value",
            CookieError::InvalidAttribute => "[Lyxvo.ai] invalid cookie path or domain",
            CookieError::PrefixRules => "[Lyxvo.ai] cookie breaks the rules of its name prefix",
        })
    }
}

impl std::error::Error for CookieError {}

/// Returns `true` if `name` is a valid cookie name (an RFC 7230 token).
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

/// Returns `true` if `value` only holds RFC 6265 cookie-octets, optionally
/// wrapped in double quotes.
pub fn is_valid_value(value: &str) -> bool {
    let inner = value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value);
    inner
        .bytes()
        .all(|b| matches!(b, 0x21 | 0x23..=0x2b | 0x2d..=0x3a | 0x3c..=0x5b | 0x5d..=0x7e))
}

fn is_valid_attribute(value: &str) -> bool {
    value
        .bytes()
        .all(|b| (0x20..0x7f).contains(&b) && b != b';')
}

/// The `SameSite` attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SameSite {
    /// Sent only with same-site requests.
    Strict,
    /// Sent with same-site requests and top-level navigations.
    Lax,
    /// Sent with every request; requires `Secure`, which is added automatically.
    None,
}

impl SameSite {
    /// The attribute value.
    pub fn as_str(self) -> &'static str {
        match self {
            SameSite::Strict => "Strict",
            SameSite::Lax => "Lax",
            SameSite::None => "None",
        }
    }
}

/// A `Set-Cookie` header value. Its `Display` output is the header value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetCookie {
    name: String,
    value: String,
    path: Option<String>,
    domain: Option<String>,
    max_age: Option<u64>,
    expires: Option<SystemTime>,
    secure: bool,
    http_only: bool,
    same_site: Option<SameSite>,
    partitioned: bool,
}

impl SetCookie {
    /// Creates a cookie.
    ///
    /// # Panics
    ///
    /// Panics if the name or value is invalid; use [`SetCookie::try_new`] for
    /// values that come from outside the program.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        match SetCookie::try_new(name, value) {
            Ok(cookie) => cookie,
            Err(error) => panic!("{error}"),
        }
    }

    /// Creates a cookie, checking the name and value.
    pub fn try_new(name: impl Into<String>, value: impl Into<String>) -> Result<Self, CookieError> {
        let (name, value) = (name.into(), value.into());
        if !is_valid_name(&name) {
            return Err(CookieError::InvalidName);
        }
        if !is_valid_value(&value) {
            return Err(CookieError::InvalidValue);
        }
        Ok(SetCookie {
            name,
            value,
            path: None,
            domain: None,
            max_age: None,
            expires: None,
            secure: false,
            http_only: false,
            same_site: None,
            partitioned: false,
        })
    }

    /// Creates a cookie that tells the browser to delete `name`.
    ///
    /// Use the same path and domain as the cookie being removed.
    pub fn removal(name: impl Into<String>) -> Self {
        let mut cookie = SetCookie::new(name, "");
        cookie.max_age = Some(0);
        cookie.expires = Some(UNIX_EPOCH);
        cookie
    }

    /// Sets the `Path` attribute.
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Sets the `Domain` attribute.
    pub fn domain(mut self, domain: impl Into<String>) -> Self {
        self.domain = Some(domain.into());
        self
    }

    /// Sets the `Max-Age` attribute, in whole seconds.
    pub fn max_age(mut self, max_age: Duration) -> Self {
        self.max_age = Some(max_age.as_secs());
        self
    }

    /// Sets the `Expires` attribute.
    pub fn expires(mut self, at: SystemTime) -> Self {
        self.expires = Some(at);
        self
    }

    /// Adds the `Secure` attribute: sent over HTTPS only.
    pub fn secure(mut self) -> Self {
        self.secure = true;
        self
    }

    /// Adds the `HttpOnly` attribute: hidden from page scripts.
    pub fn http_only(mut self) -> Self {
        self.http_only = true;
        self
    }

    /// Sets the `SameSite` attribute.
    pub fn same_site(mut self, same_site: SameSite) -> Self {
        self.same_site = Some(same_site);
        self
    }

    /// Adds the `Partitioned` attribute (implies `Secure`).
    pub fn partitioned(mut self) -> Self {
        self.partitioned = true;
        self
    }

    /// The cookie name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The cookie value.
    pub fn value(&self) -> &str {
        &self.value
    }

    fn is_secure(&self) -> bool {
        self.secure || self.partitioned || self.same_site == Some(SameSite::None)
    }

    /// Checks the path, domain and the `__Secure-` / `__Host-` prefix rules.
    pub fn validate(&self) -> Result<(), CookieError> {
        let attributes = [self.path.as_deref(), self.domain.as_deref()];
        if attributes.iter().flatten().any(|a| !is_valid_attribute(a)) {
            return Err(CookieError::InvalidAttribute);
        }
        if self.name.starts_with("__Secure-") && !self.is_secure() {
            return Err(CookieError::PrefixRules);
        }
        if self.name.starts_with("__Host-")
            && (!self.is_secure() || self.domain.is_some() || self.path.as_deref() != Some("/"))
        {
            return Err(CookieError::PrefixRules);
        }
        Ok(())
    }
}

impl fmt::Display for SetCookie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}={}", self.name, self.value)?;
        if let Some(path) = &self.path {
            write!(f, "; Path={path}")?;
        }
        if let Some(domain) = &self.domain {
            write!(f, "; Domain={domain}")?;
        }
        if let Some(max_age) = self.max_age {
            write!(f, "; Max-Age={max_age}")?;
        }
        if let Some(expires) = self.expires {
            write!(f, "; Expires={}", lyxvo_ai_http::http_date(expires))?;
        }
        if self.is_secure() {
            f.write_str("; Secure")?;
        }
        if self.http_only {
            f.write_str("; HttpOnly")?;
        }
        if let Some(same_site) = self.same_site {
            write!(f, "; SameSite={}", same_site.as_str())?;
        }
        if self.partitioned {
            f.write_str("; Partitioned")?;
        }
        Ok(())
    }
}
