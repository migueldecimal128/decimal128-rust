// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// 256-bit-dividend recipmul divPow10 kernel (PrimitiveLayer.md D47), pow10 1..77,
// returning the 128-bit quotient and a classified residue: divPow10_q128res_128_recipmul
// (D45) one tier up. Strip k-1 low bits (the 2^(k-1) factor of 10^k), multiply the U256
// dividend by the 5^k reciprocal M (<= 256 bits) into a 512-bit product, shift right by
// S = s256 + 256, classify the residue. M = ceil(2^S / 5^k); stripping one bit short of
// 2^k keeps the half-ulp bit as the product LSB. Backs the Core div_256_pow10_q128res
// dispatch for coefficients wider than 128 bits; the tables are in
// DivPow10RecipMul256Tables.
//
// In Rust: native u128 is permitted inside primitive bodies (CrossPlatformArchitecture.md
// Section 4.6); M is two u128 limbs mHi:mLo.

use super::div_pow10_recipmul256_tables::{RMP10_256_M, RMP10_256_S256};
use super::quot128_residue::Quot128Residue;
use super::residue::{RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_HALF, RESIDUE_LT_HALF, Residue};
use super::u128::U128;
use super::u256::U256;
use crate::verify::impossible;

// Full 256x256 -> 512 product, M supplied as its two 128-bit limbs. A comba
// whose column accumulator never loses the carry of up to four 64x64 products:
// columns 0..3 of a 4-limb M = A*Mlo, columns 4..7 = A*Mhi, summed in place.
#[inline(always)]
#[allow(unused_assignments)] // the final emit! clears acc_hi, never re-read
fn mul512_256x256(a: [u64; 4], m: [u64; 4]) -> [u64; 8] {
    // Returns the product as eight u64 limbs (r[0] least significant); a comba with
    // a (acc_lo: u128, acc_hi: u64) accumulator. The final emit! clears acc_hi,
    // never re-read.
    let mut acc_lo: u128 = 0;
    let mut acc_hi: u64 = 0;
    let mut r = [0u64; 8];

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
    mac!(a[3], m[0]);
    mac!(a[2], m[1]);
    mac!(a[1], m[2]);
    mac!(a[0], m[3]);
    emit!(3);
    mac!(a[3], m[1]);
    mac!(a[2], m[2]);
    mac!(a[1], m[3]);
    emit!(4);
    mac!(a[3], m[2]);
    mac!(a[2], m[3]);
    emit!(5);
    mac!(a[3], m[3]);
    emit!(6);
    r[7] = acc_lo as u64;
    r
}

// Dword accessors over the single interleaved RMP10_256_M table (D50); dw0..dw3
// are the four 64-bit dwords of M in ascending significance. Mirrors
// pow10_256_dw*.
#[inline(always)]
fn rmp10_256_dw0(k: i64) -> i64 {
    // Storage: M for index k is the u128 pair (M[k<<1], M[(k<<1)|1]); dw0/dw1 are
    // the low-128 halves, dw2/dw3 the high-128 halves.
    RMP10_256_M[(k << 1) as usize] as i64
}
#[inline(always)]
fn rmp10_256_dw1(k: i64) -> i64 {
    (RMP10_256_M[(k << 1) as usize] >> 64) as i64
}
#[inline(always)]
fn rmp10_256_dw2(k: i64) -> i64 {
    RMP10_256_M[((k << 1) | 1) as usize] as i64
}
#[inline(always)]
fn rmp10_256_dw3(k: i64) -> i64 {
    (RMP10_256_M[((k << 1) | 1) as usize] >> 64) as i64
}

// True iff any of the low `n` bits (0 <= n < 256) of x are set.
#[inline(always)]
fn low_bits_nonzero_256(x: U256, n: i64) -> bool {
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

/// Single reciprocal-multiply kernel for x / 10^pow10 (256-bit dividend,
/// coefficient above 128 bits), pow10 1..77, returning the 128-bit quotient and
/// the classified residue. One 256*256->512 multiply plus a shift, uniform
/// across the whole range (PrimitiveLayer.md D47). Backs Core's
/// div_256_pow10_q128res dispatch when the high half is nonzero.
pub(crate) fn divPow10_q128res_256_recipmul(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    pow10: i64,
) -> Quot128Residue {
    if pow10 > 0 && pow10 <= 77 {
        let k = pow10 as usize;
        let m0 = rmp10_256_dw0(pow10);
        let m1 = rmp10_256_dw1(pow10);
        let m2 = rmp10_256_dw2(pow10);
        let m3 = rmp10_256_dw3(pow10);
        // M = m_hi:m_lo, reconstructed from the four ascending dwords.
        let m_lo = (m0 as u64 as u128) | ((m1 as u64 as u128) << 64);
        let m_hi = (m2 as u64 as u128) | ((m3 as u64 as u128) << 64);
        let s256 = RMP10_256_S256[k] as u32; // = S - 256, in 0..127

        let x_lo = ((xDw1 as u64 as u128) << 64) | (xDw0 as u64 as u128);
        let x_hi = ((xDw3 as u64 as u128) << 64) | (xDw2 as u64 as u128);

        // Strip k-1 low bits (the 2^(k-1) factor of 10^k); track as sticky.
        // k-1 in 0..76 (< 128), so this is a single cross-limb funnel shift.
        let sh = (pow10 - 1) as u32;
        let (a_lo, a_hi) = if sh == 0 {
            (x_lo, x_hi)
        } else {
            ((x_lo >> sh) | (x_hi << (128 - sh)), x_hi >> sh)
        };
        let sticky_alfa = low_bits_nonzero_256(U256::new(xDw0, xDw1, xDw2, xDw3), sh as i64);

        // P = A * M  (512-bit), A = a_hi:a_lo, M = m_hi:m_lo.
        let r = mul512_256x256(
            [
                a_lo as u64,
                (a_lo >> 64) as u64,
                a_hi as u64,
                (a_hi >> 64) as u64,
            ],
            [m0 as u64, m1 as u64, m2 as u64, m3 as u64],
        );
        let p_lo_lo = (r[0] as u128) | ((r[1] as u128) << 64);
        let p_lo_hi = (r[2] as u128) | ((r[3] as u128) << 64);
        let p_hi_lo = (r[4] as u128) | ((r[5] as u128) << 64);
        let p_hi_hi = (r[6] as u128) | ((r[7] as u128) << 64);

        // quotPlusRound = P >> S = pHi >> s256  (= 2q + roundBit, < 2^129).
        let (qpr_lo, qpr_hi) = if s256 == 0 {
            (p_hi_lo, p_hi_hi)
        } else {
            (
                (p_hi_lo >> s256) | (p_hi_hi << (128 - s256)),
                p_hi_hi >> s256,
            )
        };
        // q = quotPlusRound >> 1; q fits 128 bits (the q128res contract).
        let q = (qpr_lo >> 1) | (qpr_hi << 127);
        let round_bit = (qpr_lo & 1) != 0;

        // stickyBeta = (P mod 2^S) >= M, without a 512-bit compare:
        //   low s256 bits of pHi nonzero  ->  fraction >= 2^256 > M
        //   else compare the low 256 bits (pLo) against M (= m_hi:m_lo).
        let p_hi = U256::new(r[4] as i64, r[5] as i64, r[6] as i64, r[7] as i64);
        let high_frac = low_bits_nonzero_256(p_hi, s256 as i64);
        let p_lo_ge_m = (p_lo_hi > m_hi) || (p_lo_hi == m_hi && p_lo_lo >= m_lo);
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

        return Quot128Residue::from_quot(U128(q), residue);
    }
    impossible("divPow10_q128res_256_recipmul: pow10 out of range")
}
