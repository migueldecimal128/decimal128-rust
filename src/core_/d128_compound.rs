// IEEE 754-2019 §9.2 compound(x, n) = (1+x)^n for x ≥ -1 and integer n.
// Transliterated from Swift D128Compound: form t = 1+x, reject x < -1, then
// delegate to pown(t, n). x = -1 (t = 0) and the special classes are handled
// directly; a zero result carries the preferred exponent ⌊n·min(0, Q(x))⌋.

use super::*;

pub(crate) fn d128_compound_tte(x: D128, n: i64) -> D128 {
    return d128_compound_rnd_ctxnull(x, n, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_compound_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    return d128_compound_rnd_ctxnull(x, n, rnd, None);
}
pub(crate) fn d128_compound_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    return d128_compound_rnd_ctxnull(x, n, ctx.round, Some(ctx));
}

pub(crate) fn d128_compound_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if (d128_isFIN(x)) {
        if (d128_isZER(x)) {
            return d128_fromInt(1); // (1 ± 0)^n = 1
        }
        return compoundFNZ(x, n, rounding, ctxnull);
    }
    if (d128_isNAN(x)) {
        // compound(x, 0) is 1 for a quiet NaN.
        if (n == 0 && d128_isQNAN(x)) {
            return d128_fromInt(1);
        }
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if (d128_signFlag(x)) {
        // -∞ is below -1 → invalid (even for n == 0).
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::COMPOUND_X_LT_NEG_ONE);
    }
    if (n > 0) {
        return D128_POS_INFINITY; // (1 + ∞)^(n>0) = +∞
    }
    if (n == 0) {
        return d128_fromInt(1); // compound(+∞, 0) = 1
    }
    return d128_zero(false, 0); // n < 0 → +0
}

fn compoundFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // t = 1 + x.
    let t = d128_add_rnd_ctxnull(d128_fromInt(1), x, rounding, ctxnull);
    if (d128_signFlag(t) && !d128_isZER(t)) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::COMPOUND_X_LT_NEG_ONE); // x < -1
    }
    if (n == 0) {
        return d128_fromInt(1);
    }
    if (d128_isZER(t)) {
        // x = -1 exactly.
        if (n < 0) {
            return ctxSignalDivByZero_ctxnull(ctxnull, false); // +∞
        }
        // n > 0 → +0 with the preferred exponent ⌊n·min(0, Q(x))⌋.
        let n_capped = n.min(10_000); // keep the product inside range
        return d128_zero(false, n_capped * d128_qExp(x).min(0));
    }
    let result = d128_pown_rnd_ctxnull(t, n, rounding, ctxnull);
    if (d128_isZER(result)) {
        let abs_n = n.abs();
        let q_preferred = (abs_n * d128_qExp(x).min(0)).clamp(-6176, 6111);
        return d128_zero(false, q_preferred);
    }
    return result;
}
