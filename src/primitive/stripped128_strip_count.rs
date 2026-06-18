// Result aggregate for trailing-zero-digit stripping (D18): the stripped 128-bit
// magnitude paired with the number of zero digits removed (PrimitiveLayer.md
// D23). Swift/C/Rust return by value.

use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;

#[derive(Clone, Copy)]
pub(crate) struct Stripped128StripCount {
    pub(crate) strippedDw0: i64,
    pub(crate) strippedDw1: i64,
    pub(crate) stripCount: i64,
}

impl Stripped128StripCount {
    #[inline(always)]
    pub(crate) fn new(
        strippedDw0: i64,
        strippedDw1: i64,
        stripCount: i64,
    ) -> Stripped128StripCount {
        Stripped128StripCount {
            strippedDw0,
            strippedDw1,
            stripCount,
        }
    }

    #[inline(always)]
    pub(crate) fn from_stripped(stripped128: U128, stripCount: i64) -> Stripped128StripCount {
        Stripped128StripCount {
            strippedDw0: stripped128.dw0(),
            strippedDw1: stripped128.dw1(),
            stripCount,
        }
    }

    #[inline(always)]
    pub(crate) fn stripped128(self) -> U128 {
        fromLoHi_128_64x64(self.strippedDw0, self.strippedDw1)
    }
}
