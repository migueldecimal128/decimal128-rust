// Result aggregate for the subAbs family (PrimitiveLayer.md D2): |x - y| paired
// with a flag reporting whether the operands were swapped (y > x). Swift/C/Rust
// return by value.

use super::u256::U256;

#[derive(Clone, Copy)]
pub(crate) struct Diff256Swap {
    pub(crate) diffDw0: i64,
    pub(crate) diffDw1: i64,
    pub(crate) diffDw2: i64,
    pub(crate) diffDw3: i64,
    pub(crate) swap: bool,
}

impl Diff256Swap {
    #[inline(always)]
    pub(crate) fn new(
        diffDw0: i64,
        diffDw1: i64,
        diffDw2: i64,
        diffDw3: i64,
        swap: bool,
    ) -> Diff256Swap {
        Diff256Swap {
            diffDw0,
            diffDw1,
            diffDw2,
            diffDw3,
            swap,
        }
    }

    #[inline(always)]
    pub(crate) fn from_diff(diff256: U256, swap: bool) -> Diff256Swap {
        Diff256Swap {
            diffDw0: diff256.dw0,
            diffDw1: diff256.dw1,
            diffDw2: diff256.dw2,
            diffDw3: diff256.dw3,
            swap,
        }
    }

    #[inline(always)]
    pub(crate) fn diff256(self) -> U256 {
        U256::new(self.diffDw0, self.diffDw1, self.diffDw2, self.diffDw3)
    }
}
