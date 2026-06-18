// Division result aggregate: quotient magnitude paired with remainder.
//
// Stored as dword limbs (PrimitiveLayer.md D23): the field list — names, types,
// declaration order (role-major, ascending) — is the uniform cross-platform
// surface. Swift and C return this struct by value; Rust mirrors the Swift arm
// (a `Copy` value struct), not the Java/Kotlin fill-in arm.

use super::u128::U128;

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
