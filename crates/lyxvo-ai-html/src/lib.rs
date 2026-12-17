// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai html
//!
//! HTML escaping and small HTML helpers for Lyxvo.ai server-rendered pages,
//! built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard
//! library.
//!
//! ```
//! use lyxvo_ai_html::{escape_attr, escape_text, unescape, Escape};
//!
//! assert_eq!(escape_text("<b>Lyxvo.ai & you</b>"), "&lt;b&gt;Lyxvo.ai &amp; you&lt;/b&gt;");
//! assert_eq!(escape_attr(r#"say "hi""#), "say &quot;hi&quot;");
//! assert_eq!(format!("<p>{}</p>", Escape("1 < 2")), "<p>1 &lt; 2</p>");
//! assert_eq!(unescape("&lt;Lyxvo.ai&gt; &#169; &#x2014;"), "<Lyxvo.ai> © —");
//! ```
//!
//! Text that needs no escaping is returned borrowed, without allocating.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::fmt;

fn text_entity(byte: u8) -> Option<&'static str> {
    match byte {
        b'&' => Some("&amp;"),
        b'<' => Some("&lt;"),
        b'>' => Some("&gt;"),
        _ => None,
    }
}

fn attr_entity(byte: u8) -> Option<&'static str> {
    match byte {
        b'"' => Some("&quot;"),
        b'\'' => Some("&#39;"),
        other => text_entity(other),
    }
}

fn escape_with(input: &str, entity: fn(u8) -> Option<&'static str>) -> Cow<'_, str> {
    let Some(first) = input.bytes().position(|b| entity(b).is_some()) else {
        return Cow::Borrowed(input);
    };
    let mut out = String::with_capacity(input.len() + 16);
    out.push_str(&input[..first]);
    push_with(&mut out, &input[first..], entity);
    Cow::Owned(out)
}

fn push_with(out: &mut String, input: &str, entity: fn(u8) -> Option<&'static str>) {
    let mut start = 0;
    for (index, byte) in input.bytes().enumerate() {
        if let Some(replacement) = entity(byte) {
            out.push_str(&input[start..index]);
            out.push_str(replacement);
            start = index + 1;
        }
    }
    out.push_str(&input[start..]);
}

/// Escapes `&`, `<` and `>` for use as element text content.
pub fn escape_text(input: &str) -> Cow<'_, str> {
    escape_with(input, text_entity)
}

/// Escapes `&`, `<`, `>`, `"` and `'` for use inside a quoted attribute value.
///
/// This is also the safe choice when the context is not known.
pub fn escape_attr(input: &str) -> Cow<'_, str> {
    escape_with(input, attr_entity)
}

/// Appends `input` to `out`, escaped as element text content.
pub fn push_text(out: &mut String, input: &str) {
    push_with(out, input, text_entity);
}

/// Appends `input` to `out`, escaped as a quoted attribute value.
pub fn push_attr(out: &mut String, input: &str) {
    push_with(out, input, attr_entity);
}

/// Displays its contents with all five HTML special characters escaped.
///
/// ```
/// let name = "<script>";
/// assert_eq!(format!("Hello {}", lyxvo_ai_html::Escape(name)), "Hello &lt;script&gt;");
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Escape<'a>(pub &'a str);

impl fmt::Display for Escape<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut start = 0;
        for (index, byte) in self.0.bytes().enumerate() {
            if let Some(replacement) = attr_entity(byte) {
                f.write_str(&self.0[start..index])?;
                f.write_str(replacement)?;
                start = index + 1;
            }
        }
        f.write_str(&self.0[start..])
    }
}

const NAMED: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("copy", '©'),
    ("reg", '®'),
    ("trade", '™'),
    ("hellip", '…'),
    ("mdash", '—'),
    ("ndash", '–'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("laquo", '«'),
    ("raquo", '»'),
    ("middot", '·'),
    ("bull", '•'),
    ("deg", '°'),
    ("times", '×'),
    ("divide", '÷'),
    ("euro", '€'),
    ("pound", '£'),
    ("yen", '¥'),
    ("cent", '¢'),
    ("sect", '§'),
    ("para", '¶'),
];

fn decode_entity(body: &str) -> Option<char> {
    if let Some(number) = body.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) if !hex.is_empty() && hex.len() <= 6 => u32::from_str_radix(hex, 16).ok()?,
            Some(_) => return None,
            None if !number.is_empty() && number.len() <= 7 => number.parse().ok()?,
            None => return None,
        };
        if code == 0 {
            return Some('\u{fffd}');
        }
        return Some(char::from_u32(code).unwrap_or('\u{fffd}'));
    }
    NAMED
        .iter()
        .find(|(name, _)| *name == body)
        .map(|&(_, c)| c)
}

/// Decodes character references: the common named entities and all decimal
/// (`&#169;`) and hexadecimal (`&#xA9;`) references.
///
/// References must end with `;`. Unknown or malformed references are kept as
/// written. Invalid code points decode to U+FFFD.
pub fn unescape(input: &str) -> Cow<'_, str> {
    if !input.contains('&') {
        return Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let decoded = after
            .char_indices()
            .take(33)
            .find(|&(_, c)| c == ';' || c == '&')
            .filter(|&(_, c)| c == ';')
            .and_then(|(end, _)| decode_entity(&after[..end]).map(|c| (c, end)));
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// Returns `true` for void elements, which have no closing tag (`<br>`, `<img>`, ...).
///
/// The comparison is ASCII case-insensitive.
pub fn is_void_element(name: &str) -> bool {
    VOID_ELEMENTS.iter().any(|v| v.eq_ignore_ascii_case(name))
}

/// Returns `true` if `name` is a valid element name: an ASCII letter followed by
/// ASCII letters, digits or `-` (custom elements such as `lyxvo-ai-spark`).
pub fn is_valid_tag_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    matches!(bytes.next(), Some(b) if b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Returns `true` if `name` is a valid attribute name: non-empty, with no
/// whitespace, control characters, quotes, `>`, `/`, `=` or `<`.
pub fn is_valid_attr_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| {
            !c.is_whitespace()
                && !c.is_control()
                && !matches!(
                    c,
                    '"' | '\'' | '>' | '/' | '=' | '<' | '\u{fdd0}'..='\u{fdef}'
                )
        })
}
