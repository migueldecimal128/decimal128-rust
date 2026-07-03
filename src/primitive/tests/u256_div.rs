// Primitive-tier tests for the binary-width 256/128 division dispatch
// (`u256DivRem128`) and the Möller–Granlund 2-step hot path
// (`div_256_128_q128r128_mg`). Relocated from the core wave-E suite when the
// divide moved to the Primitive tier (D49). q*y + r == x with r < y is an
// independent oracle.

use crate::primitive::*;

fn u256_of_pow10(k: i64) -> U256 {
    if k <= 38 {
        U256::from_lo(pow10U128(k).0)
    } else {
        let i = k - 39;
        U256::new(
            pow10_256_dw0(i),
            pow10_256_dw1(i),
            pow10_256_dw2(i),
            pow10_256_dw3(i),
        )
    }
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
    x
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
