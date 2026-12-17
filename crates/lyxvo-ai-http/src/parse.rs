// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Incremental, strict parsing of message heads.

use crate::error::{Error, ErrorKind};
use crate::head::{RequestHead, ResponseHead};
use crate::header::{HeaderMap, HeaderName, HeaderValue};
use crate::method::Method;
use crate::status::StatusCode;
use crate::target::{RequestTarget, TargetForm};
use crate::version::Version;

/// Size limits applied while parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest head, request line and headers together, in bytes.
    pub max_head_bytes: usize,
    /// Largest number of header lines.
    pub max_headers: usize,
    /// Longest request target, in bytes.
    pub max_target_bytes: usize,
}

impl Default for Limits {
    /// 32 KiB of head, 100 headers, 8 KiB of target.
    fn default() -> Self {
        Limits {
            max_head_bytes: 32 * 1024,
            max_headers: 100,
            max_target_bytes: 8 * 1024,
        }
    }
}

/// Result of feeding bytes to a parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed<T> {
    /// A complete head was read from the first `consumed` bytes.
    Complete {
        /// The parsed head.
        value: T,
        /// Bytes used, including the blank line. The body starts here.
        consumed: usize,
    },
    /// More bytes are needed. Call again with the same bytes plus more.
    Partial,
}

/// Locates the head: returns the range of its lines (without the final
/// blank line) and the total bytes consumed.
fn find_head(buf: &[u8], max: usize) -> Result<Option<(usize, usize, usize)>, Error> {
    // A server should ignore empty lines before a request line.
    let mut start = 0;
    loop {
        match &buf[start..] {
            [b'\r', b'\n', ..] => start += 2,
            [b'\n', ..] => return Err(Error::new(ErrorKind::InvalidLineEnding)),
            [b'\r'] | [] => {
                return if start >= max {
                    Err(Error::new(ErrorKind::HeadTooLarge))
                } else {
                    Ok(None)
                };
            }
            [b'\r', ..] => return Err(Error::new(ErrorKind::InvalidLineEnding)),
            _ => break,
        }
        if start >= max {
            return Err(Error::new(ErrorKind::HeadTooLarge));
        }
    }

    let mut line_start = start;
    for index in start..buf.len() {
        if index - start >= max {
            return Err(Error::new(ErrorKind::HeadTooLarge));
        }
        match buf[index] {
            b'\n' => {
                if index == start || buf[index - 1] != b'\r' {
                    return Err(Error::new(ErrorKind::InvalidLineEnding));
                }
                if index - 1 == line_start {
                    return Ok(Some((start, line_start, index + 1)));
                }
                line_start = index + 1;
            }
            b'\r' if buf.get(index + 1).is_some_and(|&next| next != b'\n') => {
                return Err(Error::new(ErrorKind::InvalidLineEnding));
            }
            _ => {}
        }
    }
    if buf.len() - start >= max {
        return Err(Error::new(ErrorKind::HeadTooLarge));
    }
    Ok(None)
}

/// Splits head bytes, which end with CRLF, into lines without CRLF.
fn lines(head: &[u8]) -> impl Iterator<Item = &[u8]> {
    let without_last = &head[..head.len() - 2];
    without_last
        .split(|&byte| byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
}

fn parse_headers<'a>(
    lines: impl Iterator<Item = &'a [u8]>,
    max_headers: usize,
) -> Result<HeaderMap, Error> {
    let mut headers = HeaderMap::new();
    for line in lines {
        if matches!(line.first(), Some(b' ' | b'\t')) {
            return Err(Error::new(ErrorKind::ObsoleteLineFolding));
        }
        if headers.len() >= max_headers {
            return Err(Error::new(ErrorKind::TooManyHeaders));
        }
        let colon = line
            .iter()
            .position(|&byte| byte == b':')
            .ok_or_else(|| Error::new(ErrorKind::InvalidHeaderName))?;
        let name = HeaderName::from_bytes(&line[..colon])?;
        let value = HeaderValue::from_bytes(&line[colon + 1..])?;
        headers.append(name, value);
    }
    Ok(headers)
}

/// Parses a request head from the start of `buf`.
///
/// Returns [`Parsed::Partial`] until the blank line that ends the head has
/// arrived. The parser is strict: lines must end with CRLF, header names
/// must be tokens with no space before the colon, folded lines are
/// rejected, HTTP/1.1 needs exactly one `Host`, and body framing must be
/// unambiguous (see [`RequestHead::framing`]).
pub fn parse_request_head(buf: &[u8], limits: &Limits) -> Result<Parsed<RequestHead>, Error> {
    let Some((start, end, consumed)) = find_head(buf, limits.max_head_bytes)? else {
        return Ok(Parsed::Partial);
    };
    let mut lines = lines(&buf[start..end]);
    let request_line = lines.next().unwrap_or_default();

    let mut parts = request_line.split(|&byte| byte == b' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Error::new(ErrorKind::InvalidRequestLine));
    };
    if method.is_empty() || target.is_empty() || version.is_empty() {
        return Err(Error::new(ErrorKind::InvalidRequestLine));
    }
    if target.len() > limits.max_target_bytes {
        return Err(Error::new(ErrorKind::TargetTooLong));
    }

    let method = Method::from_bytes(method)?;
    let version = Version::parse(version)?;
    let target = RequestTarget::parse(target)?;
    let form_ok = match target.form() {
        TargetForm::Asterisk => method == Method::Options,
        TargetForm::Authority => method == Method::Connect,
        TargetForm::Origin | TargetForm::Absolute => method != Method::Connect,
    };
    if !form_ok {
        return Err(Error::new(ErrorKind::InvalidTarget));
    }

    let headers = parse_headers(lines, limits.max_headers)?;
    match headers.count("host") {
        0 if version == Version::Http11 => return Err(Error::new(ErrorKind::MissingHost)),
        0 | 1 => {}
        _ => return Err(Error::new(ErrorKind::DuplicateHost)),
    }

    let head = RequestHead {
        method,
        target,
        version,
        headers,
    };
    head.framing()?;
    Ok(Parsed::Complete {
        value: head,
        consumed,
    })
}

/// Parses a response head from the start of `buf`.
///
/// Call [`ResponseHead::framing`] with the request method to learn how
/// the body is delimited.
pub fn parse_response_head(buf: &[u8], limits: &Limits) -> Result<Parsed<ResponseHead>, Error> {
    let Some((start, end, consumed)) = find_head(buf, limits.max_head_bytes)? else {
        return Ok(Parsed::Partial);
    };
    let mut lines = lines(&buf[start..end]);
    let status_line = lines.next().unwrap_or_default();

    let invalid = || Error::new(ErrorKind::InvalidStatusLine);
    let space = status_line
        .iter()
        .position(|&byte| byte == b' ')
        .ok_or_else(invalid)?;
    let version = Version::parse(&status_line[..space])?;
    let rest = &status_line[space + 1..];

    let code = rest.get(..3).ok_or_else(invalid)?;
    if !code.iter().all(u8::is_ascii_digit) || code[0] == b'0' {
        return Err(Error::new(ErrorKind::InvalidStatusCode));
    }
    let number = code
        .iter()
        .fold(0u16, |total, &digit| total * 10 + u16::from(digit - b'0'));
    let status = StatusCode::new(number).ok_or_else(|| Error::new(ErrorKind::InvalidStatusCode))?;

    let reason = match &rest[3..] {
        [] => None,
        [b' ', reason @ ..] => {
            let value = HeaderValue::from_bytes(reason).map_err(|_| invalid())?;
            let text = String::from_utf8_lossy(value.as_bytes()).into_owned();
            (!text.is_empty()).then_some(text)
        }
        _ => return Err(invalid()),
    };

    let headers = parse_headers(lines, limits.max_headers)?;
    Ok(Parsed::Complete {
        value: ResponseHead {
            version,
            status,
            reason,
            headers,
        },
        consumed,
    })
}
