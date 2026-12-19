// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai
//!
//! A Rust fullstack web framework built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI, using only the Rust standard library.
//!
//! ```
//! use lyxvo_ai::prelude::*;
//!
//! let app = App::new()
//!     .around(middleware::security_headers())
//!     .around(middleware::compress())
//!     .around(middleware::conditional())
//!     .get("/", |_req: Request| async {
//!         Page::new("Lyxvo.ai")
//!             .description("A Rust fullstack framework.")
//!             .canonical("https://lyxvo.ai/")
//!             .body("<h1>Lyxvo.ai</h1>")
//!     })
//!     .get("/api/status", |_req: Request| async { Json(json::Map::new().with("ok", true)) });
//!
//! let tester = app.tester();
//! let page = tester.get("/").send();
//! assert!(page.text_body().contains("<title>Lyxvo.ai</title>"));
//! assert_eq!(tester.get("/api/status").send().text_body(), r#"{"ok":true}"#);
//!
//! // In main: app.listen("127.0.0.1:8080")
//! ```
//!
//! ## What is inside
//!
//! - [`App`], [`Request`], [`Response`]: routes, middleware and the server.
//! - [`middleware`]: compression, ETags and `304`, CORS, security headers,
//!   rate limits and request logs.
//! - [`Files`]: static files with caching, ranges and safe paths.
//! - [`Page`]: complete HTML documents with SEO meta tags and JSON-LD.
//! - [`content`]: Markdown collections with TOML front matter.
//! - [`seo`]: `robots.txt` and `sitemap.xml` routes.
//! - [`Json`] and [`RequestExt`]: JSON in and out, cookies.
//! - Every Lyxvo.ai building block, re-exported under its own module.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

pub mod content;
mod files;
mod json_reply;
pub mod middleware;
mod page;
pub mod seo;

pub use files::Files;
pub use json_reply::{Json, RequestExt};
pub use page::Page;

/// The Lyxvo.ai async runtime: executor, blocking pool and timers.
pub use lyxvo_ai_runtime as runtime;

/// Lyxvo.ai HTTP/1.1: parsing, framing, chunked bodies and serialization.
pub use lyxvo_ai_http as http;

/// Lyxvo.ai server: routes, middleware, state and the HTTP server.
pub use lyxvo_ai_server as server;

pub use lyxvo_ai_server::{
    App, Around, Handler, HeaderMap, Method, Next, Reply, Request, Response, Server, ServerConfig,
    StatusCode,
};

/// Content negotiation.
pub use lyxvo_ai_accept as accept;
/// `Cache-Control` headers.
pub use lyxvo_ai_cache_control as cache_control;
/// Cookies and signed cookie values.
pub use lyxvo_ai_cookie as cookie;
/// Cross-origin resource sharing.
pub use lyxvo_ai_cors as cors;
/// CSRF tokens and origin checks.
pub use lyxvo_ai_csrf as csrf;
/// ETags and conditional requests.
pub use lyxvo_ai_etag as etag;
/// Deflate, zlib and gzip.
pub use lyxvo_ai_gzip as gzip;
/// HTML escaping.
pub use lyxvo_ai_html as html;
/// HTTP dates.
pub use lyxvo_ai_httpdate as httpdate;
/// JSON values, parsing and serialization.
pub use lyxvo_ai_json as json;
/// JSON Web Tokens.
pub use lyxvo_ai_jwt as jwt;
/// Structured logging.
pub use lyxvo_ai_log as log;
/// Markdown to HTML.
pub use lyxvo_ai_markdown as markdown;
/// Media types.
pub use lyxvo_ai_mime as mime;
/// `multipart/form-data` uploads.
pub use lyxvo_ai_multipart as multipart;
/// Randomness and tokens.
pub use lyxvo_ai_random as random;
/// Range requests.
pub use lyxvo_ai_range as range;
/// Rate limiting.
pub use lyxvo_ai_rate_limit as rate_limit;
/// `robots.txt`.
pub use lyxvo_ai_robots as robots;
/// `sitemap.xml`.
pub use lyxvo_ai_sitemap as sitemap;
/// URL slugs.
pub use lyxvo_ai_slug as slug;
/// TOML configuration.
pub use lyxvo_ai_toml as toml;
/// UUIDs.
pub use lyxvo_ai_uuid as uuid;
/// WebSocket frames and handshakes.
pub use lyxvo_ai_websocket as websocket;

/// The names most apps need, in one import: `use lyxvo_ai::prelude::*;`.
pub mod prelude {
    pub use crate::content::{Collection, Entry};
    pub use crate::{
        App, Files, Json, Next, Page, Reply, Request, RequestExt, Response, StatusCode,
    };
    pub use crate::{json, middleware, seo};
}

/// Product name, as shown in generated HTML, HTTP headers and logs.
pub const BRAND: &str = "Lyxvo.ai";

/// Company that builds and maintains Lyxvo.ai.
pub const COMPANY: &str = "PT LYXVO DIGITAL TEKNOLOGI";

/// Version of this release of Lyxvo.ai.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Identification string, for example `Lyxvo.ai 0.2.0`.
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
