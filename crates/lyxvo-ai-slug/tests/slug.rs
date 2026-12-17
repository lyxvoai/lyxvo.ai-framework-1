// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai slug.

use lyxvo_ai_slug::*;

#[test]
fn basic() {
    assert_eq!(slugify("Hello, World!"), "hello-world");
    assert_eq!(
        slugify("  --Lyxvo.ai  Framework 2026-- "),
        "lyxvo-ai-framework-2026"
    );
    assert_eq!(slugify("Don't stop"), "dont-stop");
    assert_eq!(slugify("snake_case_name"), "snake-case-name");
    assert_eq!(slugify(""), "");
    assert_eq!(slugify("!!!"), "");
    assert_eq!(slugify("日本語"), "");
    assert_eq!(slugify("Rust 日本 Web"), "rust-web");
}

#[test]
fn folds_latin() {
    assert_eq!(slugify("Crème Brûlée"), "creme-brulee");
    assert_eq!(
        slugify("Straße Æsir Œuvre Þorn"),
        "strasse-aesir-oeuvre-thorn"
    );
    assert_eq!(slugify("Łódź Ćevapi Šiška"), "lodz-cevapi-siska");
    assert_eq!(slugify("Rock & Roll"), "rock-and-roll");
    assert_eq!(slugify("Cafe\u{301}"), "cafe");
    assert_eq!(slugify("İstanbul ışık"), "istanbul-isik");
}

#[test]
fn max_length() {
    assert_eq!(slugify_max("one two three", 9), "one-two");
    assert_eq!(slugify_max("one two three", 7), "one-two");
    assert_eq!(slugify_max("one two three", 3), "one");
    assert_eq!(slugify_max("abcdefgh", 4), "abcd");
    assert_eq!(slugify_max("strasse ß", 8), "strasse");
    assert_eq!(slugify_max("anything", 0), "");
    for len in 0..30 {
        let slug = slugify_max("The quick brown fox jumps over the lazy dog", len);
        assert!(slug.len() <= len);
        assert!(slug.is_empty() || is_slug(&slug), "{slug}");
    }
}

#[test]
fn validation() {
    assert!(is_slug("hello-world-2"));
    assert!(!is_slug(""));
    assert!(!is_slug("-a"));
    assert!(!is_slug("a-"));
    assert!(!is_slug("a--b"));
    assert!(!is_slug("Hello"));
    assert!(!is_slug("a_b"));
    for text in ["Hello", "x y z", "Ünïcödé — test", "A&B", "  "] {
        let slug = slugify(text);
        assert!(slug.is_empty() || is_slug(&slug));
    }
}

#[test]
fn unique_slugs() {
    let mut slugs = Slugs::new();
    assert_eq!(slugs.unique("Intro"), "intro");
    assert_eq!(slugs.unique("Intro"), "intro-2");
    assert_eq!(slugs.unique("intro 2"), "intro-2-2");
    assert_eq!(slugs.unique("Intro"), "intro-3");
    assert_eq!(slugs.unique("日本"), "section");
    assert_eq!(slugs.unique("!!"), "section-2");
    let mut custom = Slugs::with_fallback("Post");
    assert_eq!(custom.unique(""), "post");
}
