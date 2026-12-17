// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Client address and scheme behind a trusted reverse proxy.

use std::net::IpAddr;

use lyxvo_ai_http::HeaderMap;

/// What the server knows about the client after looking at proxy headers.
pub(crate) struct ClientInfo {
    pub(crate) ip: Option<IpAddr>,
    pub(crate) secure: bool,
}

/// Uses `X-Forwarded-For` and `X-Forwarded-Proto` only when the direct
/// peer is a trusted proxy. The client is the right-most address that is
/// not itself a trusted proxy, so a client cannot forge its address by
/// sending its own `X-Forwarded-For`.
pub(crate) fn client_info(
    peer: Option<IpAddr>,
    headers: &HeaderMap,
    trusted: &[IpAddr],
) -> ClientInfo {
    let Some(peer_ip) = peer else {
        return ClientInfo {
            ip: None,
            secure: false,
        };
    };
    if !trusted.contains(&peer_ip) {
        return ClientInfo {
            ip: Some(peer_ip),
            secure: false,
        };
    }

    let forwarded: Vec<IpAddr> = headers
        .get_all("x-forwarded-for")
        .flat_map(|value| value.split_list())
        .filter_map(|item| std::str::from_utf8(item).ok()?.trim().parse().ok())
        .collect();
    let ip = forwarded
        .iter()
        .rev()
        .find(|address| !trusted.contains(address))
        .or(forwarded.first())
        .copied()
        .unwrap_or(peer_ip);

    let secure = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.split_list().last())
        .is_some_and(|proto| proto.eq_ignore_ascii_case(b"https"));

    ClientInfo {
        ip: Some(ip),
        secure,
    }
}
