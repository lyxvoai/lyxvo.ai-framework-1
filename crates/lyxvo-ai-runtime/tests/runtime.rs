// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Behaviour tests for the Lyxvo.ai runtime.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use lyxvo_ai_runtime::{
    Builder, Handle, JoinError, Runtime, block_on, sleep, spawn, spawn_blocking, timeout, yield_now,
};

fn runtime(workers: usize) -> Runtime {
    Builder::new().worker_threads(workers).build().unwrap()
}

#[test]
fn block_on_returns_value() {
    assert_eq!(block_on(async { 21 * 2 }), 42);
}

#[test]
fn spawned_tasks_run_and_join() {
    let rt = runtime(4);
    let total = rt.block_on(async {
        let handles: Vec<_> = (0..1_000u64).map(|i| spawn(async move { i })).collect();
        let mut total = 0;
        for handle in handles {
            total += handle.await.unwrap();
        }
        total
    });
    assert_eq!(total, (0..1_000u64).sum());
}

#[test]
fn tasks_spawn_tasks() {
    let rt = runtime(2);
    let value = rt.block_on(async {
        spawn(async {
            spawn(async { spawn(async { 3 }).await.unwrap() + 2 })
                .await
                .unwrap()
                + 1
        })
        .await
        .unwrap()
    });
    assert_eq!(value, 6);
}

#[test]
fn tasks_run_on_worker_threads() {
    let rt = Builder::new()
        .worker_threads(2)
        .thread_name("check")
        .build()
        .unwrap();
    let name = rt.block_on(async {
        spawn(async { thread::current().name().unwrap().to_owned() })
            .await
            .unwrap()
    });
    assert!(name.starts_with("check-worker-"), "{name}");
}

#[test]
fn panic_is_reported_and_runtime_survives() {
    let rt = runtime(2);
    let result: Result<(), JoinError> =
        rt.block_on(async { spawn(async { panic!("boom") }).await });
    let error = result.unwrap_err();
    assert_eq!(error, JoinError::Panicked("boom".to_owned()));
    assert!(error.to_string().starts_with("[Lyxvo.ai]"));
    assert_eq!(rt.block_on(async { spawn(async { 1 }).await.unwrap() }), 1);
}

#[test]
fn abort_cancels_pending_task() {
    let rt = runtime(2);
    let result = rt.block_on(async {
        let handle = spawn(std::future::pending::<()>());
        yield_now().await;
        handle.abort();
        handle.await
    });
    assert_eq!(result, Err(JoinError::Cancelled));
}

#[test]
fn abort_drops_the_future() {
    struct Flag(Arc<AtomicUsize>);
    impl Drop for Flag {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dropped = Arc::new(AtomicUsize::new(0));
    let rt = runtime(1);
    let flag = Flag(dropped.clone());
    rt.block_on(async move {
        let handle = spawn(async move {
            let _flag = flag;
            std::future::pending::<()>().await;
        });
        sleep(Duration::from_millis(10)).await;
        handle.abort();
        assert!(handle.await.unwrap_err().is_cancelled());
    });
    assert_eq!(dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn sleep_waits_at_least_duration() {
    let rt = runtime(2);
    let start = Instant::now();
    rt.block_on(async {
        let a = spawn(sleep(Duration::from_millis(30)));
        let b = spawn(sleep(Duration::from_millis(10)));
        a.await.unwrap();
        b.await.unwrap();
    });
    assert!(start.elapsed() >= Duration::from_millis(30));
}

#[test]
fn many_sleeps_finish_in_parallel() {
    let rt = runtime(2);
    let start = Instant::now();
    rt.block_on(async {
        let handles: Vec<_> = (0..500)
            .map(|_| spawn(sleep(Duration::from_millis(50))))
            .collect();
        for handle in handles {
            handle.await.unwrap();
        }
    });
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn timeout_ok_and_elapsed() {
    let rt = runtime(2);
    rt.block_on(async {
        assert_eq!(timeout(Duration::from_secs(1), async { 9 }).await, Ok(9));
        let late = timeout(Duration::from_millis(10), sleep(Duration::from_secs(10))).await;
        let error = late.unwrap_err();
        assert_eq!(error.to_string(), "[Lyxvo.ai] deadline has elapsed");
    });
}

#[test]
fn spawn_blocking_returns_value_and_catches_panic() {
    let rt = runtime(1);
    rt.block_on(async {
        let name = spawn_blocking(|| thread::current().name().unwrap().to_owned())
            .await
            .unwrap();
        assert!(name.starts_with("lyxvo-ai-blocking-"), "{name}");

        let result: Result<(), JoinError> = spawn_blocking(|| panic!("blocking boom")).await;
        let error = result.unwrap_err();
        assert_eq!(error, JoinError::Panicked("blocking boom".to_owned()));
    });
}

#[test]
fn blocking_jobs_do_not_block_workers() {
    let rt = runtime(1);
    rt.block_on(async {
        let slow = spawn_blocking(|| thread::sleep(Duration::from_millis(100)));
        let start = Instant::now();
        spawn(async { 1 }).await.unwrap();
        assert!(start.elapsed() < Duration::from_millis(100));
        slow.await.unwrap();
    });
}

#[test]
fn blocking_jobs_can_spawn_tasks() {
    let rt = runtime(1);
    let value = rt.block_on(async {
        spawn_blocking(|| Handle::current().spawn(async { 5 }))
            .await
            .unwrap()
            .await
            .unwrap()
    });
    assert_eq!(value, 5);
}

#[test]
fn wake_from_another_thread() {
    struct Shared {
        done: bool,
        waker: Option<Waker>,
    }
    struct External(Arc<Mutex<Shared>>);
    impl Future for External {
        type Output = &'static str;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<&'static str> {
            let mut shared = self.0.lock().unwrap();
            if shared.done {
                Poll::Ready("woken")
            } else {
                shared.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }

    let shared = Arc::new(Mutex::new(Shared {
        done: false,
        waker: None,
    }));
    let rt = runtime(2);
    let task = rt.spawn(External(shared.clone()));
    let (tx, rx) = mpsc::channel();
    let notifier = shared.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        let waker = {
            let mut shared = notifier.lock().unwrap();
            shared.done = true;
            shared.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
        tx.send(()).unwrap();
    });
    assert_eq!(rt.block_on(task), Ok("woken"));
    rx.recv().unwrap();
}

#[test]
fn yield_now_lets_others_run() {
    let rt = runtime(1);
    let counter = Arc::new(AtomicUsize::new(0));
    rt.block_on({
        let counter = counter.clone();
        async move {
            let other = {
                let counter = counter.clone();
                spawn(async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                })
            };
            while counter.load(Ordering::SeqCst) == 0 {
                yield_now().await;
                sleep(Duration::from_millis(1)).await;
            }
            other.await.unwrap();
        }
    });
    assert_eq!(counter.load(Ordering::SeqCst), 1);
}

#[test]
fn dropping_runtime_with_pending_tasks_does_not_hang() {
    let rt = runtime(2);
    for _ in 0..100 {
        let _detached = rt.spawn(std::future::pending::<()>());
    }
    let _sleeping = rt.spawn(sleep(Duration::from_secs(60)));
    drop(rt);
}

#[test]
fn spawn_after_shutdown_is_cancelled() {
    let rt = runtime(1);
    let handle = rt.handle().clone();
    drop(rt);
    assert_eq!(
        block_on(handle.spawn(async { 1 })),
        Err(JoinError::Cancelled)
    );
    assert_eq!(
        block_on(handle.spawn_blocking(|| 1)),
        Err(JoinError::Cancelled)
    );
}

#[test]
fn is_finished_reports_completion() {
    let rt = runtime(1);
    let handle = rt.spawn(async { 1 });
    while !handle.is_finished() {
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(rt.block_on(handle), Ok(1));
}

#[test]
#[should_panic(expected = "[Lyxvo.ai] no runtime on this thread")]
fn spawn_outside_runtime_panics_with_clear_message() {
    drop(spawn(async {}));
}

#[test]
fn try_current_outside_runtime_is_none() {
    assert!(Handle::try_current().is_none());
    let rt = runtime(1);
    assert!(rt.block_on(async { Handle::try_current().is_some() }));
}
