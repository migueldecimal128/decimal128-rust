//! IEEE interchange encodings (`WrapperLayer.md §4.7`). Exposed as native 128-bit
//! patterns — the `f64::to_bits` analog scaled to 128 bits. Re-encoding is
//! lossless (cohort/payload preserving): it never rounds or signals. Rust has a
//! native `u128`, so this is a direct pass-through (no hi/lo split, unlike the
//! JVM ports); the engine's `U128` newtype surfaces only inside these bodies.

use super::Decimal128;
use crate::core_::{d128_from_bid128, d128_from_dpd128, d128_to_bid128, d128_to_dpd128};
use crate::primitive::U128;

impl Decimal128 {
    /// Decode from a Binary-Integer-Decimal (BID) 128-bit pattern.
    pub fn from_bid_bits(bits: u128) -> Decimal128 {
        Decimal128::from_core(d128_from_bid128(U128(bits)))
    }
    /// The value's BID 128-bit pattern.
    pub fn bid_bits(self) -> u128 {
        d128_to_bid128(self.core()).0
    }
    /// Decode from a Densely-Packed-Decimal (DPD) 128-bit pattern.
    pub fn from_dpd_bits(bits: u128) -> Decimal128 {
        Decimal128::from_core(d128_from_dpd128(U128(bits)))
    }
    /// The value's DPD 128-bit pattern.
    pub fn dpd_bits(self) -> u128 {
        d128_to_dpd128(self.core()).0
    }
}
