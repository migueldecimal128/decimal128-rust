// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 sinPi, cosPi and tanPi: sin, cos and tan of pi x, x in
// half-revolutions, correctly rounded in every rounding direction. The exact results are the
// zeros and poles of 9.2.1 and the values 1 and -1, with the preferred exponent 0 (9.2.2).
// Every other result is inexact: for a rational x, sin pi x is rational only at 0, +-1/2 and
// +-1 (Niven), and +-1/2 needs an x of the form n + 1/6, which is not a decimal; tan pi x
// likewise only at 0 and +-1.
//
// Ported from decimal128-c c8ddff1 (core/src/D128TrigPi.c). x = c 10^-k is reduced exactly,
// in integers: its fraction of a revolution (2 half-revolutions; 1 for tanPi) is N / 10^k,
// which the symmetries fold to g in (0, 1/4], and the result is sin, cos, tan or cot of pi g.
// An integer x (k at most 0) and the folds that land on 0, 1/4 or 1/2 are the exact results;
// the rest go to the fixed-point kernels (fixed_point_trig.rs) or, when their error bound does
// not decide the rounding, to the base-2 float kernel (base2_float_kernel.rs).

use super::base2_float_kernel::{TrigPiFunction, base2FloatTrigPi};
use super::fixed_point_elementary::fixedNudge;
use super::fixed_point_trig::{fixedFractionOfTen, fixedPointTrigPi};
use super::multi_precision_elementary::powerOfTen128;
use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

fn kernel(
    fn_: TrigPiFunction,
    neg: bool,
    n: u128,
    k: i64,
    a: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if (fn_ == TrigPiFunction::TRIG_PI_FUNCTION_COS)
        && (digitLen_u128(n as u64, (n >> 64) as u64) - k <= -18)
    {
        // cos pi g = 1 - (pi g)^2/2 + ..., g below 10^-18: less than a tenth of a unit below 1
        return fixedNudge(neg, 1, 0, false, rounding, ctxnull);
    }
    if let Some(r) = fixedPointTrigPi(fn_, neg, n, k, a, rounding, ctxnull) {
        return r;
    }
    base2FloatTrigPi(fn_, neg, n, k, a, rounding, ctxnull)
}

fn one(neg: bool, ctxnull: Option<&Context>) -> D128 {
    d128_fromInt64QExp_ctxnull(if neg { -1 } else { 1 }, 0, ctxnull)
}

fn trigPiImpl(fn_: TrigPiFunction, x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = trigPiImpl(fn_, x, Round::ROUND_TOWARD_ZERO, Some(&tz));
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
    let xneg = d128_signFlag(x);
    let c = d128_u128(x).0;
    let k = -d128_qExp(x);
    if (c == 0) || (k <= 0) {
        // an integer: its multiples of 10 are even
        let odd = (k == 0) && ((c & 1) != 0);
        if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_COS {
            return one(odd, ctxnull);
        }
        return d128_zero(
            if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_TAN {
                xneg != odd
            } else {
                xneg
            },
            0,
        ); // 9.2.1
    }
    if k > 34 {
        // |x| below 1/10
        return kernel(
            fn_,
            if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_COS {
                false
            } else {
                xneg
            },
            c,
            k,
            0,
            rounding,
            ctxnull,
        );
    }
    // |x| = m + lo / 10^k, m odd or even
    let d = powerOfTen128(k);
    let (mut lo, odd) = fixedFractionOfTen(c, k);
    if lo == 0 {
        if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_COS {
            return one(odd, ctxnull);
        }
        return d128_zero(
            if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_TAN {
                xneg != odd
            } else {
                xneg
            },
            0,
        );
    }
    let mut lo2 = lo + lo;
    if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_TAN {
        if lo2 == d {
            return ctxSignalDivByZero_ctxnull(ctxnull, xneg != odd); // 9.2.1
        }
        let mut neg = xneg;
        if d < lo2 {
            // tan pi (1 - f) = -tan pi f
            lo = d - lo;
            lo2 = lo + lo;
            neg = !neg;
        }
        let lo4 = lo2 + lo2;
        if lo4 == d {
            return one(neg, ctxnull);
        }
        if lo4 < d {
            return kernel(
                TrigPiFunction::TRIG_PI_FUNCTION_TAN,
                neg,
                lo,
                k,
                0,
                rounding,
                ctxnull,
            );
        }
        // tan pi f = cot pi (1/2 - f)
        return kernel(
            TrigPiFunction::TRIG_PI_FUNCTION_COT,
            neg,
            d - lo2,
            k,
            1,
            rounding,
            ctxnull,
        );
    }
    // sin pi (m + f) = (-1)^m sin pi f, cos pi (m + f) = (-1)^m cos pi f
    let mut neg = if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_SIN {
        xneg != odd
    } else {
        odd
    };
    if d < lo2 {
        // sin pi (1 - f) = sin pi f, cos pi (1 - f) = -cos pi f
        lo = d - lo;
        lo2 = lo + lo;
        if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_COS {
            neg = !neg;
        }
    }
    if lo2 >= d {
        // f = 1/2
        return if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_SIN {
            one(neg, ctxnull)
        } else {
            d128_zero(false, 0)
        };
    }
    let lo4 = lo2 + lo2;
    let near = d >= lo4; // f at most 1/4: the kernel of the function itself
    let kn = if (fn_ == TrigPiFunction::TRIG_PI_FUNCTION_SIN) == near {
        TrigPiFunction::TRIG_PI_FUNCTION_SIN
    } else {
        TrigPiFunction::TRIG_PI_FUNCTION_COS
    };
    if near {
        return kernel(kn, neg, lo, k, 0, rounding, ctxnull);
    }
    kernel(kn, neg, d - lo2, k, 1, rounding, ctxnull) // sin pi f = cos pi (1/2 - f)
}

// MARK: - The four entry points of each (C's TRIG_PI_ENTRIES)

pub(crate) fn d128_sinPi_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    trigPiImpl(TrigPiFunction::TRIG_PI_FUNCTION_SIN, x, rounding, ctxnull)
}
pub(crate) fn d128_sinPi_tte(x: D128) -> D128 {
    trigPiImpl(
        TrigPiFunction::TRIG_PI_FUNCTION_SIN,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_sinPi_rnd(x: D128, rnd: Round) -> D128 {
    trigPiImpl(TrigPiFunction::TRIG_PI_FUNCTION_SIN, x, rnd, None)
}
pub(crate) fn d128_sinPi_ctx(x: D128, ctx: &Context) -> D128 {
    trigPiImpl(
        TrigPiFunction::TRIG_PI_FUNCTION_SIN,
        x,
        ctx.round,
        Some(ctx),
    )
}

pub(crate) fn d128_cosPi_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    trigPiImpl(TrigPiFunction::TRIG_PI_FUNCTION_COS, x, rounding, ctxnull)
}
pub(crate) fn d128_cosPi_tte(x: D128) -> D128 {
    trigPiImpl(
        TrigPiFunction::TRIG_PI_FUNCTION_COS,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_cosPi_rnd(x: D128, rnd: Round) -> D128 {
    trigPiImpl(TrigPiFunction::TRIG_PI_FUNCTION_COS, x, rnd, None)
}
pub(crate) fn d128_cosPi_ctx(x: D128, ctx: &Context) -> D128 {
    trigPiImpl(
        TrigPiFunction::TRIG_PI_FUNCTION_COS,
        x,
        ctx.round,
        Some(ctx),
    )
}

pub(crate) fn d128_tanPi_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    trigPiImpl(TrigPiFunction::TRIG_PI_FUNCTION_TAN, x, rounding, ctxnull)
}
pub(crate) fn d128_tanPi_tte(x: D128) -> D128 {
    trigPiImpl(
        TrigPiFunction::TRIG_PI_FUNCTION_TAN,
        x,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
pub(crate) fn d128_tanPi_rnd(x: D128, rnd: Round) -> D128 {
    trigPiImpl(TrigPiFunction::TRIG_PI_FUNCTION_TAN, x, rnd, None)
}
pub(crate) fn d128_tanPi_ctx(x: D128, ctx: &Context) -> D128 {
    trigPiImpl(
        TrigPiFunction::TRIG_PI_FUNCTION_TAN,
        x,
        ctx.round,
        Some(ctx),
    )
}
