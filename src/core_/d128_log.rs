// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Natural log, base-2 log and base-10 log. A finite x above zero is computed in fixed point first
// (fixed_point_elementary.rs, decimal128-c-libbid's method), which decides nearly every
// result; the rest are computed in multiple precision to as many digits as the rounding
// needs (multi_precision_elementary.rs, Go's math/decimal method). Either way the result
// is rounded once: correctly rounded in every rounding direction.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

// MARK: - log ladder

pub(crate) fn d128_log_tte(x: D128) -> D128 {
    d128_log_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_log_rnd(x: D128, rnd: Round) -> D128 {
    d128_log_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_log_ctx(x: D128, ctx: &Context) -> D128 {
    d128_log_rnd_ctxnull(x, ctx.round, Some(ctx))
}
/// IEEE 754-2019 Section 9.2 log(x), the natural logarithm, computed in multiple
/// precision and rounded once: correctly rounded in every rounding direction.
pub(crate) fn d128_log_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_log_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logDispatch(x, FIXED_POINT_BASE_E, rounding, ctxnull)
}

// MARK: - log2 ladder

pub(crate) fn d128_log2_tte(x: D128) -> D128 {
    d128_log2_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_log2_rnd(x: D128, rnd: Round) -> D128 {
    d128_log2_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_log2_ctx(x: D128, ctx: &Context) -> D128 {
    d128_log2_rnd_ctxnull(x, ctx.round, Some(ctx))
}
/// IEEE 754-2019 Section 9.2 log2(x), correctly rounded: exact (k) for x = 2^k.
pub(crate) fn d128_log2_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_log2_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logDispatch(x, FIXED_POINT_BASE_2, rounding, ctxnull)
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
    logDispatch(x, FIXED_POINT_BASE_10, rounding, ctxnull)
}

// MARK: - Dispatch (IEEE 754-2019 §9.2 special cases)

/// The IEEE 754-2019 Section 9.2 special cases of log, log2 and log10 (zero,
/// negative, NaN, infinity, and log10 of an exact power of ten); any other
/// finite x goes to logImplFNZ.
fn logDispatch(x: D128, base: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isFinite(x) {
        if d128_isZero(x) {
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
        if base == FIXED_POINT_BASE_10 && isExactPowerOf10(x) {
            // log10(10^n) = n exactly — no rounding, no inexact flag.
            return d128_fromInt64(d128_sciExp(x));
        }
        return logImplFNZ(x, base, rounding, ctxnull);
    }
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isInfinite(x));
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

/// ln(x), log2(x) or log10(x) for a finite x above zero, rounded once into D128. ln(1) =
/// 0 is the one exact natural log; log10's exact results take the fast path above; log2 of
/// a power of two, 2^k, is k, which the fixed point leaves undecided and the
/// multiple-precision path finds.
fn logImplFNZ(x: D128, base: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if let Some(r) = fixedPointLog(x, base, rounding, ctxnull) {
        return r;
    }
    let d = unpackedFromD128(x);
    let u = if base == FIXED_POINT_BASE_2 {
        multiPrecisionLog2_128(d)
    } else {
        multiPrecisionLog128(d, base == FIXED_POINT_BASE_10)
    };
    roundUnroundedResult_ctxnull(u, rounding, ctxnull)
}

/// True iff x is exactly an integer power of ten (1*10^n) -- the log10 fast path.
pub(crate) fn isExactPowerOf10(x: D128) -> bool {
    let digit_len = d128_digitLen(x);
    let c = d128_u128(x);
    cmp_int_128x128_pow10(c.dw0(), c.dw1(), digit_len - 1) == 0
}
