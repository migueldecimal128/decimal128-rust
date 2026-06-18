// Result aggregate for the `div_*_pow10_q256res_*` family: a 256-bit quotient
// magnitude paired with the `Residue` categorizing the discarded digits
// (PrimitiveLayer.md D23). Swift/C/Rust return by value.

use super::residue::Residue;
use super::u256::U256;

#[derive(Clone, Copy)]
pub(crate) struct Quot256Residue {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) quotDw2: i64,
    pub(crate) quotDw3: i64,
    pub(crate) residue: Residue,
}

impl Quot256Residue {
    #[inline(always)]
    pub(crate) fn new(
        quotDw0: i64,
        quotDw1: i64,
        quotDw2: i64,
        quotDw3: i64,
        residue: Residue,
    ) -> Quot256Residue {
        Quot256Residue {
            quotDw0,
            quotDw1,
            quotDw2,
            quotDw3,
            residue,
        }
    }

    #[inline(always)]
    pub(crate) fn from_quot(quotient: U256, residue: Residue) -> Quot256Residue {
        Quot256Residue {
            quotDw0: quotient.dw0,
            quotDw1: quotient.dw1,
            quotDw2: quotient.dw2,
            quotDw3: quotient.dw3,
            residue,
        }
    }
}
