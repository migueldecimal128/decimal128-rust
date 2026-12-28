// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! The raised-exception set (`WrapperLayer.md §2.2`, §4.6). An immutable bitset
//! over the engine's `Exception754` bit positions (0–4), so `from_raw_value` is a
//! zero-translation crossing.

/// The set of IEEE 754-2019 exceptions raised by an operation.
///
/// A value-type snapshot read from a `DecimalContext`. The bit positions are identical to the
/// core's `Exception754` ordering, so a snapshot crosses the wrapper/core boundary as a single
/// integer with no translation (CrossPlatformArchitecture.md Section 6.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct DecimalFlags(i64);

impl DecimalFlags {
    /// The raw bitset, with the same bit positions as the core's `Exception754`.
    #[inline]
    pub const fn raw_value(self) -> i64 {
        self.0
    }

    /// Creates a flag set from its raw bitset.
    #[inline]
    pub const fn from_raw_value(raw: i64) -> DecimalFlags {
        DecimalFlags(raw)
    }

    /// No flags raised.
    pub const NONE: DecimalFlags = DecimalFlags(0);
    /// An operand or operation was mathematically undefined (e.g. `0/0`, `inf - inf`, a signaling
    /// NaN operand).
    pub const INVALID_OPERATION: DecimalFlags = DecimalFlags(1 << 0);
    /// A finite nonzero value was divided by zero.
    pub const DIVISION_BY_ZERO: DecimalFlags = DecimalFlags(1 << 1);
    /// The result's magnitude exceeded the largest representable finite value.
    pub const OVERFLOW: DecimalFlags = DecimalFlags(1 << 2);
    /// The result was tiny and lost precision to subnormal representation.
    pub const UNDERFLOW: DecimalFlags = DecimalFlags(1 << 3);
    /// The result had to be rounded; it is not exactly the true value.
    pub const INEXACT: DecimalFlags = DecimalFlags(1 << 4);

    /// True iff every flag in `other` is present in `self`.
    #[inline]
    pub fn contains(self, other: DecimalFlags) -> bool {
        (self.0 & other.0) == other.0
    }

    /// The flags present in either set.
    #[inline]
    pub fn union(self, other: DecimalFlags) -> DecimalFlags {
        DecimalFlags(self.0 | other.0)
    }

    /// The flags present in both sets.
    #[inline]
    pub fn intersection(self, other: DecimalFlags) -> DecimalFlags {
        DecimalFlags(self.0 & other.0)
    }

    /// `self` with every flag in `other` removed.
    #[inline]
    pub fn subtracting(self, other: DecimalFlags) -> DecimalFlags {
        DecimalFlags(self.0 & !other.0)
    }

    /// True iff no flags are raised.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}
