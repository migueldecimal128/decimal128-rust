// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 sinh, cosh, tanh, asinh, acosh and atanh, correctly rounded in
// every rounding direction. Each result is inexact except at the 9.2.1 values (0, 1,
// infinities); an exact zero takes the preferred exponent 0 (9.2.2).
//
// Ported from decimal128-c a319f6e and e8ef54e (core/src/D128Hyperbolic.c), which ported it
// from decimal128-c-libbid 648b420 (src/bid128_trig.c, hyper): the special values of IEEE
// 754-2019 9.2.1; for |x| below 10^-20, x (or 1 for cosh) nudged by the next term of the
// series; tanh of |x| from 100 up, 1 nudged down; sinh and cosh of |x| from 10^5 up,
// overflow; the rest in fixed point (fixed_point_hyperbolic.rs) or, when its error bound does
// not decide the rounding, in the base-2 float kernel (base2_float_kernel.rs): correctly
// rounded. None of these values is exact: a function of a nonzero algebraic number with a
// transcendental value (Lindemann-Weierstrass).

use super::base2_float_kernel::{HyperbolicFunction, base2FloatHyperbolic};
use super::fixed_point_elementary::fixedNudge;
use super::fixed_point_hyperbolic::fixedPointHyperbolic;
use super::multi_precision_elementary::powerOfTen128;
use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

fn hyperbolicImpl(
    fn_: HyperbolicFunction,
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = hyperbolicImpl(fn_, x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    let mut neg = d128_signFlag(x);
    if d128_isInfinite(x) {
        if (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH)
            || ((fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH) && neg)
        {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::OUTSIDE_DOMAIN,
                D128_QNAN0,
            );
        }
        if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH {
            return d128_fromInt64QExp_ctxnull(if neg { -1 } else { 1 }, 0, ctxnull);
        }
        return if (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH) || !neg {
            D128_POS_INFINITY
        } else {
            D128_NEG_INFINITY
        };
    }
    if d128_isZero(x) {
        if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH {
            return d128_fromInt64QExp_ctxnull(1, 0, ctxnull);
        }
        if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::OUTSIDE_DOMAIN,
                D128_QNAN0,
            );
        }
        return d128_zero(neg, 0);
    }
    let c = d128_u128(x).0;
    let q = d128_qExp(x);
    let n = digitLen_u128(c as u64, (c >> 64) as u64);
    if (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH)
        || (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH)
    {
        let one = (q + n == 1) && (c == powerOfTen128(n - 1));
        let below = q + n < 1;
        if one && (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH) {
            return ctxSignalDivByZero_ctxnull(ctxnull, neg);
        }
        if one && !neg {
            return d128_zero(false, 0); // acosh(1)
        }
        if if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH {
            !below
        } else {
            below || neg
        } {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::OUTSIDE_DOMAIN,
                D128_QNAN0,
            );
        }
    }
    if q + n <= -20 {
        // 1 + x^2/2, or x and a term in x^3
        if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH {
            return fixedNudge(false, 1, 0, true, rounding, ctxnull);
        }
        return fixedNudge(
            neg,
            c,
            q,
            (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH)
                || (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH),
            rounding,
            ctxnull,
        );
    }
    if (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH) && (q + n > 2) {
        return fixedNudge(neg, 1, 0, false, rounding, ctxnull); // 1 - 2e^-2|x|
    }
    if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH {
        neg = false;
    }
    if ((fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH)
        || (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH))
        && (q + n > 5)
    {
        return finalizeOverflow_ctxnull(neg, rounding, ctxnull);
    }
    if let Some(r) = fixedPointHyperbolic(fn_, neg, c, q, rounding, ctxnull) {
        return r;
    }
    base2FloatHyperbolic(fn_, neg, c, q, rounding, ctxnull)
}

// MARK: - The four entry points of each (C's HYPERBOLIC_ENTRIES)

pub(crate) fn d128_sinh_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH,
        x,
        rounding,
        ctxnull,
    )
}
pub(crate) fn d128_sinh_tte(x: D128) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_sinh_rnd(x: D128, rnd: Round) -> D128 {
    hyperbolicImpl(HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH, x, rnd, None)
}
pub(crate) fn d128_sinh_ctx(x: D128, ctx: &Context) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH,
        x,
        ctx.round,
        Some(ctx),
    )
}

pub(crate) fn d128_cosh_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH,
        x,
        rounding,
        ctxnull,
    )
}
pub(crate) fn d128_cosh_tte(x: D128) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_cosh_rnd(x: D128, rnd: Round) -> D128 {
    hyperbolicImpl(HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH, x, rnd, None)
}
pub(crate) fn d128_cosh_ctx(x: D128, ctx: &Context) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH,
        x,
        ctx.round,
        Some(ctx),
    )
}

pub(crate) fn d128_tanh_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH,
        x,
        rounding,
        ctxnull,
    )
}
pub(crate) fn d128_tanh_tte(x: D128) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_tanh_rnd(x: D128, rnd: Round) -> D128 {
    hyperbolicImpl(HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH, x, rnd, None)
}
pub(crate) fn d128_tanh_ctx(x: D128, ctx: &Context) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH,
        x,
        ctx.round,
        Some(ctx),
    )
}

pub(crate) fn d128_asinh_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ASINH,
        x,
        rounding,
        ctxnull,
    )
}
pub(crate) fn d128_asinh_tte(x: D128) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ASINH,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_asinh_rnd(x: D128, rnd: Round) -> D128 {
    hyperbolicImpl(HyperbolicFunction::HYPERBOLIC_FUNCTION_ASINH, x, rnd, None)
}
pub(crate) fn d128_asinh_ctx(x: D128, ctx: &Context) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ASINH,
        x,
        ctx.round,
        Some(ctx),
    )
}

pub(crate) fn d128_acosh_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH,
        x,
        rounding,
        ctxnull,
    )
}
pub(crate) fn d128_acosh_tte(x: D128) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_acosh_rnd(x: D128, rnd: Round) -> D128 {
    hyperbolicImpl(HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH, x, rnd, None)
}
pub(crate) fn d128_acosh_ctx(x: D128, ctx: &Context) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH,
        x,
        ctx.round,
        Some(ctx),
    )
}

pub(crate) fn d128_atanh_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH,
        x,
        rounding,
        ctxnull,
    )
}
pub(crate) fn d128_atanh_tte(x: D128) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_atanh_rnd(x: D128, rnd: Round) -> D128 {
    hyperbolicImpl(HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH, x, rnd, None)
}
pub(crate) fn d128_atanh_ctx(x: D128, ctx: &Context) -> D128 {
    hyperbolicImpl(
        HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH,
        x,
        ctx.round,
        Some(ctx),
    )
}
