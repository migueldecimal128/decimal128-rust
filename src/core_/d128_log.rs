// Natural log and base-10 log. A finite x above zero is computed in fixed point first
// (fixed_point_elementary.rs, decimal128-c-libbid's method), which decides nearly every
// result; the rest are computed in multiple precision to as many digits as the rounding
// needs (multi_precision_elementary.rs, Go's math/decimal method). Either way the result
// is rounded once: correctly rounded in every rounding direction.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

// MARK: - ln ladder

pub(crate) fn d128_ln_tte(x: D128) -> D128 {
    d128_ln_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_ln_rnd(x: D128, rnd: Round) -> D128 {
    d128_ln_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_ln_ctx(x: D128, ctx: &Context) -> D128 {
    d128_ln_rnd_ctxnull(x, ctx.round, Some(ctx))
}
/// IEEE 754-2019 Section 9.2 log(x), the natural logarithm, computed in multiple
/// precision and rounded once: correctly rounded in every rounding direction.
pub(crate) fn d128_ln_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_ln_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logDispatch(x, false, rounding, ctxnull)
}

// MARK: - log10 ladder

pub(crate) fn d128_log10_tte(x: D128) -> D128 {
    d128_log10_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_log10_rnd(x: D128, rnd: Round) -> D128 {
    d128_log10_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_log10_ctx(x: D128, ctx: &Context) -> D128 {
    d128_log10_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_log10_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_log10_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logDispatch(x, true, rounding, ctxnull)
}

// MARK: - Dispatch (IEEE 754-2019 §9.2 special cases)

/// The IEEE 754-2019 Section 9.2 special cases of log and log10 (zero,
/// negative, NaN, infinity, and log10 of an exact power of ten); any other
/// finite x goes to logImplFNZ.
fn logDispatch(x: D128, isLog10: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isFIN(x) {
        if d128_isZER(x) {
            // log(±0) = −∞, signalling division-by-zero.
            return ctxSignalDivByZero_ctxnull(ctxnull, true);
        }
        if d128_signFlag(x) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::LOG_OF_NEG_NUMBER,
                D128_QNAN0,
            );
        }
        if isLog10 && isExactPowerOf10(x) {
            // log10(10^n) = n exactly — no rounding, no inexact flag.
            return d128_fromInt64(d128_sciExp(x));
        }
        return logImplFNZ(x, isLog10, rounding, ctxnull);
    }
    if d128_isNAN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if d128_signFlag(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::LOG_OF_NEG_NUMBER,
            D128_QNAN0,
        );
    }
    D128_POS_INFINITY // log(+∞) = +∞
}

// MARK: - Magnitude

/// ln(x) or log10(x) for a finite x above zero, rounded once into D128. ln(1) = 0 is
/// the one exact natural log; log10's exact results take the fast path above.
fn logImplFNZ(x: D128, isLog10: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let base = if isLog10 {
        FIXED_POINT_BASE_10
    } else {
        FIXED_POINT_BASE_E
    };
    if let Some(r) = fixedPointLog(x, base, rounding, ctxnull) {
        return r;
    }
    roundUnroundedResult_ctxnull(
        multiPrecisionLog128(unpackedFromD128(x), isLog10),
        rounding,
        ctxnull,
    )
}

/// True iff x is exactly an integer power of ten (1*10^n) -- the log10 fast path.
pub(crate) fn isExactPowerOf10(x: D128) -> bool {
    let digit_len = d128_digitLen(x);
    let c = d128_u128(x);
    cmp_int_128x128_pow10(c.dw0(), c.dw1(), digit_len - 1) == 0
}
