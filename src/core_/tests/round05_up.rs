// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// round05Up_fromTowardZero: the last-digit fix that turns a toward-zero result
// into the round-05up result.

use crate::core_::*;
use crate::primitive::*;

struct DigitCase {
    coeff: i64,
    sign: bool,
    inexact: bool,
    expected_up: bool,
}

// The toward-zero result gains one unit only when it is inexact and its last
// digit is 0 or 5, either sign.
#[rustfmt::skip]
const DIGIT_CASES: &[DigitCase] = &[
    DigitCase { coeff: 0, sign: false, inexact: true, expected_up: true },
    DigitCase { coeff: 5, sign: true, inexact: true, expected_up: true },
    DigitCase { coeff: 10, sign: true, inexact: true, expected_up: true },
    DigitCase { coeff: 15, sign: false, inexact: true, expected_up: true },
    DigitCase { coeff: 1, sign: false, inexact: true, expected_up: false },
    DigitCase { coeff: 4, sign: true, inexact: true, expected_up: false },
    DigitCase { coeff: 6, sign: false, inexact: true, expected_up: false },
    DigitCase { coeff: 9, sign: true, inexact: true, expected_up: false },
    DigitCase { coeff: 0, sign: false, inexact: false, expected_up: false },
    DigitCase { coeff: 5, sign: true, inexact: false, expected_up: false },
    DigitCase { coeff: 10, sign: true, inexact: false, expected_up: false },
    DigitCase { coeff: 15, sign: false, inexact: false, expected_up: false },
    DigitCase { coeff: 1, sign: false, inexact: false, expected_up: false },
    DigitCase { coeff: 4, sign: true, inexact: false, expected_up: false },
    DigitCase { coeff: 6, sign: false, inexact: false, expected_up: false },
    DigitCase { coeff: 9, sign: true, inexact: false, expected_up: false },
];

#[test]
fn round05_up_last_digit() {
    for tc in DIGIT_CASES {
        let t = D128::from_sign_qexp_coeff(tc.sign, -3, fromLoHi_128_64x64(tc.coeff, 0));
        let r = round05Up_fromTowardZero(t, tc.inexact);
        let expected = tc.coeff + if tc.expected_up { 1 } else { 0 };
        let e = D128::from_sign_qexp_coeff(tc.sign, -3, fromLoHi_128_64x64(expected, 0));
        assert!(
            d128_bitwiseEQ(r, e),
            "coeff:{} sign:{} inexact:{}",
            tc.coeff,
            tc.sign,
            tc.inexact
        );
    }
}

struct WideCase {
    dw0: i64,
    dw1: i64,
    multiple_of_5: bool,
}

// The last-digit test reads the whole coefficient (dw1:dw0), not just its low
// word: 2^64 = 1 (mod 5), so the high word changes the answer.
#[rustfmt::skip]
const WIDE_CASES: &[WideCase] = &[
    WideCase { dw0: 0x0_u64 as i64, dw1: 0x1_u64 as i64, multiple_of_5: false }, // 2^64
    WideCase { dw0: 0x4_u64 as i64, dw1: 0x1_u64 as i64, multiple_of_5: true }, // 2^64 + 4
    WideCase { dw0: 0xFFFF_FFFF_FFFF_FFFF_u64 as i64, dw1: 0x0_u64 as i64, multiple_of_5: true }, // 2^64 - 1
    WideCase { dw0: 0x5_u64 as i64, dw1: 0x3_u64 as i64, multiple_of_5: false }, // 3*2^64 + 5
    WideCase { dw0: 0x2_u64 as i64, dw1: 0x3_u64 as i64, multiple_of_5: true }, // 3*2^64 + 2
    WideCase { dw0: 0x35C9_ADC5_DEA0_0000_u64 as i64, dw1: 0x36_u64 as i64, multiple_of_5: true }, // 10^21
    WideCase { dw0: 0x35C9_ADC5_DEA0_0001_u64 as i64, dw1: 0x36_u64 as i64, multiple_of_5: false }, // 10^21 + 1
    WideCase { dw0: 0x378D_8E63_FFFF_FFFB_u64 as i64, dw1: 0x1_ED09_BEAD_87C0_u64 as i64, multiple_of_5: true }, // 10^34 - 5
    WideCase { dw0: 0x378D_8E63_FFFF_FFFF_u64 as i64, dw1: 0x1_ED09_BEAD_87C0_u64 as i64, multiple_of_5: false }, // 10^34 - 1
];

#[test]
fn round05_up_wide_coefficient() {
    for tc in WIDE_CASES {
        let c = fromLoHi_128_64x64(tc.dw0, tc.dw1);
        let t = D128::from_sign_qexp_coeff(false, 0, c);
        let r = round05Up_fromTowardZero(t, true);
        let e = if tc.multiple_of_5 {
            add_128_128x128(c.dw0(), c.dw1(), 1, 0)
        } else {
            c
        };
        assert!(
            d128_bitwiseEQ(r, D128::from_sign_qexp_coeff(false, 0, e)),
            "dw1:{} dw0:{}",
            tc.dw1,
            tc.dw0
        );
    }
}

// Non-finite results pass through, even when inexact.
#[test]
fn round05_up_non_finite() {
    assert!(d128_bitwiseEQ(
        round05Up_fromTowardZero(D128_POS_INFINITY, true),
        D128_POS_INFINITY
    ));
    assert!(d128_bitwiseEQ(
        round05Up_fromTowardZero(D128_QNAN0, true),
        D128_QNAN0
    ));
}
