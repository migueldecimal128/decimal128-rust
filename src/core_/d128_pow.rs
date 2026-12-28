// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 pow(x, y): x raised to a decimal power. Integer exponents
// in i32 delegate to d128_pown; a larger integer y keeps x's sign iff y is odd
// (powHugeIntegerY). A finite non-zero x^y takes the fixed-point path first
// (d128_pow_fixed_point.rs), which decides nearly every inexact result; the rest, and
// the exact results, are computed in multiple precision to as many digits as the
// rounding needs (multi_precision_elementary.rs, Go's math/decimal method) and rounded
// once: correctly rounded in every rounding direction. An exact result takes the GDAS
// preferred exponent floor(y*Q(x)), an inexact one keeps all 34 digits (IEEE 754-2019
// Section 5.2).

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const D128_POW_ONE: D128 = d128_fromInt64(1);

// MARK: - ladder

pub(crate) fn d128_pow_tte(x: D128, y: D128) -> D128 {
    d128_pow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_pow_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_pow_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_pow_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_pow_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 pow(x, y): x raised to a decimal power. An integer
/// y delegates to pown (or, beyond 32 bits, to powHugeIntegerY). Correctly rounded in
/// every rounding direction; an exact result takes the GDAS preferred exponent
/// floor(y * Q(x)).
pub(crate) fn d128_pow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_pow_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    // Integer exponent → pown. Covers y = 0 (→ 1 for any x), every integer power,
    // and zero/inf/nan bases with integer y (pown owns those classes).
    if d128_isExactIntegral(y) {
        let n = d128_toInt64TowardZero_ctxnull(y, None);
        if n > i32::MIN as i64 && n <= i32::MAX as i64 {
            return d128_pown_rnd_ctxnull(x, n, rounding, ctxnull);
        }
        return powHugeIntegerY(x, y, rounding, ctxnull);
    }

    // NaN operands (y is not an exact integer here).
    if d128_isNaN(x) || d128_isNaN(y) {
        // pow(1, qNaN) = 1 with no exception (IEEE 754-2019 §9.2).
        if d128_isFiniteNonzero(x)
            && !d128_signFlag(x)
            && d128_isQuietNaN(y)
            && cmpMagFnzFnz(x, D128_POW_ONE) == 0
        {
            return d128_fromInt64(1);
        }
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }

    // x, y finite or infinite; y is non-integer (y may be ∞).
    if d128_isZero(x) {
        if d128_isInfinite(y) {
            // pow(±0, ±∞): y > 0 → +0, y < 0 → +∞ (no divideByZero, per §9.2).
            return if d128_signFlag(y) {
                D128_POS_INFINITY
            } else {
                d128_zero(false, 0)
            };
        }
        return powZerFnz(y, ctxnull);
    }
    if d128_isInfinite(x) {
        if d128_isInfinite(y) {
            return powFnzInf(x, y);
        }
        return powInfFnz(y);
    }
    // x finite non-zero.
    if d128_isInfinite(y) {
        return powFnzInf(x, y);
    }
    powFnzFnz(x, y, rounding, ctxnull)
}

/// pow(x, y) for an integer y outside pown's i32 window (|y| >= 2^31): x's sign
/// survives iff y is odd (IEEE 754-2019 Section 9.2.1); +/-0 and +/-1 take pown's cohorts.
/// A finite non-zero |x| != 1 is computed in multiple precision, as Go's math/decimal
/// does: by pown for |y| < 2^62, else as e^(y ln |x|).
fn powHugeIntegerY(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isNaN(x) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let neg = d128_signFlag(x) && d128_isOddIntegral(y);
    let y_neg = d128_signFlag(y);
    if d128_isZero(x) {
        if y_neg {
            return ctxSignalDivByZero_ctxnull(ctxnull, neg); // ±∞, divideByZero
        }
        return d128_zero(neg, d128_qExp(x) * 9999); // pownZER's cohort (clamped)
    }
    if d128_isInfinite(x) {
        return if y_neg {
            d128_zero(neg, 0)
        } else {
            d128_infinity(neg)
        };
    }
    // |x| == 1: pown's cohort, clamp(y*Q(x), -33, 0); |y| >= 2^31 and Q(x) <= 0.
    if cmpMagFnzFnz(x, D128_POW_ONE) == 0 {
        let q = if d128_qExp(x) < 0 && !y_neg { -33 } else { 0 };
        return d128_oneWithQExp(neg, q);
    }
    // multiPrecisionPow128 gives x's sign to an odd y, so neg is not needed here.
    roundUnroundedResult_ctxnull(
        multiPrecisionPow128(unpackedFromD128(x), unpackedFromD128(y)),
        rounding,
        ctxnull,
    )
}

// MARK: - special classes (non-integer y)

// pow(+/-0, y), y finite non-integer. Sign is always positive (y can't be odd).
fn powZerFnz(y: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_signFlag(y) {
        return ctxSignalDivByZero_ctxnull(ctxnull, false); // y < 0 → +∞, divideByZero
    }
    d128_zero(false, 0) // y > 0 → +0
}

// pow(+/-inf, y), y finite non-integer.
fn powInfFnz(y: D128) -> D128 {
    if d128_signFlag(y) {
        return d128_zero(false, 0); // y < 0 → +0
    }
    D128_POS_INFINITY // y > 0 → +∞
}

// pow(x, +/-inf), x finite non-zero or +/-inf.
fn powFnzInf(x: D128, y: D128) -> D128 {
    if d128_isFiniteNonzero(x) && cmpMagFnzFnz(x, D128_POW_ONE) == 0 {
        return d128_fromInt64(1); // pow(±1, ±∞) = 1
    }
    let x_less_than_one = d128_isFiniteNonzero(x) && d128_sciExp(x) < 0;
    let y_neg = d128_signFlag(y);
    if x_less_than_one != y_neg {
        d128_zero(false, 0)
    } else {
        D128_POS_INFINITY
    }
}

// MARK: - finite non-zero core

fn powFnzFnz(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // Negative base with non-integer exponent -> invalid.
    if d128_signFlag(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::POWER_OF_NEG_BASE_NON_INTEGER_EXPONENT,
            D128_QNAN0,
        );
    }
    // Fixed point first (decimal128-c-libbid's method): it decides nearly every result.
    // What it leaves (exact results, which take the preferred exponent; results within
    // its error of a rounding boundary; the ends of the range) takes the multiple-
    // precision path.
    if let Some(r) = d128_powFixedPoint(x, y, rounding, ctxnull) {
        return r;
    }
    roundUnroundedResult_ctxnull(
        multiPrecisionPow128(unpackedFromD128(x), unpackedFromD128(y)),
        rounding,
        ctxnull,
    )
}

// MARK: - integrality predicates

/// True iff x is an exact integer (a finite value with no fractional part).
pub(crate) fn d128_isExactIntegral(x: D128) -> bool {
    if !d128_isFinite(x) {
        return false;
    }
    if d128_isZero(x) {
        return true;
    }
    let q = d128_qExp(x);
    if q >= 0 {
        return true;
    }
    let drop = -q;
    let digit_len = d128_digitLen(x);
    if drop >= digit_len {
        return false; // |x| < 1, nonzero
    }
    let qr = div_128_pow10_q128res(d128_u128(x), drop);
    qr.residue == RESIDUE_EXACT
}

/// True iff x is an odd integer. The caller guarantees x is an exact integer.
pub(crate) fn d128_isOddIntegral(x: D128) -> bool {
    let q = d128_qExp(x);
    if q > 0 {
        return false; // a multiple of 10
    }
    let c = d128_u128(x);
    if q == 0 {
        return (c.dw0() & 1) != 0;
    }
    let qr = div_128_pow10_q128res(c, -q);
    (qr.quotDw0 & 1) != 0
}
