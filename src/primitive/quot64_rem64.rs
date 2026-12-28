// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

/// Division result aggregate: 64-bit quotient paired with 64-bit remainder.
///
/// Stored as dword limbs (PrimitiveLayer.md D23): the field list -- names,
/// types, declaration order (role-major, ascending) -- is the uniform
/// cross-platform surface; constructors and typed accessors are
/// platform-local spellings.
///
/// Cross-platform shape (CrossPlatformArchitecture.md Section 5): Swift and C
/// return this struct by value. The JVM ports have no Quot64Rem64: they use
/// Quot128Rem64 for the 64-bit-quotient step.
#[derive(Clone, Copy)]
pub(crate) struct Quot64Rem64 {
    pub(crate) quotDw0: i64,
    pub(crate) remDw0: i64,
}

impl Quot64Rem64 {
    #[inline(always)]
    pub(crate) fn new(quotDw0: i64, remDw0: i64) -> Quot64Rem64 {
        Quot64Rem64 { quotDw0, remDw0 }
    }
}
