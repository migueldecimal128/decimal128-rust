// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::core_::*;
use crate::primitive::*;
use crate::test_support::*;

struct TC {
    tag: &'static str,
    sign: bool,
    q_exp_in: i64,
    str256: &'static str,
    residue_in: Residue,
    rounding: Round,
    expected: &'static str,
}

#[rustfmt::skip]
const TCS: &[TC] = &[
    TC { tag: "delegate_one_e1", sign: false, q_exp_in: 1, str256: "1", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1E+1" },
    TC { tag: "delegate_max34", sign: false, q_exp_in: 0, str256: "1234567890123456789012345678901234", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1234567890123456789012345678901234E+0" },
    TC { tag: "delegate_38digit_trunc", sign: false, q_exp_in: 0, str256: "12345678901234567890123456789012345678", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1234567890123456789012345678901235E+4" },
    TC { tag: "trunc_5_exact", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E+5" },
    TC { tag: "trunc_half_even", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000050000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E+5" },
    TC { tag: "trunc_half_odd", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000150000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000002E+5" },
    TC { tag: "trunc_lthalf", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000000001", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E+5" },
    TC { tag: "trunc_gthalf", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000070000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000001E+5" },
    TC { tag: "trunc_half_tta", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000050000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_AWAY, expected: "1000000000000000000000000000000001E+5" },
    TC { tag: "trunc_gthalf_tz", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000070000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_ZERO, expected: "1000000000000000000000000000000000E+5" },
    TC { tag: "trunc_merge_inbound_gthalf", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_GT_HALF, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E+5" },
    TC { tag: "trunc_merge_half_half", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000050000", residue_in: RESIDUE_HALF, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000001E+5" },
    TC { tag: "trunc_merge_half_lthalf", sign: false, q_exp_in: 0, str256: "100000000000000000000000000000000050000", residue_in: RESIDUE_LT_HALF, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000001E+5" },
    TC { tag: "trunc_50digit", sign: false, q_exp_in: 0, str256: "12345678901234567890123456789012345678901234567890", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1234567890123456789012345678901235E+16" },
    TC { tag: "trunc_77digit_max", sign: false, q_exp_in: 0, str256: "99999999999999999999999999999999999999999999999999999999999999999999999999999", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E+44" },
    TC { tag: "rollover_via_trunc_gthalf", sign: false, q_exp_in: 0, str256: "999999999999999999999999999999999999999", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E+6" },
    TC { tag: "rollover_40digit", sign: false, q_exp_in: 0, str256: "9999999999999999999999999999999999999999", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E+7" },
    TC { tag: "overflow_39digit_tte", sign: false, q_exp_in: 6111, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "Infinity" },
    TC { tag: "overflow_39digit_neg_tte", sign: true, q_exp_in: 6111, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "-Infinity" },
    TC { tag: "overflow_39digit_tz", sign: false, q_exp_in: 6111, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_ZERO, expected: "9999999999999999999999999999999999E+6111" },
    TC { tag: "overflow_39digit_tp_pos", sign: false, q_exp_in: 6111, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_POSITIVE, expected: "Infinity" },
    TC { tag: "overflow_39digit_tp_neg", sign: true, q_exp_in: 6111, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_POSITIVE, expected: "-9999999999999999999999999999999999E+6111" },
    TC { tag: "overflow_39digit_tn_pos", sign: false, q_exp_in: 6111, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_NEGATIVE, expected: "9999999999999999999999999999999999E+6111" },
    TC { tag: "overflow_39digit_tn_neg", sign: true, q_exp_in: 6111, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_NEGATIVE, expected: "-Infinity" },
    TC { tag: "overflow_via_rollover", sign: false, q_exp_in: 6106, str256: "999999999999999999999999999999999999999", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "Infinity" },
    TC { tag: "underflow_39digit_subnormal", sign: false, q_exp_in: -6216, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "0E-6176" },
    TC { tag: "underflow_at_qtiny", sign: false, q_exp_in: -6181, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "1000000000000000000000000000000000E-6176" },
    TC { tag: "underflow_40digit", sign: false, q_exp_in: -6217, str256: "1000000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "0E-6176" },
    TC { tag: "swamped_39digit", sign: false, q_exp_in: -7000, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_EVEN, expected: "0E-6176" },
    TC { tag: "swamped_39digit_tta", sign: false, q_exp_in: -7000, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TIES_TO_AWAY, expected: "0E-6176" },
    TC { tag: "swamped_39digit_tp_pos", sign: false, q_exp_in: -7000, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_POSITIVE, expected: "1E-6176" },
    TC { tag: "swamped_39digit_tn_pos", sign: false, q_exp_in: -7000, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_NEGATIVE, expected: "0E-6176" },
    TC { tag: "swamped_39digit_tp_neg", sign: true, q_exp_in: -7000, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_POSITIVE, expected: "-0E-6176" },
    TC { tag: "swamped_39digit_tn_neg", sign: true, q_exp_in: -7000, str256: "100000000000000000000000000000000000000", residue_in: RESIDUE_EXACT, rounding: Round::ROUND_TOWARD_NEGATIVE, expected: "-1E-6176" },
];

#[test]
fn test_round_and_finalize256() {
    for tc in TCS {
        let u256 = u256_of(&tc.str256.replace('_', "").parse::<BI>().unwrap());
        let result =
            finalize_256_ctxnull(tc.sign, tc.q_exp_in, u256, tc.residue_in, tc.rounding, None);
        let actual = d128_format(result, FORMAT_COEFFICIENT_QEXP);
        assert_eq!(actual, tc.expected, "{}", tc.tag);

        if tc.rounding != Round::ROUND_TIES_TO_EVEN {
            continue;
        }

        let quiet_result = finalize_256_ctxnull(
            tc.sign,
            tc.q_exp_in,
            u256,
            tc.residue_in,
            Round::ROUND_TIES_TO_EVEN,
            None,
        );
        let quiet_actual = d128_format(quiet_result, FORMAT_COEFFICIENT_QEXP);
        assert_eq!(quiet_actual, tc.expected, "{} (quiet)", tc.tag);
    }
}
