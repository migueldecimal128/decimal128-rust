// Division result aggregate: 256-bit quotient paired with a 128-bit remainder
// (PrimitiveLayer.md D23). Swift/C/Rust return by value.

use super::u128::U128;
use super::u256::U256;

#[derive(Clone, Copy)]
pub(crate) struct Quot256Rem128 {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) quotDw2: i64,
    pub(crate) quotDw3: i64,
    pub(crate) remDw0: i64,
    pub(crate) remDw1: i64,
}

impl Quot256Rem128 {
    #[inline(always)]
    pub(crate) fn new(
        quotDw0: i64,
        quotDw1: i64,
        quotDw2: i64,
        quotDw3: i64,
        remDw0: i64,
        remDw1: i64,
    ) -> Quot256Rem128 {
        Quot256Rem128 {
            quotDw0,
            quotDw1,
            quotDw2,
            quotDw3,
            remDw0,
            remDw1,
        }
    }

    #[inline(always)]
    pub(crate) fn from_quot_rem(quotient: U256, remainder: U128) -> Quot256Rem128 {
        Quot256Rem128 {
            quotDw0: quotient.dw0,
            quotDw1: quotient.dw1,
            quotDw2: quotient.dw2,
            quotDw3: quotient.dw3,
            remDw0: remainder.dw0(),
            remDw1: remainder.dw1(),
        }
    }
}
