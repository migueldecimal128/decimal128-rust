// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// 128-bit divRem conformance (PrimitiveLayer.md D15), cross-checked against
// BigInt. Divisors span < 2^64 (delegates to 128/64) and >= 2^64 (the
// normalized single-digit path), plus the x < y short-circuit.

use crate::primitive::*;
use crate::test_support::*;

const MAX: i64 = -1;

const LIMBS: [i64; 8] = [
    0,
    1,
    2,
    MAX,
    i64::MIN,
    i64::MAX,
    0x0123_4567_89AB_CDEF,
    0xDEAD_BEEF_CAFE_BABEu64 as i64,
];

#[test]
fn div_rem_128x64_matches_big_integer() {
    let divisors: [i64; 10] = [
        1,
        2,
        3,
        7,
        0xFFFF,
        0xFFFF_FFFB,
        0x1_0000_0007,
        0x8000_0000_0000_0001u64 as i64,
        MAX,
        1 << 40,
    ];
    for x1 in LIMBS {
        for x0 in LIMBS {
            let bx = big128(x0, x1);
            for y in divisors {
                let r = divRem_q128r64_128x64(x0, x1, y);
                assert_eq!(
                    big128(r.quotDw0, r.quotDw1),
                    &bx / ubig(y),
                    "quot {bx} / {}",
                    y as u64
                );
                assert_eq!(ubig(r.remDw0), &bx % ubig(y), "rem {bx} % {}", y as u64);
            }
        }
    }
}

#[test]
fn div_rem_128x128_matches_big_integer() {
    let divisors: [(i64, i64); 9] = [
        (1, 0),
        (7, 0),
        (MAX, 0), // < 2^64
        (0, 1),
        (1, 1),
        (MAX, MAX),                           // >= 2^64
        (0x1, i64::MIN),                      // top bit set, s == 0
        (0xCAFE_BABE, 0x0000_0000_DEAD_BEEF), // mid-range >= 2^64
        (3, 5),
    ];
    for x1 in LIMBS {
        for x0 in LIMBS {
            let bx = big128(x0, x1);
            for (y0, y1) in divisors {
                let by = big128(y0, y1);
                let r = divRem_q128r128_128x128(x0, x1, y0, y1);
                assert_eq!(big128(r.quotDw0, r.quotDw1), &bx / &by, "quot {bx} / {by}");
                assert_eq!(big128(r.remDw0, r.remDw1), &bx % &by, "rem {bx} % {by}");
            }
        }
    }
}

#[test]
fn division_by_zero_traps() {
    expect_trap("128/64 by zero", || divRem_q128r64_128x64(1, 2, 0));
    expect_trap("128/128 by zero", || divRem_q128r128_128x128(1, 2, 0, 0));
}
