// Result aggregate for the 256-bit division kernels: a 256-bit quotient
// magnitude paired with a 64-bit remainder (PrimitiveLayer.md D23).
// Swift/C/Rust return by value.

use super::u256::U256;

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
