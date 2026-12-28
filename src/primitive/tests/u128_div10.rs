// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;

struct TC {
    name: &'static str,
    n: u128,
    expected_q: u128,
    expected_residue: Residue,
}

const TCS: [TC; 7] = [
    // Move a case to the top to debug it easily
    TC {
        name: "zero",
        n: 0,
        expected_q: 0,
        expected_residue: RESIDUE_EXACT,
    },
    TC {
        name: "small_exact",
        n: 100,
        expected_q: 10,
        expected_residue: RESIDUE_EXACT,
    },
    TC {
        name: "small_ltHalf",
        n: 102,
        expected_q: 10,
        expected_residue: RESIDUE_LT_HALF,
    },
    TC {
        name: "small_half",
        n: 105,
        expected_q: 10,
        expected_residue: RESIDUE_HALF,
    },
    TC {
        name: "small_gtHalf",
        n: 107,
        expected_q: 10,
        expected_residue: RESIDUE_GT_HALF,
    },
    TC {
        name: "uint64_boundary",
        n: u64::MAX as u128,
        expected_q: u64::MAX as u128 / 10,
        expected_residue: RESIDUE_HALF,
    },
    TC {
        name: "uint128_max",
        n: u128::MAX,
        expected_q: u128::MAX / 10,
        expected_residue: RESIDUE_HALF,
    },
];

#[test]
fn test_cases() {
    for tc in &TCS {
        let qr = div1e1_q128res_128_magic(tc.n as i64, (tc.n >> 64) as i64);
        let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1).0;
        assert_eq!(q, tc.expected_q, "quotient mismatch: {}", tc.name);
        assert_eq!(
            qr.residue, tc.expected_residue,
            "residue mismatch: {}",
            tc.name
        );
    }
}
