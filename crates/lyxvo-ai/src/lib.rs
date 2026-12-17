// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai
//!
//! A Rust fullstack web framework built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI, using only the Rust standard library.
//!
//! This is the main crate. It will re-export every Lyxvo.ai layer
//! (runtime, HTTP, server, views and more) as they are released.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

/// The Lyxvo.ai async runtime: executor, blocking pool and timers.
pub use lyxvo_ai_runtime as runtime;

/// Lyxvo.ai HTTP/1.1: parsing, framing, chunked bodies and serialization.
pub use lyxvo_ai_http as http;

/// Lyxvo.ai server: routes, middleware, state and the HTTP server.
pub use lyxvo_ai_server as server;

pub use lyxvo_ai_server::{App, Next, Request, Response};

/// Product name, as shown in generated HTML, HTTP headers and logs.
pub const BRAND: &str = "Lyxvo.ai";

/// Company that builds and maintains Lyxvo.ai.
pub const COMPANY: &str = "PT LYXVO DIGITAL TEKNOLOGI";

/// Version of this release of Lyxvo.ai.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Identification string, for example `Lyxvo.ai 0.1.0`.
///
/// Used for the `Server` header and the `generator` meta tag.
pub fn identity() -> String {
    format!("{BRAND} {VERSION}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_contains_brand_and_version() {
        assert_eq!(
            identity(),
            format!("Lyxvo.ai {}", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn company_name_is_set() {
        assert_eq!(COMPANY, "PT LYXVO DIGITAL TEKNOLOGI");
    }
}
