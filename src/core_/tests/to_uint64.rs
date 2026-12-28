// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// d128_toUInt64TowardZero_ctxnull: truncate toward zero to u64; returns 0 and
// raises invalidOperation out of [0, u64::MAX]. Quiet on a discarded fraction
// (the non-exact toward-zero form, mirroring d128_toInt64TowardZero_ctxnull).
// See d128_to_integral.rs.

use crate::core_::*;

fn d(s: &str) -> D128 {
    d128_parse(s).unwrap()
}

fn u(s: &str) -> u64 {
    d128_toUInt64TowardZero_ctxnull(d(s), None)
}

#[test]
fn to_uint64_valid() {
    assert_eq!(u("0"), 0);
    assert_eq!(u("-0"), 0); // -0 -> 0
    assert_eq!(u("1"), 1);
    assert_eq!(u("3.7"), 3); // truncates toward zero
    assert_eq!(u("-0.3"), 0); // (-1, 0] -> 0
    assert_eq!(u("255"), 255);
    assert_eq!(u("1E3"), 1000); // coeff × 10^qExp
    assert_eq!(u("9223372036854775807"), 9223372036854775807); // i64::MAX
    assert_eq!(u("9223372036854775808"), 9223372036854775808); // > i64::MAX, valid unsigned
    assert_eq!(u("10000000000000000000"), 10000000000000000000); // 1e19 < 2^64
    assert_eq!(u("18446744073709551615"), 18446744073709551615); // u64::MAX
    assert_eq!(u("18446744073709551615.9"), 18446744073709551615); // truncates to max
}

#[test]
fn to_uint64_invalid_returns_zero_and_signals() {
    for s in [
        "-1",
        "-3.7",
        "18446744073709551616",
        "1E20",
        "1E100",
        "NaN",
        "Infinity",
        "-Infinity",
    ] {
        let ctx = Context::new();
        let r = d128_toUInt64TowardZero_ctxnull(d(s), Some(&ctx));
        assert_eq!(r, 0, "{s}: expected 0 sentinel");
        assert!(
            ctx.isSet(Exception754::INVALID_OPERATION),
            "{s}: expected invalidOperation"
        );
    }
}

#[test]
fn to_uint64_in_range_does_not_signal_invalid() {
    let ctx = Context::new();
    let _ = d128_toUInt64TowardZero_ctxnull(d("18446744073709551615"), Some(&ctx));
    let _ = d128_toUInt64TowardZero_ctxnull(d("3.7"), Some(&ctx)); // fraction discarded quietly
    assert!(!ctx.isSet(Exception754::INVALID_OPERATION));
}
