// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// 192-bit-dividend (3x3) recipmul divPow10 kernel (DivPow10RecipMul192WorkOrder.md),
// pow10 1..77: divPow10_q128res_256_recipmul (D47) one tier down. When the stripped
// dividend A = x >> (pow10-1) fits 3 limbs (A < 2^191), the reciprocal M also fits 3
// limbs (m3 == 0, by the N=191 gate), so the recip multiply is a 192x192->384 comba --
// 9 64x64 macs instead of the 4x4's 16. Everything else (strip, shift, residue
// classification) is the 256 kernel's tail. Backs the Core div_256_pow10_q128res
// dispatch when bitLen(x) <= 190 + pow10; the tables are in DivPow10RecipMul192Tables.
//
// In Rust: the tail is expressed over the shared U256 shift and compare primitives.

use super::div_pow10_recipmul192_tables::{RMP10_192_M, RMP10_192_S192};
use super::quot128_residue::Quot128Residue;
use super::residue::{RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_HALF, RESIDUE_LT_HALF, Residue};
use super::u256::{U256, shr_256_256, shr1_256_256};
use crate::verify::impossible;

// Full 192x192 -> 384 product, M supplied as its three dwords m0/m1/m2.
// A comba over the 256 kernel's accumulator and mac/emit helpers, 9 macs across
// 6 columns:
//   r0: a0*m0
//   r1: a1*m0 + a0*m1
//   r2: a2*m0 + a1*m1 + a0*m2
//   r3: a2*m1 + a1*m2
//   r4: a2*m2
//   r5: final carry
#[inline(always)]
#[allow(unused_assignments)] // the final emit! clears acc_hi, never re-read
fn mul384_192x192(a: [u64; 3], m: [u64; 3]) -> [u64; 6] {
    // Returns the product as six u64 limbs (r[0] least significant); a comba with a
    // (acc_lo: u128, acc_hi: u64) accumulator. The final emit! clears acc_hi, never
    // re-read.
    let mut acc_lo: u128 = 0;
    let mut acc_hi: u64 = 0;
    let mut r = [0u64; 6];

    macro_rules! mac {
        ($x:expr, $y:expr) => {{
            let prod = ($x as u128) * ($y as u128);
            let (s, ov) = acc_lo.overflowing_add(prod);
            acc_lo = s;
            if ov {
                acc_hi += 1;
            }
        }};
    }
    macro_rules! emit {
        ($idx:expr) => {{
            r[$idx] = acc_lo as u64;
            acc_lo = (acc_lo >> 64) | ((acc_hi as u128) << 64);
            acc_hi = 0;
        }};
    }

    mac!(a[0], m[0]);
    emit!(0);
    mac!(a[1], m[0]);
    mac!(a[0], m[1]);
    emit!(1);
    mac!(a[2], m[0]);
    mac!(a[1], m[1]);
    mac!(a[0], m[2]);
    emit!(2);
    mac!(a[2], m[1]);
    mac!(a[1], m[2]);
    emit!(3);
    mac!(a[2], m[2]);
    emit!(4);
    r[5] = acc_lo as u64;
    r
}

// Dword accessors over the flat RMP10_192_M table: the three dwords of M live at
// [k*3 + 0/1/2] in ascending significance (m3 is implicitly 0 by the N=191 gate).
#[inline(always)]
fn rmp10_192_dw0(k: usize) -> i64 {
    RMP10_192_M[k * 3]
}
#[inline(always)]
fn rmp10_192_dw1(k: usize) -> i64 {
    RMP10_192_M[k * 3 + 1]
}
#[inline(always)]
fn rmp10_192_dw2(k: usize) -> i64 {
    RMP10_192_M[k * 3 + 2]
}

// True iff any of the low `n` bits (0 <= n < 256) of x are set.
#[inline(always)]
fn low_bits_nonzero_192(x: U256, n: i64) -> bool {
    if n <= 0 {
        return false;
    }
    let lo = x.lo();
    let hi = x.hi();
    if n < 128 {
        return (lo & ((1u128 << n) - 1)) != 0;
    }
    if n == 128 {
        return lo != 0;
    }
    lo != 0 || (hi & ((1u128 << (n - 128)) - 1)) != 0
}

/// 3x3 recipmul kernel for x / 10^pow10 when the stripped dividend A = x >>
/// (pow10 - 1) fits 3 limbs (A < 2^191), pow10 1..77. A narrowed sibling of the
/// 4x4 divPow10_q128res_256_recipmul: the reciprocal M also fits 3 limbs, so
/// the reciprocal multiply is a 192*192->384 comba, 9 64*64 macs against the
/// 4x4's 16 (PrimitiveLayer.md D52). Same 128-bit quotient and classified
/// residue. Backs Core's div_256_pow10_q128res dispatch when bitLen(x) <= 190 +
/// pow10.
pub(crate) fn divPow10_q128res_192_recipmul(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    pow10: i64,
) -> Quot128Residue {
    if pow10 > 0 && pow10 <= 77 {
        let k = pow10 as usize;
        let m0 = rmp10_192_dw0(k);
        let m1 = rmp10_192_dw1(k);
        let m2 = rmp10_192_dw2(k);
        let s192 = RMP10_192_S192[k] as i64; // = S192 - 192, in 1..173

        // Strip k-1 low bits (the 2^(k-1) factor of 10^k); track as sticky.
        let sh = pow10 - 1;
        let a = shr_256_256(xDw0, xDw1, xDw2, xDw3, sh);
        let sticky_alfa = low_bits_nonzero_192(U256::new(xDw0, xDw1, xDw2, xDw3), sh);

        // P = A * M  (384-bit), A = a2:a1:a0 (a.dw3 == 0), M = m2:m1:m0.
        let r = mul384_192x192(
            [a.dw0 as u64, a.dw1 as u64, a.dw2 as u64],
            [m0 as u64, m1 as u64, m2 as u64],
        );
        // pHi = r[3..5], pLo = r[0..2], each with a zero top limb (P < 2^383).
        let p_hi = U256::new(r[3] as i64, r[4] as i64, r[5] as i64, 0);
        let p_lo = U256::new(r[0] as i64, r[1] as i64, r[2] as i64, 0);

        // quotPlusRound = P >> S192 = pHi >> s192  (= 2q + roundBit).
        let qpr = shr_256_256(p_hi.dw0, p_hi.dw1, p_hi.dw2, p_hi.dw3, s192);
        let q = shr1_256_256(qpr.dw0, qpr.dw1, qpr.dw2, qpr.dw3);
        let round_bit = (qpr.dw0 & 1) != 0;

        // stickyBeta = (P mod 2^S192) >= M: low s192 bits of pHi nonzero (fraction
        // >= 2^192 > M), else compare the low 192 bits (pLo) against M.
        let high_frac = low_bits_nonzero_192(p_hi, s192);
        let m = U256::new(m0, m1, m2, 0);
        let p_lo_ge_m = p_lo >= m;
        let sticky = sticky_alfa || high_frac || p_lo_ge_m;

        let residue: Residue = if round_bit && sticky {
            RESIDUE_GT_HALF
        } else if round_bit {
            RESIDUE_HALF
        } else if sticky {
            RESIDUE_LT_HALF
        } else {
            RESIDUE_EXACT
        };

        return Quot128Residue::new(q.dw0, q.dw1, residue);
    }
    impossible("divPow10_q128res_192_recipmul: pow10 out of range")
}
