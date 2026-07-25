// D128 divide (IEEE 754 §5.4.1). `_rnd_ctxnull` is the general body; `_tte`/
// `_rnd`/`_ctx` are thin specializations. divideInteger and the remainder ops
// (which build on round-to-integral + fma) follow the divide bodies below.

use super::*;
use crate::primitive::*;

pub(crate) fn d128_divide_tte(x: D128, y: D128) -> D128 {
    d128_divide_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_divide_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_divide_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_divide_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_divide_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

pub(crate) fn d128_divide_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return divFnzFnz_rnd_ctx(x, y, result_sign, rounding, ctxnull);
        }
        if d128_isZER(x) && d128_isZER(y) {
            return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_ZERO_BY_ZERO);
        }
        if d128_isZER(x) {
            return d128_zero(result_sign, d128_qExp(x) - d128_qExp(y));
        }
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isINF(x) && d128_isINF(y) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_INF_BY_INF);
    }
    if d128_isINF(y) {
        return d128_zero(result_sign, -6176);
    }
    d128_infinity(result_sign)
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
    if y_coeff.dw0() == pow10_128_dw0(m) && y_coeff.dw1() == pow10_128_dw1(m) {
        return divPow10Divisor_rnd_ctx(x, resultSign, q_preferred, m, rounding, ctxnull);
    }

    // CD-width divisor (digitLen(y) <= 4, so m <= 3). Two sub-paths:
    //   (a) integer-exact: cx / cy has remainder 0, so qI already sits at the preferred
    //       exponent as the canonical cohort member -- return it directly, no scale and
    //       no trailing-zero strip. This is the ET band: one 128/64 divide.
    //   (b) inexact: the scaled dividend is exactly 34 + digitLen(y) <= 38 digits, so it
    //       fits 128 bits, and the divisor fits 64 bits -- the whole correctly-rounded
    //       result is a single 128/64 on the scaled numerator. This is the WD/XD
    //       scaled-numerator path (below) narrowed to 128-bit width; it stays 128 bits
    //       throughout rather than widening the dividend to 256 for a full-width divide.
    if m <= 3 {
        let cx = d128_u128(x);
        let qint = divRem_q128r64_128x64(cx.dw0(), cx.dw1(), y_coeff.dw0());
        if qint.remDw0 == 0 && !isZero_bool_128(qint.quotDw0, qint.quotDw1) {
            return finalize_128_ctxnull(
                resultSign,
                q_preferred,
                fromLoHi_128_64x64(qint.quotDw0, qint.quotDw1),
                RESIDUE_EXACT,
                rounding,
                ctxnull,
            );
        }
        let digit_len_delta_cd = d128_digitLen(x) - (m + 1);
        let numerator_scale_cd = 34 - digit_len_delta_cd;
        verify!("", numerator_scale_cd > 0);
        let scaled_num_cd = mulPow10_128_128(x.ubdLo64, d128_hi49(x), numerator_scale_cd);
        let qr = divRem_q128r64_128x64(scaled_num_cd.dw0(), scaled_num_cd.dw1(), y_coeff.dw0());
        let residue_cd = residueFromRemainderDivisor_64(qr.remDw0, y_coeff.dw0());
        let mut q_z_cd = q_preferred - numerator_scale_cd;
        let mut coefficient_cd = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
        if residue_cd == RESIDUE_EXACT && q_z_cd < q_preferred {
            let ss = strip_s128sc_128(
                coefficient_cd.dw0(),
                coefficient_cd.dw1(),
                q_preferred - q_z_cd,
            );
            coefficient_cd = ss.stripped128();
            q_z_cd += ss.stripCount;
        }
        return finalize_128_ctxnull(
            resultSign,
            q_z_cd,
            coefficient_cd,
            residue_cd,
            rounding,
            ctxnull,
        );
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

    if residue == RESIDUE_EXACT && q_z < q_preferred {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), q_preferred - q_z);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }

    finalize_128_ctxnull(resultSign, q_z, coefficient, residue, rounding, ctxnull)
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
    if m > 0 {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), m);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }
    finalize_128_ctxnull(
        resultSign,
        q_z,
        coefficient,
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    )
}

// MARK: - divideInteger
//
// divideInteger never rounds — `trunc(x/y)` is exact (or NaN/Inf), so there is
// no `_rnd`/`_tte` rung. `_ctxnull` is the general body; `_ctx`/bare forward.

pub(crate) fn d128_divideInteger(x: D128, y: D128) -> D128 {
    d128_divideInteger_ctxnull(x, y, None)
}
pub(crate) fn d128_divideInteger_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_divideInteger_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_divideInteger_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return divIntFnzFnz_rnd_ctx(x, y, ctxnull);
        }
        let result_sign = d128_signFlag(x) != d128_signFlag(y);
        if d128_isZER(x) && d128_isZER(y) {
            return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_ZERO_BY_ZERO);
        }
        if d128_isZER(x) {
            // 0 / y -> 0 (qExp = 0, the canonical integer form).
            return d128_zero(result_sign, 0);
        }
        // x is FNZ, y is ZER -> signed infinity.
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isINF(x) && d128_isINF(y) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_INF_BY_INF);
    }
    if d128_isINF(x) {
        return d128_infinity(result_sign);
    }
    // y is INF, x finite -> 0.
    d128_zero(result_sign, 0)
}

fn divIntFnzFnz_rnd_ctx(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let q1 = d128_divide_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, None); // quiet
    verify!("", d128_isFIN(q1)); // FNZ/FNZ towardZero is never non-finite

    // Round to integral toward zero: drop the fractional part, qExp >= 0.
    let q2 = d128_roundToIntegralTowardZeroSignalInexact_ctxnull(q1, None);
    verify!("", d128_isFIN(q2));
    let q2_q = d128_qExp(q2);
    verify!("", q2_q >= 0);

    // Normalize toward qExp = 0 using precision headroom.
    if q2_q == 0 {
        return q2;
    }
    if d128_isZER(q2) {
        return d128_zero(d128_signFlag(q2), 0);
    }
    let z_q = q2_q;
    let digit_len = d128_digitLen(q2);
    let headroom = 34 - digit_len;
    if headroom < z_q {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INT_OVERFLOWS_COEFFICIENT,
        );
    }
    decimalFNZ_128(
        d128_signFlag(q2),
        0,
        mulPow10_128_128(q2.ubdLo64, d128_hi49(q2), z_q),
    )
}

// MARK: - Remainder
//
// Remainder never rounds — its result is exact (|r| < |y|) or NaN. `_ctxnull`
// is the general body; `_ctx`/bare forward. Both forms build on the truncated
// remainder helper, which also reports the trunc-quotient parity for the
// tiesToEven choice in remainderNear.

pub(crate) fn d128_remainderTrunc(x: D128, y: D128) -> D128 {
    d128_remainderTrunc_ctxnull(x, y, None)
}
pub(crate) fn d128_remainderTrunc_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_remainderTrunc_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_remainderTrunc_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            let (r, _) = remTruncFnzFnz(x, y, ctxnull);
            return r;
        }
        if d128_isZER(x) && d128_isNotZER(y) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
        );
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if d128_isINF(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
        );
    }
    // x is FIN, y is INF: remainder is x.
    x
}

pub(crate) fn d128_remainderNear(x: D128, y: D128) -> D128 {
    d128_remainderNear_ctxnull(x, y, None)
}
pub(crate) fn d128_remainderNear_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_remainderNear_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_remainderNear_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return remainderNearFnzFnz(x, y, ctxnull);
        }
        if d128_isZER(x) && d128_isNotZER(y) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
        );
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if d128_isINF(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
        );
    }
    x
}

/// Computes `r = x - trunc(x/y)*y` and reports whether the (positive)
/// truncated quotient was odd.
fn remTruncFnzFnz(x: D128, y: D128, ctxnull: Option<&Context>) -> (D128, bool) {
    // Scratch context: towardZero rounding, flags discarded (intermediate
    // inexact/overflow must not propagate to the caller).
    let trunc_ctx = Context::with_rounding(Round::ROUND_TOWARD_ZERO);

    // Step 1: truncated quotient at decimal128 precision.
    let n1 = d128_divide_ctx(x, y, &trunc_ctx);

    // Overflow detection: a saturated quotient yields a wrong remainder.
    if trunc_ctx.isOverflow() {
        let nan =
            ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::DIV_INT_OVERFLOWS_COEFFICIENT);
        return (nan, false);
    }
    verify!("", d128_isFIN(n1));

    // Step 2: round n to integral toward zero (n1 may be fractional).
    let n = if d128_qExp(n1) < 0 {
        d128_roundToIntegralTowardZeroSignalInexact_ctxnull(n1, Some(&trunc_ctx))
    } else {
        n1
    };
    verify!("", d128_qExp(n) >= 0);

    // Step 3: parity of the unsigned truncated quotient before negation.
    let trunc_is_odd = if d128_isZER(n) || d128_qExp(n) != 0 {
        false
    } else {
        (n.ubdLo64 & 1) != 0
    };

    // Step 4: r = x - n*y, via a single-rounding fma(-n, y, x).
    let neg_n = d128_negate(n);
    let r1 = d128_fma_tte(neg_n, y, x);

    // Step 5: zero-result coercion (sign of x, qExp = min(qExp(x), qExp(y))).
    if d128_isZER(r1) {
        return (
            d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y))),
            trunc_is_odd,
        );
    }
    (r1, trunc_is_odd)
}

/// Computes `x - round(x/y, tiesToEven) * y`. `|result| <= |y|/2`.
fn remainderNearFnzFnz(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let (r1, trunc_is_odd) = remTruncFnzFnz(x, y, ctxnull);

    if !d128_isFIN(r1) {
        return r1;
    }
    if d128_isZER(r1) {
        return r1;
    }

    // r2 = r1 ± y, so |r2| = |y| - |r1|. Scratch toward-zero context isolates
    // flags (Context carries only rounding + flags, so a fresh toward-zero
    // context matches Swift's withRoundingAndNewFlags).
    let trunc_ctx = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
    let r2 = if d128_signFlag(r1) {
        d128_add_ctx(r1, y, &trunc_ctx)
    } else {
        d128_subtract_ctx(r1, y, &trunc_ctx)
    };

    // Pick the smaller magnitude; on a tie pick the even-quotient alternative
    // (r2's quotient parity is opposite trunc_is_odd, so prefer r2 iff odd).
    let cmp = cmpMagFnzFnz(r1, r2);
    if cmp > 0 || (cmp == 0 && trunc_is_odd) {
        return r2;
    }
    r1
}
