// IEEE 754-2019 Section 5.6.1 comparison: the quiet and signaling tri-state cores over
// Comparison754, the Int boundary shims (`d128_comparePartial`,
// `d128_comparePartialSignaling`), the FNZ magnitude compare `cmpMagFnzFnz` (shared
// with the other operations) with its binary-exponent bracket pre-check, and the
// Boolean comparison predicates, each in a quiet and a `_ctx` form. NaN operands yield
// UNORDERED; the quiet cores signal invalid only on sNaN, the signaling cores on any
// NaN.

use super::*;
use crate::primitive::*;

// MARK: - Tri-state cores

/// IEEE 754 quiet compare core. NaN operands yield `.unordered`.
/// Signaling NaNs do not signal under `Quiet` (flags discarded).
fn comparePartialQuiet754(x: D128, y: D128) -> Comparison754 {
    if bothFinite(x, y) {
        return compareFinFin(x, y);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return Comparison754::UNORDERED;
    }
    compareNonFinite(x, y)
}

/// IEEE 754 signaling compare core. Same as `comparePartialQuiet754` but signals
/// invalid on any NaN (quiet or signaling). Under `Quiet`, signaling is a no-op.
fn comparePartialSignaling754(x: D128, y: D128) -> Comparison754 {
    if bothFinite(x, y) {
        return compareFinFin(x, y);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        signalInvalidCompare_quiet();
        return Comparison754::UNORDERED;
    }
    compareNonFinite(x, y)
}

// MARK: - Int boundary

/// IEEE 754 quiet compare. Returns a `CMP754_*` code; NaN operands yield
/// `CMP754_UNORDERED`.
pub(crate) fn d128_comparePartial(x: D128, y: D128) -> i64 {
    comparePartialQuiet754(x, y).rawValue()
}

/// IEEE 754 signaling compare. As `d128_comparePartial`, but signals invalid on any
/// NaN. Returns a `CMP754_*` code.
pub(crate) fn d128_comparePartialSignaling(x: D128, y: D128) -> i64 {
    comparePartialSignaling754(x, y).rawValue()
}

// MARK: - Magnitude compare (FNZ vs FNZ)

/// Magnitude compare of two finite-nonzero values: -1 / 0 / +1. Shared with the
/// add and subtract cores.
pub(crate) fn cmpMagFnzFnz(x: D128, y: D128) -> i64 {
    verify!("", d128_isFNZ(x) && d128_isFNZ(y));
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
    let cmp_bexp = compareBExpMagnitudeFnzFnz(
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

pub(crate) fn compareBExpMagnitudeFnzFnz(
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

pub(crate) fn d128_isEqual(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) == Comparison754::EQ
}
pub(crate) fn d128_isNotEqual(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) != Comparison754::EQ
}
pub(crate) fn d128_isLess(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) == Comparison754::LT
}
pub(crate) fn d128_isLessEqual(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754(x, y);
    r == Comparison754::LT || r == Comparison754::EQ
}
pub(crate) fn d128_isGreater(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) == Comparison754::GT
}
pub(crate) fn d128_isGreaterEqual(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754(x, y);
    r == Comparison754::GT || r == Comparison754::EQ
}
pub(crate) fn d128_isUnordered(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) == Comparison754::UNORDERED
}
pub(crate) fn d128_isOrdered(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) != Comparison754::UNORDERED
}
/// `not(x > y)` -- true when `x <= y` or unordered. Distinct from
/// `isLessEqual` because NaN cases differ: this returns true on
/// unordered, the other false.
pub(crate) fn d128_isNotGreater(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) != Comparison754::GT
}
/// `not(x < y)` -- true when `x >= y` or unordered.
pub(crate) fn d128_isNotLess(x: D128, y: D128) -> bool {
    comparePartialQuiet754(x, y) != Comparison754::LT
}
/// True when `x > y` or unordered.
pub(crate) fn d128_isGreaterUnordered(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754(x, y);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
/// True when `x < y` or unordered.
pub(crate) fn d128_isLessUnordered(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754(x, y);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}

// MARK: - Signaling Boolean predicates (11) — same values under the quiet path

pub(crate) fn d128_isEqualSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) == Comparison754::EQ
}

pub(crate) fn d128_isNotEqualSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) != Comparison754::EQ
}
pub(crate) fn d128_isLessSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) == Comparison754::LT
}
pub(crate) fn d128_isLessEqualSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754(x, y);
    r == Comparison754::LT || r == Comparison754::EQ
}
pub(crate) fn d128_isGreaterSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) == Comparison754::GT
}
pub(crate) fn d128_isGreaterEqualSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754(x, y);
    r == Comparison754::GT || r == Comparison754::EQ
}

pub(crate) fn d128_isUnorderedSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) == Comparison754::UNORDERED
}

pub(crate) fn d128_isOrderedSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) != Comparison754::UNORDERED
}
pub(crate) fn d128_isNotGreaterSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) != Comparison754::GT
}
pub(crate) fn d128_isNotLessSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754(x, y) != Comparison754::LT
}
pub(crate) fn d128_isGreaterUnorderedSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754(x, y);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
pub(crate) fn d128_isLessUnorderedSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754(x, y);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}

fn compareFinFin(x: D128, y: D128) -> Comparison754 {
    verify!("", bothFinite(x, y));
    if d128_isZER(x) {
        if d128_isZER(y) {
            return Comparison754::EQ;
        }
        return if d128_signFlag(y) {
            Comparison754::GT
        } else {
            Comparison754::LT
        };
    }
    if d128_isZER(y) {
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

fn compareNonFinite(x: D128, y: D128) -> Comparison754 {
    verify!("", !d128_isNAN(x) && !d128_isNAN(y));
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isINF(x) && d128_isINF(y) {
        if d128_signFlag(x) == d128_signFlag(y) {
            return Comparison754::EQ;
        }
        return if d128_signFlag(x) {
            Comparison754::LT
        } else {
            Comparison754::GT
        };
    }
    if d128_isINF(x) {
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

fn comparePartialQuiet754_ctx(x: D128, y: D128, ctx: &Context) -> Comparison754 {
    if bothFinite(x, y) {
        return compareFinFin(x, y);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        if d128_isSNAN(x) || d128_isSNAN(y) {
            let _ = ctxSignalInvalidOperation_ctxnull(
                Some(ctx),
                InvalidCause::SNAN_OPERAND,
                D128_QNAN0,
            );
        }
        return Comparison754::UNORDERED;
    }
    compareNonFinite(x, y)
}

fn comparePartialSignaling754_ctx(x: D128, y: D128, ctx: &Context) -> Comparison754 {
    if bothFinite(x, y) {
        return compareFinFin(x, y);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        let cause = if d128_isSNAN(x) || d128_isSNAN(y) {
            InvalidCause::SNAN_OPERAND
        } else {
            InvalidCause::NAN_OPERAND
        };
        let _ = ctxSignalInvalidOperation_ctxnull(Some(ctx), cause, D128_QNAN0);
        return Comparison754::UNORDERED;
    }
    compareNonFinite(x, y)
}

pub(crate) fn d128_comparePartial_ctx(x: D128, y: D128, ctx: &Context) -> i64 {
    comparePartialQuiet754_ctx(x, y, ctx).rawValue()
}
pub(crate) fn d128_comparePartialSignaling_ctx(x: D128, y: D128, ctx: &Context) -> i64 {
    comparePartialSignaling754_ctx(x, y, ctx).rawValue()
}

// MARK: - Quiet/Signaling Boolean predicates (ctx)

pub(crate) fn d128_isEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) == Comparison754::EQ
}

// Remaining 22+22 predicate fill-in (the Intel corpus exercises the full set).

pub(crate) fn d128_isNotEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) != Comparison754::EQ
}
pub(crate) fn d128_isLess_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) == Comparison754::LT
}
pub(crate) fn d128_isLessEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialQuiet754_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::EQ
}
pub(crate) fn d128_isGreater_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) == Comparison754::GT
}
pub(crate) fn d128_isGreaterEqual_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialQuiet754_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::EQ
}
pub(crate) fn d128_isUnordered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) == Comparison754::UNORDERED
}

pub(crate) fn d128_isOrdered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) != Comparison754::UNORDERED
}
pub(crate) fn d128_isNotGreater_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) != Comparison754::GT
}
pub(crate) fn d128_isNotLess_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialQuiet754_ctx(x, y, ctx) != Comparison754::LT
}
pub(crate) fn d128_isGreaterUnordered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialQuiet754_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
pub(crate) fn d128_isLessUnordered_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialQuiet754_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}

pub(crate) fn d128_isEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) == Comparison754::EQ
}

pub(crate) fn d128_isNotEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) != Comparison754::EQ
}

pub(crate) fn d128_isLessSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) == Comparison754::LT
}
pub(crate) fn d128_isLessEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialSignaling754_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::EQ
}

pub(crate) fn d128_isGreaterSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) == Comparison754::GT
}
pub(crate) fn d128_isGreaterEqualSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialSignaling754_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::EQ
}

pub(crate) fn d128_isUnorderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) == Comparison754::UNORDERED
}

pub(crate) fn d128_isOrderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) != Comparison754::UNORDERED
}

pub(crate) fn d128_isNotGreaterSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) != Comparison754::GT
}

pub(crate) fn d128_isNotLessSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    comparePartialSignaling754_ctx(x, y, ctx) != Comparison754::LT
}
pub(crate) fn d128_isGreaterUnorderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialSignaling754_ctx(x, y, ctx);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
pub(crate) fn d128_isLessUnorderedSignaling_ctx(x: D128, y: D128, ctx: &Context) -> bool {
    let r = comparePartialSignaling754_ctx(x, y, ctx);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}
