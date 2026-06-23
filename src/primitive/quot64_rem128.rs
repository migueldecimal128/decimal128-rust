// Division result aggregate: 64-bit quotient paired with a 128-bit remainder
// (PrimitiveLayer.md D23). Produced by the Möller–Granlund DIV3BY2 step
// (divRem_q64r128_192x128x64_v_mg): one quotient word, a < d remainder that can
// occupy the full 128 bits of the two-limb divisor. Swift/C/Rust return by value.

#[derive(Clone, Copy)]
pub(crate) struct Quot64Rem128 {
    pub(crate) quotDw0: i64,
    pub(crate) remDw0: i64,
    pub(crate) remDw1: i64,
}

impl Quot64Rem128 {
    #[inline(always)]
    pub(crate) fn new(quotDw0: i64, remDw0: i64, remDw1: i64) -> Quot64Rem128 {
        Quot64Rem128 {
            quotDw0,
            remDw0,
            remDw1,
        }
    }
}
