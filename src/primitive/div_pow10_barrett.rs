// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The 128- and 256-bit exact-remainder Barrett pow10 unit (D20). Divides a U128 or U256
// by 10^k (k in 1..BARRETT_POW10_MAX), returning the full quotient and the exact 64-bit
// remainder. 10^k = 2^k * 5^k: the 2^k part is a shift, the 5^k part is Barrett
// reduction over the tabulated reciprocals. The residue-classifying entries (D42) wrap
// these for the Core divPow10 dispatch.
//
// In Rust: the kernels work in u64 (matching Swift's unsigned interiors); the
// barrettStep dividend chunks are passed through as bit patterns (as i64).

use super::barrett_step::divRem_q64r64_64x64x64_mu_barrettStep as bstep;
use super::calc_bit_len_digit_len::bitLen_int_256;
use super::primitive_tables::{MASK32L, MASK54L, pow5_64};
use super::quot128_rem64::Quot128Rem64;
use super::quot128_residue::Quot128Residue;
use super::quot256_rem64::Quot256Rem64;
use super::quot256_residue::Quot256Residue;
use super::residue::residueFromRemainderPow10_64;
use super::u128::U128;
use super::u128_arith::{fromLoHi_128_64x64, isZero_bool_128, shr_128_128};
use super::u256::{U256, shr_256_256};
use crate::verify::impossible;

/// Largest pow10/pow5 covered by the mu table.
pub(crate) const BARRETT_POW10_MAX: i64 = 13;

/// Precomputed Barrett mu values: `mu[i] = floor(2^64 / 5^i)` for `i in 1..14`.
/// Index 0 is unused.
pub(crate) const BARRETT_POW5_MU: [u64; 14] = [
    0, // i = 0 (unused)
    3_689_348_814_741_910_323,
    737_869_762_948_382_064,
    147_573_952_589_676_412,
    29_514_790_517_935_282,
    5_902_958_103_587_056,
    1_180_591_620_717_411,
    236_118_324_143_482,
    47_223_664_828_696,
    9_444_732_965_739,
    1_888_946_593_147,
    377_789_318_629,
    75_557_863_725,
    15_111_572_745,
];

// MARK: - 128-bit Barrett pow10 entry

/// Computes `x / 10^pow10` and returns the exact remainder.
///
/// Strategy: `10 = 2 * 5`, so dividing by `10^k` = dividing by `2^k` then by `5^k`.
/// The `2^k` part is a shift; the `5^k` part uses Barrett reduction.
pub(crate) fn divPow10_q128r64_128_barrett(xDw0: i64, xDw1: i64, pow10: i64) -> Quot128Rem64 {
    verify!("", pow10 >= 1);
    verify!("", pow10 <= BARRETT_POW10_MAX);
    let lo_bits = (xDw0 as u64) & ((1u64 << pow10) - 1);
    let x_shifted = shr_128_128(xDw0, xDw1, pow10);
    let qr = barrett_128_pow5_q128r64(x_shifted, pow10);
    let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let remainder5 = qr.remDw0 as u64;
    let remainder10 = (remainder5 << pow10).wrapping_add(lo_bits);
    Quot128Rem64::from_quot_rem(q, remainder10)
}

/// Primitive-interior typed spelling (§3.4); internal — invisible to core.
#[inline(always)]
pub(crate) fn divPow10_q128r64_128_barrett_typed(x: U128, pow10: i64) -> Quot128Rem64 {
    divPow10_q128r64_128_barrett(x.dw0(), x.dw1(), pow10)
}

/// Computes `x / 5^pow5` using Barrett reduction. Specialized by `pow5` and
/// dividend bit length.
#[inline(always)]
fn barrett_128_pow5_q128r64(x: U128, pow5: i64) -> Quot128Rem64 {
    verify!("", (pow5 >= 1) && (pow5 <= BARRETT_POW10_MAX));
    let denom = pow5_64(pow5);
    let mu = BARRETT_POW5_MU[pow5 as usize] as i64;
    barrett_128_32_mu_q128r64(x.dw0(), x.dw1(), denom, mu)
}

// MARK: - 32-bit chunk kernel (shared with the 256-bit side)

/// 32-bit chunk kernel: divides a 128-bit dividend by denom (a tabulated 5^k,
/// with its reciprocal mu), three Barrett steps folding the high dword and the
/// two 32-bit halves of the low dword, high to low. Shared with the 256-bit
/// chunk ladder.
fn barrett_128_32_mu_q128r64(xDw0: i64, xDw1: i64, denom: i64, mu: i64) -> Quot128Rem64 {
    let dw0 = xDw0 as u64;
    let dw1 = xDw1 as u64;
    let dwa = dw0 & MASK32L;
    let dwb = dw0 >> 32;
    let dwg = dw1;

    let qrg = bstep(dwg as i64, denom, mu);
    let (qg, rg) = (qrg.quotDw0 as u64, qrg.remDw0 as u64);
    let qrb = bstep(((rg << 32) | dwb) as i64, denom, mu);
    let (qb, rb) = (qrb.quotDw0 as u64, qrb.remDw0 as u64);
    let qra = bstep(((rb << 32) | dwa) as i64, denom, mu);
    let (qa, ra) = (qra.quotDw0 as u64, qra.remDw0 as u64);

    let q1 = qg;
    let q0 = (qb << 32) | qa;
    Quot128Rem64::from_quot_rem(U128(((q1 as u128) << 64) | (q0 as u128)), ra)
}

// MARK: - Residue-classifying entries (D42)

/// `x / 10^pow10` (128-bit dividend): quotient + classified residue.
pub(crate) fn divPow10_q128res_128_barrett(xDw0: i64, xDw1: i64, pow10: i64) -> Quot128Residue {
    let qr = divPow10_q128r64_128_barrett(xDw0, xDw1, pow10);
    let residue = residueFromRemainderPow10_64(qr.remDw0, pow10);
    Quot128Residue::new(qr.quotDw0, qr.quotDw1, residue)
}

/// `x / 10^pow10` (256-bit dividend): 256-bit quotient + classified residue.
pub(crate) fn divPow10_q256res_256_barrett(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    pow10: i64,
) -> Quot256Residue {
    let qr = divPow10_q256r64_256_barrett(xDw0, xDw1, xDw2, xDw3, pow10);
    let residue = residueFromRemainderPow10_64(qr.remDw0, pow10);
    Quot256Residue::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3, residue)
}

// MARK: - 256-bit Barrett pow10 entry, width dispatch, and chunk ladder (D20)

/// Computes `x / 10^pow10` (256-bit dividend) and returns the exact remainder.
///
/// Strategy: `10 = 2 * 5`, so dividing by `10^k` = dividing by `2^k` then by `5^k`.
/// The `2^k` part is a shift; the `5^k` part uses Barrett reduction.
pub(crate) fn divPow10_q256r64_256_barrett(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    pow10: i64,
) -> Quot256Rem64 {
    verify!("", (pow10 >= 1) && (pow10 <= BARRETT_POW10_MAX));
    let lo_bits = xDw0 & ((1i64 << pow10) - 1);
    let x_shifted = shr_256_256(xDw0, xDw1, xDw2, xDw3, pow10);
    let qr = barrett_256_pow5_q256r64(x_shifted, pow10);
    let remainder5 = qr.remDw0;
    let remainder10 = (remainder5 << pow10) + lo_bits;
    Quot256Rem64::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3, remainder10)
}

/// Computes `x / 5^pow5` using Barrett reduction. Specialized by `pow5` and
/// dividend bit length.
fn barrett_256_pow5_q256r64(x: U256, pow5: i64) -> Quot256Rem64 {
    verify!("", (pow5 >= 1) && (pow5 <= BARRETT_POW10_MAX));
    let denom = pow5_64(pow5);
    let mu = BARRETT_POW5_MU[pow5 as usize] as i64;
    let x_bit_len = bitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3);

    if x_bit_len <= 64 {
        return barrett_64_64_mu_q256r64(x.dw0, denom, mu);
    }
    if pow5 <= 4 {
        // Small powers of 5: 54-bit chunks fit (5^4 = 625 leaves headroom).
        if x_bit_len <= 118 {
            return barrett_118_54_mu_q256r64(x, denom, mu);
        }
        if x_bit_len <= 172 {
            return barrett_172_54_mu_q256r64(x, denom, mu);
        }
        if x_bit_len <= 226 {
            return barrett_226_54_mu_q256r64(x, denom, mu);
        }
        return barrett_256_54_mu_q256r64(x, denom, mu);
    }
    // Larger pow5 (>= 5): shrink to 32-bit chunks.
    if x_bit_len <= 128 {
        return barrett_128_32_mu_q256r64(U128(x.lo()), denom, mu);
    }
    if x_bit_len <= 192 {
        return barrett_192_32_mu_q256r64(x, denom, mu);
    }
    barrett_256_32_mu_q256r64(x, denom, mu)
}

// MARK: - Kernel: 64-bit dividend

#[inline(always)]
fn barrett_64_64_mu_q256r64(dw0: i64, denom: i64, mu: i64) -> Quot256Rem64 {
    let qr0 = bstep(dw0, denom, mu);
    Quot256Rem64::new(qr0.quotDw0, 0, 0, 0, qr0.remDw0)
}

// MARK: - 32-bit chunk kernels

fn barrett_128_32_mu_q256r64(x: U128, denom: i64, mu: i64) -> Quot256Rem64 {
    let qr = barrett_128_32_mu_q128r64(x.dw0(), x.dw1(), denom, mu);
    Quot256Rem64::new(qr.quotDw0, qr.quotDw1, 0, 0, qr.remDw0)
}

fn barrett_192_32_mu_q256r64(x: U256, denom: i64, mu: i64) -> Quot256Rem64 {
    let d0 = x.dw0 as u64;
    let d1 = x.dw1 as u64;
    let dwa = d0 & MASK32L;
    let dwb = d0 >> 32;
    let dwc = d1 & MASK32L;
    let dwd = d1 >> 32;
    let dwg = x.dw2 as u64;

    let qrg = bstep(dwg as i64, denom, mu);
    let (qg, rg) = (qrg.quotDw0 as u64, qrg.remDw0 as u64);
    let qrd = bstep(((rg << 32) | dwd) as i64, denom, mu);
    let (qd, rd) = (qrd.quotDw0 as u64, qrd.remDw0 as u64);
    let qrc = bstep(((rd << 32) | dwc) as i64, denom, mu);
    let (qc, rc) = (qrc.quotDw0 as u64, qrc.remDw0 as u64);
    let qrb = bstep(((rc << 32) | dwb) as i64, denom, mu);
    let (qb, rb) = (qrb.quotDw0 as u64, qrb.remDw0 as u64);
    let qra = bstep(((rb << 32) | dwa) as i64, denom, mu);
    let (qa, ra) = (qra.quotDw0 as u64, qra.remDw0 as u64);

    let q2 = qg;
    let q1 = (qd << 32) | qc;
    let q0 = (qb << 32) | qa;
    Quot256Rem64::new(q0 as i64, q1 as i64, q2 as i64, 0, ra as i64)
}

fn barrett_256_32_mu_q256r64(x: U256, denom: i64, mu: i64) -> Quot256Rem64 {
    let d0 = x.dw0 as u64;
    let d1 = x.dw1 as u64;
    let d2 = x.dw2 as u64;
    let dwa = d0 & MASK32L;
    let dwb = d0 >> 32;
    let dwc = d1 & MASK32L;
    let dwd = d1 >> 32;
    let dwe = d2 & MASK32L;
    let dwf = d2 >> 32;
    let dwg = x.dw3 as u64;

    let qrg = bstep(dwg as i64, denom, mu);
    let (qg, rg) = (qrg.quotDw0 as u64, qrg.remDw0 as u64);
    let qrf = bstep(((rg << 32) | dwf) as i64, denom, mu);
    let (qf, rf) = (qrf.quotDw0 as u64, qrf.remDw0 as u64);
    let qre = bstep(((rf << 32) | dwe) as i64, denom, mu);
    let (qe, re) = (qre.quotDw0 as u64, qre.remDw0 as u64);
    let qrd = bstep(((re << 32) | dwd) as i64, denom, mu);
    let (qd, rd) = (qrd.quotDw0 as u64, qrd.remDw0 as u64);
    let qrc = bstep(((rd << 32) | dwc) as i64, denom, mu);
    let (qc, rc) = (qrc.quotDw0 as u64, qrc.remDw0 as u64);
    let qrb = bstep(((rc << 32) | dwb) as i64, denom, mu);
    let (qb, rb) = (qrb.quotDw0 as u64, qrb.remDw0 as u64);
    let qra = bstep(((rb << 32) | dwa) as i64, denom, mu);
    let (qa, ra) = (qra.quotDw0 as u64, qra.remDw0 as u64);

    let q3 = qg;
    let q2 = (qf << 32) | qe;
    let q1 = (qd << 32) | qc;
    let q0 = (qb << 32) | qa;
    Quot256Rem64::new(q0 as i64, q1 as i64, q2 as i64, q3 as i64, ra as i64)
}

// MARK: - 54-bit chunk kernels (small pow5)

fn barrett_118_54_mu_q256r64(x: U256, denom: i64, mu: i64) -> Quot256Rem64 {
    let d0 = x.dw0 as u64;
    let d1 = x.dw1 as u64;
    let dwa = d0 & MASK54L;
    let dwg = (d1 << 10) | (d0 >> 54);

    let qrg = bstep(dwg as i64, denom, mu);
    let (qg, rg) = (qrg.quotDw0 as u64, qrg.remDw0 as u64);
    let qra = bstep(((rg << 54) | dwa) as i64, denom, mu);
    let (qa, ra) = (qra.quotDw0 as u64, qra.remDw0 as u64);

    let q1 = qg >> 10;
    let q0 = (qg << 54) | qa;
    Quot256Rem64::new(q0 as i64, q1 as i64, 0, 0, ra as i64)
}

fn barrett_172_54_mu_q256r64(x: U256, denom: i64, mu: i64) -> Quot256Rem64 {
    let d0 = x.dw0 as u64;
    let d1 = x.dw1 as u64;
    let d2 = x.dw2 as u64;
    let dwa = d0 & MASK54L;
    let dwb = ((d1 << 10) | (d0 >> 54)) & MASK54L;
    let dwg = (d2 << 20) | (d1 >> 44);

    let qrg = bstep(dwg as i64, denom, mu);
    let (qg, rg) = (qrg.quotDw0 as u64, qrg.remDw0 as u64);
    let qrb = bstep(((rg << 54) | dwb) as i64, denom, mu);
    let (qb, rb) = (qrb.quotDw0 as u64, qrb.remDw0 as u64);
    let qra = bstep(((rb << 54) | dwa) as i64, denom, mu);
    let (qa, ra) = (qra.quotDw0 as u64, qra.remDw0 as u64);

    let q2 = qg >> 20;
    let q1 = (qg << 44) | (qb >> 10);
    let q0 = (qb << 54) | qa;
    Quot256Rem64::new(q0 as i64, q1 as i64, q2 as i64, 0, ra as i64)
}

fn barrett_226_54_mu_q256r64(x: U256, denom: i64, mu: i64) -> Quot256Rem64 {
    let d0 = x.dw0 as u64;
    let d1 = x.dw1 as u64;
    let d2 = x.dw2 as u64;
    let d3 = x.dw3 as u64;
    let dwa = d0 & MASK54L;
    let dwb = ((d1 << 10) | (d0 >> 54)) & MASK54L;
    let dwc = ((d2 << 20) | (d1 >> 44)) & MASK54L;
    let dwg = (d3 << 30) | (d2 >> 34);

    let qrg = bstep(dwg as i64, denom, mu);
    let (qg, rg) = (qrg.quotDw0 as u64, qrg.remDw0 as u64);
    let qrc = bstep(((rg << 54) | dwc) as i64, denom, mu);
    let (qc, rc) = (qrc.quotDw0 as u64, qrc.remDw0 as u64);
    let qrb = bstep(((rc << 54) | dwb) as i64, denom, mu);
    let (qb, rb) = (qrb.quotDw0 as u64, qrb.remDw0 as u64);
    let qra = bstep(((rb << 54) | dwa) as i64, denom, mu);
    let (qa, ra) = (qra.quotDw0 as u64, qra.remDw0 as u64);

    let q3 = qg >> 30;
    let q2 = (qg << 34) | (qc >> 20);
    let q1 = (qc << 44) | (qb >> 10);
    let q0 = (qb << 54) | qa;
    Quot256Rem64::new(q0 as i64, q1 as i64, q2 as i64, q3 as i64, ra as i64)
}

fn barrett_256_54_mu_q256r64(x: U256, denom: i64, mu: i64) -> Quot256Rem64 {
    let d0 = x.dw0 as u64;
    let d1 = x.dw1 as u64;
    let d2 = x.dw2 as u64;
    let d3 = x.dw3 as u64;
    let dwa = d0 & MASK54L;
    let dwb = ((d1 << 10) | (d0 >> 54)) & MASK54L;
    let dwc = ((d2 << 20) | (d1 >> 44)) & MASK54L;
    let dwd = ((d3 << 30) | (d2 >> 34)) & MASK54L;
    let dwg = d3 >> 24;

    let qrg = bstep(dwg as i64, denom, mu);
    let (qg, rg) = (qrg.quotDw0 as u64, qrg.remDw0 as u64);
    let qrd = bstep(((rg << 54) | dwd) as i64, denom, mu);
    let (qd, rd) = (qrd.quotDw0 as u64, qrd.remDw0 as u64);
    let qrc = bstep(((rd << 54) | dwc) as i64, denom, mu);
    let (qc, rc) = (qrc.quotDw0 as u64, qrc.remDw0 as u64);
    let qrb = bstep(((rc << 54) | dwb) as i64, denom, mu);
    let (qb, rb) = (qrb.quotDw0 as u64, qrb.remDw0 as u64);
    let qra = bstep(((rb << 54) | dwa) as i64, denom, mu);
    let (qa, ra) = (qra.quotDw0 as u64, qra.remDw0 as u64);

    let q3 = (qg << 24) | (qd >> 30);
    let q2 = (qd << 34) | (qc >> 20);
    let q1 = (qc << 44) | (qb >> 10);
    let q0 = (qb << 54) | qa;
    Quot256Rem64::new(q0 as i64, q1 as i64, q2 as i64, q3 as i64, ra as i64)
}
