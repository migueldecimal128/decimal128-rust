// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! IEEE interchange encodings (`WrapperLayer.md §4.7`). Exposed as native 128-bit
//! patterns — the `f64::to_bits` analog scaled to 128 bits. Re-encoding is
//! lossless (cohort/payload preserving): it never rounds or signals. Rust has a
//! native `u128`, so this is a direct pass-through (no hi/lo split, unlike the
//! JVM ports); the engine's `U128` newtype surfaces only inside these bodies.

use super::Decimal128;
use crate::core_::{
    d128_from_bid64, d128_from_bid128, d128_from_dpd64, d128_from_dpd128, d128_to_bid128,
    d128_to_dpd128,
};
use crate::primitive::U128;

impl Decimal128 {
    /// Decodes a value from its BID128 interchange encoding (128-bit IEEE 754).
    pub fn from_bid128(bits: u128) -> Decimal128 {
        Decimal128::from_core(d128_from_bid128(U128(bits)))
    }
    /// Decodes a value from its BID64 interchange encoding (64-bit IEEE 754 decimal64). Every
    /// decimal64 value is a subset of decimal128, so this widening decode is exact -- never
    /// rounding or signaling.
    pub fn from_bid64(bits: u64) -> Decimal128 {
        Decimal128::from_core(d128_from_bid64(bits as i64))
    }
    /// This value's BID128 interchange encoding (128-bit IEEE 754).
    pub fn to_bid128(self) -> u128 {
        d128_to_bid128(self.core()).0
    }
    /// Decodes a value from its DPD128 interchange encoding (128-bit IEEE 754).
    pub fn from_dpd128(bits: u128) -> Decimal128 {
        Decimal128::from_core(d128_from_dpd128(U128(bits)))
    }
    /// Decodes a value from its DPD64 interchange encoding (64-bit IEEE 754 decimal64). Every
    /// decimal64 value is a subset of decimal128, so this widening decode is exact -- never
    /// rounding or signaling.
    pub fn from_dpd64(bits: u64) -> Decimal128 {
        Decimal128::from_core(d128_from_dpd64(bits as i64))
    }
    /// This value's DPD128 interchange encoding (128-bit IEEE 754).
    pub fn to_dpd128(self) -> u128 {
        d128_to_dpd128(self.core()).0
    }
}
