<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-multipart

`multipart/form-data` for [Lyxvo.ai](https://lyxvo.ai) file uploads, built
from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_multipart::{boundary, parse, Builder, Limits};

let form = Builder::new().text("caption", "Lyxvo.ai").file("photo", "a.png", "image/png", b"...");
let content_type = form.content_type();
let body = form.finish();

for part in parse(&body, boundary(&content_type).unwrap(), Limits::default()).unwrap() {
    if let Some(name) = part.safe_filename() {
        // save part.data under `name`
    }
}
```

- Parts borrow from the body: no copies of uploaded files
- Limits on part count, header size and part size
- Browser quirks: quoted file names, Windows paths, `%22` escapes
- `safe_filename` strips paths and dangerous characters
- A builder for tests and outgoing requests
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
