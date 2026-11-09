// The D48 domain (D48RustWorkOrder.md Phase 2; Swift TestD48): every D48
// operation against the Python decimal prec=48 oracle in resources/d48/ops.txt
// (22,505 vectors, from decimal128-workorder/d48-prototype/gen_d48_vectors.py),
// bit for bit -- sign, qExp and coefficient; a zero result only has to be zero
// (the domain has no -0 and no zero cohort). Plus the Zig prototype's unit
// tests, ported through Swift.

use crate::core_::*;
use crate::primitive::*;

fn d48(s: &str) -> D48 {
    d48_parse(s)
}

/// A U320 in decimal (19-digit chunks through the 320/160 divide).
fn decimal(x: U320) -> String {
    if x.is_zero() {
        return "0".to_string();
    }
    let mut chunks: Vec<u64> = Vec::new();
    let mut v = x;
    let ten19 = U192::from_dw0(10_000_000_000_000_000_000u64 as i64);
    while !v.is_zero() {
        let qr = divRem_320_160_mg(v, ten19);
        chunks.push(qr.rem().dw0 as u64);
        v = qr.quot();
    }
    let mut s = chunks.last().unwrap().to_string();
    for c in chunks.iter().rev().skip(1) {
        s += &format!("{c:019}");
    }
    s
}

fn show(v: D48) -> String {
    format!(
        "{}{}E{}",
        if d48_signFlag(v) { "-" } else { "" },
        decimal(d48_u320(v)),
        d48_qExp(v)
    )
}

fn same_d48(got: D48, want: D48) -> bool {
    if d48_isZero(want) {
        return d48_isZero(got);
    }
    (got.qExpAndSignBit == want.qExpAndSignBit) && (d48_u160(got) == d48_u160(want))
}

/// Run `op args -> expected` lines; returns (total, failing lines with what D48
/// gave).
fn run_vectors<'a>(lines: impl Iterator<Item = &'a str>) -> (usize, Vec<String>) {
    let mut total = 0;
    let mut failures = Vec::new();
    for line in lines {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tok: Vec<&str> = line.split(' ').collect();
        let op = tok[0];
        let arrow = tok
            .iter()
            .position(|t| *t == "->")
            .unwrap_or_else(|| panic!("no '->': {line}"));
        let args: Vec<D48> = tok[1..arrow].iter().map(|s| d48(s)).collect();
        let expected = tok[arrow + 1];
        total += 1;
        let (ok, got) = match op {
            "cmp" => {
                let r = d48_cmpMag(args[0], args[1]);
                (r == expected.parse::<i64>().unwrap(), r.to_string())
            }
            "tol" => {
                let r = d48_toLongOrMin(args[0]);
                let want = if expected == "MIN" {
                    i64::MIN
                } else {
                    expected.parse::<i64>().unwrap()
                };
                (r == want, r.to_string())
            }
            _ => {
                let r = match op {
                    "add" => d48_add(args[0], args[1]),
                    "sub" => d48_subtract(args[0], args[1]),
                    "mul" => d48_multiply(args[0], args[1]),
                    "sqr" => d48_square(args[0]),
                    "div" => d48_divide(args[0], args[1]),
                    "fma" => d48_fma(args[0], args[1], args[2]),
                    "sqrt" => d48_sqrt(args[0]),
                    "rta" => d48_roundToIntegralTiesToAway(args[0]),
                    "rtn" => d48_roundToIntegralTowardNegative(args[0]),
                    _ => panic!("unknown op {op}"),
                };
                (same_d48(r, d48(expected)), show(r))
            }
        };
        if !ok {
            failures.push(format!("{line}  got {got}"));
        }
    }
    (total, failures)
}

#[cfg(feature = "std")]
#[test]
fn matches_python_decimal_prec48_oracle() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/d48/ops.txt");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let (total, failures) = run_vectors(text.lines());
    println!("d48/ops.txt: {total} vectors, {} failures", failures.len());
    for f in failures.iter().take(20) {
        println!("D48 FAIL: {f}");
    }
    assert_eq!(total, 22_505);
    assert!(
        failures.is_empty(),
        "{} of {total} D48 vectors failed",
        failures.len()
    );
}

/// The gate's bite check: a corrupted expected value is reported.
#[test]
fn corrupted_expected_value_is_reported() {
    let good = "mul -82004105643687E169 10000000000000E-325 -> -820041056436870000000000000E-156";
    let bad = "mul -82004105643687E169 10000000000000E-325 -> -820041056436870000000000001E-156";
    assert!(run_vectors([good].into_iter()).1.is_empty());
    assert_eq!(run_vectors([bad].into_iter()).1.len(), 1);
}

// MARK: - Zig prototype unit tests, ported

fn f(sign: bool, q_exp: i64, coeff: &str) -> D48 {
    d48(&format!("{}{coeff}E{q_exp}", if sign { "-" } else { "" }))
}

fn nines(n: usize) -> String {
    "9".repeat(n)
}

fn minus_one(x: U320) -> U320 {
    sub_320_320x320(x, U320::from_dw0(1))
}

#[test]
fn pack_unpack_sign_qexp_three_limbs() {
    let a = f(true, -1234, &nines(48));
    assert_eq!(d48_qExp(a), -1234);
    assert!(d48_signFlag(a));
    assert_eq!(d48_digitLen(a), 48);
    assert!(!d48_signFlag(d48_negated(a)));
    assert!(d48_isZero(D48_ZERO));
}

#[test]
fn multiply_keeps_exact_products_rounds_wide_ones() {
    let z = d48_multiply(f(false, 2, "6"), f(true, 3, "7")); // 6e2 * -7e3 = -42e5
    assert!(d48_signFlag(z) && (d48_qExp(z) == 5) && (show(z) == "-42E5"));
    // (10^48 - 1)^2 = 10^96 - 2*10^48 + 1 -> rounds to 99..98 (48 digits), qExp 48.
    let sq = d48_square(f(false, 0, &nines(48)));
    assert!((d48_digitLen(sq) == 48) && (d48_qExp(sq) == 48));
    assert_eq!(show(sq), nines(47) + "8E48");
    assert_eq!(show(d48_fromInt32(-9)), "-9E0");
}

#[test]
fn finalize_rounds_and_rescales() {
    // 49 nines -> 10^48 after rounding -> 10^47 at qExp 2.
    let d = d48_finalize_320(
        false,
        0,
        minus_one(mulPow10_320(U320::from_dw0(1), 49)),
        RESIDUE_EXACT,
    );
    assert_eq!(show(d), format!("1{}E2", "0".repeat(47)));
    // 10^95 + 5*10^47: drop 48 -> 10^47 (even), exactly half -> keep; with a
    // sticky incoming residue -> round up.
    let c = add_320_320x320(
        mulPow10_320(U320::from_dw0(1), 95),
        mulPow10_320(U320::from_dw0(5), 47),
    );
    assert_eq!(
        show(d48_finalize_320(false, 0, c, RESIDUE_EXACT)),
        format!("1{}E48", "0".repeat(47))
    );
    assert_eq!(
        show(d48_finalize_320(false, 0, c, RESIDUE_LT_HALF)),
        format!("1{}1E48", "0".repeat(46))
    );
}

#[test]
fn cmp_mag_aligns_exponents() {
    assert_eq!(d48_cmpMag(f(false, 2, "5"), f(false, 0, "5")), 1);
    assert_eq!(d48_cmpMag(f(false, 0, "12"), f(false, -1, "120")), 0);
    assert_eq!(d48_cmpMag(f(true, 0, "3"), f(false, 0, "9")), -1);
    assert_eq!(d48_cmpMag(f(false, 100000, "1"), f(false, -100000, "7")), 1); // huge gap
    assert_eq!(d48_cmpMag(D48_ZERO, f(false, -100000, "7")), -1);
    assert_eq!(d48_cmpMag(D48_ZERO, D48_ZERO), 0);
}

#[test]
fn fma_basic_cancellation_and_worst_case_sum() {
    assert_eq!(
        show(d48_fma(
            f(false, 0, "3"),
            f(false, 0, "4"),
            f(false, 0, "5")
        )),
        "17E0"
    );
    assert!(d48_isZero(d48_fma(
        f(false, 0, "3"),
        f(false, 0, "4"),
        f(true, 0, "12")
    )));
    // x = y = c = 10^48 - 1 at every exponent gap: the like-sign sum stays < 10^96.
    let n = nines(48);
    for gap in -200..=200 {
        let r = d48_fma(f(false, 0, &n), f(false, 0, &n), f(false, gap, &n));
        assert_eq!(d48_digitLen(r), 48, "gap {gap}");
    }
}

#[test]
fn divide_pads_exact_quotients_to_48_digits() {
    let r = d48_divide(f(false, 0, "6"), f(false, 0, "3")); // 2*10^47 at qExp -47
    assert_eq!(show(r), format!("2{}E-47", "0".repeat(47)));
    assert_eq!(
        show(d48_divide(f(false, 0, "1"), f(false, 0, "3"))),
        format!("{}E-48", "3".repeat(48))
    );
    assert_eq!(
        show(d48_divide(f(false, 0, "2"), f(true, 0, "3"))),
        format!("-{}7E-48", "6".repeat(47))
    );
}

#[test]
fn square_root() {
    assert_eq!(d48_sciExp(d48_sqrt(f(false, 0, "4"))), 0);
    assert!(d48_isZero(d48_sqrt(D48_ZERO)));
    assert_eq!(
        show(d48_sqrt(f(false, 0, "2"))),
        "141421356237309504880168872420969807856967187538E-47"
    );
}

#[test]
fn round_to_integral_and_to_long() {
    assert_eq!(
        show(d48_roundToIntegralTiesToAway(f(false, -1, "25"))),
        "3E0"
    );
    assert_eq!(
        show(d48_roundToIntegralTiesToAway(f(true, -1, "25"))),
        "-3E0"
    );
    assert_eq!(
        show(d48_roundToIntegralTowardNegative(f(false, -1, "27"))),
        "2E0"
    );
    assert_eq!(
        show(d48_roundToIntegralTowardNegative(f(true, -1, "21"))),
        "-3E0"
    );
    assert!(d48_isZero(d48_roundToIntegralTiesToAway(f(
        false, -200, "7"
    ))));
    assert_eq!(
        show(d48_roundToIntegralTowardNegative(f(true, -200, "7"))),
        "-1E0"
    );
    assert_eq!(d48_toLongOrMin(D48_ZERO), 0);
    assert_eq!(d48_toLongOrMin(f(false, 2, "5")), 500);
    assert_eq!(d48_toLongOrMin(f(true, 0, "42")), -42);
    assert_eq!(d48_toLongOrMin(f(false, -1, "25")), i64::MIN);
    assert_eq!(d48_toLongOrMin(f(false, -2, "100")), 1);
    assert_eq!(d48_toLongOrMin(f(true, 0, "9223372036854775808")), i64::MIN); // -2^63 itself
}
