// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// from_i64_qexp: n * 10^q_exp from a signed coefficient and a quantum exponent.
// In range it packs exactly; out of range it is scale_b. The reference for both
// is scale_b of the parsed integer, compared bit for bit with the same flags, in
// every rounding direction.

use decimal128::{Decimal128, DecimalContext, DecimalFlags, Rounding};

#[test]
fn from_i64_qexp_packs_in_range() {
    for (n, q_exp, want) in [
        (1234i64, -2i64, "12.34"),
        (-1234, -2, "-12.34"),
        (0, -2, "0.00"),
        (i64::MIN, 0, "-9223372036854775808"),
        (i64::MAX, 6111, "9.223372036854775807E+6129"),
        (-1, -6176, "-1E-6176"),
    ] {
        let x = Decimal128::from_i64_qexp(n, q_exp);
        assert_eq!(
            (x.to_string(), x.quantum_exponent()),
            (want.to_string(), q_exp),
            "from_i64_qexp({n}, {q_exp})"
        );
    }
    assert!(!Decimal128::from_i64_qexp(0, -2).is_sign_negative());
}

#[test]
fn from_i64_qexp_out_of_range() {
    let c = DecimalContext::new();
    let x = c.from_i64_qexp(5, 6112);
    assert_eq!(x.to_string(), "5.0E+6112");
    assert_eq!(c.raised_flags(), DecimalFlags::NONE);
    let x = c.from_i64_qexp(1, 6200);
    assert!(x.is_infinite() && !x.is_sign_negative(), "1e6200 = {x}");
    assert_eq!(
        c.raised_flags(),
        DecimalFlags::OVERFLOW.union(DecimalFlags::INEXACT)
    );
    c.clear_flags();
    let x = c.from_i64_qexp(15, -6177);
    assert_eq!(x.to_string(), "2E-6176");
    assert_eq!(
        c.raised_flags(),
        DecimalFlags::UNDERFLOW.union(DecimalFlags::INEXACT)
    );
    let x = Decimal128::from_i64_qexp(-1, i64::MAX);
    assert!(
        x.is_infinite() && x.is_sign_negative(),
        "-1e(i64::MAX) = {x}"
    );
    assert!(Decimal128::from_i64_qexp(1, i64::MIN).is_zero());
}

#[test]
fn from_i64_qexp_matches_scale_b() {
    let ns = [
        0i64,
        1,
        -1,
        9,
        -10,
        1234,
        -1234,
        999999999999999999,
        i64::MAX,
        -i64::MAX,
        i64::MIN,
        5000000000000000000,
        15,
        25,
        -35,
    ];
    let qs = [
        i64::MIN,
        i32::MIN as i64,
        -100000,
        -6200,
        -6195,
        -6177,
        -6176,
        -6175,
        -2,
        0,
        2,
        6100,
        6110,
        6111,
        6112,
        6125,
        6129,
        6130,
        6145,
        6146,
        6200,
        100000,
        i32::MAX as i64,
        i64::MAX,
    ];
    let dirs = [
        Rounding::TiesToEven,
        Rounding::TiesToAway,
        Rounding::TowardZero,
        Rounding::TowardPositive,
        Rounding::TowardNegative,
        Rounding::AwayFromZero,
        Rounding::Round05Up,
    ];
    let mut checked = 0;
    for n in ns {
        let parsed = Decimal128::parse(&n.to_string()).unwrap();
        for q in qs {
            for r in dirs {
                let (got, want) = (
                    DecimalContext::with_rounding(r),
                    DecimalContext::with_rounding(r),
                );
                let (x, y) = (got.from_i64_qexp(n, q), want.scale_b(parsed, q));
                assert!(
                    x.to_bid128() == y.to_bid128() && got.raised_flags() == want.raised_flags(),
                    "n={n} q_exp={q} {r:?}: {x} flags {:?}, scale_b {y} flags {:?}",
                    got.raised_flags(),
                    want.raised_flags()
                );
                checked += 1;
            }
            let (x, y) = (Decimal128::from_i64_qexp(n, q), parsed.scale_b(q));
            assert_eq!(
                x.to_bid128(),
                y.to_bid128(),
                "n={n} q_exp={q}: {x}, scale_b {y}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, ns.len() * qs.len() * (dirs.len() + 1));
}
