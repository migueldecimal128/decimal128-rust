// Tests for the Phase-3 wave-G required ops: parse, divide, fma, sqrt,
// stripTrailingZeros. Parsing lets inputs/expected be written as strings.

use crate::core_::*;

fn p(s: &str) -> D128 {
    return d128_parse(s).unwrap();
}

#[test]
fn parse_basic() {
    let d = p("1.5");
    assert!(!d128_signFlag(d) && d128_qExp(d) == -1 && d128_u128(d).0 == 15);
    let n = p("-0.001");
    assert!(d128_signFlag(n) && d128_qExp(n) == -3 && d128_u128(n).0 == 1);
    // exponent + fraction.
    let e = p("1.5E3");
    assert!(d128_qExp(e) == 2 && d128_u128(e).0 == 15);
    // digit separators.
    assert!(d128_u128(p("1_000")).0 == 1000);
    // specials.
    assert!(d128_isINF(p("Infinity")) && !d128_signFlag(p("Infinity")));
    assert!(d128_isINF(p("-inf")) && d128_signFlag(p("-inf")));
    assert!(d128_isQNAN(p("NaN")));
    assert!(d128_isSNAN(p("sNaN")));
    assert!(d128_isNAN(p("NaN123")) && d128_nanPayload(p("NaN123")).0 == 123);
    // zero.
    assert!(d128_isZER(p("0")) && d128_isZER(p("-0")));
    // syntactic failures.
    assert!(d128_parse("").is_none());
    assert!(d128_parse("1.2.3").is_none());
    assert!(d128_parse("abc").is_none());
    assert!(d128_parse("1e").is_none());
}

#[test]
fn parse_finalize_rounds() {
    // 35 significant digits -> rounded to 34, INEXACT under ctx.
    let ctx = Context::new();
    let v = d128_parse_ctx("1.2345678901234567890123456789012345", &ctx).unwrap();
    assert!(d128_digitLen(v) == 34 && ctx.isSet(Exception754::INEXACT));
}

#[test]
fn divide() {
    assert!(d128_isEqual(d128_divide_tte(p("6"), p("2")), p("3")));
    assert!(d128_isEqual(d128_divide_tte(p("10"), p("4")), p("2.5")));
    assert!(d128_isEqual(d128_divide_tte(p("1"), p("8")), p("0.125")));
    // 1/3 -> 34 digits, inexact.
    let ctx = Context::new();
    let q = d128_divide_ctx(p("1"), p("3"), &ctx);
    assert!(d128_digitLen(q) == 34 && ctx.isSet(Exception754::INEXACT));
    assert!(d128_isLess(p("0.333"), q) && d128_isLess(q, p("0.334")));
    // special cases.
    assert!(d128_isINF(d128_divide_tte(p("1"), p("0"))));
    assert!(d128_signFlag(d128_divide_tte(p("-1"), p("0"))));
    assert!(d128_isNAN(d128_divide_tte(p("0"), p("0"))));
    assert!(d128_isZER(d128_divide_tte(p("0"), p("5"))));
    assert!(d128_isINF(d128_divide_tte(p("Infinity"), p("2"))));
    assert!(d128_isNAN(d128_divide_tte(p("Infinity"), p("Infinity"))));
}

#[test]
fn fma() {
    assert!(d128_isEqual(d128_fma_tte(p("2"), p("3"), p("4")), p("10")));
    assert!(d128_isEqual(
        d128_fma_tte(p("1.5"), p("2"), p("0.5")),
        p("3.5")
    ));
    assert!(d128_isEqual(d128_fma_tte(p("-2"), p("3"), p("10")), p("4")));
    // cancellation: fma(7, 6, -42) = 0.
    assert!(d128_isZER(d128_fma_tte(p("7"), p("6"), p("-42"))));
    // 1e20 * 1e20 + 1 = 10^40 + 1, which exceeds 34 digits, so +1 rounds away.
    assert!(d128_isEqual(
        d128_fma_tte(p("1E20"), p("1E20"), p("1")),
        p("1E40")
    ));
    // but the +1 IS kept when it lands within precision: 1e10*1e10 + 1 = 10^20 + 1.
    assert!(d128_isEqual(
        d128_fma_tte(p("1E10"), p("1E10"), p("1")),
        p("100000000000000000001")
    ));
    // special: 0 * inf + 1 -> NaN.
    assert!(d128_isNAN(d128_fma_tte(p("0"), p("Infinity"), p("1"))));
    // inf + finite a -> inf.
    assert!(d128_isINF(d128_fma_tte(p("Infinity"), p("2"), p("5"))));
}

#[test]
fn sqrt() {
    assert!(d128_isEqual(d128_sqrt_tte(p("4")), p("2")));
    assert!(d128_isEqual(d128_sqrt_tte(p("9")), p("3")));
    assert!(d128_isEqual(d128_sqrt_tte(p("2.25")), p("1.5")));
    assert!(d128_isEqual(d128_sqrt_tte(p("121")), p("11")));
    assert!(d128_isZER(d128_sqrt_tte(p("0"))));
    assert!(d128_isNAN(d128_sqrt_tte(p("-1"))));
    assert!(d128_isINF(d128_sqrt_tte(p("Infinity"))));
    assert!(d128_isNAN(d128_sqrt_tte(p("-Infinity"))));
    // correctly-rounded sqrt(2): 34 digits, between 1.41 and 1.42.
    let r = d128_sqrt_tte(p("2"));
    assert!(d128_digitLen(r) == 34);
    assert!(d128_isLess(p("1.41"), r) && d128_isLess(r, p("1.42")));
    // sqrt(2)^2 rounds back to ~2.
    assert!(d128_isLess(p("1.99"), d128_multiply_tte(r, r)));
}

#[test]
fn strip_trailing_zeros() {
    let z = d128_stripTrailingZeros(p("1.500"), 99);
    assert!(d128_u128(z).0 == 15 && d128_qExp(z) == -1);
    // a value with no trailing zeros is unchanged.
    let u = d128_stripTrailingZeros(p("1.23"), 99);
    assert!(d128_u128(u).0 == 123 && d128_qExp(u) == -2);
    // zero collapses to qExp 0.
    let zz = d128_stripTrailingZeros(p("0.000"), 99);
    assert!(d128_isZER(zz) && d128_qExp(zz) == 0);
}
