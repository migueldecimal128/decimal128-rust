// exp(x) = e^x and exp10(x) = 10^x, transliterated from Swift D128Exp (Kotlin
// MutDecExponential expImplFNZ / exp10ImplFNZ). The finite-nonzero magnitude is
// computed in the 38-digit D38 domain by a [9,9] Padé approximation after range
// reduction, then lowered to D128 with the caller's rounding. A non-special
// exp/exp10 result is irrational, hence always INEXACT.

use super::*;
use crate::primitive::*;

// MARK: - exp ladder

pub(crate) fn d128_exp_tte(x: D128) -> D128 {
    return d128_exp_rnd_ctxnull(x, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_exp_rnd(x: D128, rnd: Round) -> D128 {
    return d128_exp_rnd_ctxnull(x, rnd, None);
}
pub(crate) fn d128_exp_ctx(x: D128, ctx: &Context) -> D128 {
    return d128_exp_rnd_ctxnull(x, ctx.round, Some(ctx));
}
pub(crate) fn d128_exp_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    return expDispatch(x, false, rounding, ctxnull);
}

// MARK: - exp10 ladder

pub(crate) fn d128_exp10_tte(x: D128) -> D128 {
    return d128_exp10_rnd_ctxnull(x, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_exp10_rnd(x: D128, rnd: Round) -> D128 {
    return d128_exp10_rnd_ctxnull(x, rnd, None);
}
pub(crate) fn d128_exp10_ctx(x: D128, ctx: &Context) -> D128 {
    return d128_exp10_rnd_ctxnull(x, ctx.round, Some(ctx));
}
pub(crate) fn d128_exp10_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    return expDispatch(x, true, rounding, ctxnull);
}

// MARK: - Dispatch

fn expDispatch(x: D128, isExp10: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if (d128_isFIN(x)) {
        if (d128_isZER(x)) {
            return d128_fromInt(1); // exp(±0) = 1 exactly
        }
        return if (isExp10) {
            exp10ImplFNZ(x, rounding, ctxnull)
        } else {
            expImplFNZ(x, rounding, ctxnull)
        };
    }
    if (d128_isNAN(x)) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if (d128_signFlag(x)) {
        return d128_zero(false, 0); // exp(−∞) = +0
    }
    return D128_POS_INFINITY; // exp(+∞) = +∞
}

// MARK: - exp magnitude

fn expImplFNZ(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // |x| ≥ 10^6: exp overflows (x > 0) or underflows to 0 (x < 0). Catching it
    // here also keeps n = round(x/ln10) inside range below.
    if (d128_sciExp(x) >= 6) {
        return if (d128_signFlag(x)) {
            transcendentalUnderflow(rounding, ctxnull)
        } else {
            transcendentalOverflow(rounding, ctxnull)
        };
    }
    let xd = D38::from_sign_qexp(d128_signFlag(x), d128_qExp(x), x.ubdLo64, d128_hi49(x));

    // Range reduction: n = round(x / ln10), r = x − n·ln10 ∈ [−ln10/2, ln10/2].
    let n_dec = d38_roundToIntegralTiesToAway(d38_divide(xd, LN10));
    let n = d38_toLongOrMin(n_dec);
    let mut r = xd;
    if (n != 0) {
        // n·ln10 with the 50-digit ln10; r = x − n·ln10 via the wide signed add.
        let n_mag = n.unsigned_abs() as i64;
        let n_ln10 = mul_256_256x256(
            LN10_50_COEFF.dw0,
            LN10_50_COEFF.dw1,
            LN10_50_COEFF.dw2,
            LN10_50_COEFF.dw3,
            n_mag,
            0,
            0,
            0,
        );
        r = addWide38(
            d38_signFlag(xd),
            d38_qExp(xd),
            U256::from_lo(d38_u128(xd).0),
            n > 0,
            LN10_50_QEXP,
            n_ln10,
        ); // op2 = −(n·ln10)
    }

    // exp(r) = exp(r/8)^8 — three squarings.
    let r_prime = d38_divide(r, D38_EIGHT);
    let mut e = padeEval(r_prime, &padeExpPWeights, &padeExpQWeights);
    e = d38_square(e);
    e = d38_square(e);
    e = d38_square(e);

    // exp(x) = exp(r) · 10^n — shift the exponent by n; finalize handles range.
    let result = finalize_128_ctxnull(
        false,
        d38_qExp(e) + n,
        d38_u128(e),
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    );
    return forceInexact(result, ctxnull);
}

// MARK: - exp10 magnitude

fn exp10ImplFNZ(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let xd = D38::from_sign_qexp(d128_signFlag(x), d128_qExp(x), x.ubdLo64, d128_hi49(x));
    return exp10FromD38(xd, rounding, ctxnull);
}

/// 10^xd for a 38-digit argument, lowered to D128 with the caller's rounding.
/// `pow` feeds the full-precision `y · log10(x)` product directly, so the result
/// is rounded exactly once.
pub(crate) fn exp10FromD38(xd: D38, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // Exact fast path: 10^(integer) is exact (avoids transcendental error).
    let l = d38_toLongOrMin(xd);
    if (l != i64::MIN) {
        if (l > 6144) {
            return transcendentalOverflow(rounding, ctxnull);
        }
        if (l < -6176) {
            return transcendentalUnderflow(rounding, ctxnull);
        }
        return finalize_128_ctxnull(false, l, U128(1), RESIDUE_EXACT, rounding, ctxnull);
    }

    // Range reduction: n = round(x), r = x − n ∈ [−0.5, 0.5] (exact, no ln10).
    let n_dec = d38_roundToIntegralTiesToAway(xd);
    let n_long = d38_toLongOrMin(n_dec);
    if (n_long == i64::MIN) {
        return if (d38_signFlag(xd)) {
            transcendentalUnderflow(rounding, ctxnull)
        } else {
            transcendentalOverflow(rounding, ctxnull)
        };
    }
    if (n_long > 6200) {
        return transcendentalOverflow(rounding, ctxnull);
    }
    if (n_long < -6200) {
        return transcendentalUnderflow(rounding, ctxnull);
    }
    let n = n_long;
    let r = d38_subtract(xd, n_dec);

    // 10^r = 10^(r/8)^8 — three squarings.
    let r_prime = d38_divide(r, D38_EIGHT);
    let mut z = padeEval(r_prime, &padeExp10PWeights, &padeExp10QWeights);
    z = d38_square(z);
    z = d38_square(z);
    z = d38_square(z);

    let result = finalize_128_ctxnull(
        false,
        d38_qExp(z) + n,
        d38_u128(z),
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    );
    return forceInexact(result, ctxnull);
}

// MARK: - Shared helpers

/// A non-special exp/exp10 result is irrational, hence inexact. Force the flag
/// for the rare exact-looking 38-digit landing (same rationale as ln/log10).
fn forceInexact(d: D128, ctxnull: Option<&Context>) -> D128 {
    if let Some(ctx) = ctxnull {
        return ctxSignalInexact_ctxnull(ctx, d);
    }
    return d;
}

fn transcendentalOverflow(rounding: Round, ctxnull: Option<&Context>) -> D128 {
    return finalizeOverflow_ctxnull(false, rounding, ctxnull);
}

fn transcendentalUnderflow(rounding: Round, ctxnull: Option<&Context>) -> D128 {
    return finalizeUnderflowFullySwamped(false, rounding, ctxnull);
}
