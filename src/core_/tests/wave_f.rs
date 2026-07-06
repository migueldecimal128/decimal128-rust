// Tests for the Phase-3 wave-F D128 required ops: add/sub/multiply/square and
// the IEEE 754 compare, including NaN/Inf semantics and flag accumulation.

use crate::core_::*;
use crate::primitive::*;

/// Build a finite-nonzero D128 = coeff * 10^qExp.
fn fnz(sign: bool, q_exp: i64, coeff: u128) -> D128 {
    decimalFNZ_128(sign, q_exp, U128(coeff))
}

fn assert_fnz(d: D128, sign: bool, q_exp: i64, coeff: u128) {
    assert!(d128_signFlag(d) == sign, "sign");
    assert!(d128_qExp(d) == q_exp, "qExp: got {}", d128_qExp(d));
    assert!(d128_u128(d).0 == coeff, "coeff: got {}", d128_u128(d).0);
}

#[test]
fn add_exact() {
    // 1.5 + 2.5 = 4.0  (40e-1)
    assert_fnz(
        d128_add_tte(fnz(false, -1, 15), fnz(false, -1, 25)),
        false,
        -1,
        40,
    );
    // 5 + (-3) = 2
    assert_fnz(d128_add_tte(fnz(false, 0, 5), fnz(true, 0, 3)), false, 0, 2);
    // 1 + 0.01 = 1.01  (101e-2)
    assert_fnz(
        d128_add_tte(fnz(false, 0, 1), fnz(false, -2, 1)),
        false,
        -2,
        101,
    );
    // cancellation -> +0
    let z = d128_add_tte(fnz(false, 0, 5), fnz(true, 0, 5));
    assert!(d128_isZER(z) && !d128_signFlag(z) && d128_qExp(z) == 0);
}

#[test]
fn subtract_exact() {
    assert_fnz(
        d128_subtract_tte(fnz(false, 0, 10), fnz(false, 0, 3)),
        false,
        0,
        7,
    );
    assert_fnz(
        d128_subtract_tte(fnz(false, 0, 3), fnz(false, 0, 10)),
        true,
        0,
        7,
    );
    // x - x = +0
    assert!(d128_isZER(d128_subtract_tte(
        fnz(false, -2, 314),
        fnz(false, -2, 314)
    )));
}

#[test]
fn multiply_and_square() {
    // 1.5 * 2.5 = 3.75  (375e-2)
    assert_fnz(
        d128_multiply_tte(fnz(false, -1, 15), fnz(false, -1, 25)),
        false,
        -2,
        375,
    );
    // sign: (-1.5) * 2.5 = -3.75
    assert_fnz(
        d128_multiply_tte(fnz(true, -1, 15), fnz(false, -1, 25)),
        true,
        -2,
        375,
    );
    // 12^2 = 144
    assert_fnz(d128_square_tte(fnz(false, 0, 12)), false, 0, 144);
    // 10^17 squared = 10^34, stored as 10^33 e1 (35 digits -> 34).
    assert_fnz(
        d128_square_tte(fnz(false, 0, 100_000_000_000_000_000)),
        false,
        1,
        pow10U128(33).0,
    );
}

#[test]
fn multiply_inexact_flag() {
    let ctx = Context::new();
    // (10^18 - 1)^2 = ~10^36, 36 digits -> rounded to 34 -> inexact.
    let a = fnz(false, 0, 999_999_999_999_999_999);
    let _ = d128_multiply_ctx(a, a, &ctx);
    assert!(ctx.isSet(Exception754::INEXACT));
    // an exact product raises nothing.
    let ctx2 = Context::new();
    let _ = d128_multiply_ctx(fnz(false, 0, 3), fnz(false, 0, 4), &ctx2);
    assert!(ctx2.raw() == 0);
}

#[test]
fn compare_ordering() {
    assert!(d128_comparePartial(fnz(false, -1, 15), fnz(false, -1, 25)) == CMP754_LT);
    assert!(d128_comparePartial(fnz(false, -1, 25), fnz(false, -1, 15)) == CMP754_GT);
    assert!(d128_comparePartial(fnz(false, -1, 15), fnz(false, -1, 15)) == CMP754_EQ);
    // same value, different qExp: 1.0 (10e-1) == 1 (1e0)
    assert!(d128_comparePartial(fnz(false, -1, 10), fnz(false, 0, 1)) == CMP754_EQ);
    // negatives order opposite to magnitude.
    assert!(d128_comparePartial(fnz(true, 0, 5), fnz(true, 0, 3)) == CMP754_LT);
    assert!(d128_comparePartial(fnz(true, 0, 5), fnz(false, 0, 3)) == CMP754_LT);
    // predicates.
    assert!(d128_isLess(fnz(false, 0, 1), fnz(false, 0, 2)));
    assert!(d128_isGreaterEqual(fnz(false, 0, 2), fnz(false, 0, 2)));
}

#[test]
fn compare_zero_and_signed_zero() {
    let pz = d128_zero(false, 0);
    let nz = d128_zero(true, 0);
    assert!(d128_comparePartial(pz, nz) == CMP754_EQ); // +0 == -0
    assert!(d128_comparePartial(pz, fnz(false, 0, 1)) == CMP754_LT);
    assert!(d128_comparePartial(fnz(true, 0, 1), pz) == CMP754_LT);
}

#[test]
fn nan_propagation_and_compare() {
    // arithmetic with NaN -> NaN.
    assert!(d128_isNAN(d128_add_tte(D128_QNAN0, fnz(false, 0, 5))));
    assert!(d128_isNAN(d128_multiply_tte(fnz(false, 0, 5), D128_QNAN0)));
    assert!(d128_isNAN(d128_subtract_tte(D128_QNAN0, D128_QNAN0)));
    // compare with NaN -> unordered.
    assert!(d128_comparePartial(D128_QNAN0, fnz(false, 0, 5)) == CMP754_UNORDERED);
    assert!(d128_isUnordered(fnz(false, 0, 5), D128_QNAN0));
    assert!(!d128_isLess(D128_QNAN0, fnz(false, 0, 5)));
}

#[test]
fn infinity_arithmetic() {
    // +inf + 5 = +inf
    assert!(d128_isINF(d128_add_tte(
        D128_POS_INFINITY,
        fnz(false, 0, 5)
    )));
    // +inf + -inf = NaN (invalid: magnitude subtraction of infinities).
    assert!(d128_isNAN(d128_add_tte(
        D128_POS_INFINITY,
        D128_NEG_INFINITY
    )));
    // +inf + +inf = +inf
    let i = d128_add_tte(D128_POS_INFINITY, D128_POS_INFINITY);
    assert!(d128_isINF(i) && !d128_signFlag(i));
    // inf * 0 = NaN.
    assert!(d128_isNAN(d128_multiply_tte(
        D128_POS_INFINITY,
        d128_zero(false, 0)
    )));
    // inf * 2 = inf (sign by product).
    let neg_inf = d128_multiply_tte(D128_NEG_INFINITY, fnz(false, 0, 2));
    assert!(d128_isINF(neg_inf) && d128_signFlag(neg_inf));
    // compare: -inf < finite < +inf.
    assert!(d128_comparePartial(D128_NEG_INFINITY, d128_zero(false, 0)) == CMP754_LT);
    assert!(d128_comparePartial(D128_POS_INFINITY, D128_NEG_INFINITY) == CMP754_GT);
}
