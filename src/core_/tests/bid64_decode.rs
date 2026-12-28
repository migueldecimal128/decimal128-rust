// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Decode tests for the decimal64 (BID) decoder `d128_from_bid64`.
//
// decimal64 is a strict subset of decimal128, so decoding a 64-bit word is exact:
// the resulting D128 must be bitwise-equal to the same value built from the Core
// factories. There is no decimal64 encoder (decode-only scope), so each case pairs
// a hand-derived 64-bit pattern with its expected D128 rather than round-tripping.

use crate::core_::*;

fn test_cases() -> Vec<(&'static str, u64, D128)> {
    vec![
        (
            "one",
            0x31C0_0000_0000_0001,
            decimalFNZ_64x64(false, 0, 1, 0),
        ),
        (
            "negOne",
            0xB1C0_0000_0000_0001,
            decimalFNZ_64x64(true, 0, 1, 0),
        ),
        (
            "hundred_q0",
            0x31C0_0000_0000_0064,
            decimalFNZ_64x64(false, 0, 100, 0),
        ),
        (
            "oneDotZeroZero",
            0x3180_0000_0000_0064,
            decimalFNZ_64x64(false, -2, 100, 0),
        ),
        (
            "seven",
            0x31C0_0000_0000_0007,
            decimalFNZ_64x64(false, 0, 7, 0),
        ),
        (
            "caseB_prefix8",
            (6940 << 50) | 5,
            decimalFNZ_64x64(false, 0, (8 << 50) | 5, 0),
        ),
        (
            "caseB_prefix9_noncanonical",
            6941 << 50,
            d128_zero(false, 0),
        ),
        ("posZero_q0", 0x31C0_0000_0000_0000, d128_zero(false, 0)),
        ("posInfinity", 0x7800_0000_0000_0000, d128_infinity(false)),
        ("negInfinity", 0xF800_0000_0000_0000, d128_infinity(true)),
        (
            "posQNaN",
            0x7C00_0000_0000_0000,
            d128_nan_64x64(false, false, 0, 0),
        ),
        (
            "posSNaN",
            0x7E00_0000_0000_0000,
            d128_nan_64x64(false, true, 0, 0),
        ),
        (
            "negQNaN",
            0xFC00_0000_0000_0000,
            d128_nan_64x64(true, false, 0, 0),
        ),
        (
            "qnan_payload_12345",
            0x7C00_0000_0000_3039,
            d128_nan_64x64(false, false, 12345, 0),
        ),
        (
            "snan_payload_12345",
            0x7E00_0000_0000_3039,
            d128_nan_64x64(false, true, 12345, 0),
        ),
        (
            "qnan_payload_max15",
            0x7C00_0000_0000_0000 | 999_999_999_999_999,
            d128_nan_64x64(false, false, 999_999_999_999_999, 0),
        ),
        (
            "qnan_payload_noncanonical",
            0x7C00_0000_0000_0000 | 1_000_000_000_000_000,
            d128_nan_64x64(false, false, 0, 0),
        ),
    ]
}

#[test]
fn decode_all_cases() {
    for (name, bits, expected) in test_cases() {
        let decoded = d128_from_bid64(bits as i64);
        assert!(
            d128_bitwiseEQ(decoded, expected),
            "bid64 decode mismatch for {name}"
        );
        assert_eq!(d128_isNaN(decoded), d128_isNaN(expected), "isNaN {name}");
        assert_eq!(
            d128_isSignaling(decoded),
            d128_isSignaling(expected),
            "isSignaling {name}"
        );
        assert_eq!(
            d128_isInfinite(decoded),
            d128_isInfinite(expected),
            "isInfinite {name}"
        );
        assert_eq!(d128_isZero(decoded), d128_isZero(expected), "isZero {name}");
        assert_eq!(
            d128_signFlag(decoded),
            d128_signFlag(expected),
            "signFlag {name}"
        );
        if d128_isFiniteNonzero(expected) {
            assert_eq!(d128_qExp(decoded), d128_qExp(expected), "qExp {name}");
        }
        if d128_isNaN(expected) {
            assert!(
                d128_nanPayload(decoded) == d128_nanPayload(expected),
                "payload {name}"
            );
        }
    }
}
