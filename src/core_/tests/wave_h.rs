// Tests for the Phase-3 wave-H print + BID/DPD serde.

use crate::core_::tests::serde_hex::{bid128ParseIntelHex, dpd128ParseDecTestHex};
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

// Decode tests for the decimal64 (BID) decoder d128_from_bid64. decimal64 is a
// strict subset of decimal128, so decoding a 64-bit BID word is exact: the result
// must equal the same value built from the Core factories. Decode-only scope.
#[test]
fn bid64_decode() {
    fn check(bits: u64, expected: D128, label: &str) {
        let decoded = d128_from_bid64(bits as i64);
        assert!(d128_bitwiseEQ(decoded, expected), "bid64 decode [{label}]");
    }

    // Case A finite (leading digit 0..7)
    check(
        0x31C0_0000_0000_0001,
        decimalFNZ_64x64(false, 0, 1, 0),
        "one",
    );
    check(
        0xB1C0_0000_0000_0001,
        decimalFNZ_64x64(true, 0, 1, 0),
        "negOne",
    );
    check(
        0x31C0_0000_0000_0064,
        decimalFNZ_64x64(false, 0, 100, 0),
        "hundred_q0",
    );
    check(
        0x3180_0000_0000_0064,
        decimalFNZ_64x64(false, -2, 100, 0),
        "oneDotZeroZero",
    );
    check(
        0x31C0_0000_0000_0007,
        decimalFNZ_64x64(false, 0, 7, 0),
        "seven",
    );

    // Case B (leading digit 8): combination 6940 -> prefix 8, coeff = 8*2^50 + 5.
    check(
        (6940u64 << 50) | 5,
        decimalFNZ_64x64(false, 0, (8i64 << 50) | 5, 0),
        "caseB_prefix8",
    );

    // Non-canonical finite (prefix 9, coeff > 10^16-1) canonicalizes to zero.
    check(
        6941u64 << 50,
        d128_zero(false, 0),
        "caseB_prefix9_noncanonical",
    );

    check(0x31C0_0000_0000_0000, d128_zero(false, 0), "posZero_q0");

    // specials
    check(0x7800_0000_0000_0000, d128_infinity(false), "posInfinity");
    check(0xF800_0000_0000_0000, d128_infinity(true), "negInfinity");
    check(
        0x7C00_0000_0000_0000,
        d128_nan_64x64(false, false, 0, 0),
        "posQNaN",
    );
    check(
        0x7E00_0000_0000_0000,
        d128_nan_64x64(false, true, 0, 0),
        "posSNaN",
    );
    check(
        0xFC00_0000_0000_0000,
        d128_nan_64x64(true, false, 0, 0),
        "negQNaN",
    );

    // NaN payloads
    check(
        0x7C00_0000_0000_3039,
        d128_nan_64x64(false, false, 12345, 0),
        "qnan_payload_12345",
    );
    check(
        0x7E00_0000_0000_3039,
        d128_nan_64x64(false, true, 12345, 0),
        "snan_payload_12345",
    );
    // 15-digit max canonical payload (10^15-1); non-canonical (10^15) -> zero.
    check(
        0x7C00_0000_0000_0000 | 999_999_999_999_999,
        d128_nan_64x64(false, false, 999_999_999_999_999, 0),
        "qnan_payload_max15",
    );
    check(
        0x7C00_0000_0000_0000 | 1_000_000_000_000_000,
        d128_nan_64x64(false, false, 0, 0),
        "qnan_payload_noncanonical",
    );
}

// Decode tests for the decimal64 (DPD) decoder d128_from_dpd64. decimal64 is a
// strict subset of decimal128, so decoding a 64-bit DPD word is exact: the result
// must equal the same value built from the Core factories. Decode-only scope.
#[test]
fn dpd64_decode() {
    fn check(bits: u64, expected: D128, label: &str) {
        let decoded = d128_from_dpd64(bits as i64);
        assert!(d128_bitwiseEQ(decoded, expected), "dpd64 decode [{label}]");
    }

    // Case A finite (leading digit 0..7)
    check(
        0x2238_0000_0000_0001,
        decimalFNZ_64x64(false, 0, 1, 0),
        "one",
    );
    check(
        0xA238_0000_0000_0001,
        decimalFNZ_64x64(true, 0, 1, 0),
        "negOne",
    );
    check(
        0x2238_0000_0000_0007,
        decimalFNZ_64x64(false, 0, 7, 0),
        "seven",
    );
    check(
        0x2238_0000_0000_0400,
        decimalFNZ_64x64(false, 0, 1000, 0),
        "thousand",
    );
    check(
        0x2230_0000_0000_0080,
        decimalFNZ_64x64(false, -2, 100, 0),
        "oneDotZeroZero",
    );
    // leading digit d0 folds in at 10^15.
    check(
        0x2638_0000_0000_0000,
        decimalFNZ_64x64(false, 0, 1_000_000_000_000_000, 0),
        "tenToThe15_leadingDigit",
    );

    // Case B (leading digit 9)
    check(
        0x6E38_0000_0000_0000,
        decimalFNZ_64x64(false, 0, 9_000_000_000_000_000, 0),
        "caseB_nineLeading",
    );

    // zeros
    check(0x2238_0000_0000_0000, d128_zero(false, 0), "posZero_q0");
    check(0xA238_0000_0000_0000, d128_zero(true, 0), "negZero_q0");

    // specials
    check(0x7800_0000_0000_0000, d128_infinity(false), "posInfinity");
    check(0xF800_0000_0000_0000, d128_infinity(true), "negInfinity");
    check(
        0x7C00_0000_0000_0000,
        d128_nan_64x64(false, false, 0, 0),
        "posQNaN",
    );
    check(
        0x7E00_0000_0000_0000,
        d128_nan_64x64(false, true, 0, 0),
        "posSNaN",
    );
    check(
        0xFC00_0000_0000_0000,
        d128_nan_64x64(true, false, 0, 0),
        "negQNaN",
    );

    // NaN payloads (DPD declets)
    check(
        0x7C00_0000_0000_0005,
        d128_nan_64x64(false, false, 5, 0),
        "qnan_payload_5",
    );
    check(
        0x7C00_0000_0000_0400,
        d128_nan_64x64(false, false, 1000, 0),
        "qnan_payload_1000",
    );
    check(
        0x7E00_0000_0000_0005,
        d128_nan_64x64(false, true, 5, 0),
        "snan_payload_5",
    );
}

// Telco corpus cross-check for d128_from_dpd64: telco.testr holds each duration
// as a dpd64 word; telco.testb holds the SAME durations as plain big-endian
// uint64 integers. Every record must decode to FNZ(false, 0, duration). Both the
// 10-record smoke files and the 1e6 primary workload are checked (the latter is
// skipped if absent). Files carry a trailing partial byte; only whole 8-byte
// records are read.
#[cfg(feature = "std")]
#[test]
fn dpd64_telco_cross_check() {
    fn cross_check(r_path: &std::path::Path, b_path: &std::path::Path) -> usize {
        let r_bytes = std::fs::read(r_path).expect("read testr");
        let b_bytes = std::fs::read(b_path).expect("read testb");
        let records = r_bytes.len() / 8;
        assert_eq!(
            records,
            b_bytes.len() / 8,
            "testr/testb record count mismatch"
        );
        let mut checked = 0;
        for i in 0..records {
            let off = i * 8;
            let dpd = u64::from_be_bytes(r_bytes[off..off + 8].try_into().unwrap());
            let dur = u64::from_be_bytes(b_bytes[off..off + 8].try_into().unwrap());
            let decoded = d128_from_dpd64(dpd as i64);
            // The 1e6 telco workload contains zero durations; decimalFNZ_64x64 is
            // finite-NON-zero (its verify build panics on a zero coefficient), so
            // build the zero encoding via d128_zero instead.
            let expected = if dur == 0 {
                d128_zero(false, 0)
            } else {
                decimalFNZ_64x64(false, 0, dur as i64, 0)
            };
            assert!(
                d128_bitwiseEQ(decoded, expected),
                "dpd64 telco mismatch at record {i}: dpd={dpd:#018x} dur={dur}"
            );
            checked += 1;
        }
        checked
    }

    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/telco");

    // 10-record smoke files (always present).
    let n = cross_check(&base.join("telco.testr"), &base.join("telco.testb"));
    assert_eq!(n, 10, "expected 10 telco smoke records");

    // 1e6 primary workload (skip if the big files are absent).
    let big_r = base.join("expon180.1e6r");
    let big_b = base.join("expon180.1e6b");
    if big_r.exists() && big_b.exists() {
        let m = cross_check(&big_r, &big_b);
        assert_eq!(m, 1_000_000, "expected 1e6 telco records");
    }
}

// Validates d128_from_bid64 against the Intel readtest.in reference
// bid64_to_bid128 conversion vectors (exact widening). Two NaN classes are
// skipped: sNaN inputs (convertFormat quiets + signals INVALID -> nonzero flags)
// and quiet-NaN payloads that libbid left-justifies (x10^18; we preserve the raw
// payload). Raw NaN-payload decode is covered by bid64_decode above.
#[cfg(feature = "std")]
#[test]
fn bid64_to_bid128_oracle() {
    // operands whose expected result left-justifies the NaN payload (libbid bug).
    let skip: [&str; 7] = [
        "7c00000000000001",
        "7c00000100000000",
        "7c00003b9aca0000",
        "7cf0000000000001",
        "fc00000000000001",
        "fc00000100000000",
        "fcf0000000000001",
    ];

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("resources/rosetta/intel/readtest.in");
    let text = std::fs::read_to_string(&path).expect("read readtest.in");

    let mut checked = 0;
    for raw in text.lines() {
        let line = raw.split("--").next().unwrap_or(raw);
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 5 || f[0] != "bid64_to_bid128" {
            continue;
        }
        // (1) convertFormat signaled (sNaN -> qNaN + invalid): raw decode differs.
        if u32::from_str_radix(f[4], 16).unwrap_or(0) != 0 {
            continue;
        }
        let op16 = f[2].trim_start_matches('[').trim_end_matches(']');
        // (2) libbid NaN-payload left-justify bug: preserve raw payload instead.
        if skip.contains(&op16) {
            continue;
        }
        let res32 = f[3].trim_start_matches('[').trim_end_matches(']');
        let bid64 = match u64::from_str_radix(op16, 16) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let res = match u128::from_str_radix(res32, 16) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let expected = d128_from_bid128(U128(res));
        let decoded = d128_from_bid64(bid64 as i64);
        assert!(
            d128_bitwiseEQ(decoded, expected),
            "bid64_to_bid128 mismatch: {line}"
        );
        checked += 1;
    }
    // 173 lines - 14 sNaN (flag 01) - 7 skipCases = 152 exact widening vectors.
    assert!(
        checked >= 150,
        "expected ~152 bid64_to_bid128 vectors, only checked {checked}"
    );
}
