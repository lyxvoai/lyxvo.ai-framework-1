// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Timers: [`sleep`], [`sleep_until`] and [`timeout`].
//!
//! One background thread, `lyxvo-ai-timer`, keeps every pending deadline
//! in a min-heap and wakes each sleeping future when its time comes.
//! Timers work in any executor, including [`block_on`](crate::block_on).

use std::cmp::{Ordering as CmpOrdering, Reverse};
use std::collections::BinaryHeap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, Once};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use crate::sync::lock;

/// Used when a requested deadline does not fit in an [`Instant`].
const FAR_FUTURE: Duration = Duration::from_secs(60 * 60 * 24 * 365 * 30);

struct SleepShared {
    fired: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl SleepShared {
    fn fire(&self) {
        self.fired.store(true, Ordering::Release);
        let waker = lock(&self.waker).take();
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

struct Entry {
    deadline: Instant,
    sequence: u64,
    sleep: Arc<SleepShared>,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == CmpOrdering::Equal
    }
}

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        (self.deadline, self.sequence).cmp(&(other.deadline, other.sequence))
    }
}

struct Timer {
    inner: Mutex<TimerInner>,
    changed: Condvar,
}

struct TimerInner {
    heap: BinaryHeap<Reverse<Entry>>,
    sequence: u64,
}

static TIMER: LazyLock<Timer> = LazyLock::new(|| Timer {
    inner: Mutex::new(TimerInner {
        heap: BinaryHeap::new(),
        sequence: 0,
    }),
    changed: Condvar::new(),
});

static TIMER_THREAD: Once = Once::new();

fn timer() -> &'static Timer {
    let timer: &'static Timer = &TIMER;
    TIMER_THREAD.call_once(|| {
        thread::Builder::new()
            .name("lyxvo-ai-timer".to_owned())
            .spawn(move || timer.run())
            .expect("[Lyxvo.ai] failed to start the timer thread");
    });
    timer
}

impl Timer {
    fn register(&self, deadline: Instant, sleep: Arc<SleepShared>) {
        let mut inner = lock(&self.inner);
        inner.sequence += 1;
        let sequence = inner.sequence;
        let earliest = inner
            .heap
            .peek()
            .is_none_or(|Reverse(top)| deadline < top.deadline);
        inner.heap.push(Reverse(Entry {
            deadline,
            sequence,
            sleep,
        }));
        drop(inner);
        if earliest {
            self.changed.notify_one();
        }
    }

    fn run(&self) {
        let mut inner = lock(&self.inner);
        loop {
            let now = Instant::now();
            let mut due = Vec::new();
            while inner
                .heap
                .peek()
                .is_some_and(|Reverse(top)| top.deadline <= now)
            {
                if let Some(Reverse(entry)) = inner.heap.pop() {
                    due.push(entry.sleep);
                }
            }

            if !due.is_empty() {
                // Wake outside the lock: a woken future may register again.
                drop(inner);
                for sleep in due {
                    sleep.fire();
                }
                inner = lock(&self.inner);
                continue;
            }

            let wait = inner
                .heap
                .peek()
                .map(|Reverse(top)| top.deadline.saturating_duration_since(now));
            inner = match wait {
                Some(duration) => {
                    self.changed
                        .wait_timeout(inner, duration)
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .0
                }
                None => self
                    .changed
                    .wait(inner)
                    .unwrap_or_else(|poisoned| poisoned.into_inner()),
            };
        }
    }
}

/// Future returned by [`sleep`] and [`sleep_until`].
#[must_use = "futures do nothing unless awaited"]
pub struct Sleep {
    deadline: Instant,
    shared: Option<Arc<SleepShared>>,
}

/// Waits until `duration` has passed.
///
/// ```
/// use std::time::{Duration, Instant};
///
/// let start = Instant::now();
/// lyxvo_ai_runtime::block_on(lyxvo_ai_runtime::sleep(Duration::from_millis(20)));
/// assert!(start.elapsed() >= Duration::from_millis(20));
/// ```
pub fn sleep(duration: Duration) -> Sleep {
    let now = Instant::now();
    let deadline = now
        .checked_add(duration)
        .unwrap_or_else(|| now + FAR_FUTURE);
    sleep_until(deadline)
}

/// Waits until `deadline`.
pub fn sleep_until(deadline: Instant) -> Sleep {
    Sleep {
        deadline,
        shared: None,
    }
}

impl Sleep {
    /// The instant at which this sleep completes.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Returns `true` if the deadline has passed.
    pub fn is_elapsed(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

impl Future for Sleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();
        if Instant::now() >= this.deadline {
            return Poll::Ready(());
        }
        match &this.shared {
            None => {
                let shared = Arc::new(SleepShared {
                    fired: AtomicBool::new(false),
                    waker: Mutex::new(Some(cx.waker().clone())),
                });
                timer().register(this.deadline, shared.clone());
                this.shared = Some(shared);
                Poll::Pending
            }
            Some(shared) => {
                if shared.fired.load(Ordering::Acquire) {
                    return Poll::Ready(());
                }
                *lock(&shared.waker) = Some(cx.waker().clone());
                // The timer may have fired while the waker was replaced.
                if shared.fired.load(Ordering::Acquire) {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            }
        }
    }
}

impl fmt::Debug for Sleep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sleep")
            .field("deadline", &self.deadline)
            .finish()
    }
}

/// Error returned by [`timeout`] when the deadline passes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elapsed(());

impl fmt::Display for Elapsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Lyxvo.ai] deadline has elapsed")
    }
}

impl std::error::Error for Elapsed {}

/// Future returned by [`timeout`].
#[must_use = "futures do nothing unless awaited"]
pub struct Timeout<F> {
    future: Pin<Box<F>>,
    sleep: Sleep,
}

/// Runs `future`, giving up with [`Elapsed`] if it takes longer than
/// `duration`. On timeout the future is dropped.
///
/// ```
/// use std::time::Duration;
/// use lyxvo_ai_runtime::{block_on, sleep, timeout};
///
/// let quick = block_on(timeout(Duration::from_secs(1), async { 5 }));
/// assert_eq!(quick, Ok(5));
///
/// let slow = block_on(timeout(Duration::from_millis(10), sleep(Duration::from_secs(5))));
/// assert!(slow.is_err());
/// ```
pub fn timeout<F: Future>(duration: Duration, future: F) -> Timeout<F> {
    Timeout {
        future: Box::pin(future),
        sleep: sleep(duration),
    }
}

impl<F: Future> Future for Timeout<F> {
    type Output = Result<F::Output, Elapsed>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        if let Poll::Ready(output) = this.future.as_mut().poll(cx) {
            return Poll::Ready(Ok(output));
        }
        match Pin::new(&mut this.sleep).poll(cx) {
            Poll::Ready(()) => Poll::Ready(Err(Elapsed(()))),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl<F> fmt::Debug for Timeout<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Timeout")
            .field("deadline", &self.sleep.deadline)
            .finish_non_exhaustive()
    }
}
