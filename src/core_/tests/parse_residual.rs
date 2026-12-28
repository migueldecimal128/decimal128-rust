// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// d128_parse — IEEE 754-2019 §5.4.2 convertFromDecimalCharacter, strict form.
//
// The (input, result) coverage lives as native Rosetta cases (parse.txt), run
// through both the core and the public-API harness. What remains here is the
// handful of reject cases the space-delimited native grammar cannot carry: an
// operand that IS empty or contains whitespace can't be written as a single
// native token. These pin that the strict parser rejects them (returns None,
// never a NaN-on-error).

use crate::core_::*;

const WHITESPACE_REJECTS: [&str; 3] = [
    "",      // empty string
    "1 ",    // trailing space after a valid number
    "nan 1", // space between the NaN word and its payload
];

#[test]
fn rejects_whitespace_or_empty() {
    for input in WHITESPACE_REJECTS {
        assert!(
            d128_parse(input).is_none(),
            "d128_parse({input:?}) expected to fail (empty/whitespace), but succeeded"
        );
    }
}
