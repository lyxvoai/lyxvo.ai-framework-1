// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai form.

use lyxvo_ai_form::*;

fn pairs(input: &str) -> Vec<(String, String)> {
    parse(input)
        .map(|(n, v)| (n.into_owned(), v.into_owned()))
        .collect()
}

fn p(n: &str, v: &str) -> (String, String) {
    (n.to_string(), v.to_string())
}

#[test]
fn parses_pairs() {
    assert_eq!(pairs("a=1&b=2"), [p("a", "1"), p("b", "2")]);
    assert_eq!(pairs(""), []);
    assert_eq!(pairs("&&a=1&&"), [p("a", "1")]);
    assert_eq!(pairs("flag&x="), [p("flag", ""), p("x", "")]);
    assert_eq!(pairs("=v"), [p("", "v")]);
    assert_eq!(pairs("a=b=c"), [p("a", "b=c")]);
}

#[test]
fn decodes_names_and_values() {
    assert_eq!(
        pairs("q=a+b%20c&%E2%9C%93=%2B"),
        [p("q", "a b c"), p("✓", "+")]
    );
    assert_eq!(pairs("bad=%zz%"), [p("bad", "%zz%")]);
    assert_eq!(pairs("x=%FF"), [p("x", "\u{fffd}")]);
}

#[test]
fn lookups() {
    let query = "tag=rust&page=2&tag=web";
    assert_eq!(get(query, "page").unwrap(), "2");
    assert_eq!(get(query, "missing"), None);
    assert_eq!(get_all(query, "tag"), ["rust", "web"]);
}

#[test]
fn serializes() {
    assert_eq!(encode("a b&c=d+e"), "a+b%26c%3Dd%2Be");
    assert_eq!(encode("*-._"), "*-._");
    assert_eq!(encode("!'()~"), "%21%27%28%29%7E");
    assert_eq!(encode("é"), "%C3%A9");
    assert_eq!(serialize([("a", "1"), ("b c", "d e")]), "a=1&b+c=d+e");
    let mut s = Serializer::from_encoded("x=1");
    s.push("y", "2");
    assert_eq!(s.finish(), "x=1&y=2");
    assert!(Serializer::new().is_empty());
}

#[test]
fn round_trip() {
    let input = [
        ("name", "PT LYXVO DIGITAL TEKNOLOGI"),
        ("q", "a+b & c=d"),
        ("emoji", "🚀 100%"),
        ("", ""),
    ];
    let encoded = serialize(input);
    let back = pairs(&encoded);
    let expected: Vec<_> = input.iter().map(|(n, v)| p(n, v)).collect();
    assert_eq!(back, expected);
}
