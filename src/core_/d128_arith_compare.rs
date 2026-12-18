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
#[inline(always)]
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
#[inline(always)]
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

// MARK: - One-word operands

/// Whether x and y are both finite with one-word coefficients: their high words hold
/// only the exponent and the sign. An infinity or a NaN has bits set there.
#[inline(always)]
fn bothOneWord(x: D128, y: D128) -> bool {
    ((x.ubdHi64 | y.ubdHi64) & ((1i64 << 49) - 1)) == 0
}

/// `compareOneWord` (Go's ubdCmpWord) returns -1, 0 or 1 as x is below, equal to or
/// above y, for x and y that pass `bothOneWord`. The coefficient of the operand with
/// the larger exponent is scaled by 10^gap, gap capped at 19 (a larger gap with a
/// nonzero coefficient decides by itself), and compared with the other after one
/// 64-by-64-bit multiply; the result is chosen without branches.
#[inline(always)]
fn compareOneWord(x: D128, y: D128) -> i64 {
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
fn compareSameHighWord(x: D128, y: D128) -> i64 {
    let x_coefficient = x.ubdLo64 as u64;
    let y_coefficient = y.ubdLo64 as u64;
    let order = (x_coefficient > y_coefficient) as i64 - (x_coefficient < y_coefficient) as i64;
    let negative = ((x.ubdHi64 as u64 >> 49) & 1) as i64;
    (order ^ -negative) + negative
}

/// Whether x and y have equal high words that hold no coefficient bits (the test of
/// d128_add_tte's inline entry): finite, one-word, the same sign and exponent.
#[inline(always)]
fn sameHighWordOneWord(x: D128, y: D128) -> bool {
    let xh = x.ubdHi64 as u64;
    ((xh ^ y.ubdHi64 as u64) | (xh << 15)) == 0
}

/// For one-word x and y, the order when a zero or the signs decide it: a zero against
/// a zero is equal, a zero against a nonzero or a negative against a positive goes by
/// the signs. None when both are nonzero with one sign.
#[inline(always)]
fn compareOneWordBySign(x: D128, y: D128) -> Option<i64> {
    let x_coefficient = x.ubdLo64 as u64;
    let y_coefficient = y.ubdLo64 as u64;
    let x_negative = (x.ubdHi64 >> 49) & 1;
    let y_negative = (y.ubdHi64 >> 49) & 1;
    if x_coefficient != 0 && y_coefficient != 0 && x_negative == y_negative {
        return None;
    }
    // x's signed sense: -1, 0 or 1; the same for y; their difference's sign orders them.
    let x_sense = if x_coefficient == 0 {
        0
    } else {
        1 - 2 * x_negative
    };
    let y_sense = if y_coefficient == 0 {
        0
    } else {
        1 - 2 * y_negative
    };
    Some((x_sense > y_sense) as i64 - (x_sense < y_sense) as i64)
}

/// The quiet compare past the inline test: one-word operands by the branch-free path,
/// everything else by the general core. Out of line, like d128_add_slow_tte.
#[inline(never)]
fn comparePartialQuiet754Slow(x: D128, y: D128) -> Comparison754 {
    if bothOneWord(x, y) {
        if let Some(order) = compareOneWordBySign(x, y) {
            return comparisonOfOrder(order);
        }
        return comparisonOfOrder(compareOneWord(x, y));
    }
    comparePartialQuiet754(x, y)
}

/// The signaling compare past the inline test (a finite one-word pair signals
/// nothing).
#[inline(never)]
fn comparePartialSignaling754Slow(x: D128, y: D128) -> Comparison754 {
    if bothOneWord(x, y) {
        if let Some(order) = compareOneWordBySign(x, y) {
            return comparisonOfOrder(order);
        }
        return comparisonOfOrder(compareOneWord(x, y));
    }
    comparePartialSignaling754(x, y)
}

/// The quiet core for the entries without a context: inline, the same sign and exponent
/// with one-word coefficients, then any other pair of one-word coefficients
/// (compareOneWord); every other pair goes to comparePartialQuiet754Slow. Taking the
/// second one-word case inline keeps a call off it (in decimal128-c it cost POWER9
/// taxi_trips and tax_preparation time).
#[inline(always)]
fn comparePartialQuiet754WithWordPath(x: D128, y: D128) -> Comparison754 {
    if sameHighWordOneWord(x, y) {
        return comparisonOfOrder(compareSameHighWord(x, y));
    }
    if bothOneWord(x, y) {
        return comparisonOfOrder(compareOneWord(x, y));
    }
    comparePartialQuiet754Slow(x, y)
}

/// The signaling core for the entries without a context, as the quiet one.
#[inline(always)]
fn comparePartialSignaling754WithWordPath(x: D128, y: D128) -> Comparison754 {
    if sameHighWordOneWord(x, y) {
        return comparisonOfOrder(compareSameHighWord(x, y));
    }
    if bothOneWord(x, y) {
        return comparisonOfOrder(compareOneWord(x, y));
    }
    comparePartialSignaling754Slow(x, y)
}

// MARK: - Int boundary

/// IEEE 754 quiet compare. Returns a `CMP754_*` code; NaN operands yield
/// `CMP754_UNORDERED`.
#[inline(always)]
pub(crate) fn d128_comparePartial(x: D128, y: D128) -> i64 {
    comparePartialQuiet754WithWordPath(x, y).rawValue()
}

/// IEEE 754 signaling compare. As `d128_comparePartial`, but signals invalid on any
/// NaN. Returns a `CMP754_*` code.
#[inline(always)]
pub(crate) fn d128_comparePartialSignaling(x: D128, y: D128) -> i64 {
    comparePartialSignaling754WithWordPath(x, y).rawValue()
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

#[inline(always)]
pub(crate) fn d128_isEqual(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isNotEqual(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) != Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isLess(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) == Comparison754::LT
}
#[inline(always)]
pub(crate) fn d128_isLessEqual(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754WithWordPath(x, y);
    r == Comparison754::LT || r == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isGreater(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) == Comparison754::GT
}
#[inline(always)]
pub(crate) fn d128_isGreaterEqual(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754WithWordPath(x, y);
    r == Comparison754::GT || r == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isUnordered(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) == Comparison754::UNORDERED
}
#[inline(always)]
pub(crate) fn d128_isOrdered(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) != Comparison754::UNORDERED
}
/// `not(x > y)` -- true when `x <= y` or unordered. Distinct from
/// `isLessEqual` because NaN cases differ: this returns true on
/// unordered, the other false.
#[inline(always)]
pub(crate) fn d128_isNotGreater(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) != Comparison754::GT
}
/// `not(x < y)` -- true when `x >= y` or unordered.
#[inline(always)]
pub(crate) fn d128_isNotLess(x: D128, y: D128) -> bool {
    comparePartialQuiet754WithWordPath(x, y) != Comparison754::LT
}
/// True when `x > y` or unordered.
#[inline(always)]
pub(crate) fn d128_isGreaterUnordered(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754WithWordPath(x, y);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
/// True when `x < y` or unordered.
#[inline(always)]
pub(crate) fn d128_isLessUnordered(x: D128, y: D128) -> bool {
    let r = comparePartialQuiet754WithWordPath(x, y);
    r == Comparison754::LT || r == Comparison754::UNORDERED
}

// MARK: - Signaling Boolean predicates (11) — same values under the quiet path

#[inline(always)]
pub(crate) fn d128_isEqualSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) == Comparison754::EQ
}

#[inline(always)]
pub(crate) fn d128_isNotEqualSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) != Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isLessSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) == Comparison754::LT
}
#[inline(always)]
pub(crate) fn d128_isLessEqualSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754WithWordPath(x, y);
    r == Comparison754::LT || r == Comparison754::EQ
}
#[inline(always)]
pub(crate) fn d128_isGreaterSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) == Comparison754::GT
}
#[inline(always)]
pub(crate) fn d128_isGreaterEqualSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754WithWordPath(x, y);
    r == Comparison754::GT || r == Comparison754::EQ
}

#[inline(always)]
pub(crate) fn d128_isUnorderedSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) == Comparison754::UNORDERED
}

#[inline(always)]
pub(crate) fn d128_isOrderedSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) != Comparison754::UNORDERED
}
#[inline(always)]
pub(crate) fn d128_isNotGreaterSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) != Comparison754::GT
}
#[inline(always)]
pub(crate) fn d128_isNotLessSignaling(x: D128, y: D128) -> bool {
    comparePartialSignaling754WithWordPath(x, y) != Comparison754::LT
}
#[inline(always)]
pub(crate) fn d128_isGreaterUnorderedSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754WithWordPath(x, y);
    r == Comparison754::GT || r == Comparison754::UNORDERED
}
#[inline(always)]
pub(crate) fn d128_isLessUnorderedSignaling(x: D128, y: D128) -> bool {
    let r = comparePartialSignaling754WithWordPath(x, y);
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
