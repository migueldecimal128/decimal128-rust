// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use super::u128::U128;

/// Division result aggregate: quotient magnitude paired with remainder.
///
/// Stored as dword limbs (PrimitiveLayer.md D23): the field list -- names,
/// types, declaration order (role-major, ascending) -- is the uniform
/// cross-platform surface; constructors and typed accessors are
/// platform-local spellings.
///
/// Cross-platform shape (CrossPlatformArchitecture.md Section 5): Swift and C
/// return this struct by value; Java and Kotlin value-return an immutable
/// instance.
#[derive(Clone, Copy)]
pub(crate) struct Quot128Rem128 {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) remDw0: i64,
    pub(crate) remDw1: i64,
}

impl Quot128Rem128 {
    #[inline(always)]
    pub(crate) fn new(quotDw0: i64, quotDw1: i64, remDw0: i64, remDw1: i64) -> Quot128Rem128 {
        Quot128Rem128 {
            quotDw0,
            quotDw1,
            remDw0,
            remDw1,
        }
    }

    #[inline(always)]
    pub(crate) fn from_quot_rem(quotient: U128, remainder: U128) -> Quot128Rem128 {
        Quot128Rem128 {
            quotDw0: quotient.dw0(),
            quotDw1: quotient.dw1(),
            remDw0: remainder.dw0(),
            remDw1: remainder.dw1(),
        }
    }
}
