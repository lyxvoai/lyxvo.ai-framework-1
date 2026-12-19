// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Ready-made middleware. Add them with [`App::around`](crate::App::around);
//! the first one added runs outermost.
//!
//! A good order for a site:
//!
//! ```
//! use lyxvo_ai::{App, middleware};
//!
//! let app = App::new()
//!     .around(middleware::request_log())
//!     .around(middleware::security_headers())
//!     .around(middleware::compress())
//!     .around(middleware::conditional());
//! ```

use std::sync::Arc;
use std::time::Instant;

use lyxvo_ai_cors::{Cors, Preflight};
use lyxvo_ai_etag::{Conditions, ETag, Outcome};
use lyxvo_ai_gzip::Level;
use lyxvo_ai_http::{HeaderName, HeaderValue, Method};
use lyxvo_ai_rate_limit::{Decision, Quota, RateLimiter};
use lyxvo_ai_server::{Around, Next, Request, Response, StatusCode};

fn set(response: &mut Response, name: &str, value: &str) {
    if let (Ok(name), Ok(value)) = (HeaderName::new(name), HeaderValue::from_str_value(value)) {
        response.headers_mut().insert(name, value);
    }
}

/// Adds `value` to the `Vary` header unless it is already listed.
fn vary(response: &mut Response, value: &str) {
    let current = response.header_value("vary").unwrap_or("").to_string();
    if current
        .split(',')
        .any(|v| v.trim().eq_ignore_ascii_case(value) || v.trim() == "*")
    {
        return;
    }
    let joined = if current.trim().is_empty() {
        value.to_string()
    } else {
        format!("{current}, {value}")
    };
    set(response, "vary", &joined);
}

fn owned(request: &Request, name: &str) -> Option<String> {
    request.header(name).map(str::to_string)
}

/// Compresses responses with gzip when the client accepts it.
///
/// Only `200 OK` responses of at least 1 KiB with a compressible type
/// (HTML, CSS, JavaScript, JSON, SVG, XML, text) are compressed. `Vary:
/// Accept-Encoding` is always added to those, and a strong `ETag` becomes
/// weak, since the bytes on the wire differ.
pub fn compress() -> impl Around {
    compress_with(Level::DEFAULT, 1024)
}

/// [`compress`] with a chosen level and minimum body size.
pub fn compress_with(level: Level, min_size: usize) -> impl Around {
    move |request: Request, next: Next| {
        let accept = owned(&request, "accept-encoding");
        async move {
            let mut response = next.run(request).await;
            if response.status() != StatusCode::OK
                || response.headers().contains("content-encoding")
            {
                return response;
            }
            let compressible = response
                .header_value("content-type")
                .is_some_and(lyxvo_ai_mime::is_compressible);
            if !compressible || response.body().len() < min_size {
                return response;
            }
            vary(&mut response, "Accept-Encoding");
            if lyxvo_ai_accept::encoding(accept.as_deref(), &["gzip"]) != Some("gzip") {
                return response;
            }
            let packed = lyxvo_ai_gzip::gzip::compress(response.body(), level);
            if packed.len() >= response.body().len() {
                return response;
            }
            response.set_body(packed);
            set(&mut response, "content-encoding", "gzip");
            if let Some(etag) = response
                .header_value("etag")
                .and_then(|v| ETag::parse(v).ok())
            {
                if !etag.is_weak() {
                    let weak = ETag::weak(etag.tag())
                        .expect("a parsed tag is valid")
                        .to_string();
                    set(&mut response, "etag", &weak);
                }
            }
            response
        }
    }
}

/// Adds an `ETag` to successful `GET` and `HEAD` responses and answers
/// `304 Not Modified` when the client already has that version, using
/// `If-None-Match` and `If-Modified-Since` (with a `Last-Modified` the
/// handler set).
///
/// Put it after [`compress`], so tags are computed on the plain body.
pub fn conditional() -> impl Around {
    |request: Request, next: Next| {
        let safe = matches!(request.method(), Method::Get | Method::Head);
        let if_none_match = owned(&request, "if-none-match");
        let if_modified_since = owned(&request, "if-modified-since");
        async move {
            let mut response = next.run(request).await;
            if !safe || response.status() != StatusCode::OK {
                return response;
            }
            if !response.headers().contains("etag") {
                let tag = ETag::from_content(response.body()).to_string();
                set(&mut response, "etag", &tag);
            }
            let etag = response
                .header_value("etag")
                .and_then(|v| ETag::parse(v).ok());
            let modified = response
                .header_value("last-modified")
                .and_then(|v| lyxvo_ai_httpdate::parse(v).ok());
            let conditions = Conditions {
                if_none_match: if_none_match.as_deref(),
                if_modified_since: if_modified_since.as_deref(),
                ..Conditions::default()
            };
            if conditions.evaluate("GET", etag.as_ref(), modified) == Outcome::NotModified {
                return not_modified(&response);
            }
            response
        }
    }
}

/// A `304` carrying the validator and caching headers of `full`.
pub(crate) fn not_modified(full: &Response) -> Response {
    let mut response = Response::new(StatusCode::NOT_MODIFIED);
    for name in [
        "etag",
        "last-modified",
        "cache-control",
        "vary",
        "expires",
        "content-location",
    ] {
        if let Some(value) = full.header_value(name) {
            set(&mut response, name, value);
        }
    }
    response
}

/// Sets protective headers unless a handler already set them:
/// `X-Content-Type-Options: nosniff`, `X-Frame-Options: SAMEORIGIN`,
/// `Referrer-Policy: strict-origin-when-cross-origin`,
/// `Cross-Origin-Opener-Policy: same-origin`, and on HTTPS requests (as
/// reported by Nginx) `Strict-Transport-Security` for one year.
pub fn security_headers() -> impl Around {
    |request: Request, next: Next| {
        let secure = request.is_secure();
        async move {
            let mut response = next.run(request).await;
            let mut defaults = vec![
                ("x-content-type-options", "nosniff"),
                ("x-frame-options", "SAMEORIGIN"),
                ("referrer-policy", "strict-origin-when-cross-origin"),
                ("cross-origin-opener-policy", "same-origin"),
            ];
            if secure {
                defaults.push((
                    "strict-transport-security",
                    "max-age=31536000; includeSubDomains",
                ));
            }
            for (name, value) in defaults {
                if !response.headers().contains(name) {
                    set(&mut response, name, value);
                }
            }
            response
        }
    }
}

/// Applies a CORS policy: answers preflight `OPTIONS` requests itself and
/// adds `Access-Control-*` headers to other responses.
pub fn cors(policy: Cors) -> impl Around {
    let policy = Arc::new(policy);
    move |request: Request, next: Next| {
        let policy = policy.clone();
        let origin = owned(&request, "origin");
        let preflight = if *request.method() == Method::Options {
            policy.preflight_with(
                origin.as_deref(),
                request.header("access-control-request-method"),
                request.header("access-control-request-headers"),
                request.header("access-control-request-private-network") == Some("true"),
            )
        } else {
            Preflight::NotPreflight
        };
        async move {
            let headers = match preflight {
                Preflight::Allowed(headers) | Preflight::Refused(headers, _) => {
                    let mut response = Response::new(StatusCode::NO_CONTENT);
                    for (name, value) in headers {
                        set(&mut response, name, &value);
                    }
                    return response;
                }
                Preflight::NotPreflight => policy.response_headers(origin.as_deref()),
            };
            let mut response = next.run(request).await;
            for (name, value) in headers {
                if name == "Vary" {
                    vary(&mut response, &value);
                } else {
                    set(&mut response, name, &value);
                }
            }
            response
        }
    }
}

/// Limits requests per client address (as reported by Nginx through
/// `X-Forwarded-For` from a trusted proxy). Refused requests get `429 Too
/// Many Requests` with `Retry-After`; every response carries `RateLimit-*`
/// headers.
pub fn rate_limit(quota: Quota) -> impl Around {
    let limiter: Arc<RateLimiter<String>> = Arc::new(RateLimiter::new(quota));
    move |request: Request, next: Next| {
        let limiter = limiter.clone();
        let key = request
            .client_ip()
            .map_or_else(|| "unknown".to_string(), |ip| ip.to_string());
        let decision = limiter.check(key.as_str());
        async move {
            let mut response = match decision {
                Decision::Allowed { .. } => next.run(request).await,
                Decision::Limited { .. } => Response::error(StatusCode::TOO_MANY_REQUESTS),
            };
            for (name, value) in decision.headers(limiter.quota()) {
                set(&mut response, name, &value);
            }
            response
        }
    }
}

/// Logs every request with `lyxvo-ai-log` under the target
/// `lyxvo_ai::request`: method, path, status, response size and time
/// taken. Call [`log::init`](crate::log::init) once at start-up to choose
/// the level and format.
pub fn request_log() -> impl Around {
    const LOG: lyxvo_ai_log::Logger = lyxvo_ai_log::Logger::new("lyxvo_ai::request");
    |request: Request, next: Next| {
        let method = request.method().as_str().to_string();
        let path = request.path().to_string();
        let client = request
            .client_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_default();
        let started = Instant::now();
        async move {
            let response = next.run(request).await;
            let status = response.status().as_u16();
            let level = if status >= 500 {
                lyxvo_ai_log::Level::Error
            } else if status >= 400 {
                lyxvo_ai_log::Level::Warn
            } else {
                lyxvo_ai_log::Level::Info
            };
            let elapsed = lyxvo_ai_log::Elapsed(started.elapsed());
            let bytes = response.body().len();
            LOG.event(
                level,
                format_args!("{method} {path}"),
                &[
                    ("status", &status),
                    ("bytes", &bytes),
                    ("client", &client),
                    ("elapsed", &elapsed),
                ],
            );
            response
        }
    }
}
