// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The strict RFC 8259 parser.

use crate::number::parse_number;
use crate::{Error, ErrorKind, Map, Value};

/// The nesting depth allowed by [`parse`].
pub const DEFAULT_MAX_DEPTH: usize = 128;

/// Parses one JSON value, allowing surrounding whitespace only.
///
/// Duplicate object keys keep the last value. Numbers too large for `f64`
/// are rejected.
pub fn parse(input: &str) -> Result<Value, Error> {
    Parser::new().parse(input)
}

/// A configurable parser.
///
/// ```
/// let parser = lyxvo_ai_json::Parser::new().max_depth(2);
/// assert!(parser.parse("[[1]]").is_ok());
/// assert!(parser.parse("[[[1]]]").is_err());
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Parser {
    max_depth: usize,
}

impl Default for Parser {
    fn default() -> Self {
        Parser::new()
    }
}

impl Parser {
    /// A parser with [`DEFAULT_MAX_DEPTH`].
    pub fn new() -> Self {
        Parser {
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }

    /// Sets how deeply arrays and objects may nest.
    pub fn max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = max_depth;
        self
    }

    /// Parses one JSON value.
    pub fn parse(&self, input: &str) -> Result<Value, Error> {
        let mut reader = Reader {
            input,
            bytes: input.as_bytes(),
            pos: 0,
            max_depth: self.max_depth,
        };
        let result = reader.value(0).and_then(|value| {
            reader.skip_whitespace();
            if reader.pos == reader.bytes.len() {
                Ok(value)
            } else {
                Err(ErrorKind::TrailingCharacters)
            }
        });
        result.map_err(|kind| reader.error(kind))
    }
}

struct Reader<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    max_depth: usize,
}

type Step<T> = Result<T, ErrorKind>;

impl<'a> Reader<'a> {
    fn error(&self, kind: ErrorKind) -> Error {
        let pos = self.pos.min(self.input.len());
        let mut boundary = pos;
        while !self.input.is_char_boundary(boundary) {
            boundary -= 1;
        }
        let before = &self.input[..boundary];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[line_start..].chars().count() + 1;
        Error::at(kind, line, column)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn unexpected(&self) -> ErrorKind {
        match self
            .input
            .get(self.pos..)
            .and_then(|rest| rest.chars().next())
        {
            Some(c) => ErrorKind::UnexpectedCharacter(c),
            None => ErrorKind::UnexpectedEnd,
        }
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn expect_word(&mut self, word: &[u8]) -> Step<()> {
        for &expected in word {
            if self.peek() != Some(expected) {
                return Err(self.unexpected());
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Step<Value> {
        self.skip_whitespace();
        match self.peek() {
            None => Err(ErrorKind::UnexpectedEnd),
            Some(b'n') => self.expect_word(b"null").map(|()| Value::Null),
            Some(b't') => self.expect_word(b"true").map(|()| Value::Bool(true)),
            Some(b'f') => self.expect_word(b"false").map(|()| Value::Bool(false)),
            Some(b'"') => self.string().map(Value::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'[') => self.array(depth + 1),
            Some(b'{') => self.object(depth + 1),
            Some(_) => Err(self.unexpected()),
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        self.pos - start
    }

    fn number(&mut self) -> Step<Value> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(ErrorKind::InvalidNumber);
                }
            }
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(ErrorKind::InvalidNumber),
        }
        let mut is_integer = true;
        if self.peek() == Some(b'.') {
            self.pos += 1;
            is_integer = false;
            if self.digits() == 0 {
                return Err(ErrorKind::InvalidNumber);
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            is_integer = false;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if self.digits() == 0 {
                return Err(ErrorKind::InvalidNumber);
            }
        }
        let text = &self.input[start..self.pos];
        parse_number(text, is_integer)
            .map(Value::Number)
            .ok_or_else(|| {
                self.pos = start;
                ErrorKind::InvalidNumber
            })
    }

    fn hex4(&mut self) -> Step<u16> {
        let digits = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or(ErrorKind::UnexpectedEnd)?;
        let mut value = 0u16;
        for &byte in digits {
            let digit = (byte as char)
                .to_digit(16)
                .ok_or(ErrorKind::InvalidEscape)?;
            value = value << 4 | digit as u16;
        }
        self.pos += 4;
        Ok(value)
    }

    fn string(&mut self) -> Step<String> {
        self.pos += 1; // opening quote
        let mut out = String::new();
        loop {
            let start = self.pos;
            while let Some(byte) = self.peek() {
                if byte == b'"' || byte == b'\\' || byte < 0x20 {
                    break;
                }
                self.pos += 1;
            }
            out.push_str(&self.input[start..self.pos]);
            match self.peek() {
                None => return Err(ErrorKind::UnexpectedEnd),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    let escape = self.peek().ok_or(ErrorKind::UnexpectedEnd)?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.unicode_escape()?),
                        _ => {
                            self.pos -= 1;
                            return Err(ErrorKind::InvalidEscape);
                        }
                    }
                }
                Some(_) => return Err(ErrorKind::ControlCharacter),
            }
        }
    }

    fn unicode_escape(&mut self) -> Step<char> {
        let first = self.hex4()?;
        let code = match first {
            0xd800..=0xdbff => {
                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                    return Err(ErrorKind::LoneSurrogate);
                }
                self.pos += 2;
                let second = self.hex4()?;
                if !(0xdc00..=0xdfff).contains(&second) {
                    return Err(ErrorKind::LoneSurrogate);
                }
                0x10000 + ((u32::from(first) - 0xd800) << 10) + (u32::from(second) - 0xdc00)
            }
            0xdc00..=0xdfff => return Err(ErrorKind::LoneSurrogate),
            other => u32::from(other),
        };
        char::from_u32(code).ok_or(ErrorKind::LoneSurrogate)
    }

    fn array(&mut self, depth: usize) -> Step<Value> {
        if depth > self.max_depth {
            return Err(ErrorKind::TooDeep);
        }
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value(depth)?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.unexpected()),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Step<Value> {
        if depth > self.max_depth {
            return Err(ErrorKind::TooDeep);
        }
        self.pos += 1;
        let mut map = Map::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.unexpected());
            }
            let key = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(self.unexpected());
            }
            self.pos += 1;
            let value = self.value(depth)?;
            map.insert(key, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(map));
                }
                _ => return Err(self.unexpected()),
            }
        }
    }
}
