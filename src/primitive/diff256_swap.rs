// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use super::u256::U256;

/// Result aggregate for the 256-bit subAbs family (PrimitiveLayer.md D2): the
/// absolute difference |x - y| paired with a flag reporting whether the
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
