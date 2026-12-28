// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The magic divide-by-10 (D19): a fixed-reciprocal high-word multiply (the barrettStep
// pattern with a hardcoded constant), returning the quotient and the residue of the
// single discarded digit.

use super::quot128_residue::Quot128Residue;
use super::residue::residueFromDecimalDigit;
use super::u128_arith::{mul_128_128x128, shr_128_128, sub_128_128x128};
use super::u256_mul::mul_256_128x128;

// Divides by 10 via a fixed-reciprocal multiply (the barrettStep pattern with a
// hardcoded constant), returning quotient and the residue of the single discarded
// digit.
#[inline(always)]
pub(crate) fn div1e1_q128res_128_magic(xDw0: i64, xDw1: i64) -> Quot128Residue {
    let magic: u128 = 0xCCCC_CCCC_CCCC_CCCC_CCCC_CCCC_CCCC_CCCD;
    let shift: i64 = 3;

    let high = mul_256_128x128(xDw0, xDw1, magic as i64, (magic >> 64) as i64).hi();
    let quot = shr_128_128(high as i64, (high >> 64) as i64, shift);
    let prod10 = mul_128_128x128(quot.dw0(), quot.dw1(), 10, 0);
    let rem = sub_128_128x128(xDw0, xDw1, prod10.dw0(), prod10.dw1()).dw0();
    let residue = residueFromDecimalDigit(rem);
    Quot128Residue::from_quot(quot, residue)
}
