//! The user-facing rounding-direction enum (`WrapperLayer.md §2.2`).

use crate::core_::Round;

/// IEEE 754-2019 rounding direction. The discriminants mirror the engine's
/// `Round` codes (0–4), so the crossing is a zero-translation cast.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i64)]
pub enum Rounding {
    /// Round to nearest, ties to even — the default (matches `f64`).
    #[default]
    ToNearestOrEven = 0,
    /// Round to nearest, ties away from zero.
    ToNearestOrAwayFromZero = 1,
    /// Round toward zero (truncate).
    TowardZero = 2,
    /// Round toward +∞ (ceiling).
    TowardPositive = 3,
    /// Round toward −∞ (floor).
    TowardNegative = 4,
}

impl Rounding {
    #[inline]
    pub(crate) fn to_core(self) -> Round {
        Round::from_code(self as i64)
    }

    pub(crate) fn from_core(round: Round) -> Rounding {
        match round.code {
            1 => Rounding::ToNearestOrAwayFromZero,
            2 => Rounding::TowardZero,
            3 => Rounding::TowardPositive,
            4 => Rounding::TowardNegative,
            _ => Rounding::ToNearestOrEven,
        }
    }
}
