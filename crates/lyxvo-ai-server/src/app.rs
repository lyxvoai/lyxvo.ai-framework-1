// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The application: routes, middleware and shared state.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use lyxvo_ai_http::{HeaderName, HeaderValue, Method, StatusCode};

use crate::error_page::error_page;
use crate::request::Request;
use crate::response::{Reply, Response};
use crate::router::{Lookup, Router};
use crate::server::Server;
use crate::state::StateMap;
use crate::testing::Tester;

/// A boxed future that can move between threads.
pub type BoxedFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// Something that answers a request. Implemented for every
/// `async fn(Request) -> impl Reply` and matching closure.
pub trait Handler: Send + Sync + 'static {
    /// Handles the request.
    fn call(&self, request: Request) -> BoxedFuture<Response>;
}

impl<F, Fut, R> Handler for F
where
    F: Fn(Request) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = R> + Send + 'static,
    R: Reply,
{
    fn call(&self, request: Request) -> BoxedFuture<Response> {
        let future = self(request);
        Box::pin(async move { future.await.into_response() })
    }
}

/// Middleware that runs around every request. Implemented for every
/// `async fn(Request, Next) -> impl Reply` and matching closure.
///
/// Call `next.run(request).await` to continue to the next middleware and
/// finally the route; or return a response directly to stop early.
pub trait Around: Send + Sync + 'static {
    /// Handles the request, usually by calling `next`.
    fn call(&self, request: Request, next: Next) -> BoxedFuture<Response>;
}

impl<F, Fut, R> Around for F
where
    F: Fn(Request, Next) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = R> + Send + 'static,
    R: Reply,
{
    fn call(&self, request: Request, next: Next) -> BoxedFuture<Response> {
        let future = self(request, next);
        Box::pin(async move { future.await.into_response() })
    }
}

/// The rest of the chain after the current middleware.
pub struct Next {
    app: Arc<AppInner>,
    index: usize,
}

impl Next {
    /// Runs the remaining middleware and the route.
    pub fn run(self, request: Request) -> BoxedFuture<Response> {
        match self.app.around.get(self.index) {
            Some(middleware) => {
                let middleware = middleware.clone();
                let next = Next {
                    app: self.app,
                    index: self.index + 1,
                };
                middleware.call(request, next)
            }
            None => self.app.route(request),
        }
    }
}

impl fmt::Debug for Next {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Next")
            .field("remaining", &(self.app.around.len() - self.index))
            .finish()
    }
}

/// Everything the server needs to answer requests.
pub(crate) struct AppInner {
    router: Router,
    around: Vec<Arc<dyn Around>>,
    fallback: Option<Arc<dyn Handler>>,
    pub(crate) state: Arc<StateMap>,
}

impl AppInner {
    /// Runs a request through the middleware and the router.
    pub(crate) fn handle(self: &Arc<Self>, request: Request) -> BoxedFuture<Response> {
        Next {
            app: self.clone(),
            index: 0,
        }
        .run(request)
    }

    fn route(&self, mut request: Request) -> BoxedFuture<Response> {
        match self.router.find(request.method(), request.path()) {
            Lookup::Handler(handler, captures) => {
                request.set_params(captures);
                handler.call(request)
            }
            Lookup::MethodNotAllowed(allowed) => {
                let list = allowed
                    .iter()
                    .map(Method::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut response = error_page(StatusCode::METHOD_NOT_ALLOWED);
                if let Ok(value) = HeaderValue::from_str_value(&list) {
                    response
                        .headers_mut()
                        .insert(HeaderName::new("allow").expect("valid name"), value);
                }
                Box::pin(async move { response })
            }
            Lookup::NotFound => {
                if let Some(redirect) = self.slash_redirect(&request) {
                    return Box::pin(async move { redirect });
                }
                match &self.fallback {
                    Some(fallback) => fallback.call(request),
                    None => Box::pin(async { error_page(StatusCode::NOT_FOUND) }),
                }
            }
        }
    }

    /// For GET and HEAD, redirects `/page/` to `/page` (or the reverse)
    /// when only the other form exists, so every page has one address.
    fn slash_redirect(&self, request: &Request) -> Option<Response> {
        if !matches!(request.method(), Method::Get | Method::Head) {
            return None;
        }
        let path = request.path();
        if path == "/" || !path.starts_with('/') {
            return None;
        }
        let other = match path.strip_suffix('/') {
            Some(trimmed) => trimmed.to_owned(),
            None => format!("{path}/"),
        };
        if !matches!(
            self.router.find(request.method(), &other),
            Lookup::Handler(..)
        ) {
            return None;
        }
        let location = match request.query_string() {
            Some(query) => format!("{other}?{query}"),
            None => other,
        };
        Response::new(StatusCode::PERMANENT_REDIRECT)
            .try_header("location", &location)
            .ok()
    }
}

/// A Lyxvo.ai application: routes, middleware and shared state.
///
/// Build it with chained calls, then serve it with [`App::listen`] or test
/// it with [`App::tester`].
pub struct App {
    router: Router,
    around: Vec<Arc<dyn Around>>,
    fallback: Option<Arc<dyn Handler>>,
    state: StateMap,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// An app with no routes.
    pub fn new() -> Self {
        App {
            router: Router::default(),
            around: Vec::new(),
            fallback: None,
            state: StateMap::default(),
        }
    }

    /// Adds a route for any method.
    ///
    /// # Panics
    ///
    /// Panics if the pattern is invalid or already has a handler for
    /// `method`. See the crate documentation for pattern syntax.
    pub fn route(mut self, method: Method, pattern: &str, handler: impl Handler) -> Self {
        self.router.insert(method, pattern, Arc::new(handler));
        self
    }

    /// Adds a `GET` route. `HEAD` requests are answered by it too.
    pub fn get(self, pattern: &str, handler: impl Handler) -> Self {
        self.route(Method::Get, pattern, handler)
    }

    /// Adds a `POST` route.
    pub fn post(self, pattern: &str, handler: impl Handler) -> Self {
        self.route(Method::Post, pattern, handler)
    }

    /// Adds a `PUT` route.
    pub fn put(self, pattern: &str, handler: impl Handler) -> Self {
        self.route(Method::Put, pattern, handler)
    }

    /// Adds a `PATCH` route.
    pub fn patch(self, pattern: &str, handler: impl Handler) -> Self {
        self.route(Method::Patch, pattern, handler)
    }

    /// Adds a `DELETE` route.
    pub fn delete(self, pattern: &str, handler: impl Handler) -> Self {
        self.route(Method::Delete, pattern, handler)
    }

    /// Adds middleware. The first one added runs first, around all the
    /// others and the route.
    pub fn around(mut self, middleware: impl Around) -> Self {
        self.around.push(Arc::new(middleware));
        self
    }

    /// Shares a value with every handler, read back with
    /// [`Request::state`]. One value per type; a second value of the same
    /// type replaces the first.
    pub fn with<T: Send + Sync + 'static>(mut self, value: T) -> Self {
        self.state.insert(value);
        self
    }

    /// Answers requests that match no route, instead of the built-in
    /// `404` page.
    pub fn fallback(mut self, handler: impl Handler) -> Self {
        self.fallback = Some(Arc::new(handler));
        self
    }

    /// A client that sends requests straight to the app, without a
    /// network port. Made for tests.
    pub fn tester(self) -> Tester {
        Tester::new(self.into_inner())
    }

    /// Serves the app on `address` with the default
    /// [`ServerConfig`](crate::ServerConfig), until the process stops.
    pub fn listen(self, address: impl std::net::ToSocketAddrs) -> std::io::Result<()> {
        Server::bind(address, self)?.run()
    }

    pub(crate) fn into_inner(self) -> Arc<AppInner> {
        Arc::new(AppInner {
            router: self.router,
            around: self.around,
            fallback: self.fallback,
            state: Arc::new(self.state),
        })
    }
}

impl fmt::Debug for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("App")
            .field("routes", &self.router.len())
            .field("middleware", &self.around.len())
            .field("state_values", &self.state.len())
            .finish()
    }
}
