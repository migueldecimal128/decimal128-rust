//! The three-way comparison result (`WrapperLayer.md §2.2`, §4.10).

use crate::core_::{CMP754_EQ, CMP754_GT, CMP754_LT};

/// The outcome of a three-way compare. `Unordered` arises when either operand
/// is NaN (the quiet/signaling distinction is in which compare you call).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecimalComparison {
    /// left < right.
    Ascending,
    /// left == right (with `+0 == -0`).
    Equal,
    /// left > right.
    Descending,
    /// At least one operand is NaN.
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
