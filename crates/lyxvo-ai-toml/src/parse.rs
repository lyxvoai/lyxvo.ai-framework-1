// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The TOML 1.0 parser.

use std::fmt;

use crate::{Datetime, Table, Value};

/// A parse error with the position where it was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    message: String,
    line: usize,
    column: usize,
}

impl Error {
    /// What went wrong.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The 1-based line.
    pub fn line(&self) -> usize {
        self.line
    }

    /// The 1-based column, in characters.
    pub fn column(&self) -> usize {
        self.column
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[Lyxvo.ai] TOML: {} at line {} column {}",
            self.message, self.line, self.column
        )
    }
}

impl std::error::Error for Error {}

type Step<T> = Result<T, String>;

#[derive(Debug, Default)]
struct TableNode {
    entries: Vec<(String, Node)>,
    explicit: bool,
    dotted: bool,
}

#[derive(Debug)]
enum Node {
    Leaf(Value),
    Table(TableNode),
    Tables(Vec<TableNode>),
}

impl TableNode {
    fn find(&mut self, key: &str) -> Option<&mut Node> {
        self.entries
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, n)| n)
    }

    fn insert_dotted(&mut self, keys: &[String], value: Value) -> Step<()> {
        let (last, parents) = keys.split_last().expect("keys are never empty");
        let mut table = self;
        for key in parents {
            if table.find(key).is_none() {
                table.entries.push((
                    key.clone(),
                    Node::Table(TableNode {
                        dotted: true,
                        explicit: true,
                        ..TableNode::default()
                    }),
                ));
            }
            table = match table.find(key) {
                Some(Node::Table(t)) if t.dotted => t,
                _ => return Err(format!("cannot add keys to `{key}` here")),
            };
        }
        if table.find(last).is_some() {
            return Err(format!("duplicate key `{last}`"));
        }
        table.entries.push((last.clone(), Node::Leaf(value)));
        Ok(())
    }

    fn descend<'a>(&'a mut self, key: &str, create: bool) -> Step<&'a mut TableNode> {
        if create && self.find(key).is_none() {
            self.entries
                .push((key.to_owned(), Node::Table(TableNode::default())));
        }
        match self.find(key) {
            Some(Node::Table(t)) => Ok(t),
            Some(Node::Tables(list)) => {
                Ok(list.last_mut().expect("arrays of tables are never empty"))
            }
            _ => Err(format!("`{key}` is not a table")),
        }
    }

    fn into_table(self) -> Table {
        Table {
            entries: self
                .entries
                .into_iter()
                .map(|(k, n)| (k, n.into_value()))
                .collect(),
        }
    }
}

impl Node {
    fn into_value(self) -> Value {
        match self {
            Node::Leaf(value) => value,
            Node::Table(table) => Value::Table(table.into_table()),
            Node::Tables(list) => Value::Array(
                list.into_iter()
                    .map(|t| Value::Table(t.into_table()))
                    .collect(),
            ),
        }
    }
}

/// Parses a TOML document into its root table.
pub fn parse(input: &str) -> Result<Table, Error> {
    let mut parser = Parser {
        input,
        bytes: input.as_bytes(),
        pos: 0,
    };
    let mut root = TableNode::default();
    let result = parser.document(&mut root);
    match result {
        Ok(()) => Ok(root.into_table()),
        Err(message) => Err(parser.error(message)),
    }
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

fn is_bare(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_forbidden_control(c: char) -> bool {
    (c < ' ' && c != '\t') || c == '\u{7f}'
}

impl<'a> Parser<'a> {
    fn error(&self, message: String) -> Error {
        let mut pos = self.pos.min(self.input.len());
        while !self.input.is_char_boundary(pos) {
            pos -= 1;
        }
        let before = &self.input[..pos];
        let line = before.matches('\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        Error {
            message,
            line,
            column: before[start..].chars().count() + 1,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn starts_with(&self, text: &str) -> bool {
        self.bytes[self.pos..].starts_with(text.as_bytes())
    }

    fn current_char(&self) -> Option<char> {
        self.input.get(self.pos..)?.chars().next()
    }

    fn unexpected(&self) -> String {
        match self.current_char() {
            Some('\n') => "unexpected end of line".into(),
            Some(c) => format!("unexpected character {c:?}"),
            None => "unexpected end of input".into(),
        }
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    fn skip_comment(&mut self) -> Step<()> {
        if self.peek() == Some(b'#') {
            let rest = &self.input[self.pos..];
            let end = rest.find('\n').unwrap_or(rest.len());
            let comment = rest[..end].strip_suffix('\r').unwrap_or(&rest[..end]);
            if let Some((offset, _)) = comment
                .char_indices()
                .find(|&(_, c)| is_forbidden_control(c))
            {
                self.pos += offset;
                return Err("control character in comment".into());
            }
            self.pos += comment.len();
        }
        Ok(())
    }

    /// Consumes a newline (`\n` or `\r\n`), returning `false` if there is none.
    fn newline(&mut self) -> Step<bool> {
        match self.peek() {
            Some(b'\n') => {
                self.pos += 1;
                Ok(true)
            }
            Some(b'\r') if self.peek_at(1) == Some(b'\n') => {
                self.pos += 2;
                Ok(true)
            }
            Some(b'\r') => Err("carriage return without line feed".into()),
            _ => Ok(false),
        }
    }

    /// Skips whitespace, comments and newlines (inside arrays and between lines).
    fn skip_blank(&mut self) -> Step<()> {
        loop {
            self.skip_spaces();
            self.skip_comment()?;
            if !self.newline()? {
                return Ok(());
            }
        }
    }

    fn end_of_line(&mut self) -> Step<()> {
        self.skip_spaces();
        self.skip_comment()?;
        if self.pos == self.bytes.len() || self.newline()? {
            Ok(())
        } else {
            Err(self.unexpected())
        }
    }

    fn document(&mut self, root: &mut TableNode) -> Step<()> {
        let mut current: Vec<String> = Vec::new();
        loop {
            self.skip_blank()?;
            match self.peek() {
                None => return Ok(()),
                Some(b'[') if self.peek_at(1) == Some(b'[') => {
                    self.pos += 2;
                    let keys = self.header_keys()?;
                    if !self.starts_with("]]") {
                        return Err(self.unexpected());
                    }
                    self.pos += 2;
                    self.array_header(root, &keys)?;
                    current = keys;
                }
                Some(b'[') => {
                    self.pos += 1;
                    let keys = self.header_keys()?;
                    if self.peek() != Some(b']') {
                        return Err(self.unexpected());
                    }
                    self.pos += 1;
                    self.table_header(root, &keys)?;
                    current = keys;
                }
                Some(_) => {
                    let start = self.pos;
                    let (keys, value) = self.key_value()?;
                    let mut table = &mut *root;
                    for key in &current {
                        table = table.descend(key, false)?;
                    }
                    if let Err(message) = table.insert_dotted(&keys, value) {
                        self.pos = start;
                        return Err(message);
                    }
                }
            }
            self.end_of_line()?;
        }
    }

    fn header_keys(&mut self) -> Step<Vec<String>> {
        self.skip_spaces();
        let keys = self.keys()?;
        self.skip_spaces();
        Ok(keys)
    }

    fn table_header(&mut self, root: &mut TableNode, keys: &[String]) -> Step<()> {
        let (last, parents) = keys.split_last().expect("keys are never empty");
        let mut table = root;
        for key in parents {
            table = table.descend(key, true)?;
        }
        match table.find(last) {
            None => {
                table.entries.push((
                    last.clone(),
                    Node::Table(TableNode {
                        explicit: true,
                        ..TableNode::default()
                    }),
                ));
                Ok(())
            }
            Some(Node::Table(t)) if !t.explicit && !t.dotted => {
                t.explicit = true;
                Ok(())
            }
            _ => Err(format!("table `{}` defined more than once", keys.join("."))),
        }
    }

    fn array_header(&mut self, root: &mut TableNode, keys: &[String]) -> Step<()> {
        let (last, parents) = keys.split_last().expect("keys are never empty");
        let mut table = root;
        for key in parents {
            table = table.descend(key, true)?;
        }
        let fresh = TableNode {
            explicit: true,
            ..TableNode::default()
        };
        match table.find(last) {
            None => {
                table
                    .entries
                    .push((last.clone(), Node::Tables(vec![fresh])));
                Ok(())
            }
            Some(Node::Tables(list)) => {
                list.push(fresh);
                Ok(())
            }
            _ => Err(format!("`{}` is not an array of tables", keys.join("."))),
        }
    }

    fn key_value(&mut self) -> Step<(Vec<String>, Value)> {
        let keys = self.keys()?;
        self.skip_spaces();
        if self.peek() != Some(b'=') {
            return Err(self.unexpected());
        }
        self.pos += 1;
        self.skip_spaces();
        let value = self.value(0)?;
        Ok((keys, value))
    }

    fn keys(&mut self) -> Step<Vec<String>> {
        let mut keys = vec![self.key()?];
        loop {
            let save = self.pos;
            self.skip_spaces();
            if self.peek() != Some(b'.') {
                self.pos = save;
                return Ok(keys);
            }
            self.pos += 1;
            self.skip_spaces();
            keys.push(self.key()?);
        }
    }

    fn key(&mut self) -> Step<String> {
        match self.peek() {
            Some(b'"') => {
                if self.starts_with("\"\"\"") {
                    return Err("multi-line strings cannot be keys".into());
                }
                self.basic_string()
            }
            Some(b'\'') => {
                if self.starts_with("'''") {
                    return Err("multi-line strings cannot be keys".into());
                }
                self.literal_string()
            }
            Some(b) if is_bare(b) => {
                let start = self.pos;
                while self.peek().is_some_and(is_bare) {
                    self.pos += 1;
                }
                Ok(self.input[start..self.pos].to_owned())
            }
            _ => Err(match self.peek() {
                Some(b'=') | Some(b']') | Some(b'.') => "expected a key".into(),
                _ => self.unexpected(),
            }),
        }
    }

    fn value(&mut self, depth: usize) -> Step<Value> {
        if depth > 128 {
            return Err("nesting too deep".into());
        }
        match self.peek() {
            Some(b'"') if self.starts_with("\"\"\"") => self.multiline_basic().map(Value::String),
            Some(b'"') => self.basic_string().map(Value::String),
            Some(b'\'') if self.starts_with("'''") => self.multiline_literal().map(Value::String),
            Some(b'\'') => self.literal_string().map(Value::String),
            Some(b'[') => self.array(depth),
            Some(b'{') => self.inline_table(depth),
            Some(b't') if self.starts_with("true") && !self.peek_at(4).is_some_and(is_bare) => {
                self.pos += 4;
                Ok(Value::Boolean(true))
            }
            Some(b'f') if self.starts_with("false") && !self.peek_at(5).is_some_and(is_bare) => {
                self.pos += 5;
                Ok(Value::Boolean(false))
            }
            Some(b) if b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'i' | b'n') => {
                self.scalar()
            }
            _ => Err(match self.peek() {
                None | Some(b'\n' | b'\r' | b'#') => "missing value".into(),
                _ => self.unexpected(),
            }),
        }
    }

    fn array(&mut self, depth: usize) -> Step<Value> {
        self.pos += 1;
        let mut items = Vec::new();
        loop {
            self.skip_blank()?;
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(Value::Array(items));
            }
            items.push(self.value(depth + 1)?);
            self.skip_blank()?;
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

    fn inline_table(&mut self, depth: usize) -> Step<Value> {
        self.pos += 1;
        let mut table = TableNode::default();
        self.skip_spaces();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Table(table.into_table()));
        }
        loop {
            self.skip_spaces();
            let keys = self.keys()?;
            self.skip_spaces();
            if self.peek() != Some(b'=') {
                return Err(self.unexpected());
            }
            self.pos += 1;
            self.skip_spaces();
            let value = self.value(depth + 1)?;
            table.insert_dotted(&keys, value)?;
            self.skip_spaces();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Table(table.into_table()));
                }
                _ => return Err(self.unexpected()),
            }
        }
    }

    fn hex_escape(&mut self, len: usize) -> Step<char> {
        let digits = self
            .input
            .get(self.pos..self.pos + len)
            .ok_or("incomplete unicode escape")?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid unicode escape".into());
        }
        let code = u32::from_str_radix(digits, 16).map_err(|_| "invalid unicode escape")?;
        let c = char::from_u32(code).ok_or("unicode escape is not a scalar value")?;
        self.pos += len;
        Ok(c)
    }

    fn escape(&mut self, out: &mut String) -> Step<()> {
        self.pos += 1; // backslash
        let c = match self.peek() {
            Some(b'b') => '\u{8}',
            Some(b't') => '\t',
            Some(b'n') => '\n',
            Some(b'f') => '\u{c}',
            Some(b'r') => '\r',
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'u') => {
                self.pos += 1;
                out.push(self.hex_escape(4)?);
                return Ok(());
            }
            Some(b'U') => {
                self.pos += 1;
                out.push(self.hex_escape(8)?);
                return Ok(());
            }
            _ => return Err("invalid escape sequence".into()),
        };
        self.pos += 1;
        out.push(c);
        Ok(())
    }

    fn basic_string(&mut self) -> Step<String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            match self.current_char() {
                None => return Err("unterminated string".into()),
                Some('"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some('\\') => self.escape(&mut out)?,
                Some('\n' | '\r') => return Err("newline in single-line string".into()),
                Some(c) if is_forbidden_control(c) => {
                    return Err("control character in string".into());
                }
                Some(c) => {
                    out.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    fn literal_string(&mut self) -> Step<String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            match self.current_char() {
                None => return Err("unterminated string".into()),
                Some('\'') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some('\n' | '\r') => return Err("newline in single-line string".into()),
                Some(c) if is_forbidden_control(c) => {
                    return Err("control character in string".into());
                }
                Some(c) => {
                    out.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    /// Handles the closing delimiter of a multi-line string, which may be
    /// preceded by up to two extra quote characters belonging to the content.
    fn multiline_close(&mut self, quote: u8, out: &mut String) -> Step<bool> {
        let run = self.bytes[self.pos..]
            .iter()
            .take_while(|&&b| b == quote)
            .count();
        if run < 3 {
            out.push_str(&self.input[self.pos..self.pos + run]);
            self.pos += run;
            return Ok(false);
        }
        if run > 5 {
            return Err("too many quotes at the end of a multi-line string".into());
        }
        out.push_str(&self.input[self.pos..self.pos + run - 3]);
        self.pos += run;
        Ok(true)
    }

    fn multiline_basic(&mut self) -> Step<String> {
        self.pos += 3;
        self.newline()?;
        let mut out = String::new();
        loop {
            match self.current_char() {
                None => return Err("unterminated multi-line string".into()),
                Some('"') => {
                    if self.multiline_close(b'"', &mut out)? {
                        return Ok(out);
                    }
                }
                Some('\\') => {
                    // A backslash at the end of a line trims the line break
                    // and the whitespace that follows it.
                    let rest = &self.bytes[self.pos + 1..];
                    let spaces = rest
                        .iter()
                        .take_while(|&&b| b == b' ' || b == b'\t')
                        .count();
                    if matches!(rest.get(spaces), Some(b'\n' | b'\r')) {
                        self.pos += 1 + spaces;
                        loop {
                            match self.peek() {
                                Some(b' ' | b'\t') => self.pos += 1,
                                Some(b'\n' | b'\r') => {
                                    self.newline()?;
                                }
                                _ => break,
                            }
                        }
                    } else {
                        self.escape(&mut out)?;
                    }
                }
                Some('\r' | '\n') => {
                    self.newline()?;
                    out.push('\n');
                }
                Some(c) if is_forbidden_control(c) => {
                    return Err("control character in string".into());
                }
                Some(c) => {
                    out.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    fn multiline_literal(&mut self) -> Step<String> {
        self.pos += 3;
        self.newline()?;
        let mut out = String::new();
        loop {
            match self.current_char() {
                None => return Err("unterminated multi-line string".into()),
                Some('\'') => {
                    if self.multiline_close(b'\'', &mut out)? {
                        return Ok(out);
                    }
                }
                Some('\r' | '\n') => {
                    self.newline()?;
                    out.push('\n');
                }
                Some(c) if is_forbidden_control(c) => {
                    return Err("control character in string".into());
                }
                Some(c) => {
                    out.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    fn scalar(&mut self) -> Step<Value> {
        let start = self.pos;
        let token_char =
            |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-' | b'.' | b':');
        while self.peek().is_some_and(token_char) {
            self.pos += 1;
        }
        // A date followed by a space and a time is one date-time.
        let is_date = self.pos - start == 10 && self.bytes[start + 4] == b'-';
        if is_date
            && self.peek() == Some(b' ')
            && self.peek_at(1).is_some_and(|b| b.is_ascii_digit())
            && self.peek_at(2).is_some_and(|b| b.is_ascii_digit())
            && self.peek_at(3) == Some(b':')
        {
            self.pos += 1;
            while self.peek().is_some_and(token_char) {
                self.pos += 1;
            }
        }
        let token = &self.input[start..self.pos];
        let fail = |parser: &mut Parser<'_>, what: &str| -> Step<Value> {
            parser.pos = start;
            Err(format!("invalid {what} `{token}`"))
        };
        let looks_like_datetime = token.contains(':')
            || (token.len() >= 10
                && token.as_bytes()[4] == b'-'
                && token.as_bytes()[..4].iter().all(u8::is_ascii_digit));
        if looks_like_datetime {
            return match Datetime::parse(token) {
                Some(datetime) => Ok(Value::Datetime(datetime)),
                None => fail(self, "date-time"),
            };
        }
        match parse_number(token) {
            Some(value) => Ok(value),
            None => fail(self, "number"),
        }
    }
}

fn digits_ok(text: &str, is_digit: fn(&u8) -> bool) -> bool {
    let b = text.as_bytes();
    !b.is_empty()
        && b.iter().enumerate().all(|(i, c)| {
            is_digit(c)
                || (*c == b'_'
                    && i > 0
                    && i + 1 < b.len()
                    && is_digit(&b[i - 1])
                    && is_digit(&b[i + 1]))
        })
}

fn parse_number(token: &str) -> Option<Value> {
    let unsigned = token.strip_prefix(['+', '-']).unwrap_or(token);
    match unsigned {
        "inf" => {
            return Some(Value::Float(if token.starts_with('-') {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }));
        }
        "nan" => {
            return Some(Value::Float(if token.starts_with('-') {
                -f64::NAN
            } else {
                f64::NAN
            }));
        }
        _ => {}
    }
    for (prefix, radix, check) in [
        ("0x", 16, u8::is_ascii_hexdigit as fn(&u8) -> bool),
        (
            "0o",
            8,
            (|b: &u8| (b'0'..=b'7').contains(b)) as fn(&u8) -> bool,
        ),
        (
            "0b",
            2,
            (|b: &u8| *b == b'0' || *b == b'1') as fn(&u8) -> bool,
        ),
    ] {
        if let Some(digits) = token.strip_prefix(prefix) {
            if !digits_ok(digits, check) {
                return None;
            }
            return i64::from_str_radix(&digits.replace('_', ""), radix)
                .ok()
                .map(Value::Integer);
        }
    }
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(i) => (&unsigned[..i], Some(&unsigned[i + 1..])),
        None => (unsigned, None),
    };
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (mantissa, None),
    };
    if !digits_ok(int_part, u8::is_ascii_digit) || (int_part.len() > 1 && int_part.starts_with('0'))
    {
        return None;
    }
    if frac_part.is_some_and(|f| !digits_ok(f, u8::is_ascii_digit)) {
        return None;
    }
    if let Some(exp) = exponent {
        let exp_digits = exp.strip_prefix(['+', '-']).unwrap_or(exp);
        if !digits_ok(exp_digits, u8::is_ascii_digit) {
            return None;
        }
    }
    let clean = token.replace('_', "");
    if frac_part.is_none() && exponent.is_none() {
        clean.parse::<i64>().ok().map(Value::Integer)
    } else {
        clean.parse::<f64>().ok().map(Value::Float)
    }
}
