// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// U128 -- a pure 128-bit arithmetic magnitude (PrimitiveLayer.md Section 4.2). No
// role-specific meaning: coefficient, quotient and intermediate are roles layered on by
// usage, not subtypes. Core sees only the signed dword surface dw0/dw1, dw0 least
// significant (D23); the arithmetic vocabulary over this type lives in U128Arith.
//
// In Rust: a newtype over the native u128 (D-R2), which is permitted inside primitive
// bodies (CrossPlatformArchitecture.md Section 4.6). Rust cannot add inherent methods
// to the primitive u128, so the zero-cost newtype is the faithful equivalent of Swift's
// typealias, and it keeps the native type off the public type shape.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct U128(pub(crate) u128);

impl U128 {
    /// Low dword (bits 0..64), reinterpreted as signed (Swift `dw0`).
    #[inline(always)]
    pub(crate) fn dw0(self) -> i64 {
        self.0 as i64
    }

    /// High dword (bits 64..128), reinterpreted as signed (Swift `dw1`).
    #[inline(always)]
    pub(crate) fn dw1(self) -> i64 {
        (self.0 >> 64) as i64
    }
}
