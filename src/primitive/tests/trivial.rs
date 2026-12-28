// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;

#[test]
fn test_trivial_passes() {
    let zero1 = U256::zero();
    let zero2 = U256::zero();
    assert!(zero1 == zero2);
}

#[test]
fn test_one() {
    let s = "1234";
    let parsed = U256::from(s);
    assert_eq!(parsed.description(), s);
}
