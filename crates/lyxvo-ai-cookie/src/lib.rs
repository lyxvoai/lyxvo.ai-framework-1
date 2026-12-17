// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai cookie
//!
//! HTTP cookies (RFC 6265) for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library: reading the
//! `Cookie` request header, building `Set-Cookie` response headers, and
//! tamper-proof values signed with HMAC-SHA256.
//!
//! ```
//! use std::time::Duration;
//! use lyxvo_ai_cookie::{get, SameSite, SetCookie, Signer};
//!
//! // Reading
//! assert_eq!(get("theme=dark; lang=id", "lang"), Some("id"));
//!
//! // Writing
//! let cookie = SetCookie::new("theme", "dark")
//!     .path("/")
//!     .max_age(Duration::from_secs(3600))
//!     .same_site(SameSite::Lax)
//!     .http_only();
//! assert_eq!(cookie.to_string(), "theme=dark; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax");
//!
//! // Signing
//! let signer = Signer::new(b"a secret key of at least 32 bytes!!");
//! let signed = signer.sign("user", "42");
//! assert_eq!(signer.verify("user", &signed), Some("42"));
//! assert_eq!(signer.verify("user", "43.forged"), None);
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod parse;
mod set_cookie;
mod sign;

pub use parse::{Cookies, get, parse};
pub use set_cookie::{CookieError, SameSite, SetCookie, is_valid_name, is_valid_value};
pub use sign::{MIN_KEY_LEN, Signer};
