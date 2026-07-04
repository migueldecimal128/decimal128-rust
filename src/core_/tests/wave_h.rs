// Tests for the Phase-3 wave-H print + BID/DPD serde.

use crate::core_::*;
use crate::primitive::U128;

fn p(s: &str) -> D128 {
    d128_parse(s).unwrap()
}

#[cfg(feature = "std")]
#[test]
fn print_auto() {
    assert_eq!(d128_format(p("1.5"), FORMAT_AUTO), "1.5");
    assert_eq!(d128_format(p("123"), FORMAT_AUTO), "123");
    assert_eq!(d128_format(p("100"), FORMAT_AUTO), "100");
    assert_eq!(d128_format(p("0"), FORMAT_AUTO), "0");
    assert_eq!(d128_format(p("-0"), FORMAT_AUTO), "-0");
    assert_eq!(d128_format(p("-7"), FORMAT_AUTO), "-7");
    assert_eq!(d128_format(p("1.23"), FORMAT_AUTO), "1.23");
    assert_eq!(d128_format(p("0.001"), FORMAT_AUTO), "0.001");
    // adjusted exponent below -6 switches to scientific.
    assert_eq!(d128_format(p("1E-10"), FORMAT_AUTO), "1E-10");
    assert_eq!(d128_format(p("Infinity"), FORMAT_AUTO), "Infinity");
    assert_eq!(d128_format(p("-Infinity"), FORMAT_AUTO), "-Infinity");
    assert_eq!(d128_format(p("NaN"), FORMAT_AUTO), "NaN");
    assert_eq!(d128_format(p("sNaN"), FORMAT_AUTO), "sNaN");
    assert_eq!(d128_format(p("-NaN"), FORMAT_AUTO), "-NaN");
}

#[cfg(feature = "std")]
#[test]
fn print_styles() {
    assert_eq!(d128_format(p("1.5"), FORMAT_EXPONENTIAL), "1.5E+0");
    assert_eq!(d128_format(p("15"), FORMAT_EXPONENTIAL), "1.5E+1");
    assert_eq!(d128_format(p("1.5"), FORMAT_ENGINEERING), "1.5");
    assert_eq!(d128_format(p("1.5"), FORMAT_COEFFICIENT_QEXP), "15E-1");
    assert_eq!(d128_format(p("100"), FORMAT_COEFFICIENT_QEXP), "100E+0");
}

#[cfg(feature = "std")]
#[test]
fn print_parse_roundtrip() {
    // Canonical GDAS auto strings round-trip parse -> format.
    for s in [
        "1.5",
        "-1.5",
        "123456",
        "0.001",
        "1E-10",
        "1.234567890123456789012345678901234",
        "9.999999999999999999999999999999999E+6144",
        "0",
        "-0",
    ] {
        assert_eq!(d128_format(p(s), FORMAT_AUTO), s, "roundtrip {s}");
    }
}

fn rt_bid(d: D128) {
    assert!(d128_bitwiseEQ(d128_from_bid128(d128_to_bid128(d)), d));
}
fn rt_dpd(d: D128) {
    assert!(d128_bitwiseEQ(d128_from_dpd128(d128_to_dpd128(d)), d));
}

#[test]
fn serde_roundtrips() {
    for s in [
        "1.5",
        "-1.5",
        "0",
        "-0",
        "0E-6176",
        "100",
        "0.001",
        "1E6000",
        "1E-6000",
        "9999999999999999999999999999999999", // 34 nines
        "1234567890123456789012345678901234",
        "Infinity",
        "-Infinity",
        "NaN",
        "-NaN",
        "sNaN",
        "NaN123456789",
    ] {
        let d = p(s);
        rt_bid(d);
        rt_dpd(d);
        // BID and DPD encode different bit patterns but decode to the same value.
        assert!(d128_bitwiseEQ(
            d128_from_bid128(d128_to_bid128(d)),
            d128_from_dpd128(d128_to_dpd128(d))
        ));
    }
}

#[test]
fn declet_codec_roundtrip() {
    // every 3-digit group round-trips through encode/decode.
    let mut n: i64 = 0;
    while n <= 999 {
        assert!(dpdDecodeDeclet(dpdEncodeDeclet(n)) == n, "declet {n}");
        n += 1;
    }
}

#[test]
fn hex_parsers() {
    // BID Intel hex (comma and single forms).
    assert!(bid128ParseIntelHex("[0000000000000000,0000000000000000]") == Some(U128(0)));
    assert!(bid128ParseIntelHex("[00000000000000000000000000000000]") == Some(U128(0)));
    let v = bid128ParseIntelHex("[0000000000000001,0000000000000002]").unwrap();
    assert!(v.dw1() == 1 && v.dw0() == 2);
    assert!(bid128ParseIntelHex("bad").is_none());
    assert!(bid128ParseIntelHex("[0000000000000000;0000000000000000]").is_none());
    // DPD dectest hex.
    assert!(dpd128ParseDecTestHex("#00000000000000000000000000000000") == Some(U128(0)));
    let w = dpd128ParseDecTestHex("#0000000000000003000000000000000A").unwrap();
    assert!(w.dw1() == 3 && w.dw0() == 0x0A);
    assert!(dpd128ParseDecTestHex("00000000000000000000000000000000").is_none());
}

#[cfg(feature = "std")]
#[test]
fn serde_value_via_string() {
    // Decode a BID/DPD encoding of a parsed value and confirm it prints back.
    for s in ["3.14159", "-2.5", "1000000", "42"] {
        let d = p(s);
        let from_bid = d128_from_bid128(d128_to_bid128(d));
        let from_dpd = d128_from_dpd128(d128_to_dpd128(d));
        assert_eq!(d128_format(from_bid, FORMAT_AUTO), s);
        assert_eq!(d128_format(from_dpd, FORMAT_AUTO), s);
    }
}
