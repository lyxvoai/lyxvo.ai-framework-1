<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-etag

Entity tags and conditional requests for [Lyxvo.ai](https://lyxvo.ai), built
from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.
Unchanged pages cost one small `304` instead of a full download.

```rust
use lyxvo_ai_etag::{Conditions, ETag, Outcome};

let etag = ETag::from_content(b"<h1>Lyxvo.ai</h1>");
let request = Conditions { if_none_match: Some("\"old\""), ..Conditions::default() };
match request.evaluate("GET", Some(&etag), None) {
    Outcome::NotModified => { /* 304 */ }
    Outcome::PreconditionFailed => { /* 412 */ }
    Outcome::Proceed => { /* 200 with ETag header */ }
}
```

- Strong and weak tags, content-hash tags and cheap file-metadata tags
- `If-Match`, `If-None-Match`, `If-Modified-Since` and `If-Unmodified-Since`
  evaluated in the order RFC 9110 sets
- `If-Range` checks for resumable downloads
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
