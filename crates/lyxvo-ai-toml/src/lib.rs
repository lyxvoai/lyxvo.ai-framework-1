// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai toml
//!
//! A TOML 1.0 parser for Lyxvo.ai configuration such as `lyxvo.ai.toml`,
//! built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard
//! library.
//!
//! ```
//! let config = lyxvo_ai_toml::parse(r#"
//! title = "Lyxvo.ai site"
//!
//! [server]
//! port = 3000
//! hosts = ["lyxvo.ai", "www.lyxvo.ai"]
//!
//! [[redirects]]
//! from = "/old"
//! to = "/new"
//! "#).unwrap();
//!
//! assert_eq!(config.get_path("server.port").and_then(|v| v.as_integer()), Some(3000));
//! assert_eq!(config.get_path("redirects.0.to").and_then(|v| v.as_str()), Some("/new"));
//! ```
//!
//! Tables keep the order in which keys were written. Errors carry the line
//! and column where they were found.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod datetime;
mod parse;
mod value;

pub use datetime::{Datetime, DatetimeKind};
pub use parse::{Error, parse};
pub use value::{Table, Value};
