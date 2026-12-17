// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai MIME
//!
//! Media types for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! - [`from_extension`] and [`from_path`]: the `Content-Type` to send for
//!   a file, with `charset=utf-8` on text types.
//! - [`MediaType::parse`]: reads a `Content-Type` header.
//! - [`is_compressible`]: whether compressing a response is worthwhile.
//!
//! ```
//! use lyxvo_ai_mime::{MediaType, from_path};
//!
//! assert_eq!(from_path("assets/app.a1b2c3.js"), "text/javascript; charset=utf-8");
//! assert_eq!(from_path("logo.WEBP"), "image/webp");
//! assert_eq!(from_path("unknown.bin"), "application/octet-stream");
//!
//! let media = MediaType::parse("Text/HTML; Charset=\"UTF-8\"").unwrap();
//! assert_eq!(media.essence(), "text/html");
//! assert_eq!(media.param("charset"), Some("UTF-8"));
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::Path;

/// The type sent when nothing more specific is known.
pub const OCTET_STREAM: &str = "application/octet-stream";

/// The `Content-Type` for a file extension, without the dot, in any case.
pub fn from_extension(extension: &str) -> Option<&'static str> {
    let lower = extension.to_ascii_lowercase();
    Some(match lower.as_str() {
        // Text and web documents.
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" | "cjs" => "text/javascript; charset=utf-8",
        "txt" | "text" => "text/plain; charset=utf-8",
        "md" | "markdown" => "text/markdown; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "tsv" => "text/tab-separated-values; charset=utf-8",
        "xml" => "application/xml",
        "rss" => "application/rss+xml",
        "atom" => "application/atom+xml",
        "ics" => "text/calendar; charset=utf-8",
        "vtt" => "text/vtt; charset=utf-8",
        // Data.
        "json" | "map" => "application/json",
        "jsonld" => "application/ld+json",
        "webmanifest" => "application/manifest+json",
        "yaml" | "yml" => "application/yaml",
        "toml" => "application/toml",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "gz" => "application/gzip",
        "tar" => "application/x-tar",
        "br" => "application/x-brotli",
        "7z" => "application/x-7z-compressed",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "epub" => "application/epub+zip",
        "rtf" => "application/rtf",
        "bin" | "exe" | "dll" | "so" | "dmg" | "iso" => OCTET_STREAM,
        // Images.
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "heic" => "image/heic",
        "apng" => "image/apng",
        // Fonts.
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "eot" => "application/vnd.ms-fontobject",
        // Audio.
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "m4a" => "audio/mp4",
        "weba" => "audio/webm",
        "mid" | "midi" => "audio/midi",
        // Video.
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mkv" => "video/x-matroska",
        "mpeg" | "mpg" => "video/mpeg",
        "ts" => "video/mp2t",
        "3gp" => "video/3gpp",
        _ => return None,
    })
}

/// The `Content-Type` for a file path, or [`OCTET_STREAM`] if unknown.
pub fn from_path(path: impl AsRef<Path>) -> &'static str {
    path.as_ref()
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(from_extension)
        .unwrap_or(OCTET_STREAM)
}

/// Whether a response of this type usually shrinks when compressed.
/// Images, audio, video, fonts in WOFF formats and archives are already
/// compressed.
pub fn is_compressible(content_type: &str) -> bool {
    let Ok(media) = MediaType::parse(content_type) else {
        return false;
    };
    match (media.kind(), media.subtype()) {
        ("text", _) => true,
        ("image", "svg+xml" | "x-icon" | "bmp") => true,
        ("font", "ttf" | "otf") => true,
        ("application", subtype) => {
            matches!(
                subtype,
                "json"
                    | "javascript"
                    | "xml"
                    | "wasm"
                    | "yaml"
                    | "toml"
                    | "manifest+json"
                    | "x-www-form-urlencoded"
                    | "rtf"
                    | "vnd.ms-fontobject"
            ) || subtype.ends_with("+json")
                || subtype.ends_with("+xml")
        }
        _ => false,
    }
}

/// Why a media type could not be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseError;

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Lyxvo.ai] invalid media type")
    }
}

impl std::error::Error for ParseError {}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

/// A parsed media type such as `text/html; charset=utf-8`. Type, subtype
/// and parameter names are lowercased; parameter values keep their case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaType {
    kind: String,
    subtype: String,
    params: Vec<(String, String)>,
}

impl MediaType {
    /// Parses a `Content-Type` style value. Quoted parameter values may
    /// contain `;` and escaped characters.
    pub fn parse(text: &str) -> Result<MediaType, ParseError> {
        let (essence, mut rest) = match text.find(';') {
            Some(index) => (&text[..index], &text[index..]),
            None => (text, ""),
        };
        let (kind, subtype) = essence.trim().split_once('/').ok_or(ParseError)?;
        if !is_token(kind) || !is_token(subtype) {
            return Err(ParseError);
        }

        let mut params = Vec::new();
        loop {
            rest = rest.trim_start_matches([' ', '\t']);
            let Some(after) = rest.strip_prefix(';') else {
                if rest.is_empty() {
                    break;
                }
                return Err(ParseError);
            };
            rest = after.trim_start_matches([' ', '\t']);
            if rest.is_empty() {
                break;
            }
            let equals = rest.find('=').ok_or(ParseError)?;
            let name = &rest[..equals];
            if !is_token(name) {
                return Err(ParseError);
            }
            rest = &rest[equals + 1..];
            let value = if let Some(quoted) = rest.strip_prefix('"') {
                let mut value = String::new();
                let mut chars = quoted.char_indices();
                let end = loop {
                    match chars.next() {
                        Some((_, '\\')) => match chars.next() {
                            Some((_, escaped)) => value.push(escaped),
                            None => return Err(ParseError),
                        },
                        Some((index, '"')) => break index,
                        Some((_, other)) => value.push(other),
                        None => return Err(ParseError),
                    }
                };
                rest = &quoted[end + 1..];
                value
            } else {
                let end = rest.find(';').unwrap_or(rest.len());
                let value = rest[..end].trim_end_matches([' ', '\t']);
                if !is_token(value) {
                    return Err(ParseError);
                }
                rest = &rest[end..];
                value.to_owned()
            };
            params.push((name.to_ascii_lowercase(), value));
        }

        Ok(MediaType {
            kind: kind.to_ascii_lowercase(),
            subtype: subtype.to_ascii_lowercase(),
            params,
        })
    }

    /// The top-level type, for example `text`.
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The subtype, for example `html`.
    pub fn subtype(&self) -> &str {
        &self.subtype
    }

    /// Type and subtype without parameters, for example `text/html`.
    pub fn essence(&self) -> String {
        format!("{}/{}", self.kind, self.subtype)
    }

    /// A parameter value by name, ignoring case.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Every parameter, in order.
    pub fn params(&self) -> &[(String, String)] {
        &self.params
    }

    /// Returns `true` if the essence equals `essence`, ignoring case.
    pub fn is(&self, essence: &str) -> bool {
        essence.split_once('/').is_some_and(|(kind, subtype)| {
            kind.eq_ignore_ascii_case(&self.kind) && subtype.eq_ignore_ascii_case(&self.subtype)
        })
    }
}

impl fmt::Display for MediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.kind, self.subtype)?;
        for (name, value) in &self.params {
            if is_token(value) {
                write!(f, "; {name}={value}")?;
            } else {
                let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
                write!(f, "; {name}=\"{escaped}\"")?;
            }
        }
        Ok(())
    }
}
