// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// exp(x) = e^x, exp2(x) = 2^x and exp10(x) = 10^x. A finite non-zero x is computed in
// fixed point first (fixed_point_elementary.rs, decimal128-c-libbid's method), which
// decides nearly every result; the rest are computed in multiple precision to as many
// digits as the rounding needs (multi_precision_elementary.rs, Go's math/decimal method).
// Either way the result is rounded once: correctly rounded in every rounding direction.
// 2^n for a whole number n is pown(2, n), and 10^n is exact.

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
    expDispatch(x, FIXED_POINT_BASE_E, rounding, ctxnull)
}

// MARK: - exp2 ladder

pub(crate) fn d128_exp2_tte(x: D128) -> D128 {
    d128_exp2_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_exp2_rnd(x: D128, rnd: Round) -> D128 {
    d128_exp2_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_exp2_ctx(x: D128, ctx: &Context) -> D128 {
    d128_exp2_rnd_ctxnull(x, ctx.round, Some(ctx))
}
/// IEEE 754-2019 Section 9.2 exp2(x) = 2^x, correctly rounded.
pub(crate) fn d128_exp2_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_exp2_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    expDispatch(x, FIXED_POINT_BASE_2, rounding, ctxnull)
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
    expDispatch(x, FIXED_POINT_BASE_10, rounding, ctxnull)
}

// MARK: - Dispatch

fn expDispatch(x: D128, base: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isFinite(x) {
        if d128_isZero(x) {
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
        let r = match base {
            FIXED_POINT_BASE_2 => {
                // 2^n for a whole number n (below 10^6 in size) is pown(2, n): exact when 34
                // digits hold it, with the preferred exponent 0 or as near as they allow.
                if d128_isExactIntegral(x) {
                    return d128_pown_rnd_ctxnull(
                        d128_fromInt64(2),
                        d128_toInt64TowardZero_ctxnull(x, None),
                        rounding,
                        ctxnull,
                    );
                }
                if let Some(fixed) = fixedPointExp2(x, rounding, ctxnull) {
                    return fixed;
                }
                multiPrecisionExp2_128(unpackedFromD128(x))
            }
            FIXED_POINT_BASE_10 => {
                if let Some(fixed) = fixedPointExp10(x, rounding, ctxnull) {
                    return fixed;
                }
                multiPrecisionExp10_128(unpackedFromD128(x))
            }
            _ => {
                if let Some(fixed) = fixedPointExp(x, rounding, ctxnull) {
                    return fixed;
                }
                multiPrecisionExp128(unpackedFromD128(x))
            }
        };
        return roundUnroundedResult_ctxnull(r, rounding, ctxnull);
    }
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isInfinite(x));
    if d128_signFlag(x) {
        return d128_zero(false, 0); // exp(−∞) = +0
    }
    D128_POS_INFINITY // exp(+∞) = +∞
}
