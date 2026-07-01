// Tests for the Phase-3 wave-C divPow10 dispatch. Each dividend is built FROM a
// known quotient and remainder (x = qk * 10^p + r); the dispatch must recover qk
// and classify the residue of r. The 128-bit sweep covers every dispatch branch
// (magic p=1, Barrett 2..13, direct 14..19, RRMP10 20..37).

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

#[test]
fn div_128_pow10_all_branches() {
    // d = digitLen of dividend, p = pow10 (1..d-1).
    let mut d: i64 = 2;
    while d <= 38 {
        let mut p: i64 = 1;
        while p < d {
            let qk: u128 = 10u128.pow((d - p - 1) as u32) + 1;
            let divp: u128 = 10u128.pow(p as u32);
            let half: u128 = 5 * 10u128.pow((p - 1) as u32);
            let cases: [(u128, i64); 4] = [(0, 0), (1, 1), (half, 2), (half + 1, 3)];
            for (r, exp) in cases {
                let x = qk * divp + r;
                let qr = div_128_pow10_q128res(U128(x), p);
                let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1).0;
                assert!(q == qk, "div128 d={d} p={p}: quotient");
                assert!(qr.residue == exp, "div128 d={d} p={p}: residue {exp}");
            }
            p += 1;
        }
        d += 1;
    }
}

#[test]
fn div_128_pow10_checked_edges() {
    let x = U128(12_345_678_901_234_567_890_u128); // 20 digits
    let d = digitLen_int_128(x.dw0(), x.dw1());
    assert!(d == 20);
    // pow10 == 0: exact identity.
    let q0 = div_128_pow10_checked_q128res(x, 0);
    assert!(q0.quotDw0 == x.dw0() && q0.quotDw1 == x.dw1() && q0.residue == 0);
    // pow10 > digitLen: quotient 0, LT_HALF (since digitLen > 0).
    let qg = div_128_pow10_checked_q128res(x, 30);
    assert!(qg.quotDw0 == 0 && qg.quotDw1 == 0 && qg.residue == 1);
    // pow10 == digitLen: quotient 0, decade residue. x ~ 1.23e19, well below
    // half of 10^20 (5e19) -> LT_HALF.
    let qe = div_128_pow10_checked_q128res(x, d);
    assert!(qe.quotDw0 == 0 && qe.quotDw1 == 0 && qe.residue == 1);
}

fn check_div256_q128(d: i64, p: i64) {
    let qk: u128 = 10u128.pow((d - p - 1) as u32) + 1;
    let base = mulPow10_256_256(qk as i64, (qk >> 64) as i64, 0, 0, p);
    let half = mulPow10_256_256(5, 0, 0, 0, p - 1);
    let half1 = add_256_256x64(half.dw0, half.dw1, half.dw2, half.dw3, 1);
    let cases: [(U256, i64); 3] = [(U256::zero(), 0), (half, 2), (half1, 3)];
    for (r, exp) in cases {
        let x = add_256_256x256(
            base.dw0, base.dw1, base.dw2, base.dw3, r.dw0, r.dw1, r.dw2, r.dw3,
        );
        let qr = div_256_pow10_q128res(x, p);
        let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1).0;
        assert!(q == qk, "div256_q128 d={d} p={p}: quotient");
        assert!(qr.residue == exp, "div256_q128 d={d} p={p}: residue {exp}");
    }
}

#[test]
fn div_256_pow10_q128res_cases() {
    // (d, p) with d-p <= 38 so the quotient fits 128 bits; covers Barrett
    // (p<=13) and the Barrett chunk loop (p>13).
    check_div256_q128(45, 7);
    check_div256_q128(50, 13);
    check_div256_q128(50, 12);
    check_div256_q128(60, 22);
    check_div256_q128(77, 43);
    check_div256_q128(77, 39);
}

#[test]
fn div_256_pow10_q256res_wide_quotient() {
    // Quotient wider than 128 bits (67 digits): exercises the q256 chunk loop.
    let qk256 = add_256_256x64(
        u256_of_pow10(66).dw0,
        u256_of_pow10(66).dw1,
        u256_of_pow10(66).dw2,
        u256_of_pow10(66).dw3,
        1,
    ); // 10^66 + 1
    let base = mulPow10_256_256(qk256.dw0, qk256.dw1, qk256.dw2, qk256.dw3, 10);
    let half = mulPow10_256_256(5, 0, 0, 0, 9); // 5*10^9 = 10^10 / 2

    let qr0 = div_256_pow10_q256res(base, 10);
    let q0 = U256::new(qr0.quotDw0, qr0.quotDw1, qr0.quotDw2, qr0.quotDw3);
    assert!(q0 == qk256 && qr0.residue == 0);

    let x = add_256_256x256(
        base.dw0, base.dw1, base.dw2, base.dw3, half.dw0, half.dw1, half.dw2, half.dw3,
    );
    let qr1 = div_256_pow10_q256res(x, 10);
    let q1 = U256::new(qr1.quotDw0, qr1.quotDw1, qr1.quotDw2, qr1.quotDw3);
    assert!(q1 == qk256 && qr1.residue == 2);
}

#[test]
fn div_256_pow10_checked_edges() {
    let x = u256_of_pow10(50); // 51 digits
    let q0 = div_256_pow10_checked_q256res(x, 0);
    assert!(
        q0.quotDw0 == x.dw0 && q0.quotDw3 == x.dw3 && q0.residue == 0,
        "pow10 0 identity"
    );
    let qg = div_256_pow10_checked_q256res(x, 60);
    assert!(
        qg.quotDw0 == 0 && qg.quotDw3 == 0 && qg.residue == 1,
        "pow10 > digitLen -> LT_HALF"
    );
}
