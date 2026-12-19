<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-log

Structured logging for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the
Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_log::{Level, Logger};

const LOG: Logger = Logger::new("shop");

lyxvo_ai_log::init();
LOG.info("server started");
LOG.event(Level::Info, "order paid", &[("order", &1042), ("total", &"99.50")]);
```

```text
2026-12-17T16:30:00.123Z INFO  shop: server started
2026-12-17T16:30:00.124Z INFO  shop: order paid order=1042 total=99.50
```

- Levels with per-target filters: `LYXVO_AI_LOG=warn,shop=debug,shop::db=off`
- Text lines for terminals or JSON lines (`LYXVO_AI_LOG_FORMAT=json`) for collectors
- Structured fields, RFC 3339 UTC timestamps, any `Write` as output
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
