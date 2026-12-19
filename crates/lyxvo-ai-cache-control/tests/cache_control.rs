// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai Cache-Control.

use lyxvo_ai_cache_control::{CacheControl, ONE_YEAR};

#[test]
fn presets() {
    assert_eq!(CacheControl::private_data().to_string(), "no-store");
    assert_eq!(CacheControl::revalidate().to_string(), "no-cache");
    assert_eq!(CacheControl::immutable().get_max_age(), Some(ONE_YEAR));
    assert_eq!(
        CacheControl::new()
            .private()
            .max_age(30)
            .max_age(60)
            .to_string(),
        "private, max-age=60"
    );
    assert_eq!(
        CacheControl::new()
            .no_transform()
            .must_revalidate()
            .stale_if_error(86400)
            .to_string(),
        "no-transform, must-revalidate, stale-if-error=86400"
    );
    assert_eq!(
        CacheControl::new()
            .directive("No-Cache", Some("Set-Cookie, ETag"))
            .to_string(),
        "no-cache=\"Set-Cookie, ETag\""
    );
}

#[test]
fn parses() {
    let cc =
        CacheControl::parse("Public,MAX-AGE=600 , s-maxage=\"60\",private=\"x\\\"y\", ,max-age=1")
            .unwrap();
    assert!(cc.has("public"));
    assert_eq!(cc.get_max_age(), Some(600));
    assert_eq!(cc.get_s_maxage(), Some(60));
    assert_eq!(cc.get("private"), Some("x\"y"));
    assert_eq!(cc.iter().count(), 4);
    assert_eq!(CacheControl::parse("").unwrap(), CacheControl::new());
    assert_eq!(
        CacheControl::parse("max-age=99999999999")
            .unwrap()
            .get_max_age(),
        Some(u32::MAX)
    );
    assert_eq!(
        CacheControl::parse("max-age=-1").unwrap().get_max_age(),
        None
    );
    for bad in ["max-age=\"5", "max age=5", "=5", "max-age=5 6", "a=b c"] {
        assert!(CacheControl::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn round_trip() {
    for text in [
        "public, max-age=31536000, immutable",
        "no-cache=\"set-cookie\"",
        "x-lyxvo-ai=\"a b\\\\c\"",
    ] {
        let cc = CacheControl::parse(text).unwrap();
        assert_eq!(CacheControl::parse(&cc.to_string()).unwrap(), cc);
    }
}

#[test]
fn shared_lifetime() {
    assert_eq!(
        CacheControl::parse("max-age=60, s-maxage=600")
            .unwrap()
            .shared_lifetime(),
        Some(600)
    );
    assert_eq!(
        CacheControl::parse("max-age=60").unwrap().shared_lifetime(),
        Some(60)
    );
    assert_eq!(
        CacheControl::parse("private, max-age=60")
            .unwrap()
            .shared_lifetime(),
        None
    );
    assert_eq!(
        CacheControl::parse("no-store").unwrap().shared_lifetime(),
        None
    );
    assert_eq!(
        CacheControl::parse("no-cache, max-age=60")
            .unwrap()
            .shared_lifetime(),
        Some(0)
    );
    assert_eq!(CacheControl::new().shared_lifetime(), None);
}
