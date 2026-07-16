// Tests for the Phase-3 wave-G required ops: parse, divide, fma, sqrt,
// stripTrailingZeros. Parsing lets inputs/expected be written as strings.

use crate::core_::*;

fn p(s: &str) -> D128 {
    d128_parse(s).unwrap()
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
fn sqrt() {
    // Exact-value and special-class sqrt tuples are covered exhaustively by the
    // shared native/sqrt.txt corpus; retained here is only the correctly-rounded
    // property that the corpus does not assert as a bracket: sqrt(2) is 34 digits,
    // lies between 1.41 and 1.42, and squares back to ~2.
    let r = d128_sqrt_tte(p("2"));
    assert!(d128_digitLen(r) == 34);
    assert!(d128_isLess(p("1.41"), r) && d128_isLess(r, p("1.42")));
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
