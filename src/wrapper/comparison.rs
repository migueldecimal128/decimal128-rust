// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! The three-way comparison result (`WrapperLayer.md §2.2`, §4.10).

use crate::core_::{CMP754_EQ, CMP754_GT, CMP754_LT};

/// The outcome of an IEEE 754 comparison of two `Decimal128` values.
///
/// `Unordered` arises only from the quiet/signaling numeric comparisons when an operand is NaN; the
/// total-order comparisons never produce it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecimalComparison {
    /// The receiver is less than the operand.
    Ascending,
    /// The two compare equal (numerically, or -- for total order -- identically).
    Equal,
    /// The receiver is greater than the operand.
    Descending,
    /// At least one operand is NaN, so the two are not numerically ordered.
    Unordered,
}

impl DecimalComparison {
    pub(crate) fn from_code(code: i64) -> DecimalComparison {
        if code == CMP754_LT {
            DecimalComparison::Ascending
        } else if code == CMP754_EQ {
            DecimalComparison::Equal
        } else if code == CMP754_GT {
            DecimalComparison::Descending
        } else {
            DecimalComparison::Unordered
        }
    }
}
