// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai markdown.

use lyxvo_ai_markdown::*;

fn html(md: &str) -> String {
    to_html(md)
}

fn trusted(md: &str) -> String {
    Markdown::new()
        .allow_html(true)
        .heading_ids(false)
        .render(md)
        .html
}

#[test]
fn blocks() {
    assert_eq!(
        html("# One\n## Two ##\nThree\n===\n"),
        "<h1>One</h1>\n<h2>Two</h2>\n<h1>Three</h1>\n"
    );
    assert_eq!(html("a\nb\n\nc"), "<p>a\nb</p>\n<p>c</p>\n");
    assert_eq!(html("***\n- - -"), "<hr />\n<hr />\n");
    assert_eq!(
        html("> quote\ncontinued"),
        "<blockquote>\n<p>quote\ncontinued</p>\n</blockquote>\n"
    );
    assert_eq!(
        html("```rust\nfn main() {}\n```"),
        "<pre><code class=\"language-rust\">fn main() {}\n</code></pre>\n"
    );
    assert_eq!(
        html("    indented\n    code"),
        "<pre><code>indented\ncode\n</code></pre>\n"
    );
}

#[test]
fn lists() {
    assert_eq!(html("- a\n- b"), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n");
    assert_eq!(
        html("- a\n\n- b"),
        "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n"
    );
    assert_eq!(
        html("3. x\n4. y"),
        "<ol start=\"3\">\n<li>x</li>\n<li>y</li>\n</ol>\n"
    );
    assert_eq!(
        html("- a\n  - b"),
        "<ul>\n<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n</ul>\n"
    );
    assert_eq!(
        html("- [x] done\n- [ ] todo"),
        "<ul>\n<li><input type=\"checkbox\" checked=\"\" disabled=\"\" /> done</li>\n<li><input type=\"checkbox\" disabled=\"\" /> todo</li>\n</ul>\n"
    );
}

#[test]
fn inlines() {
    assert_eq!(
        html("*em* **strong** ~~del~~ `code`"),
        "<p><em>em</em> <strong>strong</strong> <del>del</del> <code>code</code></p>\n"
    );
    assert_eq!(
        html("***both***"),
        "<p><em><strong>both</strong></em></p>\n"
    );
    assert_eq!(html("snake_case_word"), "<p>snake_case_word</p>\n");
    assert_eq!(html("a  \nb\\\nc"), "<p>a<br />\nb<br />\nc</p>\n");
    assert_eq!(html("\\*not em\\*"), "<p>*not em*</p>\n");
    assert_eq!(html("&copy; &#169; &#xA9; &amp;"), "<p>© © © &amp;</p>\n");
}

#[test]
fn links_and_images() {
    assert_eq!(
        html("[Lyxvo.ai](https://lyxvo.ai \"Home\")"),
        "<p><a href=\"https://lyxvo.ai\" title=\"Home\">Lyxvo.ai</a></p>\n"
    );
    assert_eq!(
        html("![logo](/logo.png)"),
        "<p><img src=\"/logo.png\" alt=\"logo\" /></p>\n"
    );
    assert_eq!(
        html("<https://lyxvo.ai>"),
        "<p><a href=\"https://lyxvo.ai\">https://lyxvo.ai</a></p>\n"
    );
    assert_eq!(
        html("<halo@lyxvo.ai>"),
        "<p><a href=\"mailto:halo@lyxvo.ai\">halo@lyxvo.ai</a></p>\n"
    );
    assert_eq!(
        html("[docs][d] and [d]\n\n[d]: /docs \"Docs\""),
        "<p><a href=\"/docs\" title=\"Docs\">docs</a> and <a href=\"/docs\" title=\"Docs\">d</a></p>\n"
    );
    assert_eq!(html("[a b](/my path)"), "<p>[a b](/my path)</p>\n");
    assert_eq!(
        html("[x](</my path>)"),
        "<p><a href=\"/my%20path\">x</a></p>\n"
    );
}

#[test]
fn tables() {
    assert_eq!(
        html("| Name | Price |\n|:-----|------:|\n| Tea | 5 |\n| Coffee \\| milk |"),
        "<table>\n<thead>\n<tr>\n<th style=\"text-align: left\">Name</th>\n<th style=\"text-align: right\">Price</th>\n</tr>\n</thead>\n\
         <tbody>\n<tr>\n<td style=\"text-align: left\">Tea</td>\n<td style=\"text-align: right\">5</td>\n</tr>\n\
         <tr>\n<td style=\"text-align: left\">Coffee | milk</td>\n<td style=\"text-align: right\"></td>\n</tr>\n</tbody>\n</table>\n"
    );
}

#[test]
fn safe_by_default() {
    assert_eq!(
        html("<script>alert(1)</script>"),
        "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n"
    );
    assert_eq!(
        html("a <b onclick=\"x\">b</b>"),
        "<p>a &lt;b onclick=&quot;x&quot;&gt;b&lt;/b&gt;</p>\n"
    );
    assert_eq!(
        html("[x](javascript:alert(1))"),
        "<p><a href=\"#\">x</a></p>\n"
    );
    assert_eq!(
        html("[x](JaVaScRiPt:alert(1))"),
        "<p><a href=\"#\">x</a></p>\n"
    );
    assert_eq!(
        html("<vbscript:msgbox>"),
        "<p><a href=\"#\">vbscript:msgbox</a></p>\n"
    );
    assert_eq!(
        html("![x](data:text/html;base64,AAAA)"),
        "<p><img src=\"#\" alt=\"x\" /></p>\n"
    );
    assert_eq!(
        html("![x](data:image/png;base64,AAAA)"),
        "<p><img src=\"data:image/png;base64,AAAA\" alt=\"x\" /></p>\n"
    );
    assert_eq!(
        html("[x](\"onmouseover=\"alert(1))"),
        "<p><a href=\"%22onmouseover=%22alert(1)\">x</a></p>\n"
    );
}

#[test]
fn trusted_html() {
    assert_eq!(
        trusted("<div class=\"note\">\n*hi*\n</div>"),
        "<div class=\"note\">\n*hi*\n</div>\n"
    );
    assert_eq!(
        trusted("a <kbd>Ctrl</kbd> b"),
        "<p>a <kbd>Ctrl</kbd> b</p>\n"
    );
}

#[test]
fn heading_ids_and_outline() {
    let page = Markdown::new().render("# Intro\n## Setup & Install\n## Intro\n### `code` *here*");
    assert_eq!(
        page.html,
        "<h1 id=\"intro\">Intro</h1>\n<h2 id=\"setup-and-install\">Setup &amp; Install</h2>\n<h2 id=\"intro-2\">Intro</h2>\n<h3 id=\"code-here\"><code>code</code> <em>here</em></h3>\n"
    );
    let outline: Vec<_> = page
        .headings
        .iter()
        .map(|h| (h.level, h.text.as_str(), h.id.as_str()))
        .collect();
    assert_eq!(
        outline,
        [
            (1, "Intro", "intro"),
            (2, "Setup & Install", "setup-and-install"),
            (2, "Intro", "intro-2"),
            (3, "code here", "code-here")
        ]
    );
}

#[test]
fn front_matter_split() {
    assert_eq!(
        front_matter("---\ntitle: x\n---\nbody"),
        (Some("title: x\n"), "body")
    );
    assert_eq!(
        front_matter("+++\r\na = 1\r\n+++\r\nbody"),
        (Some("a = 1\r\n"), "body")
    );
    assert_eq!(front_matter("no front matter"), (None, "no front matter"));
    assert_eq!(front_matter("---\nunclosed"), (None, "---\nunclosed"));
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as usize
    }
}

#[test]
fn never_panics_on_mutated_input() {
    let seed = "# T *e* **s** _t_\n\n> q `c` [l](/u \"t\") ![i](/p)\n\n- a\n  1. b\n\n| x | y |\n|---|:-:|\n| 1 | 2 |\n\n```r\ncode\n```\n<div>\n[r]: /x\n&amp; é 🚀\t\\";
    let pieces = [
        "*", "_", "~", "`", "[", "]", "(", ")", "<", ">", "!", "\\", "\n", " ", "\t", "#", "-",
        "|", ":", "\"", "'", "&", "é", "🚀", "1.", ">",
    ];
    let mut rng = Rng(0x4c79_7876_6f2e_6169);
    let safe = Markdown::new();
    let trusted = Markdown::new().allow_html(true);
    for _ in 0..4000 {
        let mut text: Vec<&str> = seed.split_inclusive(|_: char| true).collect();
        for _ in 0..=rng.next() % 8 {
            let at = rng.next() % (text.len() + 1);
            if rng.next() % 3 == 0 && at < text.len() {
                text.remove(at);
            } else {
                text.insert(at, pieces[rng.next() % pieces.len()]);
            }
        }
        let doc: String = text.concat();
        let out = safe.render(&doc).html;
        assert!(!out.contains("<script") && !out.contains("<div"), "{doc:?}");
        let _ = trusted.render(&doc);
    }
}

#[test]
fn hostile_input_stays_fast() {
    let start = std::time::Instant::now();
    for doc in [
        "[".repeat(50_000),
        "*a".repeat(20_000),
        "[a](".repeat(10_000),
        "> ".repeat(10_000) + "a",
        "- ".repeat(10_000) + "a",
        format!("{}a{}", "*".repeat(20_000), "*".repeat(20_000)),
    ] {
        let _ = to_html(&doc);
    }
    assert!(start.elapsed().as_secs() < 20, "took {:?}", start.elapsed());
}
