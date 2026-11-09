// Result aggregate for divRem_320_160_mg (D48 domain): a 320-bit quotient and a
// remainder below the (<= 160-bit) divisor (PrimitiveLayer.md D23). Dword fields
// in the uniform cross-platform order; `quot()` / `rem()` are the Swift-local
// `.quot` / `.rem` spellings. Returned by value.

use super::u320::{U192, U320};

#[derive(Clone, Copy)]
pub(crate) struct Quot320Rem160 {
    pub(crate) quotDw0: i64,
    pub(crate) quotDw1: i64,
    pub(crate) quotDw2: i64,
    pub(crate) quotDw3: i64,
    pub(crate) quotDw4: i64,
    pub(crate) remDw0: i64,
    pub(crate) remDw1: i64,
    pub(crate) remDw2: i64,
}

impl Quot320Rem160 {
    #[inline(always)]
    pub(crate) fn new(quotient: U320, remainder: U192) -> Quot320Rem160 {
        Quot320Rem160 {
            quotDw0: quotient.dw0,
            quotDw1: quotient.dw1,
            quotDw2: quotient.dw2,
            quotDw3: quotient.dw3,
            quotDw4: quotient.dw4,
            remDw0: remainder.dw0,
            remDw1: remainder.dw1,
            remDw2: remainder.dw2,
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

    #[inline(always)]
    pub(crate) fn rem(self) -> U192 {
        U192::new(self.remDw0, self.remDw1, self.remDw2)
    }
}
