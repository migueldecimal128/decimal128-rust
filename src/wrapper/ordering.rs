//! Three-way comparison, total ordering, and the derived boolean predicates
//! (`WrapperLayer.md §4.10`). The three-way `compared`/`compared_signaling` is
//! the comparison core; the wider IEEE predicate family reduces to it (the
//! conformance harness derives the full family from these).

use super::{Decimal128, DecimalComparison, DecimalContext};
use crate::core_::{
    compareTotalOrder, compareTotalOrderMag, d128_compare, d128_compare_ctx,
    d128_compareSignaling_ctx, d128_isEqual, d128_isLess, d128_isLessEqual, d128_isTotallyOrdered,
    d128_isTotallyOrderedMag, d128_isUnordered,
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
    /// Quiet three-way compare (a signaling NaN signals to a process sink).
    pub fn compared(self, other: Decimal128) -> DecimalComparison {
        DecimalComparison::from_code(d128_compare(self.core(), other.core()))
    }
    /// Quiet three-way compare, accumulating flags into `context`.
    pub fn compared_context(
        self,
        other: Decimal128,
        context: &DecimalContext,
    ) -> DecimalComparison {
        DecimalComparison::from_code(d128_compare_ctx(self.core(), other.core(), context.core()))
    }
    /// Signaling three-way compare (any NaN signals into `context`).
    pub fn compared_signaling_context(
        self,
        other: Decimal128,
        context: &DecimalContext,
    ) -> DecimalComparison {
        DecimalComparison::from_code(d128_compareSignaling_ctx(
            self.core(),
            other.core(),
            context.core(),
        ))
    }

    /// IEEE §5.10 total ordering (never `Unordered`).
    pub fn total_ordering(self, other: Decimal128) -> DecimalComparison {
        signum_to_comparison(compareTotalOrder(self.core(), other.core()))
    }
    /// Total ordering by magnitude.
    pub fn total_magnitude_ordering(self, other: Decimal128) -> DecimalComparison {
        signum_to_comparison(compareTotalOrderMag(self.core(), other.core()))
    }
    pub fn is_totally_ordered_below_or_equal_to(self, other: Decimal128) -> bool {
        d128_isTotallyOrdered(self.core(), other.core())
    }
    pub fn is_totally_ordered_by_magnitude_below_or_equal_to(self, other: Decimal128) -> bool {
        d128_isTotallyOrderedMag(self.core(), other.core())
    }

    // Quiet boolean predicates (the minimal set; the rest reduce to `compared`).
    pub fn is_equal(self, other: Decimal128) -> bool {
        d128_isEqual(self.core(), other.core())
    }
    pub fn is_less(self, other: Decimal128) -> bool {
        d128_isLess(self.core(), other.core())
    }
    pub fn is_less_than_or_equal_to(self, other: Decimal128) -> bool {
        d128_isLessEqual(self.core(), other.core())
    }
    pub fn is_unordered(self, other: Decimal128) -> bool {
        d128_isUnordered(self.core(), other.core())
    }
}
