// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Static files.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use lyxvo_ai_cache_control::CacheControl;
use lyxvo_ai_etag::{Conditions, ETag, Outcome};
use lyxvo_ai_range::Ranges;
use lyxvo_ai_server::{BoxedFuture, Handler, Request, Response, StatusCode};

use crate::middleware::not_modified;

/// Serves files from a folder, safely and with full HTTP caching.
///
/// Mount it on a route ending in `@@path`:
///
/// ```no_run
/// use lyxvo_ai::{App, Files};
///
/// let app = App::new().get("/assets/@@path", Files::new("public"));
/// ```
///
/// - Paths with `..`, hidden names (`.env`), backslashes or drive letters
///   are refused, and symbolic links may not lead outside the folder.
/// - `ETag`, `Last-Modified` and `304 Not Modified` for repeat visits.
/// - Fingerprinted names such as `app.3f9a1c2b.js` are cached for a year
///   as immutable; other files are revalidated on every use.
/// - Byte ranges (`206 Partial Content`) for video, audio and downloads.
/// - A folder serves its `index.html`.
#[derive(Clone, Debug)]
pub struct Files {
    inner: Arc<Config>,
}

#[derive(Debug)]
struct Config {
    root: PathBuf,
    max_age: Option<u32>,
    index: bool,
}

impl Files {
    /// Serves the folder `root`.
    pub fn new(root: impl Into<PathBuf>) -> Files {
        Files {
            inner: Arc::new(Config {
                root: root.into(),
                max_age: None,
                index: true,
            }),
        }
    }

    /// Lets browsers reuse non-fingerprinted files for `seconds` without
    /// asking. Default: they always revalidate (cheap with `304`).
    pub fn max_age(self, seconds: u32) -> Files {
        let config = &self.inner;
        Files {
            inner: Arc::new(Config {
                root: config.root.clone(),
                max_age: Some(seconds),
                index: config.index,
            }),
        }
    }

    /// Whether a folder serves its `index.html`. Default: yes.
    pub fn index(self, on: bool) -> Files {
        let config = &self.inner;
        Files {
            inner: Arc::new(Config {
                root: config.root.clone(),
                max_age: config.max_age,
                index: on,
            }),
        }
    }
}

/// Splits a decoded request path into safe segments, or `None`.
fn safe_segments(path: &str) -> Option<Vec<&str>> {
    let mut segments = Vec::new();
    for segment in path.split('/') {
        if segment.is_empty() {
            continue;
        }
        let bad = segment == ".."
            || segment.starts_with('.')
            || segment.contains(['\\', ':', '\0'])
            || segment.chars().any(char::is_control);
        if bad {
            return None;
        }
        segments.push(segment);
    }
    Some(segments)
}

/// Whether a file name carries a content hash, such as `app.3f9a1c2b.js`
/// or `font-8c2d01ff.woff2`.
fn is_fingerprinted(name: &str) -> bool {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.rsplit(['.', '-']).next().is_some_and(|hash| {
        hash.len() >= 8
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && hash.bytes().any(|b| b.is_ascii_digit())
    }) && stem.contains(['.', '-'])
}

struct Found {
    path: PathBuf,
    data: Vec<u8>,
    modified: Option<SystemTime>,
}

fn find(config: &Config, relative: &str) -> Option<Found> {
    let segments = safe_segments(relative)?;
    let root = config.root.canonicalize().ok()?;
    let mut path = root.clone();
    for segment in &segments {
        path.push(segment);
    }
    let mut path = path.canonicalize().ok()?;
    if !path.starts_with(&root) {
        return None;
    }
    let mut meta = std::fs::metadata(&path).ok()?;
    if meta.is_dir() {
        if !config.index {
            return None;
        }
        path.push("index.html");
        meta = std::fs::metadata(&path).ok()?;
    }
    if !meta.is_file() {
        return None;
    }
    let data = std::fs::read(&path).ok()?;
    Some(Found {
        path,
        data,
        modified: meta.modified().ok(),
    })
}

fn file_name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

impl Handler for Files {
    fn call(&self, request: Request) -> BoxedFuture<Response> {
        let config = self.inner.clone();
        let relative = request
            .param("path")
            .map_or_else(|| request.path().to_string(), str::to_string);
        let if_none_match = request.header("if-none-match").map(str::to_string);
        let if_modified_since = request.header("if-modified-since").map(str::to_string);
        let range = request.header("range").map(str::to_string);
        let if_range = request.header("if-range").map(str::to_string);
        Box::pin(async move {
            let found = lyxvo_ai_runtime::spawn_blocking(move || {
                find(&config, &relative).map(|f| (f, config))
            })
            .await
            .ok()
            .flatten();
            let Some((found, config)) = found else {
                return Response::error(StatusCode::NOT_FOUND);
            };
            let len = found.data.len() as u64;
            let etag = ETag::from_metadata(len, found.modified.unwrap_or(SystemTime::UNIX_EPOCH));
            let cache = if is_fingerprinted(file_name(&found.path)) {
                CacheControl::immutable()
            } else {
                match config.max_age {
                    Some(seconds) => CacheControl::new().public().max_age(seconds),
                    None => CacheControl::revalidate(),
                }
            };
            let mut response = Response::new(StatusCode::OK)
                .header("content-type", lyxvo_ai_mime::from_path(&found.path))
                .header("etag", &etag.to_string())
                .header("cache-control", &cache.to_string())
                .header("accept-ranges", "bytes");
            if let Some(modified) = found.modified {
                response = response.header("last-modified", &lyxvo_ai_httpdate::format(modified));
            }
            let conditions = Conditions {
                if_none_match: if_none_match.as_deref(),
                if_modified_since: if_modified_since.as_deref(),
                ..Conditions::default()
            };
            if conditions.evaluate("GET", Some(&etag), found.modified) == Outcome::NotModified {
                return not_modified(&response);
            }
            let use_range = range.is_some()
                && if_range.as_deref().is_none_or(|value| {
                    lyxvo_ai_etag::if_range_matches(value, Some(&etag), found.modified)
                });
            if let (true, Some(range)) = (use_range, range) {
                match lyxvo_ai_range::parse(&range, len) {
                    Ranges::Satisfiable(ranges) if ranges.len() == 1 => {
                        let part = ranges[0];
                        response = response
                            .with_status(StatusCode::PARTIAL_CONTENT)
                            .header("content-range", &part.content_range(len));
                        response.set_body(found.data[part.to_usize_range()].to_vec());
                        return response;
                    }
                    Ranges::Satisfiable(ranges) => {
                        let boundary = format!("LyxvoAI{}", lyxvo_ai_random::token(16));
                        let content_type = lyxvo_ai_mime::from_path(&found.path);
                        let body = lyxvo_ai_range::multipart_body(
                            &found.data,
                            &ranges,
                            content_type,
                            &boundary,
                        );
                        response = response.with_status(StatusCode::PARTIAL_CONTENT).header(
                            "content-type",
                            &format!("multipart/byteranges; boundary={boundary}"),
                        );
                        response.set_body(body);
                        return response;
                    }
                    Ranges::Unsatisfiable => {
                        return Response::error(StatusCode::RANGE_NOT_SATISFIABLE).header(
                            "content-range",
                            &lyxvo_ai_range::unsatisfiable_content_range(len),
                        );
                    }
                    Ranges::Ignore => {}
                }
            }
            response.set_body(found.data);
            response
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments() {
        assert_eq!(
            safe_segments("/css/site.css"),
            Some(vec!["css", "site.css"])
        );
        assert_eq!(safe_segments("a//b/"), Some(vec!["a", "b"]));
        for bad in [
            "../x",
            "a/../b",
            ".env",
            "a/.git/config",
            "a\\b",
            "C:/x",
            "a\0b",
            "a/\nb",
        ] {
            assert_eq!(safe_segments(bad), None, "{bad}");
        }
    }

    #[test]
    fn fingerprints() {
        assert!(is_fingerprinted("app.3f9a1c2b.js"));
        assert!(is_fingerprinted("font-8c2d01ff.woff2"));
        assert!(!is_fingerprinted("app.js"));
        assert!(!is_fingerprinted("facade.js"));
        assert!(!is_fingerprinted("deadbeefcafe.js"));
        assert!(!is_fingerprinted("logo.png"));
    }
}
