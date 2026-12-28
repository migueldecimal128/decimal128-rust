// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! Formatting (`WrapperLayer.md §4.6`). `Display`/`Debug` render the GDAS
//! automatic (to-scientific) string; `string(style)` selects among the four
//! styles; `format_into(style, buf)` writes the same text into a caller buffer
//! without allocating. Requires allocation for `string`, so this module is
//! `std`-only (declared `#[cfg(feature = "std")]` in the parent).

use core::fmt;

use super::{Decimal128, DecimalStyle};
use crate::core_::{FORMAT_AUTO, d128_format, d128_formatInto};

/// Room the core render needs; every rendering is shorter.
const FORMAT_SCRATCH_LEN: usize = 64;

impl Decimal128 {
    /// Renders this value in the given style.
    pub fn string(self, style: DecimalStyle) -> String {
        d128_format(self.core(), style.code())
    }

    /// Writes this value's text in the given style into `buf` as ASCII bytes, without
    /// allocating, and returns the number of bytes written; `None` if the text does not
    /// fit (then `buf` is left unchanged). The text is the same as [`string`](Self::string).
    ///
    /// When `buf` has at least 64 bytes the text is rendered in place, and bytes of `buf`
    /// past the returned length may be overwritten; a shorter `buf` receives exactly the
    /// text bytes.
    ///
    /// ```
    /// use decimal128::{Decimal128, DecimalStyle};
    /// let x = Decimal128::parse("-12.50").unwrap();
    /// let mut buf = [0u8; 8];
    /// let n = x.format_into(DecimalStyle::Automatic, &mut buf).unwrap();
    /// assert_eq!(&buf[..n], b"-12.50");
    /// assert_eq!(x.format_into(DecimalStyle::Automatic, &mut buf[..5]), None);
    /// ```
    pub fn format_into(self, style: DecimalStyle, buf: &mut [u8]) -> Option<usize> {
        if let Some(out) = buf.first_chunk_mut::<FORMAT_SCRATCH_LEN>() {
            return Some(d128_formatInto(self.core(), style.code(), out) as usize);
        }
        self.format_into_short_buffer(style, buf)
    }

    // format_into for a buffer under 64 bytes: renders into a stack scratch buffer and
    // copies the text out. Out of line, so the in-place case sets up no frame for it.
    #[inline(never)]
    fn format_into_short_buffer(self, style: DecimalStyle, buf: &mut [u8]) -> Option<usize> {
        let mut scratch = [0u8; FORMAT_SCRATCH_LEN];
        let len = d128_formatInto(self.core(), style.code(), &mut scratch) as usize;
        let dst = buf.get_mut(..len)?;
        dst.copy_from_slice(&scratch[..len]);
        Some(len)
    }

    /// Writes the automatic rendering to `f` from a stack buffer (no allocation).
    fn write_automatic(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut scratch = [0u8; FORMAT_SCRATCH_LEN];
        let len = d128_formatInto(self.core(), FORMAT_AUTO, &mut scratch) as usize;
        match core::str::from_utf8(&scratch[..len]) {
            Ok(text) => f.write_str(text),
            Err(_) => Err(fmt::Error),
        }
    }
}

impl fmt::Display for Decimal128 {
    /// The GDAS "to-scientific-string" rendering (plain when the adjusted exponent allows,
    /// scientific otherwise) -- the form `BigDecimal.toString` and Python's `decimal.Decimal`
    /// produce. Renders into a stack buffer; does not allocate.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_automatic(f)
    }
}

impl fmt::Debug for Decimal128 {
    /// The same rendering as `Display`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_automatic(f)
    }
}
