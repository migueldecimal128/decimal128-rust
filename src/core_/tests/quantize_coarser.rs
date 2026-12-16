// quantize to a coarser quantum: the RECIP10_128 table and divPow10Recip_128
// against big integers, and d128_quantize_rnd_ctxnull (its exact-division path)
// against the general body, bit for bit with the same flags, in every direction
// but Round05Up, with a context and without. Coefficients of 0 to 34 digits, with
// ties and runs of nines and zeros below the cut made likely, at exponents near
// zero and near both ends.

use crate::core_::*;
use crate::primitive::*;
use crate::test_support::{BI, SplitMix64};

fn big_u128(v: u128) -> BI {
    BI::from(v)
}

#[test]
fn recip10_table() {
    let max: BI = (BI::from(1) << 128) - 1;
    for k in 0..=38u32 {
        let want = &max / BI::from(10).pow(k);
        assert_eq!(big_u128(RECIP10_128[k as usize]), want, "k={k}");
    }
}

#[test]
fn div_pow10_recip128() {
    let mut rng = SplitMix64(0x0123_4567_89AB_CDEF);
    let max: BI = (BI::from(1) << 128) - 1;
    for k in 0..=38usize {
        let p = BI::from(10).pow(k as u32);
        let check = |c: &BI| {
            if *c < BI::from(0) || c > &max {
                return;
            }
            let v: u128 = c.try_into().unwrap();
            let (q0, q1, r0, r1) = divPow10Recip_128(v as u64, (v >> 64) as u64, k);
            let q = ((q1 as u128) << 64) | q0 as u128;
            let r = ((r1 as u128) << 64) | r0 as u128;
            let (wq, wr) = (c / &p, c % &p);
            assert!(
                big_u128(q) == wq && big_u128(r) == wr,
                "k={k} c={c}: got q={q} r={r}, want q={wq} r={wr}"
            );
        };
        for _ in 0..20000 {
            let c = BI::from(rng.next_u128() >> rng.range(0, 127));
            check(&c);
            // on either side of a multiple of 10^k
            let m = (&c / &p) * &p;
            for dlt in [-1i64, 0, 1] {
                check(&(&m + dlt));
            }
        }
        check(&max);
    }
}

// A coefficient of 0 to 34 digits, with ties and runs of nines and zeros below
// the cut made likely.
fn random_coeff(rng: &mut SplitMix64) -> u128 {
    let n = rng.range(0, 34);
    let mut c: u128 = 0;
    for _ in 0..n {
        let digit = match rng.range(0, 3) {
            0 => 0,
            1 => 9,
            2 => 5,
            _ => rng.range(0, 9) as u128,
        };
        c = c * 10 + digit;
    }
    c
}

fn pack(sign: bool, q: i64, c: u128) -> D128 {
    D128::from_sign_qexp_coeff(sign, q, U128(c))
}

#[test]
fn quantize_coarser_matches_general() {
    const DIRS: [Round; 6] = [
        Round::ROUND_TIES_TO_EVEN,
        Round::ROUND_TIES_TO_AWAY,
        Round::ROUND_TOWARD_ZERO,
        Round::ROUND_TOWARD_POSITIVE,
        Round::ROUND_TOWARD_NEGATIVE,
        Round::ROUND_AWAY_FROM_ZERO,
    ];
    let mut rng = SplitMix64(0x9E37_79B9_7F4A_7C15);
    let mut cases = 0;
    let mut coarser = 0;
    for _ in 0..400000 {
        let c = random_coeff(&mut rng);
        let sign = rng.range(0, 1) == 1;
        let mut qx = rng.range(-40, 39);
        match rng.range(0, 7) {
            0 => qx = -6176 + rng.range(0, 39),
            1 => qx = 6111 - rng.range(0, 39),
            _ => {}
        }
        let qy = qx + rng.range(-3, 36);
        if !(-6176..=6111).contains(&qy) {
            continue;
        }
        let x = pack(sign, qx, c);
        let y = pack(rng.range(0, 1) == 1, qy, rng.range(0, 999) as u128);
        if (1..=34).contains(&(qy - qx)) {
            coarser += 1;
        }
        for rnd in DIRS {
            cases += 1;
            let got = d128_quantize_rnd_ctxnull(x, y, rnd, None);
            let want = d128_quantize_general_rnd_ctxnull(x, y, rnd, None);
            assert!(
                d128_bitwiseEQ(got, want),
                "quantize({c}E{qx} sign {sign}, E{qy}, direction {}) = {:x}:{:x}, general {:x}:{:x}",
                rnd.code,
                got.ubdHi64,
                got.ubdLo64,
                want.ubdHi64,
                want.ubdLo64
            );
            let (cg, cw) = (Context::with_rounding(rnd), Context::with_rounding(rnd));
            let got = d128_quantize_rnd_ctxnull(x, y, rnd, Some(&cg));
            let want = d128_quantize_general_rnd_ctxnull(x, y, rnd, Some(&cw));
            assert!(
                d128_bitwiseEQ(got, want) && cg.raw() == cw.raw(),
                "ctx quantize({c}E{qx} sign {sign}, E{qy}, direction {}) = {:x}:{:x} flags {}, general {:x}:{:x} flags {}",
                rnd.code,
                got.ubdHi64,
                got.ubdLo64,
                cg.raw(),
                want.ubdHi64,
                want.ubdLo64,
                cw.raw()
            );
        }
    }
    assert!(
        cases >= 200_000 && coarser > cases / 12,
        "cases {cases}, coarser {coarser}"
    );
}
