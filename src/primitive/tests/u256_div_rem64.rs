// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;
use crate::test_support::*;

struct TC {
    name: &'static str,
    x: [i64; 4],
    y0: u64,
}

#[rustfmt::skip]
const CASES: &[TC] = &[
    TC { name: "y=1, x=0", x: [0, 0, 0, 0], y0: 1 },
    TC { name: "y=1, x=max256", x: [-1, -1, -1, -1], y0: 1 },
    TC { name: "x<2^64, exact", x: [1_000_000, 0, 0, 0], y0: 1_000 },
    TC { name: "x<2^64, with remainder", x: [1_000_007, 0, 0, 0], y0: 1_000 },
    TC { name: "x<2^64, x==y", x: [12345, 0, 0, 0], y0: 12345 },
    TC { name: "x<2^64, x<y", x: [99, 0, 0, 0], y0: 100 },
    TC { name: "x<2^64, x==UInt64.max", x: [-1, 0, 0, 0], y0: 3 },
    TC { name: "pow2 y=2, x even", x: [0xFFFF_FFFF_FFFF_FFFEu64 as i64, 0, 0, 0], y0: 2 },
    TC { name: "pow2 y=2, x odd", x: [0xFFFF_FFFF_FFFF_FFFFu64 as i64, 0, 0, 0], y0: 2 },
    TC { name: "pow2 y=256, x spanning limbs", x: [0xDEAD_BEEF_CAFE_BABEu64 as i64, 0x1234_5678, 0, 0], y0: 256 },
    TC { name: "pow2 y=2^32, full 256", x: [-1, -1, -1, -1], y0: 1 << 32 },
    TC { name: "pow2 y=2^63, x=2^136", x: [0, 1 << 8, 0, 0], y0: 1 << 63 },
    TC { name: "x16 y=3, x=10", x: [10, 0, 0, 0], y0: 3 },
    TC { name: "x16 y=7, x=2^64", x: [0, 1, 0, 0], y0: 7 },
    TC { name: "x16 y=10, x=10^20", x: [0x6BC7_5E2D_6310_0000, 0x5, 0, 0], y0: 10 },
    TC { name: "x16 y=65535 (max 16-bit), x=2^192", x: [0, 0, 0, 1], y0: 0xFFFF },
    TC { name: "x16 y=9999, x=max256", x: [-1, -1, -1, -1], y0: 9_999 },
    TC { name: "x32 y=100003 (prime ~17 bits), x=2^64", x: [0, 1, 0, 0], y0: 100_003 },
    TC { name: "x32 y=2^31-1 (Mersenne), x=2^128-1", x: [-1, -1, 0, 0], y0: 0x7FFF_FFFF },
    TC { name: "x32 y=UInt32.max, x=2^256-2^192", x: [0, 0, 0, -1], y0: 0xFFFF_FFFF },
    TC { name: "x32 y=0xDEAD_BEEF, x=max256", x: [-1, -1, -1, -1], y0: 0xDEAD_BEEF },
    TC { name: "knuth y=2^33, x=2^64", x: [0, 1, 0, 0], y0: 1 << 33 },
    TC { name: "knuth y=2^40-5, x=2^128-ish", x: [0x2345_6789_ABCD_EF01, 0xABCD_EF01u64 as i64, 0, 0], y0: 0xF_FFFF_FFFB },
    TC { name: "knuth y=UInt64.max, x=max256", x: [-1, -1, -1, -1], y0: u64::MAX },
    TC { name: "knuth y=UInt64.max-1, x=max256", x: [-1, -1, -1, -1], y0: u64::MAX - 1 },
    TC { name: "knuth y=10^19, x=max256", x: [-1, -1, -1, -1], y0: 10_000_000_000_000_000_000 },
    TC { name: "knuth y=arbitrary 64-bit, x spanning all limbs", x: [0x4444_4444_4444_4444, 0x3333_3333_3333_3333, 0x2222_2222_2222_2222, 0x1111_1111_1111_1111], y0: 0x9E37_79B9_7F4A_7C15 },
];

#[test]
fn test_case() {
    for tc in CASES {
        let [x0, x1, x2, x3] = tc.x;
        let qr = divRem_q256r64_256x64(x0, x1, x2, x3, tc.y0 as i64);
        let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
        let r = qr.remDw0 as u64;

        // Remainder must be strictly less than the divisor.
        assert!(r < tc.y0, "remainder >= divisor for {}", tc.name);

        // Round-trip invariant: q * y0 + r == x.
        let prod = mul_256_256x64(q.dw0, q.dw1, q.dw2, q.dw3, tc.y0 as i64);
        let reconstructed = add_256_256x64(prod.dw0, prod.dw1, prod.dw2, prod.dw3, r as i64);
        assert!(
            reconstructed == U256::new(x0, x1, x2, x3),
            "round-trip failed for {}",
            tc.name
        );
    }
}

const DIVIDENDS: [[i64; 4]; 10] = [
    [0, 0, 0, 0],
    [12345, 0, 0, 0],
    [-1, 0, 0, 0],
    [0x0123_4567_89AB_CDEF, 0xCAFE, 0, 0],
    [-1, -1, 0, 0],
    [0x1111_2222_3333_4444, 0x5555_6666_7777_8888, 0xABCD, 0],
    [-1, -1, -1, 0],
    [-1, -1, -1, -1],
    [
        0x0123_4567_89AB_CDEF,
        0x89AB_CDEF_0123_4567u64 as i64,
        0xFEDC_BA98_7654_3210u64 as i64,
        0x0011_2233_4455_6677,
    ],
    [1, 0, 0, 1],
];

const DIVISORS: [i64; 16] = [
    1,
    2,
    3,
    7,
    100,
    1024, // tiny / power-of-two
    65521,
    0xFFFF, // < 2^16 (prime, max16)
    0x1_0000,
    1_000_003,
    0xFFFF_FFFB,                     // 2^16 .. < 2^32
    1 << 40,                         // power-of-two > 2^32
    0x1_0000_0007,                   // just over 2^32
    0x8000_0000_0000_0001u64 as i64, // 64-bit, top bit set
    -1,                              // 2^64 - 1
    7_237_005_577_332_262_213,       // a 63-bit prime
];

#[test]
fn div_rem_matches_big_integer_across_all_branches() {
    for x in DIVIDENDS {
        let bx = big256(x[0], x[1], x[2], x[3]);
        for y in DIVISORS {
            let r = divRem_q256r64_256x64(x[0], x[1], x[2], x[3], y);
            assert_eq!(
                big256(r.quotDw0, r.quotDw1, r.quotDw2, r.quotDw3),
                &bx / ubig(y),
                "quot {bx} / {}",
                y as u64
            );
            assert_eq!(ubig(r.remDw0), &bx % ubig(y), "rem {bx} % {}", y as u64);
        }
    }
}

#[test]
fn division_by_zero_traps() {
    expect_trap("256/64 by zero", || divRem_q256r64_256x64(1, 2, 3, 4, 0));
}
