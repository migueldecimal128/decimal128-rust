//! The raised-exception set (`WrapperLayer.md §2.2`, §4.6). An immutable bitset
//! over the engine's `Exception754` bit positions (0–4), so `from_raw` is a
//! zero-translation crossing.

/// The IEEE 754 exception flags an operation may raise, as an immutable set.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct DecimalFlags(i64);

impl DecimalFlags {
    /// No flags raised.
    pub const NONE: DecimalFlags = DecimalFlags(0);
    pub const INVALID_OPERATION: DecimalFlags = DecimalFlags(1 << 0);
    pub const DIVISION_BY_ZERO: DecimalFlags = DecimalFlags(1 << 1);
    pub const OVERFLOW: DecimalFlags = DecimalFlags(1 << 2);
    pub const UNDERFLOW: DecimalFlags = DecimalFlags(1 << 3);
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

    #[inline]
    pub(crate) fn from_raw(raw: i64) -> DecimalFlags {
        DecimalFlags(raw)
    }
}
