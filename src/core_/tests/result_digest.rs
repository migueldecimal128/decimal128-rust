// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT
// Result digests (PortParityCheckWorkOrder.md, check C1). Every core computes
// the digests in resources/rosetta/digests.tsv from the same generated inputs:
// a hash of the BID128 result and the exception flags of every call. A
// difference in any result, in any port, changes the digest. The generator,
// operands and hash are specified in resources/rosetta/digests.md.
//
// Lines whose digest is "-" are computed and printed, for recording. Set
// PARITY_DIGEST_RECORD=1 to print every line instead of checking it.

use crate::core_::*;

/// SplitMix64, as in digests.md.
struct DigestRng {
    state: u64,
}

/// The SplitMix64 output function.
fn digest_mix(z_in: u64) -> u64 {
    let mut z = z_in;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn digest_next(rng: &mut DigestRng) -> u64 {
    rng.state = rng.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    digest_mix(rng.state)
}

/// A decimal operand string (digests.md, "Operands").
fn digest_decimal_string(rng: &mut DigestRng) -> String {
    let c = digest_next(rng) % 16;
    if c == 0 {
        let k = digest_next(rng) % 6;
        if k == 0 {
            return String::from("NaN");
        }
        if k == 1 {
            return String::from("-NaN");
        }
        if k == 2 {
            return String::from("sNaN");
        }
        if k == 3 {
            return String::from("Inf");
        }
        if k == 4 {
            return String::from("-Inf");
        }
        let s = digest_next(rng) % 2;
        let e = (digest_next(rng) % 41) as i64 - 20;
        return format!("{}0E{}", if s == 1 { "-" } else { "" }, e);
    }
    let s = digest_next(rng) % 2;
    let n = 1 + (digest_next(rng) % 34) as i64;
    let mut text = String::new();
    if s == 1 {
        text.push('-');
    }
    let mut i = 0;
    while i < n {
        let d = (digest_next(rng) % 10) as u8;
        text.push((b'0' + d) as char);
        i += 1;
    }
    let q: i64;
    if c <= 2 {
        q = (digest_next(rng) % 12288) as i64 - 6176;
    } else {
        let e = (digest_next(rng) % 41) as i64 - 20;
        q = e - (n - 1);
    }
    text.push_str(&format!("E{}", q));
    text
}

fn digest_decimal(rng: &mut DigestRng) -> D128 {
    let text = digest_decimal_string(rng);
    match d128_parse(&text) {
        Some(x) => x,
        None => panic!("digest operand did not parse: {text}"),
    }
}

/// An integer operand in [-1000, 1000].
fn digest_integer(rng: &mut DigestRng) -> i64 {
    (digest_next(rng) % 2001) as i64 - 1000
}

/// One call of `op`, drawing its operands in argument order.
fn digest_call(op: &str, rng: &mut DigestRng, mode: Round, ctx: &Context) -> D128 {
    let c = Some(ctx);
    if op == "sqrt" {
        return d128_sqrt_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "exp" {
        return d128_exp_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "exp10" {
        return d128_exp10_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "expm1" {
        return d128_expm1_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "exp10m1" {
        return d128_exp10m1_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "exp2" {
        return d128_exp2_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "exp2m1" {
        return d128_exp2m1_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "log2" {
        return d128_log2_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "rSqrt" {
        return d128_rSqrt_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "sinh" {
        return d128_sinh_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "cosh" {
        return d128_cosh_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "tanh" {
        return d128_tanh_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "asinh" {
        return d128_asinh_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "acosh" {
        return d128_acosh_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "atanh" {
        return d128_atanh_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "sin" {
        return d128_sin_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "cos" {
        return d128_cos_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "tan" {
        return d128_tan_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "asin" {
        return d128_asin_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "acos" {
        return d128_acos_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "atan" {
        return d128_atan_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "sinPi" {
        return d128_sinPi_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "cosPi" {
        return d128_cosPi_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "tanPi" {
        return d128_tanPi_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "asinPi" {
        return d128_asinPi_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "acosPi" {
        return d128_acosPi_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "atanPi" {
        return d128_atanPi_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "log" {
        return d128_log_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "logp1" {
        return d128_logp1_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "log10" {
        return d128_log10_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "log10p1" {
        return d128_log10p1_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if op == "log2p1" {
        return d128_log2p1_rnd_ctxnull(digest_decimal(rng), mode, c);
    }
    if (op == "compound") || (op == "pown") || (op == "rootn") {
        let x = digest_decimal(rng);
        let n = digest_integer(rng);
        if op == "compound" {
            return d128_compound_rnd_ctxnull(x, n, mode, c);
        }
        if op == "pown" {
            return d128_pown_rnd_ctxnull(x, n, mode, c);
        }
        return d128_rootn_rnd_ctxnull(x, n, mode, c);
    }
    let x = digest_decimal(rng);
    let y = digest_decimal(rng);
    if op == "add" {
        return d128_add_rnd_ctxnull(x, y, mode, c);
    }
    if op == "subtract" {
        return d128_subtract_rnd_ctxnull(x, y, mode, c);
    }
    if op == "multiply" {
        return d128_multiply_rnd_ctxnull(x, y, mode, c);
    }
    if op == "divide" {
        return d128_divide_rnd_ctxnull(x, y, mode, c);
    }
    if op == "pow" {
        return d128_pow_rnd_ctxnull(x, y, mode, c);
    }
    if op == "powr" {
        return d128_powr_rnd_ctxnull(x, y, mode, c);
    }
    if op == "hypot" {
        return d128_hypot_rnd_ctxnull(x, y, mode, c);
    }
    if op == "quantize" {
        return d128_quantize_rnd_ctxnull(x, y, mode, c);
    }
    // The first operand drawn is the first argument: atan2(y, x) is called with (x, y) here.
    if op == "atan2" {
        return d128_atan2_rnd_ctxnull(x, y, mode, c);
    }
    if op == "atan2Pi" {
        return d128_atan2Pi_rnd_ctxnull(x, y, mode, c);
    }
    if op == "fma" {
        let z = digest_decimal(rng);
        return d128_fma_rnd_ctxnull(x, y, z, mode, c);
    }
    panic!("digests.tsv: unknown op {op}");
}

const DIGEST_MODES: [Round; 5] = [
    Round::ROUND_TIES_TO_EVEN,
    Round::ROUND_TIES_TO_AWAY,
    Round::ROUND_TOWARD_ZERO,
    Round::ROUND_TOWARD_POSITIVE,
    Round::ROUND_TOWARD_NEGATIVE,
];

/// The digest of one table line (digests.md, "Digest").
fn digest_line(op: &str, mode: usize, count: i64, seed: u64) -> u64 {
    let mut rng = DigestRng { state: seed };
    let mut h: u64 = 0;
    let mut i = 0;
    while i < count {
        let ctx = Context::new();
        let r = d128_to_bid128(digest_call(op, &mut rng, DIGEST_MODES[mode], &ctx));
        let lo = r.dw0() as u64;
        let hi = r.dw1() as u64;
        let f = ctx.exceptionFlagsInt() as u64;
        h = digest_mix(h ^ lo);
        h = digest_mix(h ^ hi);
        h = digest_mix(h ^ f);
        i += 1;
    }
    h
}

#[test]
fn result_digests() {
    let record = std::env::var("PARITY_DIGEST_RECORD")
        .map(|v| v == "1")
        .unwrap_or(false);
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/rosetta/digests.tsv");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let mut failures = 0;
    let mut checked = 0;
    for line in text.lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        assert!(f.len() == 5, "digests.tsv: bad line {line}");
        let got = format!(
            "{:016x}",
            digest_line(
                f[0],
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                f[3].parse().unwrap()
            )
        );
        if record || (f[4] == "-") {
            println!("{}\t{}\t{}\t{}\t{}", f[0], f[1], f[2], f[3], got);
            continue;
        }
        if got != f[4] {
            eprintln!(
                "FAIL digest {} mode {}: expected {}, got {}",
                f[0], f[1], f[4], got
            );
            failures += 1;
        }
        checked += 1;
    }
    assert!(record || (checked > 0), "digests.tsv: no recorded digests");
    assert!(failures == 0, "result_digest: {failures} failure(s)");
}
