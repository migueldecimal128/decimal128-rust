// Tests for the Phase-3 wave-B D128 value type: field round-trips, the
// classification predicates / IEEE class, the non-finite factories and payload
// round-trip, and the sign-manipulation ops.

use crate::core_::*;
use crate::primitive::U128;

#[test]
fn finite_field_roundtrip() {
    // 12345 x 10^-2, positive.
    let d = decimalFNZ_64x64(false, -2, 12345, 0);
    assert!(!d128_signFlag(d));
    assert!(d128_qExp(d) == -2);
    assert!(d128_u128(d).0 == 12345);
    assert!(d128_digitLen(d) == 5);
    assert!(d128_isFinite(d) && d128_isFNZ(d) && d128_isFIN(d));
    assert!(!d128_isZER(d) && !d128_isNonFinite(d) && d128_isNotNAN(d));
    // sci exponent = qExp + digitLen - 1 = -2 + 5 - 1 = 2.
    assert!(d128_sciExp(d) == 2);
    assert!(d128_sciExp_withDigitLen(d, d128_digitLen(d)) == 2);
    assert!(d128_isNormal(d) && !d128_isSubnormal(d));
    assert!(d128_ieeeClass(d) == CLASS_POSITIVE_NORMAL);

    // a coefficient that needs the high dword.
    let big = U128(12_345_678_901_234_567_890_123_u128); // 23 digits
    let d2 = decimalFNZ_128(true, 10, big);
    assert!(d128_signFlag(d2));
    assert!(d128_qExp(d2) == 10);
    assert!(d128_u128(d2).0 == big.0);
    assert!(d128_digitLen(d2) == 23);
    assert!(d128_ieeeClass(d2) == CLASS_NEGATIVE_NORMAL);
}

#[test]
fn from_int() {
    let z = d128_fromInt64(0);
    assert!(d128_isZER(z) && !d128_signFlag(z));
    let p = d128_fromInt64(5);
    assert!(d128_u128(p).0 == 5 && !d128_signFlag(p) && d128_qExp(p) == 0);
    let n = d128_fromInt64(-5);
    assert!(d128_u128(n).0 == 5 && d128_signFlag(n) && d128_qExp(n) == 0);
    assert!(d128_bitwiseEQ(d128_fromUInt64(7), d128_fromInt64(7)));
}

#[test]
fn zero_factories_and_class() {
    let pz = d128_zero(false, 0);
    assert!(d128_isZER(pz) && d128_isFinite(pz) && !d128_isFNZ(pz));
    assert!(d128_ieeeClass(pz) == CLASS_POSITIVE_ZERO);
    let nz = d128_zero(true, -10);
    assert!(d128_isZER(nz) && d128_signFlag(nz) && d128_qExp(nz) == -10);
    assert!(d128_ieeeClass(nz) == CLASS_NEGATIVE_ZERO);
}

#[test]
fn infinity_and_nan() {
    assert!(d128_isINF(D128_POS_INFINITY) && d128_isNonFinite(D128_POS_INFINITY));
    assert!(!d128_isFinite(D128_POS_INFINITY) && !d128_isNAN(D128_POS_INFINITY));
    assert!(!d128_signFlag(D128_POS_INFINITY));
    assert!(d128_ieeeClass(D128_POS_INFINITY) == CLASS_POSITIVE_INFINITY);
    assert!(d128_signFlag(D128_NEG_INFINITY));
    assert!(d128_ieeeClass(D128_NEG_INFINITY) == CLASS_NEGATIVE_INFINITY);
    assert!(d128_bitwiseEQ(d128_infinity(false), D128_POS_INFINITY));
    assert!(d128_bitwiseEQ(d128_infinity(true), D128_NEG_INFINITY));

    assert!(d128_isNAN(D128_QNAN0) && d128_isQNAN(D128_QNAN0) && !d128_isSNAN(D128_QNAN0));
    assert!(d128_ieeeClass(D128_QNAN0) == CLASS_QUIET_NAN);
    assert!(d128_isNAN(D128_SNAN0) && d128_isSNAN(D128_SNAN0));
    assert!(d128_ieeeClass(D128_SNAN0) == CLASS_SIGNALING_NAN);
    // quieting an sNaN yields a qNaN.
    let q = d128_quieted(D128_SNAN0);
    assert!(d128_isQNAN(q) && !d128_isSNAN(q));
}

#[test]
fn nan_payload_roundtrip() {
    // payload-0 NaN has empty payload.
    assert!(d128_nanPayload(D128_QNAN0).0 == 0);

    // low-only payload.
    let n1 = d128_nan_64x64(false, false, 0x1_2345_6789, 0);
    assert!(d128_isQNAN(n1) && !d128_signFlag(n1));
    assert!(d128_nanPayload(n1).0 == 0x1_2345_6789);

    // payload spanning into the high dword (< 10^33), signed, signaling.
    let lo = 0xDEAD_BEEF_CAFE_F00Du64 as i64;
    let hi = 0x1234; // small high bits, well under 10^33
    let n2 = d128_nan_64x64(true, true, lo, hi);
    assert!(d128_isSNAN(n2) && d128_signFlag(n2));
    let p = d128_nanPayload(n2);
    assert!(p.dw0() == lo && p.dw1() == hi);

    // payload >= 10^33 is dropped to zero.
    let huge = U128(10u128.pow(33));
    let n3 = d128_nan_64x64(false, false, huge.dw0(), huge.dw1());
    assert!(d128_nanPayload(n3).0 == 0);
}

#[test]
fn sign_manipulation() {
    let d = decimalFNZ_64x64(false, 0, 42, 0);
    let neg = d128_negate(d);
    assert!(d128_signFlag(neg) && d128_u128(neg).0 == 42);
    assert!(!d128_signFlag(d128_abs(neg)));
    assert!(!d128_signFlag(d128_negate_if(d, false)));
    assert!(d128_signFlag(d128_negate_if(d, true)));
    assert!(d128_bitwiseEQ(d128_copy(d), d));
    // copySign transplants the donor's sign.
    assert!(d128_signFlag(d128_copySign(d, D128_NEG_INFINITY)));
    assert!(!d128_signFlag(d128_copySign(neg, D128_POS_INFINITY)));
}
