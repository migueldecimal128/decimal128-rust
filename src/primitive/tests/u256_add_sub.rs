// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// U256 add/sub/subAbs conformance (PrimitiveLayer.md Section 4.2),
// cross-checked against BigInt. Trapping ops are checked both for the in-range
// result and for the overflow/underflow abort (a trap check per trapping case).

use crate::primitive::*;
use crate::test_support::*;

const MAX: i64 = -1;
const BIT63: i64 = i64::MIN;

fn mod256() -> BI {
    BI::from(1) << 256
}

fn s() -> [U256; 8] {
    [
        U256::new(0, 0, 0, 0),
        U256::new(1, 0, 0, 0),
        U256::new(MAX, 0, 0, 0),
        U256::new(MAX, MAX, 0, 0),
        U256::new(MAX, MAX, MAX, 0),
        U256::new(MAX, MAX, MAX, MAX),
        U256::new(
            0x0123_4567_89AB_CDEF,
            0x89AB_CDEF_0123_4567u64 as i64,
            0xDEAD_BEEF_CAFE_BABEu64 as i64,
            1,
        ),
        U256::new(BIT63, BIT63, BIT63, BIT63),
    ]
}

#[test]
fn add_256x256_and_overflow_trap() {
    for x in s() {
        for y in s() {
            let expected = big256v(x) + big256v(y);
            let f = || add_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1, y.dw2, y.dw3);
            if expected < mod256() {
                assert_eq!(big256v(f()), expected);
            } else {
                expect_trap("add_256_256x256", f);
            }
        }
    }
}

#[test]
fn add_256x128_and_overflow_trap() {
    for x in s() {
        for y in s() {
            let expected = big256v(x) + big128(y.dw0, y.dw1);
            let f = || add_256_256x128(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1);
            if expected < mod256() {
                assert_eq!(big256v(f()), expected);
            } else {
                expect_trap("add_256_256x128", f);
            }
        }
    }
}

#[test]
fn add_256x64_and_overflow_trap() {
    let ys: [i64; 4] = [0, 1, MAX, BIT63];
    for x in s() {
        for y in ys {
            let expected = big256v(x) + ubig(y);
            let f = || add_256_256x64(x.dw0, x.dw1, x.dw2, x.dw3, y);
            if expected < mod256() {
                assert_eq!(big256v(f()), expected);
            } else {
                expect_trap("add_256_256x64", f);
            }
        }
    }
}

#[test]
fn add_128x128_never_overflows() {
    for x in s() {
        for y in s() {
            let expected = big128(x.dw0, x.dw1) + big128(y.dw0, y.dw1);
            assert_eq!(
                big256v(add_256_128x128(x.dw0, x.dw1, y.dw0, y.dw1)),
                expected
            );
        }
    }
}

#[test]
fn sub_256x256_and_underflow_trap() {
    for x in s() {
        for y in s() {
            let (bx, by) = (big256v(x), big256v(y));
            let f = || sub_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1, y.dw2, y.dw3);
            if bx >= by {
                assert_eq!(big256v(f()), bx - by);
            } else {
                expect_trap("sub_256_256x256", f);
            }
        }
    }
}

#[test]
fn sub_abs_256x256_abs_and_swap() {
    for x in s() {
        for y in s() {
            let (bx, by) = (big256v(x), big256v(y));
            let d = subAbs_d256swap_256x256(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1, y.dw2, y.dw3);
            let abs_diff = if bx >= by { &bx - &by } else { &by - &bx };
            assert_eq!(big256(d.diffDw0, d.diffDw1, d.diffDw2, d.diffDw3), abs_diff);
            assert_eq!(d.swap, by > bx);
        }
    }
}

#[test]
fn sub_abs_256x128_abs_and_swap() {
    for x in s() {
        for y in s() {
            let (bx, by) = (big256v(x), big128(y.dw0, y.dw1));
            let d = subAbs_d256swap_256x128(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1);
            let abs_diff = if bx >= by { &bx - &by } else { &by - &bx };
            assert_eq!(big256(d.diffDw0, d.diffDw1, d.diffDw2, d.diffDw3), abs_diff);
            assert_eq!(d.swap, by > bx);
        }
    }
}
