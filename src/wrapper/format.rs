//! Formatting (`WrapperLayer.md §4.6`). `Display`/`Debug` render the GDAS
//! automatic (to-scientific) string; `string(style)` selects among the four
//! styles. Requires allocation, so this module is `std`-only (declared
//! `#[cfg(feature = "std")]` in the parent).

use core::fmt;

use super::{Decimal128, DecimalStyle};
use crate::core_::{FORMAT_AUTO, d128_format};

impl Decimal128 {
    /// Renders this value in the given style.
    pub fn string(self, style: DecimalStyle) -> String {
        d128_format(self.core(), style.code())
    }
}

impl fmt::Display for Decimal128 {
    /// The GDAS "to-scientific-string" rendering (plain when the adjusted exponent allows,
    /// scientific otherwise) -- the form `BigDecimal.toString` and Python's `decimal.Decimal`
    /// produce.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&d128_format(self.core(), FORMAT_AUTO))
    }
}

impl fmt::Debug for Decimal128 {
    /// The same rendering as `Display`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&d128_format(self.core(), FORMAT_AUTO))
    }
}
