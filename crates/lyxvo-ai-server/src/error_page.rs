// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The branded page sent for errors.

use lyxvo_ai_http::StatusCode;

use crate::response::Response;

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// A small HTML page for `status`, signed Lyxvo.ai and
/// PT LYXVO DIGITAL TEKNOLOGI.
pub(crate) fn error_page(status: StatusCode) -> Response {
    let reason = escape(status.canonical_reason().unwrap_or("Error"));
    let code = status.as_u16();
    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n\
         <meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"robots\" content=\"noindex\">\n\
         <title>{code} {reason} | Lyxvo.ai</title>\n\
         <style>body{{margin:0;min-height:100vh;display:flex;flex-direction:column;\
         align-items:center;justify-content:center;font-family:system-ui,sans-serif;\
         color:#1f2328;background:#f6f8fa}}h1{{font-size:4rem;margin:0}}\
         p{{margin:.5rem 0 2rem}}footer{{font-size:.8rem;color:#656d76}}</style>\n\
         </head>\n<body>\n<main>\n<h1>{code}</h1>\n<p>{reason}</p>\n</main>\n\
         <footer>Lyxvo.ai &middot; PT LYXVO DIGITAL TEKNOLOGI</footer>\n\
         </body>\n</html>\n"
    );
    Response::html(html).with_status(status)
}
