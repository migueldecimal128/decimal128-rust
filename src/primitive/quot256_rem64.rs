// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use super::u256::U256;

/// Result aggregate for the 256-bit division kernels: a 256-bit quotient
/// magnitude paired with a 64-bit remainder.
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
pub(crate) struct Quot256Rem64 {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) quotDw2: i64,
    pub(crate) quotDw3: i64,
    pub(crate) remDw0: i64,
}

impl Quot256Rem64 {
    #[inline(always)]
    pub(crate) fn new(
        quotDw0: i64,
        quotDw1: i64,
        quotDw2: i64,
        quotDw3: i64,
        remDw0: i64,
    ) -> Quot256Rem64 {
        Quot256Rem64 {
            quotDw0,
            quotDw1,
            quotDw2,
            quotDw3,
            remDw0,
        }
    }

    #[inline(always)]
    pub(crate) fn from_quot_rem(quotient: U256, remainder: u64) -> Quot256Rem64 {
        Quot256Rem64 {
            quotDw0: quotient.dw0,
            quotDw1: quotient.dw1,
            quotDw2: quotient.dw2,
            quotDw3: quotient.dw3,
            remDw0: remainder as i64,
        }
    }
}
