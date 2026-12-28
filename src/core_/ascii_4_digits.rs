// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// ASCII_4_DIGIT_TABLE[n] is the four ASCII digits of n < 10^4 with leading zeros,
// the thousands in the low byte (go-decimal's ascii4DigitTable). Every digit the library prints
// comes from it, four at a time: two entries make the eight ASCII digits of the print
// path's ascii8Digits, and storeAscii4Digits writes four digits in one store.
//
// In Rust: the table is padded with zeros to 2^14 entries so that an index masked with
// ASCII_4_DIGIT_TABLE_BCE is provably in bounds (the crate forbids unchecked
// indexing); for every in-contract n < 10^4 the mask is a no-op. Built once, at
// compile time.

const ASCII_4_DIGIT_TABLE_LEN: usize = 1 << 14;
const ASCII_4_DIGIT_TABLE_BCE: u64 = (ASCII_4_DIGIT_TABLE_LEN - 1) as u64;

const fn buildAscii4DigitTable() -> [u32; ASCII_4_DIGIT_TABLE_LEN] {
    let mut t = [0u32; ASCII_4_DIGIT_TABLE_LEN];
    let mut n = 0;
    while n < 10000 {
        let a = (n / 1000) as u32;
        let b = (n / 100 % 10) as u32;
        let c = (n / 10 % 10) as u32;
        let d = (n % 10) as u32;
        t[n] = (0x30 + a) | ((0x30 + b) << 8) | ((0x30 + c) << 16) | ((0x30 + d) << 24);
        n += 1;
    }
    t
}

static ASCII_4_DIGIT_TABLE: [u32; ASCII_4_DIGIT_TABLE_LEN] = buildAscii4DigitTable();

/// The four ASCII digits of n < 10^4, the first in the low byte.
#[inline(always)]
pub(crate) fn ascii4Digits(n: u64) -> u32 {
    verify!("", n < 10000);
    ASCII_4_DIGIT_TABLE[(n & ASCII_4_DIGIT_TABLE_BCE) as usize]
}

// The largest offset a 4-byte store into a 64-byte buffer can take; every printed
// string is at most 42 bytes, so for in-contract offsets the clamp is a no-op. It lets
// the slice need no check.
const STORE4_MAX_OFF: u64 = 60;

/// Writes the 4 bytes of `w` to ascii[off..off + 4], low byte first.
#[inline(always)]
pub(crate) fn storeFour64(ascii: &mut [u8; 64], off: i64, w: u32) {
    verify!("", off >= 0 && off <= 60);
    let o = (off as u64).min(STORE4_MAX_OFF) as usize;
    ascii[o..o + 4].copy_from_slice(&w.to_le_bytes());
}

/// Writes the four digits of n < 10^4 to ascii[off..off + 4], the first at ascii[off],
/// in one store.
#[inline(always)]
pub(crate) fn storeAscii4Digits(ascii: &mut [u8; 64], off: i64, n: u64) {
    storeFour64(ascii, off, ascii4Digits(n));
}
