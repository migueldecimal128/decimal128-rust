// exp(x) = e^x and exp10(x) = 10^x. The finite non-zero magnitude is computed in the
// 48-digit D48 domain (D128ExpD48: range reduction, a [12/12] Pade approximation,
// three squarings), then rounded once into D128 with the caller's rounding. A
// non-special exp/exp10 result is irrational, hence always INEXACT. Correctly rounded
// except in the documented 1-ulp gap for arguments very close to 0 in directed modes
// (CrossPlatformArchitecture.md Section 12, "Transcendental Accuracy").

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
/// IEEE 754-2019 Section 9.2 exp(x) = e^x. The finite nonzero magnitude is
/// computed in the 48-digit D48 domain (range reduction, a [12/12] Pade
/// approximant, three squarings), then rounded once with the caller's rounding.
/// A non-special result is irrational, hence always inexact. Correctly rounded,
/// except within the documented 1-ulp gap (CrossPlatformArchitecture.md,
/// "Transcendental accuracy").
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
        return if isExp10 {
            exp10ImplFNZ_d48(x, rounding, ctxnull)
        } else {
            expImplFNZ_d48(x, rounding, ctxnull)
        };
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
