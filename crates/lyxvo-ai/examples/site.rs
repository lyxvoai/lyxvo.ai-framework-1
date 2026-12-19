// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A small Lyxvo.ai site: markdown blog, static assets, SEO routes and a JSON API.
//!
//! Run it from the repository root:
//!
//! ```text
//! cargo run -p lyxvo-ai --example site
//! ```
//!
//! Then open <http://127.0.0.1:8080>.

use lyxvo_ai::html::escape_text;
use lyxvo_ai::json::Map;
use lyxvo_ai::prelude::*;
use lyxvo_ai::robots::RobotsTxt;
use lyxvo_ai::sitemap::{Entry as SitemapEntry, Sitemap};
use std::path::Path;
use std::sync::Arc;

const BASE: &str = "http://127.0.0.1:8080";

fn layout(title: &str, description: &str, path: &str, body: String) -> Page {
    Page::new(title)
        .description(description)
        .canonical(format!("{BASE}{path}"))
        .site_name("Lyxvo.ai")
        .stylesheet("/assets/site.css")
        .body(format!(
            "<header><a href=\"/\">Lyxvo.ai</a></header>\n<main>\n{body}\n</main>"
        ))
}

fn main() -> std::io::Result<()> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/site");
    let posts = Arc::new(Collection::load(folder.join("content")).expect("content loads"));

    let mut sitemap = Sitemap::new();
    sitemap.add(SitemapEntry::new(format!("{BASE}/")));
    for entry in posts.sitemap_entries(&format!("{BASE}/blog/")) {
        sitemap.add(entry);
    }

    let index_posts = Arc::clone(&posts);
    let blog_posts = Arc::clone(&posts);
    let api_posts = Arc::clone(&posts);

    App::new()
        .around(middleware::request_log())
        .around(middleware::security_headers())
        .around(middleware::compress())
        .around(middleware::conditional())
        .get("/", move |_req: Request| {
            let posts = Arc::clone(&index_posts);
            async move {
                let mut list = String::from("<h1>Blog</h1>\n<ul>\n");
                for post in posts.published() {
                    list.push_str(&format!(
                        "<li><a href=\"/blog/{}\">{}</a></li>\n",
                        post.slug,
                        escape_text(&post.title)
                    ));
                }
                list.push_str("</ul>");
                layout(
                    "Lyxvo.ai blog",
                    "Notes about building sites with Lyxvo.ai.",
                    "/",
                    list,
                )
            }
        })
        .get("/blog/@@slug", move |req: Request| {
            let posts = Arc::clone(&blog_posts);
            async move {
                let slug = req.param("slug").unwrap_or_default();
                match posts.get(slug).filter(|post| !post.draft) {
                    Some(post) => {
                        let path = format!("/blog/{}", post.slug);
                        let ld = Map::new()
                            .with("@context", "https://schema.org")
                            .with("@type", "BlogPosting")
                            .with("headline", post.title.as_str());
                        Ok(layout(
                            &post.title,
                            post.description.as_deref().unwrap_or_default(),
                            &path,
                            format!("<article>\n{}</article>", post.html),
                        )
                        .kind("article")
                        .json_ld(ld.into()))
                    }
                    None => Err(Response::error(StatusCode::NOT_FOUND)),
                }
            }
        })
        .get("/api/posts", move |_req: Request| {
            let posts = Arc::clone(&api_posts);
            async move {
                let list: Vec<lyxvo_ai::json::Value> = posts
                    .published()
                    .map(|post| {
                        Map::new()
                            .with("slug", post.slug.as_str())
                            .with("title", post.title.as_str())
                            .into()
                    })
                    .collect();
                Json(list)
            }
        })
        .get(
            "/assets/@@path",
            Files::new(folder.join("public")).max_age(3600),
        )
        .get(
            "/robots.txt",
            seo::robots(RobotsTxt::allow_all(&format!("{BASE}/sitemap.xml"))),
        )
        .get("/sitemap.xml", seo::sitemap(sitemap))
        .listen("127.0.0.1:8080")
}
