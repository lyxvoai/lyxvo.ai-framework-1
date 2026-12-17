// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai server
//!
//! Routing, middleware, shared state and a hardened HTTP/1.1 server for
//! Lyxvo.ai, built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust
//! standard library and the Lyxvo.ai runtime and HTTP crates.
//!
//! ```
//! use lyxvo_ai_server::{App, Request, Response};
//!
//! async fn hello(req: Request) -> String {
//!     let name = req.param("name").unwrap_or("world");
//!     format!("Hello, {name}!")
//! }
//!
//! let app = App::new()
//!     .get("/", |_req: Request| async { Response::html("<h1>Lyxvo.ai</h1>") })
//!     .get("/hello/@name", hello);
//!
//! // Without a network port:
//! let tester = app.tester();
//! let response = tester.get("/hello/Lyxvo").send();
//! assert_eq!(response.text_body(), "Hello, Lyxvo!");
//!
//! // On a real port: app.listen("127.0.0.1:8080")
//! ```
//!
//! ## Route patterns
//!
//! - `/blog` matches exactly.
//! - `/blog/@slug` captures one segment as `slug`.
//! - `/files/@@path` captures the rest of the path as `path`.
//!
//! Exact segments win over `@` captures, which win over `@@` captures.
//! Defining the same method and pattern twice, or giving two captures at
//! the same place different names, panics when the app is built.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod app;
mod conn;
mod error_page;
mod proxy;
mod request;
mod response;
mod router;
mod server;
mod state;
mod testing;

pub use app::{App, Around, BoxedFuture, Handler, Next};
pub use request::Request;
pub use response::{Reply, Response};
pub use server::{Server, ServerConfig, ServerHandle};
pub use testing::{TestRequest, Tester};

pub use lyxvo_ai_http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
