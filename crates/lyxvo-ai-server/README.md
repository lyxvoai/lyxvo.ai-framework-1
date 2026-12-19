<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-server

Routing, middleware, shared state and a hardened HTTP/1.1 server for
[Lyxvo.ai](https://lyxvo.ai), built from scratch by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_server::{App, Next, Request, Response};

async fn post(req: Request) -> String {
    format!("Post: {}", req.param("slug").unwrap_or_default())
}

async fn timing(req: Request, next: Next) -> Response {
    next.run(req).await.header("x-served-by", "Lyxvo.ai")
}

let app = App::new()
    .get("/", |_req: Request| async { Response::html("<h1>Lyxvo.ai</h1>") })
    .get("/blog/@slug", post)
    .get("/files/@@path", |req: Request| async move {
        req.param("path").unwrap_or_default().to_owned()
    })
    .around(timing);

// app.listen("127.0.0.1:8080")?;
```

- **Route tree:** `/exact`, `/@capture`, `/@@tail`; the most specific route wins,
  and conflicts panic when the app is built
- **Middleware:** plain `async fn(Request, Next)`, run in the order added
- **State:** `App::with(value)`, read with `req.state::<T>()`
- **Tester:** `app.tester().get("/").send()` with no network port
- **Server:** timeouts for slow clients, body size limit, `100 Continue`,
  keep-alive and pipelining, connection limit with `503`, panics become `500`,
  graceful shutdown, trusted Nginx `X-Forwarded-*` headers, branded error
  pages, `HEAD` handled by `GET`, one canonical address per page (trailing
  slash redirects)
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
