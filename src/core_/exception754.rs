// The five IEEE 754-2019 exceptions a decimal operation may signal. Each
// discriminant is a fixed bit position in the `Flags` word; do not reorder
// (CrossPlatformArchitecture.md §6.4). Core-internal (not wrapper-facing).

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub(crate) enum Exception754 {
    INVALID_OPERATION = 0,
    DIVISION_BY_ZERO = 1,
    OVERFLOW = 2,
    UNDERFLOW = 3,
    INEXACT = 4,
}

impl Exception754 {
    /// The bit mask for this exception within an i64 flag word.
    #[inline(always)]
    pub(crate) fn mask(self) -> i64 {
        return 1i64 << (self as i64);
    }
}
