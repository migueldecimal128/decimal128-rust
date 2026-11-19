//! Three-way comparison, total ordering, and the derived boolean predicates
//! (`WrapperLayer.md §4.10`). The three-way `compare_partial`/`compare_partial_signaling`
//! is the comparison core; the wider IEEE predicate family reduces to it (the
//! conformance harness derives the full family from these).

use super::{Decimal128, DecimalComparison, DecimalContext};
use crate::core_::{
    d128_comparePartial, d128_comparePartial_ctx, d128_comparePartialSignaling_ctx,
    d128_compareTotal, d128_compareTotalMag, d128_isEqual, d128_isEqualSignaling_ctx,
    d128_isGreater, d128_isGreaterEqual, d128_isGreaterEqualSignaling_ctx,
    d128_isGreaterSignaling_ctx, d128_isGreaterUnordered, d128_isGreaterUnorderedSignaling_ctx,
    d128_isLess, d128_isLessEqual, d128_isLessEqualSignaling_ctx, d128_isLessSignaling_ctx,
    d128_isLessUnordered, d128_isLessUnorderedSignaling_ctx, d128_isNotEqual,
    d128_isNotEqualSignaling_ctx, d128_isNotGreater, d128_isNotGreaterSignaling_ctx,
    d128_isNotLess, d128_isNotLessSignaling_ctx, d128_isOrdered, d128_isOrderedSignaling_ctx,
    d128_isTotallyOrdered, d128_isTotallyOrderedMag, d128_isUnordered,
    d128_isUnorderedSignaling_ctx,
};

/// A total-order signum (−1/0/+1) → comparison (never `Unordered`).
fn signum_to_comparison(signum: i64) -> DecimalComparison {
    if signum < 0 {
        DecimalComparison::Ascending
    } else if signum == 0 {
        DecimalComparison::Equal
    } else {
        DecimalComparison::Descending
    }
}

impl Decimal128 {
    /// The quiet IEEE 754 partial comparison of `self` to `other`. NaN operands yield `Unordered`;
    /// a signaling-NaN operand additionally raises `INVALID_OPERATION` -- use
    /// `DecimalContext::compare_partial` to capture that flag.
    pub fn compare_partial(self, other: Decimal128) -> DecimalComparison {
        DecimalComparison::from_code(d128_comparePartial(self.core(), other.core()))
    }

    /// The IEEE 754 total-ordering comparison: a reflexive ordering over *all* values -- NaNs,
    /// signed zeros, and distinct cohorts included -- so it never returns `Unordered`.
    pub fn total_cmp(self, other: Decimal128) -> DecimalComparison {
        signum_to_comparison(d128_compareTotal(self.core(), other.core()))
    }
    /// Total ordering of magnitudes (signs ignored). Never `Unordered`.
    pub fn total_magnitude_ordering(self, other: Decimal128) -> DecimalComparison {
        signum_to_comparison(d128_compareTotalMag(self.core(), other.core()))
    }
    /// The IEEE 754 total-ordering predicate: a single, reflexive ordering over *all* values
    /// including NaNs, signed zeros, and cohort members. Unlike `<`, this never returns
    /// "unordered".
    pub fn is_totally_ordered_below_or_equal_to(self, other: Decimal128) -> bool {
        d128_isTotallyOrdered(self.core(), other.core())
    }
    /// The magnitude form of `is_totally_ordered_below_or_equal_to` (signs ignored).
    pub fn is_totally_ordered_by_magnitude_below_or_equal_to(self, other: Decimal128) -> bool {
        d128_isTotallyOrderedMag(self.core(), other.core())
    }

    // Quiet boolean predicates (the named IEEE forms; the remaining
    // unordered-composite forms reduce to `compare_partial`).

    /// `true` if `self == other` under IEEE rules (`+0 == -0`, NaN compares unequal).
    pub fn is_equal(self, other: Decimal128) -> bool {
        d128_isEqual(self.core(), other.core())
    }
    /// `true` if `self != other` under IEEE rules (`true` if either operand is NaN).
    pub fn is_not_equal(self, other: Decimal128) -> bool {
        d128_isNotEqual(self.core(), other.core())
    }
    /// `true` if `self < other` under IEEE rules (false if either is NaN).
    pub fn is_less(self, other: Decimal128) -> bool {
        d128_isLess(self.core(), other.core())
    }
    /// `true` if `self <= other` under IEEE rules (false if either is NaN).
    pub fn is_less_than_or_equal_to(self, other: Decimal128) -> bool {
        d128_isLessEqual(self.core(), other.core())
    }
    /// `true` if `self > other` under IEEE rules (false if either is NaN).
    pub fn is_greater(self, other: Decimal128) -> bool {
        d128_isGreater(self.core(), other.core())
    }
    /// `true` if `self >= other` under IEEE rules (false if either is NaN).
    pub fn is_greater_than_or_equal_to(self, other: Decimal128) -> bool {
        d128_isGreaterEqual(self.core(), other.core())
    }
    /// `true` if either operand is NaN (so the two are not ordered).
    pub fn is_unordered(self, other: Decimal128) -> bool {
        d128_isUnordered(self.core(), other.core())
    }
    /// `true` if `NOT(self > other)`: `self <= other` or the two are unordered.
    pub fn is_not_greater(self, other: Decimal128) -> bool {
        d128_isNotGreater(self.core(), other.core())
    }
    /// `true` if `NOT(self < other)`: `self >= other` or the two are unordered.
    pub fn is_not_less(self, other: Decimal128) -> bool {
        d128_isNotLess(self.core(), other.core())
    }
    /// `true` if neither operand is NaN (the two are ordered).
    pub fn is_ordered(self, other: Decimal128) -> bool {
        d128_isOrdered(self.core(), other.core())
    }
    /// `true` if `self > other` or the two are unordered.
    pub fn is_greater_unordered(self, other: Decimal128) -> bool {
        d128_isGreaterUnordered(self.core(), other.core())
    }
    /// `true` if `self < other` or the two are unordered.
    pub fn is_less_unordered(self, other: Decimal128) -> bool {
        d128_isLessUnordered(self.core(), other.core())
    }
}

// MARK: - Context-receiver comparison (flag-tracking, §11).
//
// The flag-raising three-way comparisons move onto `DecimalContext` as receiver
// methods: the context is the receiver, operands are parameters, and any raised
// flag (`invalidOperation` on a signaling-NaN operand, or any NaN for the
// signaling form) accumulates into `self`. The bare quiet `compare_partial` stays on
// `Decimal128`.

impl DecimalContext {
    /// The quiet IEEE 754 comparison of `a` to `b`, recording any raised flag
    /// (`invalidOperation` on a signaling-NaN operand) into this context. NaN
    /// operands yield `Unordered`.
    pub fn compare_partial(&self, a: Decimal128, b: Decimal128) -> DecimalComparison {
        DecimalComparison::from_code(d128_comparePartial_ctx(a.core(), b.core(), self.core()))
    }

    /// The signaling IEEE 754 comparison of `a` to `b`: *any* NaN operand (quiet
    /// or signaling) raises `invalidOperation` into this context. Returns
    /// `Unordered` for NaN.
    pub fn compare_partial_signaling(&self, a: Decimal128, b: Decimal128) -> DecimalComparison {
        DecimalComparison::from_code(d128_comparePartialSignaling_ctx(
            a.core(),
            b.core(),
            self.core(),
        ))
    }

    /// `true` if `a == b`; any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_equal_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isEqualSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if `a != b`; any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_not_equal_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isNotEqualSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if `a < b`; any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_less_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isLessSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if `a <= b`; any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_less_than_or_equal_to_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isLessEqualSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if `a > b`; any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_greater_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isGreaterSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if `a >= b`; any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_greater_than_or_equal_to_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isGreaterEqualSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if either operand is NaN; any NaN operand raises `INVALID_OPERATION` into this
    /// context.
    pub fn is_unordered_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isUnorderedSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if NOT(`a > b`); any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_not_greater_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isNotGreaterSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if NOT(`a < b`); any NaN operand raises `INVALID_OPERATION` into this context.
    pub fn is_not_less_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isNotLessSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if neither operand is NaN; any NaN operand raises `INVALID_OPERATION` into this
    /// context.
    pub fn is_ordered_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isOrderedSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if `a > b` or unordered; any NaN operand raises `INVALID_OPERATION` into this
    /// context.
    pub fn is_greater_unordered_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isGreaterUnorderedSignaling_ctx(a.core(), b.core(), self.core())
    }
    /// `true` if `a < b` or unordered; any NaN operand raises `INVALID_OPERATION` into this
    /// context.
    pub fn is_less_unordered_signaling(&self, a: Decimal128, b: Decimal128) -> bool {
        d128_isLessUnorderedSignaling_ctx(a.core(), b.core(), self.core())
    }
}
