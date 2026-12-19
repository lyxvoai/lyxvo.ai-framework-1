// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai Accept.

use lyxvo_ai_accept::{encoding, language, media_type, parse};

#[test]
fn parses() {
    let prefs =
        parse("text/html;level=1;q=0.5;ext=1, text/*;q=0, */*;q=1.000, bad;q=2, x;q=0.1234, ,");
    let values: Vec<_> = prefs.iter().map(|p| (p.value, p.q)).collect();
    assert_eq!(values, [("text/html", 0.5), ("text/*", 0.0), ("*/*", 1.0)]);
    assert_eq!(prefs[0].params, [("level", "1")]);
}

#[test]
fn media_types() {
    let offers = ["text/html", "application/json"];
    assert_eq!(media_type(None, &offers), Some("text/html"));
    assert_eq!(
        media_type(Some("application/json"), &offers),
        Some("application/json")
    );
    assert_eq!(
        media_type(Some("application/*"), &offers),
        Some("application/json")
    );
    assert_eq!(media_type(Some("*/*"), &offers), Some("text/html"));
    assert_eq!(
        media_type(Some("text/html;q=0.5, application/json"), &offers),
        Some("application/json")
    );
    assert_eq!(media_type(Some("image/png"), &offers), None);
    // The specific entry overrides the wildcard, even with a lower weight.
    assert_eq!(
        media_type(Some("*/*;q=0.9, text/html;q=0"), &offers),
        Some("application/json")
    );
    assert_eq!(
        media_type(Some("TEXT/HTML"), &["text/html; charset=utf-8"]),
        Some("text/html; charset=utf-8")
    );
}

#[test]
fn languages() {
    let offers = ["id", "en-US", "en"];
    assert_eq!(language(None, &offers), Some("id"));
    assert_eq!(language(Some("en-US,en;q=0.9"), &offers), Some("en-US"));
    assert_eq!(language(Some("en-GB"), &offers), Some("en"));
    assert_eq!(language(Some("en"), &["en-US"]), Some("en-US"));
    assert_eq!(language(Some("fr, *;q=0.1"), &offers), Some("id"));
    assert_eq!(language(Some("fr"), &offers), None);
    assert_eq!(language(Some("id-ID, en;q=0.5"), &offers), Some("id"));
    assert_eq!(language(Some("ID"), &["id"]), Some("id"));
    assert_eq!(language(Some("en"), &["eng"]), None);
}

#[test]
fn encodings() {
    let offers = ["br", "gzip"];
    assert_eq!(encoding(None, &offers), None);
    assert_eq!(encoding(Some("gzip, deflate, br"), &offers), Some("br"));
    assert_eq!(encoding(Some("gzip;q=1, br;q=0.5"), &offers), Some("gzip"));
    assert_eq!(encoding(Some("x-gzip"), &["gzip"]), Some("gzip"));
    assert_eq!(encoding(Some("*"), &offers), Some("br"));
    assert_eq!(encoding(Some("*;q=0, gzip"), &offers), Some("gzip"));
    assert_eq!(encoding(Some("identity"), &offers), None);
    assert_eq!(encoding(Some("gzip;q=0.5, identity;q=1"), &offers), None);
    assert_eq!(encoding(Some(""), &offers), None);
}
