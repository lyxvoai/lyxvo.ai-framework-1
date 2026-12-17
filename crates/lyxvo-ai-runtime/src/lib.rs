// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai runtime
//!
//! The async runtime of Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library only.
//!
//! It provides:
//!
//! - a multi-threaded task executor ([`Runtime`], [`spawn`]),
//! - a pool for blocking work ([`spawn_blocking`]),
//! - timers ([`sleep`], [`timeout`]),
//! - [`block_on`] to drive a future on the current thread.
//!
//! ```
//! use lyxvo_ai_runtime::Runtime;
//!
//! let runtime = Runtime::new().unwrap();
//! let answer = runtime.block_on(async {
//!     let task = lyxvo_ai_runtime::spawn(async { 40 + 2 });
//!     task.await.unwrap()
//! });
//! assert_eq!(answer, 42);
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod blocking;
mod context;
mod park;
mod runtime;
mod sync;
mod task;
mod time;
mod yield_now;

pub use park::block_on;
pub use runtime::{Builder, Handle, Runtime};
pub use task::{JoinError, JoinHandle};
pub use time::{Elapsed, Sleep, Timeout, sleep, sleep_until, timeout};
pub use yield_now::{YieldNow, yield_now};

use std::future::Future;

/// Spawns a future onto the Lyxvo.ai runtime of the current thread.
///
/// # Panics
///
/// Panics when called outside a Lyxvo.ai runtime, that is outside
/// [`Runtime::block_on`], a spawned task or a blocking job.
pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    Handle::current().spawn(future)
}

/// Runs a blocking closure on the blocking pool of the current runtime.
///
/// # Panics
///
/// Panics when called outside a Lyxvo.ai runtime.
pub fn spawn_blocking<F, R>(f: F) -> JoinHandle<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    Handle::current().spawn_blocking(f)
}
