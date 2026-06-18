//! The format-style enum for rendering (`WrapperLayer.md §2.2`, §4.6).

/// Output style for `Decimal128::string` / `Display`. Discriminants mirror the
/// engine's `FORMAT_*` codes (0–3).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i64)]
pub enum DecimalStyle {
    /// GDAS to-scientific-string (the `Display` default).
    #[default]
    Automatic = 0,
    /// Always one digit before the point, explicit exponent.
    Exponential = 1,
    /// Exponent a multiple of three.
    Engineering = 2,
    /// Coefficient followed by its quantum exponent.
    CoefficientExponent = 3,
}

impl DecimalStyle {
    #[inline]
    pub(crate) fn code(self) -> i64 {
        self as i64
    }
}
