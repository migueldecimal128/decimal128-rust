// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Residue conformance (D17): the (round << 1) | sticky encoding, and the
// single-discarded-digit map (0 -> EXACT, 1-4 -> LT_HALF, 5 -> HALF,
// 6-9 -> GT_HALF).

use crate::primitive::*;

#[test]
fn encoding_values_are_frozen() {
    assert_eq!(RESIDUE_EXACT, 0);
    assert_eq!(RESIDUE_LT_HALF, 1);
    assert_eq!(RESIDUE_HALF, 2);
    assert_eq!(RESIDUE_GT_HALF, 3);
}

#[test]
fn from_decimal_digit_maps_each_digit() {
    assert_eq!(residueFromDecimalDigit(0), RESIDUE_EXACT);
    assert_eq!(residueFromDecimalDigit(1), RESIDUE_LT_HALF);
    assert_eq!(residueFromDecimalDigit(4), RESIDUE_LT_HALF);
    assert_eq!(residueFromDecimalDigit(5), RESIDUE_HALF);
    assert_eq!(residueFromDecimalDigit(6), RESIDUE_GT_HALF);
    assert_eq!(residueFromDecimalDigit(9), RESIDUE_GT_HALF);
}
