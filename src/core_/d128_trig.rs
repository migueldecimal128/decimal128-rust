// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 sin, cos and tan of x in radians, correctly rounded in every
// rounding direction. Only sin(+-0), tan(+-0) (+-0) and cos(+-0) (+1) are exact, with the
// preferred exponent 0 (9.2.1, 9.2.2): the sine, cosine and tangent of a nonzero algebraic
// number are transcendental (Lindemann-Weierstrass). sin, cos and tan of an infinity are
// invalid.
//
// Ported from decimal128-c 4c4a943 (core/src/D128Trig.c), after decimal128-c-libbid 648b420
// (src/bid128_trig.c, trig) for the special values and the tiny arguments: for |x| below
// 10^-20, x nudged toward zero (sin, x - x^3/6) or away from it (tan, x + x^3/3), and 1 nudged
// down (cos, 1 - x^2/2). The rest in fixed point (fixed_point_trig.rs) for |x| below 10^38,
// with a 4-word series behind it for |x| below 10^-3, and otherwise, or when its error bound
// does not decide the rounding, in the base-2 float kernel (base2_float_kernel.rs), whose
// reduction takes any exponent: correctly rounded.

use super::base2_float_kernel::{TrigFunction, base2FloatTrig};
use super::fixed_point_elementary::fixedNudge;
use super::fixed_point_trig::{fixedPointTrig, fixedPointTrigNearZero};
use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

fn trigImpl(fn_: TrigFunction, x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = trigImpl(fn_, x, Round::ROUND_TOWARD_ZERO, Some(&tz));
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
        if fn_ == TrigFunction::TRIG_FUNCTION_COS {
            return d128_fromInt64QExp_ctxnull(1, 0, ctxnull);
        }
        return d128_zero(neg, 0);
    }
    let c = d128_u128(x).0;
    let q = d128_qExp(x);
    let n = digitLen_u128(c as u64, (c >> 64) as u64);
    if q + n <= -20 {
        // 1 - x^2/2, or x and a term in x^3
        if fn_ == TrigFunction::TRIG_FUNCTION_COS {
            return fixedNudge(false, 1, 0, false, rounding, ctxnull);
        }
        return fixedNudge(
            neg,
            c,
            q,
            fn_ == TrigFunction::TRIG_FUNCTION_TAN,
            rounding,
            ctxnull,
        );
    }
    if q + n <= 38 {
        if let Some(r) = fixedPointTrig(fn_, neg, c, q, rounding, ctxnull) {
            return r;
        }
    }
    if q + n <= -3 {
        if let Some(r) = fixedPointTrigNearZero(fn_, neg, c, q, rounding, ctxnull) {
            return r;
        }
    }
    base2FloatTrig(fn_, neg, c, q, rounding, ctxnull)
}

// MARK: - The four entry points of each (C's TRIG_ENTRIES)

pub(crate) fn d128_sin_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_SIN, x, rounding, ctxnull)
}
pub(crate) fn d128_sin_tte(x: D128) -> D128 {
    trigImpl(
        TrigFunction::TRIG_FUNCTION_SIN,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_sin_rnd(x: D128, rnd: Round) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_SIN, x, rnd, None)
}
pub(crate) fn d128_sin_ctx(x: D128, ctx: &Context) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_SIN, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_cos_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_COS, x, rounding, ctxnull)
}
pub(crate) fn d128_cos_tte(x: D128) -> D128 {
    trigImpl(
        TrigFunction::TRIG_FUNCTION_COS,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_cos_rnd(x: D128, rnd: Round) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_COS, x, rnd, None)
}
pub(crate) fn d128_cos_ctx(x: D128, ctx: &Context) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_COS, x, ctx.round, Some(ctx))
}

pub(crate) fn d128_tan_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_TAN, x, rounding, ctxnull)
}
pub(crate) fn d128_tan_tte(x: D128) -> D128 {
    trigImpl(
        TrigFunction::TRIG_FUNCTION_TAN,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_tan_rnd(x: D128, rnd: Round) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_TAN, x, rnd, None)
}
pub(crate) fn d128_tan_ctx(x: D128, ctx: &Context) -> D128 {
    trigImpl(TrigFunction::TRIG_FUNCTION_TAN, x, ctx.round, Some(ctx))
}
