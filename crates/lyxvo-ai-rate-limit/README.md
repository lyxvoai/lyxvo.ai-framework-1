<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-rate-limit

Keyed rate limiting for [Lyxvo.ai](https://lyxvo.ai), built from scratch on
the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI. Protects login
forms and APIs from abuse.

```rust
use lyxvo_ai_rate_limit::{Quota, RateLimiter};

let logins: RateLimiter = RateLimiter::new(Quota::per_minute(5));
let decision = logins.check("203.0.113.7");
if !decision.is_allowed() {
    let headers = decision.headers(logins.quota()); // 429 with Retry-After
}
```

- GCRA: one timestamp per key, exact limits, smooth refill
- Quotas per second, minute or hour, with an optional burst cap
- `RateLimit-*` and `Retry-After` response headers
- Thread-safe and sharded; memory bounded by a key cap
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
