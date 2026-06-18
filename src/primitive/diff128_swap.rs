// Result aggregate for the 128-bit subAbs form (PrimitiveLayer.md D2, D14):
// |x - y| paired with a flag reporting whether the operands were swapped
// (y > x). Swift/C/Rust return by value.

use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;

#[derive(Clone, Copy)]
pub(crate) struct Diff128Swap {
    pub(crate) diffDw0: i64,
    pub(crate) diffDw1: i64,
    pub(crate) swap: bool,
}

impl Diff128Swap {
    #[inline(always)]
    pub(crate) fn new(diffDw0: i64, diffDw1: i64, swap: bool) -> Diff128Swap {
        Diff128Swap {
            diffDw0,
            diffDw1,
            swap,
        }
    }

    #[inline(always)]
    pub(crate) fn from_diff(diff128: U128, swap: bool) -> Diff128Swap {
        Diff128Swap {
            diffDw0: diff128.dw0(),
            diffDw1: diff128.dw1(),
            swap,
        }
    }

    #[inline(always)]
    pub(crate) fn diff128(self) -> U128 {
        fromLoHi_128_64x64(self.diffDw0, self.diffDw1)
    }
}
