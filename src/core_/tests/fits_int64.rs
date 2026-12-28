// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Range predicates d128_fitsInt64 / d128_fitsUInt64 (rounding-independent,
// conservative closed-interval semantics). See d128_to_integral.rs.

use crate::core_::*;

fn d(s: &str) -> D128 {
    d128_parse(s).unwrap()
}

#[test]
fn fits_int64_in_range() {
    assert!(d128_fitsInt64(d("0")));
    assert!(d128_fitsInt64(d("1")));
    assert!(d128_fitsInt64(d("-1")));
    assert!(d128_fitsInt64(d("3.7"))); // range only, not integrality
    assert!(d128_fitsInt64(d("-3.7")));
    assert!(d128_fitsInt64(d("1E-10"))); // tiny nonzero
    assert!(d128_fitsInt64(d("9223372036854775807"))); // i64::MAX exactly
    assert!(d128_fitsInt64(d("-9223372036854775808"))); // i64::MIN exactly
}

#[test]
fn fits_int64_out_of_range() {
    assert!(!d128_fitsInt64(d("9223372036854775808"))); // i64::MAX + 1
    assert!(!d128_fitsInt64(d("-9223372036854775809"))); // i64::MIN - 1
    assert!(!d128_fitsInt64(d("9223372036854775807.5"))); // conservative: real value > max
    assert!(!d128_fitsInt64(d("18446744073709551615"))); // u64::MAX (> i64::MAX)
    assert!(!d128_fitsInt64(d("1E100")));
}

#[test]
fn fits_int64_non_finite() {
    assert!(!d128_fitsInt64(d("NaN")));
    assert!(!d128_fitsInt64(d("Infinity")));
    assert!(!d128_fitsInt64(d("-Infinity")));
}

#[test]
fn fits_uint64_in_range() {
    assert!(d128_fitsUInt64(d("0")));
    assert!(d128_fitsUInt64(d("-0"))); // negative zero converts to 0
    assert!(d128_fitsUInt64(d("1")));
    assert!(d128_fitsUInt64(d("3.7")));
    assert!(d128_fitsUInt64(d("9223372036854775808"))); // > i64::MAX, fits u64
    assert!(d128_fitsUInt64(d("18446744073709551615"))); // u64::MAX exactly
}

#[test]
fn fits_uint64_rejects_negative_and_overflow() {
    assert!(!d128_fitsUInt64(d("-1")));
    assert!(!d128_fitsUInt64(d("-0.3"))); // negative nonzero, even though trunc -> 0
    assert!(!d128_fitsUInt64(d("18446744073709551616"))); // u64::MAX + 1
    assert!(!d128_fitsUInt64(d("18446744073709551615.5"))); // conservative
    assert!(!d128_fitsUInt64(d("NaN")));
    assert!(!d128_fitsUInt64(d("Infinity")));
}
