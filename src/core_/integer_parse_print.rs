// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Integer-to-ASCII rendering for the print routines: 64- and 128-bit magnitudes via
// reciprocal-multiply division, 8 digits at a time, then the tail; the digits come
// from ASCII_4_DIGIT_TABLE, four at a time. Print-only, despite the name. The magic
// constants divide by powers of 10; dwords are signed i64, and sign-bit-set constants
// are written from the unsigned value they represent.
//
// In Rust: renders into a fixed 64-byte buffer with no String allocation here; the
// print layer turns the buffer into a String.

use super::ascii_4_digits::storeAscii4Digits;
use crate::primitive::{U128, hi32_64, umulHi_64_64x64, ushr_64_64};

pub(crate) type AsciiBuffer = [u8; 64];
pub(crate) const ASCII_BCE: i64 = 0x3F;

// Magic reciprocal constants for division by powers of ten (signed i64 bit
// patterns of the unsigned values they represent).
const M_U64_DIV_1E4: i64 = 0x346DC5D63886594B;
const S_U64_DIV_1E4_HI: i64 = 11;
const M_U64_DIV_1E8: i64 = 0xABCC77118461CEFDu64 as i64;
const S_U64_DIV_1E8_HI: i64 = 26;
const DIVISOR_1E8: i64 = 100_000_000;

#[inline(always)]
fn at(i: i64) -> usize {
    (i & ASCII_BCE) as usize
}

pub(crate) fn uIntToASCII(ascii: &mut AsciiBuffer, off: i64, digitPrintCount: i64, u: i64) {
    verify!("", u >= 0);
    u64ToASCII(ascii, off, digitPrintCount, u);
}

/// Render the low `digitPrintCount` decimal digits of `value` into `ascii`
/// starting at `off`. Returns `digitPrintCount`.
#[inline(never)]
pub(crate) fn u64ToASCII(ascii: &mut AsciiBuffer, off: i64, digitPrintCount: i64, value: i64) {
    let mut digits_remaining = digitPrintCount;
    let mut ich = off + digits_remaining;
    let mut t = value;
    while digits_remaining >= 8 {
        let q = ushr_64_64(umulHi_64_64x64(t, M_U64_DIV_1E8), S_U64_DIV_1E8_HI);
        let r = t.wrapping_sub(q.wrapping_mul(DIVISOR_1E8));
        t = q;
        render8DigitsBeforeIndex(ascii, ich, r);
        ich -= 8;
        digits_remaining -= 8;
    }
    if digits_remaining > 0 {
        renderTailDigitsBeforeIndex(ascii, ich, digits_remaining, t);
    }
}

/// Render the low `digitPrintCount` decimal digits of `value` into `ascii`
/// starting at `off`. Returns `digitPrintCount`.
#[inline(never)]
pub(crate) fn renderU128(ascii: &mut AsciiBuffer, off: i64, digitPrintCount: i64, value: U128) {
    let mut hi = value.dw1();
    let mut lo = value.dw0();
    let mut ich = off + digitPrintCount;
    let mut remaining_digit_count = digitPrintCount;

    let mask32: i64 = 0xFFFF_FFFF;

    while hi != 0 {
        let q2 = ushr_64_64(umulHi_64_64x64(hi, M_U64_DIV_1E8), S_U64_DIV_1E8_HI);
        let r2 = hi.wrapping_sub(q2.wrapping_mul(DIVISOR_1E8));
        let s2 = (r2 << 32) | hi32_64(lo);
        let q1 = ushr_64_64(umulHi_64_64x64(s2, M_U64_DIV_1E8), S_U64_DIV_1E8_HI);
        let r1 = s2.wrapping_sub(q1.wrapping_mul(DIVISOR_1E8));
        let s1 = (r1 << 32) | (lo & mask32);
        let q0 = ushr_64_64(umulHi_64_64x64(s1, M_U64_DIV_1E8), S_U64_DIV_1E8_HI);
        let r0 = s1.wrapping_sub(q0.wrapping_mul(DIVISOR_1E8));

        lo = (q1 << 32).wrapping_add(q0);
        hi = q2;
        render8DigitsBeforeIndex(ascii, ich, r0);
        ich -= 8;
        remaining_digit_count -= 8;
    }
    while remaining_digit_count >= 8 {
        let q = ushr_64_64(umulHi_64_64x64(lo, M_U64_DIV_1E8), S_U64_DIV_1E8_HI);
        let r = lo.wrapping_sub(q.wrapping_mul(DIVISOR_1E8));
        lo = q;
        render8DigitsBeforeIndex(ascii, ich, r);
        ich -= 8;
        remaining_digit_count -= 8;
    }
    if remaining_digit_count > 0 {
        renderTailDigitsBeforeIndex(ascii, ich, remaining_digit_count, lo);
    }
}

// Writes the 8 digits of dw < 1e8 to ascii[offMaxx - 8 .. offMaxx - 1]: two
// storeAscii4Digits stores.
#[inline(never)]
fn render8DigitsBeforeIndex(ascii: &mut AsciiBuffer, offMaxx: i64, dw: i64) {
    let abcd = ushr_64_64(umulHi_64_64x64(dw, M_U64_DIV_1E4), S_U64_DIV_1E4_HI);
    let efgh = dw.wrapping_sub(abcd.wrapping_mul(10000));
    storeAscii4Digits(ascii, offMaxx - 8, abcd as u64);
    storeAscii4Digits(ascii, offMaxx - 4, efgh as u64);
}

#[inline(never)]
pub(crate) fn renderTailDigitsBeforeIndex(
    ascii: &mut AsciiBuffer,
    offMaxx: i64,
    renderDigitCount: i64,
    value: i64,
) {
    let mut t = value;
    let mut remaining_digit_count = renderDigitCount;
    let mut ib = offMaxx;
    let zero = b'0';

    while remaining_digit_count >= 4 {
        let t0 = ushr_64_64(umulHi_64_64x64(t, M_U64_DIV_1E4), S_U64_DIV_1E4_HI);
        let abcd = t.wrapping_sub(t0.wrapping_mul(10000));
        t = t0;
        storeAscii4Digits(ascii, ib - 4, abcd as u64);
        ib -= 4;
        remaining_digit_count -= 4;
    }
    while remaining_digit_count > 0 {
        let div_ten = ushr_64_64(t.wrapping_mul(0xCCCCCCCD), 35);
        let digit = t.wrapping_sub(div_ten.wrapping_mul(10)) as u8;
        ib -= 1;
        ascii[at(ib)] = zero.wrapping_add(digit);
        t = div_ten;
        remaining_digit_count -= 1;
    }
}
