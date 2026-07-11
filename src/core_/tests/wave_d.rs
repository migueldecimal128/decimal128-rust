// Tests for the Phase-3 wave-D finalize pipeline + D38 engine.

use crate::core_::*;
use crate::primitive::*;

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

/// Asserts a finite-nonzero D128 has the given sign/qExp/coefficient.
fn assert_fnz(d: D128, sign: bool, q_exp: i64, coeff: u128) {
    assert!(d128_signFlag(d) == sign, "sign");
    assert!(d128_qExp(d) == q_exp, "qExp: got {}", d128_qExp(d));
    assert!(d128_u128(d).0 == coeff, "coeff: got {}", d128_u128(d).0);
}

#[test]
fn finalize_fast_path_and_rounding() {
    // Canonical, <= 34 digits, EXACT -> passes through unchanged.
    assert_fnz(
        finalize_128_quiet(false, 5, U128(12345), 0),
        false,
        5,
        12345,
    );

    let p34 = pow10U128(34).0; // 10^34, 35 digits
    let p33 = pow10U128(33).0; // 10^33

    // 10^34 EXACT -> scale by 10 exactly -> 10^33 e1.
    assert_fnz(finalize_128_quiet(false, 0, U128(p34), 0), false, 1, p33);

    // 10^34 + 5 -> /10 = 10^33 rem 5 (HALF); 10^33 is even -> no round-up.
    assert_fnz(
        finalize_128_quiet(false, 0, U128(p34 + 5), 0),
        false,
        1,
        p33,
    );

    // 10^34 + 15 -> /10 = 10^33 + 1 rem 5 (HALF); odd -> round up.
    assert_fnz(
        finalize_128_quiet(false, 0, U128(p34 + 15), 0),
        false,
        1,
        p33 + 2,
    );
}

#[test]
fn finalize_256_reduction() {
    // 10^40 (41 digits) reduces to 34 digits: /10^7 = 10^33 e7.
    let x = u256_of_pow10(40);
    let d = finalize_256_ctxnull(false, 0, x, 0, Round::ROUND_TIES_TO_EVEN, None);
    assert_fnz(d, false, 7, pow10U128(33).0);
}

#[test]
fn finalize_ctx_sets_inexact() {
    let ctx = Context::new();
    let p34 = pow10U128(34).0;
    // 10^34 + 15 rounds (HALF, odd) -> inexact.
    let _ = finalize_128_ctxnull(
        false,
        0,
        U128(p34 + 15),
        0,
        Round::ROUND_TIES_TO_EVEN,
        Some(&ctx),
    );
    assert!(ctx.isSet(Exception754::INEXACT));

    // An exact result raises nothing.
    let ctx2 = Context::new();
    let _ = finalize_128_ctxnull(
        false,
        5,
        U128(12345),
        0,
        Round::ROUND_TIES_TO_EVEN,
        Some(&ctx2),
    );
    assert!(ctx2.raw() == 0);
}

#[test]
fn finalize_clamping_and_overflow() {
    // qExp 6120 with a 1-digit coeff: clamps to qExp 6111, coeff * 10^9.
    assert_fnz(
        finalize_128_quiet(false, 6120, U128(5), 0),
        false,
        6111,
        5_000_000_000,
    );

    // qExp 6120 with a 34-digit coeff cannot clamp -> overflow -> infinity (TTE).
    let big = pow10U128(33).0; // 34 digits
    let d = finalize_128_quiet(false, 6120, U128(big), 0);
    assert!(d128_isINF(d) && !d128_signFlag(d));
}

#[test]
fn finalize_overflow_underflow_helpers() {
    assert!(d128_isINF(finalizeOverflow_ctxnull(
        false,
        Round::ROUND_TIES_TO_EVEN,
        None
    )));
    // toward zero: largest finite instead of infinity.
    let mf = finalizeOverflow_ctxnull(false, Round::ROUND_TOWARD_ZERO, None);
    assert_fnz(mf, false, 6111, pow10U128(34).0 - 1);

    // fully-swamped underflow: TTE -> zero; toward +inf (positive) -> min finite.
    assert!(d128_isZER(finalizeUnderflowFullySwamped(
        false,
        Round::ROUND_TIES_TO_EVEN,
        None
    )));
    let mn = finalizeUnderflowFullySwamped(false, Round::ROUND_TOWARD_POSITIVE, None);
    assert_fnz(mn, false, -6176, 1);
}

#[test]
fn finalize_subnormal() {
    // qExp below -6176 diverts to the subnormal region. coeff 12345 at qExp
    // -6180 -> truncate 4 digits: 12345/10^4 = 1 rem 2345 -> 1 e-6176, inexact.
    let ctx = Context::new();
    let d = finalize_128_ctxnull(
        false,
        -6180,
        U128(12345),
        0,
        Round::ROUND_TIES_TO_EVEN,
        Some(&ctx),
    );
    assert_fnz(d, false, -6176, 1);
    assert!(ctx.isSet(Exception754::UNDERFLOW) && ctx.isSet(Exception754::INEXACT));
}

#[test]
fn d38_multiply_basic() {
    let a = D38::from_sign_qexp(false, 2, 7, 0); // 7 e2
    let b = D38::from_sign_qexp(true, 3, 6, 0); // 6 e3
    let z = d38_multiply(a, b);
    assert!(d38_signFlag(z) && d38_qExp(z) == 5 && d38_u128(z).0 == 42);
    assert!(!d38_isZero(z));
}

#[test]
fn d38_multiply_scaledown() {
    // 10^20 e20 squared = 10^40 e40 (41 digits) -> reduce to 38 -> 10^37 e43.
    let c = pow10U128(20);
    let a = D38::from_sign_qexp(false, 20, c.dw0(), c.dw1());
    let z = d38_multiply(a, a);
    assert!(!d38_signFlag(z));
    assert!(d38_qExp(z) == 43);
    assert!(d38_u128(z).0 == pow10U128(37).0);
    assert!(d38_digitLen(z) == 38);
}
