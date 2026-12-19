// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai ETag.

use lyxvo_ai_etag::{Conditions, ETag, Outcome, TagList, if_range_matches};
use std::time::{Duration, UNIX_EPOCH};

const DATE: &str = "Sun, 06 Nov 1994 08:49:37 GMT";
const EARLIER: &str = "Sun, 06 Nov 1994 08:49:36 GMT";

fn modified() -> std::time::SystemTime {
    UNIX_EPOCH + Duration::from_secs(784_111_777) + Duration::from_millis(500)
}

#[test]
fn tags() {
    let strong = ETag::parse("\"xyzzy\"").unwrap();
    let weak = ETag::parse(" W/\"xyzzy\" ").unwrap();
    assert!(!strong.is_weak() && weak.is_weak());
    assert_eq!(strong.to_string(), "\"xyzzy\"");
    assert_eq!(weak.to_string(), "W/\"xyzzy\"");
    assert!(strong.weak_eq(&weak) && !strong.strong_eq(&weak) && strong.strong_eq(&strong));
    assert!(!weak.strong_eq(&weak));
    assert!(ETag::parse("xyzzy").is_err());
    assert!(ETag::parse("\"a\"b").is_err());
    assert!(ETag::parse("w/\"a\"").is_err());
    assert!(ETag::strong("has\"quote").is_err());
    assert_eq!(ETag::parse("\"\"").unwrap().tag(), "");

    let a = ETag::from_content("Lyxvo.ai");
    assert_eq!(a, ETag::from_content(b"Lyxvo.ai"));
    assert_ne!(a, ETag::from_content("Lyxvo.ai!"));
    assert_eq!(a.tag().len(), 22);
    assert_eq!(ETag::parse(&a.to_string()), Ok(a));
    assert_eq!(
        ETag::from_metadata(4096, UNIX_EPOCH + Duration::from_secs(16)).to_string(),
        "W/\"1000-10.0\""
    );
}

#[test]
fn lists() {
    assert_eq!(TagList::parse(" * "), Ok(TagList::Any));
    let TagList::Tags(tags) = TagList::parse("\"a\", W/\"b\",,\"c,d\"").unwrap() else {
        panic!()
    };
    assert_eq!(
        tags.iter().map(ETag::tag).collect::<Vec<_>>(),
        ["a", "b", "c,d"]
    );
    assert!(TagList::parse("").is_err());
    assert!(TagList::parse("\"a\" \"b\"").is_err());
    assert!(TagList::parse("*, \"a\"").is_err());
}

#[test]
fn if_none_match() {
    let current = ETag::parse("\"v2\"").unwrap();
    let check = |value, method| {
        Conditions {
            if_none_match: Some(value),
            ..Conditions::default()
        }
        .evaluate(method, Some(&current), None)
    };
    assert_eq!(check("\"v2\"", "GET"), Outcome::NotModified);
    assert_eq!(check("W/\"v2\"", "HEAD"), Outcome::NotModified);
    assert_eq!(check("\"v1\", \"v2\"", "GET"), Outcome::NotModified);
    assert_eq!(check("\"v1\"", "GET"), Outcome::Proceed);
    assert_eq!(check("*", "GET"), Outcome::NotModified);
    assert_eq!(check("*", "PUT"), Outcome::PreconditionFailed);
    let missing = Conditions {
        if_none_match: Some("*"),
        ..Conditions::default()
    };
    assert_eq!(missing.evaluate("PUT", None, None), Outcome::Proceed);
}

#[test]
fn if_match() {
    let current = ETag::parse("\"v2\"").unwrap();
    let check = |value| {
        Conditions {
            if_match: Some(value),
            ..Conditions::default()
        }
        .evaluate("PUT", Some(&current), None)
    };
    assert_eq!(check("\"v2\""), Outcome::Proceed);
    assert_eq!(check("\"v1\""), Outcome::PreconditionFailed);
    assert_eq!(check("W/\"v2\""), Outcome::PreconditionFailed);
    assert_eq!(check("*"), Outcome::Proceed);
    assert_eq!(check("garbage"), Outcome::PreconditionFailed);
    let missing = Conditions {
        if_match: Some("*"),
        ..Conditions::default()
    };
    assert_eq!(
        missing.evaluate("PUT", None, None),
        Outcome::PreconditionFailed
    );
}

#[test]
fn dates() {
    let check = |c: Conditions<'_>, method| c.evaluate(method, None, Some(modified()));
    let ims = |v| Conditions {
        if_modified_since: Some(v),
        ..Conditions::default()
    };
    let ius = |v| Conditions {
        if_unmodified_since: Some(v),
        ..Conditions::default()
    };
    assert_eq!(check(ims(DATE), "GET"), Outcome::NotModified);
    assert_eq!(check(ims(EARLIER), "GET"), Outcome::Proceed);
    assert_eq!(check(ims(DATE), "POST"), Outcome::Proceed);
    assert_eq!(check(ims("yesterday"), "GET"), Outcome::Proceed);
    assert_eq!(check(ius(DATE), "PUT"), Outcome::Proceed);
    assert_eq!(check(ius(EARLIER), "PUT"), Outcome::PreconditionFailed);
    assert_eq!(check(ius("nonsense"), "PUT"), Outcome::Proceed);

    // If-None-Match wins over If-Modified-Since.
    let current = ETag::strong("v2").unwrap();
    let both = Conditions {
        if_none_match: Some("\"v1\""),
        if_modified_since: Some(DATE),
        ..Conditions::default()
    };
    assert_eq!(
        both.evaluate("GET", Some(&current), Some(modified())),
        Outcome::Proceed
    );
    // If-Match wins over If-Unmodified-Since.
    let both = Conditions {
        if_match: Some("\"v2\""),
        if_unmodified_since: Some(EARLIER),
        ..Conditions::default()
    };
    assert_eq!(
        both.evaluate("PUT", Some(&current), Some(modified())),
        Outcome::Proceed
    );
}

#[test]
fn if_range() {
    let current = ETag::strong("v2").unwrap();
    assert!(if_range_matches("\"v2\"", Some(&current), None));
    assert!(!if_range_matches("W/\"v2\"", Some(&current), None));
    assert!(!if_range_matches("\"v1\"", Some(&current), None));
    assert!(if_range_matches(DATE, None, Some(modified())));
    assert!(!if_range_matches(EARLIER, None, Some(modified())));
    assert!(!if_range_matches("junk", Some(&current), Some(modified())));
}
