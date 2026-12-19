// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai CORS
//!
//! Cross-origin resource sharing for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library. A [`Cors`]
//! policy answers preflight requests and adds the right headers to real
//! ones; anything it does not allow gets no CORS headers, so the browser
//! blocks it.
//!
//! ```
//! use lyxvo_ai_cors::{Cors, Preflight};
//!
//! let cors = Cors::new()
//!     .allow_origin("https://lyxvo.ai")
//!     .allow_origin("https://*.lyxvo.ai")
//!     .allow_methods(["GET", "POST"])
//!     .allow_headers(["content-type"])
//!     .max_age(600);
//!
//! // OPTIONS with Origin and Access-Control-Request-Method:
//! let answer = cors.preflight(Some("https://app.lyxvo.ai"), Some("POST"), Some("Content-Type"));
//! let Preflight::Allowed(headers) = answer else { panic!() };
//! assert!(headers.contains(&("Access-Control-Allow-Origin", "https://app.lyxvo.ai".to_string())));
//!
//! // Any other request: add these headers to the response.
//! assert!(cors.response_headers(Some("https://evil.example")).iter().all(|(name, _)| *name == "Vary"));
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

/// Methods every policy allows, as the CORS standard treats them as simple.
const SIMPLE_METHODS: [&str; 3] = ["GET", "HEAD", "POST"];

#[derive(Clone, Debug, PartialEq, Eq)]
enum OriginRule {
    Exact(String),
    /// `scheme://` and the domain suffix (starting with a dot) of `scheme://*.domain`.
    Subdomain(String, String),
}

/// A CORS policy. Nothing is allowed until it is added.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Cors {
    any_origin: bool,
    origins: Vec<OriginRule>,
    methods: Vec<String>,
    any_header: bool,
    headers: Vec<String>,
    expose: Vec<String>,
    credentials: bool,
    private_network: bool,
    max_age: Option<u32>,
}

/// The answer to a preflight (`OPTIONS`) request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preflight {
    /// Not a CORS preflight: handle the `OPTIONS` request normally.
    NotPreflight,
    /// Allowed: answer `204 No Content` with these headers.
    Allowed(Vec<(&'static str, String)>),
    /// Refused: answer with these headers only (just `Vary`), which the
    /// browser treats as a refusal. The reason is for logs.
    Refused(Vec<(&'static str, String)>, &'static str),
}

fn lower(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn is_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

impl Cors {
    /// An empty policy.
    pub fn new() -> Cors {
        Cors::default()
    }

    /// A permissive policy for public, read-only APIs: any origin, the simple
    /// methods, any request header, no credentials.
    pub fn public() -> Cors {
        Cors::new().allow_any_origin().allow_any_header()
    }

    /// Allows an origin such as `https://lyxvo.ai`, or every subdomain with
    /// `https://*.lyxvo.ai` (not the bare domain itself).
    ///
    /// # Panics
    ///
    /// If the origin has a path, or a `*` anywhere but right after `://`.
    pub fn allow_origin(mut self, origin: &str) -> Cors {
        let origin = lower(origin);
        let (scheme, rest) = origin
            .split_once("://")
            .expect("[Lyxvo.ai] an origin needs a scheme, like https://");
        assert!(
            !rest.contains('/'),
            "[Lyxvo.ai] an origin has no path: {origin}"
        );
        if let Some(domain) = rest.strip_prefix("*.") {
            assert!(
                !domain.contains('*') && !domain.is_empty(),
                "[Lyxvo.ai] invalid origin pattern: {origin}"
            );
            self.origins.push(OriginRule::Subdomain(
                format!("{scheme}://"),
                format!(".{domain}"),
            ));
        } else {
            assert!(
                !rest.contains('*'),
                "[Lyxvo.ai] invalid origin pattern: {origin}"
            );
            self.origins.push(OriginRule::Exact(origin));
        }
        self
    }

    /// Allows every origin. With credentials, the request's origin is echoed
    /// back instead of `*`, as browsers require.
    pub fn allow_any_origin(mut self) -> Cors {
        self.any_origin = true;
        self
    }

    /// Allows methods beyond `GET`, `HEAD` and `POST`.
    pub fn allow_methods<'a>(mut self, methods: impl IntoIterator<Item = &'a str>) -> Cors {
        for method in methods {
            let method = method.trim().to_ascii_uppercase();
            assert!(is_token(&method), "[Lyxvo.ai] invalid method: {method}");
            if !self.methods.contains(&method) {
                self.methods.push(method);
            }
        }
        self
    }

    /// Allows request headers (matched without regard to case).
    pub fn allow_headers<'a>(mut self, headers: impl IntoIterator<Item = &'a str>) -> Cors {
        for header in headers {
            let header = lower(header);
            assert!(
                is_token(&header),
                "[Lyxvo.ai] invalid header name: {header}"
            );
            if !self.headers.contains(&header) {
                self.headers.push(header);
            }
        }
        self
    }

    /// Allows any request header the browser asks for.
    pub fn allow_any_header(mut self) -> Cors {
        self.any_header = true;
        self
    }

    /// Lets scripts read these response headers.
    pub fn expose_headers<'a>(mut self, headers: impl IntoIterator<Item = &'a str>) -> Cors {
        for header in headers {
            let header = lower(header);
            assert!(
                is_token(&header),
                "[Lyxvo.ai] invalid header name: {header}"
            );
            self.expose.push(header);
        }
        self
    }

    /// Allows cookies and HTTP authentication on cross-origin requests.
    pub fn allow_credentials(mut self, allow: bool) -> Cors {
        self.credentials = allow;
        self
    }

    /// Answers private network access preflights from public sites.
    pub fn allow_private_network(mut self, allow: bool) -> Cors {
        self.private_network = allow;
        self
    }

    /// How long, in seconds, browsers may cache a preflight answer.
    pub fn max_age(mut self, seconds: u32) -> Cors {
        self.max_age = Some(seconds);
        self
    }

    /// Whether `origin` (the request's `Origin` header) is allowed.
    pub fn is_origin_allowed(&self, origin: &str) -> bool {
        if self.any_origin {
            return true;
        }
        let origin = lower(origin);
        self.origins.iter().any(|rule| match rule {
            OriginRule::Exact(exact) => *exact == origin,
            OriginRule::Subdomain(scheme, suffix) => {
                origin.strip_prefix(scheme.as_str()).is_some_and(|host| {
                    // Drop the port, then require at least one label before the suffix.
                    let host = host
                        .rsplit_once(':')
                        .filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit()))
                        .map_or(host, |(h, _)| h);
                    host.len() > suffix.len()
                        && host.ends_with(suffix.as_str())
                        && !host.contains('/')
                })
            }
        })
    }

    fn is_method_allowed(&self, method: &str) -> bool {
        SIMPLE_METHODS.contains(&method) || self.methods.iter().any(|m| m == method)
    }

    fn vary(&self, headers: &mut Vec<(&'static str, String)>, preflight: bool) {
        // A fixed `*` answer does not depend on the request.
        if self.any_origin && !self.credentials && !preflight {
            return;
        }
        let mut vary = String::from("Origin");
        if preflight {
            vary.push_str(", Access-Control-Request-Method, Access-Control-Request-Headers");
        }
        headers.push(("Vary", vary));
    }

    fn allow_origin_header(&self, origin: &str, headers: &mut Vec<(&'static str, String)>) {
        let value = if self.any_origin && !self.credentials {
            "*".to_string()
        } else {
            origin.trim().to_string()
        };
        headers.push(("Access-Control-Allow-Origin", value));
        if self.credentials {
            headers.push(("Access-Control-Allow-Credentials", "true".to_string()));
        }
    }

    /// Answers an `OPTIONS` request from its `Origin`,
    /// `Access-Control-Request-Method` and `Access-Control-Request-Headers`.
    pub fn preflight(
        &self,
        origin: Option<&str>,
        method: Option<&str>,
        headers: Option<&str>,
    ) -> Preflight {
        self.preflight_with(origin, method, headers, false)
    }

    /// Like [`Cors::preflight`], also given whether the request carries
    /// `Access-Control-Request-Private-Network: true`.
    pub fn preflight_with(
        &self,
        origin: Option<&str>,
        method: Option<&str>,
        request_headers: Option<&str>,
        private_network: bool,
    ) -> Preflight {
        let (Some(origin), Some(method)) = (origin, method) else {
            return Preflight::NotPreflight;
        };
        let mut out = Vec::new();
        self.vary(&mut out, true);
        if !self.is_origin_allowed(origin) {
            return Preflight::Refused(out, "origin not allowed");
        }
        let method = method.trim();
        if !self.is_method_allowed(method) {
            return Preflight::Refused(out, "method not allowed");
        }
        let asked: Vec<String> = request_headers
            .unwrap_or("")
            .split(',')
            .map(lower)
            .filter(|h| !h.is_empty())
            .collect();
        if !self.any_header && asked.iter().any(|h| !self.headers.contains(h)) {
            return Preflight::Refused(out, "header not allowed");
        }
        if private_network && !self.private_network {
            return Preflight::Refused(out, "private network access not allowed");
        }
        self.allow_origin_header(origin, &mut out);
        out.push(("Access-Control-Allow-Methods", method.to_string()));
        if !asked.is_empty() {
            out.push(("Access-Control-Allow-Headers", asked.join(", ")));
        }
        if private_network {
            out.push(("Access-Control-Allow-Private-Network", "true".to_string()));
        }
        if let Some(age) = self.max_age {
            out.push(("Access-Control-Max-Age", age.to_string()));
        }
        Preflight::Allowed(out)
    }

    /// Headers to add to a normal (non-preflight) response, given the
    /// request's `Origin`. Disallowed or missing origins get only `Vary`.
    pub fn response_headers(&self, origin: Option<&str>) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        self.vary(&mut out, false);
        let Some(origin) = origin else { return out };
        if !self.is_origin_allowed(origin) {
            return out;
        }
        self.allow_origin_header(origin, &mut out);
        if !self.expose.is_empty() {
            out.push(("Access-Control-Expose-Headers", self.expose.join(", ")));
        }
        out
    }
}
