// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai uuid.

use std::collections::HashSet;

use lyxvo_ai_uuid::{ParseError, Uuid, Variant};

#[test]
fn nil_and_max() {
    assert_eq!(
        Uuid::NIL.to_string(),
        "00000000-0000-0000-0000-000000000000"
    );
    assert_eq!(
        Uuid::MAX.to_string(),
        "ffffffff-ffff-ffff-ffff-ffffffffffff"
    );
    assert!(Uuid::NIL.is_nil());
    assert_eq!(Uuid::MAX.variant(), Variant::Future);
    assert_eq!(Uuid::NIL.variant(), Variant::Ncs);
    assert_eq!(Uuid::default(), Uuid::NIL);
}

#[test]
fn rfc9562_v7_example() {
    // RFC 9562 appendix A.6: Tuesday, February 22, 2022 2:22:22.00 PM GMT-05:00.
    let id: Uuid = "017F22E2-79B0-7CC3-98C4-DC0C0C07398F".parse().unwrap();
    assert_eq!(id.version(), 7);
    assert_eq!(id.variant(), Variant::Rfc9562);
    assert_eq!(id.timestamp_millis(), Some(0x017f_22e2_79b0));
    assert_eq!(id.timestamp_millis(), Some(1_645_557_742_000));
    let rebuilt = Uuid::from_v7_parts(
        1_645_557_742_000,
        0xcc3,
        [
            0, 0, 0, 0, 0, 0, 0, 0, 0x18, 0xc4, 0xdc, 0x0c, 0x0c, 0x07, 0x39, 0x8f,
        ],
    );
    assert_eq!(rebuilt, id);
}

#[test]
fn rfc9562_v4_example() {
    // RFC 9562 appendix A.3.
    let id: Uuid = "919108f7-52d1-4320-9bac-f847db4148a8".parse().unwrap();
    assert_eq!(id.version(), 4);
    assert_eq!(id.variant(), Variant::Rfc9562);
    assert_eq!(id.timestamp_millis(), None);
}

#[test]
fn parse_forms() {
    let expected = Uuid::from_u128(0x67e5_5044_10b1_426f_9247_bb68_0e5f_e0c8);
    for text in [
        "67e55044-10b1-426f-9247-bb680e5fe0c8",
        "67E55044-10B1-426F-9247-BB680E5FE0C8",
        "67e5504410b1426f9247bb680e5fe0c8",
        "{67e55044-10b1-426f-9247-bb680e5fe0c8}",
        "urn:uuid:67e55044-10b1-426f-9247-bb680e5fe0c8",
        "URN:UUID:67e55044-10b1-426f-9247-bb680e5fe0c8",
    ] {
        assert_eq!(Uuid::parse(text), Ok(expected), "{text}");
    }
    assert_eq!(expected.simple(), "67e5504410b1426f9247bb680e5fe0c8");
    assert_eq!(
        expected.urn(),
        "urn:uuid:67e55044-10b1-426f-9247-bb680e5fe0c8"
    );
    assert_eq!(
        format!("{expected:?}"),
        "Uuid(67e55044-10b1-426f-9247-bb680e5fe0c8)"
    );
}

#[test]
fn parse_rejects() {
    for text in [
        "",
        "67e55044-10b1-426f-9247-bb680e5fe0c",
        "67e55044-10b1-426f-9247-bb680e5fe0c89",
        "67e5504410b1-426f-9247-bb680e5fe0c8-",
        "67e55044_10b1_426f_9247_bb680e5fe0c8",
        "g7e55044-10b1-426f-9247-bb680e5fe0c8",
        "67e55044-10b1-426f-9247-bb680e5fe0c8}",
        "{67e5504410b1426f9247bb680e5fe0c8",
        "+7e55044-10b1-426f-9247-bb680e5fe0c8",
        "67e55044-10b1-426f-9247-bb680e5fé0c",
        "urn:uuid:",
        "ééééééééééééééééé",
        "urn:uuidé67e55044-10b1-426f-9247-bb680e5fe0c8",
    ] {
        assert_eq!(Uuid::parse(text), Err(ParseError), "{text}");
    }
    assert_eq!(ParseError.to_string(), "[Lyxvo.ai] invalid UUID");
}

#[test]
fn v4_is_random_and_stamped() {
    let ids: HashSet<Uuid> = (0..2000).map(|_| Uuid::new_v4()).collect();
    assert_eq!(ids.len(), 2000);
    for id in ids {
        assert_eq!(id.version(), 4);
        assert_eq!(id.variant(), Variant::Rfc9562);
        assert_eq!(Uuid::parse(&id.to_string()), Ok(id));
    }
    assert_eq!(
        Uuid::from_random_bytes([0xff; 16]).to_string(),
        "ffffffff-ffff-4fff-bfff-ffffffffffff"
    );
}

#[test]
fn v7_strictly_increases() {
    let ids: Vec<Uuid> = (0..20_000).map(|_| Uuid::new_v7()).collect();
    for pair in ids.windows(2) {
        assert!(pair[0] < pair[1], "{} !< {}", pair[0], pair[1]);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let stamp = ids[0].timestamp_millis().unwrap();
    assert!(now.abs_diff(stamp) < 60_000);
    assert!(
        ids.iter()
            .all(|id| id.version() == 7 && id.variant() == Variant::Rfc9562)
    );
}

#[test]
fn v7_increases_across_threads() {
    let handles: Vec<_> = (0..4)
        .map(|_| std::thread::spawn(|| (0..2000).map(|_| Uuid::new_v7()).collect::<Vec<_>>()))
        .collect();
    let mut all = HashSet::new();
    for handle in handles {
        let ids = handle.join().unwrap();
        assert!(ids.windows(2).all(|p| p[0] < p[1]));
        all.extend(ids);
    }
    assert_eq!(all.len(), 8000);
}

#[test]
fn conversions() {
    let id = Uuid::new_v4();
    let bytes: [u8; 16] = id.into();
    assert_eq!(Uuid::from(bytes), id);
    assert_eq!(Uuid::from_bytes(*id.as_bytes()), id);
    assert_eq!(Uuid::from_u128(id.as_u128()), id);
}
