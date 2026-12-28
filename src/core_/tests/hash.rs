// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Exercises Decimal128's Hash and the canonical hash key it is built on: values
// equal under == hash equal (cohort members, both zeros), every NaN hashes alike,
// and the stripped key matches an independent reference across one- and two-word
// coefficients.

use crate::Decimal128;
use crate::core_::*;

fn d(s: &str) -> D128 {
    d128_parse(s).unwrap()
}

fn w(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap()
}

// A fixed-key hasher, so the hash is the same in every run.
#[cfg(feature = "std")]
fn hash_of(x: Decimal128) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

#[test]
fn hash_equal_values_hash_equal() {
    let groups: &[&[&str]] = &[
        &[
            "1",
            "1.0",
            "1.00",
            "100E-2",
            "0.1E1",
            "1000000000000000000000000000000000E-33",
        ],
        &["-1", "-1.000", "-10E-1"],
        &["0", "-0", "0E+10", "-0.000", "0E-6176", "-0E+6111"],
        &["Inf", "+Infinity"],
        &["-Inf"],
        &["NaN", "-NaN", "sNaN", "NaN123", "-sNaN7"],
        &[
            "123456789012345678901234567890000",
            "12345678901234567890123456789E4",
            "1.2345678901234567890123456789E32",
        ],
        &["10000000000000000000", "1E19", "1.0000000000000000000E19"],
        &["18446744073709551615"],
        &["18446744073709551620", "1844674407370955162E1"],
        &["9999999999999999999999999999999999"],
        &[
            "9999999999999999999999999999999990",
            "999999999999999999999999999999999E1",
        ],
        &[
            "5E6144",
            "50E6143",
            "5000000000000000000000000000000000E6111",
        ],
        &["1E-6176"],
    ];
    let mut keys: [Option<HashKey>; 14] = [None; 14];
    for (g, group) in groups.iter().enumerate() {
        let first = w(group[0]);
        let k0 = d128_hashKey(d(group[0]));
        for s in &group[1..] {
            if !first.is_nan() {
                assert!(first == w(s), "test premise: {} != {}", group[0], s);
            }
            assert_eq!(d128_hashKey(d(s)), k0, "key {} != key {}", s, group[0]);
            #[cfg(feature = "std")]
            assert_eq!(
                hash_of(w(s)),
                hash_of(first),
                "hash {} != hash {}",
                s,
                group[0]
            );
        }
        for e in 0..g {
            assert_ne!(
                keys[e],
                Some(k0),
                "group {} shares a key with group {}",
                group[0],
                groups[e][0]
            );
        }
        keys[g] = Some(k0);
    }
}

// splitmix64: a deterministic generator, so a failure reproduces.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn intn(&mut self, n: i64) -> i64 {
        (self.next() % (n as u64)) as i64
    }
}

// Writes `sign m zeros E exp` into `buf`, no allocation, and returns it as text.
fn number<'a>(buf: &'a mut [u8; 96], neg: bool, m: &[u8], zeros: i64, exp: i64) -> &'a str {
    let mut n = 0;
    if neg {
        buf[n] = b'-';
        n += 1;
    }
    buf[n..n + m.len()].copy_from_slice(m);
    n += m.len();
    for _ in 0..zeros {
        buf[n] = b'0';
        n += 1;
    }
    buf[n] = b'E';
    n += 1;
    if exp < 0 {
        buf[n] = b'-';
        n += 1;
    }
    let mut digits = [0u8; 8];
    let mut e = exp.unsigned_abs();
    let mut k = 0;
    loop {
        digits[k] = b'0' + (e % 10) as u8;
        k += 1;
        e /= 10;
        if e == 0 {
            break;
        }
    }
    while k > 0 {
        k -= 1;
        buf[n] = digits[k];
        n += 1;
    }
    core::str::from_utf8(&buf[..n]).unwrap()
}

#[test]
fn hash_key_matches_reference() {
    let mut r = SplitMix64(20261128);
    let mut mbuf = [0u8; 34];
    let mut tbuf = [0u8; 96];
    let mut obuf = [0u8; 96];
    for _ in 0..200_000 {
        let n = 1 + r.intn(34);
        let zeros = r.intn(35 - n);
        mbuf[0] = b'1' + r.intn(9) as u8;
        for j in 1..n {
            mbuf[j as usize] = if j == n - 1 {
                b'1' + r.intn(9) as u8
            } else {
                b'0' + r.intn(10) as u8
            };
        }
        let m = &mbuf[..n as usize];
        let exp = r.intn(12000) - 6000;
        let neg = r.intn(2) == 1;
        let text = number(&mut tbuf, neg, m, zeros, exp);
        let k = d128_hashKey(d(text));
        // The reference coefficient: `m` parsed as an integer, which has no
        // trailing zeros to strip.
        let reference = d(core::str::from_utf8(m).unwrap());
        let want_tag = if neg { HASHKEY_NEG } else { HASHKEY_POS };
        assert!(
            (k.coeffDw0 == reference.ubdLo64)
                && (k.coeffDw1 == reference.ubdHi64)
                && (k.exp == exp + zeros)
                && (k.tag == want_tag),
            "{}: key {:?}, want exp {}",
            text,
            k,
            exp + zeros
        );
        // A different member of the same cohort has the same key.
        if n + zeros < 34 {
            let shift = 1 + r.intn(34 - n - zeros);
            let other = number(&mut obuf, neg, m, zeros + shift, exp - shift);
            assert_eq!(
                d128_hashKey(d(other)),
                k,
                "{}: cohort member {} has a different key",
                text,
                other
            );
        }
    }
}

#[test]
fn hash_distinguishes_sign_and_exponent() {
    let pairs = [
        ("1", "-1"),
        ("1", "10"),
        ("Inf", "-Inf"),
        ("Inf", "NaN"),
        ("0", "NaN"),
        ("1E-6176", "0"),
    ];
    for (a, b) in pairs {
        assert_ne!(
            d128_hashKey(d(a)),
            d128_hashKey(d(b)),
            "{} and {} have one key",
            a,
            b
        );
        #[cfg(feature = "std")]
        assert_ne!(hash_of(w(a)), hash_of(w(b)), "{} and {} hash alike", a, b);
    }
}

// d128_hash64 is unseeded: a fixed function of the value, the same in every
// process and build. These pinned values (decimal128-c's test_hash) catch a change
// to the mixing.
#[test]
fn hash64_is_fixed() {
    let pins: &[(&str, u64)] = &[
        ("1", 0x5AB6_3AD5_4535_5D6A),
        ("-1", 0x65C1_4DD9_19AD_0E1F),
        ("0", 0x0000_0000_0000_0000),
        ("Inf", 0x3ABF_2A20_6506_83E7),
        ("NaN", 0x4790_0468_A8F0_1875),
        (
            "9999999999999999999999999999999999E-6176",
            0x6207_159F_CDB5_1949,
        ),
    ];
    for &(t, h) in pins {
        assert_eq!(d128_hash64(d(t)), h, "hash64({})", t);
    }
}

// d128_hash64 agrees with ==: cohort members, both zeros and every NaN hash
// alike; a few values that differ hash apart.
#[test]
fn hash64_equal_values_hash_equal() {
    let groups: &[&[&str]] = &[
        &["1", "1.00", "100E-2"],
        &["0", "-0", "0E+10"],
        &["NaN", "-NaN", "sNaN", "NaN123"],
        &[
            "5E6144",
            "50E6143",
            "5000000000000000000000000000000000E6111",
        ],
    ];
    for g in groups {
        let h0 = d128_hash64(d(g[0]));
        for s in &g[1..] {
            assert_eq!(d128_hash64(d(s)), h0, "hash64({}) != hash64({})", s, g[0]);
        }
    }
    let pairs: &[(&str, &str)] = &[("1", "-1"), ("1", "10"), ("Inf", "-Inf"), ("0", "1E-6176")];
    for &(a, b) in pairs {
        assert_ne!(
            d128_hash64(d(a)),
            d128_hash64(d(b)),
            "{} and {} hash alike",
            a,
            b
        );
    }
}
