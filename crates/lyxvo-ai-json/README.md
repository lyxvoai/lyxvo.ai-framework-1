<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-json

Strict JSON (RFC 8259) for [Lyxvo.ai](https://lyxvo.ai), built from scratch on
the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_json::{parse, to_string_script_safe, Map, Value};

let value = parse(r#"{"name": "Lyxvo.ai", "tags": ["rust", "web"]}"#).unwrap();
assert_eq!(value.pointer("/tags/0").and_then(Value::as_str), Some("rust"));

let state = Value::from(Map::new().with("title", "</script>"));
assert_eq!(to_string_script_safe(&state), r#"{"title":"\u003c/script\u003e"}"#);
```

- Strict parser with line and column in every error and a nesting limit
- Objects keep key order; integers stay exact as `i64` or `u64`
- Compact, pretty and script-safe output (safe inside an HTML `<script>`)
- JSON Pointer lookups (RFC 6901)
- `ToJson` and `FromJson` traits for your own types
- Tested with random round trips and mutated input
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
