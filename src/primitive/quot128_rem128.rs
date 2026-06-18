// Division result aggregate: quotient magnitude paired with remainder.
//
// Stored as dword limbs (PrimitiveLayer.md D23); Swift/C/Rust return by value.

use super::u128::U128;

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
