// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;

/// Result aggregate for trailing-zero-digit stripping (D18): the stripped
/// 128-bit magnitude paired with the number of zero digits removed.
///
/// Stored as dword limbs (PrimitiveLayer.md D23): the field list -- names,
/// types, declaration order (role-major, ascending; non-limb scalars
/// last) -- is the uniform cross-platform surface; constructors and typed
/// accessors are platform-local spellings.
///
/// Cross-platform shape (CrossPlatformArchitecture.md Section 5): Swift and C
/// return this struct by value; Java and Kotlin value-return under
/// verified escape analysis, with measured fallback to fill-in.
#[derive(Clone, Copy)]
pub(crate) struct Stripped128StripCount {
    pub(crate) strippedDw0: i64,
    pub(crate) strippedDw1: i64,
    pub(crate) stripCount: i64,
}

impl Stripped128StripCount {
    #[inline(always)]
    pub(crate) fn new(
        strippedDw0: i64,
        strippedDw1: i64,
        stripCount: i64,
    ) -> Stripped128StripCount {
        Stripped128StripCount {
            strippedDw0,
            strippedDw1,
            stripCount,
        }
    }

    #[inline(always)]
    pub(crate) fn from_stripped(stripped128: U128, stripCount: i64) -> Stripped128StripCount {
        Stripped128StripCount {
            strippedDw0: stripped128.dw0(),
            strippedDw1: stripped128.dw1(),
            stripCount,
        }
    }

    #[inline(always)]
    pub(crate) fn stripped128(self) -> U128 {
        fromLoHi_128_64x64(self.strippedDw0, self.strippedDw1)
    }
}
