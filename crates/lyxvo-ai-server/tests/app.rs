// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Routing, middleware and state tests through the Lyxvo.ai tester.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lyxvo_ai_server::{App, Method, Next, Request, Response, StatusCode};

async fn show(req: Request) -> String {
    let mut pairs: Vec<String> = ["id", "slug", "path"]
        .iter()
        .filter_map(|name| req.param(name).map(|value| format!("{name}={value}")))
        .collect();
    pairs.insert(0, req.path().to_owned());
    pairs.join(" ")
}

fn routes() -> App {
    App::new()
        .get("/", |_req: Request| async { "home" })
        .get("/blog", |_req: Request| async { "blog index" })
        .get("/blog/new", |_req: Request| async { "new post form" })
        .get("/blog/@slug", show)
        .get("/blog/@slug/comments/@id", show)
        .get("/files/@@path", show)
        .post("/blog", |_req: Request| async {
            (StatusCode::CREATED, "created")
        })
        .get("/docs/", |_req: Request| async { "docs" })
}

#[test]
fn exact_beats_capture_beats_tail() {
    let t = routes().tester();
    assert_eq!(t.get("/").send().text_body(), "home");
    assert_eq!(t.get("/blog").send().text_body(), "blog index");
    assert_eq!(t.get("/blog/new").send().text_body(), "new post form");
    assert_eq!(
        t.get("/blog/hello").send().text_body(),
        "/blog/hello slug=hello"
    );
    assert_eq!(
        t.get("/blog/hello/comments/42").send().text_body(),
        "/blog/hello/comments/42 id=42 slug=hello"
    );
    assert_eq!(
        t.get("/files/a/b/c.txt").send().text_body(),
        "/files/a/b/c.txt path=a/b/c.txt"
    );
}

#[test]
fn captures_are_decoded_per_segment() {
    let t = routes().tester();
    assert_eq!(
        t.get("/blog/caf%C3%A9%20au%20lait").send().text_body(),
        "/blog/caf%C3%A9%20au%20lait slug=café au lait"
    );
    // An encoded slash stays inside the segment.
    assert_eq!(
        t.get("/blog/a%2Fb").send().text_body(),
        "/blog/a%2Fb slug=a/b"
    );
    // Invalid UTF-8 never matches.
    assert_eq!(t.get("/blog/%FF").send().status(), StatusCode::NOT_FOUND);
}

#[test]
fn backtracking_finds_the_right_route() {
    let t = App::new()
        .get("/a/b/c", |_req: Request| async { "exact" })
        .get("/a/@x/d", |_req: Request| async { "capture" })
        .tester();
    assert_eq!(t.get("/a/b/c").send().text_body(), "exact");
    assert_eq!(t.get("/a/b/d").send().text_body(), "capture");
}

#[test]
fn not_found_is_branded() {
    let t = routes().tester();
    let response = t.get("/nope").send();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let body = response.text_body();
    assert!(body.contains("<title>404 Not Found | Lyxvo.ai</title>"));
    assert!(body.contains("PT LYXVO DIGITAL TEKNOLOGI"));
    assert!(body.contains("noindex"));
    assert_eq!(
        response.header_value("content-type"),
        Some("text/html; charset=utf-8")
    );
}

#[test]
fn method_not_allowed_lists_methods() {
    let t = routes().tester();
    let response = t.delete("/blog").send();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(response.header_value("allow"), Some("GET, POST, HEAD"));
    assert_eq!(t.post("/blog").send().status(), StatusCode::CREATED);
}

#[test]
fn head_uses_get_without_body() {
    let t = routes().tester();
    let response = t.head("/blog").send();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.body().is_empty());
}

#[test]
fn trailing_slash_redirects_to_the_defined_form() {
    let t = routes().tester();
    let response = t.get("/blog/?page=2").send();
    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(response.header_value("location"), Some("/blog?page=2"));

    let response = t.get("/docs").send();
    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(response.header_value("location"), Some("/docs/"));

    // Only for GET and HEAD.
    assert_eq!(t.post("/docs").send().status(), StatusCode::NOT_FOUND);
}

#[test]
fn middleware_runs_in_order_and_can_stop_early() {
    static ORDER: Mutex<Vec<&str>> = Mutex::new(Vec::new());

    async fn outer(req: Request, next: Next) -> Response {
        ORDER.lock().unwrap().push("outer in");
        let response = next.run(req).await.header("x-outer", "1");
        ORDER.lock().unwrap().push("outer out");
        response
    }

    async fn guard(req: Request, next: Next) -> Response {
        ORDER.lock().unwrap().push("guard");
        if req.header("authorization") != Some("Bearer lyxvo") {
            return Response::error(StatusCode::UNAUTHORIZED);
        }
        next.run(req).await
    }

    let t = App::new()
        .get("/secret", |_req: Request| async {
            ORDER.lock().unwrap().push("handler");
            "secret"
        })
        .around(outer)
        .around(guard)
        .tester();

    let denied = t.get("/secret").send();
    assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(denied.header_value("x-outer"), Some("1"));
    assert_eq!(*ORDER.lock().unwrap(), ["outer in", "guard", "outer out"]);

    ORDER.lock().unwrap().clear();
    let allowed = t
        .get("/secret")
        .header("Authorization", "Bearer lyxvo")
        .send();
    assert_eq!(allowed.text_body(), "secret");
    assert_eq!(
        *ORDER.lock().unwrap(),
        ["outer in", "guard", "handler", "outer out"]
    );
}

#[test]
fn middleware_also_sees_not_found() {
    let t = App::new()
        .around(|req: Request, next: Next| async move {
            next.run(req).await.header("x-powered", "Lyxvo.ai")
        })
        .tester();
    let response = t.get("/missing").send();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(response.header_value("x-powered"), Some("Lyxvo.ai"));
}

#[test]
fn state_is_shared_by_type() {
    struct Counter(AtomicUsize);
    struct SiteName(&'static str);

    let t = App::new()
        .with(Counter(AtomicUsize::new(0)))
        .with(SiteName("Lyxvo.ai"))
        .get("/visit", |req: Request| async move {
            let count = req
                .state::<Counter>()
                .unwrap()
                .0
                .fetch_add(1, Ordering::SeqCst)
                + 1;
            let site = req.state::<SiteName>().unwrap().0;
            assert!(req.state::<String>().is_none());
            format!("{site} visit {count}")
        })
        .tester();
    assert_eq!(t.get("/visit").send().text_body(), "Lyxvo.ai visit 1");
    assert_eq!(t.get("/visit").send().text_body(), "Lyxvo.ai visit 2");
}

#[test]
fn queries_forms_and_bodies() {
    let t = App::new()
        .get("/search", |req: Request| async move {
            format!(
                "{:?} {:?} {:?}",
                req.query("q"),
                req.query("page"),
                req.query("missing")
            )
        })
        .post("/form", |req: Request| async move {
            format!("{:?}", req.form())
        })
        .tester();
    assert_eq!(
        t.get("/search?q=rust+web%21&page=2").send().text_body(),
        r#"Some("rust web!") Some("2") None"#
    );
    assert_eq!(
        t.post("/form")
            .text("name=PT+Lyxvo&flag&x=%3D")
            .send()
            .text_body(),
        r#"[("name", "PT Lyxvo"), ("flag", ""), ("x", "=")]"#
    );
}

#[test]
fn replies_convert_to_responses() {
    let t = App::new()
        .get("/unit", |_req: Request| async {})
        .get("/status", |_req: Request| async { StatusCode::FORBIDDEN })
        .get("/ok", |_req: Request| async { StatusCode::ACCEPTED })
        .get("/result", |req: Request| async move {
            if req.query("fail").is_some() {
                Err(StatusCode::BAD_REQUEST)
            } else {
                Ok(Response::html("<p>fine</p>"))
            }
        })
        .get("/bytes", |_req: Request| async { vec![1u8, 2, 3] })
        .tester();
    assert_eq!(t.get("/unit").send().status(), StatusCode::NO_CONTENT);
    let forbidden = t.get("/status").send();
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    assert!(forbidden.text_body().contains("403"));
    assert_eq!(t.get("/ok").send().status(), StatusCode::ACCEPTED);
    assert_eq!(t.get("/result").send().text_body(), "<p>fine</p>");
    assert_eq!(
        t.get("/result?fail").send().status(),
        StatusCode::BAD_REQUEST
    );
    let bytes = t.get("/bytes").send();
    assert_eq!(bytes.body(), [1, 2, 3]);
    assert_eq!(
        bytes.header_value("content-type"),
        Some("application/octet-stream")
    );
}

#[test]
fn fallback_replaces_not_found() {
    let t = App::new()
        .fallback(|req: Request| async move {
            (StatusCode::NOT_FOUND, format!("no page at {}", req.path()))
        })
        .tester();
    let response = t.get("/x").send();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(response.text_body(), "no page at /x");
}

#[test]
fn handlers_can_await_runtime_features() {
    let t = App::new()
        .get("/work", |_req: Request| async {
            lyxvo_ai_runtime::sleep(Duration::from_millis(5)).await;
            let sum = lyxvo_ai_runtime::spawn_blocking(|| (1..=10).sum::<u32>())
                .await
                .unwrap();
            format!("sum {sum}")
        })
        .tester();
    assert_eq!(t.get("/work").send().text_body(), "sum 55");
}

#[test]
fn custom_methods_route() {
    let t = App::new()
        .route(
            Method::Other("PURGE".into()),
            "/cache",
            |_req: Request| async { "purged" },
        )
        .tester();
    assert_eq!(
        t.request(Method::Other("PURGE".into()), "/cache")
            .send()
            .text_body(),
        "purged"
    );
}

#[test]
#[should_panic(expected = "[Lyxvo.ai] route defined twice: GET /a")]
fn duplicate_routes_panic() {
    let _ = App::new()
        .get("/a", |_req: Request| async { "1" })
        .get("/a", |_req: Request| async { "2" });
}

#[test]
#[should_panic(expected = "conflicts with '@id'")]
fn conflicting_capture_names_panic() {
    let _ = App::new()
        .get("/u/@id", |_req: Request| async { "1" })
        .get("/u/@name/posts", |_req: Request| async { "2" });
}

#[test]
#[should_panic(expected = "must be the last segment")]
fn tail_must_be_last() {
    let _ = App::new().get("/f/@@rest/x", |_req: Request| async { "1" });
}

#[test]
#[should_panic(expected = "must start with '/'")]
fn pattern_must_start_with_slash() {
    let _ = App::new().get("blog", |_req: Request| async { "1" });
}
