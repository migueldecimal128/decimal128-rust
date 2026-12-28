// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Round-trip tests for d128_to_dpd128 / d128_from_dpd128, bit-exact known
// vectors in the dectest DPD hex format, and the hex parser itself.

use crate::core_::tests::codec_hex::*;
use crate::core_::*;
use crate::primitive::*;

// (name, input parsed into a D128)
#[rustfmt::skip]
const ROUND_TRIP_CASES: &[(&str, &str)] = &[
    ("posZero_q0", "0"),
    ("negZero_q0", "-0"),
    ("posZero_q_neg1", "0.0"),
    ("posZero_q_neg2", "0.00"),
    ("posZero_q_min", "0E-6176"),
    ("posZero_q_max", "0E+6111"),
    ("negZero_q_min", "-0E-6176"),
    ("negZero_q_max", "-0E+6111"),
    ("one", "1"),
    ("negOne", "-1"),
    ("two", "2"),
    ("seven", "7"),
    ("oneDotZero", "1.0"),
    ("oneDotZeroZero", "1.00"),
    ("tenE5", "1E+5"),
    ("negTenE5", "-1E+5"),
    ("eight", "8"),
    ("nine", "9"),
    ("negEight", "-8"),
    ("negNine", "-9"),
    ("nineE100", "9E+100"),
    ("eightE_neg100", "8E-100"),
    ("threeDigits_999", "999"),
    ("threeDigits_100", "100"),
    ("eighteen_nines", "999999999999999999"),
    ("eighteen_ones", "111111111111111111"),
    ("nineteen_ones", "1111111111111111111"),
    ("thirtyThree_nines", "999999999999999999999999999999999"),
    ("max34_leadingSeven", "7999999999999999999999999999999999"),
    ("max34_leadingOne", "1234567890123456789012345678901234"),
    ("max34_leadingEight", "8000000000000000000000000000000000"),
    ("max34_leadingNine", "9999999999999999999999999999999999"),
    ("neg_max34_leadingNine", "-9999999999999999999999999999999999"),
    ("one_q_max", "1E+6111"),
    ("one_q_min", "1E-6176"),
    ("nineNines34_q_max", "9999999999999999999999999999999999E+6111"),
    ("neg_nineNines34_q_max", "-9999999999999999999999999999999999E+6111"),
    ("one_smallest_subnormal", "1E-6176"),
    ("posInfinity", "Infinity"),
    ("negInfinity", "-Infinity"),
    ("posQNaN", "NaN"),
    ("negQNaN", "-NaN"),
    ("posSNaN", "sNaN"),
    ("negSNaN", "-sNaN"),
    ("qnan_payload_1", "NaN1"),
    ("qnan_payload_12345", "NaN12345"),
    ("snan_payload_12345", "sNaN12345"),
    ("negQnan_payload_12345", "-NaN12345"),
    ("negSnan_payload_12345", "-sNaN12345"),
    ("qnan_payload_18digit", "NaN123456789012345678"),
    ("qnan_payload_19digit", "NaN1234567890123456789"),
    ("qnan_payload_max33digit", "NaN999999999999999999999999999999999"),
    ("snan_payload_max33digit", "sNaN999999999999999999999999999999999"),
    ("qnan_payload_leadingNine", "NaN900000000000000000000000000000000"),
    ("qnan_payload_leadingEight", "NaN800000000000000000000000000000000"),
    ("negQnan_payload_max33digit", "-NaN999999999999999999999999999999999"),
    ("digits_0123456789012345678", "123456789012345678"),
    ("digits_alternating_90", "909090909090909090909090909090909"),
    ("all_eights_34", "8888888888888888888888888888888888"),
    ("all_threes_34", "3333333333333333333333333333333333"),
];

#[test]
fn round_trip_all_cases() {
    for &(name, input) in ROUND_TRIP_CASES {
        let original = d128_parse(input)
            .unwrap_or_else(|| panic!("Failed to parse input {input:?} for {name}"));
        let wire = d128_to_dpd128(original);
        let decoded = d128_from_dpd128(wire);

        assert!(
            d128_bitwiseEQ(decoded, original),
            "Round-trip mismatch for {name}"
        );
        // Cross-check classification flags survived (paranoia).
        assert_eq!(
            d128_isNaN(decoded),
            d128_isNaN(original),
            "isNaN mismatch in {name}"
        );
        assert_eq!(
            d128_isSignaling(decoded),
            d128_isSignaling(original),
            "isSignaling mismatch in {name}"
        );
        assert_eq!(
            d128_isInfinite(decoded),
            d128_isInfinite(original),
            "isInfinite mismatch in {name}"
        );
        assert_eq!(
            d128_isZero(decoded),
            d128_isZero(original),
            "isZero mismatch in {name}"
        );
        assert_eq!(
            d128_signFlag(decoded),
            d128_signFlag(original),
            "signFlag mismatch in {name}"
        );
        if d128_isFiniteNonzero(original) {
            assert_eq!(
                d128_qExp(decoded),
                d128_qExp(original),
                "qExp mismatch in {name}"
            );
        }
        if d128_isNaN(original) {
            assert!(
                d128_nanPayload(decoded) == d128_nanPayload(original),
                "NaN payload mismatch in {name}"
            );
        }
    }
}

// (name, hex wire form, canonical string spelling of the same value)
#[rustfmt::skip]
const KNOWN_VECTORS: &[(&str, &str, &str)] = &[
    ("posZero_q0", "#22080000000000000000000000000000", "0"),
    ("negZero_q0", "#A2080000000000000000000000000000", "-0"),
    ("posInfinity", "#78000000000000000000000000000000", "Infinity"),
    ("negInfinity", "#F8000000000000000000000000000000", "-Infinity"),
    ("posQNaN", "#7C000000000000000000000000000000", "NaN"),
    ("negQNaN", "#FC000000000000000000000000000000", "-NaN"),
    ("posSNaN", "#7E000000000000000000000000000000", "sNaN"),
    ("negSNaN", "#FE000000000000000000000000000000", "-sNaN"),
];

#[test]
fn known_vectors() {
    for &(name, hex, value_str) in KNOWN_VECTORS {
        let expected = dpd128ParseDecTestHex(hex)
            .unwrap_or_else(|| panic!("Failed to parse hex {hex:?} for {name}"));
        // Decode the wire form, then parse the string spelling, and check they match.
        let decoded_from_hex = d128_from_dpd128(expected);
        let parsed_from_string = d128_parse(value_str)
            .unwrap_or_else(|| panic!("Failed to parse value {value_str:?} for {name}"));
        assert!(
            d128_bitwiseEQ(decoded_from_hex, parsed_from_string),
            "decode vs. string-parse mismatch for {name}"
        );
        // Re-encode and check that we recover the same bits.
        let re_encoded = d128_to_dpd128(parsed_from_string);
        assert!(
            re_encoded == expected,
            "re-encode mismatch for {name}: got {:#x}, expected {:#x}",
            re_encoded.0,
            expected.0
        );
    }
}

// (name, input, expected; None means the parser should reject the input)
#[rustfmt::skip]
const HEX_PARSER_CASES: &[(&str, &str, Option<U128>)] = &[
    ("zero", "#00000000000000000000000000000000", Some(U128(0x0))),
    ("one", "#00000000000000000000000000000001", Some(U128(0x1))),
    ("lowercase_hex", "#bc92000000000000000000000000abcd", Some(U128(0xBC92000000000000000000000000ABCD))),
    ("uppercase_hex", "#BC92000000000000000000000000ABCD", Some(U128(0xBC92000000000000000000000000ABCD))),
    ("mixed_case_hex", "#291a7e63609Fe32501E21199F946252B", Some(U128(0x291A7E63609FE32501E21199F946252B))),
    ("all_ones", "#FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF", Some(U128(0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF))),
    ("rejected_empty", "", None),
    ("rejected_missing_hash", "00000000000000000000000000000000", None),
    ("rejected_wrong_prefix", "$00000000000000000000000000000000", None),
    ("rejected_too_short", "#0000000000000000000000000000000", None),
    ("rejected_too_long", "#000000000000000000000000000000000", None),
    ("rejected_brackets", "#[0000000000000000000000000000000]", None),
    ("rejected_comma", "#0000000000000000,0000000000000000", None),
    ("rejected_non_hex_char_first_half", "#0000000000000G000000000000000000", None),
    ("rejected_non_hex_char_second_half", "#0000000000000000000000000000000G", None),
];

#[test]
fn parse_dec_test_hex_all_cases() {
    for &(name, input, expected) in HEX_PARSER_CASES {
        assert!(
            dpd128ParseDecTestHex(input) == expected,
            "parse result mismatch for {name}"
        );
    }
}
