<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-toml

A TOML 1.0 parser for [Lyxvo.ai](https://lyxvo.ai) configuration files such as
`lyxvo.ai.toml`, built from scratch on the Rust standard library by
PT LYXVO DIGITAL TEKNOLOGI.

```rust
let config = lyxvo_ai_toml::parse(r#"
[server]
port = 3000
hosts = ["lyxvo.ai", "www.lyxvo.ai"]
"#).unwrap();

assert_eq!(config.get_path("server.port").and_then(|v| v.as_integer()), Some(3000));
assert_eq!(config.get_path("server.hosts.1").and_then(|v| v.as_str()), Some("www.lyxvo.ai"));
```

- Every TOML 1.0 value type: strings (all four kinds), integers (decimal,
  hex, octal, binary), floats, booleans, the four date-time forms, arrays
  and tables
- Table rules: no duplicate keys, no table defined twice, dotted keys,
  inline tables and arrays of tables
- Errors with line and column; key order kept
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
