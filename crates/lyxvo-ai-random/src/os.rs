// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The operating system random source.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Where random bytes come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The operating system device `/dev/urandom`.
    DevUrandom,
    /// A SipHash stream keyed by the standard library's OS-seeded hash keys.
    SeededHash,
}

fn device() -> Option<&'static Mutex<std::fs::File>> {
    static DEVICE: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
    DEVICE
        .get_or_init(|| {
            if cfg!(unix) {
                std::fs::File::open("/dev/urandom").ok().map(Mutex::new)
            } else {
                None
            }
        })
        .as_ref()
}

/// Returns the source in use on this system.
pub fn source() -> Source {
    if device().is_some() {
        Source::DevUrandom
    } else {
        Source::SeededHash
    }
}

fn hash_fill(buf: &mut [u8]) {
    static KEYS: OnceLock<RandomState> = OnceLock::new();
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let keys = KEYS.get_or_init(RandomState::new);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    for chunk in buf.chunks_mut(8) {
        let mut hasher = keys.build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        hasher.write_u128(nanos);
        let bytes = hasher.finish().to_le_bytes();
        chunk.copy_from_slice(&bytes[..chunk.len()]);
    }
}

/// Fills `buf` with random bytes from the OS source.
pub fn fill(buf: &mut [u8]) {
    if buf.is_empty() {
        return;
    }
    if let Some(device) = device() {
        use std::io::Read;
        let mut file = device
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if file.read_exact(buf).is_ok() {
            return;
        }
    }
    hash_fill(buf);
}
