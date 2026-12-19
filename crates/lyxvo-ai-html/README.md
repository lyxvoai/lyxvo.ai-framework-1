<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-html

HTML escaping for [Lyxvo.ai](https://lyxvo.ai) server-rendered pages, built
from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_html::{escape_attr, escape_text, unescape, Escape};

assert_eq!(escape_text("<b>Lyxvo.ai</b>"), "&lt;b&gt;Lyxvo.ai&lt;/b&gt;");
assert_eq!(escape_attr(r#"say "hi""#), "say &quot;hi&quot;");
assert_eq!(format!("<p>{}</p>", Escape("1 < 2")), "<p>1 &lt; 2</p>");
assert_eq!(unescape("&copy; &#x2014;"), "© —");
```

- Text and attribute escaping, borrowed when nothing needs escaping
- `Escape` wrapper for `format!` and `write!`
- Decoding of named, decimal and hexadecimal character references
- Void element and name validation helpers
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
