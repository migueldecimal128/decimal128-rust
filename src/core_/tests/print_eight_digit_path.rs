// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// d128_formatInto's 8-digit path (a coefficient below 10^8, qExp -6 to 0, the auto and
// engineering styles) against the paths it stands in front of: renderDecimalGeneral,
// the path these values took before, and toFiniteString, the general writer. Text and
// length, over every coefficient below 200000 at every qExp from -6 to 0, both signs;
// the edges of each power of ten up to 10^9 and random coefficients below 10^8 and
// below 2^64, at qExp -8 to 1.

use crate::core_::*;
use crate::primitive::U128;
use crate::test_support::SplitMix64;

const STYLES: [i64; 2] = [FORMAT_AUTO, FORMAT_ENGINEERING];

fn check(sign: bool, qExp: i64, c: u64) {
    let x = D128::from_sign_qexp_coeff(sign, qExp, U128(c as u128));
    for style in STYLES {
        let mut got: AsciiBuffer = [0; 64];
        let mut old: AsciiBuffer = [0; 64];
        let mut general: AsciiBuffer = [0; 64];
        let n = d128_formatInto(x, style, &mut got) as usize;
        let n_old = renderDecimalGeneral(x, style, &mut old) as usize;
        general[0] = ascii_minus;
        let n_general = toFiniteString(sign, qExp, U128(c as u128), style, &mut general) as usize;
        let text = core::str::from_utf8(&got[..n]).unwrap();
        let ctx = || format!("sign={sign} qExp={qExp} c={c} style={style} got={text}");
        assert_eq!(
            &got[..n],
            &old[..n_old],
            "vs renderDecimalGeneral: {}",
            ctx()
        );
        // toFiniteString writes no digit for a zero integer (its callers catch that case).
        let zero_integer = c == 0 && qExp == 0;
        assert_eq!(
            &got[..n],
            if zero_integer {
                &b"-0"[(!sign) as usize..]
            } else {
                &general[..n_general]
            },
            "vs toFiniteString: {}",
            ctx()
        );
        assert_eq!(d128_format(x, style), text, "d128_format: {}", ctx());
    }
}

#[test]
fn eight_digit_path_every_coefficient_below_200000() {
    for c in 0..200_000u64 {
        for qExp in -6..=0 {
            check(false, qExp, c);
            check(true, qExp, c);
        }
    }
}

#[test]
fn eight_digit_path_edges_and_random() {
    let mut cs = Vec::new();
    let mut p = 1u64;
    for _ in 0..=9 {
        for d in [p.saturating_sub(1), p, p + 1, 2 * p - 1, 9 * p, 10 * p - 1] {
            cs.push(d);
        }
        p *= 10;
    }
    let mut rng = SplitMix64(0x0123_4567_89AB_CDEF);
    for _ in 0..20000 {
        cs.push(rng.next() % 100_000_000);
        cs.push(rng.next() >> rng.range(0, 63));
    }
    for &c in &cs {
        for qExp in -8..=1 {
            check(false, qExp, c);
            check(true, qExp, c);
        }
    }
}
