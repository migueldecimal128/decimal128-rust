// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Native dialect — the 4th Source. A native line IS a printed RosettaCase:
//
//     <canonicalOp> <ROUNDING> <op1> [op2 [op3]] -> <result> [flags]
//
// canonicalOp is the canonical d128 name directly (no stage-1 map); rounding is
// Round's SCREAMING_SNAKE name; operands/result are decimal strings with Q/S
// (payload-0 NaNs), `#`DPD, and `[hex]` BID available for exact bit patterns;
// flags are canonical xuozi letters. Native uses the plain reconcile path (value
// by kind + flags exact), no quirks. Blank and `//` comment lines are ignored.
// Transliterated from the Swift NativeParser. These hand-authored cases are the
// sole corpus coverage for pow/pown/rootn/compound, the NaN-propagating min/max
// forms, and the exp/raw format styles.

use super::case::{Case, Source, flag_letters_canonical};
use crate::core_::Round;

/// Map a canonical d128 op name to the dispatch op token, or `None` if unknown
/// (the caller turns that into a loud authoring error, as Swift does).
fn operation_for(name: &str) -> Option<&'static str> {
    let op = match name {
        "d128_add_ctx" => "add",
        "d128_subtract_ctx" => "subtract",
        "d128_multiply_ctx" => "multiply",
        "d128_divide_ctx" => "divide",
        "d128_remainderTrunc_ctx" => "remainder",
        "d128_remainderNear_ctx" => "remaindernear",
        "d128_fma_ctx" => "fma",
        "d128_sqrt_ctx" => "sqrt",
        "d128_compare_ctx" => "compare",
        "d128_compareSignaling_ctx" => "comparesig",
        "d128_pow_ctx" => "pow",
        "d128_pown_ctx" => "pown",
        "d128_rootn_ctx" => "rootn",
        "d128_compound_ctx" => "compound",
        "d128_exp_ctx" => "exp",
        "d128_exp10_ctx" => "exp10",
        "d128_log_ctx" => "log",
        "d128_log10_ctx" => "log10",
        "d128_logp1_ctx" => "logp1",
        "d128_log2p1_ctx" => "log2p1",
        "d128_log10p1_ctx" => "log10p1",
        "d128_expm1_ctx" => "expm1",
        "d128_exp10m1_ctx" => "exp10m1",
        "d128_exp2_ctx" => "exp2",
        "d128_exp2m1_ctx" => "exp2m1",
        "d128_log2_ctx" => "log2",
        "d128_rSqrt_ctx" => "rSqrt",
        "d128_hypot_ctx" => "hypot",
        "d128_powr_ctx" => "powr",
        "d128_toString" => "tosci",
        "d128_toEngString" => "toeng",
        "d128_toExpString" => "toexp",
        "d128_toRawString" => "toraw",
        "d128_toIntelLibbidString" => "tointellibbid",
        "d128_isLess_ctx" => "isless",
        "d128_isEqual_ctx" => "isequal",
        "d128_isFinite" => "isfinite",
        "d128_isInf" => "isinf",
        "d128_isNaN" => "isnan",
        "d128_isQNaN" => "isqnan",
        "d128_isSignaling" => "issignaling",
        "d128_isSigned" => "issigned",
        "d128_roundToIntegralSignalInexact" => "tointegralx",
        "d128_round_integral_nearest_even" => "round_integral_nearest_even",
        "d128_round_integral_nearest_away" => "round_integral_nearest_away",
        "d128_round_integral_zero" => "round_integral_zero",
        "d128_round_integral_positive" => "round_integral_positive",
        "d128_round_integral_negative" => "round_integral_negative",
        "d128_minimum_ctx" => "minimum",
        "d128_maximum_ctx" => "maximum",
        "d128_minimumMagnitude_ctx" => "minimummag",
        "d128_maximumMagnitude_ctx" => "maximummag",
        "d128_minimumNumber_ctx" => "min",
        "d128_maximumNumber_ctx" => "max",
        "d128_minimumMagnitudeNumber_ctx" => "minmag",
        "d128_maximumMagnitudeNumber_ctx" => "maxmag",
        "d128_totalOrder" => "totalorder",
        "d128_totalOrderMag" => "totalordermag",
        "d128_fitsInt64" => "fitsint64",
        "d128_fitsUInt64" => "fitsuint64",
        "d128_square_ctx" => "square",
        "d128_from_bid64" => "from_bid64",
        "d128_from_dpd64" => "from_dpd64",
        "d128_parse" => "parse",
        // Any other canonical op name (the include values) dispatches by its
        // CANONICAL token, as Swift's CanonicalOp covers every name.
        _ => return super::shared::token_for_canonical(name),
    };
    Some(op)
}

fn rounding_for(name: &str) -> Round {
    match name {
        "TIES_TO_EVEN" => Round::ROUND_TIES_TO_EVEN,
        "TIES_TO_AWAY" => Round::ROUND_TIES_TO_AWAY,
        "TOWARD_ZERO" => Round::ROUND_TOWARD_ZERO,
        "TOWARD_POSITIVE" => Round::ROUND_TOWARD_POSITIVE,
        "TOWARD_NEGATIVE" => Round::ROUND_TOWARD_NEGATIVE,
        "AWAY_FROM_ZERO" => Round::ROUND_AWAY_FROM_ZERO,
        "05_UP" => Round::ROUND_05_UP,
        _ => panic!("native: unknown rounding name '{name}'"),
    }
}

/// Parse a whole native resource file into cases. Blank and `//` comment lines
/// are skipped; every other line must be a case. A line that isn't (no `->`,
/// too few tokens, an unknown op name) panics with `file:line`, so no line is
/// lost silently and the case count always equals the file's active lines
/// (D48RustWorkOrder.md R-10).
pub(super) fn parse(input: &str, file: &str) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    for (i, line) in input.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        match parse_line(trimmed) {
            Ok(case) => out.push(case),
            Err(why) => panic!("native {file}:{}: {why}: {trimmed}", i + 1),
        }
    }
    out
}

fn parse_line(trimmed: &str) -> Result<Case, &'static str> {
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let arrow = tokens.iter().position(|&t| t == "->").ok_or("no '->'")?;
    // op rounding op1 [op2 op3] -> result [flags]
    if (arrow < 3) || (arrow + 1 >= tokens.len()) {
        return Err("malformed line");
    }
    let operation = operation_for(tokens[0]).ok_or("unknown op name")?;
    let rounding = rounding_for(tokens[1]);
    let operands: Vec<String> = tokens[2..arrow].iter().map(|s| s.to_string()).collect();
    let result = tokens[arrow + 1].to_string();
    let flags = if arrow + 2 < tokens.len() {
        tokens[arrow + 2]
    } else {
        ""
    };

    Ok(Case {
        source: Source::Native,
        text: trimmed.to_string(),
        token: tokens[0].to_string(),
        operation: operation.to_string(),
        operands,
        result,
        expected_flags: flag_letters_canonical(flags),
        rounding,
        traps: String::new(),
    })
}
