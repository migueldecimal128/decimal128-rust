// IEEE 754-2019 §9.2 pown(x, n): x raised to a signed integer power.
// Transliterated from Swift D128Pown — left-to-right binary exponentiation in
// decimal128 precision, with exact fast paths for n ∈ {0,1,2} and |x| ∈ {1,10}
// plus the special classes (zero / infinity / NaN).

use super::*;
use crate::primitive::*;

// MARK: - ladder

pub(crate) fn d128_pown_tte(x: D128, n: i64) -> D128 {
    return d128_pown_rnd_ctxnull(x, n, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_pown_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    return d128_pown_rnd_ctxnull(x, n, rnd, None);
}
pub(crate) fn d128_pown_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    return d128_pown_rnd_ctxnull(x, n, ctx.round, Some(ctx));
}

pub(crate) fn d128_pown_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if (d128_isFIN(x)) {
        if (d128_isZER(x)) {
            return pownZER(x, n, ctxnull);
        }
        return pownFNZ(x, n, rounding, ctxnull);
    }
    if (d128_isNAN(x)) {
        // pown(x, 0) is 1 unless x is a signaling NaN.
        if (n == 0 && d128_isQNAN(x)) {
            return d128_fromInt(1);
        }
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    return pownINF(x, n);
}

// MARK: - special classes

fn pownINF(x: D128, n: i64) -> D128 {
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    if (n > 0) {
        return d128_infinity(result_sign);
    }
    if (n < 0) {
        return d128_zero(result_sign, 0);
    }
    return d128_fromInt(1);
}

fn pownZER(x: D128, n: i64, ctxnull: Option<&Context>) -> D128 {
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    if (n > 0) {
        // ±0, exponent scaled by n; clamp the multiplier so the product stays
        // well inside range (d128_zero clamps the exponent).
        let p_clamp = n.min(9999);
        return d128_zero(result_sign, d128_qExp(x) * p_clamp);
    }
    if (n < 0) {
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    return d128_fromInt(1);
}

// MARK: - finite non-zero magnitude

fn pownFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if (n == 0) {
        return d128_fromInt(1);
    }
    if (n == 1) {
        return x;
    }
    if (n == 2) {
        return d128_square_rnd_ctxnull(x, rounding, ctxnull);
    }

    let negative = d128_signFlag(x) && (n & 1) != 0;

    // |x| == 1: result is ±1 carrying the preferred exponent n·Q(x), clamped to [-33, 0].
    if (cmpMagFnzFnz(x, d128_fromInt(1)) == 0) {
        let result_q_exp = (n * d128_qExp(x)).clamp(-33, 0);
        return d128_oneWithQExp(negative, result_q_exp);
    }

    // |x| == 10: an exact power of ten, carrying the preferred cohort exponent.
    if (cmpMagFnzFnz(x, d128_fromInt(10)) == 0) {
        if (n > 6144) {
            return finalizeOverflow_ctxnull(negative, rounding, ctxnull);
        }
        if (n < -6176) {
            return finalizeUnderflowFullySwamped(negative, rounding, ctxnull);
        }
        let preferred_q_exp_long = n * d128_qExp(x);
        let min_preferred_q_exp = (n - 33).clamp(-32, 0);
        let preferred_q_exp = preferred_q_exp_long.max(min_preferred_q_exp);
        return tenPowN(negative, n, preferred_q_exp, rounding, ctxnull);
    }

    // Negative power: raise to |n| then reciprocate. Choose raise-first vs
    // reciprocate-first by the estimated result exponent to avoid a spurious
    // subnormal underflow on the intermediate.
    if (n < 0) {
        let abs_pow = -n;
        let estimated_result_exp = d128_sciExp(x) * abs_pow;
        if (estimated_result_exp < 6100) {
            let raised = pownFNZ(x, abs_pow, rounding, ctxnull);
            return d128_divide_rnd_ctxnull(d128_fromInt(1), raised, rounding, ctxnull);
        }
        let reciprocal = d128_divide_rnd_ctxnull(d128_fromInt(1), x, rounding, ctxnull);
        return pownFNZ(reciprocal, abs_pow, rounding, ctxnull);
    }

    return pownFNZ_powGE3(x, n, rounding, ctxnull);
}

fn pownFNZ_powGE3(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    verify!("", n >= 3);
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    let estimated_result_exp = d128_sciExp(x) * n;
    if (estimated_result_exp > 6200) {
        return finalizeOverflow_ctxnull(result_sign, rounding, ctxnull);
    }
    if (estimated_result_exp < -6250) {
        return finalizeUnderflowFullySwamped(result_sign, rounding, ctxnull);
    }
    // Left-to-right binary exponentiation; the result sign falls out of the
    // multiplies, so no separate sign bookkeeping in the loop.
    let m = x;
    let mut z = m;
    let mut bit = 1i64 << (62 - n.leading_zeros() as i64);
    while (bit != 0) {
        z = d128_square_rnd_ctxnull(z, rounding, ctxnull);
        if ((n & bit) != 0) {
            z = d128_multiply_rnd_ctxnull(z, m, rounding, ctxnull);
        }
        bit >>= 1;
    }
    return z;
}

// MARK: - exact builders

/// ±1 carrying quantum exponent `qExp` (in [-33, 0]); coefficient is 10^(-qExp).
fn d128_oneWithQExp(sign: bool, qExp: i64) -> D128 {
    let p = -qExp;
    let coeff = fromLoHi_128_64x64(pow10_128_dw0(p), pow10_128_dw1(p));
    return decimalFNZ_128(sign, qExp, coeff);
}

/// ±10^n with the preferred cohort exponent; `finalize` clamps / overflows in
/// the large-n branch.
fn tenPowN(
    sign: bool,
    n: i64,
    preferredQExp: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let coeff_exp = n - preferredQExp;
    if (coeff_exp <= 0 || coeff_exp > 33) {
        // coefficient 1, qExp = n
        return finalize_128_ctxnull(sign, n, U128(1), RESIDUE_EXACT, rounding, ctxnull);
    }
    let coeff = fromLoHi_128_64x64(pow10_128_dw0(coeff_exp), pow10_128_dw1(coeff_exp));
    return finalize_128_ctxnull(sign, preferredQExp, coeff, RESIDUE_EXACT, rounding, ctxnull);
}
