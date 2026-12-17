// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The multi-threaded executor.

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::io;
use std::num::NonZeroUsize;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use crate::blocking::BlockingPool;
use crate::context;
use crate::park;
use crate::sync::lock;
use crate::task::{Harness, JoinError, JoinHandle, JoinState, Task, panic_message};

/// State shared by the workers, the handles and the tasks of a runtime.
pub(crate) struct Shared {
    queue: Mutex<Queue>,
    available: Condvar,
    pub(crate) blocking: BlockingPool,
}

struct Queue {
    tasks: VecDeque<Arc<Task>>,
    shutdown: bool,
}

impl Shared {
    /// Adds a task to the run queue. Returns `false` once the runtime has
    /// shut down, in which case the task is dropped.
    pub(crate) fn push(&self, task: Arc<Task>) -> bool {
        let mut queue = lock(&self.queue);
        if queue.shutdown {
            return false;
        }
        queue.tasks.push_back(task);
        drop(queue);
        self.available.notify_one();
        true
    }

    fn worker_loop(self: Arc<Self>) {
        let _enter = context::enter(Handle {
            shared: self.clone(),
        });
        loop {
            let task = {
                let mut queue = lock(&self.queue);
                loop {
                    if queue.shutdown {
                        return;
                    }
                    if let Some(task) = queue.tasks.pop_front() {
                        break task;
                    }
                    queue = self
                        .available
                        .wait(queue)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
            };
            task.run();
        }
    }

    fn shutdown(&self) {
        let remaining = {
            let mut queue = lock(&self.queue);
            queue.shutdown = true;
            std::mem::take(&mut queue.tasks)
        };
        self.available.notify_all();
        // Dropped outside the lock: dropping a future may wake other tasks.
        drop(remaining);
        self.blocking.shutdown();
    }
}

/// Configures and builds a [`Runtime`].
///
/// ```
/// let runtime = lyxvo_ai_runtime::Builder::new()
///     .worker_threads(2)
///     .thread_name("my-app")
///     .build()
///     .unwrap();
/// assert_eq!(runtime.block_on(async { 1 + 1 }), 2);
/// ```
#[derive(Debug, Clone)]
pub struct Builder {
    worker_threads: Option<usize>,
    max_blocking_threads: usize,
    blocking_keep_alive: Duration,
    thread_name: String,
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl Builder {
    /// Starts from the defaults: one worker per CPU, up to 512 blocking
    /// threads kept alive for 10 seconds, threads named `lyxvo-ai-*`.
    pub fn new() -> Self {
        Builder {
            worker_threads: None,
            max_blocking_threads: 512,
            blocking_keep_alive: Duration::from_secs(10),
            thread_name: "lyxvo-ai".to_owned(),
        }
    }

    /// Sets the number of worker threads that run tasks.
    ///
    /// # Panics
    ///
    /// Panics if `count` is zero.
    pub fn worker_threads(&mut self, count: usize) -> &mut Self {
        assert!(count > 0, "[Lyxvo.ai] worker_threads must be at least 1");
        self.worker_threads = Some(count);
        self
    }

    /// Sets the maximum number of threads that run blocking jobs.
    ///
    /// # Panics
    ///
    /// Panics if `count` is zero.
    pub fn max_blocking_threads(&mut self, count: usize) -> &mut Self {
        assert!(
            count > 0,
            "[Lyxvo.ai] max_blocking_threads must be at least 1"
        );
        self.max_blocking_threads = count;
        self
    }

    /// Sets how long an idle blocking thread waits for work before exiting.
    pub fn blocking_keep_alive(&mut self, duration: Duration) -> &mut Self {
        self.blocking_keep_alive = duration;
        self
    }

    /// Sets the prefix of thread names, for example `my-app-worker-0`.
    pub fn thread_name(&mut self, prefix: impl Into<String>) -> &mut Self {
        self.thread_name = prefix.into();
        self
    }

    /// Starts the worker threads and returns the runtime.
    pub fn build(&self) -> io::Result<Runtime> {
        let workers = self.worker_threads.unwrap_or_else(|| {
            thread::available_parallelism()
                .map(NonZeroUsize::get)
                .unwrap_or(1)
        });

        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue {
                tasks: VecDeque::new(),
                shutdown: false,
            }),
            available: Condvar::new(),
            blocking: BlockingPool::new(
                self.max_blocking_threads,
                self.blocking_keep_alive,
                format!("{}-blocking", self.thread_name),
            ),
        });

        let mut threads = Vec::with_capacity(workers);
        for index in 0..workers {
            let worker_shared = shared.clone();
            let spawned = thread::Builder::new()
                .name(format!("{}-worker-{index}", self.thread_name))
                .spawn(move || worker_shared.worker_loop());
            match spawned {
                Ok(handle) => threads.push(handle),
                Err(error) => {
                    shared.shutdown();
                    for handle in threads {
                        let _ = handle.join();
                    }
                    return Err(error);
                }
            }
        }

        Ok(Runtime {
            handle: Handle { shared },
            workers: threads,
        })
    }
}

/// The Lyxvo.ai runtime: worker threads that run spawned tasks, a pool
/// for blocking jobs, and access to timers.
///
/// Dropping the runtime stops the workers. Tasks that have not finished
/// are dropped.
pub struct Runtime {
    handle: Handle,
    workers: Vec<thread::JoinHandle<()>>,
}

impl Runtime {
    /// Builds a runtime with the default [`Builder`] settings.
    pub fn new() -> io::Result<Runtime> {
        Builder::new().build()
    }

    /// Returns a handle that can spawn tasks from anywhere.
    pub fn handle(&self) -> &Handle {
        &self.handle
    }

    /// Runs `future` on the current thread until it completes, with this
    /// runtime as the current one, so [`spawn`](crate::spawn) works inside.
    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        let _enter = context::enter(self.handle.clone());
        park::block_on(future)
    }

    /// Spawns a task. See [`Handle::spawn`].
    pub fn spawn<F>(&self, future: F) -> JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.handle.spawn(future)
    }

    /// Runs a blocking job. See [`Handle::spawn_blocking`].
    pub fn spawn_blocking<F, R>(&self, f: F) -> JoinHandle<R>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        self.handle.spawn_blocking(f)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.handle.shared.shutdown();
        let current = thread::current().id();
        for worker in self.workers.drain(..) {
            // A worker cannot wait for itself to finish.
            if worker.thread().id() != current {
                let _ = worker.join();
            }
        }
    }
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime")
            .field("workers", &self.workers.len())
            .finish()
    }
}

/// A cheap, cloneable reference to a [`Runtime`].
#[derive(Clone)]
pub struct Handle {
    pub(crate) shared: Arc<Shared>,
}

impl Handle {
    /// Returns the runtime of the current thread.
    ///
    /// # Panics
    ///
    /// Panics outside a Lyxvo.ai runtime. Use [`Handle::try_current`] to
    /// check instead.
    pub fn current() -> Handle {
        Self::try_current().expect(
            "[Lyxvo.ai] no runtime on this thread: call this inside \
             Runtime::block_on, a spawned task or a blocking job",
        )
    }

    /// Returns the runtime of the current thread, or `None` outside one.
    pub fn try_current() -> Option<Handle> {
        context::current()
    }

    /// Spawns a future to run on the worker threads.
    ///
    /// Await the returned [`JoinHandle`] to get its output. If the runtime
    /// has shut down, the handle resolves to [`JoinError::Cancelled`].
    pub fn spawn<F>(&self, future: F) -> JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let state = JoinState::new();
        let cancel = Arc::new(AtomicBool::new(false));
        let harness = Harness::new(future, state.clone(), cancel.clone());
        let task = Task::new(Box::pin(harness), self.shared.clone());
        if !self.shared.push(task.clone()) {
            state.complete(Err(JoinError::Cancelled));
        }
        JoinHandle::new(state, cancel, Some(task))
    }

    /// Runs a blocking closure on a dedicated thread pool, so the worker
    /// threads stay free for async tasks. Use it for file access, CPU-heavy
    /// work and blocking calls.
    pub fn spawn_blocking<F, R>(&self, f: F) -> JoinHandle<R>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        let state = JoinState::new();
        let cancel = Arc::new(AtomicBool::new(false));
        let job_state = state.clone();
        let job_cancel = cancel.clone();
        let job = Box::new(move || {
            if job_cancel.load(Ordering::Acquire) {
                job_state.complete(Err(JoinError::Cancelled));
                return;
            }
            let result = panic::catch_unwind(AssertUnwindSafe(f))
                .map_err(|payload| JoinError::Panicked(panic_message(payload)));
            job_state.complete(result);
        });
        if !BlockingPool::submit(&self.shared, job) {
            state.complete(Err(JoinError::Cancelled));
        }
        JoinHandle::new(state, cancel, None)
    }
}

impl fmt::Debug for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handle").finish_non_exhaustive()
    }
}
