// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The U256 add/sub/subAbs family (PrimitiveLayer.md Section 4.2), in the D9 full
// segment grammar op_result_operands. The limb forms (operand-major, ascending per D23)
// are the uniform-API implementations. Unlike the wrapping U128 vocabulary, the add/sub
// forms trap where the result must fit: overflow on add, underflow on sub.
//
// In Rust: the bodies reconstruct native u128 halves; Swift's addingReportingOverflow /
// subtractingReportingOverflow map to overflowing_add / overflowing_sub.

use super::diff128_swap::Diff128Swap;
use super::diff256_swap::Diff256Swap;
use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;
use super::u256::U256;
use crate::verify::impossible;

/// Returns `x + y` as a U256; cannot overflow.
pub(crate) fn add_256_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> U256 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    let (new_lo, carry) = x.overflowing_add(y);
    U256::from_hi_lo(carry as u128, new_lo)
}

/// Returns `x + y`, trapping on 256-bit overflow.
pub(crate) fn add_256_256x64(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64, y: i64) -> U256 {
    let x_lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let x_hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let (new_lo, carry) = x_lo.overflowing_add(y as u64 as u128);
    let (new_hi, hi_overflow) = x_hi.overflowing_add(carry as u128);
    if hi_overflow {
        impossible("add_256_256x64 overflow");
    }
    U256::from_hi_lo(new_hi, new_lo)
}

/// Returns `x + y`, trapping on 256-bit overflow.
pub(crate) fn add_256_256x128(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    yDw0: i64,
    yDw1: i64,
) -> U256 {
    let x_lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let x_hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    let (new_lo, carry) = x_lo.overflowing_add(y);
    let (new_hi, hi_overflow) = x_hi.overflowing_add(carry as u128);
    if hi_overflow {
        impossible("add_256_256x128 overflow");
    }
    U256::from_hi_lo(new_hi, new_lo)
}

/// Returns `x + y`, trapping on 256-bit overflow.
pub(crate) fn add_256_256x256(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    yDw0: i64,
    yDw1: i64,
    yDw2: i64,
    yDw3: i64,
) -> U256 {
    let x_lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let x_hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let y_lo = fromLoHi_128_64x64(yDw0, yDw1).0;
    let y_hi = fromLoHi_128_64x64(yDw2, yDw3).0;
    let (new_lo, c1) = x_lo.overflowing_add(y_lo);
    let (new_hi_t, c2) = x_hi.overflowing_add(y_hi);
    let (new_hi, c3) = new_hi_t.overflowing_add(c1 as u128);
    if c2 || c3 {
        impossible("add_256_256x256 overflow");
    }
    U256::from_hi_lo(new_hi, new_lo)
}

/// Returns `x - y`, trapping on underflow.
pub(crate) fn sub_256_256x256(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    yDw0: i64,
    yDw1: i64,
    yDw2: i64,
    yDw3: i64,
) -> U256 {
    let x_lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let x_hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let y_lo = fromLoHi_128_64x64(yDw0, yDw1).0;
    let y_hi = fromLoHi_128_64x64(yDw2, yDw3).0;
    let (lo_diff, b1) = x_lo.overflowing_sub(y_lo);
    let borrow = b1 as u128;
    let (hi_tmp, b2) = x_hi.overflowing_sub(y_hi);
    let (hi_diff, b3) = hi_tmp.overflowing_sub(borrow);
    if b2 || b3 {
        impossible("sub_256_256x256 underflow");
    }
    U256::from_hi_lo(hi_diff, lo_diff)
}

/// Returns `|x - y|` and whether the operands were swapped (y > x).
/// Branch-free conditional negate; the borrow flag is the swap flag (D14).
#[inline(always)]
pub(crate) fn subAbs_d128swap_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> Diff128Swap {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    let (diff, borrow) = x.overflowing_sub(y);
    let mask: u128 = if borrow { !0u128 } else { 0 };
    Diff128Swap::from_diff(U128((diff ^ mask).wrapping_sub(mask)), borrow)
}

/// Returns `|x - y|` and whether the operands were swapped (y > x).
/// Single-pass borrow chain + branch-free conditional negate (D2).
pub(crate) fn subAbs_d256swap_256x128(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    yDw0: i64,
    yDw1: i64,
) -> Diff256Swap {
    let x_lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let x_hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    let (lo_diff, b1) = x_lo.overflowing_sub(y);
    let (hi_diff, b2) = x_hi.overflowing_sub(b1 as u128);
    let swap = b2;

    let mask: u128 = if swap { !0u128 } else { 0 };
    let (new_lo, c) = (lo_diff ^ mask).overflowing_add(mask & 1);
    let new_hi = (hi_diff ^ mask).wrapping_add(c as u128);
    Diff256Swap::from_diff(U256::from_hi_lo(new_hi, new_lo), swap)
}

/// Returns `|x - y|` and whether the operands were swapped (y > x).
/// Single-pass borrow chain + branch-free conditional negate (D2).
pub(crate) fn subAbs_d256swap_256x256(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    yDw0: i64,
    yDw1: i64,
    yDw2: i64,
    yDw3: i64,
) -> Diff256Swap {
    let x_lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let x_hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let y_lo = fromLoHi_128_64x64(yDw0, yDw1).0;
    let y_hi = fromLoHi_128_64x64(yDw2, yDw3).0;
    let (lo_diff, b1) = x_lo.overflowing_sub(y_lo);
    let (hi_tmp, b2) = x_hi.overflowing_sub(y_hi);
    let (hi_diff, b3) = hi_tmp.overflowing_sub(b1 as u128);
    let swap = b2 || b3;

    let mask: u128 = if swap { !0u128 } else { 0 };
    let (new_lo, c) = (lo_diff ^ mask).overflowing_add(mask & 1);
    let new_hi = (hi_diff ^ mask).wrapping_add(c as u128);
    Diff256Swap::from_diff(U256::from_hi_lo(new_hi, new_lo), swap)
}
