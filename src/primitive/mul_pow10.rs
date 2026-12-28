// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The mulPow10 family (PrimitiveLayer.md D4): multiply by 10^pow10, table-driven over
// the POW10 store (10^0..10^38 as two-dword entries, 10^39..10^77 as four-dword
// entries read through pow10_256_dw0..3), dispatching by result width and operand
// magnitude, and trapping where the result must fit. The Int exponent operand is
// implied by the op name.
//
// In Rust: one fused form survives, fusedMulPow10Add_256_256x64, a platform-local
// helper for U256.from (PrimitiveLayer.md Section 3.4).

use super::calc_bit_len_digit_len::digitLen_int_256;
use super::primitive_tables::{
    pow10_128_dw0, pow10_128_dw1, pow10_256_dw0, pow10_256_dw1, pow10_256_dw2, pow10_256_dw3,
};
use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;
use super::u256::U256;
use super::u256_mul::{
    mul_256_128x64, mul_256_128x128, mul_256_128x128_typed, mul_256_256x64, mul_256_256x64_typed,
    mul_256_256x128, mul_256_256x128_typed, mul_256_256x256_typed,
};
use crate::verify::{demand, impossible};

/// Returns the low 128 bits of `x * 10^pow10` (wrapping).
#[inline(always)]
pub(crate) fn mulPow10_128_128(xDw0: i64, xDw1: i64, pow10: i64) -> U128 {
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let p = fromLoHi_128_64x64(pow10_128_dw0(pow10), pow10_128_dw1(pow10)).0;
    U128(x.wrapping_mul(p))
}

/// Primitive-interior typed spelling (§3.4); internal — invisible to core.
#[inline(always)]
pub(crate) fn mulPow10_128_128_typed(x: U128, pow10: i64) -> U128 {
    let p = fromLoHi_128_64x64(pow10_128_dw0(pow10), pow10_128_dw1(pow10)).0;
    U128(x.0.wrapping_mul(p))
}

/// Returns `x * 10^pow10` as a U256, trapping where the result must fit.
pub(crate) fn mulPow10_256_128(xDw0: i64, xDw1: i64, pow10: i64) -> U256 {
    if pow10 <= 38 {
        mul_256_128x128(xDw0, xDw1, pow10_128_dw0(pow10), pow10_128_dw1(pow10))
    } else if pow10 <= 77 {
        let b = pow10 - 39;
        mul_256_256x128(
            pow10_256_dw0(b),
            pow10_256_dw1(b),
            pow10_256_dw2(b),
            pow10_256_dw3(b),
            xDw0,
            xDw1,
        )
    } else {
        impossible("mulPow10: pow10 exceeds maximum of 77")
    }
}

/// Returns `x * 10^pow10`, trapping where the result must fit.
#[inline(never)]
pub(crate) fn mulPow10_256_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64, pow10: i64) -> U256 {
    let x = U256::new(xDw0, xDw1, xDw2, xDw3);
    if pow10 <= 0 {
        demand("", pow10 >= 0);
        return x;
    }
    if pow10 <= 19 {
        let p64 = pow10_128_dw0(pow10) as u64;
        if x.hi() == 0 {
            return mul_256_128x64(x.lo(), p64);
        }
        return mul_256_256x64_typed(x, p64);
    }
    if pow10 <= 38 {
        let p128 = fromLoHi_128_64x64(pow10_128_dw0(pow10), pow10_128_dw1(pow10)).0;
        if x.hi() == 0 {
            return mul_256_128x128_typed(x.lo(), p128);
        }
        return mul_256_256x128_typed(x, p128);
    }
    if pow10 <= 77 {
        let b = pow10 - 39;
        let p256 = U256::new(
            pow10_256_dw0(b),
            pow10_256_dw1(b),
            pow10_256_dw2(b),
            pow10_256_dw3(b),
        );
        if x.hi() == 0 {
            let lo128 = x.lo();
            if (lo128 >> 64) == 0 {
                return mul_256_256x64_typed(p256, lo128 as u64);
            }
            return mul_256_256x128_typed(p256, lo128);
        }
        return mul_256_256x256_typed(x, p256);
    }
    impossible("mulPow10: pow10 exceeds maximum of 77")
}

// MARK: - Fused add (digit accumulation)
//
// Swift platform-local helper (§3.4); sole consumer is U256.from's 19-digit-chunk
// accumulation. Hand-interleaves the limb products with the addend's carry chain.

/// Returns `x * 10^pow10 + addend`, interleaving the limb products with
/// the addend's carry chain. Preconditions: pow10 in [0, 19], result
/// fits 77 digits.
pub(crate) fn fusedMulPow10Add_256_256x64(x: U256, pow10: i64, addend: u64) -> U256 {
    demand(
        "fusedMulPow10Add: pow10 outside [0, 19]",
        pow10 >= 0 && pow10 <= 19,
    );
    demand(
        "overflows 77 digits",
        digitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3) + pow10 <= 77,
    );
    let y = pow10_128_dw0(pow10) as u64; // 10^pow10 < 2^64

    // Split x into four 64-bit limbs, low-to-high.
    let a0 = x.lo() as u64;
    let a1 = (x.lo() >> 64) as u64;
    let a2 = x.hi() as u64;
    let a3 = (x.hi() >> 64) as u64;

    // Four 64x64->128 partial products.
    let p0 = (a0 as u128) * (y as u128);
    let p1 = (a1 as u128) * (y as u128);
    let p2 = (a2 as u128) * (y as u128);
    let p3 = (a3 as u128) * (y as u128);
    let (h0, l0) = ((p0 >> 64) as u64, p0 as u64);
    let (h1, l1) = ((p1 >> 64) as u64, p1 as u64);
    let (h2, l2) = ((p2 >> 64) as u64, p2 as u64);
    let l3 = p3 as u64;
    // By the no-overflow precondition, a3*y has no high limb.
    verify!("", (p3 >> 64) == 0);

    // Limb 0: l0 + addend. Carry-out is 0 or 1.
    let (r0, c0a) = l0.overflowing_add(addend);
    let c0 = c0a as u64;

    // Limb 1: h0 + l1 + c0. Carry-out is 0, 1, or 2.
    let (r1t, c1a) = h0.overflowing_add(l1);
    let (r1, c1b) = r1t.overflowing_add(c0);
    let c1 = (c1a as u64).wrapping_add(c1b as u64);

    // Limb 2: h1 + l2 + c1. Carry-out is 0, 1, or 2.
    let (r2t, c2a) = h1.overflowing_add(l2);
    let (r2, c2b) = r2t.overflowing_add(c1);
    let c2 = (c2a as u64).wrapping_add(c2b as u64);

    // Limb 3: h2 + l3 + c2. No carry-out by precondition.
    let (r3t, _c3a) = h2.overflowing_add(l3);
    let (r3, _c3b) = r3t.overflowing_add(c2);
    verify!("", !_c3a && !_c3b);

    let lo128 = ((r1 as u128) << 64) | (r0 as u128);
    let hi128 = ((r3 as u128) << 64) | (r2 as u128);
    U256::from_hi_lo(hi128, lo128)
}
