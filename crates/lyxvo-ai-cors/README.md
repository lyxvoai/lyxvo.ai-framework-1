<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-cors

Cross-origin resource sharing (CORS) for [Lyxvo.ai](https://lyxvo.ai), built
from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_cors::Cors;

let cors = Cors::new()
    .allow_origin("https://lyxvo.ai")
    .allow_origin("https://*.lyxvo.ai")
    .allow_methods(["PUT", "DELETE"])
    .allow_headers(["content-type"])
    .allow_credentials(true)
    .max_age(600);

let headers = cors.response_headers(Some("https://app.lyxvo.ai"));
```

- Exact origins and `https://*.domain` subdomain patterns
- Preflight answers with clear refusal reasons for logs
- Correct `Vary` headers, so caches never mix answers
- Credentials echo the origin instead of `*`, as browsers require
- Private network access preflights
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
