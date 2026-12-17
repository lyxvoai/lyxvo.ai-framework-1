// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The thread pool for blocking jobs.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use crate::context;
use crate::runtime::{Handle, Shared};
use crate::sync::lock;

pub(crate) type Job = Box<dyn FnOnce() + Send + 'static>;

/// Grows on demand up to `max` threads; idle threads exit after
/// `keep_alive`.
pub(crate) struct BlockingPool {
    inner: Mutex<Inner>,
    available: Condvar,
    max: usize,
    keep_alive: Duration,
    name: String,
}

struct Inner {
    jobs: VecDeque<Job>,
    idle: usize,
    total: usize,
    spawned: usize,
    shutdown: bool,
}

impl BlockingPool {
    pub(crate) fn new(max: usize, keep_alive: Duration, name: String) -> Self {
        BlockingPool {
            inner: Mutex::new(Inner {
                jobs: VecDeque::new(),
                idle: 0,
                total: 0,
                spawned: 0,
                shutdown: false,
            }),
            available: Condvar::new(),
            max,
            keep_alive,
            name,
        }
    }

    /// Queues a job, starting a new thread if no idle one can take it.
    /// Returns `false` once the runtime has shut down.
    pub(crate) fn submit(shared: &Arc<Shared>, job: Job) -> bool {
        let pool = &shared.blocking;
        let mut inner = lock(&pool.inner);
        if inner.shutdown {
            return false;
        }
        inner.jobs.push_back(job);

        if inner.idle >= inner.jobs.len() {
            drop(inner);
            pool.available.notify_one();
            return true;
        }

        if inner.total < pool.max {
            let id = inner.spawned;
            let thread_shared = shared.clone();
            let spawned = thread::Builder::new()
                .name(format!("{}-{id}", pool.name))
                .spawn(move || Self::worker_loop(thread_shared));
            if spawned.is_ok() {
                inner.total += 1;
                inner.spawned += 1;
            }
        }
        true
    }

    fn worker_loop(shared: Arc<Shared>) {
        let _enter = context::enter(Handle {
            shared: shared.clone(),
        });
        let pool = &shared.blocking;
        let mut inner = lock(&pool.inner);
        loop {
            if let Some(job) = inner.jobs.pop_front() {
                drop(inner);
                job();
                inner = lock(&pool.inner);
                continue;
            }
            if inner.shutdown {
                break;
            }
            inner.idle += 1;
            let (guard, wait) = pool
                .available
                .wait_timeout(inner, pool.keep_alive)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            inner = guard;
            inner.idle -= 1;
            if wait.timed_out() && inner.jobs.is_empty() {
                break;
            }
        }
        inner.total -= 1;
    }

    /// Stops accepting jobs. Threads finish the queued jobs, then exit.
    pub(crate) fn shutdown(&self) {
        lock(&self.inner).shutdown = true;
        self.available.notify_all();
    }
}
