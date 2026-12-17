// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai cookie.

use std::time::{Duration, UNIX_EPOCH};

use lyxvo_ai_cookie::*;

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

#[test]
fn parses_cookie_header() {
    let pairs: Vec<_> = parse("a=1; b=2;c=3 ;  d = \"4\" ; e=; =x; junk; f=a=b").collect();
    assert_eq!(
        pairs,
        [
            ("a", "1"),
            ("b", "2"),
            ("c", "3"),
            ("d", "4"),
            ("e", ""),
            ("f", "a=b")
        ]
    );
    assert_eq!(parse("").count(), 0);
    assert_eq!(get("x=1; y=2; x=3", "x"), Some("1"));
    assert_eq!(get("x=1", "y"), None);
}

#[test]
fn builds_set_cookie() {
    let cookie = SetCookie::new("sid", "abc")
        .path("/")
        .domain("lyxvo.ai")
        .max_age(Duration::from_secs(60))
        .expires(UNIX_EPOCH + Duration::from_secs(784_111_777))
        .secure()
        .http_only()
        .same_site(SameSite::Strict)
        .partitioned();
    assert_eq!(
        cookie.to_string(),
        "sid=abc; Path=/; Domain=lyxvo.ai; Max-Age=60; Expires=Sun, 06 Nov 1994 08:49:37 GMT; \
         Secure; HttpOnly; SameSite=Strict; Partitioned"
    );
    assert_eq!(SetCookie::new("a", "b").to_string(), "a=b");
    assert_eq!((cookie.name(), cookie.value()), ("sid", "abc"));
}

#[test]
fn same_site_none_adds_secure() {
    let cookie = SetCookie::new("a", "b").same_site(SameSite::None);
    assert_eq!(cookie.to_string(), "a=b; Secure; SameSite=None");
}

#[test]
fn removal() {
    assert_eq!(
        SetCookie::removal("sid").path("/").to_string(),
        "sid=; Path=/; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT"
    );
}

#[test]
fn rejects_invalid_names_and_values() {
    assert_eq!(SetCookie::try_new("", "v"), Err(CookieError::InvalidName));
    assert_eq!(
        SetCookie::try_new("a b", "v"),
        Err(CookieError::InvalidName)
    );
    assert_eq!(
        SetCookie::try_new("a;b", "v"),
        Err(CookieError::InvalidName)
    );
    assert_eq!(
        SetCookie::try_new("a", "x y"),
        Err(CookieError::InvalidValue)
    );
    assert_eq!(
        SetCookie::try_new("a", "x;y"),
        Err(CookieError::InvalidValue)
    );
    assert_eq!(
        SetCookie::try_new("a", "x,y"),
        Err(CookieError::InvalidValue)
    );
    assert_eq!(SetCookie::try_new("a", "é"), Err(CookieError::InvalidValue));
    assert!(SetCookie::try_new("a", "\"quoted\"").is_ok());
    assert!(is_valid_value("base64url-_=."));
}

#[test]
#[should_panic(expected = "[Lyxvo.ai] invalid cookie value")]
fn new_panics_on_invalid_value() {
    let _ = SetCookie::new("a", "bad value");
}

#[test]
fn prefix_rules() {
    let host = SetCookie::new("__Host-sid", "1");
    assert_eq!(host.clone().validate(), Err(CookieError::PrefixRules));
    assert_eq!(
        host.clone().secure().validate(),
        Err(CookieError::PrefixRules)
    );
    assert!(host.clone().secure().path("/").validate().is_ok());
    assert_eq!(
        host.secure().path("/").domain("lyxvo.ai").validate(),
        Err(CookieError::PrefixRules)
    );
    let secure = SetCookie::new("__Secure-sid", "1");
    assert_eq!(secure.clone().validate(), Err(CookieError::PrefixRules));
    assert!(secure.secure().validate().is_ok());
    assert_eq!(
        SetCookie::new("a", "b").path("/x;y").validate(),
        Err(CookieError::InvalidAttribute)
    );
}

#[test]
fn signing() {
    let signer = Signer::new(KEY);
    let signed = signer.sign("user", "42");
    assert!(signed.starts_with("42."));
    assert!(is_valid_value(&signed));
    assert_eq!(signer.verify("user", &signed), Some("42"));
    assert_eq!(
        signer.verify("admin", &signed),
        None,
        "bound to the cookie name"
    );
    assert_eq!(signer.verify("user", &signed.replacen("42", "43", 1)), None);
    assert_eq!(signer.verify("user", "42"), None);
    assert_eq!(signer.verify("user", "42.AAAA"), None);
    assert_eq!(signer.verify("user", "42.!!!"), None);
    let other = Signer::new(b"another key that is 32 bytes lon");
    assert_eq!(other.verify("user", &signed), None);
    let dotted = signer.sign("v", "a.b.c");
    assert_eq!(signer.verify("v", &dotted), Some("a.b.c"));
    assert_eq!(format!("{signer:?}"), "Signer { key: <hidden> }");
}

#[test]
#[should_panic(expected = "at least 32 bytes")]
fn short_key_panics() {
    let _ = Signer::new(b"short");
}

#[test]
fn known_signature() {
    // HMAC-SHA256(key, "user=42"), cross-checked with Python's hmac module.
    let signed = Signer::new(KEY).sign("user", "42");
    assert_eq!(signed, "42.P64QF5YwWuHhCzfzuPLNqspz1MkD5QCfq4Ym1t8tPpY");
}
