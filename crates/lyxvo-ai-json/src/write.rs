// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Serialization.

use crate::Value;

const HEX: &[u8; 16] = b"0123456789abcdef";

fn push_unicode_escape(out: &mut String, code: u32) {
    out.push_str("\\u");
    for shift in [12, 8, 4, 0] {
        out.push(char::from(HEX[((code >> shift) & 0xf) as usize]));
    }
}

fn write_escaped(out: &mut String, text: &str, script_safe: bool) {
    out.push('"');
    let mut start = 0;
    for (index, c) in text.char_indices() {
        let replacement: Option<&str> = match c {
            '"' => Some("\\\""),
            '\\' => Some("\\\\"),
            '\n' => Some("\\n"),
            '\r' => Some("\\r"),
            '\t' => Some("\\t"),
            '\u{8}' => Some("\\b"),
            '\u{c}' => Some("\\f"),
            c if c < '\u{20}' => Some(""),
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' if script_safe => Some(""),
            _ => None,
        };
        if let Some(replacement) = replacement {
            out.push_str(&text[start..index]);
            if replacement.is_empty() {
                push_unicode_escape(out, u32::from(c));
            } else {
                out.push_str(replacement);
            }
            start = index + c.len_utf8();
        }
    }
    out.push_str(&text[start..]);
    out.push('"');
}

/// Appends `text` as a quoted, escaped JSON string.
pub fn write_string(out: &mut String, text: &str) {
    write_escaped(out, text, false);
}

struct Writer {
    out: String,
    indent: Option<usize>,
    script_safe: bool,
}

impl Writer {
    fn newline(&mut self, level: usize) {
        if let Some(width) = self.indent {
            self.out.push('\n');
            for _ in 0..level * width {
                self.out.push(' ');
            }
        }
    }

    fn value(&mut self, value: &Value, level: usize) {
        match value {
            Value::Null => self.out.push_str("null"),
            Value::Bool(true) => self.out.push_str("true"),
            Value::Bool(false) => self.out.push_str("false"),
            Value::Number(n) => {
                use std::fmt::Write;
                let _ = write!(self.out, "{n}");
            }
            Value::String(s) => write_escaped(&mut self.out, s, self.script_safe),
            Value::Array(items) => {
                self.out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        self.out.push(',');
                    }
                    self.newline(level + 1);
                    self.value(item, level + 1);
                }
                if !items.is_empty() {
                    self.newline(level);
                }
                self.out.push(']');
            }
            Value::Object(map) => {
                self.out.push('{');
                for (index, (key, item)) in map.iter().enumerate() {
                    if index > 0 {
                        self.out.push(',');
                    }
                    self.newline(level + 1);
                    write_escaped(&mut self.out, key, self.script_safe);
                    self.out.push(':');
                    if self.indent.is_some() {
                        self.out.push(' ');
                    }
                    self.value(item, level + 1);
                }
                if !map.is_empty() {
                    self.newline(level);
                }
                self.out.push('}');
            }
        }
    }
}

fn render(value: &Value, indent: Option<usize>, script_safe: bool) -> String {
    let mut writer = Writer {
        out: String::new(),
        indent,
        script_safe,
    };
    writer.value(value, 0);
    writer.out
}

/// Compact JSON text.
pub fn to_string(value: &Value) -> String {
    render(value, None, false)
}

/// JSON text indented with two spaces.
pub fn to_string_pretty(value: &Value) -> String {
    render(value, Some(2), false)
}

/// Compact JSON text that is safe to place inside an HTML `<script>` element.
///
/// `<`, `>`, `&`, U+2028 and U+2029 are written as `\u` escapes, so the text
/// can never close the script element or break a JavaScript string. The
/// result is still valid JSON with the same meaning.
///
/// ```
/// let value = lyxvo_ai_json::Value::from("</script><b>");
/// assert_eq!(lyxvo_ai_json::to_string_script_safe(&value), r#""\u003c/script\u003e\u003cb\u003e""#);
/// ```
pub fn to_string_script_safe(value: &Value) -> String {
    render(value, None, true)
}
