// D128 divide (IEEE 754 §5.4.1). `_rnd_ctxnull` is the general body; `_tte`/
// `_rnd`/`_ctx` are thin specializations. divideInteger and the remainder ops
// (which build on round-to-integral + fma) follow the divide bodies below.

use super::*;
use crate::primitive::*;

pub(crate) fn d128_divide_tte(x: D128, y: D128) -> D128 {
    return d128_divide_rnd_ctxnull(x, y, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_divide_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    return d128_divide_rnd_ctxnull(x, y, rnd, None);
}
pub(crate) fn d128_divide_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_divide_rnd_ctxnull(x, y, ctx.round, Some(ctx));
}

pub(crate) fn d128_divide_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    if (bothFinite(x, y)) {
        if (d128_isNotZER(x) && d128_isNotZER(y)) {
            return divFnzFnz_rnd_ctx(x, y, result_sign, rounding, ctxnull);
        }
        if (d128_isZER(x) && d128_isZER(y)) {
            return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_ZERO_BY_ZERO);
        }
        if (d128_isZER(x)) {
            return d128_zero(result_sign, d128_qExp(x) - d128_qExp(y));
        }
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if (d128_isNAN(x) || d128_isNAN(y)) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    verify!("", d128_isINF(x) || d128_isINF(y));
    if (d128_isINF(x) && d128_isINF(y)) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_INF_BY_INF);
    }
    if (d128_isINF(y)) {
        return d128_zero(result_sign, -6176);
    }
    return d128_infinity(result_sign);
}

fn divFnzFnz_rnd_ctx(
    x: D128,
    y: D128,
    resultSign: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Power-of-ten divisor fast path (PT). When y is a power of ten,
    // x / y = Cx * 10^(qExp(x) - qExp(y) - m) is exact and coefficient-preserving
    // (m = digitLen(y) - 1), so skip the dividend scale + 256/128 divide and reuse
    // the exact trailing-zero strip + finalize. "Divisor coefficient is a power of ten"
    // is cohort-invariant, so one dword compare detects every representation of y.
    let m = d128_digitLen(y) - 1;
    let y_coeff = d128_u128(y);
    let q_preferred = d128_qExp(x) - d128_qExp(y);
    if (y_coeff.dw0() == pow10_128_dw0(m) && y_coeff.dw1() == pow10_128_dw1(m)) {
        return divPow10Divisor_rnd_ctx(x, resultSign, q_preferred, m, rounding, ctxnull);
    }

    // Quotient-first path for a CD-width divisor (digitLen(y) <= 4, so m <= 3; ET is
    // drawn at CD width too): integer-divide the coefficients, then fill the fractional
    // digits from the remainder only. The dividend stays 128 bits in the integer step,
    // and an exact quotient (R0 == 0) terminates with no rounding and no strip. Wider
    // divisors (WD/XD) keep the scaled-numerator divide below: there the extra integer
    // divide is pure overhead (the result is rarely exact and the fractional divide is
    // no cheaper). A sub-unit quotient (cx < cy) also falls through.
    if (m <= 3) {
        let cx = d128_u128(x);
        let qr = divRem_q128r64_128x64(cx.dw0(), cx.dw1(), y_coeff.dw0());
        if (!isZero_bool_128(qr.quotDw0, qr.quotDw1)) {
            return divQuotientFirstFinish_rnd_ctx(
                qr,
                y_coeff.dw0(),
                resultSign,
                q_preferred,
                rounding,
                ctxnull,
            );
        }
    }

    let digit_len_delta = d128_digitLen(x) - (m + 1);
    let numerator_scale = 34 - digit_len_delta;
    verify!("", numerator_scale > 0);

    let scaled_numerator = mulPow10_256_128(x.ubdLo64, d128_hi49(x), numerator_scale);
    let qr = u256DivResidue_128(scaled_numerator, y_coeff);
    let quot = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let residue = qr.residue;

    let mut q_z = q_preferred - numerator_scale;
    let mut coefficient = quot;

    if (residue == RESIDUE_EXACT && q_z < q_preferred) {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), q_preferred - q_z);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }

    return finalize_128_ctxnull(resultSign, q_z, coefficient, residue, rounding, ctxnull);
}

// PT fast path: divide by a power of ten (value 10^(m + qExp(y))).
// The result is exact and keeps the dividend's coefficient: Cx * 10^(q_preferred - m),
// where q_preferred = qExp(x) - qExp(y). As in the general exact case the natural
// exponent sits m below the preferred exponent, so strip up to m trailing zeros from
// Cx back toward it (no-op when Cx has none), then let finalize apply the usual
// range/clamp/subnormal handling. Never rounds.
fn divPow10Divisor_rnd_ctx(
    x: D128,
    resultSign: bool,
    q_preferred: i64,
    m: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut q_z = q_preferred - m;
    let mut coefficient = d128_u128(x);
    if (m > 0) {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), m);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }
    return finalize_128_ctxnull(
        resultSign,
        q_z,
        coefficient,
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    );
}

// Quotient-first divide finish for a CD-width divisor (digitLen(y) <= 4; ET is drawn at
// CD width). The caller has integer-divided the coefficients cx / cy -> (qr.quot = qI,
// qr.rem = R0) for single-dword divisor cy, with qI >= 1.
//
// qI supplies the high digitLen(qI) significant digits at the preferred exponent
// q_preferred = qExp(x) - qExp(y); the remaining frac_scale = 34 - digitLen(qI) low digits
// come from the remainder alone: qF = (R0 * 10^frac_scale) / cy. Since
// cx*10^frac_scale = cy*(qI*10^frac_scale + qF) + remF, the combined coefficient and remF
// are exactly the truncated quotient and residue a scale-by-frac_scale divide would
// produce, so finalize rounds identically -- but the dividend never widened to 256 bits.
//
// R0 == 0: integer-exact, already at the preferred exponent -> no strip. remF == 0
// (residue EXACT, frac_scale > 0): terminating fraction sits frac_scale digits below
// preferred with trailing zeros -> strip back toward preferred.
fn divQuotientFirstFinish_rnd_ctx(
    qr: Quot128Rem64,
    cy: i64,
    resultSign: bool,
    q_preferred: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Exact: qI is already at the preferred exponent -- no strip, no fraction.
    if (qr.remDw0 == 0) {
        return finalize_128_ctxnull(
            resultSign,
            q_preferred,
            fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1),
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        );
    }

    let q_i_len = digitLen_int_128(qr.quotDw0, qr.quotDw1);
    let frac_scale = 34 - q_i_len;
    if (frac_scale == 0) {
        // qI fills all 34 digits (cy is a single digit), so R0 < cy <= 9 -- within the
        // 64-bit residue classifier's range. The integer remainder is the whole residue.
        let residue = residueFromRemainderDivisor_64(qr.remDw0, cy);
        return finalize_128_ctxnull(
            resultSign,
            q_preferred,
            fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1),
            residue,
            rounding,
            ctxnull,
        );
    }

    // Fractional digits from the remainder only: (R0 * 10^frac_scale) / cy.
    let scaled_remainder = mulPow10_256_128(qr.remDw0, 0, frac_scale);
    let frac = u256DivResidue_128(scaled_remainder, fromLoHi_128_64x64(cy, 0));
    let qi_scaled = mulPow10_128_128(qr.quotDw0, qr.quotDw1, frac_scale);
    let mut coefficient =
        add_128_128x128(qi_scaled.dw0(), qi_scaled.dw1(), frac.quotDw0, frac.quotDw1);
    let mut q_z = q_preferred - frac_scale;
    // A terminating fraction (remF == 0) is exact but frac_scale digits below the preferred
    // exponent with trailing zeros -- strip them back toward preferred (capped at
    // frac_scale). Unlike the integer-exact case above, the fraction did scale.
    if (frac.residue == RESIDUE_EXACT) {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), frac_scale);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }
    return finalize_128_ctxnull(
        resultSign,
        q_z,
        coefficient,
        frac.residue,
        rounding,
        ctxnull,
    );
}

// MARK: - divideInteger
//
// divideInteger never rounds — `trunc(x/y)` is exact (or NaN/Inf), so there is
// no `_rnd`/`_tte` rung. `_ctxnull` is the general body; `_ctx`/bare forward.

pub(crate) fn d128_divideInteger(x: D128, y: D128) -> D128 {
    return d128_divideInteger_ctxnull(x, y, None);
}
pub(crate) fn d128_divideInteger_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_divideInteger_ctxnull(x, y, Some(ctx));
}

pub(crate) fn d128_divideInteger_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if (bothFinite(x, y)) {
        if (d128_isNotZER(x) && d128_isNotZER(y)) {
            return divIntFnzFnz_rnd_ctx(x, y, ctxnull);
        }
        let result_sign = d128_signFlag(x) != d128_signFlag(y);
        if (d128_isZER(x) && d128_isZER(y)) {
            return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_ZERO_BY_ZERO);
        }
        if (d128_isZER(x)) {
            // 0 / y -> 0 (qExp = 0, the canonical integer form).
            return d128_zero(result_sign, 0);
        }
        // x is FNZ, y is ZER -> signed infinity.
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if (d128_isNAN(x) || d128_isNAN(y)) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    verify!("", d128_isINF(x) || d128_isINF(y));
    if (d128_isINF(x) && d128_isINF(y)) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_INF_BY_INF);
    }
    if (d128_isINF(x)) {
        return d128_infinity(result_sign);
    }
    // y is INF, x finite -> 0.
    return d128_zero(result_sign, 0);
}

fn divIntFnzFnz_rnd_ctx(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let q1 = d128_divide_rnd_ctxnull(x, y, Round::TOWARD_ZERO, None); // quiet
    verify!("", d128_isFIN(q1)); // FNZ/FNZ towardZero is never non-finite

    // Round to integral toward zero: drop the fractional part, qExp >= 0.
    let q2 = d128_roundToIntegralTowardZeroSignalInexact_ctxnull(q1, None);
    verify!("", d128_isFIN(q2));
    let q2_q = d128_qExp(q2);
    verify!("", q2_q >= 0);

    // Normalize toward qExp = 0 using precision headroom.
    if (q2_q == 0) {
        return q2;
    }
    if (d128_isZER(q2)) {
        return d128_zero(d128_signFlag(q2), 0);
    }
    let z_q = q2_q;
    let digit_len = d128_digitLen(q2);
    let headroom = 34 - digit_len;
    if (headroom < z_q) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INT_OVERFLOWS_COEFFICIENT,
        );
    }
    return decimalFNZ_128(
        d128_signFlag(q2),
        0,
        mulPow10_128_128(q2.ubdLo64, d128_hi49(q2), z_q),
    );
}

// MARK: - Remainder
//
// Remainder never rounds — its result is exact (|r| < |y|) or NaN. `_ctxnull`
// is the general body; `_ctx`/bare forward. Both forms build on the truncated
// remainder helper, which also reports the trunc-quotient parity for the
// tiesToEven choice in remainderNear.

pub(crate) fn d128_remainderTrunc(x: D128, y: D128) -> D128 {
    return d128_remainderTrunc_ctxnull(x, y, None);
}
pub(crate) fn d128_remainderTrunc_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_remainderTrunc_ctxnull(x, y, Some(ctx));
}

pub(crate) fn d128_remainderTrunc_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if (bothFinite(x, y)) {
        if (d128_isNotZER(x) && d128_isNotZER(y)) {
            let (r, _) = remTruncFnzFnz(x, y, ctxnull);
            return r;
        }
        if (d128_isZER(x) && d128_isNotZER(y)) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
        );
    }
    if (d128_isNAN(x) || d128_isNAN(y)) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if (d128_isINF(x)) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
        );
    }
    // x is FIN, y is INF: remainder is x.
    return x;
}

pub(crate) fn d128_remainderNear(x: D128, y: D128) -> D128 {
    return d128_remainderNear_ctxnull(x, y, None);
}
pub(crate) fn d128_remainderNear_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_remainderNear_ctxnull(x, y, Some(ctx));
}

pub(crate) fn d128_remainderNear_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if (bothFinite(x, y)) {
        if (d128_isNotZER(x) && d128_isNotZER(y)) {
            return remainderNearFnzFnz(x, y, ctxnull);
        }
        if (d128_isZER(x) && d128_isNotZER(y)) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
        );
    }
    if (d128_isNAN(x) || d128_isNAN(y)) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if (d128_isINF(x)) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
        );
    }
    return x;
}

/// Computes `r = x - trunc(x/y)*y` and reports whether the (positive)
/// truncated quotient was odd.
fn remTruncFnzFnz(x: D128, y: D128, ctxnull: Option<&Context>) -> (D128, bool) {
    // Scratch context: towardZero rounding, flags discarded (intermediate
    // inexact/overflow must not propagate to the caller).
    let trunc_ctx = Context::with_rounding(Round::TOWARD_ZERO);

    // Step 1: truncated quotient at decimal128 precision.
    let n1 = d128_divide_ctx(x, y, &trunc_ctx);

    // Overflow detection: a saturated quotient yields a wrong remainder.
    if (trunc_ctx.isOverflow()) {
        let nan =
            ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_INT_OVERFLOWS_COEFFICIENT);
        return (nan, false);
    }
    verify!("", d128_isFIN(n1));

    // Step 2: round n to integral toward zero (n1 may be fractional).
    let n = if (d128_qExp(n1) < 0) {
        d128_roundToIntegralTowardZeroSignalInexact_ctxnull(n1, Some(&trunc_ctx))
    } else {
        n1
    };
    verify!("", d128_qExp(n) >= 0);

    // Step 3: parity of the unsigned truncated quotient before negation.
    let trunc_is_odd = if (d128_isZER(n) || d128_qExp(n) != 0) {
        false
    } else {
        (n.ubdLo64 & 1) != 0
    };

    // Step 4: r = x - n*y, via a single-rounding fma(-n, y, x).
    let neg_n = d128_negate(n);
    let r1 = d128_fma_tte(neg_n, y, x);

    // Step 5: zero-result coercion (sign of x, qExp = min(qExp(x), qExp(y))).
    if (d128_isZER(r1)) {
        return (
            d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y))),
            trunc_is_odd,
        );
    }
    return (r1, trunc_is_odd);
}

/// Computes `x - round(x/y, tiesToEven) * y`. `|result| <= |y|/2`.
fn remainderNearFnzFnz(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let (r1, trunc_is_odd) = remTruncFnzFnz(x, y, ctxnull);

    if (!d128_isFIN(r1)) {
        return r1;
    }
    if (d128_isZER(r1)) {
        return r1;
    }

    // r2 = r1 ± y, so |r2| = |y| - |r1|. Scratch toward-zero context isolates
    // flags (Context carries only rounding + flags, so a fresh toward-zero
    // context matches Swift's withRoundingAndNewFlags).
    let trunc_ctx = Context::with_rounding(Round::TOWARD_ZERO);
    let r2 = if (d128_signFlag(r1)) {
        d128_add_ctx(r1, y, &trunc_ctx)
    } else {
        d128_subtract_ctx(r1, y, &trunc_ctx)
    };

    // Pick the smaller magnitude; on a tie pick the even-quotient alternative
    // (r2's quotient parity is opposite trunc_is_odd, so prefer r2 iff odd).
    let cmp = cmpMagFnzFnz(r1, r2);
    if (cmp > 0 || (cmp == 0 && trunc_is_odd)) {
        return r2;
    }
    return r1;
}
