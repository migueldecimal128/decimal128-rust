// Intel `readtest.in` (bid128) parser. Transliterated from the Swift IntelCase /
// IntelParser + RosettaIntelMaps + RosettaIntelSkips. Line shape:
//
//     <func> <rnd-int> <op1> [<op2>] [<op3>] <result> <flags-hex> [tail-attrs]
//
// A coarse `bid128_` width pre-filter drops bid32/bid64/binary-interchange ops;
// the include map then partitions the surviving bid128_ universe. Operands and
// results are `[hex]` BID encodings (or `[hi,lo]`), or plain decimal strings
// (scalbn's shift count). The flag column is an Intel hex bit-field; the trailing
// attributes (ulp=, str_prefix=|…|) are ignored — the flag register is located as
// the rightmost bare 1–2 hex-digit token, so the tail needs no parsing.

use super::case::{Case, Source};
use crate::core_::Round;

pub(super) const CORPUS_FILE: &str = "readtest.in";

/// Map a bid128_ function name to the canonical dispatch op token, or `None` if
/// out of scope (non-bid128, or a consciously excluded bid128 op). Mirrors
/// RosettaIntelMaps.include.
fn operation_for(func: &str) -> Option<&'static str> {
    let op = match func {
        "bid128_abs" => "abs",
        "bid128_add" => "add",
        "bid128_class" => "ieeeclass",
        "bid128_copySign" => "copysign",
        "bid128_div" => "divide",
        "bid128_exp" => "exp",
        "bid128_exp10" => "exp10",
        "bid128_fma" => "fma",
        "bid128_isFinite" => "isfinite",
        "bid128_isInf" => "isinf",
        "bid128_isNaN" => "isnan",
        "bid128_isNormal" => "isnormal",
        "bid128_isSignaling" => "issignaling",
        "bid128_isSigned" => "issigned",
        "bid128_isSubnormal" => "issubnormal",
        "bid128_isZero" => "iszero",
        "bid128_log" => "ln",
        "bid128_log10" => "log10",
        "bid128_log1p" => "lnp1",
        "bid128_expm1" => "expm1",
        "bid128_maxnum" => "max",
        "bid128_maxnum_mag" => "maxmag",
        "bid128_minnum" => "min",
        "bid128_minnum_mag" => "minmag",
        "bid128_mul" => "multiply",
        "bid128_nextdown" => "nextminus",
        "bid128_nextup" => "nextplus",
        "bid128_quantexp" => "quantexp",
        "bid128_quantize" => "quantize",
        "bid128_quiet_equal" => "isequal",
        "bid128_quiet_greater" => "isgreater",
        "bid128_quiet_greater_equal" => "isgreaterequal",
        "bid128_quiet_greater_unordered" => "isgreaterunordered",
        "bid128_quiet_less" => "isless",
        "bid128_quiet_less_equal" => "islessequal",
        "bid128_quiet_less_unordered" => "islessunordered",
        "bid128_quiet_not_equal" => "isnotequal",
        "bid128_quiet_not_greater" => "isnotgreater",
        "bid128_quiet_not_less" => "isnotless",
        "bid128_quiet_ordered" => "isordered",
        "bid128_quiet_unordered" => "isunordered",
        "bid128_rem" => "remaindernear",
        "bid128_round_integral_exact" => "tointegralx",
        "bid128_round_integral_nearest_away" => "round_integral_nearest_away",
        "bid128_round_integral_nearest_even" => "round_integral_nearest_even",
        "bid128_round_integral_negative" => "round_integral_negative",
        "bid128_round_integral_positive" => "round_integral_positive",
        "bid128_round_integral_zero" => "round_integral_zero",
        "bid128_sameQuantum" => "samequantum",
        "bid128_scalbn" => "scaleb",
        "bid128_signaling_greater" => "sig_greater",
        "bid128_signaling_greater_equal" => "sig_greater_equal",
        "bid128_signaling_greater_unordered" => "sig_greater_unordered",
        "bid128_signaling_less" => "sig_less",
        "bid128_signaling_less_equal" => "sig_less_equal",
        "bid128_signaling_less_unordered" => "sig_less_unordered",
        "bid128_signaling_not_greater" => "sig_not_greater",
        "bid128_signaling_not_less" => "sig_not_less",
        "bid128_sqrt" => "sqrt",
        "bid128_sub" => "subtract",
        "bid128_to_int64_ceil" => "to_int64_ceil",
        "bid128_to_int64_floor" => "to_int64_floor",
        "bid128_to_int64_int" => "to_int64_int",
        "bid128_to_int64_rnint" => "to_int64_rnint",
        "bid128_to_int64_rninta" => "to_int64_rninta",
        "bid128_to_int64_xceil" => "to_int64_xceil",
        "bid128_to_int64_xfloor" => "to_int64_xfloor",
        "bid128_to_int64_xint" => "to_int64_xint",
        "bid128_to_int64_xrnint" => "to_int64_xrnint",
        "bid128_to_int64_xrninta" => "to_int64_xrninta",
        // Unsigned convert-to-integer: the full directed family mirrors the
        // signed to_int64 set (5 directions × plain/SignalInexact). uint8/uint16/
        // uint32 stay out of scope (no narrower core functions).
        "bid128_to_uint64_ceil" => "to_uint64_ceil",
        "bid128_to_uint64_floor" => "to_uint64_floor",
        "bid128_to_uint64_int" => "to_uint64_int",
        "bid128_to_uint64_rnint" => "to_uint64_rnint",
        "bid128_to_uint64_rninta" => "to_uint64_rninta",
        "bid128_to_uint64_xceil" => "to_uint64_xceil",
        "bid128_to_uint64_xfloor" => "to_uint64_xfloor",
        "bid128_to_uint64_xint" => "to_uint64_xint",
        "bid128_to_uint64_xrnint" => "to_uint64_xrnint",
        "bid128_to_uint64_xrninta" => "to_uint64_xrninta",
        "bid128_totalOrder" => "totalorder",
        "bid128_totalOrderMag" => "totalordermag",
        _ => return None,
    };
    Some(op)
}

/// Intel rounding integer → library Round. 0 nearest-even, 1 toward-negative,
/// 2 toward-positive, 3 toward-zero, 4 nearest-away.
fn rounding_for(code: i64) -> Round {
    match code {
        0 => Round::ROUND_TIES_TO_EVEN,
        1 => Round::ROUND_TOWARD_NEGATIVE,
        2 => Round::ROUND_TOWARD_POSITIVE,
        3 => Round::ROUND_TOWARD_ZERO,
        4 => Round::ROUND_TIES_TO_AWAY,
        _ => panic!("bad Intel rounding code {code}"),
    }
}

/// Intel hex flag register → canonical xuozi string. 0x01 invalid, 0x04
/// divByZero, 0x08 overflow, 0x10 underflow, 0x20 inexact (0x02 unnormal: no
/// mapping, ignored).
fn flag_letters(reg: i64) -> String {
    let mut s = String::new();
    if reg & 0x20 != 0 {
        s.push('x');
    }
    if reg & 0x10 != 0 {
        s.push('u');
    }
    if reg & 0x08 != 0 {
        s.push('o');
    }
    if reg & 0x04 != 0 {
        s.push('z');
    }
    if reg & 0x01 != 0 {
        s.push('i');
    }
    s
}

/// A bare flag-register token: 1–2 hex digits, optionally `0x`-prefixed.
fn is_flag_register(tok: &str) -> bool {
    let t = tok
        .strip_prefix("0x")
        .or_else(|| tok.strip_prefix("0X"))
        .unwrap_or(tok);
    (1..=2).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse a whole readtest.in into in-scope cases.
pub(super) fn parse(input: &str) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    for line in input.lines() {
        if let Some(case) = parse_line(line) {
            out.push(case);
        }
    }
    out
}

fn parse_line(line: &str) -> Option<Case> {
    // Strip a trailing `--` comment.
    let body = match line.find("--") {
        Some(i) => &line[..i],
        None => line,
    };
    let tokens: Vec<&str> = body.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let operation = operation_for(tokens[0])?;

    // Locate the flag register: the rightmost bare 1–2 hex-digit token. Anything
    // after it is the ignored tail (ulp=, str_prefix=, …).
    let flag_idx = (0..tokens.len())
        .rev()
        .find(|&i| is_flag_register(tokens[i]))?;
    if flag_idx < 4 {
        return None; // need at least func rnd op1 result flags
    }

    let rounding = rounding_for(tokens[1].parse::<i64>().ok()?);
    let flag_reg = i64::from_str_radix(
        tokens[flag_idx]
            .strip_prefix("0x")
            .or_else(|| tokens[flag_idx].strip_prefix("0X"))
            .unwrap_or(tokens[flag_idx]),
        16,
    )
    .ok()?;
    let result = tokens[flag_idx - 1].to_string();
    let operands: Vec<String> = tokens[2..flag_idx - 1]
        .iter()
        .map(|s| s.to_string())
        .collect();

    Some(Case {
        source: Source::Intel,
        text: line.trim().to_string(),
        operation: operation.to_string(),
        operands,
        result,
        expected_flags: flag_letters(flag_reg),
        rounding,
        traps: String::new(),
    })
}

/// Per-line vector filter, ported verbatim from RosettaIntelSkips.lines. Matched
/// by trimmed line text. Covers a few erroneous Intel expectations (a canonical
/// −qNaN(0) fma/maxnum that matches neither rule, tiny exp/exp10 marked EXACT,
/// and rem cases the legacy skips).
pub(super) const SKIP_LINES: &[&str] = &[
    "bid128_fma 0 [7f06536efdedf3ef,a00d0c0a84122060] [0008101000000000,8c6de2c3707e636c] [fd1f7eefdffff377,023b4c28d1de82a0] [fc000000000000000000000000000000] 01",
    "bid128_exp 0 [00000000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 0 [00000000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 0 [0000106F4216D9DBBD95C90355555555] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 0 [00420000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 0 [00420000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 1 [00000000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 1 [00000000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 1 [0000106F4216D9DBBD95C90355555555] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 1 [00420000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 1 [00420000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 2 [00000000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 2 [00000000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 2 [0000106F4216D9DBBD95C90355555555] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 2 [00420000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 2 [00420000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 3 [00000000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 3 [00000000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 3 [0000106F4216D9DBBD95C90355555556] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 3 [00420000000000000000000000000001] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp 3 [00420000000000000000000000000003] [2FFE314DC6448D9338C15B0A00000000] 00 ulp=0.0000000000e-01",
    "bid128_exp10 0 [b0058bf72fa4eea6e98489819368194d] [00000000000000000000000000000000] 20",
    "bid128_exp10 0 [b005db5e877e758bfe53dd5e06733086] [00000000000000000000000000000000] 20",
    "bid128_exp10 0 [b005b1d75299a5aa378acaa543a24b82] [00000000000000000000000000000000] 20",
    "bid128_exp10 0 [b0053af01b8a0125ac5437185b9f74bb] [00000000000000000000000000000000] 20",
    "bid128_exp10 0 [b0057e657e0fef7b8b7572acc164e1f3] [00000000000000000000000000000000] 20",
    "bid128_exp10 0 [b00552f25788a4e163d781ec08d2be04] [00000000000000000000000000000000] 20",
    "bid128_exp10 0 [3005da8d9306b37a08cd74840506b073] [78000000000000000000000000000000] 20",
    "bid128_exp10 0 [30059144adac675798f2764aabb361f2] [78000000000000000000000000000000] 20",
    "bid128_exp10 0 [3005967f3b6dc2b69607e01ce2a77a34] [78000000000000000000000000000000] 20",
    "bid128_maxnum 0 [dbf2000000000000,0000000000000000] [9e06000000000000,0000000000000000] [dbf20000000000000000000000000000] 00",
    "bid128_maxnum_mag 0 [0ad6000000000000,0000000000000000] [a3f2000000000000,0000000000000000] [a3f20000000000000000000000000000] 00",
    "bid128_minnum_mag 0 [4a29fdd3add4507a,b6884d65b20ee626] [ed47f4a2ed981eb5,fe78fff8fbfd7fed] [4a280000000000000000000000000000] 00",
    "bid128_rem 0 [26741c0590811072,ffffffff6ef7ffff] [0000000000000000,0300040220100840] [8000000000000000015515ab6c6033c0] 00",
    "bid128_rem 0 [397cdc9a254ff562,99bc2af7b316f57c] [268d807293a0dcac,afddbd631e831cbb] [a68c1d3c3991cbb19eee601c8bdcb12c] 00",
    "bid128_rem 0 [4082000215010400,1f7dbeffb7fdff7d] [bfffbfff7ffa7fbf,240c30b8380ad037] [bffe0708356252ac4b444f585a0c6d93] 00",
    "bid128_rem 0 [97f3ca2bca3dcd34,321ba8822721f58f] [8000000000000000,bae106a1402505d6] [000000000000000025bf9a7041265ffe] 00",
    "bid128_rem 0 [9c5f9589d6c5fa51,caa6dcb43a12852e] [0080000000000000,0001000000000000] [80800000000000000000000000000000] 00",
    "bid128_rem 0 [a7f734b7f7e7a516,229ddcc454df042c] [0000000000000002,9fc80ebfc7fed6d1] [800000000000000118eb45cf8f8cc645] 00",
    "bid128_rem 1 [397cdc9a254ff562,99bc2af7b316f57c] [268d807293a0dcac,afddbd631e831cbb] [a68c1d3c3991cbb19eee601c8bdcb12c] 00",
    "bid128_rem 2 [397cdc9a254ff562,99bc2af7b316f57c] [268d807293a0dcac,afddbd631e831cbb] [a68c1d3c3991cbb19eee601c8bdcb12c] 00",
    "bid128_rem 3 [397cdc9a254ff562,99bc2af7b316f57c] [268d807293a0dcac,afddbd631e831cbb] [a68c1d3c3991cbb19eee601c8bdcb12c] 00",
    "bid128_rem 4 [397cdc9a254ff562,99bc2af7b316f57c] [268d807293a0dcac,afddbd631e831cbb] [a68c1d3c3991cbb19eee601c8bdcb12c] 00",
];
