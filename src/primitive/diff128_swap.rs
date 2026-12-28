// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;

/// Result aggregate for the 128-bit subAbs form (PrimitiveLayer.md D2, D14):
/// the absolute difference |x - y| paired with a flag reporting whether the
/// operands were swapped (i.e. y > x).
///
/// Stored as dword limbs (PrimitiveLayer.md D23): the field list -- names,
/// types, declaration order (role-major, ascending; non-limb scalars
/// last) -- is the uniform cross-platform surface; constructors and typed
/// accessors are platform-local spellings.
///
/// Cross-platform shape (CrossPlatformArchitecture.md Section 5): Swift and C
/// return this struct by value; Java and Kotlin value-return under
/// verified escape analysis, with measured fallback to fill-in.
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
