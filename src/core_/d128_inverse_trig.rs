// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 asin, acos, atan and atan2 in radians, and asinPi, acosPi, atanPi
// and atan2Pi in half-revolutions, correctly rounded in every rounding direction. Table 9.1's
// domains (asin, acos, asinPi, acosPi of |x| > 1 are invalid) and 9.2.1's special values; the
// exact results take the preferred exponent 0 (9.2.2). Only zeros and the half-revolution
// forms at their rational points are exact: asinPi(+-1) = +-1/2, acosPi(0) = 1/2, acosPi(-1) =
// 1, acosPi(1) = acos(1) = +0, atanPi(+-1) = +-1/4, atanPi(+-inf) = +-1/2, atan2Pi(y, x) at
// |y| = |x| (+-1/4, +-3/4), and 9.2.1's constants of atan2Pi. atan2(y, x) and atan2Pi(y, x)
// take y first.
//
// Ported from decimal128-c 853412f (core/src/D128InverseTrig.c), after decimal128-c-libbid
// 648b420 (src/bid128_trig.c, arc, atan, atan2) for the special values and the tiny
// arguments, with the half-revolution forms added: the angle of a point, in fixed point
// (fixed_point_trig.rs) or, when its error bound does not decide the rounding, in the
// base-2 float kernel (base2_float_kernel.rs). Tiny arguments: asin x = x + x^3/6 + ...
// is x nudged away from zero, atan x = x - x^3/3 + ... toward it; a tiny y/x makes atan2 a
// nudge of y/x, of pi or of pi/2.

use super::base2_float_kernel::{ArcFunction, base2FloatAngle};
use super::fixed_point_elementary::fixedNudge;
use super::fixed_point_exp_log::divPow10_q128r64_128;
use super::fixed_point_trig::{fixedPointAngle, fixedPointArcNearZero, fixedPointArcSinCos};
use super::fixed_point_trig_tables::{
    TRIG_DEC_3PI_OVER_4_ABOVE_HALF, TRIG_DEC_3PI_OVER_4_C, TRIG_DEC_PI_ABOVE_HALF, TRIG_DEC_PI_C,
    TRIG_DEC_PI_OVER_2_ABOVE_HALF, TRIG_DEC_PI_OVER_2_C, TRIG_DEC_PI_OVER_4_ABOVE_HALF,
    TRIG_DEC_PI_OVER_4_C,
};
use super::multi_precision_elementary::powerOfTen128;
use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

/// v times 10^q, an exact result: 1/4, 1/2, 3/4 or 1 (25, -2; 5, -1; 75, -2; 1, 0).
fn arcExact(neg: bool, v: i64, q: i64, ctxnull: Option<&Context>) -> D128 {
    d128_fromInt64QExp_ctxnull(if neg { -v } else { v }, q, ctxnull)
}

/// A constant c 10^q given by its first 34 digits and whether the rest is above a half:
/// nudged (by less than a tenth of a unit) by a term too small to cross a half, rounded.
fn arcConstant(
    neg: bool,
    c: u128,
    q: i64,
    aboveHalf: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if aboveHalf {
        return fixedNudge(neg, c + 1, q, false, rounding, ctxnull);
    }
    fixedNudge(neg, c, q, true, rounding, ctxnull)
}

fn arcHalfPi(neg: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcConstant(
        neg,
        TRIG_DEC_PI_OVER_2_C,
        -33,
        TRIG_DEC_PI_OVER_2_ABOVE_HALF,
        rounding,
        ctxnull,
    )
}

fn arcFullPi(neg: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcConstant(
        neg,
        TRIG_DEC_PI_C,
        -33,
        TRIG_DEC_PI_ABOVE_HALF,
        rounding,
        ctxnull,
    )
}

/// y/x = yc 10^yq / (xc 10^xq) as z 10^e, z of 36 digits (35 if it is 10^35 less 1) and the
/// remainder: (z, e, whether the quotient is exact). Long division, digit by digit.
fn arcQuotient(yc: u128, yq: i64, xc: u128, xq: i64) -> (u128, i64, bool) {
    let mut digits = [0u64; 34];
    let mut ny: i64 = 0;
    let mut t = yc;
    while t != 0 {
        let (q, r) = divPow10_q128r64_128(t, 1);
        digits[ny as usize] = r;
        t = q;
        ny += 1;
    }
    let mut z: u128 = 0;
    let mut r: u128 = 0;
    let limit = powerOfTen128(35);
    let mut e = yq - xq;
    let mut i = ny - 1;
    loop {
        let mut d: u64 = 0;
        if i >= 0 {
            d = digits[i as usize];
        } else if z >= limit {
            break;
        } else {
            e -= 1;
        }
        r = (r << 3).wrapping_add(r << 1).wrapping_add(d as u128); // below 10 xc, under 2^117
        let mut qd: u64 = 0;
        while r >= xc {
            r -= xc;
            qd += 1;
        }
        z = (z << 3).wrapping_add(z << 1).wrapping_add(qd as u128);
        i -= 1;
    }
    (z, e, r == 0)
}

/// z 10^e, a little more (when !exact: z is y/x cut short) or a little less (exact: z less 1
/// and above a half), rounded.
fn arcQuotientRounded(
    neg: bool,
    z: u128,
    e: i64,
    exactQ: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let z = if exactQ { z - 1 } else { z };
    finalize_128_ctxnull(
        neg,
        e,
        U128(z),
        if exactQ {
            RESIDUE_GT_HALF
        } else {
            RESIDUE_LT_HALF
        },
        rounding,
        ctxnull,
    )
}

/// The angle of the point ((-1)^left xc 10^xq, yc 10^yq), both nonzero and finite, with the
/// sign neg, in radians or, if pi, in half-revolutions; not an exact result.
fn inverseTrigImpl(
    pi: bool,
    neg: bool,
    left: bool,
    yc: u128,
    yq: i64,
    xc: u128,
    xq: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let ny = digitLen_u128(yc as u64, (yc >> 64) as u64);
    let nx = digitLen_u128(xc as u64, (xc >> 64) as u64);
    let delta = (yq + ny) - (xq + nx); // y/x in (10^(delta - 1), 10^(delta + 1))
    if delta >= 40 {
        // pi/2 less (or, left, more) x/y, below 10^-39
        if pi {
            return fixedNudge(neg, 5, -1, left, rounding, ctxnull);
        }
        return arcHalfPi(neg, rounding, ctxnull);
    }
    if delta <= -40 {
        // y/x below 10^-39
        if left {
            // pi less it
            if pi {
                return fixedNudge(neg, 1, 0, false, rounding, ctxnull);
            }
            return arcFullPi(neg, rounding, ctxnull);
        }
        if !pi {
            // y/x less a relative 10^-78 at most: 36 digits leave it on the same side of each
            // half
            let (z, e, exactQ) = arcQuotient(yc, yq, xc, xq);
            return arcQuotientRounded(neg, z, e, exactQ, rounding, ctxnull);
        }
        // (y/x)/pi, its series' second term below 10^-78 of the first: y/x moved to 10^-40,
        // and the power of ten after
        let q = -40 - ny + nx;
        let e10 = (yq - xq) - q;
        if let Some(r) = fixedPointAngle(true, neg, false, yc, xc, q, e10, rounding, ctxnull) {
            return r;
        }
        return base2FloatAngle(
            ArcFunction::ARC_FUNCTION_ATAN2,
            true,
            neg,
            false,
            yc,
            yq,
            xc,
            xq,
            rounding,
            ctxnull,
        );
    }
    if let Some(r) = fixedPointAngle(pi, neg, left, yc, xc, yq - xq, 0, rounding, ctxnull) {
        return r;
    }
    if !pi && !left && (delta <= -3) {
        if let Some(r) = fixedPointArcNearZero(false, neg, yc, xc, yq - xq, rounding, ctxnull) {
            return r;
        }
    }
    if !pi && !left && (delta <= -19) {
        // A y/x below 10^-18 that is exact in 36 digits leaves atan(y/x) = y/x (1 - (y/x)^2/3
        // + ...) too near it for the fixed-point bound; it is y/x nudged down.
        let (z, e, exactQ) = arcQuotient(yc, yq, xc, xq);
        if exactQ {
            return arcQuotientRounded(neg, z, e, true, rounding, ctxnull);
        }
    }
    base2FloatAngle(
        ArcFunction::ARC_FUNCTION_ATAN2,
        pi,
        neg,
        left,
        yc,
        yq,
        xc,
        xq,
        rounding,
        ctxnull,
    )
}

/// atan or atanPi
fn arcTangent(pi: bool, x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = arcTangent(pi, x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    let neg = d128_signFlag(x);
    if d128_isInfinite(x) {
        // 9.2.1
        return if pi {
            arcExact(neg, 5, -1, ctxnull)
        } else {
            arcHalfPi(neg, rounding, ctxnull)
        };
    }
    if d128_isZero(x) {
        return d128_zero(neg, 0);
    }
    let c = d128_u128(x).0;
    let q = d128_qExp(x);
    let n = digitLen_u128(c as u64, (c >> 64) as u64);
    if pi && (q + n == 1) && (q <= 0) && (c == powerOfTen128(n - 1)) {
        return arcExact(neg, 25, -2, ctxnull); // atanPi(+-1)
    }
    if !pi && (q + n <= -20) {
        return fixedNudge(neg, c, q, false, rounding, ctxnull); // x - x^3/3
    }
    inverseTrigImpl(pi, neg, false, c, q, 1, 0, rounding, ctxnull)
}

/// asin, acos or their half-revolution forms
fn arcSineCosine(
    acos: bool,
    pi: bool,
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = arcSineCosine(acos, pi, x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    if d128_isInfinite(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::OUTSIDE_DOMAIN,
            D128_QNAN0,
        );
    }
    let neg = d128_signFlag(x);
    if d128_isZero(x) {
        if !acos {
            return d128_zero(neg, 0);
        }
        return if pi {
            arcExact(false, 5, -1, ctxnull)
        } else {
            arcHalfPi(false, rounding, ctxnull)
        };
    }
    let c = d128_u128(x).0;
    let q = d128_qExp(x);
    let n = digitLen_u128(c as u64, (c >> 64) as u64);
    let sci = q + n;
    if sci >= 1 {
        // |x| at least 1
        if (sci > 1) || (q > 0) || (powerOfTen128(n - 1) < c) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::OUTSIDE_DOMAIN,
                D128_QNAN0,
            );
        }
        if !acos {
            // +-1
            return if pi {
                arcExact(neg, 5, -1, ctxnull)
            } else {
                arcHalfPi(neg, rounding, ctxnull)
            };
        }
        if !neg {
            return d128_zero(false, 0); // 9.2.1
        }
        return if pi {
            arcExact(false, 1, 0, ctxnull)
        } else {
            arcFullPi(false, rounding, ctxnull)
        };
    }
    if acos {
        if sci <= -36 {
            // pi/2 less x, x below a thousandth of a unit of pi/2's last digit
            if pi {
                return fixedNudge(false, 5, -1, neg, rounding, ctxnull);
            }
            return arcHalfPi(false, rounding, ctxnull);
        }
    } else if !pi && (sci <= -20) {
        return fixedNudge(neg, c, q, true, rounding, ctxnull); // x + x^3/6
    } else if pi && (sci <= -40) {
        // x / pi: as atanPi, the terms in x^3 below 10^-78 of it
        let qs = -40 - n;
        let e10 = q - qs;
        if let Some(r) = fixedPointAngle(true, neg, false, c, 1, qs, e10, rounding, ctxnull) {
            return r;
        }
        return base2FloatAngle(
            ArcFunction::ARC_FUNCTION_ASIN,
            true,
            neg,
            false,
            c,
            q,
            0,
            0,
            rounding,
            ctxnull,
        );
    }
    if let Some(r) = fixedPointArcSinCos(acos, pi, neg, c, q, rounding, ctxnull) {
        return r;
    }
    if !acos && !pi && (sci <= -3) {
        if let Some(r) = fixedPointArcNearZero(true, neg, c, 1, q, rounding, ctxnull) {
            return r;
        }
    }
    if acos {
        return base2FloatAngle(
            ArcFunction::ARC_FUNCTION_ACOS,
            pi,
            false,
            neg,
            0,
            0,
            c,
            q,
            rounding,
            ctxnull,
        );
    }
    base2FloatAngle(
        ArcFunction::ARC_FUNCTION_ASIN,
        pi,
        neg,
        false,
        c,
        q,
        0,
        0,
        rounding,
        ctxnull,
    )
}

/// c 10^k, below 10^34
fn scaleTen(c: u128, k: i64) -> u128 {
    let mut c = c;
    let mut k = k;
    while k > 0 {
        let t = p10lo(if k < 19 { k } else { 19 });
        c = ((c as u64 as u128) * (t as u128))
            .wrapping_add((((c >> 64) as u64).wrapping_mul(t) as u128) << 64);
        k -= 19;
    }
    c
}

/// atan2 or atan2Pi of (y, x)
fn arcTangent2(pi: bool, y: D128, x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = arcTangent2(pi, y, x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNaN(y) || d128_isNaN(x) {
        return ctxNanOperand2_ctxnull(ctxnull, y, x);
    }
    let neg = d128_signFlag(y);
    let left = d128_signFlag(x);
    let yinf = d128_isInfinite(y);
    let xinf = d128_isInfinite(x);
    let yzero = !yinf && d128_isZero(y);
    let xzero = !xinf && d128_isZero(x);
    // 9.2.1's special cases: constants, inexact unless 0 in radians, exact in half-revolutions
    if yzero {
        if !left {
            return d128_zero(neg, 0);
        }
        return if pi {
            arcExact(neg, 1, 0, ctxnull)
        } else {
            arcFullPi(neg, rounding, ctxnull)
        };
    }
    if yinf {
        if xinf {
            if pi {
                return arcExact(neg, if left { 75 } else { 25 }, -2, ctxnull);
            }
            if left {
                return arcConstant(
                    neg,
                    TRIG_DEC_3PI_OVER_4_C,
                    -33,
                    TRIG_DEC_3PI_OVER_4_ABOVE_HALF,
                    rounding,
                    ctxnull,
                );
            }
            return arcConstant(
                neg,
                TRIG_DEC_PI_OVER_4_C,
                -34,
                TRIG_DEC_PI_OVER_4_ABOVE_HALF,
                rounding,
                ctxnull,
            );
        }
        return if pi {
            arcExact(neg, 5, -1, ctxnull)
        } else {
            arcHalfPi(neg, rounding, ctxnull)
        };
    }
    if xinf {
        if !left {
            return d128_zero(neg, 0);
        }
        return if pi {
            arcExact(neg, 1, 0, ctxnull)
        } else {
            arcFullPi(neg, rounding, ctxnull)
        };
    }
    if xzero {
        return if pi {
            arcExact(neg, 5, -1, ctxnull)
        } else {
            arcHalfPi(neg, rounding, ctxnull)
        };
    }
    let yc = d128_u128(y).0;
    let xc = d128_u128(x).0;
    let yq = d128_qExp(y);
    let xq = d128_qExp(x);
    if pi {
        // |y| = |x|: +-1/4 or +-3/4
        let ny = digitLen_u128(yc as u64, (yc >> 64) as u64);
        let nx = digitLen_u128(xc as u64, (xc >> 64) as u64);
        if yq + ny == xq + nx {
            // aligned: the one with the larger exponent times 10^(the difference), below 10^34
            let k = yq - xq;
            let a = if k > 0 { scaleTen(yc, k) } else { yc };
            let b = if k < 0 { scaleTen(xc, -k) } else { xc };
            if a == b {
                return arcExact(neg, if left { 75 } else { 25 }, -2, ctxnull);
            }
        }
    }
    inverseTrigImpl(pi, neg, left, yc, yq, xc, xq, rounding, ctxnull)
}

// MARK: - The four entry points of each (C's ONE_OPERAND_ENTRIES and TWO_OPERAND_ENTRIES)

pub(crate) fn d128_asin_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcSineCosine(false, false, x, rounding, ctxnull)
}
pub(crate) fn d128_asin_tte(x: D128) -> D128 {
    arcSineCosine(false, false, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_asin_rnd(x: D128, rnd: Round) -> D128 {
    arcSineCosine(false, false, x, rnd, None)
}
pub(crate) fn d128_asin_ctx(x: D128, ctx: &Context) -> D128 {
    arcSineCosine(false, false, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_acos_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcSineCosine(true, false, x, rounding, ctxnull)
}
pub(crate) fn d128_acos_tte(x: D128) -> D128 {
    arcSineCosine(true, false, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_acos_rnd(x: D128, rnd: Round) -> D128 {
    arcSineCosine(true, false, x, rnd, None)
}
pub(crate) fn d128_acos_ctx(x: D128, ctx: &Context) -> D128 {
    arcSineCosine(true, false, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_atan_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcTangent(false, x, rounding, ctxnull)
}
pub(crate) fn d128_atan_tte(x: D128) -> D128 {
    arcTangent(false, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_atan_rnd(x: D128, rnd: Round) -> D128 {
    arcTangent(false, x, rnd, None)
}
pub(crate) fn d128_atan_ctx(x: D128, ctx: &Context) -> D128 {
    arcTangent(false, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_asinPi_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcSineCosine(false, true, x, rounding, ctxnull)
}
pub(crate) fn d128_asinPi_tte(x: D128) -> D128 {
    arcSineCosine(false, true, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_asinPi_rnd(x: D128, rnd: Round) -> D128 {
    arcSineCosine(false, true, x, rnd, None)
}
pub(crate) fn d128_asinPi_ctx(x: D128, ctx: &Context) -> D128 {
    arcSineCosine(false, true, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_acosPi_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcSineCosine(true, true, x, rounding, ctxnull)
}
pub(crate) fn d128_acosPi_tte(x: D128) -> D128 {
    arcSineCosine(true, true, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_acosPi_rnd(x: D128, rnd: Round) -> D128 {
    arcSineCosine(true, true, x, rnd, None)
}
pub(crate) fn d128_acosPi_ctx(x: D128, ctx: &Context) -> D128 {
    arcSineCosine(true, true, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_atanPi_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    arcTangent(true, x, rounding, ctxnull)
}
pub(crate) fn d128_atanPi_tte(x: D128) -> D128 {
    arcTangent(true, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_atanPi_rnd(x: D128, rnd: Round) -> D128 {
    arcTangent(true, x, rnd, None)
}
pub(crate) fn d128_atanPi_ctx(x: D128, ctx: &Context) -> D128 {
    arcTangent(true, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_atan2_rnd_ctxnull(
    y: D128,
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    arcTangent2(false, y, x, rounding, ctxnull)
}
pub(crate) fn d128_atan2_tte(y: D128, x: D128) -> D128 {
    arcTangent2(false, y, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_atan2_rnd(y: D128, x: D128, rnd: Round) -> D128 {
    arcTangent2(false, y, x, rnd, None)
}
pub(crate) fn d128_atan2_ctx(y: D128, x: D128, ctx: &Context) -> D128 {
    arcTangent2(false, y, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_atan2Pi_rnd_ctxnull(
    y: D128,
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    arcTangent2(true, y, x, rounding, ctxnull)
}
pub(crate) fn d128_atan2Pi_tte(y: D128, x: D128) -> D128 {
    arcTangent2(true, y, x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_atan2Pi_rnd(y: D128, x: D128, rnd: Round) -> D128 {
    arcTangent2(true, y, x, rnd, None)
}
pub(crate) fn d128_atan2Pi_ctx(y: D128, x: D128, ctx: &Context) -> D128 {
    arcTangent2(true, y, x, ctx.round, Some(ctx))
}
