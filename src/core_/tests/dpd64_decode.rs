// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Decode tests for the decimal64 (DPD) decoder `d128_from_dpd64`.
//
// decimal64 is a strict subset of decimal128, so decoding a 64-bit word is exact:
// the resulting D128 must be bitwise-equal to the same value built from the Core
// factories. There is no decimal64 encoder (decode-only scope), so each case pairs
// a hand-derived 64-bit pattern with its expected D128 rather than round-tripping.

use crate::core_::tests::codec_hex::*;
use crate::core_::*;

fn test_cases() -> Vec<(&'static str, u64, D128)> {
    vec![
        (
            "one",
            0x2238_0000_0000_0001,
            decimalFNZ_64x64(false, 0, 1, 0),
        ),
        (
            "negOne",
            0xA238_0000_0000_0001,
            decimalFNZ_64x64(true, 0, 1, 0),
        ),
        (
            "seven",
            0x2238_0000_0000_0007,
            decimalFNZ_64x64(false, 0, 7, 0),
        ),
        (
            "thousand",
            0x2238_0000_0000_0400,
            decimalFNZ_64x64(false, 0, 1000, 0),
        ),
        (
            "oneDotZeroZero",
            0x2230_0000_0000_0080,
            decimalFNZ_64x64(false, -2, 100, 0),
        ),
        (
            "tenToThe15_leadingDigit",
            0x2638_0000_0000_0000,
            decimalFNZ_64x64(false, 0, 1_000_000_000_000_000, 0),
        ),
        (
            "caseB_nineLeading",
            0x6E38_0000_0000_0000,
            decimalFNZ_64x64(false, 0, 9_000_000_000_000_000, 0),
        ),
        ("posZero_q0", 0x2238_0000_0000_0000, d128_zero(false, 0)),
        ("negZero_q0", 0xA238_0000_0000_0000, d128_zero(true, 0)),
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
            "qnan_payload_5",
            0x7C00_0000_0000_0005,
            d128_nan_64x64(false, false, 5, 0),
        ),
        (
            "qnan_payload_1000",
            0x7C00_0000_0000_0400,
            d128_nan_64x64(false, false, 1000, 0),
        ),
        (
            "snan_payload_5",
            0x7E00_0000_0000_0005,
            d128_nan_64x64(false, true, 5, 0),
        ),
    ]
}

#[test]
fn decode_all_cases() {
    for (name, bits, expected) in test_cases() {
        let decoded = d128_from_dpd64(bits as i64);
        assert!(
            d128_bitwiseEQ(decoded, expected),
            "dpd64 decode mismatch for {name}"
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

/// Parser round-trip: the `#` + 16-hex-digit dectest spelling must yield the
/// same bits, and malformed input must return `None`.
#[test]
fn hex_parser() {
    assert_eq!(
        dpd64ParseDecTestHex("#2238000000000001"),
        Some(0x2238_0000_0000_0001)
    );
    assert_eq!(
        dpd64ParseDecTestHex("#7c00000000000005"),
        Some(0x7C00_0000_0000_0005)
    );
    assert_eq!(dpd64ParseDecTestHex("2238000000000001"), None); // missing '#'
    assert_eq!(dpd64ParseDecTestHex("#22380000000000"), None); // too short
    assert_eq!(dpd64ParseDecTestHex("#2238000000000001A"), None); // too long
    assert_eq!(dpd64ParseDecTestHex("#22380000000000GG"), None); // non-hex
}
