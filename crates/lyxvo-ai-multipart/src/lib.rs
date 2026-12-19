// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai multipart
//!
//! `multipart/form-data` (RFC 7578) for Lyxvo.ai file uploads, built from
//! scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//! Parts borrow from the request body, so files are never copied.
//!
//! ```
//! use lyxvo_ai_multipart::{Builder, Limits, boundary, parse};
//!
//! let form = Builder::new()
//!     .text("title", "Lyxvo.ai launch")
//!     .file("photo", "launch.png", "image/png", &[0x89, b'P', b'N', b'G']);
//! let content_type = form.content_type();
//! let body = form.finish();
//!
//! let parts = parse(&body, boundary(&content_type).unwrap(), Limits::default()).unwrap();
//! assert_eq!(parts[0].name, "title");
//! assert_eq!(parts[0].text(), Some("Lyxvo.ai launch"));
//! assert_eq!(parts[1].filename.as_deref(), Some("launch.png"));
//! assert_eq!(parts[1].data, &[0x89, b'P', b'N', b'G']);
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;

/// Limits that protect the server from hostile bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Most parts in one body.
    pub max_parts: usize,
    /// Most bytes in one part's header block.
    pub max_header_bytes: usize,
    /// Most bytes in one part's data.
    pub max_part_bytes: usize,
}

impl Default for Limits {
    /// 100 parts, 8 KiB of headers per part, 32 MiB per part.
    fn default() -> Limits {
        Limits {
            max_parts: 100,
            max_header_bytes: 8 * 1024,
            max_part_bytes: 32 << 20,
        }
    }
}

/// Why a body could not be parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The body is not valid multipart data; the text says what is wrong.
    Invalid(&'static str),
    /// A limit was exceeded.
    TooLarge(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Invalid(what) => write!(f, "[Lyxvo.ai] invalid multipart body: {what}"),
            Error::TooLarge(what) => write!(f, "[Lyxvo.ai] multipart body too large: {what}"),
        }
    }
}

impl std::error::Error for Error {}

/// One form field or file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part<'a> {
    /// The field name from `Content-Disposition`.
    pub name: String,
    /// The file name, for file fields. It comes from the client: never use
    /// it as a path without cleaning it.
    pub filename: Option<String>,
    /// The part's `Content-Type`, if sent.
    pub content_type: Option<String>,
    /// All headers of the part, names lowercased.
    pub headers: Vec<(String, String)>,
    /// The data.
    pub data: &'a [u8],
}

impl<'a> Part<'a> {
    /// The data as text, if it is UTF-8.
    pub fn text(&self) -> Option<&'a str> {
        std::str::from_utf8(self.data).ok()
    }

    /// Whether this part is a file upload.
    pub fn is_file(&self) -> bool {
        self.filename.is_some()
    }

    /// The file name reduced to a safe base name: no directories, no
    /// control characters, no leading dots. `None` if nothing is left.
    pub fn safe_filename(&self) -> Option<String> {
        let name = self.filename.as_deref()?;
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let cleaned: String = base
            .chars()
            .filter(|c| !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .collect();
        let cleaned = cleaned.trim().trim_start_matches('.').trim();
        let cleaned: String = cleaned.chars().take(200).collect();
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    }
}

/// The boundary parameter of a `multipart/form-data` content type.
pub fn boundary(content_type: &str) -> Option<&str> {
    let mut parts = content_type.split(';');
    let media = parts.next()?.trim();
    if !media.eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }
    for param in parts {
        let (name, value) = param.split_once('=')?;
        if name.trim().eq_ignore_ascii_case("boundary") {
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            return (!value.is_empty() && value.len() <= 70).then_some(value);
        }
    }
    None
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    let first = needle[0];
    let mut i = from;
    while i + needle.len() <= haystack.len() {
        let offset = haystack[i..haystack.len() - needle.len() + 1]
            .iter()
            .position(|&b| b == first)?;
        i += offset;
        if &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Unquotes a parameter value and decodes `%22`, `%0D` and `%0A`, the way
/// browsers encode those characters. Backslashes are kept as they are, as
/// RFC 7578 advises, so Windows paths survive.
fn param_value(value: &str) -> String {
    let value = value.trim();
    let inner = value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value);
    inner
        .replace("%22", "\"")
        .replace("%0D", "\r")
        .replace("%0A", "\n")
}

/// Splits `Content-Disposition` parameters, keeping quoted semicolons.
fn disposition(value: &str) -> Option<(Option<String>, Option<String>)> {
    let mut params = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in value.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                current.push(c);
            }
            ';' if !quoted => params.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    params.push(current);
    if !params[0].trim().eq_ignore_ascii_case("form-data") {
        return None;
    }
    let (mut name, mut filename) = (None, None);
    for param in &params[1..] {
        let Some((key, value)) = param.split_once('=') else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "name" => name = Some(param_value(value)),
            "filename" => filename = Some(param_value(value)),
            _ => {}
        }
    }
    Some((name, filename))
}

/// Parses a `multipart/form-data` body with the given boundary.
pub fn parse<'a>(body: &'a [u8], boundary: &str, limits: Limits) -> Result<Vec<Part<'a>>, Error> {
    let delimiter = format!("\r\n--{boundary}");
    let delimiter = delimiter.as_bytes();
    // The first boundary may start the body without a preceding CRLF.
    let mut pos = if body.starts_with(&delimiter[2..]) {
        delimiter.len() - 2
    } else {
        find(body, delimiter, 0).ok_or(Error::Invalid("boundary not found"))? + delimiter.len()
    };
    let mut parts = Vec::new();
    loop {
        // After a delimiter: "--" ends the body, otherwise CRLF starts a part.
        let rest = &body[pos..];
        if rest.starts_with(b"--") {
            return Ok(parts);
        }
        let skip = rest
            .iter()
            .take_while(|&&b| b == b' ' || b == b'\t')
            .count();
        if !rest[skip..].starts_with(b"\r\n") {
            return Err(Error::Invalid("missing line break after boundary"));
        }
        pos += skip + 2;
        if parts.len() == limits.max_parts {
            return Err(Error::TooLarge("too many parts"));
        }
        let (headers_raw, data_start) = if body[pos..].starts_with(b"\r\n") {
            (&body[pos..pos], pos + 2)
        } else {
            match find(
                &body[..body.len().min(pos + limits.max_header_bytes + 4)],
                b"\r\n\r\n",
                pos,
            ) {
                Some(end) => (&body[pos..end], end + 4),
                None if body.len() > pos + limits.max_header_bytes => {
                    return Err(Error::TooLarge("part headers"));
                }
                None => return Err(Error::Invalid("unterminated part headers")),
            }
        };
        let headers_text = std::str::from_utf8(headers_raw)
            .map_err(|_| Error::Invalid("part headers are not UTF-8"))?;
        let mut headers = Vec::new();
        for line in headers_text.split("\r\n").filter(|l| !l.is_empty()) {
            let (name, value) = line
                .split_once(':')
                .ok_or(Error::Invalid("malformed part header"))?;
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
        }
        let data_end =
            find(body, delimiter, data_start).ok_or(Error::Invalid("missing closing boundary"))?;
        if data_end - data_start > limits.max_part_bytes {
            return Err(Error::TooLarge("part data"));
        }
        let disposition_value = headers
            .iter()
            .find(|(n, _)| n == "content-disposition")
            .ok_or(Error::Invalid("part without Content-Disposition"))?;
        let (name, filename) = disposition(&disposition_value.1)
            .ok_or(Error::Invalid("Content-Disposition is not form-data"))?;
        let name = name.ok_or(Error::Invalid("part without a name"))?;
        let content_type = headers
            .iter()
            .find(|(n, _)| n == "content-type")
            .map(|(_, v)| v.clone());
        parts.push(Part {
            name,
            filename,
            content_type,
            headers,
            data: &body[data_start..data_end],
        });
        pos = data_end + delimiter.len();
    }
}

/// Builds a `multipart/form-data` body, for tests and outgoing requests.
#[derive(Clone, Debug)]
pub struct Builder {
    boundary: String,
    body: Vec<u8>,
}

impl Default for Builder {
    fn default() -> Builder {
        Builder::new()
    }
}

fn quote(value: &str) -> String {
    value
        .replace('"', "%22")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

impl Builder {
    /// A builder with a random boundary.
    pub fn new() -> Builder {
        Builder::with_boundary(&format!("LyxvoAI-{}", lyxvo_ai_random::token(24)))
    }

    /// A builder with a fixed boundary.
    ///
    /// # Panics
    ///
    /// If the boundary is empty, longer than 70 bytes or has characters
    /// outside letters, digits and `'()+_,-./:=?`.
    pub fn with_boundary(boundary: &str) -> Builder {
        assert!(
            !boundary.is_empty()
                && boundary.len() <= 70
                && boundary
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"'()+_,-./:=?".contains(&b)),
            "[Lyxvo.ai] invalid multipart boundary"
        );
        Builder {
            boundary: boundary.to_string(),
            body: Vec::new(),
        }
    }

    /// The `Content-Type` header value for the body.
    pub fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    /// Adds a text field.
    pub fn text(self, name: &str, value: &str) -> Builder {
        self.part(
            &format!("form-data; name=\"{}\"", quote(name)),
            None,
            value.as_bytes(),
        )
    }

    /// Adds a file field.
    pub fn file(self, name: &str, filename: &str, content_type: &str, data: &[u8]) -> Builder {
        self.part(
            &format!(
                "form-data; name=\"{}\"; filename=\"{}\"",
                quote(name),
                quote(filename)
            ),
            Some(content_type),
            data,
        )
    }

    fn part(mut self, disposition: &str, content_type: Option<&str>, data: &[u8]) -> Builder {
        self.body.extend_from_slice(
            format!(
                "--{}\r\nContent-Disposition: {disposition}\r\n",
                self.boundary
            )
            .as_bytes(),
        );
        if let Some(content_type) = content_type {
            self.body
                .extend_from_slice(format!("Content-Type: {content_type}\r\n").as_bytes());
        }
        self.body.extend_from_slice(b"\r\n");
        self.body.extend_from_slice(data);
        self.body.extend_from_slice(b"\r\n");
        self
    }

    /// The finished body.
    pub fn finish(mut self) -> Vec<u8> {
        self.body
            .extend_from_slice(format!("--{}--\r\n", self.boundary).as_bytes());
        self.body
    }
}
