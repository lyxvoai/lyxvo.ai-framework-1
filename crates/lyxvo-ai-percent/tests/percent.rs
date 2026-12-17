// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai percent.

use std::borrow::Cow;

use lyxvo_ai_percent::*;

#[test]
fn borrowed_when_unchanged() {
    assert!(matches!(
        encode("Lyxvo.ai", COMPONENT),
        Cow::Borrowed("Lyxvo.ai")
    ));
    assert!(matches!(decode("plain"), Cow::Borrowed(b"plain")));
    assert!(matches!(
        decode_utf8("100%").unwrap(),
        Cow::Borrowed("100%")
    ));
}

#[test]
fn component_set() {
    assert_eq!(
        encode("a b&c=d/e?f#g", COMPONENT),
        "a%20b%26c%3Dd%2Fe%3Ff%23g"
    );
    assert_eq!(encode("-._~!*'()", COMPONENT), "-._~!*'()");
    assert_eq!(encode("100%", COMPONENT), "100%25");
    assert_eq!(encode("é", COMPONENT), "%C3%A9");
}

#[test]
fn path_and_query_sets() {
    assert_eq!(encode("/a b/c?d", PATH), "/a%20b/c%3Fd");
    assert_eq!(encode("a=1&b=2 3#x", QUERY), "a=1&b=2%203%23x");
    assert_eq!(encode("it's", QUERY), "it's");
    assert_eq!(encode("it's", SPECIAL_QUERY), "it%27s");
    assert_eq!(encode("a`b", FRAGMENT), "a%60b");
    assert_eq!(encode("user:pass", USERINFO), "user%3Apass");
}

#[test]
fn unreserved_and_alphanumeric() {
    assert_eq!(encode("AZaz09-._~", UNRESERVED), "AZaz09-._~");
    assert_eq!(
        encode("!*'();:@&=+$,/?#[]", UNRESERVED),
        "%21%2A%27%28%29%3B%3A%40%26%3D%2B%24%2C%2F%3F%23%5B%5D"
    );
    assert_eq!(encode("a-b.c", NON_ALPHANUMERIC), "a%2Db%2Ec");
}

#[test]
fn controls_always_encoded_in_sets() {
    for set in [
        CONTROLS, FRAGMENT, QUERY, PATH, USERINFO, COMPONENT, UNRESERVED,
    ] {
        assert_eq!(encode("\0\t\n\x7f", set), "%00%09%0A%7F");
    }
}

#[test]
fn custom_sets() {
    const SET: ByteSet = ByteSet::EMPTY.add(b'x').union(ByteSet::EMPTY.add(b'y'));
    assert!(SET.contains(b'x') && SET.contains(b'y') && !SET.contains(b'z'));
    assert!(SET.contains(0xff));
    assert!(!SET.remove(b'x').contains(b'x'));
    assert_eq!(encode("xyz", SET), "%78%79z");
    assert_eq!(encode("é", ByteSet::EMPTY), "%C3%A9");
}

#[test]
fn display_and_push() {
    assert_eq!(
        Encoded::new("a b/é", COMPONENT).to_string(),
        "a%20b%2F%C3%A9"
    );
    let mut out = String::from("q=");
    push_encoded(&mut out, "x y", COMPONENT);
    assert_eq!(out, "q=x%20y");
}

#[test]
fn decoding() {
    assert_eq!(decode("a%20b%2fc").as_ref(), b"a b/c");
    assert_eq!(decode("%zz%4%").as_ref(), b"%zz%4%");
    assert_eq!(decode("%%41").as_ref(), b"%A");
    assert_eq!(decode("%FF").as_ref(), [0xff]);
    assert!(decode_utf8("%FF").is_err());
    assert_eq!(decode_utf8_lossy("%FFok"), "\u{fffd}ok");
    assert_eq!(decode_utf8("%E6%97%A5%E6%9C%AC").unwrap(), "日本");
}

#[test]
fn round_trip_every_byte() {
    let all: Vec<u8> = (0..=255).collect();
    for set in [COMPONENT, PATH, QUERY, UNRESERVED, NON_ALPHANUMERIC] {
        let encoded = encode(&all, set);
        assert!(encoded.is_ascii());
        assert_eq!(decode(encoded.as_ref()).as_ref(), all.as_slice());
    }
}
