// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai CSRF.

use lyxvo_ai_csrf::{Csrf, Error, Request, origin_allowed};
use std::time::{Duration, UNIX_EPOCH};

const KEY: &[u8] = b"Lyxvo.ai test key, 32 bytes long";

#[test]
fn tokens() {
    let csrf = Csrf::new(KEY).max_age(Duration::from_secs(600));
    let t0 = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let token = csrf.token_at("s1", t0);
    assert_eq!(token.len(), 75);
    assert_ne!(token, csrf.token_at("s1", t0));
    assert_eq!(csrf.verify_at("s1", &token, t0), Ok(()));
    assert_eq!(
        csrf.verify_at("s1", &token, t0 + Duration::from_secs(600)),
        Ok(())
    );
    assert_eq!(
        csrf.verify_at("s1", &token, t0 + Duration::from_secs(601)),
        Err(Error::Expired)
    );
    assert_eq!(
        csrf.verify_at("s1", &token, t0 - Duration::from_secs(120)),
        Err(Error::Expired)
    );
    assert_eq!(csrf.verify_at("s2", &token, t0), Err(Error::BadSignature));
    assert_eq!(
        Csrf::new(&[7; 32]).verify_at("s1", &token, t0),
        Err(Error::BadSignature)
    );
    assert_eq!(csrf.verify_at("s1", "", t0), Err(Error::Malformed));
    assert_eq!(csrf.verify_at("s1", &token[1..], t0), Err(Error::Malformed));
    assert_eq!(
        csrf.verify_at("s1", &"A".repeat(500), t0),
        Err(Error::Malformed)
    );
    // Flipping any character breaks the token.
    for i in 0..token.len() {
        let mut bytes = token.clone().into_bytes();
        bytes[i] = if bytes[i] == b'A' { b'B' } else { b'A' };
        assert!(
            csrf.verify_at("s1", &String::from_utf8(bytes).unwrap(), t0)
                .is_err()
        );
    }
    // Session ids cannot be shifted into the nonce.
    assert_eq!(
        csrf.verify_at("s", &csrf.token_at("s1", t0), t0),
        Err(Error::BadSignature)
    );
    assert!(csrf.verify("s1", &csrf.token("s1")).is_ok());
    assert!(!format!("{csrf:?}").contains("Lyxvo.ai test key"));
}

#[test]
#[should_panic]
fn short_key_panics() {
    let _ = Csrf::new(b"short");
}

#[test]
fn origins() {
    let allowed = ["https://lyxvo.ai", "https://www.lyxvo.ai/"];
    let post = |site, origin, referer| Request {
        method: "POST",
        sec_fetch_site: site,
        origin,
        referer,
    };
    assert!(origin_allowed(
        &Request {
            method: "GET",
            ..Request::default()
        },
        &allowed
    ));
    assert!(origin_allowed(
        &post(Some("same-origin"), None, None),
        &allowed
    ));
    assert!(origin_allowed(&post(Some("none"), None, None), &allowed));
    assert!(!origin_allowed(
        &post(Some("cross-site"), Some("https://lyxvo.ai"), None),
        &allowed
    ));
    assert!(!origin_allowed(
        &post(Some("same-site"), None, None),
        &allowed
    ));
    assert!(origin_allowed(
        &post(None, Some("https://lyxvo.ai"), None),
        &allowed
    ));
    assert!(origin_allowed(
        &post(None, Some("https://WWW.lyxvo.ai"), None),
        &allowed
    ));
    assert!(!origin_allowed(
        &post(None, Some("https://evil.example"), None),
        &allowed
    ));
    assert!(!origin_allowed(&post(None, Some("null"), None), &allowed));
    assert!(origin_allowed(
        &post(None, None, Some("https://lyxvo.ai/form?x=1")),
        &allowed
    ));
    assert!(!origin_allowed(
        &post(None, None, Some("https://lyxvo.ai.evil.example/")),
        &allowed
    ));
    assert!(!origin_allowed(
        &post(None, None, Some("https://evil.example/https://lyxvo.ai")),
        &allowed
    ));
    assert!(!origin_allowed(&post(None, None, None), &allowed));
    assert!(!origin_allowed(
        &post(Some("unknown"), Some("https://evil.example"), None),
        &allowed
    ));
}
