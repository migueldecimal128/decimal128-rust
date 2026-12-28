// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// quantize: the RECIP10_128 and RECIP5_64 tables and divPow10Recip_128 against
// big integers, and d128_quantize_rnd_ctxnull (the one-word entry, then the
// exact-division path of d128_quantize_slow_rnd_ctxnull) against the general
// body, bit for bit with the same flags, in every direction, with a context and
// without. Coefficients of 0 to 34 digits, with ties and runs of nines and zeros
// below the cut made likely, at exponents near zero and near both ends; one-word
// coefficients with a change of quantum of at most 19 digits, also with y's
// quantum near -6143 (the entry's bound); and infinities and NaNs.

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
fn recip5_64_table() {
    // m_k = ceil(2^(64+s_k) / 5^k), and ((c >> k) * m_k) >> 64 >> s_k is
    // floor(c / 10^k) for every c < 2^64: checked at random values and on either
    // side of every multiple of 10^k that a random value lands near, and at 2^64 - 1.
    let mut rng = SplitMix64(0x5555_AAAA_0F0F_F0F0);
    for k in 1..=19i64 {
        let (m, sh) = (recip5_64_m(k), recip5_64_s(k));
        let five = BI::from(5).pow(k as u32);
        let num: BI = BI::from(1) << (64 + sh);
        let want = (&num + &five - 1) / &five;
        assert_eq!(BI::from(m), want, "k={k}");
        let p = 10u64.pow(k as u32);
        let check = |c: u64| {
            let q = ((((c >> k) as u128 * m as u128) >> 64) as u64) >> sh;
            assert_eq!(q, c / p, "k={k} c={c}");
        };
        for _ in 0..20000 {
            let c = rng.next() >> rng.range(0, 63);
            check(c);
            let base = c / p * p;
            check(base);
            check(base.wrapping_sub(1));
            if let Some(v) = base.checked_add(p - 1) {
                check(v);
            }
        }
        check(u64::MAX);
    }
    assert_eq!(recip5_64_m(0), 0);
    for k in 20..32 {
        assert_eq!((recip5_64_m(k), recip5_64_s(k)), (0, 0), "padding k={k}");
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

// An infinity, a quiet NaN or a signaling NaN, either sign.
fn special(rng: &mut SplitMix64) -> D128 {
    let v = match rng.range(0, 2) {
        0 => D128_POS_INFINITY,
        1 => D128_QNAN0,
        _ => D128_SNAN0,
    };
    D128::new(v.ubdLo64, v.ubdHi64 | (rng.range(0, 1) << 49))
}

#[test]
fn quantize_coarser_matches_general() {
    const DIRS: [Round; 7] = [
        Round::ROUND_TIES_TO_EVEN,
        Round::ROUND_TIES_TO_AWAY,
        Round::ROUND_TOWARD_ZERO,
        Round::ROUND_TOWARD_POSITIVE,
        Round::ROUND_TOWARD_NEGATIVE,
        Round::ROUND_AWAY_FROM_ZERO,
        Round::ROUND_05_UP,
    ];
    let mut rng = SplitMix64(0x9E37_79B9_7F4A_7C15);
    let mut cases = 0;
    let mut coarser = 0;
    let mut coeff64_branch = 0;
    let mut low_bound = 0;
    let mut word_d19 = 0;
    for _ in 0..600000 {
        let mut c = random_coeff(&mut rng);
        let sign = rng.range(0, 1) == 1;
        let mut qx = rng.range(-40, 39);
        let mut qy = qx + rng.range(-3, 36);
        match rng.range(0, 10) {
            0 => {
                qx = -6176 + rng.range(0, 39);
                qy = qx + rng.range(-3, 36);
            }
            1 => {
                qx = 6111 - rng.range(0, 39);
                qy = qx + rng.range(-3, 36);
            }
            2..=4 => {
                // One word, a change of quantum of at most 19 digits (a few beyond).
                c %= 100_000_000_000_000_000_000;
                if c > u64::MAX as u128 {
                    c >>= 4;
                }
                qy = qx + rng.range(-21, 21);
            }
            5 => {
                // One word, y's quantum near the entry's bound of -6143.
                c %= 100_000_000_000_000_000_000;
                if c > u64::MAX as u128 {
                    c >>= 4;
                }
                qy = -6143 + rng.range(-4, 4);
                qx = qy + rng.range(-21, 21);
            }
            6 => {
                // One word, y's quantum below -6143, so the entry passes it on and
                // the coarser path's one-word branch decides it; a third at d = 19
                // with a coefficient of 2^63 or more.
                let d = if rng.range(0, 2) == 0 {
                    c = (1u128 << 63) | (rng.next() >> 1) as u128;
                    19
                } else {
                    c %= 100_000_000_000_000_000_000;
                    if c > u64::MAX as u128 {
                        c >>= 4;
                    }
                    rng.range(1, 19)
                };
                qy = -6144 - rng.range(0, 13);
                qx = qy - d;
            }
            _ => {}
        }
        if !(-6176..=6111).contains(&qx) || !(-6176..=6111).contains(&qy) {
            continue;
        }
        let mut x = pack(sign, qx, c);
        let mut y = pack(rng.range(0, 1) == 1, qy, rng.range(0, 999) as u128);
        match rng.range(0, 49) {
            0 => x = special(&mut rng),
            1 => y = special(&mut rng),
            2 => {
                x = special(&mut rng);
                y = special(&mut rng);
            }
            _ => {}
        }
        if (1..=34).contains(&(qy - qx)) {
            coarser += 1;
        }
        if c <= u64::MAX as u128 && (qy - qx).abs() <= 19 {
            coeff64_branch += 1;
            if (-6147..=-6139).contains(&qy) {
                low_bound += 1;
            }
            if qy < -6143 && qy - qx == 19 && c >= 1 << 63 {
                word_d19 += 1;
            }
        }
        for rnd in DIRS {
            cases += 1;
            let got = d128_quantize_rnd_ctxnull(x, y, rnd, None);
            let want = d128_quantize_general_rnd_ctxnull(x, y, rnd, None);
            // The slow function on its own, so its coarser path also sees what the
            // entry takes.
            let slow = d128_quantize_slow_rnd_ctxnull(x, y, rnd, None);
            assert!(
                d128_bitwiseEQ(slow, want),
                "slow quantize({:x}:{:x}, {:x}:{:x}, direction {}) = {:x}:{:x}, general {:x}:{:x}",
                x.ubdHi64,
                x.ubdLo64,
                y.ubdHi64,
                y.ubdLo64,
                rnd.code,
                slow.ubdHi64,
                slow.ubdLo64,
                want.ubdHi64,
                want.ubdLo64
            );
            assert!(
                d128_bitwiseEQ(got, want),
                "quantize({:x}:{:x}, {:x}:{:x}, direction {}) = {:x}:{:x}, general {:x}:{:x}",
                x.ubdHi64,
                x.ubdLo64,
                y.ubdHi64,
                y.ubdLo64,
                rnd.code,
                got.ubdHi64,
                got.ubdLo64,
                want.ubdHi64,
                want.ubdLo64
            );
            let (cg, cw) = (Context::with_rounding(rnd), Context::with_rounding(rnd));
            let got = d128_quantize_rnd_ctxnull(x, y, rnd, Some(&cg));
            let want = d128_quantize_general_rnd_ctxnull(x, y, rnd, Some(&cw));
            let cs = Context::with_rounding(rnd);
            let slow = d128_quantize_slow_rnd_ctxnull(x, y, rnd, Some(&cs));
            assert!(
                d128_bitwiseEQ(slow, want) && cs.raw() == cw.raw(),
                "ctx slow quantize({:x}:{:x}, {:x}:{:x}, direction {}) flags {}, general flags {}",
                x.ubdHi64,
                x.ubdLo64,
                y.ubdHi64,
                y.ubdLo64,
                rnd.code,
                cs.raw(),
                cw.raw()
            );
            assert!(
                d128_bitwiseEQ(got, want) && cg.raw() == cw.raw(),
                "ctx quantize({:x}:{:x}, {:x}:{:x}, direction {}) = {:x}:{:x} flags {}, general {:x}:{:x} flags {}",
                x.ubdHi64,
                x.ubdLo64,
                y.ubdHi64,
                y.ubdLo64,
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
        cases >= 200_000
            && coarser * 7 > cases / 4
            && coeff64_branch * 7 > cases / 4
            && low_bound > 10_000
            && word_d19 > 1_000,
        "cases {cases}, coarser {coarser}, one word {coeff64_branch}, near -6143 {low_bound}, d = 19 below -6143 {word_d19}"
    );
}
