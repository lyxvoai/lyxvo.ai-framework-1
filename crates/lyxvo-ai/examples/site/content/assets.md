+++
title = "Serving assets"
description = "How the example serves CSS with ETags and ranges."
date = 2026-12-18
tags = ["guide"]
+++

Files under `public/` are served with ETags, Last-Modified, byte ranges and
long-lived caching for fingerprinted names such as `app.3f9a1c2b.js`.
