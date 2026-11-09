// Result aggregate for the `divPow10_q320res_*` family (D48 domain): a 320-bit
// quotient with the residue of the discarded digits (PrimitiveLayer.md D23).
// Dword fields in the uniform cross-platform order; `quot()` is the
// Swift-local `.quot` spelling. Returned by value.

use super::residue::Residue;
use super::u320::U320;

#[derive(Clone, Copy)]
pub(crate) struct Quot320Residue {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) quotDw2: i64,
    pub(crate) quotDw3: i64,
    pub(crate) quotDw4: i64,
    pub(crate) residue: Residue,
}

impl Quot320Residue {
    #[inline(always)]
    pub(crate) fn new(quotient: U320, residue: Residue) -> Quot320Residue {
        Quot320Residue {
            quotDw0: quotient.dw0,
            quotDw1: quotient.dw1,
            quotDw2: quotient.dw2,
            quotDw3: quotient.dw3,
            quotDw4: quotient.dw4,
            residue,
        }
    }

    #[inline(always)]
    pub(crate) fn quot(self) -> U320 {
        U320::new(
            self.quotDw0,
            self.quotDw1,
            self.quotDw2,
            self.quotDw3,
            self.quotDw4,
        )
    }
}
