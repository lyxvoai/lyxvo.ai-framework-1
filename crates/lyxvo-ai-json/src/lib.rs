// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai json
//!
//! Strict JSON (RFC 8259) for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_json::{parse, Map, Value};
//!
//! let value = parse(r#"{"name": "Lyxvo.ai", "tags": ["rust", "web"], "stars": 5}"#).unwrap();
//! assert_eq!(value.get("name").and_then(Value::as_str), Some("Lyxvo.ai"));
//! assert_eq!(value.pointer("/tags/1").and_then(Value::as_str), Some("web"));
//! assert_eq!(value.get("stars").and_then(Value::as_i64), Some(5));
//!
//! let built = Value::from(
//!     Map::new()
//!         .with("company", "PT LYXVO DIGITAL TEKNOLOGI")
//!         .with("crates", vec![1, 2, 3]),
//! );
//! assert_eq!(built.to_string(), r#"{"company":"PT LYXVO DIGITAL TEKNOLOGI","crates":[1,2,3]}"#);
//! ```
//!
//! - Objects keep their key order
//! - Integers stay exact (`i64` / `u64`); other numbers are `f64`
//! - Nesting depth is limited, so hostile input cannot overflow the stack
//! - [`to_string_script_safe`] output can be placed inside an HTML `<script>`
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod convert;
mod error;
mod map;
mod number;
mod parse;
mod value;
mod write;

pub use convert::{FromJson, ToJson};
pub use error::{Error, ErrorKind};
pub use map::Map;
pub use number::Number;
pub use parse::{DEFAULT_MAX_DEPTH, Parser, parse};
pub use value::Value;
pub use write::{to_string, to_string_pretty, to_string_script_safe, write_string};

/// Writes any [`ToJson`] value as compact JSON text.
pub fn encode<T: ToJson + ?Sized>(value: &T) -> String {
    to_string(&value.to_json())
}

/// Parses JSON text and reads it as `T`.
pub fn decode<T: FromJson>(input: &str) -> Result<T, Error> {
    T::from_json(&parse(input)?)
}
