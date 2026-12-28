// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 5.6.1 comparison: the quiet and signaling tri-state cores over
// Comparison754, the Int boundary shims (`d128_cmp754Quiet`,
// `d128_cmp754Signaling`), the FNZ magnitude compare `cmpMagFnzFnz` (shared
// with the other operations) with its binary-exponent bracket pre-check, and the
// Boolean comparison predicates, each in a quiet and a `_ctx` form. NaN operands yield
// UNORDERED; the quiet cores signal invalid only on sNaN, the signaling cores on any
// NaN.

use super::*;
use crate::primitive::*;

// MARK: - Tri-state cores

/// IEEE 754 quiet compare core. NaN operands yield `.unordered`.
/// Signaling NaNs do not signal under `Quiet` (flags discarded).
#[inline(always)]
fn cmp754Quiet(x: D128, y: D128) -> Comparison754 {
    if d128_bothFinite(x, y) {
        return cmp754FinFin(x, y);
    }
    if d128_isNaN(x) || d128_isNaN(y) {
        return Comparison754::UNORDERED;
    }
    cmp754NotFinite(x, y)
}

/// IEEE 754 signaling compare core. Same as `cmp754Quiet` but signals
/// invalid on any NaN (quiet or signaling). Under `Quiet`, signaling is a no-op.
#[inline(always)]
fn cmp754Signaling(x: D128, y: D128) -> Comparison754 {
    if d128_bothFinite(x, y) {
        return cmp754FinFin(x, y);
    }
    if d128_isNaN(x) || d128_isNaN(y) {
        signalInvalidCmp754_quiet();
        return Comparison754::UNORDERED;
    }
    cmp754NotFinite(x, y)
}

// MARK: - One-word operands

/// Whether x and y are both finite with one-word coefficients: their high words hold
/// only the exponent and the sign. An infinity or a NaN has bits set there.
#[inline(always)]
fn both_coeff64(x: D128, y: D128) -> bool {
    ((x.ubdHi64 | y.ubdHi64) & ((1i64 << 49) - 1)) == 0
}

/// `cmp_coeff64` (Go's ubdCmpWord) returns -1, 0 or 1 as x is below, equal to or
/// above y, for x and y that pass `both_coeff64`. The coefficient of the operand with
/// the larger exponent is scaled by 10^gap, gap capped at 19 (a larger gap with a
/// nonzero coefficient decides by itself), and compared with the other after one
/// 64-by-64-bit multiply; the result is chosen without branches.
#[inline(always)]
fn cmp_coeff64(x: D128, y: D128) -> i64 {
    let x_coefficient = x.ubdLo64 as u64;
    let y_coefficient = y.ubdLo64 as u64;
    // The sign that counts: a zero is not negative.
    let x_negative = (((x.ubdHi64 as u64) >> 49)
        & ((x_coefficient | x_coefficient.wrapping_neg()) >> 63)
        & 1) as i64;
    let y_negative = (((y.ubdHi64 as u64) >> 49)
        & ((y_coefficient | y_coefficient.wrapping_neg()) >> 63)
        & 1) as i64;
    let gap = (x.ubdHi64 >> 50) - (y.ubdHi64 >> 50);
    let swapped = gap >> 63; // all ones if x has the smaller exponent, and y is scaled
    let difference = (x_coefficient ^ y_coefficient) & (swapped as u64);
    let scaled = x_coefficient ^ difference;
    let other = y_coefficient ^ difference;
    let gap_magnitude = (gap ^ swapped) - swapped;
    let (high, low) = mul64(
        scaled,
        p10lo(if gap_magnitude < 19 {
            gap_magnitude
        } else {
            19
        }),
    );
    let far = (((19 - gap_magnitude) as u64) >> 63) & ((scaled | scaled.wrapping_neg()) >> 63);
    let below = (low < other) as i64;
    let above = (other < low) as i64;
    let beyond = (((high | high.wrapping_neg()) >> 63) | far) as i64;
    let mut order = (above | beyond) - (below & !beyond);
    order = (order ^ swapped) - swapped; // reversed if the operands were swapped
    order = (order ^ -x_negative) + x_negative; // reversed for a negative x
    let sign_order = y_negative - x_negative; // the order when the signs differ
    let signs_differ = -(sign_order & 1);
    (order & !signs_differ) | (sign_order & signs_differ)
}

/// -1, 0 or 1 as LT, EQ or GT.
#[inline(always)]
fn comparisonOfOrder(order: i64) -> Comparison754 {
    match order {
        -1 => Comparison754::LT,
        0 => Comparison754::EQ,
        _ => Comparison754::GT,
    }
}

/// -1, 0 or 1 for x and y whose high words are equal and hold no coefficient bits:
/// the same sign and exponent, one-word coefficients. The coefficients compare as
/// they are, reversed for a negative sign (two zeros of one sign are equal).
#[inline(always)]
fn cmp_sameHi64(x: D128, y: D128) -> i64 {
    let x_coefficient = x.ubdLo64 as u64;
    let y_coefficient = y.ubdLo64 as u64;
    let order = (x_coefficient > y_coefficient) as i64 - (x_coefficient < y_coefficient) as i64;
    let negative = ((x.ubdHi64 as u64 >> 49) & 1) as i64;
    (order ^ -negative) + negative
}

/// Whether x and y have equal high words that hold no coefficient bits (the test of
/// d128_add_tte's inline entry): finite, one-word, the same sign and exponent.
#[inline(always)]
fn sameHi64_coeff64(x: D128, y: D128) -> bool {
    let xh = x.ubdHi64 as u64;
    ((xh ^ y.ubdHi64 as u64) | (xh << 15)) == 0
}

/// The quiet compare past the inline tests: the pairs that are not both one-word, by
/// the general core. Out of line, like d128_add_slow_tte.
#[inline(never)]
fn cmp754QuietSlow(x: D128, y: D128) -> Comparison754 {
    cmp754Quiet(x, y)
}

/// The signaling compare past the inline tests: the pairs that are not both one-word,
/// by the general core.
#[inline(never)]
fn cmp754SignalingSlow(x: D128, y: D128) -> Comparison754 {
    cmp754Signaling(x, y)
}

/// The quiet core for the entries without a context: inline, the same sign and exponent
/// with one-word coefficients, then any other pair of one-word coefficients
/// (cmp_coeff64); every other pair goes to cmp754QuietSlow. Taking the
/// second one-word case inline keeps a call off it (in decimal128-c it cost POWER9
/// taxi_trips and tax_preparation time).
#[inline(always)]
fn cmp754QuietWithCoeff64Path(x: D128, y: D128) -> Comparison754 {
    if sameHi64_coeff64(x, y) {
        return comparisonOfOrder(cmp_sameHi64(x, y));
    }
    if both_coeff64(x, y) {
        return comparisonOfOrder(cmp_coeff64(x, y));
    }
    cmp754QuietSlow(x, y)
}

/// The signaling core for the entries without a context, as the quiet one.
#[inline(always)]
fn cmp754SignalingWithCoeff64Path(x: D128, y: D128) -> Comparison754 {
    if sameHi64_coeff64(x, y) {
        return comparisonOfOrder(cmp_sameHi64(x, y));
    }
    if both_coeff64(x, y) {
        return comparisonOfOrder(cmp_coeff64(x, y));
    }
    cmp754SignalingSlow(x, y)
}

// MARK: - Int boundary

/// IEEE 754 quiet compare. Returns a `CMP754_*` code; NaN operands yield
/// `CMP754_UNORDERED`.
#[inline(always)]
pub(crate) fn d128_cmp754Quiet(x: D128, y: D128) -> i64 {
    cmp754QuietWithCoeff64Path(x, y).rawValue()
}

/// IEEE 754 signaling compare. As `d128_cmp754Quiet`, but signals invalid on any
/// NaN. Returns a `CMP754_*` code.
#[inline(always)]
pub(crate) fn d128_cmp754Signaling(x: D128, y: D128) -> i64 {
    cmp754SignalingWithCoeff64Path(x, y).rawValue()
}

// MARK: - Magnitude compare (FNZ vs FNZ)

/// Magnitude compare of two finite-nonzero values: -1 / 0 / +1. Shared with the
/// add and subtract cores.
pub(crate) fn cmpMagFnzFnz(x: D128, y: D128) -> i64 {
    verify!("", d128_isFiniteNonzero(x) && d128_isFiniteNonzero(y));
    let q_delta = d128_qExp(x) - d128_qExp(y);
    if q_delta >= 34 {
        return 1;
    }
    if q_delta <= -34 {
        return -1;
    }
    let x_coeff = d128_u128(x);
    let y_coeff = d128_u128(y);
    let x_bit_len = bitLen_int_128(x_coeff.dw0(), x_coeff.dw1());
    let y_bit_len = bitLen_int_128(y_coeff.dw0(), y_coeff.dw1());
    let x_digit_len = digitLen_int_128_withBitLen(x_coeff.dw0(), x_coeff.dw1(), x_bit_len);
    let y_digit_len = digitLen_int_128_withBitLen(y_coeff.dw0(), y_coeff.dw1(), y_bit_len);
    let cmp_bexp = cmpBExpMagnitudeFnzFnz(
        d128_qExp(x),
        x_bit_len,
        x_digit_len,
        d128_qExp(y),
        y_bit_len,
        y_digit_len,
    );
    if cmp_bexp != 0 {
        return cmp_bexp;
    }
    let mut x_aligned = x_coeff;
    let mut y_aligned = y_coeff;
    // |qDelta| is bounded by digitLen_max (34 for decimal128) because sciExps
    // match, so qDelta = digitLen_y - digitLen_x. The binary-bracket pre-check
    // makes typical qDelta small but doesn't tighten this worst-case bound.
    if q_delta > 0 {
        x_aligned = mulPow10_128_128(x_aligned.dw0(), x_aligned.dw1(), q_delta);
    } else if q_delta < 0 {
        y_aligned = mulPow10_128_128(y_aligned.dw0(), y_aligned.dw1(), -q_delta);
    }
    cmp_int_128x128(
        x_aligned.dw0(),
        x_aligned.dw1(),
        y_aligned.dw0(),
        y_aligned.dw1(),
    )
}

pub(crate) fn cmpBExpMagnitudeFnzFnz(
    xQExp: i64,
    xBitLen: i64,
    xDigitLen: i64,
    yQExp: i64,
    yBitLen: i64,
    yDigitLen: i64,
) -> i64 {
    let x_e = eExpFnz(xQExp, xDigitLen);
    let y_e = eExpFnz(yQExp, yDigitLen);
    if x_e != y_e {
        return ((x_e - y_e) >> 63) | 1; // -1 or 1
    }
    if calcBExpMin(xBitLen, xQExp) > calcBExpMax(yBitLen, yQExp) {
        return 1;
    }
    if calcBExpMax(xBitLen, xQExp) < calcBExpMin(yBitLen, yQExp) {
        return -1;
    }
    0
}

#[inline(always)]
fn eExpFnz(qExp: i64, digitLen: i64) -> i64 {
    verify!("", digitLen > 0);
    qExp + digitLen - 1
}

// MARK: - Quiet Boolean predicates (11)

#[inline(always)]
pub(crate) fn d128_isEqual(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isNotEqual(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) != Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isLess(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) == Comparison754::LT
}
#[inline(always)]
pub(crate) fn d128_isLessEqual(x: D128, y: D128) -> bool {
    let r = cmp754QuietWithCoeff64Path(x, y);
    r == Comparison754::LT || r == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isGreater(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) == Comparison754::GT
}
#[inline(always)]
pub(crate) fn d128_isGreaterEqual(x: D128, y: D128) -> bool {
    let r = cmp754QuietWithCoeff64Path(x, y);
    r == Comparison754::GT || r == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isUnordered(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) == Comparison754::UNORDERED
}
#[inline(always)]
pub(crate) fn d128_isOrdered(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) != Comparison754::UNORDERED
}
/// `not(x > y)` -- true when `x <= y` or unordered. Distinct from
/// `isLessEqual` because NaN cases differ: this returns true on
/// unordered, the other false.
#[inline(always)]
pub(crate) fn d128_isNotGreater(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) != Comparison754::GT
}
/// `not(x < y)` -- true when `x >= y` or unordered.
#[inline(always)]
pub(crate) fn d128_isNotLess(x: D128, y: D128) -> bool {
    cmp754QuietWithCoeff64Path(x, y) != Comparison754::LT
}
/// True when `x > y` or unordered.
#[inline(always)]
pub(crate) fn d128_isGreaterUnordered(x: D128, y: D128) -> bool {
    let r = cmp754QuietWithCoeff64Path(x, y);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
/// True when `x < y` or unordered.
#[inline(always)]
pub(crate) fn d128_isLessUnordered(x: D128, y: D128) -> bool {
    let r = cmp754QuietWithCoeff64Path(x, y);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}

// MARK: - Signaling Boolean predicates (11) — same values under the quiet path

#[inline(always)]
pub(crate) fn d128_isEqualSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) == Comparison754::EQ
}

#[inline(always)]
pub(crate) fn d128_isNotEqualSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) != Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isLessSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) == Comparison754::LT
}
#[inline(always)]
pub(crate) fn d128_isLessEqualSignaling(x: D128, y: D128) -> bool {
    let r = cmp754SignalingWithCoeff64Path(x, y);
    r == Comparison754::LT || r == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isGreaterSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) == Comparison754::GT
}
#[inline(always)]
pub(crate) fn d128_isGreaterEqualSignaling(x: D128, y: D128) -> bool {
    let r = cmp754SignalingWithCoeff64Path(x, y);
    r == Comparison754::GT || r == Comparison754::EQ
}

#[inline(always)]
pub(crate) fn d128_isUnorderedSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) == Comparison754::UNORDERED
}

#[inline(always)]
pub(crate) fn d128_isOrderedSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) != Comparison754::UNORDERED
}
#[inline(always)]
pub(crate) fn d128_isNotGreaterSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) != Comparison754::GT
}
#[inline(always)]
pub(crate) fn d128_isNotLessSignaling(x: D128, y: D128) -> bool {
    cmp754SignalingWithCoeff64Path(x, y) != Comparison754::LT
}
#[inline(always)]
pub(crate) fn d128_isGreaterUnorderedSignaling(x: D128, y: D128) -> bool {
    let r = cmp754SignalingWithCoeff64Path(x, y);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
#[inline(always)]
pub(crate) fn d128_isLessUnorderedSignaling(x: D128, y: D128) -> bool {
    let r = cmp754SignalingWithCoeff64Path(x, y);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}

fn cmp754FinFin(x: D128, y: D128) -> Comparison754 {
    verify!("", d128_bothFinite(x, y));
    if d128_isZero(x) {
        if d128_isZero(y) {
            return Comparison754::EQ;
        }
        return if d128_signFlag(y) {
            Comparison754::GT
        } else {
            Comparison754::LT
        };
    }
    if d128_isZero(y) {
        return if d128_signFlag(x) {
            Comparison754::LT
        } else {
            Comparison754::GT
        };
    }
    // both FNZ
    let x_sign_flag = d128_signFlag(x);
    if x_sign_flag != d128_signFlag(y) {
        return if x_sign_flag {
            Comparison754::LT
        } else {
            Comparison754::GT
        };
    }
    let cmp_mag = cmpMagFnzFnz(x, y);
    if cmp_mag == 0 {
        return Comparison754::EQ;
    }
    let signed = if x_sign_flag { -cmp_mag } else { cmp_mag };
    Comparison754::fromSignum(signed)
}

fn cmp754NotFinite(x: D128, y: D128) -> Comparison754 {
    verify!("", !d128_isNaN(x) && !d128_isNaN(y));
    verify!("", d128_isInfinite(x) || d128_isInfinite(y));
    if d128_isInfinite(x) && d128_isInfinite(y) {
        if d128_signFlag(x) == d128_signFlag(y) {
            return Comparison754::EQ;
        }
        return if d128_signFlag(x) {
            Comparison754::LT
        } else {
            Comparison754::GT
        };
    }
    if d128_isInfinite(x) {
        return if d128_signFlag(x) {
            Comparison754::LT
        } else {
            Comparison754::GT
        };
    }
    if d128_signFlag(y) {
        Comparison754::GT
    } else {
        Comparison754::LT
    }
}

// MARK: - Context-aware tri-state cores

fn cmp754Quiet_ctx(x: D128, y: D128, ctx: &Context) -> Comparison754 {
    if d128_bothFinite(x, y) {
        return cmp754FinFin(x, y);
    }
    if d128_isNaN(x) || d128_isNaN(y) {
        if d128_isSignaling(x) || d128_isSignaling(y) {
            let _ = ctxSignalInvalidOperation_ctxnull(
                Some(ctx),
                InvalidCause::SNAN_OPERAND,
                D128_QNAN0,
            );
        }
        return Comparison754::UNORDERED;
    }
    cmp754NotFinite(x, y)
}

fn cmp754Signaling_ctx(x: D128, y: D128, ctx: &Context) -> Comparison754 {
    if d128_bothFinite(x, y) {
        return cmp754FinFin(x, y);
    }
    if d128_isNaN(x) || d128_isNaN(y) {
        let cause = if d128_isSignaling(x) || d128_isSignaling(y) {
            InvalidCause::SNAN_OPERAND
        } else {
            InvalidCause::NAN_OPERAND
        };
        let _ = ctxSignalInvalidOperation_ctxnull(Some(ctx), cause, D128_QNAN0);
        return Comparison754::UNORDERED;
    }
    cmp754NotFinite(x, y)
}

pub(crate) fn d128_cmp754Quiet_ctx(x: D128, y: D128, ctx: &Context) -> i64 {
    cmp754Quiet_ctx(x, y, ctx).rawValue()
}
pub(crate) fn d128_cmp754Signaling_ctx(x: D128, y: D128, ctx: &Context) -> i64 {
    cmp754Signaling_ctx(x, y, ctx).rawValue()
}

// MARK: - Quiet/Signaling Boolean predicates (ctx)

pub(crate) fn d128_isEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) == Comparison754::EQ
}

// Remaining 22+22 predicate fill-in (the Intel corpus exercises the full set).

pub(crate) fn d128_isNotEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) != Comparison754::EQ
}
pub(crate) fn d128_isLess_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) == Comparison754::LT
}
pub(crate) fn d128_isLessEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Quiet_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::EQ
}
pub(crate) fn d128_isGreater_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) == Comparison754::GT
}
pub(crate) fn d128_isGreaterEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Quiet_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::EQ
}
pub(crate) fn d128_isUnordered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) == Comparison754::UNORDERED
}

pub(crate) fn d128_isOrdered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) != Comparison754::UNORDERED
}
pub(crate) fn d128_isNotGreater_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) != Comparison754::GT
}
pub(crate) fn d128_isNotLess_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Quiet_ctx(x, y, ctx) != Comparison754::LT
}
pub(crate) fn d128_isGreaterUnordered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Quiet_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
pub(crate) fn d128_isLessUnordered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Quiet_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}

pub(crate) fn d128_isEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) == Comparison754::EQ
}

pub(crate) fn d128_isNotEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) != Comparison754::EQ
}

pub(crate) fn d128_isLessSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) == Comparison754::LT
}
pub(crate) fn d128_isLessEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Signaling_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::EQ
}

pub(crate) fn d128_isGreaterSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) == Comparison754::GT
}
pub(crate) fn d128_isGreaterEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Signaling_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::EQ
}

pub(crate) fn d128_isUnorderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) == Comparison754::UNORDERED
}

pub(crate) fn d128_isOrderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) != Comparison754::UNORDERED
}

pub(crate) fn d128_isNotGreaterSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) != Comparison754::GT
}

pub(crate) fn d128_isNotLessSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    cmp754Signaling_ctx(x, y, ctx) != Comparison754::LT
}
pub(crate) fn d128_isGreaterUnorderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Signaling_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
pub(crate) fn d128_isLessUnorderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = cmp754Signaling_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}
