// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! The format-style enum for rendering (`WrapperLayer.md §2.2`, §4.6).

/// A textual-rendering style for `Decimal128::string`.
///
/// The wrapper face of the core's `FORMAT_*` codes (CrossPlatformArchitecture.md Section 6.4, where
/// the concept is named `FormatStyle`); the raw values mirror the core ordering.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i64)]
pub enum DecimalStyle {
    /// GDAS "to-scientific-string": plain decimal when the adjusted exponent allows, scientific
    /// otherwise. This is what `fmt` uses.
    #[default]
    Automatic = 0,
    /// Always exponential notation.
    Exponential = 1,
    /// GDAS "to-engineering-string": exponent constrained to a multiple of 3.
    Engineering = 2,
    /// Raw cohort form, `coefficient * 10^qExp` -- preserves exact internal state.
    CoefficientExponent = 3,
    /// The text of Intel libbid's `bid128_to_string`: the raw cohort form with a sign always
    /// (`+123E-2`, `-0E+0`), and `+Inf`, `-Inf`, `+NaN`, `-NaN`, `+SNaN`, `-SNaN` with no NaN
    /// payload.
    IntelLibbid = 4,
}

impl DecimalStyle {
    #[inline]
    pub(crate) fn code(self) -> i64 {
        self as i64
    }
}
