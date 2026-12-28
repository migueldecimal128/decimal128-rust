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
/// return this struct by value; Java and Kotlin fill a caller-supplied mutable
/// instance (fill-in, PrimitiveLayer.md Section 6.4).
#[derive(Clone, Copy)]
pub(crate) struct Quot128Rem64 {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) remDw0: i64,
}

impl Quot128Rem64 {
    #[inline(always)]
    pub(crate) fn new(quotDw0: i64, quotDw1: i64, remDw0: i64) -> Quot128Rem64 {
        Quot128Rem64 {
            quotDw0,
            quotDw1,
            remDw0,
        }
    }

    #[inline(always)]
    pub(crate) fn from_quot_rem(quotient: U128, remainder: u64) -> Quot128Rem64 {
        Quot128Rem64 {
            quotDw0: quotient.dw0(),
            quotDw1: quotient.dw1(),
            remDw0: remainder as i64,
        }
    }
}
