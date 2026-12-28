// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The length family (PrimitiveLayer.md D6, D22): bitLen/digitLen over 128- and 256-bit
// magnitudes. Limb forms only (D23/D24): operands are ascending dword limbs; trailing
// scalars (the precomputed bitLen) last. digitLen is the two-step (bitLen * 1233) >> 12
// floor estimate plus one unsigned POW10 compare; bitLen composes from leading-zero
// counts. Lengths are always recomputed, never cached (D7). digitLen_int_32 is the
// scalar (32-bit-operand) member of the contract length family (D32, narrowing D22);
// helpers such as calcBitLenInt and calcDigitLen64 are platform-local decomposition per
// D6, not contract.
//
// In Rust: Int is i64 on this port (D-R10), so Swift's Int.bitWidth is 64.

use super::primitive_tables::{POW10, POW10_BCE, POW10_QUAD_BASE, pow10U128};
use super::u128_arith::fromLoHi_128_64x64;

/// Bit length of a non-negative Int; calcBitLenInt(0) == 0.
#[inline(always)]
fn calcBitLenInt(x: i64) -> i64 {
    verify!("", x >= 0);
    64 - (x as u64).leading_zeros() as i64
}

/// Decimal digit length of a small non-negative scalar (qExp etc.): the same
/// (bitLen * 1233) >> 12 estimate plus one POW10 compare as the 128-bit form.
#[inline(always)]
pub(crate) fn digitLen_int_32(x: i64) -> i64 {
    verify!("", x >= 0);
    let bit_len = calcBitLenInt(x);
    let x64 = x as u64;
    calcDigitLen64(bit_len, x64)
}

/// Digit length of a 64-bit value given its bit length: the (bitLen * 1233) >>
/// 12 estimate plus one unsigned POW10 compare.
#[inline(always)]
fn calcDigitLen64(bitLen: i64, x: u64) -> i64 {
    let lo_digit_count = (bitLen * 1233) >> 12;
    let hi_digit_count = lo_digit_count + 1;
    if x < POW10[(lo_digit_count & POW10_BCE) as usize] as u64 {
        lo_digit_count
    } else {
        hi_digit_count
    }
}

#[inline(always)]
pub(crate) fn bitLen_int_128(xDw0: i64, xDw1: i64) -> i64 {
    128 - fromLoHi_128_64x64(xDw0, xDw1).0.leading_zeros() as i64
}

#[inline(always)]
pub(crate) fn digitLen_int_128(xDw0: i64, xDw1: i64) -> i64 {
    digitLen_int_128_withBitLen(xDw0, xDw1, bitLen_int_128(xDw0, xDw1))
}

#[inline(always)]
pub(crate) fn digitLen_int_128_withBitLen(xDw0: i64, xDw1: i64, bitLen: i64) -> i64 {
    let lo_digit_count = (bitLen * 1233) >> 12;
    let hi_digit_count = lo_digit_count + 1;
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let p = pow10U128(lo_digit_count).0;
    if x < p {
        lo_digit_count
    } else {
        hi_digit_count
    }
}

#[inline(always)]
pub(crate) fn bitLen_int_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64) -> i64 {
    if (xDw2 | xDw3) != 0 {
        return 256 - fromLoHi_128_64x64(xDw2, xDw3).0.leading_zeros() as i64;
    }
    128 - fromLoHi_128_64x64(xDw0, xDw1).0.leading_zeros() as i64
}

#[inline(never)]
pub(crate) fn digitLen_int_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64) -> i64 {
    if (xDw2 | xDw3) != 0 {
        return digitLen_int_256_withBitLen(
            xDw0,
            xDw1,
            xDw2,
            xDw3,
            bitLen_int_256(xDw0, xDw1, xDw2, xDw3),
        );
    }
    digitLen_int_128_withBitLen(xDw0, xDw1, bitLen_int_128(xDw0, xDw1))
}

#[inline(never)]
pub(crate) fn digitLen_int_256_withBitLen(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    bitLen: i64,
) -> i64 {
    if bitLen <= 128 {
        return digitLen_int_128_withBitLen(xDw0, xDw1, bitLen);
    }

    // bitLen > 128: needs POW10_256 lookup. POW10_256[0] = 10^39 has bit len 130.
    let lo_digit_count = ((bitLen * 1233) >> 12).max(39);
    let b = lo_digit_count - 39;
    let idx = (POW10_QUAD_BASE + (b << 1)) as usize;
    let pow_hi = POW10[(idx + 1) & POW10_BCE as usize];
    let pow_lo = POW10[idx & POW10_BCE as usize];

    let x_hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let x_lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let less = if x_hi != pow_hi {
        x_hi < pow_hi
    } else {
        x_lo < pow_lo
    };
    if less {
        lo_digit_count
    } else {
        lo_digit_count + 1
    }
}
