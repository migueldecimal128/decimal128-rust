// IEEE 754-2019 §9.2 pown(x, n): x raised to a signed integer power.
// Transliterated from Swift D128Pown — left-to-right binary exponentiation in
// decimal128 precision, with exact fast paths for n ∈ {0,1,2} and |x| ∈ {1,10}
// plus the special classes (zero / infinity / NaN).

use super::*;
use crate::primitive::*;

// MARK: - ladder

pub(crate) fn d128_pown_tte(x: D128, n: i64) -> D128 {
    d128_pown_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_pown_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_pown_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_pown_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_pown_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

pub(crate) fn d128_pown_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if d128_isFIN(x) {
        if d128_isZER(x) {
            return pownZER(x, n, ctxnull);
        }
        return pownFNZ(x, n, rounding, ctxnull);
    }
    if d128_isNAN(x) {
        // pown(x, 0) is 1 unless x is a signaling NaN.
        if n == 0 && d128_isQNAN(x) {
            return d128_fromInt64(1);
        }
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    pownINF(x, n)
}

// MARK: - special classes

fn pownINF(x: D128, n: i64) -> D128 {
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    if n > 0 {
        return d128_infinity(result_sign);
    }
    if n < 0 {
        return d128_zero(result_sign, 0);
    }
    d128_fromInt64(1)
}

fn pownZER(x: D128, n: i64, ctxnull: Option<&Context>) -> D128 {
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    if n > 0 {
        // ±0, exponent scaled by n; clamp the multiplier so the product stays
        // well inside range (d128_zero clamps the exponent).
        let p_clamp = n.min(9999);
        return d128_zero(result_sign, d128_qExp(x) * p_clamp);
    }
    if n < 0 {
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    d128_fromInt64(1)
}

// MARK: - finite non-zero magnitude

fn pownFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if n == 0 {
        return d128_fromInt64(1);
    }
    if n == 1 {
        return x;
    }
    if n == 2 {
        return d128_square_rnd_ctxnull(x, rounding, ctxnull);
    }

    let negative = d128_signFlag(x) && (n & 1) != 0;

    // |x| == 1: result is ±1 carrying the preferred exponent n·Q(x), clamped to [-33, 0].
    if cmpMagFnzFnz(x, d128_fromInt64(1)) == 0 {
        let result_q_exp = (n * d128_qExp(x)).clamp(-33, 0);
        return d128_oneWithQExp(negative, result_q_exp);
    }

    // |x| == 10: an exact power of ten, carrying the preferred cohort exponent.
    if cmpMagFnzFnz(x, d128_fromInt64(10)) == 0 {
        if n > 6144 {
            return finalizeOverflow_ctxnull(negative, rounding, ctxnull);
        }
        if n < -6176 {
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
    if n < 0 {
        let abs_pow = -n;
        let estimated_result_exp = d128_sciExp(x) * abs_pow;
        if estimated_result_exp < 6100 {
            let raised = pownFNZ(x, abs_pow, rounding, ctxnull);
            return d128_divide_rnd_ctxnull(d128_fromInt64(1), raised, rounding, ctxnull);
        }
        let reciprocal = d128_divide_rnd_ctxnull(d128_fromInt64(1), x, rounding, ctxnull);
        return pownFNZ(reciprocal, abs_pow, rounding, ctxnull);
    }

    pownFNZ_powGE3(x, n, rounding, ctxnull)
}

// Quantum-exponent guard band on the running D38 ladder value. D38 is a bare
// finite carrier — it has no infinity, and it traps if the quantum exponent
// leaves i64 — so the ladder guards qExp instead of relying on saturation. A
// D38 coefficient is at most 38 digits, so a value with qExp > OVER has
// magnitude ≥ 10^6200 and one with qExp < UNDER has magnitude < 10^-6213 — both
// unrepresentable in every decimal128 cohort — hence clamping here never drops a
// representable result. The ladder magnitude is monotonic (grows for |x|>1,
// shrinks for |x|<1), so the first band crossing is terminal → the
// correctly-signed overflow / underflow.
const POWN_QEXP_OVER: i64 = 6200;
const POWN_QEXP_UNDER: i64 = -6250;

fn pownFNZ_powGE3(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    verify!("", n >= 3);
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    // Left-to-right binary exponentiation in the 38-digit D38 domain (4 guard
    // digits over decimal128), lowered to the result with a single final round —
    // the round-once discipline of `pow`. Each square/multiply rounds only to 38
    // digits (round-half-even), so the ladder no longer accumulates a decimal128
    // rounding at every step, and the caller's rounding mode is applied exactly
    // once (no directed-mode double rounding). The sign falls out of the
    // multiplies, so no separate sign bookkeeping in the loop.
    let m = D38::from_sign_qexp(d128_signFlag(x), d128_qExp(x), x.ubdLo64, d128_hi49(x));
    let mut z = m;
    let mut bit = 1i64 << (62 - n.leading_zeros() as i64);
    while bit != 0 {
        z = d38_square(z);
        if (n & bit) != 0 {
            z = d38_multiply(z, m);
        }
        if d38_qExp(z) > POWN_QEXP_OVER {
            return finalizeOverflow_ctxnull(result_sign, rounding, ctxnull);
        }
        if d38_qExp(z) < POWN_QEXP_UNDER {
            return finalizeUnderflowFullySwamped(result_sign, rounding, ctxnull);
        }
        bit >>= 1;
    }
    finalize_128_ctxnull(
        d38_signFlag(z),
        d38_qExp(z),
        d38_u128(z),
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    )
}

// MARK: - exact builders

/// ±1 carrying quantum exponent `qExp` (in [-33, 0]); coefficient is 10^(-qExp).
fn d128_oneWithQExp(sign: bool, qExp: i64) -> D128 {
    let p = -qExp;
    let coeff = fromLoHi_128_64x64(pow10_128_dw0(p), pow10_128_dw1(p));
    decimalFNZ_128(sign, qExp, coeff)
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
    if coeff_exp <= 0 || coeff_exp > 33 {
        // coefficient 1, qExp = n
        return finalize_128_ctxnull(sign, n, U128(1), RESIDUE_EXACT, rounding, ctxnull);
    }
    let coeff = fromLoHi_128_64x64(pow10_128_dw0(coeff_exp), pow10_128_dw1(coeff_exp));
    finalize_128_ctxnull(sign, preferredQExp, coeff, RESIDUE_EXACT, rounding, ctxnull)
}
