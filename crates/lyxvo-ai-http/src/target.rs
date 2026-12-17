// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Request targets and percent-decoding.

use std::fmt;

use crate::error::{Error, ErrorKind};

/// The four forms of a request target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetForm {
    /// `/path?query`, used by almost every request.
    Origin,
    /// `http://host/path?query`, sent to proxies.
    Absolute,
    /// `host:port`, only with `CONNECT`.
    Authority,
    /// `*`, only with `OPTIONS`.
    Asterisk,
}

/// A validated request target.
#[derive(Clone, PartialEq, Eq)]
pub struct RequestTarget {
    raw: String,
    form: TargetForm,
    path_start: usize,
    path_end: usize,
}

/// Characters allowed in a request target, besides `%XX` escapes.
fn is_target_char(byte: u8) -> bool {
    matches!(byte,
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9'
        | b'-' | b'.' | b'_' | b'~'
        | b':' | b'/' | b'?' | b'@' | b'[' | b']'
        | b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'=')
}

fn validate_chars(bytes: &[u8]) -> Result<(), Error> {
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let valid = bytes
                    .get(index + 1..index + 3)
                    .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit));
                if !valid {
                    return Err(Error::new(ErrorKind::InvalidTarget));
                }
                index += 3;
            }
            byte if is_target_char(byte) => index += 1,
            _ => return Err(Error::new(ErrorKind::InvalidTarget)),
        }
    }
    Ok(())
}

impl RequestTarget {
    /// Parses and validates a request target.
    pub fn parse(bytes: &[u8]) -> Result<RequestTarget, Error> {
        if bytes.is_empty() {
            return Err(Error::new(ErrorKind::InvalidTarget));
        }
        validate_chars(bytes)?;
        // validate_chars only accepts ASCII.
        let raw = String::from_utf8_lossy(bytes).into_owned();

        if raw == "*" {
            return Ok(RequestTarget {
                path_start: 0,
                path_end: 1,
                raw,
                form: TargetForm::Asterisk,
            });
        }

        let query_start = raw.find('?');
        let before_query = query_start.unwrap_or(raw.len());

        if raw.starts_with('/') {
            return Ok(RequestTarget {
                raw,
                form: TargetForm::Origin,
                path_start: 0,
                path_end: before_query,
            });
        }

        if let Some(scheme_end) = raw.find("://") {
            let scheme = &raw[..scheme_end];
            let scheme_ok = scheme
                .bytes()
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic())
                && scheme
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'));
            let authority_start = scheme_end + 3;
            if !scheme_ok || authority_start > before_query {
                return Err(Error::new(ErrorKind::InvalidTarget));
            }
            let path_start = raw[authority_start..before_query]
                .find('/')
                .map_or(before_query, |offset| authority_start + offset);
            if path_start == authority_start {
                return Err(Error::new(ErrorKind::InvalidTarget));
            }
            return Ok(RequestTarget {
                raw,
                form: TargetForm::Absolute,
                path_start,
                path_end: before_query,
            });
        }

        // Authority form: host:port, no path or query.
        if query_start.is_none() && !raw.contains('/') && raw.contains(':') {
            let length = raw.len();
            return Ok(RequestTarget {
                raw,
                form: TargetForm::Authority,
                path_start: length,
                path_end: length,
            });
        }

        Err(Error::new(ErrorKind::InvalidTarget))
    }

    /// The target exactly as received.
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Which form the target uses.
    pub fn form(&self) -> TargetForm {
        self.form
    }

    /// The path, still percent-encoded. `/` when an absolute target has no
    /// path; empty for authority targets; `*` for the asterisk target.
    pub fn path(&self) -> &str {
        if self.form == TargetForm::Absolute && self.path_start == self.path_end {
            return "/";
        }
        &self.raw[self.path_start..self.path_end]
    }

    /// The query after `?`, still percent-encoded.
    pub fn query(&self) -> Option<&str> {
        match self.form {
            TargetForm::Origin | TargetForm::Absolute if self.path_end < self.raw.len() => {
                Some(&self.raw[self.path_end + 1..])
            }
            _ => None,
        }
    }

    /// The `host[:port]` of an absolute or authority target.
    pub fn authority(&self) -> Option<&str> {
        match self.form {
            TargetForm::Absolute => {
                let start = self.raw.find("://").map(|index| index + 3)?;
                let end = if self.path_start == self.path_end {
                    self.path_end
                } else {
                    self.path_start
                };
                Some(&self.raw[start..end])
            }
            TargetForm::Authority => Some(&self.raw),
            _ => None,
        }
    }
}

impl fmt::Debug for RequestTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.raw, f)
    }
}

impl fmt::Display for RequestTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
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

/// Decodes `%XX` escapes. Returns `None` for a malformed escape.
///
/// `+` is left as is: it only means a space in form bodies and queries,
/// which their own decoders handle.
///
/// ```
/// assert_eq!(lyxvo_ai_http::percent_decode("/caf%C3%A9").unwrap(), "/café".as_bytes());
/// assert!(lyxvo_ai_http::percent_decode("/bad%2").is_none());
/// ```
pub fn percent_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = hex_value(*bytes.get(index + 1)?)?;
            let low = hex_value(*bytes.get(index + 2)?)?;
            out.push(high << 4 | low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    Some(out)
}
