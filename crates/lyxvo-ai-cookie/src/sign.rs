// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! HMAC-SHA256 signed cookie values.

use std::fmt;

use lyxvo_ai_hmac::HmacSha256;

/// The shortest accepted signing key, in bytes.
pub const MIN_KEY_LEN: usize = 32;

/// Signs and verifies cookie values so that clients cannot change them.
///
/// A signed value is `value.signature`, where the signature is the URL-safe
/// base64 HMAC-SHA256 of the cookie name and value. Binding the name stops a
/// signed value from being replayed under another cookie name. Signing does
/// not hide the value: never store secrets in it.
#[derive(Clone)]
pub struct Signer {
    key: Vec<u8>,
}

impl fmt::Debug for Signer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Signer { key: <hidden> }")
    }
}

impl Signer {
    /// Creates a signer.
    ///
    /// # Panics
    ///
    /// Panics if `key` is shorter than [`MIN_KEY_LEN`] bytes.
    pub fn new(key: impl AsRef<[u8]>) -> Self {
        let key = key.as_ref();
        assert!(
            key.len() >= MIN_KEY_LEN,
            "[Lyxvo.ai] cookie signing key must be at least {MIN_KEY_LEN} bytes"
        );
        Signer { key: key.to_vec() }
    }

    fn mac(&self, name: &str, value: &str) -> HmacSha256 {
        HmacSha256::new(&self.key)
            .chain(name)
            .chain("=")
            .chain(value)
    }

    /// Returns `value` with a signature appended.
    pub fn sign(&self, name: &str, value: &str) -> String {
        let tag = self.mac(name, value).finalize();
        format!("{value}.{}", lyxvo_ai_base64::encode_url(tag))
    }

    /// Returns the original value if `signed` carries a valid signature for
    /// cookie `name`. The comparison takes constant time.
    pub fn verify<'a>(&self, name: &str, signed: &'a str) -> Option<&'a str> {
        let (value, signature) = signed.rsplit_once('.')?;
        let tag = lyxvo_ai_base64::decode_url(signature).ok()?;
        if tag.len() != lyxvo_ai_hmac::TAG_LEN {
            return None;
        }
        self.mac(name, value).verify(&tag).then_some(value)
    }
}
