// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The shared power tables (PrimitiveLayer.md §4.5, D16/D53), checked through
// the dword read surface every port exposes (the storage layout is per port).

use crate::primitive::*;
use crate::test_support::*;

#[test]
fn pow10_u128_entries_match() {
    // Region A: 10^0..10^38.
    for p in 0..=38 {
        assert_eq!(big128(pow10_128_dw0(p), pow10_128_dw1(p)), ten(p), "10^{p}");
    }
}

#[test]
fn pow10_256_entries_match() {
    // Region B: 10^39..10^77, indexed by i = p - 39.
    for p in 39..=77 {
        let i = p - 39;
        let v = big256(
            pow10_256_dw0(i),
            pow10_256_dw1(i),
            pow10_256_dw2(i),
            pow10_256_dw3(i),
        );
        assert_eq!(v, ten(p), "10^{p}");
    }
}

#[test]
fn pow5_64_entries_match() {
    // 5^0..5^13.
    for p in 0..=13 {
        assert_eq!(ubig(pow5_64(p)), BI::from(5u64).pow(p as u32), "5^{p}");
    }
}
