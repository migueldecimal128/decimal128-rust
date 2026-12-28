// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// pow(x, y) = e^(y ln x) in fixed point, decimal128-c-libbid's method: ln x in 256-bit
// fixed point, times y, then e^u to 34 digits with an error below 2^-42 of a unit in the
// last place. That error decides the rounding of nearly every result. Ported from
// decimal128-c (core/src/D128PowFixedPoint.c), which ported it from decimal128-c-libbid
// 7180e91 (src/bid128_transcendental.c, d128bid_pow, from "|u| = |y ln x|" to expFixed).
//
// In Rust: the crate is no_std, without libm. C's ldexp is a multiplication by a power
// of two built from its bits (scaleDoubleByPowerOfTwo), and C's pow(10, yq) a table of
// the correctly rounded powers (Rust parses 1eK correctly rounded; macOS libm's and
// glibc's pow(10, k) are correctly rounded there too); u128 as f64 rounds as C's
// conversion of an unsigned __int128 does.

use super::*;
use crate::primitive::*;

use super::elementary_tables::{FIXED_LN2, FIXED_LN10, FIXED_P10, FIXED_P10_SHIFT};
use super::fixed_point_exp_log::{
    addMultiple, expFixed, lnCore, lnNear1, mul_u64Array, neg_u64Array, shr_u64Array,
};
use super::multi_precision_elementary::powerOfTen128;

/// The least exponent in POWERS_OF_TEN_DOUBLE.
const POWERS_OF_TEN_DOUBLE_LEAST: i64 = -83;

/// 10^k as a double, correctly rounded, for k from -83 to 50: every yq with
/// -50 < ysci < 50.
#[rustfmt::skip]
static POWERS_OF_TEN_DOUBLE: [f64; 134] = [1e-83, 1e-82, 1e-81, 1e-80, 1e-79, 1e-78, 1e-77, 1e-76, 1e-75, 1e-74, 1e-73, 1e-72, 1e-71, 1e-70, 1e-69, 1e-68, 1e-67, 1e-66, 1e-65, 1e-64, 1e-63, 1e-62, 1e-61, 1e-60, 1e-59, 1e-58, 1e-57, 1e-56, 1e-55, 1e-54, 1e-53, 1e-52, 1e-51, 1e-50, 1e-49, 1e-48, 1e-47, 1e-46, 1e-45, 1e-44, 1e-43, 1e-42, 1e-41, 1e-40, 1e-39, 1e-38, 1e-37, 1e-36, 1e-35, 1e-34, 1e-33, 1e-32, 1e-31, 1e-30, 1e-29, 1e-28, 1e-27, 1e-26, 1e-25, 1e-24, 1e-23, 1e-22, 1e-21, 1e-20, 1e-19, 1e-18, 1e-17, 1e-16, 1e-15, 1e-14, 1e-13, 1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1, 1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 1e23, 1e24, 1e25, 1e26, 1e27, 1e28, 1e29, 1e30, 1e31, 1e32, 1e33, 1e34, 1e35, 1e36, 1e37, 1e38, 1e39, 1e40, 1e41, 1e42, 1e43, 1e44, 1e45, 1e46, 1e47, 1e48, 1e49, 1e50];

/// pow(10, k) for the k above.
#[inline(always)]
fn powerOfTenDouble(k: i64) -> f64 {
    POWERS_OF_TEN_DOUBLE[(k - POWERS_OF_TEN_DOUBLE_LEAST) as usize]
}

/// x * 2^e for a normal result: C's ldexp where it is used here.
#[inline(always)]
fn scaleDoubleByPowerOfTwo(x: f64, e: i64) -> f64 {
    let mut v = x;
    let mut k = e;
    while k > 1000 {
        v *= f64::from_bits((1000 + 1023) << 52);
        k -= 1000;
    }
    while k < -1000 {
        v *= f64::from_bits((1023 - 1000) << 52);
        k += 1000;
    }
    v * f64::from_bits(((k + 1023) as u64) << 52)
}

/// x^y for a finite x > 0 other than 1 and a finite nonzero y that is not an integer:
/// the correctly rounded result when the fixed-point value decides the rounding. None,
/// with no flags, when it does not: an exact result (which takes the preferred
/// exponent), one within the error of half way between two decimal128 values, a result
/// near or beyond the ends of the range, or |y ln x| below 10^-36. The caller computes
/// those another way.
pub(crate) fn d128_powFixedPoint(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let c = d128_u128(x).0;
    let yc = d128_u128(y).0;
    let q = d128_qExp(x);
    let yq = d128_qExp(y);
    let yneg = d128_signFlag(y);

    // |u| = |y ln x|. ln x is from 10^-34 to 14300 in size.
    let ysci = yq + digitLen_u128(yc as u64, (yc >> 64) as u64) - 1;
    let mut m = [0u64; 4];
    let mut shift: i64 = 192;
    let lneg: bool;
    let unit: u128 = if (q <= 0) && (q >= -34) {
        powerOfTen128(-q)
    } else {
        0
    };
    let d = c.abs_diff(unit);
    if d == 0 {
        return None; // x = 1
    }
    if d < (unit >> 16) {
        lneg = c < unit;
        shift = lnNear1(d, q, lneg, &mut m);
    } else {
        let e = 128 - c.leading_zeros() as i64 - 1;
        let cf: u128 = if e == 0 { 0 } else { c << (128 - e) };
        let mut v = [0u64, cf as u64, (cf >> 64) as u64];
        addMultiple(&mut m, &FIXED_LN10, 2, q);
        addMultiple(&mut m, &FIXED_LN2, 0, e);
        lnCore(&mut v, &mut m);
        lneg = (m[3] as i64) < 0;
        if lneg {
            neg_u64Array(&mut m, 4);
        }
    }
    let neg = lneg != yneg;
    let mut size = 0.0;
    if (ysci > -50) && (ysci < 50) {
        let l = scaleDoubleByPowerOfTwo(
            m[3] as f64 * f64::from_bits(0x43f0_0000_0000_0000) + m[2] as f64,
            128 - shift,
        );
        size = l * yc as f64 * powerOfTenDouble(yq);
    } else if ysci >= 50 {
        size = 1e9;
    }
    // Beyond the range, or so close to 1 that the result is 1 nudged: the caller's.
    if (size > 14300.0) || (size < 1e-36) {
        return None;
    }

    // u with 256 fraction bits. The error of ln x is below 2^-189, or 2^-172 of it as ln
    // x is at least 2^-17, and u is below 2^14, so e^u is off by less than 2^-45 of a unit
    // in the last place.
    let mut p = [0u64; 7];
    let mut w = [0u64; 11];
    let mut o = [0u64; 5];
    let ycw = [yc as u64, (yc >> 64) as u64];
    p[0] = 0; // 64 more fraction bits
    mul_u64Array(&mut p[1..], &m, 4, &ycw, 2);
    shift += 64;
    if yq >= 0 {
        let (t0, t1, t2, t3) = pow10_4(yq);
        mul_u64Array(&mut w, &p, 7, &[t0, t1, t2, t3], 4);
    } else {
        let j = (15 - yq) >> 4;
        let tens = p10lo(16 * j + yq);
        mul_u64Array(&mut w, &p, 7, &[tens], 1);
        // The lowest word is 0, and the highest too: m yc < 2^240 2^113, and 10^15 more fits.
        let mut s = [0u64; 7];
        s.copy_from_slice(&w[1..8]);
        shift -= 64;
        mul_u64Array(&mut w, &s, 7, &FIXED_P10[j as usize], 4);
        shift += FIXED_P10_SHIFT[j as usize] as i64;
    }
    shr_u64Array(&mut o, 5, &w, 11, shift - 256);

    let (z, aboveHalf, e10) = expFixed(&mut o, neg, 0, false, 42)?;
    // The fraction after z is neither 0 nor a half (expFixed), so the residue is one of
    // the two.
    Some(finalize_128_ctxnull(
        false,
        e10,
        U128(z),
        if aboveHalf {
            RESIDUE_GT_HALF
        } else {
            RESIDUE_LT_HALF
        },
        rounding,
        ctxnull,
    ))
}
