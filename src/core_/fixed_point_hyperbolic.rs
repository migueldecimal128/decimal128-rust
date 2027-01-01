// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// sinh, cosh and tanh on the fixed-point e^x of fixed_point_exp_log.rs (expCore), asinh, acosh
// and atanh on its ln(1 + v) (lnCore), with short series near 0 and a 4-word binary floating
// point (base2_float_arithmetic.rs) between them. Like fixed_point_elementary.rs's
// functions, each returns Some(the correctly rounded result), with its flags in ctxnull, when
// its error bound decides the rounding, and None, with no flags, when it does not; the caller
// then takes the base-2 float kernel (base2_float_kernel.rs).
//
// Ported from decimal128-c e8ef54e (core/src/FixedPointHyperbolic.c).
//
// Error bounds. A value v with a relative error below 2^-R, rounded to 34 digits (v below
// 10^34 units, 10^34 < 2^113), is off by less than 2^(113 - R) of a unit: fixedDecimal's
// window is R - 114. expCore's e^|x| = y 10^k has y in [1, 10) and an error below 6 of its
// 188 fraction bits, a relative error below 2^-185.4; the 4-word arithmetic adds a few in
// 2^-250 at each step. lnCore's s = ln v has an absolute error below 6 of its 192 fraction
// bits, 2^-189.4, all told.
//
// In Rust: C's out-parameters are return values (Option of the result), the base-2 float
// is called with 4 words, and C's word pointers are slices.

use super::base2_float_arithmetic::{Base2Float, floorToInteger};
use super::base2_float_kernel::HyperbolicFunction;
use super::elementary_tables::{FIXED_LN2, FIXED_LN10};
use super::fixed_point_elementary::{fixedDecimal, fixedNudge, roundFixed};
use super::fixed_point_exp_log::{
    Fixed192, addMultiple, expCore, expFixed, lnCore, ofDecimal_fixed64_256,
};
use super::multi_precision_elementary::powerOfTen128;
use super::*;
use crate::primitive::*;

/// |x| = c 10^q as a 4-word number, from c times or divided by 19 digits at a time: |q| at
/// most 76.
#[inline(always)]
fn decimalValue(c: u128, q: i64) -> Base2Float {
    Base2Float::of128(4, c).pow10(4, q)
}

/// y 10^k from expCore: y has 188 fraction bits.
#[inline(always)]
fn expValue(y: Fixed192, k: i64) -> Base2Float {
    let w = [0, 0, y.w0, y.w1, y.w2];
    Base2Float::norm(4, &w, 5, 4, false).pow10(4, k)
}

/// v, at least 10^-42 and below 2^128, rounded, its error being below 2^-window of a unit.
#[inline(always)]
fn roundValue(
    v: Base2Float,
    window: i64,
    neg: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    if window < 20 {
        return None;
    }
    let m = [0, v.w[0], v.w[1], v.w[2], v.w[3]]; // v = m / 2^(320 - v.e)
    // C: 0.30102999566398120, the same double
    let guess = floorToInteger(((v.e as f64) - 1.0) * core::f64::consts::LOG10_2);
    let (z, aboveHalf, d) = fixedDecimal(&m, 5, 320 - v.e, guess, window)?;
    Some(roundFixed(neg, z, aboveHalf, d - 33, rounding, ctxnull))
}

/// s = ln v, for v at least 1: 192 fraction bits and a whole word.
#[inline(always)]
fn lnOfValue(s: &mut [u64; 4], v: Base2Float) {
    // v = 2^(e - 1) (1 + f), f being the 192 bits after the first
    let mut f = [
        (v.w[1] << 1) | (v.w[0] >> 63),
        (v.w[2] << 1) | (v.w[1] >> 63),
        (v.w[3] << 1) | (v.w[2] >> 63),
    ];
    *s = [0; 4];
    addMultiple(s, &FIXED_LN2, 0, v.e - 1);
    lnCore(&mut f, s);
}

/// s = ln 2|x| for |x| = c 10^q at least 10^30, which is asinh |x| and acosh |x| but for
/// 1/(4x^2), below 2^-199.
#[inline(always)]
fn lnOfTwice(s: &mut [u64; 4], c: u128, q: i64) {
    let hi = (c >> 64) as u64;
    let e = (if hi != 0 {
        64 + bitLen_u64(hi)
    } else {
        bitLen_u64(c as u64)
    }) - 1;
    let cf: u128 = if e == 0 { 0 } else { c << (128 - e) }; // c = 2^e (1 + v)
    let mut v = [0, cf as u64, (cf >> 64) as u64];
    *s = [0; 4];
    addMultiple(s, &FIXED_LN10, 2, q);
    addMultiple(s, &FIXED_LN2, 0, e + 1);
    lnCore(&mut v, s);
}

/// s, a logarithm with an absolute error below 2^-189.4 and at least 2^-190, or, when halve,
/// half of it, rounded.
#[inline(always)]
fn roundLog(
    s: &mut [u64; 4],
    halve: bool,
    neg: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let mut top = 3;
    while (top > 0) && (s[top] == 0) {
        top -= 1;
    }
    let mut b = 64 * top as i64 + bitLen_u64(s[top]); // s is in [2^(b - 193), 2^(b - 192)): R = b - 4
    if halve {
        for i in 0..3 {
            s[i] = (s[i] >> 1) | (s[i + 1] << 63);
        }
        s[3] >>= 1;
        b -= 1;
    }
    let mut window = b - 118;
    if window < 20 {
        return None;
    }
    if window > 100 {
        window = 100;
    }
    // C: 0.30102999566398120, the same double
    let guess = floorToInteger(((b - 193) as f64) * core::f64::consts::LOG10_2);
    let (z, aboveHalf, d) = fixedDecimal(s, 4, 192, guess, window)?;
    Some(roundFixed(neg, z, aboveHalf, d - 33, rounding, ctxnull))
}

// The odd series near 0, for |x| below 2^-16: seven terms leave out less than 2^-224 of it.

/// sinh x / x = 1 + x^2/3! + x^4/5! + ...
#[inline(always)]
fn sinhOverX(x2: Base2Float) -> Base2Float {
    let one = Base2Float::of(4, 1);
    let mut s = one;
    for n in (1..=7u64).rev() {
        s = one.add(4, x2.mul(4, s).divw(4, (2 * n) * (2 * n + 1)));
    }
    s
}

/// cosh x = 1 + x^2/2! + x^4/4! + ...
#[inline(always)]
fn coshSeries(x2: Base2Float) -> Base2Float {
    let one = Base2Float::of(4, 1);
    let mut s = one;
    for n in (1..=7u64).rev() {
        s = one.add(4, x2.mul(4, s).divw(4, (2 * n - 1) * (2 * n)));
    }
    s
}

/// asinh x / x = 1 - x^2/6 + 3x^4/40 - ..., the ratio of the terms being -x^2 (2n - 1)^2 /
/// (2n (2n + 1))
#[inline(always)]
fn asinhOverX(x2: Base2Float) -> Base2Float {
    let one = Base2Float::of(4, 1);
    let mut s = one;
    for n in (1..=7u64).rev() {
        s = one.sub(
            4,
            x2.mul(4, s)
                .mulw(4, (2 * n - 1) * (2 * n - 1))
                .divw(4, (2 * n) * (2 * n + 1)),
        );
    }
    s
}

/// atanh x / x = 1 + x^2/3 + x^4/5 + ..., the ratio of the terms being x^2 (2n - 1) / (2n + 1)
#[inline(always)]
fn atanhOverX(x2: Base2Float) -> Base2Float {
    let one = Base2Float::of(4, 1);
    let mut s = one;
    for n in (1..=7u64).rev() {
        s = one.add(4, x2.mul(4, s).mulw(4, 2 * n - 1).divw(4, 2 * n + 1));
    }
    s
}

/// The series near 0. Each 4-word step is low by less than 2^-255 of its value, and the
/// series leave out less than 2^-224: R is above 244, so the window can be 130. It must be
/// that wide for a short x, whose first terms can be exact in 34 digits: cosh 4E-16 = 1 +
/// 8E-32 + 6.7E-64.
fn nearZero(
    fn_: HyperbolicFunction,
    neg: bool,
    x: Base2Float,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let x2 = x.sqr(4);
    let v = match fn_ {
        HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH => x.mul(4, sinhOverX(x2)),
        HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH => coshSeries(x2),
        HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH => {
            x.mul(4, sinhOverX(x2)).div(4, coshSeries(x2))
        }
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ASINH => x.mul(4, asinhOverX(x2)),
        _ => x.mul(4, atanhOverX(x2)), // atanh
    };
    roundValue(v, 130, neg, rounding, ctxnull)
}

/// sinh, cosh and tanh
fn expBased(
    fn_: HyperbolicFunction,
    neg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let mut o = [0u64; 5];
    ofDecimal_fixed64_256(&mut o, c, q); // |x|, below 10^5 here, and at least 10^-20
    if (o[4] == 0) && ((o[3] >> 48) == 0) {
        // below 2^-16
        return nearZero(fn_, neg, decimalValue(c, q), rounding, ctxnull);
    }
    if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH {
        if o[4] >= 40 {
            // 1 - 2e^-2|x| (1 - ...), and 2e^-80 is below half a unit below 1
            return Some(fixedNudge(neg, 1, 0, false, rounding, ctxnull));
        }
        // tanh |x| = 1 - 2 / (e^2|x| + 1). With t its value, the error is below 2^-185.3 (1 -
        // t): R = 184.3 + t.e.
        for i in (1..=4).rev() {
            o[i] = (o[i] << 1) | (o[i - 1] >> 63);
        }
        o[0] <<= 1;
        let (y, k) = expCore(&mut o, false)?;
        let one = Base2Float::of(4, 1);
        let t = one.sub(4, expValue(y, k).add(4, one).inv(4).scale(1));
        return roundValue(t, 69 + t.e, neg, rounding, ctxnull);
    }
    if o[4] >= 70 {
        // e^|x| / 2 = e^(|x| - ln 2): e^-|x| is below 2^-89 of a unit, and expFixed's error
        // 2^-75
        if o[4] >= 14200 {
            // e^14200 / 2 is above 10^6166
            return Some(finalizeOverflow_ctxnull(neg, rounding, ctxnull));
        }
        let mut b: u64 = 0;
        for i in 0..4 {
            (o[i], b) = sub64(o[i], FIXED_LN2[i], b);
        }
        o[4] -= b;
        let (z, aboveHalf, e10) = expFixed(&mut o, false, 0, false, 74)?;
        return Some(roundFixed(neg, z, aboveHalf, e10, rounding, ctxnull));
    }
    // (e^|x| -+ e^-|x|) / 2. The error of each is below 2^-185.4 of it: for the difference d
    // and the sum s, below 2^-185.4 s, so R = 184.4 - (s.e - d.e).
    let mut o2 = o;
    let (y1, k1) = expCore(&mut o, false)?;
    let (y2, k2) = expCore(&mut o2, true)?;
    let e1 = expValue(y1, k1);
    let e2 = expValue(y2, k2);
    let sum = e1.add(4, e2);
    if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH {
        return roundValue(sum.scale(-1), 69, false, rounding, ctxnull);
    }
    let d = e1.sub(4, e2);
    roundValue(d.scale(-1), 69 - (sum.e - d.e), neg, rounding, ctxnull)
}

/// asinh, acosh and atanh
fn lnBased(
    fn_: HyperbolicFunction,
    neg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let sci = q + digitLen_u128(c as u64, (c >> 64) as u64) - 1;
    let mut s = [0u64; 4];
    if sci >= 30 {
        // asinh or acosh: ln 2|x|
        lnOfTwice(&mut s, c, q);
        return roundLog(&mut s, false, neg, rounding, ctxnull);
    }
    let x = decimalValue(c, q);
    let one = Base2Float::of(4, 1);
    if (fn_ != HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH) && (x.e <= -16) {
        return nearZero(fn_, neg, x, rounding, ctxnull); // below 2^-16
    }
    if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ASINH {
        lnOfValue(&mut s, x.add(4, x.sqr(4).add(4, one).sqrt(4))); // ln(|x| + sqrt(x^2 + 1))
        return roundLog(&mut s, false, neg, rounding, ctxnull);
    }
    // |x - 1|, exactly when q is from -34 to 0
    let mut less = if (q <= 0) && (q >= -34) {
        let ten = powerOfTen128(-q);
        decimalValue(ten.abs_diff(c), q)
    } else {
        x.sub(4, one)
    };
    less.neg = false;
    if (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH) && (less.e <= -16) {
        // d = x - 1 below 2^-16: 2 asinh sqrt(d/2), as nearZero
        let half = less.scale(-1);
        let y = half.sqrt(4);
        return roundValue(
            y.mul(4, asinhOverX(half)).scale(1),
            130,
            false,
            rounding,
            ctxnull,
        );
    }
    if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH {
        // ln(1 + d + sqrt(d (d + 2))), d = x - 1
        lnOfValue(
            &mut s,
            one.add(
                4,
                less.add(4, less.mul(4, less.add(4, Base2Float::of(4, 2))).sqrt(4)),
            ),
        );
        return roundLog(&mut s, false, false, rounding, ctxnull);
    }
    lnOfValue(&mut s, one.add(4, x).div(4, less)); // atanh: ln((1 + |x|) / (1 - |x|)) / 2
    roundLog(&mut s, true, neg, rounding, ctxnull)
}

/// fn of x = (-1)^neg c 10^q, for the x that base2FloatHyperbolic takes and with |x| at
/// least 10^-20 (d128_hyperbolic.rs nudges smaller ones); tanh's |x| is below 100.
pub(crate) fn fixedPointHyperbolic(
    fn_: HyperbolicFunction,
    neg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    if (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH)
        || (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH)
        || (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH)
    {
        return expBased(fn_, neg, c, q, rounding, ctxnull);
    }
    lnBased(fn_, neg, c, q, rounding, ctxnull)
}
