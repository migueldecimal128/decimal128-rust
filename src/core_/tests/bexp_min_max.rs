// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Exhaustively verifies that calcBExpMin / calcBExpMax match the true
// floor/ceil values computed via f64 arithmetic, for every combination
// of bitLen in 0...255 and qExp in -7000...7000, and that the resulting
// interval width is always 0 or 1.

use crate::core_::*;

const LOG2_10_DOUBLE: f64 = core::f64::consts::LOG2_10;

fn true_bexp_min(bit_len: i64, q_exp: i64) -> i64 {
    if bit_len == 0 {
        return 0;
    }
    let x = (bit_len - 1) as f64 + q_exp as f64 * LOG2_10_DOUBLE;
    x.floor() as i64
}

fn true_bexp_max(bit_len: i64, q_exp: i64) -> i64 {
    if bit_len == 0 {
        return 0;
    }
    let x = bit_len as f64 + q_exp as f64 * LOG2_10_DOUBLE;
    x.ceil() as i64 - 1
}

// 256 x 14,001 cases.
#[test]
fn exhaustive() {
    for bit_len in 0..=255 {
        for q_exp in -7000..=7000 {
            let min1 = calcBExpMin(bit_len, q_exp);
            let max1 = calcBExpMax(bit_len, q_exp);
            assert_eq!(
                min1,
                true_bexp_min(bit_len, q_exp),
                "bExpMin mismatch at bitLen={bit_len} qExp={q_exp}"
            );
            assert_eq!(
                max1,
                true_bexp_max(bit_len, q_exp),
                "bExpMax mismatch at bitLen={bit_len} qExp={q_exp}"
            );
            let delta = max1 - min1;
            assert!(
                (0..=1).contains(&delta),
                "delta out of range at bitLen={bit_len} qExp={q_exp}: {delta}"
            );
        }
    }
}
