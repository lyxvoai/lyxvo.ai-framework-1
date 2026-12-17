// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Tests for Lyxvo.ai html.

use std::borrow::Cow;

use lyxvo_ai_html::*;

#[test]
fn clean_text_is_borrowed() {
    assert!(matches!(escape_text("Lyxvo.ai"), Cow::Borrowed("Lyxvo.ai")));
    assert!(matches!(escape_attr("plain"), Cow::Borrowed(_)));
    assert!(matches!(unescape("no refs"), Cow::Borrowed(_)));
    assert!(matches!(escape_text("a \"quote\""), Cow::Borrowed(_)));
}

#[test]
fn escapes_every_special_character() {
    assert_eq!(escape_text("&<>\"'"), "&amp;&lt;&gt;\"'");
    assert_eq!(escape_attr("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
    assert_eq!(Escape("&<>\"'").to_string(), "&amp;&lt;&gt;&quot;&#39;");
}

#[test]
fn keeps_unicode() {
    assert_eq!(escape_text("héllo <wörld> ✓"), "héllo &lt;wörld&gt; ✓");
}

#[test]
fn push_appends() {
    let mut out = String::from("<p>");
    push_text(&mut out, "1 < 2");
    out.push_str("</p><a title=\"");
    push_attr(&mut out, "\"x\"");
    out.push_str("\">");
    assert_eq!(out, "<p>1 &lt; 2</p><a title=\"&quot;x&quot;\">");
}

#[test]
fn round_trip() {
    for input in [
        "",
        "a&b",
        "<script>alert('x')</script>",
        "\"quoted\" & 'single'",
        "日本語 & ü",
    ] {
        assert_eq!(unescape(&escape_attr(input)), input);
        assert_eq!(unescape(&escape_text(input)), input);
    }
}

#[test]
fn unescape_references() {
    assert_eq!(unescape("&amp;&lt;&gt;&quot;&apos;&#39;&#x27;"), "&<>\"'''");
    assert_eq!(unescape("&#65;&#x42;&#X43;"), "ABC");
    assert_eq!(
        unescape("&copy; 2026 &mdash; Lyxvo.ai"),
        "© 2026 — Lyxvo.ai"
    );
    assert_eq!(
        unescape("&#0;&#xD800;&#x110000;"),
        "\u{fffd}\u{fffd}\u{fffd}"
    );
}

#[test]
fn unescape_keeps_malformed() {
    assert_eq!(unescape("AT&T"), "AT&T");
    assert_eq!(unescape("&unknown;"), "&unknown;");
    assert_eq!(unescape("&amp"), "&amp");
    assert_eq!(unescape("&#;&#x;&#xZZ;"), "&#;&#x;&#xZZ;");
    assert_eq!(unescape("&&lt;"), "&<");
    assert_eq!(unescape("&"), "&");
    assert_eq!(unescape("&#99999999999;"), "&#99999999999;");
}

#[test]
fn element_names() {
    assert!(is_void_element("br"));
    assert!(is_void_element("IMG"));
    assert!(!is_void_element("div"));
    assert!(is_valid_tag_name("lyxvo-ai-spark"));
    assert!(is_valid_tag_name("h1"));
    assert!(!is_valid_tag_name("1h"));
    assert!(!is_valid_tag_name(""));
    assert!(!is_valid_tag_name("a b"));
    assert!(is_valid_attr_name("data-id"));
    assert!(is_valid_attr_name("aria-label"));
    assert!(!is_valid_attr_name("on click"));
    assert!(!is_valid_attr_name("a=b"));
    assert!(!is_valid_attr_name("\"x"));
    assert!(!is_valid_attr_name(""));
}
