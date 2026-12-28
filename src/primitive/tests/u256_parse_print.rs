// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;

const TCS: [&str; 11] = [
    "0",
    "1",
    "9",
    "1234",
    "1_234_567",
    "1234567890123456789",                      // 19 digits, single chunk
    "12345678901234567890",                     // 20 digits, one mid-flush
    "1234567890123456789012345678901234567890", // 40 digits
    "9999999999999999999999999999999999999999999999999999999999999999999999999999", // 76 nines
    "99999999999999999999999999999999999999999999999999999999999999999999999999999", // 77 nines
    "10000000000000000000000000000000000000000000000000000000000000000000000000000", // 10^76, 77 digits
                                                                                     // a 78-digit value does not fit, so it is not listed
];

#[test]
fn test_one() {
    let s = "1234";
    let parsed = U256::from(s);
    assert_eq!(parsed.description(), s);
}

/// Every table case round-trips; from() drops underscores and leading zeros,
/// the rendering emits neither.
#[test]
fn round_trip_all_cases() {
    for s in TCS {
        let mut t: String = s
            .chars()
            .filter(|&c| c != '_')
            .skip_while(|&c| c == '0')
            .collect();
        if t.is_empty() {
            t = "0".into();
        }
        assert_eq!(U256::from(s).description(), t, "round-trip {s}");
    }
}
