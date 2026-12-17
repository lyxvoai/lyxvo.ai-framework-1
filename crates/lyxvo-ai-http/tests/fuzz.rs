// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Lyxvo.ai fuzz tests: random and mutated input must never panic, and
//! whatever parses must survive a write-and-parse round trip.
//!
//! Set `LYXVO_AI_FUZZ_ITERATIONS` for longer runs and
//! `LYXVO_AI_FUZZ_SEED` to replay a failure.

use lyxvo_ai_http::{
    ChunkedDecoder, Limits, Method, Parsed, encode_chunk, encode_last_chunk, parse_request_head,
    parse_response_head, write_request_head, write_response_head,
};

/// A small xorshift generator: deterministic and dependency-free.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    fn byte(&mut self) -> u8 {
        const INTERESTING: &[u8] = b" \t\r\n:;,/?%#*0129aAfFzZ\x00\x7f\xff\xc3";
        if self.below(3) == 0 {
            self.next() as u8
        } else {
            INTERESTING[self.below(INTERESTING.len())]
        }
    }
}

fn iterations() -> u64 {
    std::env::var("LYXVO_AI_FUZZ_ITERATIONS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(20_000)
}

fn base_seed() -> u64 {
    std::env::var("LYXVO_AI_FUZZ_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0x4C59_5856_4F2E_4149)
}

const REQUESTS: &[&[u8]] = &[
    b"GET / HTTP/1.1\r\nHost: lyxvo.ai\r\n\r\n",
    b"POST /api/items?x=1 HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\nContent-Type: application/json\r\n\r\nhello",
    b"PUT /upload HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nExpect: 100-continue\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
    b"OPTIONS * HTTP/1.1\r\nHost: a\r\n\r\n",
    b"CONNECT lyxvo.ai:443 HTTP/1.1\r\nHost: lyxvo.ai:443\r\n\r\n",
    b"GET http://lyxvo.ai/docs HTTP/1.0\r\nConnection: keep-alive\r\n\r\n",
    b"\r\nDELETE /a%20b HTTP/1.1\r\nHost: a\r\nCookie: a=1; b=2\r\nX: y\r\n\r\n",
];

const RESPONSES: &[&[u8]] = &[
    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
    b"HTTP/1.1 404 Not Found\r\nServer: Lyxvo.ai\r\n\r\n",
    b"HTTP/1.0 599 \r\nTransfer-Encoding: chunked\r\n\r\n",
    b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n",
];

fn mutate(rng: &mut Rng, input: &[u8]) -> Vec<u8> {
    let mut data = input.to_vec();
    for _ in 0..=rng.below(4) {
        match rng.below(5) {
            0 if !data.is_empty() => {
                let at = rng.below(data.len());
                data[at] = rng.byte();
            }
            1 => {
                let at = rng.below(data.len() + 1);
                data.insert(at, rng.byte());
            }
            2 if !data.is_empty() => {
                let at = rng.below(data.len());
                data.remove(at);
            }
            3 if data.len() > 2 => {
                let start = rng.below(data.len());
                let end = (start + rng.below(16)).min(data.len());
                let piece = data[start..end].to_vec();
                let at = rng.below(data.len() + 1);
                data.splice(at..at, piece);
            }
            _ => data.truncate(rng.below(data.len() + 1)),
        }
    }
    data
}

fn random_bytes(rng: &mut Rng) -> Vec<u8> {
    (0..rng.below(200)).map(|_| rng.byte()).collect()
}

/// Returns `true` if the input parsed into a complete head.
fn check_request(input: &[u8], seed: u64) -> bool {
    let limits = Limits::default();
    let Ok(Parsed::Complete { value, consumed }) = parse_request_head(input, &limits) else {
        return false;
    };
    assert!(
        consumed <= input.len(),
        "seed {seed}: consumed past the end"
    );

    for end in [0, consumed / 2, consumed.saturating_sub(1)] {
        if end < consumed {
            let prefix = parse_request_head(&input[..end], &limits);
            assert!(
                matches!(prefix, Ok(Parsed::Partial)),
                "seed {seed}: prefix of {end} bytes gave {prefix:?}"
            );
        }
    }

    let mut written = Vec::new();
    write_request_head(&value, &mut written);
    match parse_request_head(&written, &limits) {
        Ok(Parsed::Complete {
            value: again,
            consumed,
        }) => {
            assert_eq!(again, value, "seed {seed}: round trip changed the head");
            assert_eq!(consumed, written.len(), "seed {seed}");
        }
        other => panic!("seed {seed}: written head did not parse: {other:?}"),
    }
    true
}

fn check_response(input: &[u8], seed: u64) {
    let limits = Limits::default();
    let Ok(Parsed::Complete { value, consumed }) = parse_response_head(input, &limits) else {
        return;
    };
    assert!(consumed <= input.len(), "seed {seed}");
    let _ = value.framing(&Method::Get);
    let _ = value.framing(&Method::Head);

    let mut written = Vec::new();
    write_response_head(&value, &mut written);
    match parse_response_head(&written, &limits) {
        Ok(Parsed::Complete { value: again, .. }) => {
            // A missing reason is written as the standard reason.
            let mut expected = value.clone();
            if expected.reason.is_none() {
                expected.reason = expected.status.canonical_reason().map(str::to_owned);
            }
            assert_eq!(again, expected, "seed {seed}: round trip changed the head");
        }
        other => panic!("seed {seed}: written head did not parse: {other:?}"),
    }
}

fn check_chunked(rng: &mut Rng, input: &[u8], seed: u64) {
    let mut decoder = ChunkedDecoder::with_limit(1 << 20);
    let mut out = Vec::new();
    let mut offset = 0;
    while offset < input.len() && !decoder.is_done() {
        let end = (offset + 1 + rng.below(8)).min(input.len());
        match decoder.decode(&input[offset..end], &mut out) {
            Ok(used) => {
                assert!(used <= end - offset, "seed {seed}");
                if used < end - offset {
                    assert!(decoder.is_done(), "seed {seed}: stopped early");
                }
                offset += used;
            }
            Err(_) => return,
        }
    }
    assert_eq!(out.len() as u64, decoder.decoded_len(), "seed {seed}");
}

#[test]
fn fuzz_request_heads() {
    let base = base_seed();
    let mut complete = 0u64;
    for iteration in 0..iterations() {
        let seed = base.wrapping_add(iteration);
        let mut rng = Rng::new(seed);
        let input = if rng.below(4) == 0 {
            random_bytes(&mut rng)
        } else {
            let pick = rng.below(REQUESTS.len());
            mutate(&mut rng, REQUESTS[pick])
        };
        complete += u64::from(check_request(&input, seed));
    }
    // The fuzzer must also reach the success path, not only errors.
    assert!(
        complete > iterations() / 20,
        "only {complete} complete heads"
    );
}

#[test]
fn fuzz_response_heads() {
    let base = base_seed();
    for iteration in 0..iterations() {
        let seed = base.wrapping_add(iteration);
        let mut rng = Rng::new(seed);
        let input = if rng.below(4) == 0 {
            random_bytes(&mut rng)
        } else {
            let pick = rng.below(RESPONSES.len());
            mutate(&mut rng, RESPONSES[pick])
        };
        check_response(&input, seed);
    }
}

#[test]
fn fuzz_chunked_decoder() {
    let base = base_seed();
    for iteration in 0..iterations() {
        let seed = base.wrapping_add(iteration);
        let mut rng = Rng::new(seed);
        let mut valid = Vec::new();
        for _ in 0..rng.below(4) {
            let data: Vec<u8> = (0..rng.below(40)).map(|_| rng.byte()).collect();
            encode_chunk(&data, &mut valid);
        }
        encode_last_chunk(&mut valid);
        let input = if rng.below(2) == 0 {
            mutate(&mut rng, &valid)
        } else {
            random_bytes(&mut rng)
        };
        check_chunked(&mut rng, &input, seed);
    }
}

#[test]
fn chunked_round_trip_with_random_splits() {
    let base = base_seed();
    for iteration in 0..iterations() / 4 {
        let seed = base.wrapping_add(iteration);
        let mut rng = Rng::new(seed);
        let body: Vec<u8> = (0..rng.below(2000)).map(|_| rng.next() as u8).collect();

        let mut encoded = Vec::new();
        let mut rest = &body[..];
        while !rest.is_empty() {
            let take = (1 + rng.below(300)).min(rest.len());
            encode_chunk(&rest[..take], &mut encoded);
            rest = &rest[take..];
        }
        encode_last_chunk(&mut encoded);
        encoded.extend_from_slice(b"GET / HTTP/1.1\r\n");

        let mut decoder = ChunkedDecoder::new();
        let mut out = Vec::new();
        let mut offset = 0;
        while !decoder.is_done() {
            let end = (offset + 1 + rng.below(64)).min(encoded.len());
            offset += decoder.decode(&encoded[offset..end], &mut out).unwrap();
        }
        assert_eq!(out, body, "seed {seed}");
        assert_eq!(&encoded[offset..], b"GET / HTTP/1.1\r\n", "seed {seed}");
    }
}
