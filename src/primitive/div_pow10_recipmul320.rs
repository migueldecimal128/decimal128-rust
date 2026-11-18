// 320-bit-dividend recipmul divPow10 kernel for the D48 domain
// (D48RustWorkOrder.md Phase 1; Swift DivPow10RecipMul320.swift, C
// DivPow10RecipMul320.c). The 256-bit kernel (D47) one tier up: strip k-1 low
// bits (the 2^(k-1) factor of 10^k), multiply by the 5^k reciprocal
// M = ceil(2^S / 5^k) (<= 320 bits, five dwords) with the 5x5 comba, take
// P >> S = 2q + roundBit, and classify the residue from the product bits.
// Contract: 1 <= k <= 96, x < 10^96 (every D48 intermediate). Tables in
// div_pow10_recipmul320_tables.rs (generated).
//
// The fixed-k entries (_48, _47, _1) call the #[inline(always)] body with a
// literal k, so the table reads, the shift amounts and the limb selection fold
// at compile time (R-7; checked in the release disassembly).

use super::div_pow10_recipmul320_tables::{RMP10_320_BCE, RMP10_320_M, RMP10_320_S};
use super::quot320::Quot320Residue;
use super::residue::{RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_HALF, RESIDUE_LT_HALF};
use super::u320::{U320, lowBitsNonZero_320, shr_320_320};
use super::u320_mul::mulWide_640_320x320;
use super::u320_pow10::cmp_int_320_pow10;

/// The 320-bit-dividend recipmul divPow10 kernel for the D48 domain: x / 10^k
/// with the residue of the discarded digits. Contract: 1 <= k <= 96, x < 10^96
/// (every D48 intermediate).
pub(crate) fn divPow10_q320res_320_recipmul(x: U320, k: i64) -> Quot320Residue {
    recipmul320(x, k)
}

// Fixed-k entry points for d48_finalize_320's common drops: a 95-96-digit
// product loses 47 or 48 digits, a 49-digit quotient 1. With k a constant, the
// table reads, the shift amounts and the limb selection fold at compile time.
pub(crate) fn divPow10_q320res_320_recipmul_48(x: U320) -> Quot320Residue {
    recipmul320(x, 48)
}

pub(crate) fn divPow10_q320res_320_recipmul_47(x: U320) -> Quot320Residue {
    recipmul320(x, 47)
}

pub(crate) fn divPow10_q320res_320_recipmul_1(x: U320) -> Quot320Residue {
    recipmul320(x, 1)
}

#[inline(always)]
fn recipmul320(x: U320, k: i64) -> Quot320Residue {
    verify!("", (k >= 1) && (k <= 96));
    verify!("x >= 10^96", cmp_int_320_pow10(x, 96) < 0);
    let kk = (k & RMP10_320_BCE) as usize;
    let b = kk * 5;
    let m = U320::new(
        RMP10_320_M[b],
        RMP10_320_M[b + 1],
        RMP10_320_M[b + 2],
        RMP10_320_M[b + 3],
        RMP10_320_M[b + 4],
    );
    let s = RMP10_320_S[kk] as i64;
    verify!("", (s >= 322) && (s <= 447)); // gen_recipmul320: S - 320 in 2..127

    // Strip k-1 low bits (the 2^(k-1) factor of 10^k); track them as sticky.
    let a = shr_320_320(x, k - 1);
    let sticky_alfa = lowBitsNonZero_320(x, k - 1);

    // P = A * M (640-bit), P >> S = pHi >> (S - 320) = 2q + roundBit: q is pHi
    // shifted one bit further, and the round bit is bit S - 320 of pHi (S - 320
    // is 2..127, so it is in limb 0 or 1).
    let (p_lo, p_hi) = mulWide_640_320x320(a, m);
    let sh = s - 320;
    let q = shr_320_320(p_hi, sh + 1);
    let round_limb = if sh < 64 {
        p_hi.dw0 as u64
    } else {
        p_hi.dw1 as u64
    };
    let round_bit = ((round_limb >> (sh & 63)) & 1) != 0;

    // stickyBeta = (P mod 2^S) >= M, without a 640-bit compare: high fraction
    // bits (pHi mod 2^(S-320)) nonzero -> >= 2^320 > M; else compare pLo with M.
    let sticky_beta = lowBitsNonZero_320(p_hi, sh) || (p_lo >= m);
    let sticky = sticky_alfa || sticky_beta;

    let residue = if round_bit && sticky {
        RESIDUE_GT_HALF
    } else if round_bit {
        RESIDUE_HALF
    } else if sticky {
        RESIDUE_LT_HALF
    } else {
        RESIDUE_EXACT
    };
    Quot320Residue::new(q, residue)
}

/// x / 10^k with the residue of the discarded digits, 0 <= k <= 96, x < 10^96.
pub(crate) fn divPow10_q320res(x: U320, k: i64) -> Quot320Residue {
    if k == 0 {
        return Quot320Residue::new(x, RESIDUE_EXACT);
    }
    divPow10_q320res_320_recipmul(x, k)
}

/// As divPow10_q320res, but any k >= 0: beyond 96 the quotient is 0 and x
/// (< 10^96 <= 10^(k-1)) is under half a unit unless it is zero.
pub(crate) fn divPow10_checked_q320res(x: U320, k: i64) -> Quot320Residue {
    verify!("", k >= 0);
    if k <= 96 {
        return divPow10_q320res(x, k);
    }
    Quot320Residue::new(
        U320::zero(),
        if x.is_zero() {
            RESIDUE_EXACT
        } else {
            RESIDUE_LT_HALF
        },
    )
}
