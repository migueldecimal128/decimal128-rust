// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The U128 core vocabulary (PrimitiveLayer.md Section 5, D5): the uniformly named
// operations through which core code expresses all 128-bit arithmetic. The limb forms
// (xDw0, xDw1, ... -- operand-major, ascending per D23) are the uniform-API
// implementations. Arithmetic is wrapping (bit-bucket semantics), matching the native
// &+ / &- / &* expressions these calls replace in core.
//
// In Rust: the bodies reconstruct the native u128 immediately (free in registers) and
// use the wrapping_* family (bare +/<< panic on overflow in debug builds, D-R5).

use super::u128::U128;

#[inline(always)]
pub(crate) fn add_128_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> U128 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    U128(x.wrapping_add(y))
}

#[inline(always)]
pub(crate) fn sub_128_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> U128 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    U128(x.wrapping_sub(y))
}

#[inline(always)]
pub(crate) fn mul_128_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> U128 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    U128(x.wrapping_mul(y))
}

#[inline(always)]
pub(crate) fn shl_128_128(xDw0: i64, xDw1: i64, n: i64) -> U128 {
    verify!("", n >= 0 && n < 128);
    U128(fromLoHi_128_64x64(xDw0, xDw1).0.wrapping_shl(n as u32))
}

#[inline(always)]
pub(crate) fn shr_128_128(xDw0: i64, xDw1: i64, n: i64) -> U128 {
    verify!("", n >= 0 && n < 128);
    U128(fromLoHi_128_64x64(xDw0, xDw1).0.wrapping_shr(n as u32))
}

#[inline(always)]
pub(crate) fn and_128_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> U128 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    U128(x & y)
}

#[inline(always)]
pub(crate) fn or_128_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> U128 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    U128(x | y)
}

#[inline(always)]
pub(crate) fn not_128_128(xDw0: i64, xDw1: i64) -> U128 {
    U128(!fromLoHi_128_64x64(xDw0, xDw1).0)
}

/// -1/0/+1 unsigned 128-bit compare: high limb first, the low limb to break a
/// tie.
#[inline(always)]
pub(crate) fn cmp_int_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> i64 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    x.cmp(&y) as i64
}

#[inline(always)]
pub(crate) fn isZero_bool_128(xDw0: i64, xDw1: i64) -> bool {
    (xDw0 | xDw1) == 0
}

/// Composes a U128 from its low and high dwords (signed dwords, read as
/// unsigned).
#[inline(always)]
pub(crate) fn fromLoHi_128_64x64(dw0: i64, dw1: i64) -> U128 {
    // Widening goes through u64 so the sign bit is never extended into the high
    // half.
    U128(((dw1 as u64 as u128) << 64) | (dw0 as u64 as u128))
}

/// Full-width 64*64->128 product (PrimitiveLayer.md Section 4.2).
#[inline(always)]
pub(crate) fn mul_128_64x64(x: i64, y: i64) -> U128 {
    U128((x as u64 as u128).wrapping_mul(y as u64 as u128))
}
