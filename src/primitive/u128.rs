// The U128 magnitude type (PrimitiveLayer.md §4.2, D-R2).
//
// Native `u128` is permitted *inside* primitive bodies (§4.6); a newtype keeps
// it off the public type shape so Core only ever sees the signed `dw0`/`dw1`
// dword surface. The Swift reference exposes the native type directly via a
// `typealias`; Rust cannot add inherent methods to the primitive `u128`, so the
// newtype is the faithful equivalent — zero-cost, and it confines the native
// type exactly as §4.6 prescribes.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct U128(pub(crate) u128);

impl U128 {
    /// Low dword (bits 0..64), reinterpreted as signed (Swift `dw0`).
    #[inline(always)]
    pub(crate) fn dw0(self) -> i64 {
        self.0 as i64
    }

    /// High dword (bits 64..128), reinterpreted as signed (Swift `dw1`).
    #[inline(always)]
    pub(crate) fn dw1(self) -> i64 {
        (self.0 >> 64) as i64
    }

    /// Parses a decimal magnitude into a U128; malformed input is impossible (a
    /// debug carve-out).
    pub(crate) fn from(s: &str) -> U128 {
        if let Ok(c) = s.parse::<u128>() {
            return U128(c);
        }
        crate::verify::impossible("cannot parse a U128")
    }
}
