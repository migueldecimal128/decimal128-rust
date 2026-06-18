// Correctness tests for the Phase-2 wave-2 U256 cluster + length family,
// checked against ground truth (the wave-1-verified pow10 table, native u128/f64
// arithmetic, and multiply/divide round-trips).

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

#[test]
fn pow10_region_b_and_mul_256x64() {
    // Starting from 10^38, multiplying by 10 must walk the whole region-B table
    // (10^39..10^77). Validates both the table transcription and mul_256_256x64.
    let mut acc = U256::from_lo(pow10U128(38).0);
    let mut i: i64 = 0;
    while i <= 38 {
        acc = mul_256_256x64(acc.dw0, acc.dw1, acc.dw2, acc.dw3, 10);
        let expect = u256_of_pow10(39 + i);
        assert!(acc == expect, "10^{} mismatch", 39 + i);
        i += 1;
    }
}

#[test]
fn mul_256_128x128_low_half_matches_wrapping() {
    // Native u128 multiply gives the low 128 bits of the true product.
    let pairs: [(u128, u128); 3] = [
        (
            0x1234_5678_9ABC_DEF0_1122_3344_5566_7788,
            0x9E37_79B9_7F4A_7C15,
        ),
        (u128::MAX, u128::MAX),
        (0xFFFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF),
    ];
    for (x, y) in pairs {
        let r = mul_256_128x128(x as i64, (x >> 64) as i64, y as i64, (y >> 64) as i64);
        assert!(r.lo() == x.wrapping_mul(y), "low half mismatch");
    }
}

#[test]
fn mul_256_128x128_high_half() {
    // 2^120 * 2^120 = 2^240 -> hi half bit 112 set, lo half zero.
    let x = 1u128 << 120;
    let r = mul_256_128x128(x as i64, (x >> 64) as i64, x as i64, (x >> 64) as i64);
    assert!(r.lo() == 0);
    assert!(r.hi() == (1u128 << 112));

    // (2^64-1)^2: full precision, fits in 128 bits.
    let m = 0xFFFF_FFFF_FFFF_FFFFu128;
    let r2 = mul_256_128x128(m as i64, 0, m as i64, 0);
    assert!(r2.lo() == m * m);
    assert!(r2.hi() == 0);
}

#[test]
fn mul_256_256x256_small_and_consistency() {
    // Small product fits in dw0.
    let r = mul_256_256x256(12345, 0, 0, 0, 67890, 0, 0, 0);
    assert!(r.dw0 as u64 == 12345 * 67890 && r.dw1 == 0 && r.dw2 == 0 && r.dw3 == 0);

    // For operands well under 2^96 (no column overflow), 256x256 == 128x128.
    let x = 0xFFFF_FFFF_FFFF_FFFFu128; // ~2^64
    let y = 0x0000_00FF_FFFF_FFFFu128; // ~2^40
    let a = mul_256_256x256(
        x as i64,
        (x >> 64) as i64,
        0,
        0,
        y as i64,
        (y >> 64) as i64,
        0,
        0,
    );
    let b = mul_256_128x128(x as i64, (x >> 64) as i64, y as i64, (y >> 64) as i64);
    assert!(a == b);
}

fn check_div_roundtrip(x: U256, y: u64) {
    let qr = divRem_q256r64_256x64(x.dw0, x.dw1, x.dw2, x.dw3, y as i64);
    let r = qr.remDw0 as u64;
    assert!(r < y || y == 1, "remainder >= divisor (y={y})");
    let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let qy = mul_256_256x64(q.dw0, q.dw1, q.dw2, q.dw3, y as i64);
    let recon = add_256_256x64(qy.dw0, qy.dw1, qy.dw2, qy.dw3, r as i64);
    assert!(recon == x, "div round-trip failed (y={y})");
}

fn check_div_u128(xv: u128, y: u64) {
    let x = U256::from_lo(xv);
    let qr = divRem_q256r64_256x64(x.dw0, x.dw1, x.dw2, x.dw3, y as i64);
    let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    assert!(
        q.lo() == xv / (y as u128) && q.hi() == 0,
        "quotient (y={y})"
    );
    assert!(
        qr.remDw0 as u64 == (xv % (y as u128)) as u64,
        "remainder (y={y})"
    );
}

#[test]
fn div_q256r64_all_branches() {
    // y values spanning every dispatch branch: 1, power-of-two, 16-bit, 32-bit,
    // 33-bit, 64-bit.
    let ys: [u64; 9] = [
        1,
        2,
        64,
        1000,
        0xFFFF,
        100_003,
        0xFFFF_FFFF,
        0x1_0000_0001,
        0x9E37_79B9_7F4A_7C15,
    ];
    let bigs = [u256_of_pow10(77), u256_of_pow10(60), u256_of_pow10(45)];
    let smalls: [u128; 3] = [
        0x1234_5678_9ABC_DEF0_1122_3344_5566_7788,
        u128::MAX,
        0xDEAD_BEEF,
    ];
    for y in ys {
        for b in bigs {
            check_div_roundtrip(b, y);
        }
        for s in smalls {
            check_div_u128(s, y);
        }
    }
}

#[test]
fn add_sub_subabs() {
    // add_256_128x128 carry behavior.
    let x = u128::MAX;
    let y = 1u128;
    let r = add_256_128x128(x as i64, (x >> 64) as i64, y as i64, (y >> 64) as i64);
    assert!(r.lo() == 0 && r.hi() == 1);

    // sub_256_256x256.
    let a = u256_of_pow10(50);
    let b = u256_of_pow10(40);
    let d = sub_256_256x256(a.dw0, a.dw1, a.dw2, a.dw3, b.dw0, b.dw1, b.dw2, b.dw3);
    // (a-b)+b == a
    let back = add_256_256x256(d.dw0, d.dw1, d.dw2, d.dw3, b.dw0, b.dw1, b.dw2, b.dw3);
    assert!(back == a);

    // subAbs: |3 - 7| = 4, swapped.
    let s = subAbs_d128swap_128x128(3, 0, 7, 0);
    assert!(s.swap && s.diff128().0 == 4);
    let s2 = subAbs_d128swap_128x128(7, 0, 3, 0);
    assert!(!s2.swap && s2.diff128().0 == 4);
}

#[test]
fn shifts_match_u128() {
    let v = 0x1234_5678_9ABC_DEF0_1122_3344_5566_7788u128;
    let (d0, d1) = (v as i64, (v >> 64) as i64);
    assert!(shl1_256_256(d0, d1, 0, 0).lo() == v << 1);
    assert!(shr1_256_256(d0, d1, 0, 0).lo() == v >> 1);
    // top bit flows into hi half on a left shift of a full-128 value.
    let top = 1u128 << 127;
    assert!(shl1_256_256(top as i64, (top >> 64) as i64, 0, 0).hi() == 1);
    // shr_256_256 by 64 and by 130.
    let big = u256_of_pow10(70);
    let s64 = shr_256_256(big.dw0, big.dw1, big.dw2, big.dw3, 64);
    assert!(s64.lo() == ((big.hi() << 64) | (big.lo() >> 64)));
    let s130 = shr_256_256(big.dw0, big.dw1, big.dw2, big.dw3, 130);
    assert!(s130.hi() == 0 && s130.lo() == (big.hi() >> 2));
}

#[test]
fn bit_len_and_digit_len() {
    assert!(bitLen_int_128(0, 64) == 71); // 2^70
    assert!(bitLen_int_256(0, 0, 0, 1) == 193); // 2^192
    assert!(digitLen_int_256(0, 0, 0, 0) == 0);

    // digitLen of 10^k is k+1 across the whole table.
    let mut k: i64 = 0;
    while k <= 77 {
        let v = u256_of_pow10(k);
        assert!(
            digitLen_int_256(v.dw0, v.dw1, v.dw2, v.dw3) == k + 1,
            "digitLen 10^{k}"
        );
        if k <= 38 {
            assert!(
                digitLen_int_128(v.dw0, v.dw1) == k + 1,
                "digitLen128 10^{k}"
            );
        }
        k += 1;
    }
}

#[test]
fn double_bridges_roundtrip_power_of_two() {
    let x = U256::from_lo(1u128 << 60);
    let d = u256ToFloorDouble(x);
    assert!(d == (1u64 << 60) as f64);
    assert!(u128FromDouble(d).0 == (1u128 << 60));

    // small integer that fits exactly in a Double.
    assert!(u128FromDouble(u256ToFloorDouble(U256::from_lo(123_456))).0 == 123_456);
}
