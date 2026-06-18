// Correctness tests for the Phase-2 wave-5 trailing-zero stripping and the
// U256 decimal parse/print helpers.

use crate::primitive::*;

/// c = m * 10^z (m not divisible by 10), stripped with `max_to_strip`. The
/// result must drop exactly min(z, max_to_strip) trailing zero digits.
fn check_strip(m: u128, z: i64, max_to_strip: i64) {
    let c = m * 10u128.pow(z as u32);
    let res = strip_s128sc_128(c as i64, (c >> 64) as i64, max_to_strip);
    let strip = z.min(max_to_strip);
    let expected = m * 10u128.pow((z - strip) as u32);
    assert!(
        res.stripped128().0 == expected,
        "stripped m={m} z={z} max={max_to_strip}"
    );
    assert!(
        res.stripCount == strip,
        "count m={m} z={z} max={max_to_strip}"
    );
}

#[test]
fn strip_trailing_zeros() {
    // odd m: ntzBits == decimal trailing zeros, bulk Barrett path.
    check_strip(12345, 7, 100); // strip all 7
    check_strip(12345, 7, 3); // capped at 3
    check_strip(7, 0, 10); // nothing to strip
    check_strip(12345, 0, 10); // nothing to strip
    check_strip(99, 0, 0); // max 0
    check_strip(12345, 30, 100); // multi-chunk (chunks of 13)
    check_strip(12345, 30, 20); // multi-chunk, capped

    // even m: ntzBits > decimal zeros, forces the u64 dword-tail path.
    check_strip(4, 5, 100);
    check_strip(8, 3, 100);
    check_strip(64, 6, 100);
    check_strip(4, 5, 2); // tail path, capped

    // 128-bit magnitudes.
    check_strip(123_456_789_012_345_678_901_234_567_u128, 5, 100);
    check_strip(99_999_999_999_999_999_999_u128, 10, 100);
}

#[cfg(feature = "std")]
#[test]
fn u256_parse_basic() {
    assert!(u256_from_decimal("0") == U256::zero());
    assert!(u256_from_decimal("123") == U256::from_lo(123));
    // leading zeros and underscores are ignored.
    assert!(u256_from_decimal("000123") == U256::from_lo(123));
    assert!(u256_from_decimal("1_000_000") == U256::from_lo(1_000_000));
}

#[cfg(feature = "std")]
#[test]
fn u256_parse_print_roundtrip_table() {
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
    // 10^k <-> "1" followed by k zeros. Parse caps at 77 significant digits,
    // so 10^77 (78 digits) is print-only; parse round-trips through 10^76.
    let mut k: i64 = 0;
    while k <= 76 {
        let s = format!("1{}", "0".repeat(k as usize));
        let parsed = u256_from_decimal(&s);
        assert!(parsed == u256_of_pow10(k), "parse 10^{k}");
        assert!(
            u256_to_decimal_string(u256_of_pow10(k)) == s,
            "print 10^{k}"
        );
        k += 1;
    }
    // Print handles the full 78-digit 10^77.
    assert!(u256_to_decimal_string(u256_of_pow10(77)) == format!("1{}", "0".repeat(77)));
    // A full 77-digit value round-trips.
    let big = "98765432109876543210987654321098765432109876543210987654321098765432109876543";
    assert!(u256_to_decimal_string(u256_from_decimal(big)) == big);
}
