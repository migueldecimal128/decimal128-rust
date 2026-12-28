// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 logp1 = ln(1 + x), log2p1 = log2(1 + x), log10p1 = log10(1 + x),
// expm1 = e^x - 1, exp2m1 = 2^x - 1 and exp10m1 = 10^x - 1. A finite non-zero x is computed in fixed point
// first (fixed_point_elementary.rs, decimal128-c-libbid's method), which decides nearly
// every result; the rest are computed in multiple precision to as many digits as the
// rounding needs (multi_precision_elementary.rs, Go's math/decimal method). Either way the
// result is rounded once: correctly rounded in every rounding direction. The exact results are log2(1 + x) = k for 1 + x = 2^k, log10(1 + x) = k for
// 1 + x = 10^k, and 2^k - 1 and 10^k - 1 for an integer k when 34 digits hold them.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const LOGP1_BASE_E: i64 = 0;
const LOGP1_BASE_2: i64 = 2;
const LOGP1_BASE_10: i64 = 10;

const D128_LOGP1_ONE: D128 = d128_fromInt64(1);
const D128_EXP10M1_OVERFLOW: D128 = d128_fromInt64(6200);
const D128_EXP2M1_OVERFLOW: D128 = d128_fromInt64(21000);
const D128_MINUS_ONE_MILLION: D128 = d128_fromInt64(-1_000_000);

// MARK: - logp1 / log2p1 / log10p1 ladders

pub(crate) fn d128_logp1_tte(x: D128) -> D128 {
    d128_logp1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_logp1_rnd(x: D128, rnd: Round) -> D128 {
    d128_logp1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_logp1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_logp1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
/// IEEE 754-2019 Section 9.2 logp1(x) = ln(1 + x), computed in multiple precision
/// with one final rounding: accurate for x near 0, where ln(1 + x) composed in
/// decimal128 loses digits. Correctly rounded in every rounding direction.
pub(crate) fn d128_logp1_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_logp1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logP1Dispatch(x, LOGP1_BASE_E, rounding, ctxnull)
}

pub(crate) fn d128_log2p1_tte(x: D128) -> D128 {
    d128_log2p1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_log2p1_rnd(x: D128, rnd: Round) -> D128 {
    d128_log2p1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_log2p1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_log2p1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_log2p1_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_log2p1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logP1Dispatch(x, LOGP1_BASE_2, rounding, ctxnull)
}

pub(crate) fn d128_log10p1_tte(x: D128) -> D128 {
    d128_log10p1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_log10p1_rnd(x: D128, rnd: Round) -> D128 {
    d128_log10p1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_log10p1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_log10p1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_log10p1_rnd_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_log10p1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logP1Dispatch(x, LOGP1_BASE_10, rounding, ctxnull)
}

// MARK: - expm1 / exp2m1 / exp10m1 ladders

pub(crate) fn d128_expm1_tte(x: D128) -> D128 {
    d128_expm1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_expm1_rnd(x: D128, rnd: Round) -> D128 {
    d128_expm1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_expm1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_expm1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_expm1_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_expm1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFinite(x) {
        if d128_isZero(x) {
            return x; // expm1(+-0) = +-0
        }
        return expM1FNZ(x, rounding, ctxnull);
    }
    expM1NonFinite(x, ctxnull)
}

pub(crate) fn d128_exp2m1_tte(x: D128) -> D128 {
    d128_exp2m1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_exp2m1_rnd(x: D128, rnd: Round) -> D128 {
    d128_exp2m1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_exp2m1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_exp2m1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_exp2m1_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_exp2m1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFinite(x) {
        if d128_isZero(x) {
            return x; // exp2m1(+-0) = +-0
        }
        return exp2M1FNZ(x, rounding, ctxnull);
    }
    expM1NonFinite(x, ctxnull)
}

pub(crate) fn d128_exp10m1_tte(x: D128) -> D128 {
    d128_exp10m1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_exp10m1_rnd(x: D128, rnd: Round) -> D128 {
    d128_exp10m1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_exp10m1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_exp10m1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_exp10m1_rnd_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_exp10m1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFinite(x) {
        if d128_isZero(x) {
            return x; // exp10m1(+-0) = +-0
        }
        return exp10M1FNZ(x, rounding, ctxnull);
    }
    expM1NonFinite(x, ctxnull)
}

// MARK: - Special values (IEEE 754-2019 §9.2, LP-6)

/// Log family: -1 -> -inf with divideByZero; below -1 (and -inf) -> invalid; +inf -> +inf.
fn logP1Dispatch(x: D128, base: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isFinite(x) {
        if d128_isZero(x) {
            return x; // +-0, sign and exponent kept
        }
        if d128_signFlag(x) {
            let cmp = cmpMagFnzFnz(x, D128_LOGP1_ONE);
            if cmp == 0 {
                return ctxSignalDivByZero_ctxnull(ctxnull, true);
            }
            if cmp > 0 {
                return ctxSignalInvalidOperation_ctxnull(
                    ctxnull,
                    InvalidCause::LOG_OF_NEG_NUMBER,
                    D128_QNAN0,
                );
            }
        }
        return logP1FNZ(x, base, rounding, ctxnull);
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
    D128_POS_INFINITY
}

/// Exp family: +inf -> +inf, -inf -> -1 exactly, NaN propagates.
fn expM1NonFinite(x: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isInfinite(x));
    if d128_signFlag(x) {
        d128_fromInt64(-1)
    } else {
        D128_POS_INFINITY
    }
}

// MARK: - Log family

/// ln(1 + x) / ln(base) for a finite non-zero x > -1.
fn logP1FNZ(x: D128, base: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if let Some(r) = fixedPointLogOnePlus(x, base, rounding, ctxnull) {
        return r;
    }
    roundUnroundedResult_ctxnull(
        multiPrecisionLogOnePlus128(unpackedFromD128(x), base),
        rounding,
        ctxnull,
    )
}

// MARK: - Exp family

/// e^x - 1 for a finite non-zero x.
fn expM1FNZ(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if !d128_signFlag(x) && (d128_sciExp(x) >= 6) {
        return finalizeOverflow_ctxnull(false, rounding, ctxnull);
    }
    if let Some(r) = fixedPointExpMinusOne(x, FIXED_POINT_BASE_E, rounding, ctxnull) {
        return r;
    }
    // x <= -10^6 is -1 and a little: the multiple-precision path says so without the
    // exponential.
    let t = if d128_sciExp(x) >= 6 {
        D128_MINUS_ONE_MILLION
    } else {
        x
    };
    roundUnroundedResult_ctxnull(
        multiPrecisionExpMinusOne128(unpackedFromD128(t), LOGP1_BASE_E),
        rounding,
        ctxnull,
    )
}

/// 10^x - 1 for a finite non-zero x.
fn exp10M1FNZ(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if !d128_signFlag(x) && (cmpMagFnzFnz(x, D128_EXP10M1_OVERFLOW) > 0) {
        return finalizeOverflow_ctxnull(false, rounding, ctxnull); // x > 6200
    }
    if let Some(r) = fixedPointExpMinusOne(x, FIXED_POINT_BASE_10, rounding, ctxnull) {
        return r;
    }
    // x <= -10^6 is -1 and a little, as for x = -10^6.
    let t = if d128_sciExp(x) >= 6 {
        D128_MINUS_ONE_MILLION
    } else {
        x
    };
    roundUnroundedResult_ctxnull(
        multiPrecisionExpMinusOne128(unpackedFromD128(t), LOGP1_BASE_10),
        rounding,
        ctxnull,
    )
}

/// 2^x - 1 for a finite non-zero x.
fn exp2M1FNZ(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if !d128_signFlag(x) && (cmpMagFnzFnz(x, D128_EXP2M1_OVERFLOW) > 0) {
        return finalizeOverflow_ctxnull(false, rounding, ctxnull); // x > 21000: 2^x > 10^6321
    }
    if let Some(r) = fixedPointExpMinusOne(x, FIXED_POINT_BASE_2, rounding, ctxnull) {
        return r;
    }
    // x <= -10^6 is -1 and a little, as for x = -10^6.
    let t = if d128_sciExp(x) >= 6 {
        D128_MINUS_ONE_MILLION
    } else {
        x
    };
    roundUnroundedResult_ctxnull(
        multiPrecisionExpMinusOne128(unpackedFromD128(t), LOGP1_BASE_2),
        rounding,
        ctxnull,
    )
}
