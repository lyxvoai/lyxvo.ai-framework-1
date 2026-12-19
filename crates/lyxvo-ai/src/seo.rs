// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Routes that search engines read: `robots.txt` and `sitemap.xml`.
//!
//! ```
//! use lyxvo_ai::prelude::*;
//! use lyxvo_ai::robots::RobotsTxt;
//! use lyxvo_ai::sitemap::{Entry, Sitemap};
//!
//! let mut sitemap = Sitemap::new();
//! sitemap.add(Entry::new("https://lyxvo.ai/"));
//!
//! let app = App::new()
//!     .get("/robots.txt", seo::robots(RobotsTxt::allow_all("https://lyxvo.ai/sitemap.xml")))
//!     .get("/sitemap.xml", seo::sitemap(sitemap));
//!
//! let tester = app.tester();
//! assert!(tester.get("/robots.txt").send().text_body().contains("Sitemap: https://lyxvo.ai/sitemap.xml"));
//! assert!(tester.get("/sitemap.xml").send().text_body().contains("<loc>https://lyxvo.ai/</loc>"));
//! ```

use std::sync::Arc;

use lyxvo_ai_robots::RobotsTxt;
use lyxvo_ai_server::{Handler, Request, Response};
use lyxvo_ai_sitemap::Sitemap;

/// A `robots.txt` response.
pub fn robots_response(robots: &RobotsTxt) -> Response {
    Response::text(robots.render()).header("cache-control", "public, max-age=3600")
}

/// A `sitemap.xml` response.
pub fn sitemap_response(sitemap: &Sitemap) -> Response {
    Response::bytes("application/xml; charset=utf-8", sitemap.render())
        .header("cache-control", "public, max-age=3600")
}

/// A route that serves a fixed `robots.txt`.
pub fn robots(robots: RobotsTxt) -> impl Handler {
    let body = Arc::new(robots);
    move |_request: Request| {
        let response = robots_response(&body);
        async move { response }
    }
}

/// A route that serves a fixed `sitemap.xml`. For a sitemap that changes
/// with your content, build it in your own handler and return
/// [`sitemap_response`].
pub fn sitemap(sitemap: Sitemap) -> impl Handler {
    let sitemap = Arc::new(sitemap);
    move |_request: Request| {
        let response = sitemap_response(&sitemap);
        async move { response }
    }
}
