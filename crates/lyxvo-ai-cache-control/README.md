<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-cache-control

The `Cache-Control` header for [Lyxvo.ai](https://lyxvo.ai), built from
scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.
Good caching makes pages fast, and fast pages rank better.

```rust
use lyxvo_ai_cache_control::CacheControl;

let assets = CacheControl::immutable();          // public, max-age=31536000, immutable
let account = CacheControl::private_data();      // no-store
let page = CacheControl::new().public().s_maxage(60).stale_while_revalidate(300);

let parsed = CacheControl::parse("public, max-age=600").unwrap();
assert_eq!(parsed.shared_lifetime(), Some(600));
```

- Presets for assets, pages and private data
- All standard directives plus `immutable`, `stale-while-revalidate` and `stale-if-error`
- Strict parser with quoted values; correct quoting on output
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
