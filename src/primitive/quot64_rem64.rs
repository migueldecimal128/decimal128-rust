// Division result aggregate: 64-bit quotient paired with 64-bit remainder
// (PrimitiveLayer.md D23). Swift/C/Rust return by value.

#[derive(Clone, Copy)]
pub(crate) struct Quot64Rem64 {
    pub(crate) quotDw0: i64,
    pub(crate) remDw0: i64,
}

impl Quot64Rem64 {
    #[inline(always)]
    pub(crate) fn new(quotDw0: i64, remDw0: i64) -> Quot64Rem64 {
        Quot64Rem64 { quotDw0, remDw0 }
    }
}
