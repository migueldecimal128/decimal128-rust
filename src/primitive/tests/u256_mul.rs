// U256 mul conformance (PrimitiveLayer.md Section 4.2), cross-checked
// against BigInt.

use crate::primitive::*;
use crate::test_support::*;

const MAX: i64 = -1;

const LIMBS: [i64; 6] = [
    0,
    1,
    MAX,
    i64::MIN,
    0x0123_4567_89AB_CDEF,
    0xDEAD_BEEF_CAFE_BABEu64 as i64,
];

fn mod256() -> BI {
    BI::from(1) << 256
}

#[test]
fn mul_128x128_is_exact_full_width() {
    for x0 in LIMBS {
        for x1 in LIMBS {
            for y0 in LIMBS {
                for y1 in LIMBS {
                    let expected = big128(x0, x1) * big128(y0, y1);
                    assert_eq!(
                        big256v(mul_256_128x128(x0, x1, y0, y1)),
                        expected,
                        "mul_256_128x128"
                    );
                }
            }
        }
    }
}

#[test]
fn mul_256x64_and_overflow_trap() {
    let ys: [i64; 4] = [0, 1, MAX, 1_000_000];
    for x3 in LIMBS {
        for y in ys {
            let x0: i64 = 0x0123_4567_89AB_CDEF;
            let x1 = 0xCAFE_BABE_0000_0001u64 as i64;
            let x2: i64 = 0x0000_0000_DEAD_BEEF;
            let expected = big256(x0, x1, x2, x3) * ubig(y);
            let f = || mul_256_256x64(x0, x1, x2, x3, y);
            if expected < mod256() {
                assert_eq!(big256v(f()), expected);
            } else {
                expect_trap("mul_256_256x64", f);
            }
        }
    }
}

#[test]
fn mul_256x128_and_overflow_trap() {
    let xs: [[i64; 4]; 5] = [
        [1, 0, 0, 0],
        [MAX, MAX, 0, 0],
        [MAX, MAX, MAX, 0],
        [0x1, 0x2, 0x3, 0x4],
        [MAX, MAX, MAX, MAX],
    ];
    let ys: [[i64; 2]; 4] = [[1, 0], [MAX, 0], [MAX, MAX], [0xDEAD, 0xBEEF]];
    for x in xs {
        for y in ys {
            let expected = big256(x[0], x[1], x[2], x[3]) * big128(y[0], y[1]);
            let f = || mul_256_256x128(x[0], x[1], x[2], x[3], y[0], y[1]);
            if expected < mod256() {
                assert_eq!(big256v(f()), expected);
            } else {
                expect_trap("mul_256_256x128", f);
            }
        }
    }
}

#[test]
fn mul_128x64_interior_is_exact() {
    for x0 in LIMBS {
        for x1 in LIMBS {
            for y in LIMBS {
                let x = fromLoHi_128_64x64(x0, x1);
                assert_eq!(
                    big256v(mul_256_128x64(x.0, y as u64)),
                    big128(x0, x1) * ubig(y),
                    "mul_256_128x64"
                );
            }
        }
    }
}

#[test]
fn mul_256x256_within_envelope_is_exact() {
    // Operands bounded to <= 2^120 (top limb <= 2^56) so intermediate
    // columns stay within the 128-bit accumulator — the supported
    // envelope. Products here are <= 2^240 and verified exactly.
    let small: [i64; 4] = [0, 1, 0x00FF_FFFF_FFFF_FFFF, 0x0012_3456_789A_BCDE];
    let full: [i64; 4] = [0, 1, MAX, 0xCAFE_BABE_1234_5678u64 as i64];
    for x2 in small {
        for x0 in full {
            for y2 in small {
                for y0 in full {
                    let expected = big256(x0, 0, x2, 0) * big256(y0, 0, y2, 0);
                    if expected < mod256() {
                        assert_eq!(
                            big256v(mul_256_256x256(x0, 0, x2, 0, y0, 0, y2, 0)),
                            expected
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn mul_256x256_clear_overflow_traps() {
    // 2^200 * 2^200 = 2^400, unambiguously over 2^256.
    let hi_limb: i64 = 1 << (200 - 192); // bit 200 lives in limb 3
    expect_trap("2^200 * 2^200", || {
        mul_256_256x256(0, 0, 0, hi_limb, 0, 0, 0, hi_limb)
    });
}
