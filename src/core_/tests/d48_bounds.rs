// D48 kernel error bounds (D48RustWorkOrder.md Phase 3 gate; Swift
// TestD48Bounds, Zig d48_bounds_test.zig): for every
// resources/d48/transc_truth.txt line (130-digit truth from Python decimal), the
// error of the D48 kernel value in units of its last digit. Each per-function
// count must equal the Zig prototype's and each maximum must be at or below it,
// and every value must stay under the bound the boundary test assumes (10^4;
// pow 10^4 + 1000*10^(sciExp(u)+1)).

use num_bigint::BigUint;

use crate::core_::*;
use crate::primitive::*;

type BI = BigUint;

struct Big {
    neg: bool,
    c: BI,
    q: i64,
}

fn parse_big(tok: &str) -> Big {
    let neg = tok.starts_with('-');
    let body = if neg { &tok[1..] } else { tok };
    let e = body.find('E').expect("truth has no exponent");
    Big {
        neg,
        c: body[..e].parse::<BI>().expect("truth coefficient"),
        q: body[e + 1..].parse::<i64>().expect("truth exponent"),
    }
}

fn bi(x: U320) -> BI {
    let limbs = [
        x.dw0 as u64,
        x.dw1 as u64,
        x.dw2 as u64,
        x.dw3 as u64,
        x.dw4 as u64,
    ];
    BI::from_slice(
        &limbs
            .iter()
            .flat_map(|l| [*l as u32, (*l >> 32) as u32])
            .collect::<Vec<u32>>(),
    )
}

fn ten(k: i64) -> BI {
    BI::from(10u32).pow(k as u32)
}

/// |R - truth| in units of R's last digit (rounded up), R = coeff*10^qExp; a
/// huge sentinel on a sign mismatch or an absurd exponent spread.
fn units_off(neg: bool, coeff: U320, q_exp: i64, t: &Big) -> BI {
    let huge = BI::from(1u32) << 1000usize;
    if neg != t.neg {
        return huge;
    }
    let m = q_exp.min(t.q);
    if (q_exp - m > 250) || (t.q - m > 250) {
        return huge;
    }
    let a = bi(coeff) * ten(q_exp - m);
    let b = &t.c * ten(t.q - m);
    let diff = if a >= b { a - b } else { b - a };
    let unit = ten(q_exp - m);
    (diff + &unit - BI::from(1u32)) / unit
}

#[test]
fn kernel_errors_at_or_below_zig_maxima() {
    // Zig prototype (decimal128-zig d48_bounds_test.zig, 2026-11-09): count and
    // maximum error per function on the same vectors.
    let zig: [(&str, usize, u64); 5] = [
        ("exp", 400, 42),
        ("exp10", 378, 41),
        ("ln", 400, 93),
        ("log10", 400, 42),
        ("pow", 400, 3764),
    ];
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/d48/transc_truth.txt");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let mut n: std::collections::HashMap<String, usize> = Default::default();
    let mut max_err: std::collections::HashMap<String, BI> = Default::default();
    let mut over = 0;
    let bound = BI::from(10_000u32);
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tok: Vec<&str> = line.split(' ').collect();
        let func = tok[0];
        let x = d128_parse(tok[1]).expect("x");
        let (y, arrow) = if tok[2] != "->" {
            (Some(d128_parse(tok[2]).expect("y")), 3)
        } else {
            (None, 2)
        };
        let truth = parse_big(tok[arrow + 1]);
        let x48 = d48_fromD128(x, d128_signFlag(x));

        let mut limit = bound.clone();
        let err = match func {
            "exp" => {
                if d128_sciExp(x) >= 6 {
                    continue;
                }
                let s = expScaled_d48(x);
                units_off(false, d48_u320(s.z), d48_qExp(s.z) + s.n, &truth)
            }
            "exp10" => {
                if d48_toLongOrMin(x48) != i64::MIN {
                    continue; // exact integer power
                }
                let s = exp10Scaled_d48(x48);
                units_off(false, d48_u320(s.z), d48_qExp(s.z) + s.n, &truth)
            }
            "ln" | "log10" => {
                let r = d48_logMagnitude(x48, func == "log10");
                units_off(d48_signFlag(r), d48_u320(r), d48_qExp(r), &truth)
            }
            "pow" => {
                let y = y.expect("pow needs y");
                let u = d48_multiply(
                    d48_fromD128(y, d128_signFlag(y)),
                    d48_logMagnitude(x48, true),
                );
                if d48_toLongOrMin(u) != i64::MIN {
                    continue;
                }
                let s = exp10Scaled_d48(u);
                limit = &bound + BI::from(1000u32) * ten((d48_sciExp(u) + 1).max(0));
                units_off(false, d48_u320(s.z), d48_qExp(s.z) + s.n, &truth)
            }
            _ => panic!("unknown fn {func}"),
        };
        *n.entry(func.to_string()).or_default() += 1;
        let m = max_err.entry(func.to_string()).or_default();
        if err > *m {
            *m = err.clone();
        }
        if err > limit {
            over += 1;
        }
    }
    let mut bad = Vec::new();
    for (func, count, max) in zig {
        let m = max_err.get(func).cloned().unwrap_or_default();
        let c = n.get(func).copied().unwrap_or(0);
        println!("BOUNDS {func}: n={c} D48 max {m} units (Zig: n={count} max {max})");
        if (c != count) || (m > BI::from(max)) {
            bad.push(format!(
                "{func}: n={c} max {m}, want n={count} and max at or below {max}"
            ));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
    assert_eq!(over, 0, "kernel values outside the boundary-test bound");
}
