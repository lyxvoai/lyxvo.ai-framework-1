<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-httpdate

HTTP date formatting and parsing for [Lyxvo.ai](https://lyxvo.ai), built
from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use std::time::{Duration, UNIX_EPOCH};

let time = UNIX_EPOCH + Duration::from_secs(784_111_777);
assert_eq!(lyxvo_ai_httpdate::format(time), "Sun, 06 Nov 1994 08:49:37 GMT");
assert_eq!(lyxvo_ai_httpdate::parse("Sun Nov  6 08:49:37 1994"), Ok(time));
```

- IMF-fixdate output for `Date`, `Last-Modified` and `Expires`
- Parses IMF-fixdate, RFC 850 and asctime, as RFC 9110 requires
- Strict: weekdays must match, impossible dates are rejected
- `Retry-After` in seconds or as a date
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
