<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-markdown

Markdown to HTML for [Lyxvo.ai](https://lyxvo.ai) content sites, built from
scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_markdown::{front_matter, Markdown};

let source = "+++\ntitle = \"Hello\"\n+++\n# Hello\n\nWelcome to **Lyxvo.ai**.";
let (meta, body) = front_matter(source);
let page = Markdown::new().render(body);
assert_eq!(page.html, "<h1 id=\"hello\">Hello</h1>\n<p>Welcome to <strong>Lyxvo.ai</strong>.</p>\n");
assert_eq!(page.headings[0].id, "hello"); // for a table of contents
```

- CommonMark 0.31.2 rules: 642 of the 652 spec examples render exactly as specified
- Tables, task lists and `~~strikethrough~~`
- Heading anchors and an outline for tables of contents
- Safe by default: raw HTML escaped, `javascript:` and similar URLs neutralized
- Front matter (`+++` or `---`) splitting
- Bounded nesting and scanning, so hostile input renders in linear time
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
