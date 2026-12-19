<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-runtime

The async runtime of [Lyxvo.ai](https://lyxvo.ai), built from scratch on the
Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

- Multi-threaded task executor: `Runtime`, `spawn`, `JoinHandle` with `abort`
- Blocking pool for file access and CPU-heavy work: `spawn_blocking`
- Timers: `sleep`, `sleep_until`, `timeout`
- `block_on` to drive a future on the current thread
- Panics inside tasks are caught and returned as `JoinError`
- No `unsafe` code, no third-party crates

```rust
use std::time::Duration;
use lyxvo_ai_runtime::{Runtime, sleep, spawn};

let runtime = Runtime::new().unwrap();
runtime.block_on(async {
    let task = spawn(async {
        sleep(Duration::from_millis(10)).await;
        "done"
    });
    assert_eq!(task.await.unwrap(), "done");
});
```

Most applications use this crate through the main `lyxvo-ai` crate.

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
