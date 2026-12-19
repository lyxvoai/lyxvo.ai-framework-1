<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-robots

`robots.txt` for [Lyxvo.ai](https://lyxvo.ai) sites, built from scratch on
the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI. Tell search engines
what to crawl and where the sitemap is, and check rules exactly as
RFC 9309 crawlers do.

```rust
use lyxvo_ai_robots::{Robots, RobotsTxt};

let file = RobotsTxt::new()
    .group(["*"], |g| g.allow("/").disallow("/admin/").disallow("/*?session="))
    .sitemap("https://lyxvo.ai/sitemap.xml")
    .render();

let robots = Robots::parse(&file);
assert!(!robots.is_allowed("AnyBot/1.0", "/admin/"));
```

- Builder with presets for public and staging sites
- RFC 9309 matching: product tokens, merged groups, longest match, `Allow` on ties
- `*` and `$` patterns with linear-time matching
- Percent-encoding normalization and a 512 KiB read limit
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
