// IEEE 754-2019 §9.2 pow(x, y). Transliterated from Swift D128Pow. Integer
// exponents delegate to pown; the finite-nonzero transcendental core computes
// x^y = exp10(y · log10(x)) entirely in the 38-digit D38 intermediate (a single
// final round), then applies the GDAS preferred exponent ⌊y·Q(x)⌋.

use super::*;
use crate::primitive::*;

const Q_MAX: i64 = 6111;
const Q_TINY: i64 = -6176;

// MARK: - ladder

pub(crate) fn d128_pow_tte(x: D128, y: D128) -> D128 {
    return d128_pow_rnd_ctxnull(x, y, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_pow_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    return d128_pow_rnd_ctxnull(x, y, rnd, None);
}
pub(crate) fn d128_pow_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_pow_rnd_ctxnull(x, y, ctx.round, Some(ctx));
}

pub(crate) fn d128_pow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Integer exponent → pown. Covers y = 0 (→ 1 for any x), every integer power,
    // and zero/inf/nan bases with integer y (pown owns those classes).
    if (d128_isExactIntegral(y)) {
        let n = d128_toInt64TowardZero_ctxnull(y, None);
        if (n > i32::MIN as i64 && n <= i32::MAX as i64) {
            return d128_pown_rnd_ctxnull(x, n, rounding, ctxnull);
        }
        // |y| too large for pown: only a magnitude-1 base stays finite.
        if (d128_isFNZ(x) && cmpMagFnzFnz(x, d128_fromInt(1)) == 0) {
            let neg = d128_signFlag(x) && d128_isOddIntegral(y);
            return if (neg) {
                d128_fromInt(-1)
            } else {
                d128_fromInt(1)
            };
        }
        // else fall through: a huge integer y overflows/underflows in the matrix.
    }

    // NaN operands (y is not an exact integer here).
    if (d128_isNAN(x) || d128_isNAN(y)) {
        // pow(1, qNaN) = 1 with no exception (IEEE 754-2019 §9.2).
        if (d128_isFNZ(x)
            && !d128_signFlag(x)
            && d128_isQNAN(y)
            && cmpMagFnzFnz(x, d128_fromInt(1)) == 0)
        {
            return d128_fromInt(1);
        }
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }

    // x, y finite or infinite; y is non-integer (y may be ∞).
    if (d128_isZER(x)) {
        if (d128_isINF(y)) {
            // pow(±0, ±∞): y > 0 → +0, y < 0 → +∞ (no divideByZero, per §9.2).
            return if (d128_signFlag(y)) {
                D128_POS_INFINITY
            } else {
                d128_zero(false, 0)
            };
        }
        return powZerFnz(y, ctxnull);
    }
    if (d128_isINF(x)) {
        if (d128_isINF(y)) {
            return powFnzInf(x, y);
        }
        return powInfFnz(y);
    }
    // x finite non-zero.
    if (d128_isINF(y)) {
        return powFnzInf(x, y);
    }
    return powFnzFnz(x, y, rounding, ctxnull);
}

// MARK: - special classes (non-integer y)

// pow(±0, y), y finite non-integer. Sign is always positive (y can't be odd).
fn powZerFnz(y: D128, ctxnull: Option<&Context>) -> D128 {
    if (d128_signFlag(y)) {
        return ctxSignalDivByZero_ctxnull(ctxnull, false); // y < 0 → +∞, divideByZero
    }
    return d128_zero(false, 0); // y > 0 → +0
}

// pow(±∞, y), y finite non-integer.
fn powInfFnz(y: D128) -> D128 {
    if (d128_signFlag(y)) {
        return d128_zero(false, 0); // y < 0 → +0
    }
    return D128_POS_INFINITY; // y > 0 → +∞
}

// pow(x, ±∞), x finite non-zero or ±∞.
fn powFnzInf(x: D128, y: D128) -> D128 {
    if (d128_isFNZ(x) && cmpMagFnzFnz(x, d128_fromInt(1)) == 0) {
        return d128_fromInt(1); // pow(±1, ±∞) = 1
    }
    let x_less_than_one = d128_isFNZ(x) && d128_sciExp(x) < 0;
    let y_neg = d128_signFlag(y);
    return if (x_less_than_one != y_neg) {
        d128_zero(false, 0)
    } else {
        D128_POS_INFINITY
    };
}

// MARK: - finite non-zero core

fn powFnzFnz(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // Negative base with non-integer exponent → invalid.
    if (d128_signFlag(x)) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::POWER_OF_NEG_BASE_NON_INTEGER_EXPONENT,
        );
    }
    let xd = D38::from_sign_qexp(false, d128_qExp(x), x.ubdLo64, d128_hi49(x));
    let yd = D38::from_sign_qexp(d128_signFlag(y), d128_qExp(y), y.ubdLo64, d128_hi49(y));

    // x^y = exp10(y · log10(x)), full 38-digit precision through the product.
    let log10_x = logMagnitudeD38(xd, true);
    let y_log10_x = d38_multiply(yd, log10_x);
    let result = exp10FromD38(y_log10_x, rounding, ctxnull);

    // GDAS preferred exponent ⌊y·Q(x)⌋ (only for a finite-nonzero result).
    if (d128_isFNZ(result)) {
        return applyPreferredScale(result, powPreferredQExp(x, y, yd));
    }
    return result;
}

fn powPreferredQExp(x: D128, y: D128, yd: D38) -> i64 {
    let q_x = d128_qExp(x);
    if (q_x == 0) {
        return 0;
    }
    if (d128_sciExp(y) >= 5) {
        return if (d128_signFlag(y)) { Q_TINY } else { Q_MAX };
    }
    let prod = d38_multiply(yd, d38_fromInt(q_x));
    let floored = d38_roundToIntegralTowardNegative(prod);
    let l = d38_toLongOrMin(floored);
    return l.clamp(Q_TINY, Q_MAX);
}

// Re-express a finite-nonzero result with quantum exponent `preferredQExp` when
// the cohort allows — pad trailing zeros (precision headroom) or strip them. A
// no-op on a full-precision inexact result. Value-preserving, raises no flags.
fn applyPreferredScale(x: D128, preferredQExp: i64) -> D128 {
    let x_q = d128_qExp(x);
    let q_delta = x_q - preferredQExp;
    if (q_delta == 0) {
        return x;
    }
    if (q_delta > 0) {
        let digit_len = d128_digitLen(x);
        let headroom = (34 - digit_len).min(x_q - Q_TINY);
        if (q_delta <= headroom) {
            let c = d128_u128(x);
            let scaled = mulPow10_128_128(c.dw0(), c.dw1(), q_delta);
            return decimalFNZ_64x64(d128_signFlag(x), x_q - q_delta, scaled.dw0(), scaled.dw1());
        }
        return x;
    }
    // q_delta < 0: raise the exponent toward preferred by stripping trailing zeros.
    return d128_stripTrailingZeros(x, -q_delta);
}

// MARK: - integrality predicates

/// True iff x is an exact integer (a finite value with no fractional part).
pub(crate) fn d128_isExactIntegral(x: D128) -> bool {
    if (!d128_isFIN(x)) {
        return false;
    }
    if (d128_isZER(x)) {
        return true;
    }
    let q = d128_qExp(x);
    if (q >= 0) {
        return true;
    }
    let drop = -q;
    let digit_len = d128_digitLen(x);
    if (drop >= digit_len) {
        return false; // |x| < 1, nonzero
    }
    let qr = div_128_pow10_q128res(d128_u128(x), drop);
    return qr.residue == RESIDUE_EXACT;
}

/// True iff x is an odd integer. The caller guarantees x is an exact integer.
pub(crate) fn d128_isOddIntegral(x: D128) -> bool {
    let q = d128_qExp(x);
    if (q > 0) {
        return false; // a multiple of 10
    }
    let c = d128_u128(x);
    if (q == 0) {
        return (c.dw0() & 1) != 0;
    }
    let qr = div_128_pow10_q128res(c, -q);
    return (qr.quotDw0 & 1) != 0;
}
