// Result aggregate for the `div_*_pow10_q128res_*` family: a 128-bit quotient
// magnitude paired with the `Residue` categorizing the digits shifted out to
// the right (the remainder).
//
// Stored as dword limbs (PrimitiveLayer.md D23); the non-limb `residue` scalar
// trails (role-major, ascending; non-limb scalars last). Swift/C/Rust return
// by value.

use super::residue::Residue;
use super::u128::U128;

#[derive(Clone, Copy)]
pub(crate) struct Quot128Residue {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) residue: Residue,
}

impl Quot128Residue {
    #[inline(always)]
    pub(crate) fn new(quotDw0: i64, quotDw1: i64, residue: Residue) -> Quot128Residue {
        Quot128Residue {
            quotDw0,
            quotDw1,
            residue,
        }
    }

    #[inline(always)]
    pub(crate) fn from_quot(quotient: U128, residue: Residue) -> Quot128Residue {
        Quot128Residue {
            quotDw0: quotient.dw0(),
            quotDw1: quotient.dw1(),
            residue,
        }
    }
}
