// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai Accept
//!
//! Proactive content negotiation (RFC 9110, section 12) for Lyxvo.ai,
//! built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard
//! library: pick the media type, language and encoding a client prefers
//! from what the server has.
//!
//! ```
//! use lyxvo_ai_accept::{encoding, language, media_type};
//!
//! let accept = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
//! assert_eq!(media_type(Some(accept), &["application/json", "text/html"]), Some("text/html"));
//!
//! assert_eq!(language(Some("id-ID,id;q=0.9,en;q=0.8"), &["en", "id"]), Some("id"));
//! assert_eq!(encoding(Some("gzip, deflate, br"), &["gzip"]), Some("gzip"));
//! ```
//!
//! Remember to send `Vary` with the header names you negotiated on.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

/// One entry of an `Accept*` header.
#[derive(Clone, Debug, PartialEq)]
pub struct Preference<'a> {
    /// The value, such as `text/html`, `en-US` or `gzip`, without parameters.
    pub value: &'a str,
    /// Parameters other than `q`, as written.
    pub params: Vec<(&'a str, &'a str)>,
    /// The weight, from 0.0 to 1.0.
    pub q: f32,
}

/// Parses an `Accept`, `Accept-Language`, `Accept-Encoding` or
/// `Accept-Charset` value. Entries with an invalid weight are skipped.
pub fn parse(header: &str) -> Vec<Preference<'_>> {
    let mut out = Vec::new();
    for item in header.split(',') {
        let mut parts = item.split(';');
        let value = parts.next().unwrap_or("").trim();
        if value.is_empty() {
            continue;
        }
        let mut q = 1.0;
        let mut params = Vec::new();
        let mut valid = true;
        for param in parts {
            let (name, val) = param.split_once('=').unwrap_or((param, ""));
            let (name, val) = (name.trim(), val.trim());
            if name.eq_ignore_ascii_case("q") {
                match parse_q(val) {
                    Some(weight) => q = weight,
                    None => valid = false,
                }
                break; // Anything after q is an accept extension.
            }
            params.push((name, val));
        }
        if valid {
            out.push(Preference { value, params, q });
        }
    }
    out
}

fn parse_q(text: &str) -> Option<f32> {
    // qvalue = ( "0" [ "." 0*3DIGIT ] ) / ( "1" [ "." 0*3("0") ] )
    let (int, frac) = text.split_once('.').unwrap_or((text, ""));
    if frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match int {
        "0" => Some(format!("0.{frac}0").parse().ok()?),
        "1" if frac.bytes().all(|b| b == b'0') => Some(1.0),
        _ => None,
    }
}

/// Picks the best of `available` by the `score` callback: the
/// highest weight wins, then the most specific match, then the server's
/// order.
fn choose<'s>(
    prefs: &[Preference<'_>],
    available: &[&'s str],
    score: impl Fn(&Preference<'_>, &str) -> Option<u8>,
) -> Option<(&'s str, f32)> {
    let mut best: Option<(f32, usize, &'s str)> = None;
    for (index, offer) in available.iter().enumerate() {
        // The most specific matching preference decides the offer's weight.
        let mut weight: Option<(u8, f32)> = None;
        for pref in prefs {
            let Some(specificity) = score(pref, offer) else {
                continue;
            };
            if weight.is_none_or(|(s, _)| specificity > s) {
                weight = Some((specificity, pref.q));
            }
        }
        let Some((_, q)) = weight else { continue };
        if q <= 0.0 {
            continue;
        }
        if best.is_none_or(|(bq, bi, _)| q > bq || (q == bq && index < bi)) {
            best = Some((q, index, offer));
        }
    }
    best.map(|(q, _, offer)| (offer, q))
}

/// Chooses a media type from `available` (such as `text/html`) for an
/// `Accept` header. A missing header accepts anything, so the first offer
/// is returned. `None` means 406 Not Acceptable (or serve a default).
pub fn media_type<'s>(accept: Option<&str>, available: &[&'s str]) -> Option<&'s str> {
    let Some(accept) = accept.filter(|a| !a.trim().is_empty()) else {
        return available.first().copied();
    };
    let prefs = parse(accept);
    let chosen = choose(&prefs, available, |pref, offer| {
        let (ptype, psub) = pref.value.split_once('/')?;
        let (otype, osub) = offer.split_once('/')?;
        let osub = osub.split(';').next().unwrap_or(osub).trim();
        if ptype == "*" && psub == "*" {
            Some(1)
        } else if ptype.eq_ignore_ascii_case(otype) && psub == "*" {
            Some(2)
        } else if ptype.eq_ignore_ascii_case(otype) && psub.eq_ignore_ascii_case(osub) {
            Some(3 + pref.params.len().min(250) as u8)
        } else {
            None
        }
    });
    chosen.map(|(offer, _)| offer)
}

/// Chooses a language tag from `available` (such as `id` or `en-US`) for an
/// `Accept-Language` header, with RFC 4647 basic filtering: `en` matches
/// `en-US`, and `en-US` falls back to `en` at a lower priority than an exact
/// match. A missing header gives the first offer.
pub fn language<'s>(accept_language: Option<&str>, available: &[&'s str]) -> Option<&'s str> {
    let Some(header) = accept_language.filter(|a| !a.trim().is_empty()) else {
        return available.first().copied();
    };
    let prefs = parse(header);
    let chosen = choose(&prefs, available, |pref, offer| {
        let range = pref.value;
        if range == "*" {
            return Some(1);
        }
        let range_l = range.to_ascii_lowercase();
        let offer_l = offer.to_ascii_lowercase();
        if range_l == offer_l {
            return Some(200);
        }
        // `en` matches `en-US`.
        if offer_l.starts_with(&range_l) && offer_l.as_bytes().get(range_l.len()) == Some(&b'-') {
            return Some(100 + range_l.split('-').count().min(50) as u8);
        }
        // `en-US` falls back to `en`.
        if range_l.starts_with(&offer_l) && range_l.as_bytes().get(offer_l.len()) == Some(&b'-') {
            return Some(10 + offer_l.split('-').count().min(50) as u8);
        }
        None
    });
    chosen.map(|(offer, _)| offer)
}

/// Chooses a content coding from `available` (such as `gzip`) for an
/// `Accept-Encoding` header. Returns `None` to mean "send it unencoded"
/// (`identity`), which is always acceptable unless the client refuses it.
pub fn encoding<'s>(accept_encoding: Option<&str>, available: &[&'s str]) -> Option<&'s str> {
    let header = accept_encoding?;
    let prefs = parse(header);
    let identity_q = prefs
        .iter()
        .find(|p| p.value.eq_ignore_ascii_case("identity"))
        .or_else(|| prefs.iter().find(|p| p.value == "*"))
        .map_or(1.0, |p| p.q);
    let chosen = choose(&prefs, available, |pref, offer| {
        if pref.value == "*" {
            Some(1)
        } else if pref.value.eq_ignore_ascii_case(offer)
            || (pref.value.eq_ignore_ascii_case("x-gzip") && offer.eq_ignore_ascii_case("gzip"))
        {
            Some(2)
        } else {
            None
        }
    });
    let (chosen, chosen_q) = chosen?;
    // Prefer no encoding when the client weighs identity higher.
    if identity_q > chosen_q {
        None
    } else {
        Some(chosen)
    }
}
