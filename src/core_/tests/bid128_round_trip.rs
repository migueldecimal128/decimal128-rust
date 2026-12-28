// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Round-trip tests for d128_to_bid128 / d128_from_bid128, bit-exact known
// vectors in the Intel BID hex format, and the hex parser itself.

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
    ("coeff_bit113_set", "10384593717069655257060992658440192"),
    ("eighteen_nines", "999999999999999999"),
    ("nineteen_ones", "1111111111111111111"),
    ("thirtyThree_nines", "999999999999999999999999999999999"),
    ("max34_nines", "9999999999999999999999999999999999"),
    ("neg_max34_nines", "-9999999999999999999999999999999999"),
    ("max34_q_max", "9999999999999999999999999999999999E+6111"),
    ("neg_max34_q_max", "-9999999999999999999999999999999999E+6111"),
    ("pi_34digits", "3.141592653589793238462643383279503"),
    ("e_34digits", "2.718281828459045235360287471352662"),
    ("varied_digits_34", "1234567890123456789012345678901234"),
    ("one_q_max", "1E+6111"),
    ("one_q_min", "1E-6176"),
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
    ("qnan_payload_leading_eight", "NaN800000000000000000000000000000000"),
    ("qnan_payload_leading_nine", "NaN900000000000000000000000000000000"),
];

#[test]
fn round_trip_all_cases() {
    for &(name, input) in ROUND_TRIP_CASES {
        let original = d128_parse(input)
            .unwrap_or_else(|| panic!("Failed to parse input {input:?} for {name}"));
        let wire = d128_to_bid128(original);
        let decoded = d128_from_bid128(wire);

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
    ("posZero_q0", "[30400000000000000000000000000000]", "0"),
    ("negZero_q0", "[B0400000000000000000000000000000]", "-0"),
    ("posOne_q0", "[30400000000000000000000000000001]", "1"),
    ("negOne_q0", "[B0400000000000000000000000000001]", "-1"),
    ("posInfinity", "[78000000000000000000000000000000]", "Infinity"),
    ("negInfinity", "[F8000000000000000000000000000000]", "-Infinity"),
    ("posQNaN", "[7C000000000000000000000000000000]", "NaN"),
    ("negQNaN", "[FC000000000000000000000000000000]", "-NaN"),
    ("posSNaN", "[7E000000000000000000000000000000]", "sNaN"),
    ("negSNaN", "[FE000000000000000000000000000000]", "-sNaN"),
    ("posOne_q0_commaForm", "[3040000000000000,0000000000000001]", "1"),
    ("qnan_payload_1", "[7C000000000000000000000000000001]", "NaN1"),
    ("snan_payload_12345", "[7E000000000000000000000000003039]", "sNaN12345"),
];

#[test]
fn known_vectors() {
    for &(name, hex, value_str) in KNOWN_VECTORS {
        let expected = bid128ParseIntelHex(hex)
            .unwrap_or_else(|| panic!("Failed to parse hex {hex:?} for {name}"));
        // Decode the wire form, then parse the string spelling, and check they match.
        let decoded_from_hex = d128_from_bid128(expected);
        let parsed_from_string = d128_parse(value_str)
            .unwrap_or_else(|| panic!("Failed to parse value {value_str:?} for {name}"));
        assert!(
            d128_bitwiseEQ(decoded_from_hex, parsed_from_string),
            "decode vs. string-parse mismatch for {name}"
        );
        // Re-encode and check that we recover the same bits.
        let re_encoded = d128_to_bid128(parsed_from_string);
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
    ("zero_single", "[00000000000000000000000000000000]", Some(U128(0x0))),
    ("zero_comma", "[0000000000000000,0000000000000000]", Some(U128(0x0))),
    ("one_single", "[00000000000000000000000000000001]", Some(U128(0x1))),
    ("one_comma", "[0000000000000000,0000000000000001]", Some(U128(0x1))),
    ("lowercase_hex", "[bc92000000000000,0000000000000000]", Some(U128(0xBC920000000000000000000000000000))),
    ("uppercase_hex", "[BC92000000000000,0000000000000000]", Some(U128(0xBC920000000000000000000000000000))),
    ("mixed_case_hex", "[291a7e63609Fe325,01E21199F946252B]", Some(U128(0x291A7E63609FE32501E21199F946252B))),
    ("all_ones", "[FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF]", Some(U128(0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF))),
    ("rejected_empty", "", None),
    ("rejected_missing_open", "30400000000000000000000000000000]", None),
    ("rejected_missing_close", "[30400000000000000000000000000000", None),
    ("rejected_no_brackets", "30400000000000000000000000000000", None),
    ("rejected_too_short", "[3040000000000000000000000000000]", None),
    ("rejected_too_long", "[304000000000000000000000000000000]", None),
    ("rejected_comma_wrong_pos", "[304000000000000,00000000000000000]", None),
    ("rejected_non_hex_char", "[30400000000000G00000000000000000]", None),
    ("rejected_non_hex_comma_form", "[3040000000000000,000000000000000G]", None),
];

#[test]
fn parse_intel_hex_all_cases() {
    for &(name, input, expected) in HEX_PARSER_CASES {
        assert!(
            bid128ParseIntelHex(input) == expected,
            "parse result mismatch for {name}"
        );
    }
}
