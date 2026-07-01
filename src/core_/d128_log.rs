// Natural log and base-10 log, transliterated from Swift D128Log (Kotlin-legacy
// logImplFNZ). The finite-nonzero magnitude is computed in the 38-digit D38
// domain via a [9,9] Padé rational approximation after argument reduction, then
// lowered to D128 with the caller's rounding (faithful port, not a
// correctly-rounded redesign — near-last-digit Kotlin/Intel-class accuracy).

use super::*;
use crate::primitive::*;

// MARK: - ln ladder

pub(crate) fn d128_ln_tte(x: D128) -> D128 {
    return d128_ln_rnd_ctxnull(x, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_ln_rnd(x: D128, rnd: Round) -> D128 {
    return d128_ln_rnd_ctxnull(x, rnd, None);
}
pub(crate) fn d128_ln_ctx(x: D128, ctx: &Context) -> D128 {
    return d128_ln_rnd_ctxnull(x, ctx.round, Some(ctx));
}
pub(crate) fn d128_ln_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    return logDispatch(x, false, rounding, ctxnull);
}

// MARK: - log10 ladder

pub(crate) fn d128_log10_tte(x: D128) -> D128 {
    return d128_log10_rnd_ctxnull(x, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_log10_rnd(x: D128, rnd: Round) -> D128 {
    return d128_log10_rnd_ctxnull(x, rnd, None);
}
pub(crate) fn d128_log10_ctx(x: D128, ctx: &Context) -> D128 {
    return d128_log10_rnd_ctxnull(x, ctx.round, Some(ctx));
}
pub(crate) fn d128_log10_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    return logDispatch(x, true, rounding, ctxnull);
}

// MARK: - Dispatch (IEEE 754-2019 §9.2 special cases)

fn logDispatch(x: D128, isLog10: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if (d128_isFIN(x)) {
        if (d128_isZER(x)) {
            // log(±0) = −∞, signalling division-by-zero.
            return ctxSignalDivByZero_ctxnull(ctxnull, true);
        }
        if (d128_signFlag(x)) {
            return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::LOG_OF_NEG_NUMBER);
        }
        if (isLog10 && isExactPowerOf10(x)) {
            // log10(10^n) = n exactly — no rounding, no inexact flag.
            return d128_fromInt(d128_sciExp(x));
        }
        return logImplFNZ(x, isLog10, rounding, ctxnull);
    }
    if (d128_isNAN(x)) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if (d128_signFlag(x)) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::LOG_OF_NEG_NUMBER);
    }
    return D128_POS_INFINITY; // log(+∞) = +∞
}

// MARK: - Magnitude

fn logImplFNZ(x: D128, isLog10: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let xd = D38::from_sign_qexp(false, d128_qExp(x), x.ubdLo64, d128_hi49(x));
    let r = logMagnitudeD38(xd, isLog10);

    let result = finalize_128_ctxnull(
        d38_signFlag(r),
        d38_qExp(r),
        d38_u128(r),
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    );

    // A non-zero ln/log10 of a finite value is irrational — always INEXACT. The
    // final round usually sets it, but an exact-looking 38-digit landing leaves
    // no residue, so force the flag. (r == 0 is the lone exact case, ln(1) = 0;
    // log10 exacts are power-of-10 fast-pathed.)
    if (d38_isZero(r)) {
        return result;
    }
    if let Some(ctx) = ctxnull {
        return ctxSignalInexact_ctxnull(ctx, result);
    }
    return result;
}

/// The 38-digit ln / log10 of a positive finite-nonzero value, as a D38 *before*
/// lowering to D128. `pow` consumes this directly so the `y · log10(x)` product
/// keeps full precision (a single final round). `xd` is the sign-stripped operand.
pub(crate) fn logMagnitudeD38(xd: D38, isLog10: bool) -> D38 {
    // Argument reduction: x = k·10^e with k the rounded leading digit, so
    // c' = x / (k·10^e) ∈ [~0.75, 1.5).
    let mut e_exp = d38_sciExp(xd);
    let mut k = extractKMostSigDigitRounded(xd);
    if (k == 10) {
        k = 1;
        e_exp += 1;
    }

    let divisor = D38::from_sign_qexp(false, e_exp, k, 0);
    let mut c_prime = d38_divide(xd, divisor);

    // Variable square-root reduction: repeatedly take √ until z = c' − 1 is small
    // enough for the [9,9] Padé. ln(c') = 2^N · ln(c'^(1/2^N)).
    let mut z_arg = d38_subtract(c_prime, D38_ONE);
    let mut sqrt_count: i64 = 0;
    while (cmpMagD38(z_arg, Z_THRESHOLD) >= 0) {
        c_prime = d38_sqrt(c_prime);
        z_arg = d38_subtract(c_prime, D38_ONE);
        sqrt_count += 1;
    }

    let p_weights: &[D38] = if (isLog10) {
        &padeLog10PWeights
    } else {
        &padeLnPWeights
    };
    let mut r = padeEval(z_arg, p_weights, &padeLogQWeights);
    r = d38_multiply(r, z_arg); // log(c'^(1/2^N)) ≈ z·P(z)/Q(z)
    let two_pow_n = d38_fromInt(1i64 << sqrt_count); // 2^N
    let e_val = d38_fromInt(e_exp);

    if (isLog10) {
        // log10(x) = 2^N·r + log10(k) + e
        r = d38_fma(r, two_pow_n, LOG10_TABLE[k as usize]);
        r = d38_add(r, e_val);
    } else {
        // ln(x) = 2^N·r + ln(k) + e·ln(10)
        r = d38_fma(r, two_pow_n, LN_TABLE[k as usize]);
        r = d38_fma(e_val, LN10, r);
    }
    return r;
}

/// [9,9] Padé: returns P(z)/Q(z) via Horner with fused multiply-adds. Shared by
/// the ln/log10 and exp/exp10 kernels.
pub(crate) fn padeEval(zArg: D38, p: &[D38], q: &[D38]) -> D38 {
    let mut p_acc = p[p.len() - 1];
    let mut i = p.len() as i64 - 2;
    while (i >= 0) {
        p_acc = d38_fma(p_acc, zArg, p[i as usize]);
        i -= 1;
    }

    let mut q_acc = q[q.len() - 1];
    let mut i = q.len() as i64 - 2;
    while (i >= 0) {
        q_acc = d38_fma(q_acc, zArg, q[i as usize]);
        i -= 1;
    }

    return d38_divide(p_acc, q_acc);
}

/// The leading decimal digit of x rounded to nearest (ties away), in [1,10];
/// callers treat 10 as 1 with the exponent bumped.
fn extractKMostSigDigitRounded(x: D38) -> i64 {
    let digit_len = d38_digitLen(x);
    if (digit_len == 1) {
        return x.coeffLo64;
    }
    let qr = div_128_pow10_checked_q128res(d38_u128(x), digit_len - 1);
    let mut d = qr.quotDw0;
    if (qr.residue == RESIDUE_HALF || qr.residue == RESIDUE_GT_HALF) {
        d += 1; // ties away from zero
    }
    return d;
}

/// True iff x is exactly an integer power of ten (1·10^n) — the log10 fast path.
fn isExactPowerOf10(x: D128) -> bool {
    let digit_len = d128_digitLen(x);
    let c = d128_u128(x);
    return cmp_int_128x128_pow10(c.dw0(), c.dw1(), digit_len - 1) == 0;
}
