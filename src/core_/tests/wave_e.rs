// Tests for the Phase-3 wave-E D38 arithmetic + general division/sqrt.

use crate::core_::*;
use crate::primitive::*;

fn u256_of_pow10(k: i64) -> U256 {
    return if k <= 38 {
        U256::from_lo(pow10U128(k).0)
    } else {
        let i = k - 39;
        U256::new(
            pow10_256_dw0(i),
            pow10_256_dw1(i),
            pow10_256_dw2(i),
            pow10_256_dw3(i),
        )
    };
}

/// Build an integer-valued D38 (coeff at qExp 0).
fn d38_int(sign: bool, v: u128) -> D38 {
    let u = U128(v);
    return D38::from_sign_qexp(sign, 0, u.dw0(), u.dw1());
}

/// Assert a D38 equals (sign, qExp, coeff).
fn assert_d38(z: D38, sign: bool, q_exp: i64, coeff: u128) {
    assert!(d38_signFlag(z) == sign, "sign");
    assert!(d38_qExp(z) == q_exp, "qExp: got {}", d38_qExp(z));
    assert!(d38_u128(z).0 == coeff, "coeff: got {}", d38_u128(z).0);
}

#[test]
fn d38_add_sub_integers() {
    // exact integer arithmetic stays exact at qExp 0.
    assert_d38(d38_add(d38_int(false, 7), d38_int(false, 3)), false, 0, 10);
    // like-magnitude unlike sign: 7 + (-3) = 4.
    assert_d38(d38_add(d38_int(false, 7), d38_int(true, 3)), false, 0, 4);
    // cancellation to zero.
    assert!(d38_isZero(d38_add(d38_int(false, 5), d38_int(true, 5))));
    // subtract.
    assert_d38(
        d38_subtract(d38_int(false, 100), d38_int(false, 58)),
        false,
        0,
        42,
    );
    assert_d38(
        d38_subtract(d38_int(false, 10), d38_int(false, 25)),
        true,
        0,
        15,
    );
}

#[test]
fn d38_add_unaligned_truncation() {
    // 1 + 1e-40: the tiny addend is below precision -> ~1 (10^37 e-37, LT_HALF).
    let a = d38_int(false, 1);
    let b = D38::from_sign_qexp(false, -40, 1, 0);
    let z = d38_add(a, b);
    assert_d38(z, false, -37, pow10U128(37).0);
}

#[test]
fn d38_divide_cases() {
    // 1/3 = 0.333...3 (38 threes) e-38, round-half-even (LT_HALF, no round).
    let z = d38_divide(d38_int(false, 1), d38_int(false, 3));
    assert_d38(z, false, -38, (pow10U128(38).0 - 1) / 3);

    // 6/2 = 3: the 39-digit raw quotient scales back to 3*10^37 e-37.
    let z2 = d38_divide(d38_int(false, 6), d38_int(false, 2));
    assert_d38(z2, false, -37, 3 * pow10U128(37).0);

    // sign: -10 / 4 = -2.5.
    let z3 = d38_divide(d38_int(true, 10), d38_int(false, 4));
    assert!(d38_signFlag(z3));
}

#[test]
fn d38_sqrt_perfect_squares() {
    // sqrt(4) = 2  ->  2*10^37 e-37 (exact).
    assert_d38(d38_sqrt(d38_int(false, 4)), false, -37, 2 * pow10U128(37).0);
    // sqrt(9) = 3.
    assert_d38(d38_sqrt(d38_int(false, 9)), false, -37, 3 * pow10U128(37).0);
    // sqrt(121) = 11  ->  11*10^36 e-36.
    assert_d38(
        d38_sqrt(d38_int(false, 121)),
        false,
        -36,
        11 * pow10U128(36).0,
    );
    // sqrt(0) = 0.
    assert!(d38_isZero(d38_sqrt(d38_int(false, 0))));

    // non-perfect: sqrt(2) squared rounds back to ~2 (sciExp 0, 38 digits).
    let r = d38_sqrt(d38_int(false, 2));
    assert!(d38_digitLen(r) == 38 && !d38_signFlag(r));
    let r2 = d38_multiply(r, r);
    // r2 ~= 2.000...0 or 1.999...9 to 38 digits; magnitude ~ 2.
    let n = d38_toLongOrMin(d38_roundToIntegralTiesToAway(r2));
    assert!(n == 2, "sqrt(2)^2 rounds to {n}");
}

#[test]
fn d38_fma_basic() {
    // 7 * 6 + 8 = 50.
    assert_d38(
        d38_fma(d38_int(false, 7), d38_int(false, 6), d38_int(false, 8)),
        false,
        0,
        50,
    );
    // x*y == 0 -> result is exactly c.
    assert_d38(
        d38_fma(d38_int(false, 0), d38_int(false, 6), d38_int(false, 8)),
        false,
        0,
        8,
    );
    // c == 0 -> rounded product.
    assert_d38(
        d38_fma(d38_int(false, 7), d38_int(false, 6), d38_int(false, 0)),
        false,
        0,
        42,
    );
    // cancellation: fma(7, 6, -42) = 0.
    assert!(d38_isZero(d38_fma(
        d38_int(false, 7),
        d38_int(false, 6),
        d38_int(true, 42)
    )));
}

#[test]
fn d38_round_to_integral_and_tolong() {
    // ties to away.
    assert_d38(
        d38_roundToIntegralTiesToAway(D38::from_sign_qexp(false, -1, 15, 0)),
        false,
        0,
        2,
    );
    assert_d38(
        d38_roundToIntegralTiesToAway(D38::from_sign_qexp(false, -1, 25, 0)),
        false,
        0,
        3,
    );
    assert_d38(
        d38_roundToIntegralTiesToAway(D38::from_sign_qexp(true, -1, 15, 0)),
        true,
        0,
        2,
    );
    // toward negative (floor).
    assert_d38(
        d38_roundToIntegralTowardNegative(D38::from_sign_qexp(false, -1, 15, 0)),
        false,
        0,
        1,
    );
    assert_d38(
        d38_roundToIntegralTowardNegative(D38::from_sign_qexp(true, -1, 15, 0)),
        true,
        0,
        2,
    );

    // toLongOrMin.
    assert!(d38_toLongOrMin(d38_int(false, 42)) == 42);
    assert!(d38_toLongOrMin(d38_int(true, 7)) == -7);
    assert!(d38_toLongOrMin(D38::from_sign_qexp(false, -1, 15, 0)) == i64::MIN); // 1.5 not integral
    assert!(d38_toLongOrMin(D38::from_sign_qexp(false, 2, 5, 0)) == 500); // 5e2
    assert!(d38_toLongOrMin(d38_int(false, 0)) == 0);
}

fn check_u256divrem(x: U256, y: U128) {
    let qr = u256DivRem128(x, y);
    let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let r = fromLoHi_128_64x64(qr.remDw0, qr.remDw1);
    assert!(r.0 < y.0, "remainder >= divisor");
    // q*y + r == x
    let qy = mul_256_256x128(q.dw0, q.dw1, q.dw2, q.dw3, y.dw0(), y.dw1());
    let recon = add_256_256x128(qy.dw0, qy.dw1, qy.dw2, qy.dw3, r.dw0(), r.dw1());
    assert!(recon == x, "u256DivRem128 round-trip");
}

#[test]
fn u256_div_rem_all_paths() {
    let big = u256_of_pow10(57); // 58 digits, > 2^128
    let small = U256::from_lo(0x1234_5678_9ABC_DEF0_1122_3344_5566_7788);
    let y64 = U128(0x9E37_79B9_7F4A_7C15); // < 2^64
    let y128 = U128(99_999_999_999_999_999_999_u128); // 20 nines, > 2^64

    check_u256divrem(small, y64); // x fits 128, 64-bit divisor
    check_u256divrem(small, y128); // x fits 128, 128/128 path
    check_u256divrem(big, y64); // x > 2^128, 64-bit divisor
    check_u256divrem(big, y128); // x > 2^128, 128-bit divisor -> M&G full-quotient
    check_u256divrem(u256_of_pow10(70), y128); // larger M&G case
}

fn xorshift(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    return x;
}

/// Randomized round-trip sweep of the Möller–Granlund divides (q*y + r == x,
/// r < y is an independent oracle). Covers the general divider (full-quotient +
/// the 33–64-bit Alg. 4 arm + 128-bit divisor) and the 2-step hot path.
#[test]
fn u256_div_rem_randomized_roundtrip() {
    let mut s: u64 = 0x9E37_79B9_7F4A_7C15;

    // General divider: random dividend, divisor sometimes <= 64-bit (exercising
    // the 33–64-bit Alg. 4 arm) and sometimes > 2^64 (the full-quotient loop).
    for _ in 0..200_000 {
        let x = U256::new(
            xorshift(&mut s) as i64,
            xorshift(&mut s) as i64,
            xorshift(&mut s) as i64,
            xorshift(&mut s) as i64,
        );
        let y = if (xorshift(&mut s) & 1) == 0 {
            U128((xorshift(&mut s) as u128) | 1) // <= 64-bit divisor (>= 1)
        } else {
            let hi = (xorshift(&mut s) | 1) as u128;
            U128((hi << 64) | (xorshift(&mut s) as u128)) // > 2^64
        };
        check_u256divrem(x, y);
    }

    // 2-step hot path: in-contract x > 2^128, y > 2^64, quotient <= 128 bits
    // (top 128 bits of x reduced mod y).
    let mut checked = 0;
    for _ in 0..200_000 {
        let y_hi = (xorshift(&mut s) | 1) as u128;
        let y = U128((y_hi << 64) | (xorshift(&mut s) as u128)); // > 2^64
        let x_hi_full = ((xorshift(&mut s) as u128) << 64) | (xorshift(&mut s) as u128);
        let x_hi = x_hi_full % y.0; // ensures the top 128 bits < y (quotient <= 128 bits)
        if x_hi == 0 {
            continue; // need x > 2^128
        }
        let x_lo = ((xorshift(&mut s) as u128) << 64) | (xorshift(&mut s) as u128);
        let x = U256::new(
            x_lo as i64,
            (x_lo >> 64) as i64,
            x_hi as i64,
            (x_hi >> 64) as i64,
        );

        let qr = div_256_128_q128r128_mg(x, y);
        let q = U256::new(qr.quotDw0, qr.quotDw1, 0, 0);
        let r = fromLoHi_128_64x64(qr.remDw0, qr.remDw1);
        assert!(r.0 < y.0, "2-step remainder >= divisor");
        let qy = mul_256_256x128(q.dw0, q.dw1, q.dw2, q.dw3, y.dw0(), y.dw1());
        let recon = add_256_256x128(qy.dw0, qy.dw1, qy.dw2, qy.dw3, r.dw0(), r.dw1());
        assert!(recon == x, "2-step round-trip q*y + r != x");
        checked += 1;
    }
    assert!(
        checked > 50_000,
        "too few in-contract 2-step cases: {checked}"
    );
}
