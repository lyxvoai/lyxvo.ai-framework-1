// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The Lyxvo.ai route tree.
//!
//! Each node is one path segment. A node has exact children, at most one
//! `@name` child and at most one `@@name` tail. Lookup tries them in that
//! order and backtracks, so the most specific route always wins.

use std::sync::Arc;

use lyxvo_ai_http::{Method, percent_decode};

use crate::app::Handler;

type Endpoints = Vec<(Method, Arc<dyn Handler>)>;

#[derive(Default)]
struct Node {
    exact: Vec<(String, Node)>,
    capture: Option<(String, Box<Node>)>,
    tail: Option<(String, Endpoints)>,
    endpoints: Endpoints,
}

enum Segment {
    Exact(String),
    Capture(String),
    Tail(String),
}

fn valid_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn parse_pattern(pattern: &str) -> Vec<Segment> {
    assert!(
        pattern.starts_with('/'),
        "[Lyxvo.ai] route pattern must start with '/': {pattern:?}"
    );
    if pattern == "/" {
        return Vec::new();
    }
    let parts: Vec<&str> = pattern[1..].split('/').collect();
    let last = parts.len() - 1;
    parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if let Some(name) = part.strip_prefix("@@") {
                assert!(
                    valid_name(name),
                    "[Lyxvo.ai] invalid capture name {name:?} in {pattern:?}: use lowercase letters, digits and _"
                );
                assert!(
                    index == last,
                    "[Lyxvo.ai] '@@{name}' must be the last segment of {pattern:?}"
                );
                Segment::Tail(name.to_owned())
            } else if let Some(name) = part.strip_prefix('@') {
                assert!(
                    valid_name(name),
                    "[Lyxvo.ai] invalid capture name {name:?} in {pattern:?}: use lowercase letters, digits and _"
                );
                Segment::Capture(name.to_owned())
            } else {
                Segment::Exact((*part).to_owned())
            }
        })
        .collect()
}

fn add_endpoint(
    endpoints: &mut Endpoints,
    method: Method,
    handler: Arc<dyn Handler>,
    pattern: &str,
) {
    assert!(
        !endpoints.iter().any(|(existing, _)| *existing == method),
        "[Lyxvo.ai] route defined twice: {method} {pattern}"
    );
    endpoints.push((method, handler));
}

/// The result of a lookup.
pub(crate) enum Lookup<'a> {
    /// A handler for the method, with the captured values.
    Handler(&'a Arc<dyn Handler>, Vec<(String, String)>),
    /// The path exists, but not for this method. Holds the allowed methods.
    MethodNotAllowed(Vec<Method>),
    /// No route has this path.
    NotFound,
}

#[derive(Default)]
pub(crate) struct Router {
    root: Node,
    count: usize,
}

impl Router {
    pub(crate) fn insert(&mut self, method: Method, pattern: &str, handler: Arc<dyn Handler>) {
        let mut node = &mut self.root;
        for segment in parse_pattern(pattern) {
            match segment {
                Segment::Exact(text) => {
                    let index = match node.exact.iter().position(|(key, _)| *key == text) {
                        Some(index) => index,
                        None => {
                            node.exact.push((text, Node::default()));
                            node.exact.len() - 1
                        }
                    };
                    node = &mut node.exact[index].1;
                }
                Segment::Capture(name) => {
                    let (existing, child) = node
                        .capture
                        .get_or_insert_with(|| (name.clone(), Box::default()));
                    assert!(
                        *existing == name,
                        "[Lyxvo.ai] capture '@{name}' in {pattern:?} conflicts with '@{existing}' at the same place"
                    );
                    node = child;
                }
                Segment::Tail(name) => {
                    let (existing, endpoints) =
                        node.tail.get_or_insert_with(|| (name.clone(), Vec::new()));
                    assert!(
                        *existing == name,
                        "[Lyxvo.ai] capture '@@{name}' in {pattern:?} conflicts with '@@{existing}' at the same place"
                    );
                    add_endpoint(endpoints, method, handler, pattern);
                    self.count += 1;
                    return;
                }
            }
        }
        add_endpoint(&mut node.endpoints, method, handler, pattern);
        self.count += 1;
    }

    pub(crate) fn len(&self) -> usize {
        self.count
    }

    /// Finds the handler for `method` and an encoded `path`.
    pub(crate) fn find(&self, method: &Method, path: &str) -> Lookup<'_> {
        let Some(segments) = split_path(path) else {
            return Lookup::NotFound;
        };
        let mut captures = Vec::new();
        let Some(endpoints) = search(&self.root, &segments, &mut captures) else {
            return Lookup::NotFound;
        };
        let lookup = |wanted: &Method| {
            endpoints
                .iter()
                .find(|(candidate, _)| candidate == wanted)
                .map(|(_, handler)| handler)
        };
        let handler = lookup(method).or_else(|| {
            // HEAD is answered by GET; the server drops the body.
            (*method == Method::Head)
                .then(|| lookup(&Method::Get))
                .flatten()
        });
        match handler {
            Some(handler) => Lookup::Handler(handler, captures),
            None => {
                let mut allowed: Vec<Method> =
                    endpoints.iter().map(|(method, _)| method.clone()).collect();
                if allowed.contains(&Method::Get) && !allowed.contains(&Method::Head) {
                    allowed.push(Method::Head);
                }
                Lookup::MethodNotAllowed(allowed)
            }
        }
    }
}

/// Splits an encoded path into decoded segments. Encoded slashes stay
/// inside their segment. Returns `None` for invalid encoding or UTF-8.
fn split_path(path: &str) -> Option<Vec<String>> {
    let path = path.strip_prefix('/')?;
    if path.is_empty() {
        return Some(Vec::new());
    }
    path.split('/')
        .map(|segment| String::from_utf8(percent_decode(segment)?).ok())
        .collect()
}

fn search<'a>(
    node: &'a Node,
    segments: &[String],
    captures: &mut Vec<(String, String)>,
) -> Option<&'a Endpoints> {
    let Some((first, rest)) = segments.split_first() else {
        return (!node.endpoints.is_empty()).then_some(&node.endpoints);
    };

    if let Some((_, child)) = node.exact.iter().find(|(key, _)| key == first) {
        if let Some(found) = search(child, rest, captures) {
            return Some(found);
        }
    }

    if let Some((name, child)) = &node.capture {
        if !first.is_empty() {
            captures.push((name.clone(), first.clone()));
            if let Some(found) = search(child, rest, captures) {
                return Some(found);
            }
            captures.pop();
        }
    }

    if let Some((name, endpoints)) = &node.tail {
        captures.push((name.clone(), segments.join("/")));
        return Some(endpoints);
    }

    None
}
