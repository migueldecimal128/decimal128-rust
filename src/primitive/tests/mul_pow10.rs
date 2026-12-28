// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// mulPow10 conformance (PrimitiveLayer.md Section 4.4), cross-checked against
// BigInt. A product that fits 256 bits must be exact; one that does not must
// trap (a trap check per trapping case).

use crate::primitive::*;
use crate::test_support::*;

const MAX: i64 = -1;

const X128: [(i64, i64); 6] = [
    (0, 0),
    (1, 0),
    (MAX, 0),
    (MAX, MAX),
    (0x0123_4567_89AB_CDEF, 0x0000_0000_DEAD_BEEF),
    (0, 1),
];

fn mod256() -> BI {
    BI::from(1) << 256
}

#[test]
fn mul_pow10_128_128_wraps_mod2pow128() {
    let mod128 = BI::from(1) << 128;
    for (x0, x1) in X128 {
        for p in 0..=38 {
            let r = mulPow10_128_128(x0, x1, p);
            assert_eq!(
                big128(r.dw0(), r.dw1()),
                (big128(x0, x1) * ten(p)) % &mod128,
                "10^{p}"
            );
        }
    }
}

#[test]
fn mul_pow10_256_128_fit_or_trap() {
    for (x0, x1) in X128 {
        for p in 0..=77 {
            let expected = big128(x0, x1) * ten(p);
            if expected < mod256() {
                assert_eq!(big256v(mulPow10_256_128(x0, x1, p)), expected, "10^{p}");
            } else {
                expect_trap("mulPow10_256_128", || mulPow10_256_128(x0, x1, p));
            }
        }
    }
}

#[test]
fn mul_pow10_256_256_hi_zero_all_paths() {
    // x <= 128 bits: every path here uses an exact multiply, so fit/trap
    // is exact across the full power range.
    for (x0, x1) in X128 {
        for p in 0..=77 {
            let expected = big128(x0, x1) * ten(p);
            if expected < mod256() {
                assert_eq!(
                    big256v(mulPow10_256_256(x0, x1, 0, 0, p)),
                    expected,
                    "10^{p}"
                );
            } else {
                expect_trap("mulPow10_256_256", || mulPow10_256_256(x0, x1, 0, 0, p));
            }
        }
    }
}

#[test]
fn mul_pow10_256_256_wide_x_small_pow_exact() {
    // x > 128 bits, pow <= 38: routes through exact 256x64 / 256x128.
    let wide = [
        U256::new(MAX, MAX, 1, 0),
        U256::new(0x1234, 0x5678, 0x9ABC, 0),
        U256::new(MAX, MAX, MAX, 0),
        U256::new(1, 0, 0, 1),
    ];
    for x in wide {
        for p in 0..=38 {
            let expected = big256v(x) * ten(p);
            let f = || mulPow10_256_256(x.dw0, x.dw1, x.dw2, x.dw3, p);
            if expected < mod256() {
                assert_eq!(big256v(f()), expected, "10^{p}");
            } else {
                expect_trap("mulPow10_256_256", f);
            }
        }
    }
}

#[test]
fn mul_pow10_256_256_wide_x_big_pow_traps() {
    // x > 2^128 and pow in 39..77: the product exceeds 2^256 (x >= 2^131,
    // 10^39 > 2^129), so mulPow10_256_256 must trap.
    let wide = [
        U256::new(0x1234, 0x5678, 0x0000_00AB, 0),
        U256::new(MAX, 0x00FF, 0x000F, 0),
        U256::new(7, 0, 0, 1),
    ];
    for x in wide {
        for p in 39..=77 {
            assert!(big256v(x) * ten(p) >= mod256());
            expect_trap("mulPow10_256_256", || {
                mulPow10_256_256(x.dw0, x.dw1, x.dw2, x.dw3, p)
            });
        }
    }
}
