<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-uuid

UUIDs (RFC 9562) for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the
Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_uuid::Uuid;

let order_id = Uuid::new_v7();     // time-ordered, ideal for database keys
let token_id = Uuid::new_v4();     // fully random
let parsed: Uuid = "67e55044-10b1-426f-9247-bb680e5fe0c8".parse().unwrap();
assert_eq!(parsed.version(), 4);
```

- Version 4 from OS randomness and version 7 with a per-millisecond counter,
  strictly increasing within a process
- Parsing of hyphenated, simple, braced and URN forms
- Tested with the RFC 9562 examples
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
