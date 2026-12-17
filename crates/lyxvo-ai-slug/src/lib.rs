// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai slug
//!
//! Readable, SEO-friendly URL slugs for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_slug::{slugify, Slugs};
//!
//! assert_eq!(slugify("Hello, World!"), "hello-world");
//! assert_eq!(slugify("Crème Brûlée: Résumé"), "creme-brulee-resume");
//! assert_eq!(slugify("Straße & Æsir"), "strasse-and-aesir");
//!
//! let mut slugs = Slugs::new();
//! assert_eq!(slugs.unique("Intro"), "intro");
//! assert_eq!(slugs.unique("Intro"), "intro-2");
//! ```
//!
//! Slugs contain only `a-z`, `0-9` and single `-` between words. Latin
//! letters with diacritics are folded to ASCII; characters from other
//! scripts are dropped.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::collections::HashMap;

/// Folds one character to lowercase ASCII, or returns `None` to treat it as a separator.
fn fold(c: char) -> Option<&'static str> {
    const ALNUM: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
    let lower = c.to_ascii_lowercase();
    if lower.is_ascii_alphanumeric() {
        let index = ALNUM.find(lower)?;
        return Some(&ALNUM[index..index + 1]);
    }
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å'
        | 'Ā' | 'Ă' | 'Ą' => "a",
        'æ' | 'Æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' | 'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => "c",
        'ď' | 'đ' | 'ð' | 'Ď' | 'Đ' | 'Ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ'
        | 'Ė' | 'Ę' | 'Ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' | 'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => "g",
        'ĥ' | 'ħ' | 'Ĥ' | 'Ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'Ī'
        | 'Ĭ' | 'Į' | 'İ' => "i",
        'ĵ' | 'Ĵ' => "j",
        'ķ' | 'Ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' | 'Ĺ' | 'Ļ' | 'Ľ' | 'Ŀ' | 'Ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' | 'Ñ' | 'Ń' | 'Ņ' | 'Ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø'
        | 'Ō' | 'Ŏ' | 'Ő' => "o",
        'œ' | 'Œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' | 'Ŕ' | 'Ŗ' | 'Ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' | 'Ś' | 'Ŝ' | 'Ş' | 'Š' | 'Ș' => "s",
        'ß' | 'ẞ' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' | 'Ţ' | 'Ť' | 'Ŧ' | 'Ț' => "t",
        'þ' | 'Þ' => "th",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ'
        | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => "u",
        'ŵ' | 'Ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' | 'Ý' | 'Ÿ' | 'Ŷ' => "y",
        'ź' | 'ż' | 'ž' | 'Ź' | 'Ż' | 'Ž' => "z",
        '&' => "and",
        '\'' | '’' | '‘' | '\u{301}' | '\u{300}' | '\u{308}' | '\u{302}' | '\u{303}' => "",
        _ => return None,
    })
}

/// Turns text into a slug. Returns an empty string if nothing usable remains.
pub fn slugify(text: &str) -> String {
    slugify_max(text, usize::MAX)
}

/// Turns text into a slug of at most `max_len` bytes, cut at a word boundary
/// where possible.
pub fn slugify_max(text: &str, max_len: usize) -> String {
    let mut out = String::with_capacity(text.len().min(max_len));
    let mut pending_dash = false;
    for c in text.chars() {
        match fold(c) {
            Some("") => {}
            Some(part) => {
                let needed = part.len() + usize::from(pending_dash && !out.is_empty());
                if out.len() + needed > max_len {
                    if pending_dash || out.is_empty() {
                        break;
                    }
                    // Mid-word: drop the partial word if an earlier boundary exists.
                    if let Some(cut) = out.rfind('-') {
                        out.truncate(cut);
                    } else {
                        out.truncate(max_len);
                    }
                    break;
                }
                if pending_dash && !out.is_empty() {
                    out.push('-');
                }
                pending_dash = false;
                out.push_str(part);
            }
            None => pending_dash = true,
        }
    }
    out
}

/// Returns `true` if `text` is already a valid slug.
pub fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && !text.ends_with('-')
        && !text.contains("--")
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Hands out unique slugs, adding `-2`, `-3`, ... to repeats; useful for
/// heading anchors on one page or posts in one collection.
#[derive(Clone, Debug, Default)]
pub struct Slugs {
    seen: HashMap<String, usize>,
    fallback: String,
}

impl Slugs {
    /// An empty set. Text with no usable characters becomes `"section"`.
    pub fn new() -> Slugs {
        Slugs::with_fallback("section")
    }

    /// An empty set with a custom slug for text with no usable characters.
    pub fn with_fallback(fallback: &str) -> Slugs {
        Slugs {
            seen: HashMap::new(),
            fallback: slugify(fallback),
        }
    }

    /// Returns a slug for `text` that this set has not returned before.
    pub fn unique(&mut self, text: &str) -> String {
        let mut base = slugify(text);
        if base.is_empty() {
            base.clone_from(&self.fallback);
        }
        let mut count = self.seen.get(&base).copied().unwrap_or(0);
        loop {
            count += 1;
            let candidate = if count == 1 {
                base.clone()
            } else {
                format!("{base}-{count}")
            };
            if !self.seen.contains_key(&candidate) {
                self.seen.insert(base.clone(), count);
                self.seen.insert(candidate.clone(), 1);
                return candidate;
            }
        }
    }
}
