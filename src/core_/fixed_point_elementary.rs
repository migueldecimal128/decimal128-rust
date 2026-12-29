// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// exp, exp2, exp10, e^x - 1, 2^x - 1, 10^x - 1, ln, log2, log10 and ln(1 + x) in its three bases in fixed
// point, decimal128-c-libbid's method (src/bid128_exp.c and src/bid128_log.c): e^x as
// 10^k e^r with e^r from tables and a short series in 192 bits, ln x as k ln 10 + e ln 2 +
// ln(1 + v) from tables and a short series in 256 bits. The error is far below a unit in
// the last place, so it decides the rounding of nearly every result.
//
// Each returns Some(the correctly rounded result), with its flags (inexact) in ctxnull,
// when the fixed-point value decides the rounding. It returns None, with no flags, when it
// does not: an exact result (which takes the preferred exponent), one within the error of
// half way between two decimal128 values, or an input outside the range it covers (near
// the ends of the exponent range, or so near 0 or 1 that the result is a short number
// nudged). The caller then computes the result in multiple precision
// (multi_precision_elementary.rs), as before.
//
// Ported from decimal128-c 670cf10 (core/src/FixedPointElementary.c), which ported it from
// decimal128-c-libbid 4003c4c: d128bid_exp, d128bid_exp10, d128bid_expm1 and expm1Near0
// (src/bid128_exp.c); logAny, logNear1, firstDigit, d128bid_log1p, divideByLn2 and
// divideByLn10 (src/bid128_log.c); d128bid_fixed_decimal and d128bid_fixed_round
// (src/bid_fixed.c). Where c-libbid goes on to its 512-bit series or its wide path, or
// nudges a short number, these return None and the caller's multiple-precision path
// decides, except that the log of 1 + x nudges a tiny x as d128bid_log1p does
// (d128bid_nudge, src/bid_wide.c). 2^x is d128bid_exp2 (src/bid128_exp.c, 7180e91) without its whole numbers, which
// the caller takes. 2^x - 1, 10^x - 1 and the logs of 1 + x in bases 2 and 10, which
// c-libbid does not have, are its e^x - 1 on x ln 2 and x ln 10 and its ln(1 + x) divided as
// its log2 and log10 divide ln x.
//
// In Rust: C's out-parameters are return values (Option of the result; the digits, the
// exponent and the half in a tuple), C's u128 is u128 with wrapping arithmetic where C's
// wraps, and C's word pointers are slices.

use super::*;
use crate::primitive::*;

use super::elementary_tables::{
    FIXED_FACT, FIXED_INVLN2_511, FIXED_INVLN10_512, FIXED_LN2, FIXED_LN10, FIXED_P10,
    FIXED_P10_SHIFT,
};
use super::fixed_point_exp_log::{
    add_fixed192, addMultiple, divPow10_q128r64_128, expCore, expFixed, fixedThree, lnCore,
    lnNear1, load_fixed192, mul_fixed192, mul_u64Array, neg_u64Array, ofDecimal_fixed64_256,
    ofDecimal_u64Array, pack_128_64x64, shr_u64Array, sub_fixed192,
};
use super::multi_precision_elementary::powerOfTen128;

// The bases of the logarithms. They are the values d128_logp1_expm1.rs's LOGP1_BASE_* use.
pub(crate) const FIXED_POINT_BASE_E: i64 = 0;
pub(crate) const FIXED_POINT_BASE_2: i64 = 2;
pub(crate) const FIXED_POINT_BASE_10: i64 = 10;

// MARK: - Rounding

/// m / 2^sh (m has n words, at most 9, sh at least 192) as its 34 digits z * 10^(guess -
/// 33), guess being the power of ten of the first digit, tried and corrected up to three
/// times, and whether the fraction after z is above a half: (z, above half, guess). None
/// when the fraction is within 2^-window of 0 or of a half, so that the error might change
/// the rounding. (C's fixedDecimal)
#[inline(always)]
pub(crate) fn fixedDecimal(
    m: &[u64],
    n: usize,
    sh: i64,
    guess: i64,
    window: i64,
) -> Option<(u128, bool, i64)> {
    let mut d = guess;
    let mut p = [0u64; 14];
    let mut o = [0u64; 7]; // o: 256 fraction bits, then 192 integer bits
    let mut z: u128;
    let mut tries = 0;
    loop {
        if (tries == 4) || (d > 33) || (d < -42) {
            return None;
        }
        let (t0, t1, t2, t3) = pow10_4(33 - d);
        // and 64 more fraction bits, so that sh + 64 >= 256
        mul_u64Array(&mut p[1..], m, n, &[t0, t1, t2, t3], 4);
        shr_u64Array(&mut o, 7, &p, n + 5, sh - 192);
        z = pack_128_64x64(o[5], o[4]);
        if (o[6] != 0) || (z >= powerOfTen128(34)) {
            d += 1;
        } else if z < powerOfTen128(33) {
            d -= 1;
        } else {
            break;
        }
        tries += 1;
    }
    // The fraction is within the window of 0, a half or 1 when its bits after the first,
    // up to the window, are all equal.
    let f = [
        o[0] << 1,
        (o[1] << 1) | (o[0] >> 63),
        (o[2] << 1) | (o[1] >> 63),
        (o[3] << 1) | (o[2] >> 63),
    ];
    let ones = u64::MAX;
    let mut all0: u64 = 0;
    let mut all1: u64 = ones;
    let mut left = window - 1;
    let mut i = 3usize;
    while left > 0 {
        let mask = if left >= 64 { ones } else { !(ones >> left) };
        all0 |= f[i] & mask;
        all1 &= f[i] | !mask;
        left -= 64;
        i = i.wrapping_sub(1);
    }
    if (all0 == 0) || (all1 == ones) {
        return None;
    }
    Some((z, (o[3] >> 63) != 0, d))
}

/// z * 10^e10 and a fraction after it that is neither 0 nor a half, rounded.
#[inline(always)]
pub(crate) fn roundFixed(
    neg: bool,
    z: u128,
    aboveHalf: bool,
    e10: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    finalize_128_ctxnull(
        neg,
        e10,
        U128(z),
        if aboveHalf {
            RESIDUE_GT_HALF
        } else {
            RESIDUE_LT_HALF
        },
        rounding,
        ctxnull,
    )
}

/// A result very slightly above (or, when !above, below) c * 10^q in magnitude, by less
/// than a tenth of a unit in the 34th digit: d128bid_nudge (decimal128-c-libbid
/// src/bid_wide.c).
#[inline(always)]
pub(crate) fn fixedNudge(
    neg: bool,
    mut c: u128,
    mut q: i64,
    above: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let pad = 34 - digitLen_u128(c as u64, (c >> 64) as u64);
    let mut k = pad;
    while k > 0 {
        // c * 10^pad < 10^34, so no step overflows
        let t = p10lo(if k < 19 { k } else { 19 });
        c *= t as u128;
        k -= 19;
    }
    q -= pad;
    if above {
        return roundFixed(neg, c, false, q, rounding, ctxnull);
    }
    // 10^33 less a little is 10^34 - 1 tenths and a little
    if c == powerOfTen128(33) {
        c = powerOfTen128(34);
        q -= 1;
    }
    roundFixed(neg, c - 1, true, q, rounding, ctxnull)
}

/// fixedDecimal, then rounded. (C's fixedRound)
#[inline(always)]
fn fixedRound(
    m: &[u64],
    n: usize,
    sh: i64,
    guess: i64,
    neg: bool,
    window: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let (z, aboveHalf, d) = fixedDecimal(m, n, sh, guess, window)?;
    Some(roundFixed(neg, z, aboveHalf, d - 33, rounding, ctxnull))
}

/// The sign, the coefficient, the exponent and the power of ten of the first digit of a
/// finite x.
#[derive(Clone, Copy)]
struct FixedOperand {
    neg: bool,
    c: u128,
    q: i64,
    sci: i64,
}

#[inline(always)]
fn fixedOperand(x: D128) -> FixedOperand {
    let c = d128_u128(x).0;
    let q = d128_qExp(x);
    FixedOperand {
        neg: d128_signFlag(x),
        c,
        q,
        sci: q + digitLen_u128(c as u64, (c >> 64) as u64) - 1,
    }
}

// MARK: - exp and exp10

/// Whether c * 10^q, at least 1 and below 10^4, is a whole number: Some(the number) when
/// it is.
#[inline(always)]
fn wholeNumber(c: u128, q: i64) -> Option<u64> {
    if q >= 0 {
        return Some((c as u64).wrapping_mul(p10lo(q)));
    }
    // 2^-q divides c
    if ((c as u64) & ((1u64 << (if -q < 31 { -q } else { 31 })) - 1)) != 0 {
        return None;
    }
    // c / 10^-q, 19 digits at a time, while nothing is left over
    let mut c = c;
    let mut k = -q;
    while k > 0 {
        let step = if k < 19 { k } else { 19 };
        let (quotient, r) = divPow10_q128r64_128(c, step);
        if r != 0 {
            return None;
        }
        c = quotient;
        k -= step;
    }
    Some(c as u64)
}

/// e^x for a finite nonzero x.
pub(crate) fn fixedPointExp(x: D128, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
    let a = fixedOperand(x);
    if (a.sci > 4) || (a.sci < -35) {
        return None;
    }
    let mut o = [0u64; 5];
    ofDecimal_fixed64_256(&mut o, a.c, a.q);
    if o[4] > 14200 {
        return None;
    }
    let (z, aboveHalf, e10) = expFixed(&mut o, a.neg, 0, false, 74)?;
    Some(roundFixed(false, z, aboveHalf, e10, rounding, ctxnull))
}

/// 10^x for a finite nonzero x. A whole x gives its exact power of ten, with the preferred
/// exponent 0 (IEEE 754-2019 9.2.2) or as near to it as 34 digits allow.
pub(crate) fn fixedPointExp10(x: D128, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
    let a = fixedOperand(x);
    if (a.sci > 3) || (a.sci < -35) {
        return None;
    }
    // A whole x is the only exact one, and there is no half way.
    if a.sci >= 0 {
        if let Some(w) = wholeNumber(a.c, a.q) {
            let n = if a.neg { -(w as i64) } else { w as i64 };
            if (n < -6176) || (n > 6144) {
                return None;
            }
            // The preferred exponent is 0 (IEEE 754-2019 9.2.2); this is as near as 34
            // digits allow.
            let zeros = if n <= 0 {
                0
            } else if n < 33 {
                n
            } else {
                33
            };
            return Some(D128::from_sign_qexp_coeff(
                false,
                n - zeros,
                U128(powerOfTen128(zeros)),
            ));
        }
    }
    let mut o = [0u64; 5];
    let mut p = [0u64; 9];
    ofDecimal_fixed64_256(&mut o, a.c, a.q);
    // x = n + the fraction, which is then at least 0
    let mut n = o[4] as i64;
    if a.neg {
        n = -n - ((o[0] | o[1] | o[2] | o[3]) != 0) as i64;
        neg_u64Array(&mut o, 4);
    }
    if (n > 6144) || (n < -6144) {
        return None;
    }
    // Times ln 10. The error is below 2^-240.
    mul_u64Array(&mut p, &o, 4, &FIXED_LN10, 4);
    let mut carry: u64 = 0;
    for i in 0..4 {
        // FIXED_LN10 is ln 10 - 2
        let t = pack_128_64x64(o[i] >> 63, o[i] << 1) + p[i + 4] as u128 + carry as u128;
        p[i + 4] = t as u64;
        carry = (t >> 64) as u64;
    }
    p[8] = carry;
    let mut u = [p[4], p[5], p[6], p[7], p[8]];
    let (z, aboveHalf, e10) = expFixed(&mut u, false, n, false, 74)?;
    Some(roundFixed(false, z, aboveHalf, e10, rounding, ctxnull))
}

/// o = o ln 2, o having 256 fraction bits and an integer word. It is low by less than
/// 2^-240.
#[inline(always)]
fn timesLn2(o: &mut [u64; 5]) {
    let mut p = [0u64; 9];
    mul_u64Array(&mut p, o, 5, &FIXED_LN2, 4);
    o.copy_from_slice(&p[4..9]);
}

/// 2^x for a finite nonzero x that is not a whole number (the caller takes those: 2^n is
/// pown).
pub(crate) fn fixedPointExp2(x: D128, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
    let a = fixedOperand(x);
    if (a.sci > 4) || (a.sci < -35) {
        return None;
    }
    // |x| ln 2. It is low by less than 2^-240.
    let mut o = [0u64; 5];
    ofDecimal_fixed64_256(&mut o, a.c, a.q);
    timesLn2(&mut o);
    if o[4] > 14200 {
        return None;
    }
    let (z, aboveHalf, e10) = expFixed(&mut o, a.neg, 0, false, 74)?;
    Some(roundFixed(false, z, aboveHalf, e10, rounding, ctxnull))
}

// MARK: - e^x - 1, 2^x - 1 and 10^x - 1

/// o = o ln 10, o having 256 fraction bits and an integer word. It is low by less than
/// 2^-240.
#[inline(always)]
fn timesLn10(o: &mut [u64; 5]) {
    let mut p = [0u64; 9];
    mul_u64Array(&mut p, o, 5, &FIXED_LN10, 4);
    let mut carry: u64 = 0;
    for i in 0..5 {
        // FIXED_LN10 is ln 10 - 2; the integer word stays below 2^15
        let t = pack_128_64x64(o[i] >> 63, o[i] << 1) + p[i + 4] as u128 + carry as u128;
        o[i] = t as u64;
        carry = (t >> 64) as u64;
    }
}

/// e^u - 1 for |u| = p / 2^sh below 2^-16 (p has n words, at most 12): the series, with
/// 192 bits kept after the leading zeros. The error is below 2^-187 of the result.
#[inline(always)]
fn expMinusOneNear0(
    neg: bool,
    p: &[u64],
    n: usize,
    sh: i64,
    guess: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let mut top = n - 1;
    while p[top] == 0 {
        top -= 1;
    }
    let cut = 64 * top as i64 + bitLen_u64(p[top]) - 192;
    // |u| = z / 2^(192 + g), and the same as a fraction
    let mut zw = [0u64; 3];
    shr_u64Array(&mut zw, 3, p, n, cut);
    let g = sh - cut - 192;
    let mut fw = [0u64; 3];
    shr_u64Array(&mut fw, 3, &zw, 3, g);
    let z = fixedThree(zw[0], zw[1], zw[2]);
    let f = fixedThree(fw[0], fw[1], fw[2]);
    let mut h = load_fixed192(&FIXED_FACT[13]);
    for k in (2..=12).rev() {
        let t = mul_fixed192(h, f);
        h = if neg {
            sub_fixed192(load_fixed192(&FIXED_FACT[k]), t)
        } else {
            add_fixed192(load_fixed192(&FIXED_FACT[k]), t).0
        };
    }
    let t = mul_fixed192(z, mul_fixed192(f, h));
    let (y, carry) = if neg {
        (sub_fixed192(z, t), 0)
    } else {
        add_fixed192(z, t)
    };
    let m = [y.w0, y.w1, y.w2, carry];
    fixedRound(&m, 4, 192 + g, guess, neg, 70, rounding, ctxnull)
}

/// base^x - 1, for base FIXED_POINT_BASE_E, _2 or _10, for a finite nonzero x.
pub(crate) fn fixedPointExpMinusOne(
    x: D128,
    base: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let a = fixedOperand(x);
    if (a.sci > (if base == FIXED_POINT_BASE_10 { 3 } else { 4 })) || (a.sci < -35) {
        return None;
    }
    let mut o = [0u64; 5];
    ofDecimal_fixed64_256(&mut o, a.c, a.q);
    if base == FIXED_POINT_BASE_10 {
        timesLn10(&mut o);
    }
    if base == FIXED_POINT_BASE_2 {
        timesLn2(&mut o);
    }
    if (o[4] == 0) && ((o[3] >> 48) == 0) {
        // |u| below 2^-16, which makes x below 1, so q < 0: |x| = p / 2^sh exactly, and
        // for 2^x - 1 and 10^x - 1, |u| = |x| ln base = p (ln base) / 2^(sh + 256),
        // FIXED_LN2 being ln 2 and FIXED_LN10 ln 10 - 2.
        let mut p = [0u64; 12];
        let sh = ofDecimal_u64Array(&mut p, a.c, a.q);
        if base == FIXED_POINT_BASE_E {
            return expMinusOneNear0(a.neg, &p, 7, sh, a.sci, rounding, ctxnull);
        }
        let mut ln = [FIXED_LN2[0], FIXED_LN2[1], FIXED_LN2[2], FIXED_LN2[3], 0];
        if base == FIXED_POINT_BASE_10 {
            ln[..4].copy_from_slice(&FIXED_LN10[..4]);
            ln[4] = 2;
        }
        let mut w = [0u64; 12];
        mul_u64Array(&mut w, &p, 7, &ln, 5);
        return expMinusOneNear0(a.neg, &w, 12, sh + 256, a.sci, rounding, ctxnull);
    }
    if if a.neg { o[4] >= 85 } else { o[4] >= 77 } {
        if a.neg {
            // e^-85 < 10^-36: -1 and less than a half unit above it
            return Some(roundFixed(
                true,
                powerOfTen128(34) - 1,
                true,
                -34,
                rounding,
                ctxnull,
            ));
        }
        if o[4] > 14200 {
            return None;
        }
        let (z, aboveHalf, e10) = expFixed(&mut o, false, 0, true, 74)?;
        return Some(roundFixed(false, z, aboveHalf, e10, rounding, ctxnull));
    }
    let (y, k) = expCore(&mut o, a.neg)?;
    // |e^u - 1|, 192 fraction bits. The error is below 2^-185 (e^u), and |u| is at least
    // 2^-16, so that is below 2^-55 of a unit in the last place.
    let mut m = [0u64; 6];
    let guess: i64;
    if k >= 0 {
        let ten = [p10lo(k), p10hi(k)];
        let mut w = [0u64; 5];
        mul_u64Array(&mut w, &[y.w0, y.w1, y.w2], 3, &ten, 2);
        for i in 0..6 {
            m[i] = (if i < 5 { w[i] << 4 } else { 0 }) | (if i > 0 { w[i - 1] >> 60 } else { 0 });
        }
        let whole = pack_128_64x64(m[4], m[3]).wrapping_sub(1);
        m[3] = whole as u64;
        m[4] = (whole >> 64) as u64;
        guess = if k > 0 {
            k
        } else if a.sci < 0 {
            a.sci
        } else {
            0
        };
    } else {
        let j = (15 - k) >> 4;
        let unit = p10lo(16 * j + k);
        let mut scaled = [0u64; 4];
        let mut w = [0u64; 8];
        mul_u64Array(&mut scaled, &[y.w0, y.w1, y.w2], 3, &[unit], 1);
        mul_u64Array(&mut w, &scaled, 4, &FIXED_P10[j as usize], 4);
        shr_u64Array(
            &mut m,
            3,
            &w,
            8,
            188 + FIXED_P10_SHIFT[j as usize] as i64 - 192,
        );
        let mut b: u64 = 0;
        for word in m.iter_mut().take(3) {
            (*word, b) = sub64(0, *word, b);
        }
        guess = if a.sci < 0 { a.sci } else { -1 };
    }
    fixedRound(&m, 6, 192, guess, a.neg, 55, rounding, ctxnull)
}

// MARK: - Logarithms

/// s = s / ln 2, half as large: 1 / ln 2 < 2, taken with 255 fraction bits
#[inline(always)]
fn divideByLn2(s: &mut [u64; 4]) {
    let mut p = [0u64; 8];
    mul_u64Array(&mut p, s, 4, &FIXED_INVLN2_511[4..], 4);
    s.copy_from_slice(&p[4..8]);
}

/// s = s / ln 10
#[inline(always)]
fn divideByLn10(s: &mut [u64; 4]) {
    let mut p = [0u64; 8];
    mul_u64Array(&mut p, s, 4, &FIXED_INVLN10_512[4..], 4);
    s.copy_from_slice(&p[4..8]);
}

/// s = s / ln base, for s with 192 fraction bits
#[inline(always)]
fn divideByLnBase(s: &mut [u64; 4], base: i64) {
    if base == FIXED_POINT_BASE_10 {
        divideByLn10(s);
    } else if base == FIXED_POINT_BASE_2 {
        divideByLn2(s);
        // and not half as large
        s[3] = (s[3] << 1) | (s[2] >> 63);
        s[2] = (s[2] << 1) | (s[1] >> 63);
        s[1] = (s[1] << 1) | (s[0] >> 63);
        s[0] <<= 1;
    }
}

/// The power of ten of the first digit of s, which has 192 fraction bits; not below -6
#[inline(always)]
fn firstDigit(s: &[u64; 4]) -> i64 {
    let mut d: i64 = if s[3] >= 1000 {
        3
    } else if s[3] >= 100 {
        2
    } else if s[3] >= 10 {
        1
    } else {
        0
    };
    // after the point
    let mut t = s[2];
    while (s[3] == 0) && (d > -6) {
        let u = (t as u128) * 10;
        d -= 1;
        if (u >> 64) != 0 {
            break;
        }
        t = u as u64;
    }
    d
}

/// The log of 1 + d * 10^q or, when neg, of 1 - d * 10^q, both below 2^-16: the series,
/// with 192 bits kept after the leading zeros. The error is below 2^-187 of the result.
#[inline(always)]
fn logNear1(
    base: i64,
    d: u128,
    q: i64,
    neg: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let mut m = [0u64; 4];
    let mut shift = lnNear1(&mut m, d, q, neg);
    let guess = q + digitLen_u128(d as u64, (d >> 64) as u64) - 1;
    if base == FIXED_POINT_BASE_2 {
        divideByLn2(&mut m);
        shift -= 1;
    } else if base == FIXED_POINT_BASE_10 {
        divideByLn10(&mut m);
    }
    fixedRound(&m, 4, shift, guess, neg, 70, rounding, ctxnull)
}

/// s, the log of x, rounded. Below 6 last bits of error, and 10 in base 2. |ln x| >= 2^-17
/// here, so that is below 2^-62 of a unit in the last place. In base 10 both are smaller by
/// ln 10, but for the last bit lost by the division.
#[inline(always)]
fn roundLog(
    s: &mut [u64; 4],
    base: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let neg = (s[3] as i64) < 0;
    if neg {
        neg_u64Array(s, 4);
    }
    divideByLnBase(s, base);
    fixedRound(s, 4, 192, firstDigit(s), neg, 58, rounding, ctxnull)
}

/// The log of x in base FIXED_POINT_BASE_*, for a finite x above zero.
pub(crate) fn fixedPointLog(
    x: D128,
    base: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let a = fixedOperand(x);
    if (a.q <= 0) && (a.q >= -34) {
        let one = powerOfTen128(-a.q);
        let below = a.c < one;
        let d = if below { one - a.c } else { a.c - one };
        if d == 0 {
            return None; // x = 1
        }
        if d < (one >> 16) {
            return logNear1(base, d, a.q, below, rounding, ctxnull);
        }
    }
    // x = 10^q 2^e (1 + v)
    let e = 128 - a.c.leading_zeros() as i64 - 1;
    let cf: u128 = if e == 0 { 0 } else { a.c << (128 - e) };
    let mut v = [0u64, cf as u64, (cf >> 64) as u64];
    let mut s = [0u64; 4];
    addMultiple(&mut s, &FIXED_LN10, 2, a.q);
    addMultiple(&mut s, &FIXED_LN2, 0, e);
    lnCore(&mut v, &mut s);
    roundLog(&mut s, base, rounding, ctxnull)
}

/// The log of 1 + x in base FIXED_POINT_BASE_*, for a finite nonzero x above -1.
pub(crate) fn fixedPointLogOnePlus(
    x: D128,
    base: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let a = fixedOperand(x);
    if a.sci < -35 {
        // ln(1 + x) is x - x^2 / 2: x nudged; in base 2 or 10 it is not
        if base != FIXED_POINT_BASE_E {
            return None;
        }
        return Some(fixedNudge(a.neg, a.c, a.q, a.neg, rounding, ctxnull));
    }
    let mut q = a.q;
    // 1 + x = w * 10^q, exactly
    let mut w = [a.c as u64, (a.c >> 64) as u64, 0, 0, 0, 0, 0];
    if q < -38 {
        // so |x| is below 10^-5
        return logNear1(base, a.c, q, a.neg, rounding, ctxnull);
    }
    if q < 0 {
        let mut one = powerOfTen128(-q);
        if a.c < (one >> 16) {
            return logNear1(base, a.c, q, a.neg, rounding, ctxnull);
        }
        if a.neg && (a.c >= one) {
            return None; // x <= -1: the caller's
        }
        one = if a.neg { one - a.c } else { one + a.c };
        w[0] = one as u64;
        w[1] = (one >> 64) as u64;
    } else if a.neg {
        return None; // x <= -1: the caller's
    } else if a.sci < 57 {
        // and beyond that, 1 is too small to matter
        let (t0, t1, t2, t3) = pow10_4(q);
        let cw = [a.c as u64, (a.c >> 64) as u64];
        mul_u64Array(&mut w, &cw, 2, &[t0, t1, t2, t3], 4);
        let mut b: u64 = 1;
        for word in w.iter_mut().take(3) {
            (*word, b) = add64(*word, 0, b);
        }
        q = 0;
    }
    // w = 2^e (1 + v), w below 2^192
    let mut top = 2usize;
    while w[top] == 0 {
        top -= 1;
    }
    let e = 64 * top as i64 + bitLen_u64(w[top]) - 1;
    let mut v = [0u64; 3];
    let wide = [0, 0, 0, w[0], w[1], w[2]];
    shr_u64Array(&mut v, 3, &wide, 6, e);
    let mut s = [0u64; 4];
    addMultiple(&mut s, &FIXED_LN10, 2, q);
    addMultiple(&mut s, &FIXED_LN2, 0, e);
    lnCore(&mut v, &mut s);
    roundLog(&mut s, base, rounding, ctxnull) // the error is as for the log of x
}
