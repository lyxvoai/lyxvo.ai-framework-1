// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Errors.

use std::fmt;

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The input ended in the middle of a value.
    UnexpectedEnd,
    /// A character that cannot appear here.
    UnexpectedCharacter(char),
    /// Content after the top-level value.
    TrailingCharacters,
    /// A malformed number.
    InvalidNumber,
    /// A malformed escape sequence in a string.
    InvalidEscape,
    /// A `\u` escape that is an unpaired UTF-16 surrogate.
    LoneSurrogate,
    /// An unescaped control character inside a string.
    ControlCharacter,
    /// Arrays and objects are nested deeper than the parser allows.
    TooDeep,
    /// A value has the wrong type for [`crate::FromJson`]; holds the expected type.
    WrongType(&'static str),
    /// A required object field is missing; holds its name.
    MissingField(String),
}

/// A JSON error with the position where it was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    line: usize,
    column: usize,
}

impl Error {
    pub(crate) fn at(kind: ErrorKind, line: usize, column: usize) -> Self {
        Error { kind, line, column }
    }

    /// An error not tied to a position, used by [`crate::FromJson`].
    pub fn new(kind: ErrorKind) -> Self {
        Error {
            kind,
            line: 0,
            column: 0,
        }
    }

    /// What went wrong.
    pub fn kind(&self) -> &ErrorKind {
        &self.kind
    }

    /// The 1-based line, or 0 when the error has no position.
    pub fn line(&self) -> usize {
        self.line
    }

    /// The 1-based column in characters, or 0 when the error has no position.
    pub fn column(&self) -> usize {
        self.column
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Lyxvo.ai] JSON: ")?;
        match &self.kind {
            ErrorKind::UnexpectedEnd => f.write_str("unexpected end of input")?,
            ErrorKind::UnexpectedCharacter(c) => write!(f, "unexpected character {c:?}")?,
            ErrorKind::TrailingCharacters => f.write_str("trailing characters")?,
            ErrorKind::InvalidNumber => f.write_str("invalid number")?,
            ErrorKind::InvalidEscape => f.write_str("invalid escape sequence")?,
            ErrorKind::LoneSurrogate => f.write_str("unpaired surrogate in \\u escape")?,
            ErrorKind::ControlCharacter => f.write_str("control character in string")?,
            ErrorKind::TooDeep => f.write_str("nesting too deep")?,
            ErrorKind::WrongType(expected) => write!(f, "expected {expected}")?,
            ErrorKind::MissingField(name) => write!(f, "missing field {name:?}")?,
        }
        if self.line > 0 {
            write!(f, " at line {} column {}", self.line, self.column)?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}
