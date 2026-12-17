// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai crc32
//!
//! CRC-32 checksums for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! - [`crc32`] / [`Crc32`]: the IEEE polynomial used by gzip, zip and PNG.
//! - [`crc32c`] / [`Crc32c`]: the Castagnoli polynomial used by iSCSI,
//!   ext4 and many storage formats.
//!
//! ```
//! assert_eq!(lyxvo_ai_crc32::crc32(b"123456789"), 0xcbf4_3926);
//! assert_eq!(lyxvo_ai_crc32::crc32c(b"123456789"), 0xe306_9283);
//!
//! let mut crc = lyxvo_ai_crc32::Crc32::new();
//! crc.update(b"12345");
//! crc.update(b"6789");
//! assert_eq!(crc.finish(), 0xcbf4_3926);
//! ```
//!
//! Tables are built at compile time and processed eight bytes at a time.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

const fn tables(poly: u32) -> [[u32; 256]; 8] {
    let mut tables = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ poly
            } else {
                crc >> 1
            };
            bit += 1;
        }
        tables[0][i] = crc;
        i += 1;
    }
    let mut t = 1;
    while t < 8 {
        let mut i = 0;
        while i < 256 {
            let prev = tables[t - 1][i];
            tables[t][i] = (prev >> 8) ^ tables[0][(prev & 0xff) as usize];
            i += 1;
        }
        t += 1;
    }
    tables
}

static IEEE: [[u32; 256]; 8] = tables(0xedb8_8320);
static CASTAGNOLI: [[u32; 256]; 8] = tables(0x82f6_3b78);

fn update(mut crc: u32, data: &[u8], t: &[[u32; 256]; 8]) -> u32 {
    let mut chunks = data.chunks_exact(8);
    for chunk in &mut chunks {
        let low = crc ^ u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        crc = t[7][(low & 0xff) as usize]
            ^ t[6][((low >> 8) & 0xff) as usize]
            ^ t[5][((low >> 16) & 0xff) as usize]
            ^ t[4][(low >> 24) as usize]
            ^ t[3][usize::from(chunk[4])]
            ^ t[2][usize::from(chunk[5])]
            ^ t[1][usize::from(chunk[6])]
            ^ t[0][usize::from(chunk[7])];
    }
    for &byte in chunks.remainder() {
        crc = (crc >> 8) ^ t[0][((crc ^ u32::from(byte)) & 0xff) as usize];
    }
    crc
}

macro_rules! hasher {
    ($name:ident, $func:ident, $table:ident, $label:literal) => {
        #[doc = concat!("Streaming ", $label, " checksum.")]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name {
            state: u32,
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl $name {
            /// Starts a new checksum.
            pub const fn new() -> Self {
                Self { state: !0 }
            }

            /// Continues from a checksum value already computed for earlier data.
            pub const fn resume(checksum: u32) -> Self {
                Self { state: !checksum }
            }

            /// Feeds more data.
            pub fn update(&mut self, data: &[u8]) {
                self.state = update(self.state, data, &$table);
            }

            /// The checksum of all data fed so far. The hasher can keep going.
            pub const fn finish(&self) -> u32 {
                !self.state
            }
        }

        impl std::io::Write for $name {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.update(data);
                Ok(data.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        #[doc = concat!("The ", $label, " checksum of `data`.")]
        pub fn $func(data: &[u8]) -> u32 {
            let mut hasher = $name::new();
            hasher.update(data);
            hasher.finish()
        }
    };
}

hasher!(Crc32, crc32, IEEE, "CRC-32 (IEEE)");
hasher!(Crc32c, crc32c, CASTAGNOLI, "CRC-32C (Castagnoli)");
