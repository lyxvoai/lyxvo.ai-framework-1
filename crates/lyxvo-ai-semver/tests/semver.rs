// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai semver.

use lyxvo_ai_semver::{Requirement, Version};

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn parses_strictly() {
    let version = v("1.4.2-beta.1+build.007");
    assert_eq!((version.major, version.minor, version.patch), (1, 4, 2));
    assert_eq!(version.to_string(), "1.4.2-beta.1+build.007");
    assert_eq!(v("0.0.0").to_string(), "0.0.0");
    assert_eq!(v("1.0.0-0A.is.legal").to_string(), "1.0.0-0A.is.legal");
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.02.3",
        "1.2.03",
        "v1.2.3",
        " 1.2.3",
        "1.2.3-",
        "1.2.3-01",
        "1.2.3+",
        "1.2.3-a..b",
        "1.2.3-a_b",
        "1.2.3+a+b",
        "-1.2.3",
        "1.2.99999999999999999999",
    ] {
        assert!(Version::parse(bad).is_err(), "{bad}");
    }
    assert_eq!("2.0.0".parse::<Version>().unwrap(), Version::new(2, 0, 0));
}

#[test]
fn precedence() {
    // The example from the SemVer 2.0.0 specification, item 11.
    let order = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "2.0.0",
        "2.1.0",
        "2.1.1",
    ];
    for pair in order.windows(2) {
        assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
    }
    assert_eq!(v("1.0.0+a"), v("1.0.0+b"));
    assert_eq!(v("1.4.2").bump_patch(), v("1.4.3"));
    assert_eq!(v("1.4.2-rc.1").bump_patch(), v("1.4.2"));
    assert_eq!(v("1.4.2").bump_minor(), v("1.5.0"));
    assert_eq!(v("1.4.2").bump_major(), v("2.0.0"));
}

fn check(req: &str, yes: &[&str], no: &[&str]) {
    let r = Requirement::parse(req).unwrap();
    for version in yes {
        assert!(r.matches(&v(version)), "{req} should match {version}");
    }
    for version in no {
        assert!(!r.matches(&v(version)), "{req} should not match {version}");
    }
}

#[test]
fn caret_and_tilde() {
    check(
        "1.2.3",
        &["1.2.3", "1.9.9"],
        &["1.2.2", "2.0.0", "2.0.0-alpha"],
    );
    check("^1.2", &["1.2.0", "1.99.0"], &["1.1.9", "2.0.0"]);
    check("^1", &["1.0.0", "1.9.0"], &["0.9.0", "2.0.0"]);
    check("^0.2.3", &["0.2.3", "0.2.9"], &["0.3.0", "0.2.2"]);
    check("^0.2", &["0.2.0", "0.2.9"], &["0.3.0"]);
    check("^0.0.3", &["0.0.3"], &["0.0.4", "0.0.2"]);
    check("^0.0", &["0.0.0", "0.0.9"], &["0.1.0"]);
    check("^0", &["0.0.0", "0.9.9"], &["1.0.0"]);
    check("~1.2.3", &["1.2.3", "1.2.9"], &["1.3.0", "1.2.2"]);
    check("~1.2", &["1.2.0", "1.2.9"], &["1.3.0"]);
    check("~1", &["1.0.0", "1.9.0"], &["2.0.0"]);
}

#[test]
fn comparisons_and_wildcards() {
    check(
        ">=1.2, <2",
        &["1.2.0", "1.9.9"],
        &["1.1.9", "2.0.0", "2.0.0-rc.1"],
    );
    check(">1", &["2.0.0"], &["1.9.9"]);
    check(">1.2.3", &["1.2.4"], &["1.2.3"]);
    check("<=1.2", &["1.2.9", "0.1.0"], &["1.3.0"]);
    check("<1.2.3", &["1.2.2"], &["1.2.3", "1.2.3-alpha"]);
    check("=1.2.3", &["1.2.3", "1.2.3+build"], &["1.2.4"]);
    check("=1.2", &["1.2.0", "1.2.5"], &["1.3.0"]);
    check("*", &["0.0.1", "99.0.0"], &["1.0.0-beta"]);
    check("1.*", &["1.0.0", "1.9.9"], &["2.0.0"]);
    check("1.2.x", &["1.2.0", "1.2.9"], &["1.3.0"]);
}

#[test]
fn prereleases() {
    check(
        ">=1.2.3-alpha",
        &["1.2.3-alpha", "1.2.3-beta", "1.2.3", "1.3.0"],
        &["1.2.4-beta", "1.2.3-0"],
    );
    check(
        "^1.2.3-rc.1",
        &["1.2.3-rc.2", "1.2.3", "1.5.0"],
        &["1.2.3-beta", "1.5.0-rc.1"],
    );
    check(
        "=1.0.0-beta.2",
        &["1.0.0-beta.2"],
        &["1.0.0-beta.3", "1.0.0"],
    );
}

#[test]
fn requirement_text() {
    for bad in [
        "", ">=", ">=1.*", "1.*.3", "*.2", "1.2.3.4", "^v1", "1.2-rc", ">= 1.2,", "abc",
    ] {
        assert!(Requirement::parse(bad).is_err(), "{bad}");
    }
    let req = Requirement::parse(" >= 1.2 , <2.0.0-0 ,~3, 1.2.*,*,^0.1.2-rc.1").unwrap();
    assert_eq!(
        req.to_string(),
        ">=1.2, <2.0.0-0, ~3, 1.2.*, *, ^0.1.2-rc.1"
    );
    let versions = [v("1.0.0"), v("1.4.0"), v("2.0.0"), v("1.5.0-beta")];
    assert_eq!(
        Requirement::parse("^1").unwrap().best_match(&versions),
        Some(&versions[1])
    );
}
