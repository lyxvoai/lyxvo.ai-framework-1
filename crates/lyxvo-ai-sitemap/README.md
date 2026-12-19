<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-sitemap

XML sitemaps for [Lyxvo.ai](https://lyxvo.ai) sites, built from scratch on the
Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_sitemap::{ChangeFreq, Entry, Sitemap};

let mut sitemap = Sitemap::new();
sitemap.add(Entry::new("https://lyxvo.ai/").priority(1.0).change_freq(ChangeFreq::Daily));
sitemap.add(Entry::new("https://lyxvo.ai/docs").alternate("id", "https://lyxvo.ai/id/docs"));
let xml = sitemap.render();
```

- `lastmod`, `changefreq`, `priority` and `hreflang` alternates
- Splitting into files of up to 50,000 URLs, with a sitemap index
- Escaped output and checks for absolute URLs and W3C dates
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
