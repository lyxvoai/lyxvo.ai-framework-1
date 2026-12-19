// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for the Lyxvo.ai main crate.

use lyxvo_ai::Method;
use lyxvo_ai::cors::Cors;
use lyxvo_ai::json::{FromJson, Map, ToJson, Value};
use lyxvo_ai::prelude::*;
use lyxvo_ai::rate_limit::Quota;
use std::path::PathBuf;

struct Note {
    title: String,
}

impl FromJson for Note {
    fn from_json(value: &Value) -> Result<Note, lyxvo_ai::json::Error> {
        let map = Map::from_json(value)?;
        Ok(Note {
            title: map.require("title")?,
        })
    }
}

impl ToJson for Note {
    fn to_json(&self) -> Value {
        Map::new().with("title", self.title.as_str()).into()
    }
}

fn big_page() -> String {
    "<p>Lyxvo.ai renders pages on the server.</p>\n".repeat(100)
}

#[test]
fn json_in_and_out() {
    let tester = App::new()
        .post("/notes", |req: Request| async move {
            let note: Note = req.json()?;
            Ok::<_, Response>((StatusCode::CREATED, Json(note)))
        })
        .tester();
    let created = tester
        .post("/notes")
        .header("content-type", "application/json")
        .text(r#"{"title":"Hi"}"#)
        .send();
    assert_eq!(created.status(), StatusCode::CREATED);
    assert_eq!(created.text_body(), r#"{"title":"Hi"}"#);
    assert_eq!(
        created.header_value("content-type"),
        Some("application/json")
    );
    let wrong = tester
        .post("/notes")
        .header("content-type", "application/json")
        .text(r#"{"name":"Hi"}"#)
        .send();
    assert_eq!(wrong.status(), StatusCode::BAD_REQUEST);
    assert!(wrong.text_body().starts_with(r#"{"error":"#));
    let plain = tester.post("/notes").text(r#"{"title":"Hi"}"#).send();
    assert_eq!(plain.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[test]
fn request_helpers() {
    let tester = App::new()
        .get("/", |req: Request| async move {
            format!(
                "{} {}",
                req.cookie("theme").unwrap_or("-"),
                req.wants_html()
            )
        })
        .tester();
    let response = tester
        .get("/")
        .header("cookie", "a=1; theme=dark")
        .header("accept", "text/html,*/*;q=0.8")
        .send();
    assert_eq!(response.text_body(), "dark true");
    assert_eq!(
        tester
            .get("/")
            .header("accept", "application/json")
            .send()
            .text_body(),
        "- false"
    );
}

#[test]
fn compression_and_etags() {
    let tester = App::new()
        .around(middleware::compress())
        .around(middleware::conditional())
        .get("/", |_req: Request| async { Response::html(big_page()) })
        .get("/small", |_req: Request| async {
            Response::html("<p>tiny</p>")
        })
        .tester();

    let plain = tester.get("/").send();
    assert_eq!(plain.header_value("content-encoding"), None);
    assert_eq!(plain.header_value("vary"), Some("Accept-Encoding"));
    let etag = plain.header_value("etag").unwrap().to_string();
    assert!(etag.starts_with('"'));

    let packed = tester.get("/").header("accept-encoding", "gzip, br").send();
    assert_eq!(packed.header_value("content-encoding"), Some("gzip"));
    assert!(packed.body().len() * 10 < big_page().len());
    assert_eq!(
        lyxvo_ai::gzip::gzip::decompress(packed.body(), 1 << 20).unwrap(),
        big_page().as_bytes()
    );
    let weak = packed.header_value("etag").unwrap().to_string();
    assert_eq!(weak, format!("W/{etag}"));

    // Both forms of the tag give 304.
    for tag in [&etag, &weak] {
        let again = tester
            .get("/")
            .header("accept-encoding", "gzip")
            .header("if-none-match", tag)
            .send();
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        assert!(again.body().is_empty());
        assert!(again.header_value("etag").is_some());
    }
    assert_eq!(
        tester
            .get("/")
            .header("if-none-match", "\"other\"")
            .send()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        tester
            .get("/small")
            .header("accept-encoding", "gzip")
            .send()
            .header_value("content-encoding"),
        None
    );
}

#[test]
fn security_and_cors() {
    let tester = App::new()
        .around(middleware::security_headers())
        .around(middleware::cors(
            Cors::new()
                .allow_origin("https://lyxvo.ai")
                .allow_methods(["PUT"]),
        ))
        .get("/", |_req: Request| async { "ok" })
        .put("/", |_req: Request| async { "put" })
        .tester();
    let response = tester.get("/").header("origin", "https://lyxvo.ai").send();
    assert_eq!(
        response.header_value("x-content-type-options"),
        Some("nosniff")
    );
    assert_eq!(response.header_value("x-frame-options"), Some("SAMEORIGIN"));
    assert_eq!(
        response.header_value("access-control-allow-origin"),
        Some("https://lyxvo.ai")
    );
    assert_eq!(response.header_value("vary"), Some("Origin"));
    assert_eq!(response.header_value("strict-transport-security"), None);

    let preflight = tester
        .request(Method::Options, "/")
        .header("origin", "https://lyxvo.ai")
        .header("access-control-request-method", "PUT")
        .send();
    assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        preflight.header_value("access-control-allow-methods"),
        Some("PUT")
    );
    let refused = tester
        .request(Method::Options, "/")
        .header("origin", "https://evil.example")
        .header("access-control-request-method", "PUT")
        .send();
    assert_eq!(refused.header_value("access-control-allow-origin"), None);
    let other = tester
        .get("/")
        .header("origin", "https://evil.example")
        .send();
    assert_eq!(other.header_value("access-control-allow-origin"), None);
}

#[test]
fn rate_limits() {
    let tester = App::new()
        .around(middleware::rate_limit(Quota::per_minute(2)))
        .get("/", |_req: Request| async { "ok" })
        .tester();
    let first = tester.get("/").send();
    assert_eq!(first.header_value("ratelimit-limit"), Some("2"));
    assert_eq!(first.header_value("ratelimit-remaining"), Some("1"));
    assert_eq!(tester.get("/").send().status(), StatusCode::OK);
    let limited = tester.get("/").send();
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.header_value("retry-after").is_some());
}

#[test]
fn request_log_passes_through() {
    let tester = App::new()
        .around(middleware::request_log())
        .get("/", |_req: Request| async { "logged" })
        .tester();
    assert_eq!(tester.get("/").send().text_body(), "logged");
}

fn site_folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lyxvo-ai-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("public/docs")).unwrap();
    std::fs::write(dir.join("public/site.css"), "body { color: #222 }").unwrap();
    std::fs::write(
        dir.join("public/app.3f9a1c2b.js"),
        "console.log('Lyxvo.ai')",
    )
    .unwrap();
    std::fs::write(dir.join("public/docs/index.html"), "<h1>Docs</h1>").unwrap();
    std::fs::write(
        dir.join("public/video.bin"),
        (0..=255u8).collect::<Vec<_>>(),
    )
    .unwrap();
    std::fs::write(dir.join("public/.env"), "SECRET=1").unwrap();
    std::fs::write(dir.join("secret.txt"), "outside").unwrap();
    dir
}

#[test]
fn static_files() {
    let dir = site_folder("static");
    let tester = App::new()
        .get("/assets/@@path", Files::new(dir.join("public")))
        .tester();

    let css = tester.get("/assets/site.css").send();
    assert_eq!(css.status(), StatusCode::OK);
    assert_eq!(
        css.header_value("content-type"),
        Some("text/css; charset=utf-8")
    );
    assert_eq!(css.header_value("cache-control"), Some("no-cache"));
    assert_eq!(css.header_value("accept-ranges"), Some("bytes"));
    assert!(css.header_value("last-modified").is_some());
    let etag = css.header_value("etag").unwrap().to_string();
    let again = tester
        .get("/assets/site.css")
        .header("if-none-match", &etag)
        .send();
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);

    let js = tester.get("/assets/app.3f9a1c2b.js").send();
    assert_eq!(
        js.header_value("cache-control"),
        Some("public, max-age=31536000, immutable")
    );
    assert_eq!(
        tester.get("/assets/docs").send().text_body(),
        "<h1>Docs</h1>"
    );

    for bad in [
        "/assets/.env",
        "/assets/../secret.txt",
        "/assets/%2e%2e/secret.txt",
        "/assets/missing.css",
        "/assets/docs%5c..%5c..%5csecret.txt",
    ] {
        assert_eq!(
            tester.get(bad).send().status(),
            StatusCode::NOT_FOUND,
            "{bad}"
        );
    }

    let part = tester
        .get("/assets/video.bin")
        .header("range", "bytes=10-19")
        .send();
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.header_value("content-range"), Some("bytes 10-19/256"));
    assert_eq!(part.body(), (10..20u8).collect::<Vec<_>>());
    let multi = tester
        .get("/assets/video.bin")
        .header("range", "bytes=0-1,100-101")
        .send();
    assert!(
        multi
            .header_value("content-type")
            .unwrap()
            .starts_with("multipart/byteranges; boundary=")
    );
    let outside = tester
        .get("/assets/video.bin")
        .header("range", "bytes=999-")
        .send();
    assert_eq!(outside.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(outside.header_value("content-range"), Some("bytes */256"));
    let stale = tester
        .get("/assets/video.bin")
        .header("range", "bytes=0-9")
        .header("if-range", "\"old\"")
        .send();
    assert_eq!(stale.status(), StatusCode::OK);
    assert_eq!(stale.body().len(), 256);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pages() {
    let html = Page::new("Tips & tricks <Lyxvo.ai>")
        .description("Say \"hi\"")
        .canonical("https://lyxvo.ai/tips")
        .site_name("Lyxvo.ai")
        .kind("article")
        .noindex()
        .alternate("id", "https://lyxvo.ai/id/tips")
        .stylesheet("/assets/site.css")
        .json_ld(
            Map::new()
                .with("@type", "Article")
                .with("headline", "</script><script>alert(1)")
                .into(),
        )
        .head("<link rel=\"icon\" href=\"/favicon.ico\">")
        .body("<main>content</main>")
        .render();
    assert!(html.contains("<title>Tips &amp; tricks &lt;Lyxvo.ai&gt;</title>"));
    assert!(html.contains("<meta name=\"description\" content=\"Say &quot;hi&quot;\">"));
    assert!(html.contains("<meta name=\"robots\" content=\"noindex, follow\">"));
    assert!(
        html.contains("<link rel=\"alternate\" hreflang=\"id\" href=\"https://lyxvo.ai/id/tips\">")
    );
    assert!(html.contains("<meta property=\"og:type\" content=\"article\">"));
    assert!(html.contains("<meta name=\"twitter:card\" content=\"summary\">"));
    assert!(html.contains(&format!(
        "<meta name=\"generator\" content=\"Lyxvo.ai {}\">",
        lyxvo_ai::VERSION
    )));
    assert!(!html.contains("</script><script>alert"));
    assert!(html.contains("<main>content</main>"));
}

#[test]
fn content_collections() {
    let posts = Collection::from_sources([
        ("old.md", "+++\ntitle = \"Old\"\ndate = 2025-01-01\ntags = [\"news\"]\n+++\nOld post."),
        ("new.md", "---\ntitle = \"New\"\ndate = \"2026-12-19\"\nupdated = 2026-12-20\ntags = [\"news\", \"rust\"]\ndescription = \"Fresh\"\n---\n# Heading\n\nNew post."),
        ("guides/Set Up.md", "# Set up Lyxvo.ai\n\nNo front matter."),
        ("draft.md", "+++\ndraft = true\n+++\nHidden."),
    ])
    .unwrap();
    let slugs: Vec<&str> = posts.all().iter().map(|e| e.slug.as_str()).collect();
    assert_eq!(slugs, ["new", "old", "guides/set-up", "draft"]);
    assert_eq!(posts.published().count(), 3);
    assert_eq!(posts.get("guides/set-up").unwrap().title, "Set up Lyxvo.ai");
    assert_eq!(posts.get("new").unwrap().headings[0].id, "heading");
    assert_eq!(posts.get("new").unwrap().reading_minutes(), 1);
    assert_eq!(posts.tagged("rust").count(), 1);
    assert_eq!(
        posts.tags(),
        [("news".to_string(), 2), ("rust".to_string(), 1)]
    );
    let sitemap = posts.sitemap_entries("https://lyxvo.ai/blog/");
    assert_eq!(sitemap[0].location(), "https://lyxvo.ai/blog/new");

    assert!(
        Collection::from_sources([("a.md", "+++\ntitle = 5\n+++\n")])
            .unwrap_err()
            .to_string()
            .contains("`title` must be a string")
    );
    assert!(Collection::from_sources([("a.md", "+++\ntitle = \n+++\n")]).is_err());
    assert!(
        Collection::from_sources([("a.md", "x"), ("b.md", "+++\nslug = \"a\"\n+++\n")])
            .unwrap_err()
            .message
            .contains("duplicate")
    );
}

#[test]
fn content_from_folder() {
    let dir = std::env::temp_dir().join(format!("lyxvo-ai-content-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("intro.md"), "# Intro").unwrap();
    std::fs::write(dir.join("docs/setup.md"), "# Setup").unwrap();
    std::fs::write(dir.join("notes.txt"), "ignored").unwrap();
    let collection = Collection::load(&dir).unwrap();
    let mut slugs: Vec<&str> = collection.all().iter().map(|e| e.slug.as_str()).collect();
    slugs.sort();
    assert_eq!(slugs, ["docs/setup", "intro"]);
    let _ = std::fs::remove_dir_all(dir);
    assert!(Collection::load("/no/such/lyxvo-ai/folder").is_err());
}
