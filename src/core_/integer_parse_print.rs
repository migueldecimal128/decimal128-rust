// Integer-to-ASCII rendering for the print routines: 64- and 128-bit magnitudes via
// reciprocal-multiply digit extraction, 8 digits at a time, then the tail. Print-only,
// despite the name. The magic constants divide by powers of 10; dwords are signed
// i64, and sign-bit-set constants are written from the unsigned value they
// represent.
//
// In Rust: renders into a fixed 64-byte buffer with no String allocation here; the
// print layer turns the buffer into a String.

use crate::primitive::{U128, hi32_64, umulHi_64_64x64, ushr_64_64};

pub(crate) type AsciiBuffer = [u8; 64];
pub(crate) const ASCII_BCE: i64 = 0x3F;

// Magic reciprocal constants for division by powers of ten (signed i64 bit
// patterns of the unsigned values they represent).
const M_U32_DIV_1E1: i64 = 0xCCCCCCCD;
const S_U32_DIV_1E1: i64 = 35;
const M_U32_DIV_1E2: i64 = 0x51EB851F;
const S_U32_DIV_1E2: i64 = 37;
const M_U64_DIV_1E4: i64 = 0x346DC5D63886594B;
const S_U64_DIV_1E4_HI: i64 = 11;
const M_U64_DIV_1E8: i64 = 0xABCC77118461CEFDu64 as i64;
const S_U64_DIV_1E8_HI: i64 = 26;
const DIVISOR_1E8: i64 = 100_000_000;

#[inline(always)]
fn at(i: i64) -> usize {
    (i & ASCII_BCE) as usize
}

pub(crate) fn uIntToASCII(digitPrintCount: i64, u: i64, ascii: &mut AsciiBuffer, off: i64) {
    verify!("", u >= 0);
    u64ToASCII(digitPrintCount, u, ascii, off);
}

/// Render the low `digitPrintCount` decimal digits of `value` into `ascii`
/// starting at `off`. Returns `digitPrintCount`.
#[inline(never)]
pub(crate) fn u64ToASCII(digitPrintCount: i64, value: i64, ascii: &mut AsciiBuffer, off: i64) {
    let mut digits_remaining = digitPrintCount;
    let mut ich = off + digits_remaining;
    let mut t = value;
    while digits_remaining >= 8 {
        let q = ushr_64_64(umulHi_64_64x64(t, M_U64_DIV_1E8), S_U64_DIV_1E8_HI);
        let r = t.wrapping_sub(q.wrapping_mul(DIVISOR_1E8));
        t = q;
        render8DigitsBeforeIndex(r, ascii, ich);
        ich -= 8;
        digits_remaining -= 8;
    }
    if digits_remaining > 0 {
        renderTailDigitsBeforeIndex(digits_remaining, t, ascii, ich);
    }
}

/// Render the low `digitPrintCount` decimal digits of `value` into `ascii`
/// starting at `off`. Returns `digitPrintCount`.
#[inline(never)]
pub(crate) fn u128ToASCII(digitPrintCount: i64, value: U128, ascii: &mut AsciiBuffer, off: i64) {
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
        render8DigitsBeforeIndex(r0, ascii, ich);
        ich -= 8;
        remaining_digit_count -= 8;
    }
    while remaining_digit_count >= 8 {
        let q = ushr_64_64(umulHi_64_64x64(lo, M_U64_DIV_1E8), S_U64_DIV_1E8_HI);
        let r = lo.wrapping_sub(q.wrapping_mul(DIVISOR_1E8));
        lo = q;
        render8DigitsBeforeIndex(r, ascii, ich);
        ich -= 8;
        remaining_digit_count -= 8;
    }
    if remaining_digit_count > 0 {
        renderTailDigitsBeforeIndex(remaining_digit_count, lo, ascii, ich);
    }
}

#[inline(never)]
fn render8DigitsBeforeIndex(dw: i64, ascii: &mut AsciiBuffer, offMaxx: i64) {
    let abcd = ushr_64_64(umulHi_64_64x64(dw, M_U64_DIV_1E4), S_U64_DIV_1E4_HI);
    let efgh = dw.wrapping_sub(abcd.wrapping_mul(10000));

    let ab = ushr_64_64(abcd.wrapping_mul(M_U32_DIV_1E2), S_U32_DIV_1E2);
    let cd = abcd.wrapping_sub(ab.wrapping_mul(100));
    let ef = ushr_64_64(efgh.wrapping_mul(M_U32_DIV_1E2), S_U32_DIV_1E2);
    let gh = efgh.wrapping_sub(ef.wrapping_mul(100));

    let a = ushr_64_64(ab.wrapping_mul(M_U32_DIV_1E1), S_U32_DIV_1E1);
    let b = ab.wrapping_sub(a.wrapping_mul(10));
    let c = ushr_64_64(cd.wrapping_mul(M_U32_DIV_1E1), S_U32_DIV_1E1);
    let d = cd.wrapping_sub(c.wrapping_mul(10));
    let e = ushr_64_64(ef.wrapping_mul(M_U32_DIV_1E1), S_U32_DIV_1E1);
    let f = ef.wrapping_sub(e.wrapping_mul(10));
    let g = ushr_64_64(gh.wrapping_mul(M_U32_DIV_1E1), S_U32_DIV_1E1);
    let h = gh.wrapping_sub(g.wrapping_mul(10));

    let zero = b'0';
    ascii[at(offMaxx - 8)] = (a as u8).wrapping_add(zero);
    ascii[at(offMaxx - 7)] = (b as u8).wrapping_add(zero);
    ascii[at(offMaxx - 6)] = (c as u8).wrapping_add(zero);
    ascii[at(offMaxx - 5)] = (d as u8).wrapping_add(zero);
    ascii[at(offMaxx - 4)] = (e as u8).wrapping_add(zero);
    ascii[at(offMaxx - 3)] = (f as u8).wrapping_add(zero);
    ascii[at(offMaxx - 2)] = (g as u8).wrapping_add(zero);
    ascii[at(offMaxx - 1)] = (h as u8).wrapping_add(zero);
}

#[inline(never)]
pub(crate) fn renderTailDigitsBeforeIndex(
    renderDigitCount: i64,
    value: i64,
    ascii: &mut AsciiBuffer,
    offMaxx: i64,
) {
    let mut t = value;
    let mut remaining_digit_count = renderDigitCount;
    let mut ib = offMaxx;
    let zero = b'0';

    while remaining_digit_count >= 4 {
        let t0 = ushr_64_64(umulHi_64_64x64(t, M_U64_DIV_1E4), S_U64_DIV_1E4_HI);
        let abcd = t.wrapping_sub(t0.wrapping_mul(10000));
        t = t0;
        let ab = ushr_64_64(abcd.wrapping_mul(M_U32_DIV_1E2), S_U32_DIV_1E2);
        let cd = abcd.wrapping_sub(ab.wrapping_mul(100));
        let a = ushr_64_64(ab.wrapping_mul(M_U32_DIV_1E1), S_U32_DIV_1E1);
        let b = ab.wrapping_sub(a.wrapping_mul(10));
        let c = ushr_64_64(cd.wrapping_mul(M_U32_DIV_1E1), S_U32_DIV_1E1);
        let d = cd.wrapping_sub(c.wrapping_mul(10));
        ascii[at(ib - 4)] = (a as u8).wrapping_add(zero);
        ascii[at(ib - 3)] = (b as u8).wrapping_add(zero);
        ascii[at(ib - 2)] = (c as u8).wrapping_add(zero);
        ascii[at(ib - 1)] = (d as u8).wrapping_add(zero);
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
