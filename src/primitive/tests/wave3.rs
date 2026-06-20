// Correctness tests for the Phase-2 wave-3 mulPow10 / divPow10 kernels, checked
// against ground truth (the verified pow10 table, native u128 div/rem, the
// Barrett-vs-direct cross-check, and multiply/divide round-trips).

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

fn expected_residue(rem: u128, div: u128) -> i64 {
    if rem == 0 {
        0
    } else {
        let d2 = rem * 2;
        1 + (d2 >= div) as i64 + (d2 > div) as i64
    }
}

#[test]
fn mul_pow10_256_128_builds_table() {
    // 1 * 10^p == 10^p for the whole table (validates mul + tables).
    let mut p: i64 = 0;
    while p <= 77 {
        assert!(mulPow10_256_128_or_256(1, p) == u256_of_pow10(p), "10^{p}");
        p += 1;
    }
}

fn mulPow10_256_128_or_256(xlo: i64, p: i64) -> U256 {
    // 256_128 only covers p<=77 with a 128-bit multiplicand; fine for x=1.
    mulPow10_256_128(xlo, 0, p)
}

#[test]
fn mul_pow10_256_256_exponent_addition() {
    // 10^a * 10^b == 10^(a+b) across all dispatch branches.
    let mut a: i64 = 0;
    while a <= 77 {
        let mut b: i64 = 0;
        while a + b <= 77 {
            let x = u256_of_pow10(a);
            let got = mulPow10_256_256(x.dw0, x.dw1, x.dw2, x.dw3, b);
            assert!(got == u256_of_pow10(a + b), "10^{a} * 10^{b}");
            b += 1;
        }
        a += 1;
    }
}

#[test]
fn mul_pow10_128_128_low_half() {
    let xs: [u128; 3] = [0, 7, 0x1234_5678_9ABC_DEF0_1122_3344_5566_7788];
    let mut p: i64 = 0;
    while p <= 19 {
        let pw = pow10U128(p).0;
        for x in xs {
            let r = mulPow10_128_128(x as i64, (x >> 64) as i64, p);
            assert!(r.0 == x.wrapping_mul(pw), "mulPow10_128_128 p={p}");
        }
        p += 1;
    }
}

#[test]
fn fused_mul_pow10_add() {
    // 123 * 10^2 + 45 == 12345.
    let r = fusedMulPow10Add_256_256x64(U256::from_lo(123), 2, 45);
    assert!(r == U256::from_lo(12345));
    // 10^a * 10^b + add == 10^(a+b) + add (fits well under 77 digits).
    let x = u256_of_pow10(20);
    let r2 = fusedMulPow10Add_256_256x64(x, 19, 7);
    let expect = add_256_256x64(
        u256_of_pow10(39).dw0,
        u256_of_pow10(39).dw1,
        u256_of_pow10(39).dw2,
        u256_of_pow10(39).dw3,
        7,
    );
    assert!(r2 == expect);
}

#[test]
fn div_magic_by_10() {
    let xs: [u128; 6] = [0, 5, 12345, 12340, 12347, u128::MAX];
    for x in xs {
        let res = div1e1_q128res_128_magic(x as i64, (x >> 64) as i64);
        let q = fromLoHi_128_64x64(res.quotDw0, res.quotDw1).0;
        assert!(q == x / 10, "div1e1 quot");
        assert!(
            res.residue == expected_residue(x % 10, 10),
            "div1e1 residue"
        );
    }
}

#[test]
fn barrett_step_single() {
    let dws: [u64; 4] = [0, 7, 0x1234_5678_9ABC_DEF0, u64::MAX];
    let mut pow5: i64 = 1;
    while pow5 <= BARRETT_POW10_MAX {
        let denom = pow5_64(pow5);
        let mu = BARRETT_POW5_MU[pow5 as usize] as i64;
        let d = denom as u64;
        for dw in dws {
            let qr = divRem_q64r64_64x64x64_mu_barrettStep(dw as i64, denom, mu);
            assert!(qr.quotDw0 as u64 == dw / d, "bstep q pow5={pow5}");
            assert!(qr.remDw0 as u64 == dw % d, "bstep r pow5={pow5}");
        }
        pow5 += 1;
    }
}

#[test]
fn barrett_128_vs_native() {
    let xs: [u128; 4] = [0, 999, 0x1234_5678_9ABC_DEF0_1122_3344_5566_7788, u128::MAX];
    let mut p: i64 = 1;
    while p <= BARRETT_POW10_MAX {
        let div = pow10U128(p).0;
        for x in xs {
            let qr = divPow10_q128r64_128_barrett(x as i64, (x >> 64) as i64, p);
            let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1).0;
            assert!(q == x / div, "barrett128 q p={p}");
            assert!(qr.remDw0 as u64 as u128 == x % div, "barrett128 r p={p}");
        }
        p += 1;
    }
}

#[test]
fn barrett_256_roundtrip_and_table() {
    let xs = [
        u256_of_pow10(77),
        u256_of_pow10(60),
        u256_of_pow10(40),
        U256::from_hi_lo(0x1234_5678, 0x9ABC_DEF0_1122_3344_5566_7788_99AA_BBCC),
    ];
    let mut p: i64 = 1;
    while p <= BARRETT_POW10_MAX {
        let div = pow10U128(p).0;
        for x in xs {
            let qr = divPow10_q256r64_256_barrett(x.dw0, x.dw1, x.dw2, x.dw3, p);
            assert!((qr.remDw0 as u64 as u128) < div, "r<div p={p}");
            let qy = mulPow10_256_256(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3, p);
            let recon = add_256_256x64(qy.dw0, qy.dw1, qy.dw2, qy.dw3, qr.remDw0);
            assert!(recon == x, "barrett256 roundtrip p={p}");
        }
        p += 1;
    }
    // 10^k / 10^p == 10^(k-p), remainder 0.
    let k = 50;
    let x = u256_of_pow10(k);
    let qr = divPow10_q256r64_256_barrett(x.dw0, x.dw1, x.dw2, x.dw3, 13);
    assert!(qr.remDw0 == 0);
    let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    assert!(q == u256_of_pow10(k - 13));
}

#[test]
fn divpow10_residue_barrett_vs_recipmul_and_native() {
    let xs: [u128; 4] = [
        0,
        12345,
        0xABCD_EF01_2345_6789_9876_5432_10FE_DCBAu128,
        u128::MAX,
    ];
    // p in 1..=13: barrett and recipmul must agree, and match native residue.
    let mut p: i64 = 1;
    while p <= BARRETT_POW10_MAX {
        let div = pow10U128(p).0;
        for x in xs {
            let b = divPow10_q128res_128_barrett(x as i64, (x >> 64) as i64, p);
            let d = divPow10_q128res_128_recipmul(x as i64, (x >> 64) as i64, p);
            let q = fromLoHi_128_64x64(b.quotDw0, b.quotDw1).0;
            assert!(q == x / div, "res128 q p={p}");
            assert!(
                b.residue == expected_residue(x % div, div),
                "res128 residue p={p}"
            );
            assert!(
                b.quotDw0 == d.quotDw0 && b.quotDw1 == d.quotDw1 && b.residue == d.residue,
                "barrett vs recipmul p={p}"
            );
        }
        p += 1;
    }
    // recipmul alone for the higher powers (14..=38).
    let mut p2: i64 = 14;
    while p2 <= 38 {
        let div = pow10U128(p2).0;
        for x in xs {
            let d = divPow10_q128res_128_recipmul(x as i64, (x >> 64) as i64, p2);
            let q = fromLoHi_128_64x64(d.quotDw0, d.quotDw1).0;
            assert!(q == x / div, "recipmul q p={p2}");
            assert!(
                d.residue == expected_residue(x % div, div),
                "recipmul residue p={p2}"
            );
        }
        p2 += 1;
    }
}

#[test]
fn divpow10_q256res_and_q128res_256() {
    // 256-bit dividend, 256-bit quotient + residue.
    let x = u256_of_pow10(60);
    let p = 7;
    let res = divPow10_q256res_256_barrett(x.dw0, x.dw1, x.dw2, x.dw3, p);
    let q = U256::new(res.quotDw0, res.quotDw1, res.quotDw2, res.quotDw3);
    assert!(q == u256_of_pow10(53) && res.residue == 0);

    // 256-bit dividend whose quotient fits U128.
    let x2 = U256::from_lo(0x1234_5678_9ABC_DEF0_1122_3344_5566_7788);
    let div = pow10U128(5).0;
    let res2 = divPow10_q128res_256_barrett(x2.dw0, x2.dw1, x2.dw2, x2.dw3, 5);
    let q2 = fromLoHi_128_64x64(res2.quotDw0, res2.quotDw1).0;
    assert!(q2 == x2.lo() / div);
    assert!(res2.residue == expected_residue(x2.lo() % div, div));
}
