// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! HTML rendering.

use lyxvo_ai_slug::Slugs;

use crate::block::{Align, Block, Parser};
use crate::inline::{Inline, InlineParser, plain_text};

/// A heading found while rendering, for tables of contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// 1 to 6.
    pub level: u8,
    /// The heading as plain text.
    pub text: String,
    /// The `id` attribute, unique within the page (empty when ids are off).
    pub id: String,
}

/// The result of rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// The HTML.
    pub html: String,
    /// Every heading, in order.
    pub headings: Vec<Heading>,
}

/// Rendering options.
#[derive(Clone, Copy, Debug)]
pub struct Markdown {
    allow_html: bool,
    heading_ids: bool,
}

impl Default for Markdown {
    fn default() -> Self {
        Markdown::new()
    }
}

/// Renders markdown with the default options.
pub fn to_html(markdown: &str) -> String {
    Markdown::new().heading_ids(false).render(markdown).html
}

/// Splits front matter off a document. It must start on the first line with
/// `+++` (TOML) or `---` and end with the same line.
///
/// ```
/// let (front, body) = lyxvo_ai_markdown::front_matter("+++\ntitle = \"Hi\"\n+++\n# Body\n");
/// assert_eq!(front, Some("title = \"Hi\"\n"));
/// assert_eq!(body, "# Body\n");
/// ```
pub fn front_matter(text: &str) -> (Option<&str>, &str) {
    for fence in ["+++", "---"] {
        let Some(rest) = text.strip_prefix(fence) else {
            continue;
        };
        let Some(rest) = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
        else {
            continue;
        };
        let mut offset = 0;
        for line in rest.split_inclusive('\n') {
            if line.trim_end_matches(['\r', '\n']) == fence {
                return (Some(&rest[..offset]), &rest[offset + line.len()..]);
            }
            offset += line.len();
        }
    }
    (None, text)
}

fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

fn safe_url(url: &str) -> &str {
    let lower: String = url
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect::<String>()
        .to_ascii_lowercase();
    let image_data = [
        "data:image/png",
        "data:image/gif",
        "data:image/jpeg",
        "data:image/webp",
        "data:image/avif",
    ];
    if lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("file:")
    {
        return "#";
    }
    if lower.starts_with("data:") && !image_data.iter().any(|p| lower.starts_with(p)) {
        return "#";
    }
    url
}

struct Renderer {
    allow_html: bool,
    heading_ids: bool,
    slugs: Slugs,
    headings: Vec<Heading>,
    inline: InlineParser,
}

impl Markdown {
    /// Safe defaults: raw HTML escaped, heading ids on.
    pub fn new() -> Markdown {
        Markdown {
            allow_html: false,
            heading_ids: true,
        }
    }

    /// Passes raw HTML through unchanged and allows any link URL. Only use
    /// this for trusted content.
    pub fn allow_html(mut self, allow: bool) -> Markdown {
        self.allow_html = allow;
        self
    }

    /// Adds `id` attributes to headings, made from their text.
    pub fn heading_ids(mut self, on: bool) -> Markdown {
        self.heading_ids = on;
        self
    }

    /// Renders a document.
    pub fn render(&self, markdown: &str) -> Page {
        let parser = Parser {
            allow_html: self.allow_html,
            refs: Default::default(),
        };
        let blocks = parser.parse(markdown);
        let mut renderer = Renderer {
            allow_html: self.allow_html,
            heading_ids: self.heading_ids,
            slugs: Slugs::new(),
            headings: Vec::new(),
            inline: InlineParser {
                allow_html: self.allow_html,
                refs: parser.refs.into_inner(),
            },
        };
        let mut html = String::with_capacity(markdown.len() * 3 / 2);
        renderer.blocks(&mut html, &blocks, false);
        Page {
            html,
            headings: renderer.headings,
        }
    }
}

impl Renderer {
    fn url(&self, url: &str) -> String {
        let mut out = String::new();
        escape(&mut out, if self.allow_html { url } else { safe_url(url) });
        out
    }

    fn blocks(&mut self, out: &mut String, blocks: &[Block], tight: bool) {
        for block in blocks {
            self.block(out, block, tight);
        }
    }

    fn block(&mut self, out: &mut String, block: &Block, tight: bool) {
        match block {
            Block::Heading { level, text } => {
                let inlines = self.inline.parse(text);
                let mut plain = String::new();
                plain_text(&inlines, &mut plain);
                let id = if self.heading_ids {
                    self.slugs.unique(&plain)
                } else {
                    String::new()
                };
                if id.is_empty() {
                    out.push_str(&format!("<h{level}>"));
                } else {
                    out.push_str(&format!("<h{level} id=\"{id}\">"));
                }
                self.inlines(out, &inlines);
                out.push_str(&format!("</h{level}>\n"));
                self.headings.push(Heading {
                    level: *level,
                    text: plain,
                    id,
                });
            }
            Block::Paragraph(text) => {
                let inlines = self.inline.parse(text);
                if tight {
                    self.inlines(out, &inlines);
                } else {
                    out.push_str("<p>");
                    self.inlines(out, &inlines);
                    out.push_str("</p>\n");
                }
            }
            Block::Code { lang, text } => {
                out.push_str("<pre><code");
                if let Some(lang) = lang {
                    out.push_str(" class=\"language-");
                    escape(out, lang);
                    out.push('"');
                }
                out.push('>');
                escape(out, text);
                out.push_str("</code></pre>\n");
            }
            Block::Quote(children) => {
                out.push_str("<blockquote>\n");
                self.blocks(out, children, false);
                out.push_str("</blockquote>\n");
            }
            Block::Rule => out.push_str("<hr />\n"),
            Block::Html(html) => out.push_str(html),
            Block::List {
                start,
                tight,
                items,
            } => {
                match start {
                    None => out.push_str("<ul>\n"),
                    Some(1) => out.push_str("<ol>\n"),
                    Some(n) => out.push_str(&format!("<ol start=\"{n}\">\n")),
                }
                for item in items {
                    out.push_str("<li>");
                    if let Some(done) = item.task {
                        out.push_str(if done {
                            "<input type=\"checkbox\" checked=\"\" disabled=\"\" /> "
                        } else {
                            "<input type=\"checkbox\" disabled=\"\" /> "
                        });
                    }
                    let mut first = true;
                    for child in &item.blocks {
                        let inline_para = *tight && matches!(child, Block::Paragraph(_));
                        if (!inline_para && first) || (!first && !out.ends_with('\n')) {
                            out.push('\n');
                        }
                        self.block(out, child, *tight);
                        first = false;
                    }
                    out.push_str("</li>\n");
                }
                out.push_str(if start.is_none() {
                    "</ul>\n"
                } else {
                    "</ol>\n"
                });
            }
            Block::Table {
                aligns,
                header,
                rows,
            } => {
                out.push_str("<table>\n<thead>\n<tr>\n");
                for (cell, align) in header.iter().zip(aligns) {
                    self.cell(out, "th", cell, *align);
                }
                out.push_str("</tr>\n</thead>\n");
                if !rows.is_empty() {
                    out.push_str("<tbody>\n");
                    for row in rows {
                        out.push_str("<tr>\n");
                        for (cell, align) in row.iter().zip(aligns) {
                            self.cell(out, "td", cell, *align);
                        }
                        out.push_str("</tr>\n");
                    }
                    out.push_str("</tbody>\n");
                }
                out.push_str("</table>\n");
            }
        }
    }

    fn cell(&mut self, out: &mut String, tag: &str, text: &str, align: Align) {
        let align = match align {
            Align::None => "",
            Align::Left => " style=\"text-align: left\"",
            Align::Center => " style=\"text-align: center\"",
            Align::Right => " style=\"text-align: right\"",
        };
        out.push_str(&format!("<{tag}{align}>"));
        let inlines = self.inline.parse(text);
        self.inlines(out, &inlines);
        out.push_str(&format!("</{tag}>\n"));
    }

    fn inlines(&self, out: &mut String, items: &[Inline]) {
        for item in items {
            match item {
                Inline::Text(t) => escape(out, t),
                Inline::Code(c) => {
                    out.push_str("<code>");
                    escape(out, c);
                    out.push_str("</code>");
                }
                Inline::Html(h) => {
                    if self.allow_html {
                        out.push_str(h);
                    } else {
                        escape(out, h);
                    }
                }
                Inline::Emph(c) => self.wrap(out, "em", c),
                Inline::Strong(c) => self.wrap(out, "strong", c),
                Inline::Strike(c) => self.wrap(out, "del", c),
                Inline::Link {
                    dest,
                    title,
                    children,
                } => {
                    out.push_str("<a href=\"");
                    out.push_str(&self.url(dest));
                    out.push('"');
                    if let Some(title) = title {
                        out.push_str(" title=\"");
                        escape(out, title);
                        out.push('"');
                    }
                    out.push('>');
                    self.inlines(out, children);
                    out.push_str("</a>");
                }
                Inline::Image { dest, title, alt } => {
                    let mut text = String::new();
                    plain_text(alt, &mut text);
                    out.push_str("<img src=\"");
                    out.push_str(&self.url(dest));
                    out.push_str("\" alt=\"");
                    escape(out, &text);
                    out.push('"');
                    if let Some(title) = title {
                        out.push_str(" title=\"");
                        escape(out, title);
                        out.push('"');
                    }
                    out.push_str(" />");
                }
                Inline::SoftBreak => out.push('\n'),
                Inline::HardBreak => out.push_str("<br />\n"),
            }
        }
    }

    fn wrap(&self, out: &mut String, tag: &str, children: &[Inline]) {
        out.push_str(&format!("<{tag}>"));
        self.inlines(out, children);
        out.push_str(&format!("</{tag}>"));
    }
}
