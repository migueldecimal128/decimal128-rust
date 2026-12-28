// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The U256 mul family (PrimitiveLayer.md Section 4.2), in the D9 full segment grammar.
// The limb forms (operand-major, ascending per D23) are the uniform-API
// implementations; ops trap where the result must fit. mul_256_128x64 has no core
// consumer (the D21 test), so it is Primitive-interior only (PrimitiveLayer.md Section
// 3.4), consumed by mulPow10_256_256.
//
// In Rust: there is no widening multiply for u128, so full_mul_128x128 builds the
// 128x128->256 product from u64 limbs (overflow-safe: every partial column sum stays
// below 2^66); u64 x u64 -> u128 is just (a as u128) * (b as u128).

use super::u128_arith::fromLoHi_128_64x64;
use super::u256::U256;
use crate::verify::impossible;

const LO64: u128 = 0xFFFF_FFFF_FFFF_FFFF;

/// Correct full-width 128×128→256 product, returned as `(hi, lo)` u128 halves.
#[inline(always)]
fn full_mul_128x128(x: u128, y: u128) -> (u128, u128) {
    let a0 = x as u64 as u128;
    let a1 = (x >> 64) as u64 as u128;
    let b0 = y as u64 as u128;
    let b1 = (y >> 64) as u64 as u128;
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let r0 = (p00 & LO64) as u64;
    let c1 = (p00 >> 64) + (p01 & LO64) + (p10 & LO64);
    let r1 = (c1 & LO64) as u64;
    let c2 = (c1 >> 64) + (p01 >> 64) + (p10 >> 64) + (p11 & LO64);
    let r2 = (c2 & LO64) as u64;
    let c3 = (c2 >> 64) + (p11 >> 64);
    let r3 = c3 as u64;
    let lo = ((r1 as u128) << 64) | (r0 as u128);
    let hi = ((r3 as u128) << 64) | (r2 as u128);
    (hi, lo)
}

/// Returns `x * y`; the result fits in 192 bits by construction.
///
/// Primitive-interior helper (Section 3.4, D21 test): no core consumes it, so it
/// has no limb form and is `internal` -- invisible outside the module.
pub(crate) fn mul_256_128x64(x: u128, y: u64) -> U256 {
    let x_lo = x as u64 as u128;
    let x_hi = (x >> 64) as u64 as u128;
    let yy = y as u128;
    let p0 = x_lo * yy;
    let p1 = x_hi * yy;
    let mid_full = (p0 >> 64) + (p1 & LO64);
    let hi = (p1 >> 64) + (mid_full >> 64);
    // Result fits in 192 bits; dw3 is always 0.
    U256::new(p0 as i64, mid_full as i64, hi as i64, 0)
}

/// Returns the full-width 128*128->256 product.
#[inline(always)]
pub(crate) fn mul_256_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> U256 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    let (hi, lo) = full_mul_128x128(x, y);
    U256::from_hi_lo(hi, lo)
}

/// Primitive-interior typed spelling (§3.4); internal — invisible to core.
#[inline(always)]
pub(crate) fn mul_256_128x128_typed(x: u128, y: u128) -> U256 {
    let (hi, lo) = full_mul_128x128(x, y);
    U256::from_hi_lo(hi, lo)
}

/// Returns `x * y`, trapping if the result exceeds 2^256.
pub(crate) fn mul_256_256x64(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64, y: i64) -> U256 {
    let x0 = xDw0 as u64;
    let x1 = xDw1 as u64;
    let x2 = xDw2 as u64;
    let x3 = xDw3 as u64;
    let yy = y as u64;

    let p0 = (x0 as u128) * (yy as u128);
    let r0 = p0 as u64;

    let p1 = (x1 as u128) * (yy as u128);
    let (r1, c1) = (p1 as u64).overflowing_add((p0 >> 64) as u64);
    let p1_hi = ((p1 >> 64) as u64).wrapping_add(c1 as u64);

    let p2 = (x2 as u128) * (yy as u128);
    let (r2, c2) = (p2 as u64).overflowing_add(p1_hi);
    let p2_hi = ((p2 >> 64) as u64).wrapping_add(c2 as u64);

    let p3 = (x3 as u128) * (yy as u128);
    let (r3, c3) = (p3 as u64).overflowing_add(p2_hi);

    if (p3 >> 64) != 0 || c3 {
        impossible("mul_256_256x64 overflow");
    }
    U256::new(r0 as i64, r1 as i64, r2 as i64, r3 as i64)
}

/// Primitive-interior typed spelling (§3.4); internal — invisible to core.
pub(crate) fn mul_256_256x64_typed(x: U256, y: u64) -> U256 {
    mul_256_256x64(x.dw0, x.dw1, x.dw2, x.dw3, y as i64)
}

/// Returns `x * y`, trapping if the result exceeds 2^256.
pub(crate) fn mul_256_256x128(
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
    let (prod_lo_hi, prod_lo_low) = full_mul_128x128(x_lo, y);
    let (prod_hi_hi, prod_hi_low) = full_mul_128x128(x_hi, y);
    if prod_hi_hi != 0 {
        impossible("mul_256_256x128 overflow");
    }
    let (result_hi, carry) = prod_lo_hi.overflowing_add(prod_hi_low);
    if carry {
        impossible("mul_256_256x128 overflow");
    }
    U256::from_hi_lo(result_hi, prod_lo_low)
}

/// Returns `x * y`, trapping if the result exceeds 2^256.
#[inline(never)]
pub(crate) fn mul_256_256x256(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    yDw0: i64,
    yDw1: i64,
    yDw2: i64,
    yDw3: i64,
) -> U256 {
    let a0 = xDw0 as u64;
    let a1 = xDw1 as u64;
    let a2 = xDw2 as u64;
    let a3 = xDw3 as u64;
    let b0 = yDw0 as u64;
    let b1 = yDw1 as u64;
    let b2 = yDw2 as u64;
    let b3 = yDw3 as u64;

    let mut did_overflow = false;

    // Column 0
    let mut col: u128 = full_product(a0, b0);
    let r0 = col as u64;
    col >>= 64;

    // Column 1
    add_product(a1, b0, &mut col, &mut did_overflow);
    add_product(a0, b1, &mut col, &mut did_overflow);
    let r1 = col as u64;
    col >>= 64;

    // Column 2
    add_product(a2, b0, &mut col, &mut did_overflow);
    add_product(a1, b1, &mut col, &mut did_overflow);
    add_product(a0, b2, &mut col, &mut did_overflow);
    let r2 = col as u64;
    col >>= 64;

    // Column 3
    add_product(a3, b0, &mut col, &mut did_overflow);
    add_product(a2, b1, &mut col, &mut did_overflow);
    add_product(a1, b2, &mut col, &mut did_overflow);
    add_product(a0, b3, &mut col, &mut did_overflow);
    let r3 = col as u64;
    col >>= 64;

    // Columns 4+: anything non-zero here is overflow.
    add_product(a3, b1, &mut col, &mut did_overflow);
    add_product(a2, b2, &mut col, &mut did_overflow);
    add_product(a1, b3, &mut col, &mut did_overflow);
    add_product(a3, b2, &mut col, &mut did_overflow);
    add_product(a2, b3, &mut col, &mut did_overflow);
    add_product(a3, b3, &mut col, &mut did_overflow);

    if did_overflow || col != 0 {
        impossible("mul_256_256x256 overflow");
    }
    U256::new(r0 as i64, r1 as i64, r2 as i64, r3 as i64)
}

/// Primitive-interior typed spelling (§3.4); internal — invisible to core.
pub(crate) fn mul_256_256x128_typed(x: U256, y: u128) -> U256 {
    let (prod_lo_hi, prod_lo_low) = full_mul_128x128(x.lo(), y);
    let (prod_hi_hi, prod_hi_low) = full_mul_128x128(x.hi(), y);
    if prod_hi_hi != 0 {
        impossible("mul_256_256x128 overflow");
    }
    let (result_hi, carry) = prod_lo_hi.overflowing_add(prod_hi_low);
    if carry {
        impossible("mul_256_256x128 overflow");
    }
    U256::from_hi_lo(result_hi, prod_lo_low)
}

#[inline(always)]
fn full_product(a: u64, b: u64) -> u128 {
    (a as u128) * (b as u128)
}

/// acc += a*b in a 128-bit running column; didOverflow records a carry out of
/// the column.
#[inline(always)]
fn add_product(a: u64, b: u64, acc: &mut u128, didOverflow: &mut bool) {
    let p = full_product(a, b);
    let (sum, overflow) = acc.overflowing_add(p);
    *didOverflow = *didOverflow || overflow;
    *acc = sum;
}

/// Primitive-interior typed spelling (§3.4); internal — invisible to core.
#[inline(never)]
pub(crate) fn mul_256_256x256_typed(x: U256, y: U256) -> U256 {
    mul_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1, y.dw2, y.dw3)
}
