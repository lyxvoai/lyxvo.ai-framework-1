// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! JSON replies and request helpers.

use lyxvo_ai_json::{FromJson, Map, ToJson};
use lyxvo_ai_server::{Reply, Request, Response, StatusCode};

/// A JSON response: any [`ToJson`] value, sent as `application/json`.
///
/// ```
/// use lyxvo_ai::{Json, Reply, json::Map};
///
/// let response = Json(Map::new().with("site", "Lyxvo.ai")).into_response();
/// assert_eq!(response.text_body(), r#"{"site":"Lyxvo.ai"}"#);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Json<T>(pub T);

impl<T: ToJson> Reply for Json<T> {
    fn into_response(self) -> Response {
        Response::json_raw(lyxvo_ai_json::to_string(&self.0.to_json()))
    }
}

fn json_error(status: StatusCode, message: &str) -> Response {
    Json(Map::new().with("error", message))
        .into_response()
        .with_status(status)
}

/// Extra methods on [`Request`].
pub trait RequestExt {
    /// Reads a JSON body into `T`.
    ///
    /// Fails with a ready-to-send response: `415` when the body is not
    /// declared as JSON, `400` with the reason when it does not parse or
    /// does not fit `T`.
    fn json<T: FromJson>(&self) -> Result<T, Response>;

    /// A cookie sent by the client.
    fn cookie(&self, name: &str) -> Option<&str>;

    /// Whether the client prefers HTML over JSON, judged by `Accept`.
    fn wants_html(&self) -> bool;
}

impl RequestExt for Request {
    fn json<T: FromJson>(&self) -> Result<T, Response> {
        let is_json = self
            .header("content-type")
            .and_then(|value| lyxvo_ai_mime::MediaType::parse(value).ok())
            .is_some_and(|media| {
                media.essence() == "application/json" || media.subtype().ends_with("+json")
            });
        if !is_json {
            return Err(json_error(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "expected an application/json body",
            ));
        }
        let text = self
            .text()
            .ok_or_else(|| json_error(StatusCode::BAD_REQUEST, "body is not UTF-8"))?;
        lyxvo_ai_json::decode(text)
            .map_err(|error| json_error(StatusCode::BAD_REQUEST, &error.to_string()))
    }

    fn cookie(&self, name: &str) -> Option<&str> {
        self.headers()
            .get_all("cookie")
            .filter_map(|value| value.to_str())
            .find_map(|header| lyxvo_ai_cookie::get(header, name))
    }

    fn wants_html(&self) -> bool {
        lyxvo_ai_accept::media_type(self.header("accept"), &["text/html", "application/json"])
            == Some("text/html")
    }
}
