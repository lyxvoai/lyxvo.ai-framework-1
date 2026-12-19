// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai JWT.

use lyxvo_ai_jwt::{Error, Jwt, Map, Value};
use std::time::{Duration, UNIX_EPOCH};

const KEY: &[u8] = b"Lyxvo.ai test key, 32 bytes long";

fn at(seconds: u64) -> std::time::SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn b64(data: &str) -> String {
    lyxvo_ai_base64::encode_url(data)
}

fn forge(header: &str, payload: &str, key: &[u8]) -> String {
    let input = format!("{}.{}", b64(header), b64(payload));
    let sig = lyxvo_ai_hmac::sign(key, &input);
    format!("{input}.{}", lyxvo_ai_base64::encode_url(sig))
}

#[test]
fn rfc_7515_example() {
    // RFC 7515, appendix A.1.
    let key = lyxvo_ai_base64::decode_url(
        "AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow",
    )
    .unwrap();
    let token = "eyJ0eXAiOiJKV1QiLA0KICJhbGciOiJIUzI1NiJ9.\
                 eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFtcGxlLmNvbS9pc19yb290Ijp0cnVlfQ.\
                 dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let jwt = Jwt::new(&key).issuer("joe");
    let claims = jwt.verify_at(token, at(1_300_819_000)).unwrap();
    assert_eq!(
        claims.get("http://example.com/is_root"),
        Some(&Value::Bool(true))
    );
    assert_eq!(jwt.verify_at(token, at(1_300_819_500)), Err(Error::Expired));
    assert_eq!(
        Jwt::new(&key)
            .issuer("ann")
            .verify_at(token, at(1_300_819_000)),
        Err(Error::Issuer)
    );
}

#[test]
fn issue_and_verify() {
    let jwt = Jwt::new(KEY).issuer("https://lyxvo.ai").audience("api");
    let extra = Map::new().with("role", "admin").with("sub", "ignored");
    let token = jwt.issue_with(
        "user-42",
        Duration::from_secs(900),
        extra,
        at(1_800_000_000),
    );
    let claims = jwt.verify_at(&token, at(1_800_000_100)).unwrap();
    assert_eq!(claims.get("sub").and_then(Value::as_str), Some("user-42"));
    assert_eq!(claims.get("role").and_then(Value::as_str), Some("admin"));
    assert_eq!(
        claims.get("exp").and_then(Value::as_u64),
        Some(1_800_000_900)
    );
    assert_eq!(
        claims.get("jti").and_then(Value::as_str).map(str::len),
        Some(22)
    );
    assert_eq!(jwt.verify_at(&token, at(1_800_000_960)).map(|_| ()), Ok(()));
    assert_eq!(
        jwt.verify_at(&token, at(1_800_000_961)),
        Err(Error::Expired)
    );
    assert_eq!(
        jwt.clone()
            .leeway(Duration::ZERO)
            .verify_at(&token, at(1_800_000_901)),
        Err(Error::Expired)
    );
    assert_eq!(
        Jwt::new(KEY)
            .issuer("https://lyxvo.ai")
            .audience("web")
            .verify_at(&token, at(1_800_000_000)),
        Err(Error::Audience)
    );
    assert_eq!(
        Jwt::new(&[1; 32]).verify_at(&token, at(1_800_000_000)),
        Err(Error::Signature)
    );
    assert!(
        jwt.verify(&jwt.issue("me", Duration::from_secs(60)))
            .is_ok()
    );
    assert!(!format!("{jwt:?}").contains("test key"));
}

#[test]
fn rejects_attacks() {
    let jwt = Jwt::new(KEY);
    let now = at(1_000);
    let payload = "{\"exp\":2000}";
    assert!(
        jwt.verify_at(&forge("{\"alg\":\"HS256\"}", payload, KEY), now)
            .is_ok()
    );
    // alg "none" and others are refused even with a valid HMAC.
    assert_eq!(
        jwt.verify_at(
            &format!("{}.{}.", b64("{\"alg\":\"none\"}"), b64(payload)),
            now
        ),
        Err(Error::Algorithm)
    );
    assert_eq!(
        jwt.verify_at(&forge("{\"alg\":\"HS512\"}", payload, KEY), now),
        Err(Error::Algorithm)
    );
    assert_eq!(
        jwt.verify_at(&forge("{\"alg\":\"hs256\"}", payload, KEY), now),
        Err(Error::Algorithm)
    );
    assert_eq!(
        jwt.verify_at(
            &forge("{\"alg\":\"HS256\",\"crit\":[\"x\"]}", payload, KEY),
            now
        ),
        Err(Error::Algorithm)
    );
    // Missing or invalid times.
    assert_eq!(
        jwt.verify_at(&forge("{\"alg\":\"HS256\"}", "{}", KEY), now),
        Err(Error::Expired)
    );
    assert_eq!(
        jwt.verify_at(
            &forge("{\"alg\":\"HS256\"}", "{\"exp\":\"2000\"}", KEY),
            now
        ),
        Err(Error::Malformed)
    );
    assert_eq!(
        jwt.verify_at(
            &forge("{\"alg\":\"HS256\"}", "{\"exp\":2000,\"nbf\":1100}", KEY),
            now
        ),
        Err(Error::NotYetValid)
    );
    assert!(
        jwt.verify_at(
            &forge("{\"alg\":\"HS256\"}", "{\"exp\":2000,\"nbf\":1050}", KEY),
            now
        )
        .is_ok()
    );
    // Audience as an array.
    let api = Jwt::new(KEY).audience("api");
    assert!(
        api.verify_at(
            &forge(
                "{\"alg\":\"HS256\"}",
                "{\"exp\":2000,\"aud\":[\"web\",\"api\"]}",
                KEY
            ),
            now
        )
        .is_ok()
    );
    // Structure.
    for bad in [
        "",
        "a.b",
        "a.b.c.d",
        "!!.!!.!!",
        &format!("{}.{}.x", b64("[]"), b64("{}")),
        &"a".repeat(9000),
    ] {
        assert!(jwt.verify_at(bad, now).is_err(), "{bad}");
    }
    let deep = format!(
        "{{\"exp\":2000,\"x\":{}{}}}",
        "[".repeat(100),
        "]".repeat(100)
    );
    assert_eq!(
        jwt.verify_at(&forge("{\"alg\":\"HS256\"}", &deep, KEY), now),
        Err(Error::Malformed)
    );
}
