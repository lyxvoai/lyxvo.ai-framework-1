// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai random.

use std::collections::HashSet;

use lyxvo_ai_random::*;

#[test]
fn os_source_is_used_on_unix() {
    if cfg!(unix) {
        assert_eq!(source(), Source::DevUrandom);
    }
}

#[test]
fn os_values_differ() {
    let values: HashSet<u64> = (0..1000).map(|_| lyxvo_ai_random::u64()).collect();
    assert_eq!(values.len(), 1000);
    assert_ne!(array::<32>(), [0; 32]);
    let mut empty = [];
    fill(&mut empty);
    let _ = lyxvo_ai_random::u32();
}

#[test]
fn tokens() {
    assert_eq!(token(0), "");
    let tokens: HashSet<String> = (0..500).map(|_| token(22)).collect();
    assert_eq!(tokens.len(), 500);
    for t in &tokens {
        assert_eq!(t.len(), 22);
        assert!(t.bytes().all(|b| b.is_ascii_alphanumeric()));
    }
    assert_eq!(token(1000).len(), 1000);
}

#[test]
fn token_characters_are_balanced() {
    let text = token(62 * 2000);
    let mut counts = [0usize; 128];
    for b in text.bytes() {
        counts[usize::from(b)] += 1;
    }
    for b in text.bytes().collect::<HashSet<_>>() {
        let c = counts[usize::from(b)];
        assert!(
            (1500..2500).contains(&c),
            "{} appeared {c} times",
            b as char
        );
    }
}

#[test]
fn xoshiro_sequence_is_stable() {
    let mut rng = Rng::seed_from_u64(2026);
    let first: Vec<u64> = (0..4).map(|_| rng.next_u64()).collect();
    assert_eq!(
        first,
        [
            0x92e0_1159_2e98_ae15,
            0x489f_3794_6d6d_18d8,
            0xd000_9e27_9d9c_deda,
            0xe4c7_dca7_86d5_6702
        ]
    );
    assert_eq!(Rng::seed_from_u64(5), Rng::seed_from_u64(5));
    assert_ne!(Rng::new(), Rng::new());
}

#[test]
fn below_is_in_range_and_uniform() {
    let mut rng = Rng::seed_from_u64(1);
    let mut counts = [0u32; 6];
    for _ in 0..60_000 {
        counts[rng.below(6) as usize] += 1;
    }
    for c in counts {
        assert!((9_500..10_500).contains(&c), "{counts:?}");
    }
    assert_eq!(rng.below(1), 0);
    assert!(rng.below(u64::MAX) < u64::MAX);
    assert!(below(10) < 10);
}

#[test]
#[should_panic(expected = "[Lyxvo.ai] random bound must be greater than zero")]
fn below_zero_panics() {
    Rng::seed_from_u64(1).below(0);
}

#[test]
fn floats_shuffle_choose() {
    let mut rng = Rng::seed_from_u64(9);
    let mut sum = 0.0;
    for _ in 0..10_000 {
        let f = rng.next_f64();
        assert!((0.0..1.0).contains(&f));
        sum += f;
    }
    assert!((4_800.0..5_200.0).contains(&sum));
    assert!(!rng.chance(0.0));
    assert!(rng.chance(1.0));
    let mut items: Vec<u32> = (0..50).collect();
    rng.shuffle(&mut items);
    assert_ne!(items, (0..50).collect::<Vec<_>>());
    items.sort_unstable();
    assert_eq!(items, (0..50).collect::<Vec<_>>());
    assert_eq!(rng.choose::<u8>(&[]), None);
    assert!([1, 2, 3].contains(rng.choose(&[1, 2, 3]).unwrap()));
    let mut buf = [0u8; 13];
    rng.fill(&mut buf);
    assert_ne!(buf, [0; 13]);
    let _ = rng.next_u32();
}
