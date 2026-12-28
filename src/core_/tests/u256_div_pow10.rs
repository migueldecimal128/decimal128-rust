// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::core_::div_256_pow10_q128res;
use crate::primitive::*;
use crate::test_support::*;

struct TC {
    dividend: &'static str,
    pow10: i64,
    quotient: &'static str,
    residue: Residue,
}

#[rustfmt::skip]
const TCS: &[TC] = &[
    TC { dividend: "0", pow10: 0, quotient: "0", residue: RESIDUE_EXACT },
    TC { dividend: "1234", pow10: 0, quotient: "1234", residue: RESIDUE_EXACT },
    TC { dividend: "1230", pow10: 1, quotient: "123", residue: RESIDUE_EXACT },
    TC { dividend: "1231", pow10: 1, quotient: "123", residue: RESIDUE_LT_HALF },
    TC { dividend: "1234", pow10: 1, quotient: "123", residue: RESIDUE_LT_HALF },
    TC { dividend: "1235", pow10: 1, quotient: "123", residue: RESIDUE_HALF },
    TC { dividend: "1236", pow10: 1, quotient: "123", residue: RESIDUE_GT_HALF },
    TC { dividend: "1239", pow10: 1, quotient: "123", residue: RESIDUE_GT_HALF },
    TC { dividend: "1234000", pow10: 3, quotient: "1234", residue: RESIDUE_EXACT },
    TC { dividend: "1234001", pow10: 3, quotient: "1234", residue: RESIDUE_LT_HALF },
    TC { dividend: "1234499", pow10: 3, quotient: "1234", residue: RESIDUE_LT_HALF },
    TC { dividend: "1234500", pow10: 3, quotient: "1234", residue: RESIDUE_HALF },
    TC { dividend: "1234501", pow10: 3, quotient: "1234", residue: RESIDUE_GT_HALF },
    TC { dividend: "1234999", pow10: 3, quotient: "1234", residue: RESIDUE_GT_HALF },
    TC { dividend: "12345678901234567890000000000000000000", pow10: 19, quotient: "1234567890123456789", residue: RESIDUE_EXACT },
    TC { dividend: "12345678901234567890000000000000000001", pow10: 19, quotient: "1234567890123456789", residue: RESIDUE_LT_HALF },
    TC { dividend: "12345678901234567895000000000000000000", pow10: 19, quotient: "1234567890123456789", residue: RESIDUE_HALF },
    TC { dividend: "12345678901234567899999999999999999999", pow10: 19, quotient: "1234567890123456789", residue: RESIDUE_GT_HALF },
    TC { dividend: "1234567890123456789012345678901234567890", pow10: 1, quotient: "123456789012345678901234567890123456789", residue: RESIDUE_EXACT },
    TC { dividend: "1234567890123456789012345678901234567895", pow10: 1, quotient: "123456789012345678901234567890123456789", residue: RESIDUE_HALF },
    TC { dividend: "1234567890123456789012345678901234567899", pow10: 1, quotient: "123456789012345678901234567890123456789", residue: RESIDUE_GT_HALF },
    TC { dividend: "999999999999999999999999999999999999999999999999999999999", pow10: 19, quotient: "99999999999999999999999999999999999999", residue: RESIDUE_GT_HALF },
    TC { dividend: "999999999999999999999999999999999999995000000000000000000", pow10: 19, quotient: "99999999999999999999999999999999999999", residue: RESIDUE_HALF },
    TC { dividend: "999999999999999999999999999999999999990000000000000000000", pow10: 19, quotient: "99999999999999999999999999999999999999", residue: RESIDUE_EXACT },
    TC { dividend: "9999999999999999999999999999999999999999999999999999999999", pow10: 20, quotient: "99999999999999999999999999999999999999", residue: RESIDUE_GT_HALF },
    TC { dividend: "99999999999999999999999999999999999999999999999999999999999999999999999999999", pow10: 39, quotient: "99999999999999999999999999999999999999", residue: RESIDUE_GT_HALF },
    TC { dividend: "99999999999999999999999999999999999999999999999999999999999999999999999999999", pow10: 43, quotient: "9999999999999999999999999999999999", residue: RESIDUE_GT_HALF },
    TC { dividend: "99999999999999999999999999999999995000000000000000000000000000000000000000000", pow10: 43, quotient: "9999999999999999999999999999999999", residue: RESIDUE_HALF },
    TC { dividend: "99999999999999999999999999999999990000000000000000000000000000000000000000000", pow10: 43, quotient: "9999999999999999999999999999999999", residue: RESIDUE_EXACT },
];

#[test]
fn test_u256_div_pow10() {
    for tc in TCS {
        let dividend = u256_of(&tc.dividend.parse::<BI>().unwrap());
        let qr = div_256_pow10_q128res(dividend, tc.pow10);
        let quotient = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1).0;
        assert_eq!(
            quotient.to_string(),
            tc.quotient,
            "quotient mismatch: dividend={} pow10={}",
            tc.dividend,
            tc.pow10
        );
        assert_eq!(
            qr.residue, tc.residue,
            "residue mismatch: dividend={} pow10={}",
            tc.dividend, tc.pow10
        );
    }
}
