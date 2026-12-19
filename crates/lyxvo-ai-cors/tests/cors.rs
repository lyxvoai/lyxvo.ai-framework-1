// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai CORS.

use lyxvo_ai_cors::{Cors, Preflight};

fn header<'a>(headers: &'a [(&'static str, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| v.as_str())
}

fn policy() -> Cors {
    Cors::new()
        .allow_origin("https://Lyxvo.ai")
        .allow_origin("https://*.lyxvo.ai")
        .allow_methods(["put", "DELETE"])
        .allow_headers(["Content-Type", "x-lyxvo-ai-token"])
        .expose_headers(["ETag"])
        .allow_credentials(true)
        .max_age(600)
}

#[test]
fn origins() {
    let cors = policy();
    assert!(cors.is_origin_allowed("https://lyxvo.ai"));
    assert!(cors.is_origin_allowed("https://app.lyxvo.ai"));
    assert!(cors.is_origin_allowed("https://a.b.lyxvo.ai:8443"));
    assert!(!cors.is_origin_allowed("https://evillyxvo.ai"));
    assert!(!cors.is_origin_allowed("http://app.lyxvo.ai"));
    assert!(!cors.is_origin_allowed("https://lyxvo.ai.evil.example"));
    assert!(!cors.is_origin_allowed("null"));
    assert!(!cors.is_origin_allowed("https://.lyxvo.ai"));
}

#[test]
fn preflight() {
    let cors = policy();
    let Preflight::Allowed(h) = cors.preflight(
        Some("https://app.lyxvo.ai"),
        Some("DELETE"),
        Some("content-type, X-Lyxvo-AI-Token"),
    ) else {
        panic!("expected allowed")
    };
    assert_eq!(
        header(&h, "Access-Control-Allow-Origin"),
        Some("https://app.lyxvo.ai")
    );
    assert_eq!(header(&h, "Access-Control-Allow-Credentials"), Some("true"));
    assert_eq!(header(&h, "Access-Control-Allow-Methods"), Some("DELETE"));
    assert_eq!(
        header(&h, "Access-Control-Allow-Headers"),
        Some("content-type, x-lyxvo-ai-token")
    );
    assert_eq!(header(&h, "Access-Control-Max-Age"), Some("600"));
    assert!(header(&h, "Vary").unwrap().starts_with("Origin"));

    assert!(matches!(
        cors.preflight(Some("https://lyxvo.ai"), Some("PATCH"), None),
        Preflight::Refused(_, "method not allowed")
    ));
    assert!(matches!(
        cors.preflight(Some("https://lyxvo.ai"), Some("GET"), Some("x-other")),
        Preflight::Refused(_, "header not allowed")
    ));
    assert!(matches!(
        cors.preflight(Some("https://evil.example"), Some("GET"), None),
        Preflight::Refused(_, "origin not allowed")
    ));
    assert_eq!(
        cors.preflight(None, Some("GET"), None),
        Preflight::NotPreflight
    );
    assert_eq!(
        cors.preflight(Some("https://lyxvo.ai"), None, None),
        Preflight::NotPreflight
    );
    assert!(matches!(
        cors.preflight_with(Some("https://lyxvo.ai"), Some("GET"), None, true),
        Preflight::Refused(..)
    ));
    let open = policy().allow_private_network(true);
    let Preflight::Allowed(h) =
        open.preflight_with(Some("https://lyxvo.ai"), Some("GET"), None, true)
    else {
        panic!()
    };
    assert_eq!(
        header(&h, "Access-Control-Allow-Private-Network"),
        Some("true")
    );
}

#[test]
fn responses() {
    let cors = policy();
    let h = cors.response_headers(Some("https://lyxvo.ai"));
    assert_eq!(
        header(&h, "Access-Control-Allow-Origin"),
        Some("https://lyxvo.ai")
    );
    assert_eq!(header(&h, "Access-Control-Expose-Headers"), Some("etag"));
    assert_eq!(header(&h, "Vary"), Some("Origin"));
    let h = cors.response_headers(Some("https://evil.example"));
    assert_eq!(h, vec![("Vary", "Origin".to_string())]);

    let public = Cors::public();
    let h = public.response_headers(Some("https://anyone.example"));
    assert_eq!(h, vec![("Access-Control-Allow-Origin", "*".to_string())]);
    let echo = Cors::public().allow_credentials(true);
    let h = echo.response_headers(Some("https://anyone.example"));
    assert_eq!(
        header(&h, "Access-Control-Allow-Origin"),
        Some("https://anyone.example")
    );
    let Preflight::Allowed(h) =
        public.preflight(Some("https://x.example"), Some("GET"), Some("anything"))
    else {
        panic!()
    };
    assert_eq!(header(&h, "Access-Control-Allow-Headers"), Some("anything"));
}

#[test]
#[should_panic]
fn origin_with_path_panics() {
    let _ = Cors::new().allow_origin("https://lyxvo.ai/app");
}
