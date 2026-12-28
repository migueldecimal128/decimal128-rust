// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The parenthesised NaN payload -- NanParenPayloadWorkOrder.md §5.
//
// "NaN(123)" is an alternative spelling of "NaN123", positional and balanced:
// the '(' must follow the word immediately, at least one digit must appear,
// and the ')' must be the last character of the input. The two spellings are
// required to produce bit-identical values, so every acceptance case here
// asserts against its bare twin rather than against a second table of expected
// encodings -- the forms cannot drift apart.
//
// The reject set fails as FAILURE_PARSING_NAN, which the boundary API surfaces
// only as None; ParseStatus does not cross d128_parse.

use crate::core_::*;

// Parenthesised spelling paired with the bare spelling it must equal.
const EQUIVALENT_PAIRS: [(&str, &str); 6] = [
    ("NaN(123)", "NaN123"),
    ("sNaN(5)", "sNaN5"),
    ("-qNaN(7)", "-qNaN7"),
    ("nan(0)", "nan0"),
    ("NaN(0001)", "NaN0001"),
    ("-sNaN(45)", "-sNaN45"),
];

const REJECTS: [&str; 13] = [
    "NaN()",      // no digit inside the parentheses
    "NaN(",       // unbalanced, no digit
    "NaN(1",      // unbalanced
    "NaN(1]",     // mismatched closer
    "NaN(1)2(3)", // the legacy base read this as payload 123; not this form
    "NaN(1)x",    // ')' is not the last character
    "NaN)1(",     // reversed
    "NaN (1)",    // '(' does not follow the word immediately
    "NaN[1]",     // square brackets are not this form
    "NaN{1}",     // curly braces are not this form
    "NaN(abc)",   // the payload alphabet is decimal digits, not strtod's
    "NaN(0x1c8)", // likewise
    "NaN(1_2)",   // the underscore separator does not reach NaN payloads
];

// The spellings the restructured digit loop must not regress.
const BARE_STILL_ACCEPTED: [&str; 11] = [
    "NaN", "nan", "-NaN", "qNaN", "sNaN", "-sNaN", "NaN123", "qNaN7", "sNaN5", "-sNaN45", "NaN0",
];

#[test]
fn paren_form_equals_bare_form() {
    for (paren, bare) in EQUIVALENT_PAIRS {
        let p = d128_parse(paren)
            .unwrap_or_else(|| panic!("d128_parse({paren:?}) expected to succeed"));
        let b =
            d128_parse(bare).unwrap_or_else(|| panic!("d128_parse({bare:?}) expected to succeed"));
        assert!(
            d128_bitwiseEQ(p, b),
            "{paren:?} and {bare:?} must encode identically"
        );
    }
}

#[test]
fn rejects_malformed_paren_payload() {
    for input in REJECTS {
        assert!(
            d128_parse(input).is_none(),
            "d128_parse({input:?}) expected to fail, but succeeded"
        );
    }
}

#[test]
fn bare_spellings_still_parse() {
    for input in BARE_STILL_ACCEPTED {
        assert!(
            d128_parse(input).is_some(),
            "d128_parse({input:?}) expected to succeed"
        );
    }
}

// Rendering never emits parentheses -- a value parsed from the parenthesised
// form prints back in the bare form.
#[test]
fn renders_bare() {
    assert_eq!(
        d128_format(d128_parseOrNaN("NaN(123)"), FORMAT_AUTO),
        "NaN123"
    );
    assert_eq!(
        d128_format(d128_parseOrNaN("-sNaN(45)"), FORMAT_AUTO),
        "-sNaN45"
    );
    assert_eq!(
        d128_format(d128_parseOrNaN("NaN(0001)"), FORMAT_AUTO),
        "NaN1"
    );
    assert_eq!(d128_format(d128_parseOrNaN("NaN(0)"), FORMAT_AUTO), "NaN");
}

// The 33-digit limit counts digits AS WRITTEN, inside the parentheses exactly
// as it counts bare ones: 34 digits is non-canonical and reads as payload zero
// (IEEE 754-2019 §3.5.2).
#[test]
fn digit_limit_counts_as_written() {
    let nines33 = "9".repeat(33);
    let nines34 = "9".repeat(34);

    let paren33 = d128_parse(&format!("NaN({nines33})")).unwrap();
    let bare33 = d128_parse(&format!("NaN{nines33}")).unwrap();
    assert!(
        d128_bitwiseEQ(paren33, bare33),
        "33-digit paren payload equals its bare twin"
    );
    assert!(d128_nanPayload(paren33).0 != 0, "33-digit payload is kept");

    let paren34 = d128_parse(&format!("NaN({nines34})")).unwrap();
    assert!(
        d128_nanPayload(paren34).0 == 0,
        "34-digit payload is non-canonical and reads as zero"
    );
}
