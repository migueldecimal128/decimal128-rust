// exp(x) = e^x and exp10(x) = 10^x. A finite non-zero x is computed in fixed point
// first (fixed_point_elementary.rs, decimal128-c-libbid's method), which decides nearly
// every result; the rest are computed in multiple precision to as many digits as the
// rounding needs (multi_precision_elementary.rs, Go's math/decimal method). Either way the
// result is rounded once: correctly rounded in every rounding direction.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;

// MARK: - exp ladder

pub(crate) fn d128_exp_tte(x: D128) -> D128 {
    d128_exp_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_exp_rnd(x: D128, rnd: Round) -> D128 {
    d128_exp_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_exp_ctx(x: D128, ctx: &Context) -> D128 {
    d128_exp_rnd_ctxnull(x, ctx.round, Some(ctx))
}
/// IEEE 754-2019 Section 9.2 exp(x) = e^x, computed in multiple precision and
/// rounded once: correctly rounded in every rounding direction.
pub(crate) fn d128_exp_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_exp_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    expDispatch(x, false, rounding, ctxnull)
}

// MARK: - exp10 ladder

pub(crate) fn d128_exp10_tte(x: D128) -> D128 {
    d128_exp10_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_exp10_rnd(x: D128, rnd: Round) -> D128 {
    d128_exp10_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_exp10_ctx(x: D128, ctx: &Context) -> D128 {
    d128_exp10_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_exp10_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_exp10_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    expDispatch(x, true, rounding, ctxnull)
}

// MARK: - Dispatch

fn expDispatch(x: D128, isExp10: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isFIN(x) {
        if d128_isZER(x) {
            return d128_fromInt64(1); // exp(±0) = 1 exactly
        }
        // |x| >= 10^6: the result overflows (x > 0) or underflows to 0 (x < 0).
        if d128_sciExp(x) >= 6 {
            return if d128_signFlag(x) {
                finalizeUnderflowFullySwamped(false, rounding, ctxnull)
            } else {
                finalizeOverflow_ctxnull(false, rounding, ctxnull)
            };
        }
        let fixed = if isExp10 {
            fixedPointExp10(x, rounding, ctxnull)
        } else {
            fixedPointExp(x, rounding, ctxnull)
        };
        if let Some(r) = fixed {
            return r;
        }
        let d = unpackedFromD128(x);
        let r = if isExp10 {
            multiPrecisionExp10_128(d)
        } else {
            multiPrecisionExp128(d)
        };
        return roundUnroundedResult_ctxnull(r, rounding, ctxnull);
    }
    if d128_isNAN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if d128_signFlag(x) {
        return d128_zero(false, 0); // exp(−∞) = +0
    }
    D128_POS_INFINITY // exp(+∞) = +∞
}
