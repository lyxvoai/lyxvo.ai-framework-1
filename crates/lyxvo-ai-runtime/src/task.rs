// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tasks, join handles and task errors.

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

use crate::runtime::Shared;
use crate::sync::lock;

/// Not queued and not running: waits for a wake-up.
const IDLE: u8 = 0;
/// In the run queue.
const SCHEDULED: u8 = 1;
/// Being polled by a worker.
const RUNNING: u8 = 2;
/// Woken while being polled: must be queued again afterwards.
const NOTIFIED: u8 = 3;
/// Finished: never polled again.
const COMPLETE: u8 = 4;

pub(crate) type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// A spawned future together with its scheduling state.
///
/// The state machine guarantees that a task is in the run queue at most
/// once and is polled by one worker at a time.
pub(crate) struct Task {
    future: Mutex<Option<BoxFuture>>,
    state: AtomicU8,
    shared: Arc<Shared>,
}

impl Task {
    /// Creates a task in the `SCHEDULED` state. The caller queues it.
    pub(crate) fn new(future: BoxFuture, shared: Arc<Shared>) -> Arc<Task> {
        Arc::new(Task {
            future: Mutex::new(Some(future)),
            state: AtomicU8::new(SCHEDULED),
            shared,
        })
    }

    /// Queues the task if it is idle, or marks it to be queued again if it
    /// is running.
    pub(crate) fn schedule(self: &Arc<Self>) {
        let mut current = self.state.load(Ordering::Acquire);
        loop {
            let next = match current {
                IDLE => SCHEDULED,
                RUNNING => NOTIFIED,
                _ => return,
            };
            match self.state.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    if next == SCHEDULED {
                        self.shared.push(self.clone());
                    }
                    return;
                }
                Err(actual) => current = actual,
            }
        }
    }

    /// Polls the task once. Called by a worker that took it from the queue.
    pub(crate) fn run(self: Arc<Self>) {
        if self
            .state
            .compare_exchange(SCHEDULED, RUNNING, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }

        let waker = Waker::from(self.clone());
        let mut cx = Context::from_waker(&waker);

        let mut slot = lock(&self.future);
        let finished = match slot.as_mut() {
            Some(future) => future.as_mut().poll(&mut cx).is_ready(),
            None => true,
        };
        if finished {
            let future = slot.take();
            drop(slot);
            self.state.store(COMPLETE, Ordering::Release);
            drop(future);
            return;
        }
        drop(slot);

        if self
            .state
            .compare_exchange(RUNNING, IDLE, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            // Woken while running: queue it again so other tasks get a turn.
            self.state.store(SCHEDULED, Ordering::Release);
            self.shared.push(self.clone());
        }
    }
}

impl Wake for Task {
    fn wake(self: Arc<Self>) {
        self.schedule();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.schedule();
    }
}

/// Why a task did not produce its output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    /// The task panicked. Holds the panic message.
    Panicked(String),
    /// The task was cancelled with [`JoinHandle::abort`], or the runtime
    /// shut down before it could run.
    Cancelled,
}

impl JoinError {
    /// Returns `true` if the task panicked.
    pub fn is_panic(&self) -> bool {
        matches!(self, JoinError::Panicked(_))
    }

    /// Returns `true` if the task was cancelled.
    pub fn is_cancelled(&self) -> bool {
        matches!(self, JoinError::Cancelled)
    }
}

impl fmt::Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JoinError::Panicked(message) => write!(f, "[Lyxvo.ai] task panicked: {message}"),
            JoinError::Cancelled => f.write_str("[Lyxvo.ai] task was cancelled"),
        }
    }
}

impl std::error::Error for JoinError {}

/// Extracts a readable message from a panic payload.
pub(crate) fn panic_message(payload: Box<dyn Any + Send>) -> String {
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => match payload.downcast::<&'static str>() {
            Ok(message) => (*message).to_owned(),
            Err(_) => "unknown panic payload".to_owned(),
        },
    }
}

/// Where a task leaves its output for its [`JoinHandle`].
pub(crate) struct JoinState<T> {
    inner: Mutex<JoinInner<T>>,
}

struct JoinInner<T> {
    result: Option<Result<T, JoinError>>,
    waker: Option<Waker>,
    taken: bool,
}

impl<T> JoinState<T> {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(JoinState {
            inner: Mutex::new(JoinInner {
                result: None,
                waker: None,
                taken: false,
            }),
        })
    }

    /// Stores the result and wakes the task waiting on the handle.
    pub(crate) fn complete(&self, result: Result<T, JoinError>) {
        let waker = {
            let mut inner = lock(&self.inner);
            if inner.result.is_some() || inner.taken {
                return;
            }
            inner.result = Some(result);
            inner.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// Wraps a spawned future: catches panics, honours cancellation and
/// delivers the output to the [`JoinHandle`].
pub(crate) struct Harness<F: Future> {
    future: Option<Pin<Box<F>>>,
    state: Arc<JoinState<F::Output>>,
    cancel: Arc<AtomicBool>,
}

impl<F: Future> Harness<F> {
    pub(crate) fn new(
        future: F,
        state: Arc<JoinState<F::Output>>,
        cancel: Arc<AtomicBool>,
    ) -> Self {
        Harness {
            future: Some(Box::pin(future)),
            state,
            cancel,
        }
    }
}

impl<F: Future> Future for Harness<F> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();
        let Some(future) = this.future.as_mut() else {
            return Poll::Ready(());
        };

        if this.cancel.load(Ordering::Acquire) {
            this.future = None;
            this.state.complete(Err(JoinError::Cancelled));
            return Poll::Ready(());
        }

        let result = match panic::catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(cx))) {
            Ok(Poll::Pending) => return Poll::Pending,
            Ok(Poll::Ready(output)) => Ok(output),
            Err(payload) => Err(JoinError::Panicked(panic_message(payload))),
        };
        this.future = None;
        this.state.complete(result);
        Poll::Ready(())
    }
}

/// Awaits the output of a spawned task or blocking job.
///
/// Dropping the handle detaches the task: it keeps running and its
/// output is discarded. Use [`JoinHandle::abort`] to cancel it.
#[must_use = "dropping a JoinHandle detaches the task; await it or call abort"]
pub struct JoinHandle<T> {
    state: Arc<JoinState<T>>,
    cancel: Arc<AtomicBool>,
    task: Option<Arc<Task>>,
}

impl<T> JoinHandle<T> {
    pub(crate) fn new(
        state: Arc<JoinState<T>>,
        cancel: Arc<AtomicBool>,
        task: Option<Arc<Task>>,
    ) -> Self {
        JoinHandle {
            state,
            cancel,
            task,
        }
    }

    /// Cancels the task. Its future is dropped the next time the runtime
    /// looks at it, and awaiting the handle returns
    /// [`JoinError::Cancelled`]. A blocking job that already started runs
    /// to the end, but its output is discarded.
    pub fn abort(&self) {
        self.cancel.store(true, Ordering::Release);
        match &self.task {
            Some(task) => task.schedule(),
            None => {
                // A blocking job: report the cancellation right away.
                self.state.complete(Err(JoinError::Cancelled));
            }
        }
    }

    /// Returns `true` once the task has finished, failed or been cancelled.
    pub fn is_finished(&self) -> bool {
        let inner = lock(&self.state.inner);
        inner.result.is_some() || inner.taken
    }
}

impl<T> Future for JoinHandle<T> {
    type Output = Result<T, JoinError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut inner = lock(&self.state.inner);
        if let Some(result) = inner.result.take() {
            inner.taken = true;
            return Poll::Ready(result);
        }
        assert!(
            !inner.taken,
            "[Lyxvo.ai] JoinHandle polled again after it completed"
        );
        match &inner.waker {
            Some(waker) if waker.will_wake(cx.waker()) => {}
            _ => inner.waker = Some(cx.waker().clone()),
        }
        Poll::Pending
    }
}

impl<T> fmt::Debug for JoinHandle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinHandle")
            .field("finished", &self.is_finished())
            .finish()
    }
}
