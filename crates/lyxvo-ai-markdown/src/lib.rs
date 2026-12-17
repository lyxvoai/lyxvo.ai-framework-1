// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai markdown
//!
//! Markdown to HTML for Lyxvo.ai content sites, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! let page = lyxvo_ai_markdown::Markdown::new().render("# Hello\n\nWelcome to **Lyxvo.ai**.");
//! assert_eq!(page.html, "<h1 id=\"hello\">Hello</h1>\n<p>Welcome to <strong>Lyxvo.ai</strong>.</p>\n");
//! assert_eq!(page.headings[0].id, "hello");
//!
//! assert_eq!(lyxvo_ai_markdown::to_html("*hi*"), "<p><em>hi</em></p>\n");
//! ```
//!
//! ## Syntax
//!
//! Headings (`#` and underlined), paragraphs, emphasis, strong, `~~strike~~`,
//! code spans, fenced and indented code blocks, block quotes, nested ordered
//! and bullet lists, task list items (`- [x]`), inline and reference links,
//! images, autolinks, character references, raw HTML (when allowed), hard
//! line breaks, thematic breaks and tables. The rules follow CommonMark
//! 0.31.2: with raw HTML allowed and heading ids off, 642 of its 652 spec
//! examples render exactly as specified. The rest involve rare named
//! entities and tab stops inside container markers.
//!
//! Nesting depth and scanning distances are bounded, so rendering time
//! grows linearly even for hostile input.
//!
//! ## Safety
//!
//! By default raw HTML is escaped and links or images with `javascript:`,
//! `vbscript:` or non-image `data:` URLs are neutralized, so user-written
//! content cannot inject scripts. [`Markdown::allow_html`] turns raw HTML on
//! for trusted content.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod block;
mod html;
mod inline;
mod render;

pub use render::{Heading, Markdown, Page, front_matter, to_html};
