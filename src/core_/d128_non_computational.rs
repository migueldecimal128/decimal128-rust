// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 5.5.1 non-computational sign operations: negate, abs, copy and
// copySign. Pure bit manipulation of the sign bit; no rounding, no flags.

use super::d128::D128;

#[inline(always)]
pub(crate) fn d128_negate(x: D128) -> D128 {
    D128::new(x.ubdLo64, x.ubdHi64 ^ (1i64 << 49))
}

#[inline(always)]
pub(crate) fn d128_negate_if(x: D128, performNegation: bool) -> D128 {
    D128::new(x.ubdLo64, x.ubdHi64 ^ ((performNegation as i64) << 49))
}

#[inline(always)]
pub(crate) fn d128_abs(x: D128) -> D128 {
    D128::new(x.ubdLo64, x.ubdHi64 & !(1i64 << 49))
}

#[inline(always)]
pub(crate) fn d128_copy(x: D128) -> D128 {
    x
}

#[inline(always)]
pub(crate) fn d128_copySign(x: D128, signDonor: D128) -> D128 {
    let sign_bit = 1i64 << 49;
    D128::new(
        x.ubdLo64,
        (x.ubdHi64 & !sign_bit) | (signDonor.ubdHi64 & sign_bit),
    )
}
