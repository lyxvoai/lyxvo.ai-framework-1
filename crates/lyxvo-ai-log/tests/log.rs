// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai log. Logging state is global, so everything that
//! writes runs in one test.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lyxvo_ai_log::*;

#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Buffer {
    fn take(&self) -> Vec<String> {
        let bytes = std::mem::take(&mut *self.0.lock().unwrap());
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

const SHOP: Logger = Logger::new("shop");
const DB: Logger = Logger::new("shop::db");
const OTHER: Logger = Logger::new("shopping");

#[test]
fn writes_filtered_records() {
    let buffer = Buffer::default();
    set_output(buffer.clone());

    set_filter(Filter::new(Level::Info));
    SHOP.info("started");
    SHOP.debug("hidden");
    SHOP.error(format_args!("failed {}", 42));
    let lines = buffer.take();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].ends_with(" INFO  shop: started"), "{}", lines[0]);
    assert!(lines[1].ends_with(" ERROR shop: failed 42"));

    set_filter(Filter::parse("warn,shop=debug,shop::db=off").unwrap());
    SHOP.debug("shop debug");
    SHOP.trace("shop trace");
    DB.error("db error");
    OTHER.info("other info");
    OTHER.warn("other warn");
    let lines = buffer.take();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].ends_with("shop: shop debug"));
    assert!(lines[1].ends_with("shopping: other warn"));
    assert!(SHOP.enabled(Level::Debug));
    assert!(!DB.enabled(Level::Error));

    set_filter(Filter::new(Level::Trace));
    set_format(Format::Json);
    SHOP.event(
        Level::Info,
        "order paid",
        &[
            ("order", &1042),
            ("took", &Elapsed(Duration::from_micros(1500))),
        ],
    );
    let lines = buffer.take();
    let value = lyxvo_ai_json::parse(&lines[0]).unwrap();
    assert_eq!(value.get("level").and_then(|v| v.as_str()), Some("info"));
    assert_eq!(value.get("target").and_then(|v| v.as_str()), Some("shop"));
    assert_eq!(
        value.get("message").and_then(|v| v.as_str()),
        Some("order paid")
    );
    assert_eq!(value.get("order").and_then(|v| v.as_str()), Some("1042"));
    assert_eq!(value.get("took").and_then(|v| v.as_str()), Some("1.5ms"));

    set_format(Format::Text);
    set_filter(Filter::off());
    SHOP.error("nothing");
    assert!(buffer.take().is_empty());
    set_filter(Filter::new(Level::Info));
}

#[test]
fn filters() {
    let filter = Filter::parse(" debug , a=warn, a::b=trace , c=off ").unwrap();
    assert_eq!(filter.level_for("x"), Some(Level::Debug));
    assert_eq!(filter.level_for("a"), Some(Level::Warn));
    assert_eq!(filter.level_for("a::x"), Some(Level::Warn));
    assert_eq!(filter.level_for("a::b::c"), Some(Level::Trace));
    assert_eq!(filter.level_for("ab"), Some(Level::Debug));
    assert_eq!(filter.level_for("c"), None);
    assert_eq!(filter.max_level(), Some(Level::Trace));
    assert_eq!(Filter::parse("").unwrap(), Filter::new(Level::Info));
    assert_eq!(Filter::parse("off").unwrap().max_level(), None);
    assert_eq!(Filter::parse("loud"), Err(FilterError("loud".into())));
    assert_eq!(Filter::parse("=info"), Err(FilterError("=info".into())));
    assert_eq!(
        Filter::parse("a=b").unwrap_err().to_string(),
        "[Lyxvo.ai] invalid log filter part \"a=b\""
    );
    let replaced = Filter::off()
        .rule("a", Some(Level::Info))
        .rule("a", Some(Level::Error));
    assert_eq!(replaced.level_for("a"), Some(Level::Error));
}

#[test]
fn levels() {
    assert!(Level::Error < Level::Trace);
    assert_eq!("WARNING".parse::<Level>(), Ok(Level::Warn));
    assert_eq!(" Trace ".parse::<Level>(), Ok(Level::Trace));
    assert!("verbose".parse::<Level>().is_err());
    assert_eq!(Level::Debug.to_string(), "debug");
}

#[test]
fn elapsed_display() {
    assert_eq!(Elapsed(Duration::from_nanos(999)).to_string(), "999ns");
    assert_eq!(Elapsed(Duration::from_nanos(1_250)).to_string(), "1.2µs");
    assert_eq!(Elapsed(Duration::from_millis(12)).to_string(), "12.0ms");
    assert_eq!(Elapsed(Duration::from_millis(2_500)).to_string(), "2.50s");
}
