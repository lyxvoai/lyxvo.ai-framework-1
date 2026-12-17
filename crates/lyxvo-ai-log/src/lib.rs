// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai log
//!
//! Structured logging for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_log::Logger;
//!
//! const LOG: Logger = Logger::new("shop");
//!
//! lyxvo_ai_log::init();
//! let port = 3000;
//! LOG.info(format_args!("listening on port {port}"));
//! LOG.event(lyxvo_ai_log::Level::Info, "order paid", &[("order", &1042), ("total", &"99.50")]);
//! ```
//!
//! Text output, one line per record:
//!
//! ```text
//! 2026-12-17T16:30:00.123Z INFO  shop: listening on port 3000
//! 2026-12-17T16:30:00.124Z INFO  shop: order paid order=1042 total=99.50
//! ```
//!
//! ## Configuration
//!
//! [`init`] reads two environment variables:
//!
//! - `LYXVO_AI_LOG`: a filter such as `info` or `warn,shop=debug,shop::db=trace`.
//!   The longest matching target prefix wins. Default: `info`.
//! - `LYXVO_AI_LOG_FORMAT`: `text` (default) or `json`, for one JSON object per line.
//!
//! Records go to standard error unless [`set_output`] chooses another writer.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod filter;
mod format;
mod level;

use std::fmt::{self, Display};
use std::io::Write;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::SystemTime;

pub use filter::{Filter, FilterError};
pub use format::{Format, rfc3339};
pub use level::{Level, ParseLevelError};

static MAX_LEVEL: AtomicU8 = AtomicU8::new(Level::Info as u8);
static FILTER: RwLock<Option<Filter>> = RwLock::new(None);
static FORMAT: RwLock<Format> = RwLock::new(Format::Text);
static OUTPUT: Mutex<Option<Box<dyn Write + Send>>> = Mutex::new(None);

/// Configures logging from `LYXVO_AI_LOG` and `LYXVO_AI_LOG_FORMAT`.
///
/// Invalid values fall back to the defaults (`info`, text) with a warning
/// written to standard error.
pub fn init() {
    let filter = match std::env::var("LYXVO_AI_LOG") {
        Ok(text) => Filter::parse(&text).unwrap_or_else(|error| {
            eprintln!("{error}; using \"info\"");
            Filter::new(Level::Info)
        }),
        Err(_) => Filter::new(Level::Info),
    };
    set_filter(filter);
    if let Ok(text) = std::env::var("LYXVO_AI_LOG_FORMAT") {
        match text.trim().to_ascii_lowercase().as_str() {
            "json" => set_format(Format::Json),
            "text" | "" => set_format(Format::Text),
            other => eprintln!("[Lyxvo.ai] unknown LYXVO_AI_LOG_FORMAT {other:?}; using text"),
        }
    }
}

/// Sets which records are written.
pub fn set_filter(filter: Filter) {
    MAX_LEVEL.store(filter.max_level().map_or(0, |l| l as u8), Ordering::Relaxed);
    *FILTER.write().unwrap_or_else(|p| p.into_inner()) = Some(filter);
}

/// Sets the output format.
pub fn set_format(format: Format) {
    *FORMAT.write().unwrap_or_else(|p| p.into_inner()) = format;
}

/// Sends records to `writer` instead of standard error.
pub fn set_output(writer: impl Write + Send + 'static) {
    *OUTPUT.lock().unwrap_or_else(|p| p.into_inner()) = Some(Box::new(writer));
}

/// Returns `true` if a record at `level` for `target` would be written.
pub fn enabled(level: Level, target: &str) -> bool {
    if level as u8 > MAX_LEVEL.load(Ordering::Relaxed) {
        return false;
    }
    match &*FILTER.read().unwrap_or_else(|p| p.into_inner()) {
        Some(filter) => filter.allows(level, target),
        None => level <= Level::Info,
    }
}

/// Writes one record if the filter allows it.
pub fn write(level: Level, target: &str, message: &dyn Display, fields: &[(&str, &dyn Display)]) {
    if !enabled(level, target) {
        return;
    }
    let format = *FORMAT.read().unwrap_or_else(|p| p.into_inner());
    let line = format::render(format, SystemTime::now(), level, target, message, fields);
    let mut output = OUTPUT.lock().unwrap_or_else(|p| p.into_inner());
    let _ = match output.as_mut() {
        Some(writer) => writer
            .write_all(line.as_bytes())
            .and_then(|()| writer.flush()),
        None => std::io::stderr().lock().write_all(line.as_bytes()),
    };
}

/// A logger for one target, usually a `const` per module or component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Logger {
    target: &'static str,
}

impl Logger {
    /// A logger for `target`, such as `"shop"` or `"shop::db"`.
    pub const fn new(target: &'static str) -> Logger {
        Logger { target }
    }

    /// The target name.
    pub const fn target(&self) -> &'static str {
        self.target
    }

    /// Returns `true` if records at `level` would be written; use it to skip
    /// expensive work.
    pub fn enabled(&self, level: Level) -> bool {
        enabled(level, self.target)
    }

    /// Writes a record with structured fields.
    pub fn event(&self, level: Level, message: impl Display, fields: &[(&str, &dyn Display)]) {
        write(level, self.target, &message, fields);
    }

    /// Writes an error record.
    pub fn error(&self, message: impl Display) {
        write(Level::Error, self.target, &message, &[]);
    }

    /// Writes a warning record.
    pub fn warn(&self, message: impl Display) {
        write(Level::Warn, self.target, &message, &[]);
    }

    /// Writes an info record.
    pub fn info(&self, message: impl Display) {
        write(Level::Info, self.target, &message, &[]);
    }

    /// Writes a debug record.
    pub fn debug(&self, message: impl Display) {
        write(Level::Debug, self.target, &message, &[]);
    }

    /// Writes a trace record.
    pub fn trace(&self, message: impl Display) {
        write(Level::Trace, self.target, &message, &[]);
    }
}

/// Displays a duration in a short human form such as `1.2ms`, for log fields.
#[derive(Clone, Copy, Debug)]
pub struct Elapsed(pub std::time::Duration);

impl fmt::Display for Elapsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let nanos = self.0.as_nanos();
        match nanos {
            0..1_000 => write!(f, "{nanos}ns"),
            1_000..1_000_000 => write!(f, "{:.1}µs", nanos as f64 / 1e3),
            1_000_000..1_000_000_000 => write!(f, "{:.1}ms", nanos as f64 / 1e6),
            _ => write!(f, "{:.2}s", nanos as f64 / 1e9),
        }
    }
}
