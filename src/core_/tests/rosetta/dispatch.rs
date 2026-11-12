// Rosetta dispatch + reconciliation over the implemented d128 op surface, shared
// by the dectest, fptest, Intel, and native corpora. Ports the dispatch arms of
// RosettaDispatch, the plain path of RosettaCompare (dectest + Intel + native,
// with the Intel int-sentinel allowance) plus the fptest path (trap-unwrap +
// tininess-`u`-strip) and the Intel expectation-normalize (NaN-payload /
// number-cohort). Operand/expected decode is per-source (dectest: `#`DPD /
// ctx-parse; fptest: Q/S / parseOrNaN; Intel: `[hex]` BID / parse; native: all
// forms). Which operators run is decided by each source's INCLUDE / EXCLUDE
// tables (Rosetta.md §9, `coverage.rs`); an included op that reaches dispatch
// with no arm, or a line whose operand count doesn't fit the op, is a failure.

use crate::core_::tests::codec_hex::{bid128ParseIntelHex, dpd128ParseDecTestHex};
use crate::core_::*;
use crate::primitive::U128;

use super::case::{Case, Source};
use super::{dectest, fptest, intel, native};

/// A dispatched result, observed or expected, tagged by kind (§7).
enum Val {
    Dec(D128),
    Cmp(i64),
    Int(i64),
    Bool(bool),
    Str(String),
}

impl Val {
    /// `.dec` -> bitwise equality (Rosetta P3); other kinds -> value equality.
    fn equals(&self, other: &Val) -> bool {
        match (self, other) {
            (Val::Dec(a), Val::Dec(b)) => d128_bitwiseEQ(*a, *b),
            (Val::Cmp(a), Val::Cmp(b)) => a == b,
            (Val::Int(a), Val::Int(b)) => a == b,
            (Val::Bool(a), Val::Bool(b)) => a == b,
            (Val::Str(a), Val::Str(b)) => a == b,
            _ => false,
        }
    }
}

impl core::fmt::Display for Val {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Val::Dec(d) => write!(f, "{}", d128_format(*d, FORMAT_COEFFICIENT_QEXP)),
            Val::Cmp(c) => write!(f, "cmp({c})"),
            Val::Int(n) => write!(f, "{n}"),
            Val::Bool(b) => write!(f, "{b}"),
            Val::Str(s) => write!(f, "{s}"),
        }
    }
}

// MARK: - Operand / expected decode (per-source dialect)

/// fptest decodes flag-free: `Q`/`S` are the payload-0 NaNs, else parse-or-NaN.
fn decode_fptest(s: &str) -> D128 {
    match s {
        "Q" => D128_QNAN0,
        "S" => D128_SNAN0,
        _ => d128_parseOrNaN(s),
    }
}

/// Intel decodes flag-free: `[hex]` is a BID-128 encoding, else a decimal string.
fn decode_intel(s: &str) -> D128 {
    if s.starts_with('[') {
        return d128_from_bid128(bid128ParseIntelHex(s).expect("bid128 hex"));
    }
    d128_parse(s).unwrap_or(D128_QNAN0)
}

/// Native is hand-authored, so all forms are available: `Q`/`S`, `#`DPD, `[hex]`
/// BID, else a decimal string. A malformed string is a loud authoring error.
fn decode_native(s: &str) -> D128 {
    match s {
        "Q" => D128_QNAN0,
        "S" => D128_SNAN0,
        _ => {
            if s.starts_with('#') {
                return d128_from_dpd128(dpd128ParseDecTestHex(s).expect("native DPD"));
            }
            if s.starts_with('[') {
                return d128_from_bid128(bid128ParseIntelHex(s).expect("native bid128 hex"));
            }
            d128_parse(s).expect("native operand/result parse")
        }
    }
}

fn decode_operand(s: &str, source: Source, ctx: &Context) -> D128 {
    match source {
        // dectest accumulates parse-time flags on the LIVE ctx in operand order.
        Source::Dectest => {
            if s.starts_with('#') {
                return d128_from_dpd128(dpd128ParseDecTestHex(s).expect("DPD operand parse"));
            }
            d128_parse_ctx(s, ctx).unwrap_or(D128_QNAN0)
        }
        Source::Fptest => decode_fptest(s),
        Source::Intel => decode_intel(s),
        Source::Native => decode_native(s),
    }
}

/// Expected D128. dectest decodes on a throwaway context so the expected value's
/// own parse-time flags never pollute the operation's flag check.
fn decode_expected_dec(s: &str, source: Source) -> D128 {
    match source {
        Source::Dectest => {
            if s.starts_with('#') {
                return d128_from_dpd128(dpd128ParseDecTestHex(s).expect("DPD expected parse"));
            }
            d128_parse_ctx(s, &Context::new()).unwrap_or(D128_QNAN0)
        }
        Source::Fptest => decode_fptest(s),
        Source::Intel => decode_intel(s),
        Source::Native => decode_native(s),
    }
}

// MARK: - Intel expectation-normalize (§8): Intel's NaN-payload / number-cohort
// picks predate GDAS/754-2019; rewrite the EXPECTED value to the library's
// (flags unchanged). Gated on the expected actually equalling Intel's pick, so
// non-divergent cases pass through.

pub(super) fn intel_nan_binary(op1: D128, op2: D128, expected: D128) -> D128 {
    if !(d128_isNAN(expected) && d128_isNAN(op1) && d128_isNAN(op2)) {
        return expected;
    }
    let intel_choice = d128_quieted(op1); // first NaN wins
    if !d128_bitwiseEQ(expected, intel_choice) {
        return expected;
    }
    if d128_isSNAN(op1) {
        return d128_quieted(op1);
    }
    if d128_isSNAN(op2) {
        return d128_quieted(op2);
    }
    d128_quieted(op1)
}

pub(super) fn intel_nan_ternary(op1: D128, op2: D128, op3: D128, expected: D128) -> D128 {
    if !d128_isNAN(expected) {
        return expected;
    }
    if !(d128_isNAN(op1) || d128_isNAN(op2) || d128_isNAN(op3)) {
        return expected;
    }
    let mut src = op3;
    if d128_isNAN(op2) {
        src = op2;
    }
    if d128_isNAN(op1) {
        src = op1;
    }
    if !d128_bitwiseEQ(expected, d128_quieted(src)) {
        return expected;
    }
    if d128_isSNAN(op1) {
        return d128_quieted(op1);
    }
    if d128_isSNAN(op2) {
        return d128_quieted(op2);
    }
    if d128_isSNAN(op3) {
        return d128_quieted(op3);
    }
    if d128_isNAN(op1) {
        return d128_quieted(op1);
    }
    if d128_isNAN(op2) {
        return d128_quieted(op2);
    }
    d128_quieted(op3)
}

pub(super) fn intel_number(op1: D128, op2: D128, expected: D128, is_max: bool) -> D128 {
    let x_nan = d128_isNAN(op1);
    let y_nan = d128_isNAN(op2);
    if x_nan != y_nan && d128_isNAN(expected) {
        if x_nan && d128_isSNAN(op1) {
            return op2;
        }
        if y_nan && d128_isSNAN(op2) {
            return op1;
        }
    }
    let zero = d128_fromInt64(0);
    if !x_nan
        && !y_nan
        && d128_comparePartial(op1, op2) == CMP754_EQ
        && d128_comparePartial(op1, zero) != CMP754_EQ
        && !d128_bitwiseEQ(op1, op2)
    {
        let negative = d128_comparePartial(op1, zero) == CMP754_LT;
        let want_larger_exponent = if is_max { !negative } else { negative };
        let e1 = d128_quantumInt_ctxnull(op1, None);
        let e2 = d128_quantumInt_ctxnull(op2, None);
        let keep_first = if want_larger_exponent {
            e1 >= e2
        } else {
            e1 <= e2
        };
        return if keep_first { op1 } else { op2 };
    }
    expected
}

/// The same Intel rewrites for the public-API (wrapper) runner
/// (WrapperIntelNormalizeWorkOrder.md WN-2). Values cross the boundary through
/// the public BID interchange encoding; only the *expected* value changes.
/// Chosen by arity and op exactly as the core dispatch does: binary → NaN
/// payload (then `intel_number` for the min/max Number forms), ternary (fma) →
/// ternary NaN payload.
pub(super) fn intel_public_expected(op: &str, operands: &[u128], expected: u128) -> u128 {
    let exp = d128_from_bid128(U128(expected));
    let r = match operands {
        [x, y] => {
            let (x, y) = (d128_from_bid128(U128(*x)), d128_from_bid128(U128(*y)));
            let r = intel_nan_binary(x, y, exp);
            match op {
                "max" | "maxmag" => intel_number(x, y, r, true),
                "min" | "minmag" => intel_number(x, y, r, false),
                _ => r,
            }
        }
        [x, y, z] => intel_nan_ternary(
            d128_from_bid128(U128(*x)),
            d128_from_bid128(U128(*y)),
            d128_from_bid128(U128(*z)),
            exp,
        ),
        _ => exp,
    };
    d128_to_bid128(r).0
}

/// Expected for a binary `.dec` op, with the Intel NaN-payload rewrite.
fn dec_binary_expected(case: &Case, x: D128, y: D128) -> Val {
    let mut exp = decode_expected_dec(&case.result, case.source);
    if case.source == Source::Intel {
        exp = intel_nan_binary(x, y, exp);
    }
    Val::Dec(exp)
}

/// Expected for a ternary (fma) `.dec` op, with the Intel NaN-payload rewrite.
fn dec_ternary_expected(case: &Case, x: D128, y: D128, z: D128) -> Val {
    let mut exp = decode_expected_dec(&case.result, case.source);
    if case.source == Source::Intel {
        exp = intel_nan_ternary(x, y, z, exp);
    }
    Val::Dec(exp)
}

/// Expected for a min/max *Number op, with the Intel NaN-payload then
/// number-cohort rewrites.
fn dec_number_expected(case: &Case, x: D128, y: D128, is_max: bool) -> Val {
    let mut exp = decode_expected_dec(&case.result, case.source);
    if case.source == Source::Intel {
        exp = intel_nan_binary(x, y, exp);
        exp = intel_number(x, y, exp, is_max);
    }
    Val::Dec(exp)
}

fn parse_cmp(s: &str) -> i64 {
    let t = s.trim();
    if t.starts_with('#') {
        let d = decode_expected_dec(t, Source::Dectest);
        if d128_isNAN(d) {
            return CMP754_UNORDERED;
        }
        if d128_isZER(d) {
            return CMP754_EQ;
        }
        return if d128_isNegative(d) {
            CMP754_LT
        } else {
            CMP754_GT
        };
    }
    match t {
        "-1" => CMP754_LT,
        "0" => CMP754_EQ,
        "1" => CMP754_GT,
        _ => CMP754_UNORDERED, // any NaN form
    }
}

/// Parse operand 0 as a 16-hex decimal64 word (optionally bracketed,
/// `[XXXXXXXXXXXXXXXX]`) to its raw bits. Op-specific: the from_bid64/from_dpd64
/// operand is a decimal64 encoding, NOT a 32-hex bid128 the generic decoder wants.
fn decode64_hex(s: &str) -> i64 {
    let t = s.trim_start_matches('[').trim_end_matches(']');
    u64::from_str_radix(t, 16).unwrap_or(0) as i64
}

/// Expected `.int` result: the decimal integer in the result column, with
/// `i64::MIN` as the junk/sentinel fallback.
fn int_expected(case: &Case) -> Val {
    Val::Int(case.result.parse::<i64>().unwrap_or(i64::MIN))
}

fn bool_unary(case: &Case, ctx: &Context, f: fn(D128) -> bool) -> Option<(Val, Val, bool)> {
    let x = decode_operand(&case.operands[0], case.source, ctx);
    Some((Val::Bool(f(x)), Val::Bool(case.result == "1"), false))
}

fn bool_binary(
    case: &Case,
    ctx: &Context,
    f: fn(D128, D128, &Context) -> bool,
) -> Option<(Val, Val, bool)> {
    let x = decode_operand(&case.operands[0], case.source, ctx);
    let y = decode_operand(&case.operands[1], case.source, ctx);
    Some((
        Val::Bool(f(x, y, ctx)),
        Val::Bool(case.result == "1"),
        false,
    ))
}

fn int_conv(
    case: &Case,
    ctx: &Context,
    f: fn(D128, Option<&Context>) -> i64,
) -> Option<(Val, Val, bool)> {
    let x = decode_operand(&case.operands[0], case.source, ctx);
    Some((Val::Int(f(x, Some(ctx))), int_expected(case), false))
}

/// Expected `.int` result for an UNSIGNED convert: values can exceed i64::MAX
/// (e.g. Intel's 2^63 invalid sentinel), so parse as u64 and carry the bit
/// pattern in the `Val::Int` payload; equality is bit-exact. Junk -> i64::MIN.
fn uint_expected(case: &Case) -> Val {
    Val::Int(
        case.result
            .parse::<u64>()
            .map(|v| v as i64)
            .unwrap_or(i64::MIN),
    )
}

/// An unsigned convert-to-int arm. On an out-of-range/invalid input our core
/// returns 0 while Intel returns 2^63 -- the sentinel is implementation-defined,
/// so value_matches treats the value as don't-care once the 'i' flag is set.
fn uint_conv(
    case: &Case,
    ctx: &Context,
    f: fn(D128, Option<&Context>) -> u64,
) -> Option<(Val, Val, bool)> {
    let x = decode_operand(&case.operands[0], case.source, ctx);
    Some((Val::Int(f(x, Some(ctx)) as i64), uint_expected(case), false))
}

/// Dispatch one case to the library. Returns `(observed, expected, value_only)`
/// or `None` if the operation is not yet implemented in the Rust port. Operands
/// are decoded left-to-right on the LIVE `ctx` (dectest accumulates parse-time
/// flags in operand order). `value_only` mirrors RosettaCompare.dectestValueOnly:
/// these ops were exercised through the legacy quiet runner, which never checks
/// the flag column.
fn dispatch(case: &Case, ctx: &Context) -> Option<(Val, Val, bool)> {
    let exp_dec = || Val::Dec(decode_expected_dec(&case.result, case.source));
    match case.operation.as_str() {
        // D128-returning unary, no ctx (value-only).
        "abs" | "copyabs" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_abs(x)), exp_dec(), true))
        }
        "minus" | "copynegate" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_negate(x)), exp_dec(), true))
        }
        "copy" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_copy(x)), exp_dec(), true))
        }
        "reduce" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_stripTrailingZeros(x, 99)), exp_dec(), true))
        }
        "apply" => {
            // Identity round-trip: parse re-encodes (value-only).
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(x), exp_dec(), true))
        }

        // D128-returning binary, no ctx (value-only).
        "copysign" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((Val::Dec(d128_copySign(x, y)), exp_dec(), true))
        }

        // D128-returning arithmetic, ctx (flags checked).
        "add" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_add_ctx(x, y, ctx)),
                dec_binary_expected(case, x, y),
                false,
            ))
        }
        "subtract" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_subtract_ctx(x, y, ctx)),
                dec_binary_expected(case, x, y),
                false,
            ))
        }
        "multiply" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_multiply_ctx(x, y, ctx)),
                dec_binary_expected(case, x, y),
                false,
            ))
        }
        "divide" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_divide_ctx(x, y, ctx)),
                dec_binary_expected(case, x, y),
                false,
            ))
        }
        "fma" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            let z = decode_operand(&case.operands[2], case.source, ctx);
            Some((
                Val::Dec(d128_fma_ctx(x, y, z, ctx)),
                dec_ternary_expected(case, x, y, z),
                false,
            ))
        }
        "sqrt" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_sqrt_ctx(x, ctx)), exp_dec(), false))
        }
        "exp10" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_exp10_ctx(x, ctx)), exp_dec(), false))
        }

        // Compare -> Comparison754 code (flags checked).
        "compare" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Cmp(d128_comparePartial_ctx(x, y, ctx)),
                Val::Cmp(parse_cmp(&case.result)),
                false,
            ))
        }
        "comparesig" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Cmp(d128_comparePartialSignaling_ctx(x, y, ctx)),
                Val::Cmp(parse_cmp(&case.result)),
                false,
            ))
        }

        // -> String formatting (flags checked).
        "tosci" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Str(d128_format(x, FORMAT_AUTO)),
                Val::Str(case.result.clone()),
                false,
            ))
        }
        "toeng" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Str(d128_format(x, FORMAT_ENGINEERING)),
                Val::Str(case.result.clone()),
                false,
            ))
        }

        // D128-returning unary, ctx, value-only (flag column not checked).
        "logb" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_logB_ctxnull(x, Some(ctx))), exp_dec(), true))
        }
        "nextplus" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_nextUp_ctxnull(x, Some(ctx))), exp_dec(), true))
        }
        "nextminus" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Dec(d128_nextDown_ctxnull(x, Some(ctx))),
                exp_dec(),
                true,
            ))
        }
        // scaleB: operand 1 is an Int shift count, not a D128. Value-only.
        "scaleb" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let n = case.operands[1].parse::<i64>().unwrap_or(0);
            Some((
                Val::Dec(d128_scaleB_ctxnull(x, n, Some(ctx))),
                exp_dec(),
                true,
            ))
        }

        // Round-to-integral (exact form) -> D128, flags checked.
        "tointegralx" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Dec(d128_roundToIntegralSignalInexact(x, ctx)),
                exp_dec(),
                false,
            ))
        }

        // D128-returning binary, ctx, flags checked.
        "quantize" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((Val::Dec(d128_quantize_ctx(x, y, ctx)), exp_dec(), false))
        }
        "divideint" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_divideInteger_ctx(x, y, ctx)),
                dec_binary_expected(case, x, y),
                false,
            ))
        }
        "remainder" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_remainderTrunc_ctx(x, y, ctx)),
                dec_binary_expected(case, x, y),
                false,
            ))
        }
        "remaindernear" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_remainderNear_ctx(x, y, ctx)),
                dec_binary_expected(case, x, y),
                false,
            ))
        }

        // min/max — GDAS max/min are the *Number (NaN-as-missing) forms.
        "max" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_maximumNumber_ctx(x, y, ctx)),
                dec_number_expected(case, x, y, true),
                false,
            ))
        }
        "min" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_minimumNumber_ctx(x, y, ctx)),
                dec_number_expected(case, x, y, false),
                false,
            ))
        }
        "maxmag" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_maximumMagnitudeNumber_ctx(x, y, ctx)),
                dec_number_expected(case, x, y, true),
                false,
            ))
        }
        "minmag" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_minimumMagnitudeNumber_ctx(x, y, ctx)),
                dec_number_expected(case, x, y, false),
                false,
            ))
        }

        // Total-order compare -> Int -1/0/1, value-only.
        "comparetotal" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Int(d128_compareTotal(x, y)),
                Val::Int(case.result.parse::<i64>().unwrap_or(i64::MIN)),
                true,
            ))
        }
        "comparetotmag" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Int(d128_compareTotalMag(x, y)),
                Val::Int(case.result.parse::<i64>().unwrap_or(i64::MIN)),
                true,
            ))
        }

        // Transcendentals -> D128, flags checked (irrational results are inexact).
        "exp" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_exp_ctx(x, ctx)), exp_dec(), false))
        }
        "ln" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_ln_ctx(x, ctx)), exp_dec(), false))
        }
        "log10" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_log10_ctx(x, ctx)), exp_dec(), false))
        }
        "lnp1" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_lnp1_ctx(x, ctx)), exp_dec(), false))
        }
        "log2p1" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_log2p1_ctx(x, ctx)), exp_dec(), false))
        }
        "log10p1" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_log10p1_ctx(x, ctx)), exp_dec(), false))
        }
        "expm1" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_expm1_ctx(x, ctx)), exp_dec(), false))
        }
        "exp10m1" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_exp10m1_ctx(x, ctx)), exp_dec(), false))
        }

        // Round-to-integral, fixed-direction forms (Intel) -> D128, flags checked.
        "round_integral_nearest_even" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Dec(d128_roundToIntegralTiesToEven_ctx(x, ctx)),
                exp_dec(),
                false,
            ))
        }
        "round_integral_nearest_away" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Dec(d128_roundToIntegralTiesToAway_ctx(x, ctx)),
                exp_dec(),
                false,
            ))
        }
        "round_integral_zero" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Dec(d128_roundToIntegralTowardZero_ctx(x, ctx)),
                exp_dec(),
                false,
            ))
        }
        "round_integral_positive" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Dec(d128_roundToIntegralTowardPositive_ctx(x, ctx)),
                exp_dec(),
                false,
            ))
        }
        "round_integral_negative" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Dec(d128_roundToIntegralTowardNegative_ctx(x, ctx)),
                exp_dec(),
                false,
            ))
        }

        // Unary class predicates (Intel) -> Bool, no ctx.
        "isfinite" => bool_unary(case, ctx, d128_isFinite),
        "isinf" => bool_unary(case, ctx, d128_isINF),
        "isnan" => bool_unary(case, ctx, d128_isNAN),
        "isnormal" => bool_unary(case, ctx, d128_isNormal),
        "issignaling" => bool_unary(case, ctx, d128_isSNAN),
        "issigned" => bool_unary(case, ctx, d128_isNegative),
        "issubnormal" => bool_unary(case, ctx, d128_isSubnormal),
        "iszero" => bool_unary(case, ctx, d128_isZER),

        // Binary compare predicates (Intel) -> Bool, ctx.
        "isequal" => bool_binary(case, ctx, d128_isEqual_ctx),
        "isnotequal" => bool_binary(case, ctx, d128_isNotEqual_ctx),
        "isgreater" => bool_binary(case, ctx, d128_isGreater_ctx),
        "isgreaterequal" => bool_binary(case, ctx, d128_isGreaterEqual_ctx),
        "isgreaterunordered" => bool_binary(case, ctx, d128_isGreaterUnordered_ctx),
        "isless" => bool_binary(case, ctx, d128_isLess_ctx),
        "islessequal" => bool_binary(case, ctx, d128_isLessEqual_ctx),
        "islessunordered" => bool_binary(case, ctx, d128_isLessUnordered_ctx),
        "isnotgreater" => bool_binary(case, ctx, d128_isNotGreater_ctx),
        "isnotless" => bool_binary(case, ctx, d128_isNotLess_ctx),
        "isordered" => bool_binary(case, ctx, d128_isOrdered_ctx),
        "isunordered" => bool_binary(case, ctx, d128_isUnordered_ctx),
        "sig_greater" => bool_binary(case, ctx, d128_isGreaterSignaling_ctx),
        "sig_greater_equal" => bool_binary(case, ctx, d128_isGreaterEqualSignaling_ctx),
        "sig_greater_unordered" => bool_binary(case, ctx, d128_isGreaterUnorderedSignaling_ctx),
        "sig_less" => bool_binary(case, ctx, d128_isLessSignaling_ctx),
        "sig_less_equal" => bool_binary(case, ctx, d128_isLessEqualSignaling_ctx),
        "sig_less_unordered" => bool_binary(case, ctx, d128_isLessUnorderedSignaling_ctx),
        "sig_not_greater" => bool_binary(case, ctx, d128_isNotGreaterSignaling_ctx),
        "sig_not_less" => bool_binary(case, ctx, d128_isNotLessSignaling_ctx),

        // Total-order predicate (Intel) -> Bool, no ctx.
        "totalorder" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Bool(d128_isTotallyOrdered(x, y)),
                Val::Bool(case.result == "1"),
                false,
            ))
        }
        "totalordermag" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Bool(d128_isTotallyOrderedMag(x, y)),
                Val::Bool(case.result == "1"),
                false,
            ))
        }

        // -> Int (Intel): quantum exponent, ieee class, int64 conversions.
        "quantexp" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Int(d128_quantumInt_ctxnull(x, Some(ctx))),
                int_expected(case),
                false,
            ))
        }
        "ieeeclass" => {
            // Intel spells the class as its 0..9 code; dectest as a name.
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let cls = d128_ieeeClass(x);
            if matches!(case.source, Source::Dectest) {
                Some((
                    Val::Str(dectest_class_name(cls).to_string()),
                    Val::Str(case.result.clone()),
                    false,
                ))
            } else {
                Some((Val::Int(cls), int_expected(case), false))
            }
        }
        "to_int64_rnint" => int_conv(case, ctx, d128_toInt64TiesToEven_ctxnull),
        "to_int64_rninta" => int_conv(case, ctx, d128_toInt64TiesToAway_ctxnull),
        "to_int64_ceil" => int_conv(case, ctx, d128_toInt64TowardPositive_ctxnull),
        "to_int64_floor" => int_conv(case, ctx, d128_toInt64TowardNegative_ctxnull),
        "to_int64_int" => int_conv(case, ctx, d128_toInt64TowardZero_ctxnull),
        "to_int64_xrnint" => int_conv(case, ctx, d128_toInt64TiesToEvenSignalInexact_ctxnull),
        "to_int64_xrninta" => int_conv(case, ctx, d128_toInt64TiesToAwaySignalInexact_ctxnull),
        "to_int64_xceil" => int_conv(case, ctx, d128_toInt64TowardPositiveSignalInexact_ctxnull),
        "to_int64_xfloor" => int_conv(case, ctx, d128_toInt64TowardNegativeSignalInexact_ctxnull),
        "to_int64_xint" => int_conv(case, ctx, d128_toInt64TowardZeroSignalInexact_ctxnull),

        // decimal -> unsigned int64: the full directed family, mirroring the
        // signed to_int64 set one-to-one.
        "to_uint64_rnint" => uint_conv(case, ctx, d128_toUInt64TiesToEven_ctxnull),
        "to_uint64_rninta" => uint_conv(case, ctx, d128_toUInt64TiesToAway_ctxnull),
        "to_uint64_ceil" => uint_conv(case, ctx, d128_toUInt64TowardPositive_ctxnull),
        "to_uint64_floor" => uint_conv(case, ctx, d128_toUInt64TowardNegative_ctxnull),
        "to_uint64_int" => uint_conv(case, ctx, d128_toUInt64TowardZero_ctxnull),
        "to_uint64_xrnint" => uint_conv(case, ctx, d128_toUInt64TiesToEvenSignalInexact_ctxnull),
        "to_uint64_xrninta" => uint_conv(case, ctx, d128_toUInt64TiesToAwaySignalInexact_ctxnull),
        "to_uint64_xceil" => uint_conv(case, ctx, d128_toUInt64TowardPositiveSignalInexact_ctxnull),
        "to_uint64_xfloor" => {
            uint_conv(case, ctx, d128_toUInt64TowardNegativeSignalInexact_ctxnull)
        }
        "to_uint64_xint" => uint_conv(case, ctx, d128_toUInt64TowardZeroSignalInexact_ctxnull),

        // sameQuantum -> Bool, value-only.
        "samequantum" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Bool(d128_isSameQuantum(x, y)),
                Val::Bool(case.result == "1"),
                true,
            ))
        }

        // Range predicates (quiet Bool) + square (unary ctx). Native-corpus only.
        "fitsint64" => bool_unary(case, ctx, d128_fitsInt64),
        "fitsuint64" => bool_unary(case, ctx, d128_fitsUInt64),
        "square" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((Val::Dec(d128_square_ctx(x, ctx)), exp_dec(), false))
        }

        // Native-only: pow/pown/rootn/compound (the sole corpus exercising them).
        "pow" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((Val::Dec(d128_pow_ctx(x, y, ctx)), exp_dec(), false))
        }
        "pown" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let n = case.operands[1].parse::<i64>().unwrap_or(0);
            Some((Val::Dec(d128_pown_ctx(x, n, ctx)), exp_dec(), false))
        }
        "rootn" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let n = case.operands[1].parse::<i64>().unwrap_or(0);
            Some((Val::Dec(d128_rootn_ctx(x, n, ctx)), exp_dec(), false))
        }
        "compound" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let n = case.operands[1].parse::<i64>().unwrap_or(0);
            Some((Val::Dec(d128_compound_ctx(x, n, ctx)), exp_dec(), false))
        }

        // Native-only format styles (dectest covers auto/eng via tosci/toeng).
        "toexp" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Str(d128_format(x, FORMAT_EXPONENTIAL)),
                Val::Str(case.result.clone()),
                false,
            ))
        }
        "toraw" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            Some((
                Val::Str(d128_format(x, FORMAT_COEFFICIENT_QEXP)),
                Val::Str(case.result.clone()),
                false,
            ))
        }

        // Native-only: the NaN-propagating (non-Number) min/max forms.
        "minimum" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((Val::Dec(d128_minimum_ctx(x, y, ctx)), exp_dec(), false))
        }
        "maximum" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((Val::Dec(d128_maximum_ctx(x, y, ctx)), exp_dec(), false))
        }
        "minimummag" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_minimumMagnitude_ctx(x, y, ctx)),
                exp_dec(),
                false,
            ))
        }
        "maximummag" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let y = decode_operand(&case.operands[1], case.source, ctx);
            Some((
                Val::Dec(d128_maximumMagnitude_ctx(x, y, ctx)),
                exp_dec(),
                false,
            ))
        }

        // Native-only: isQNaN predicate.
        "isqnan" => bool_unary(case, ctx, d128_isQNAN),

        // Decimal64 -> decimal128 widening decode. Operand 0 is a 16-hex
        // decimal64 word (op-specific parse), NOT a generic bid128/dpd128 form.
        "from_bid64" => {
            let bits = decode64_hex(&case.operands[0]);
            Some((Val::Dec(d128_from_bid64(bits)), exp_dec(), false))
        }
        "from_dpd64" => {
            let bits = decode64_hex(&case.operands[0]);
            Some((Val::Dec(d128_from_dpd64(bits)), exp_dec(), false))
        }

        // Strict decimal character sequence -> decimal128 parse (native-only).
        // The operand is the RAW string, taken verbatim (NOT the generic decode
        // -- a FAIL operand is deliberately un-parseable). A `FAIL` result token
        // asserts d128_parse REJECTS the input (observed "did it parse" must be
        // false, i.e. expected `result != "1"`); otherwise the parsed value is
        // compared bitwise against the decoded expected. A None on a success line
        // is an impl error -- the sNaN0 poison mismatches the expected value and
        // never collides with an authored expected except a literal sNaN.
        "parse" => {
            let parsed = d128_parse(&case.operands[0]);
            if case.result == "FAIL" {
                Some((
                    Val::Bool(parsed.is_some()),
                    Val::Bool(case.result == "1"),
                    false,
                ))
            } else {
                Some((Val::Dec(parsed.unwrap_or(D128_SNAN0)), exp_dec(), false))
            }
        }

        // Intel-only conversions (RosettaCoveragePartitionWorkOrder.md Phase 1).
        "from_int64" => {
            let n = case.operands[0].parse::<i64>().unwrap_or(0);
            Some((Val::Dec(d128_fromInt64(n)), exp_dec(), false))
        }
        "from_uint64" => {
            let n = case.operands[0].parse::<u64>().unwrap_or(0);
            Some((Val::Dec(d128_fromUInt64(n)), exp_dec(), false))
        }
        // Rounding parse: rounds to 34 digits in the case's mode, raises flags.
        // A rejected string yields NaN (+ invalid).
        "parse_ctx" => {
            let parsed = d128_parse_ctx(&case.operands[0], ctx);
            Some((Val::Dec(parsed.unwrap_or(D128_QNAN0)), exp_dec(), false))
        }
        // Quiet round-to-integral in the case's rounding direction.
        "round_integral_mode" => {
            let x = decode_operand(&case.operands[0], case.source, ctx);
            let r = match case.rounding {
                Round::ROUND_TOWARD_NEGATIVE => d128_roundToIntegralTowardNegative_ctx(x, ctx),
                Round::ROUND_TOWARD_POSITIVE => d128_roundToIntegralTowardPositive_ctx(x, ctx),
                Round::ROUND_TOWARD_ZERO => d128_roundToIntegralTowardZero_ctx(x, ctx),
                Round::ROUND_TIES_TO_AWAY => d128_roundToIntegralTiesToAway_ctx(x, ctx),
                _ => d128_roundToIntegralTiesToEven_ctx(x, ctx),
            };
            Some((Val::Dec(r), exp_dec(), false))
        }
        // Convert to Int64, signaling inexact, in the case's rounding direction.
        "to_int64_xmode" => {
            let f: fn(D128, Option<&Context>) -> i64 = match case.rounding {
                Round::ROUND_TOWARD_NEGATIVE => d128_toInt64TowardNegativeSignalInexact_ctxnull,
                Round::ROUND_TOWARD_POSITIVE => d128_toInt64TowardPositiveSignalInexact_ctxnull,
                Round::ROUND_TOWARD_ZERO => d128_toInt64TowardZeroSignalInexact_ctxnull,
                Round::ROUND_TIES_TO_AWAY => d128_toInt64TiesToAwaySignalInexact_ctxnull,
                _ => d128_toInt64TiesToEvenSignalInexact_ctxnull,
            };
            int_conv(case, ctx, f)
        }

        _ => None,
    }
}

/// dectest's class names, indexed by the IEEE class code (Intel's bid128_class
/// numbering: 0 sNaN ... 9 +Infinity).
fn dectest_class_name(cls: i64) -> &'static str {
    match cls {
        0 => "sNaN",
        1 => "NaN",
        2 => "-Infinity",
        3 => "-Normal",
        4 => "-Subnormal",
        5 => "-Zero",
        6 => "+Zero",
        7 => "+Subnormal",
        8 => "+Normal",
        9 => "+Infinity",
        _ => "?class",
    }
}

/// Operand count every case of a dispatch token must carry (Rosetta.md §9,
/// R-7), or `None` for a token with no dispatch arm. An explicit table so it
/// ports verbatim.
pub(super) fn arity(op: &str) -> Option<usize> {
    match op {
        "fma" => Some(3),
        "add"
        | "subtract"
        | "multiply"
        | "divide"
        | "copysign"
        | "compare"
        | "comparesig"
        | "comparetotal"
        | "comparetotmag"
        | "quantize"
        | "divideint"
        | "remainder"
        | "remaindernear"
        | "scaleb"
        | "samequantum"
        | "max"
        | "min"
        | "maxmag"
        | "minmag"
        | "minimum"
        | "maximum"
        | "minimummag"
        | "maximummag"
        | "isequal"
        | "isnotequal"
        | "isgreater"
        | "isgreaterequal"
        | "isgreaterunordered"
        | "isless"
        | "islessequal"
        | "islessunordered"
        | "isnotgreater"
        | "isnotless"
        | "isordered"
        | "isunordered"
        | "sig_greater"
        | "sig_greater_equal"
        | "sig_greater_unordered"
        | "sig_less"
        | "sig_less_equal"
        | "sig_less_unordered"
        | "sig_not_greater"
        | "sig_not_less"
        | "totalorder"
        | "totalordermag"
        | "pow"
        | "pown"
        | "rootn"
        | "compound" => Some(2),
        "abs"
        | "copyabs"
        | "minus"
        | "copynegate"
        | "copy"
        | "reduce"
        | "apply"
        | "sqrt"
        | "square"
        | "exp"
        | "exp10"
        | "ln"
        | "log10"
        | "lnp1"
        | "log2p1"
        | "log10p1"
        | "expm1"
        | "exp10m1"
        | "tosci"
        | "toeng"
        | "toexp"
        | "toraw"
        | "logb"
        | "nextplus"
        | "nextminus"
        | "tointegralx"
        | "round_integral_nearest_even"
        | "round_integral_nearest_away"
        | "round_integral_zero"
        | "round_integral_positive"
        | "round_integral_negative"
        | "isfinite"
        | "isinf"
        | "isnan"
        | "isqnan"
        | "isnormal"
        | "issignaling"
        | "issigned"
        | "issubnormal"
        | "iszero"
        | "quantexp"
        | "ieeeclass"
        | "to_int64_rnint"
        | "to_int64_rninta"
        | "to_int64_ceil"
        | "to_int64_floor"
        | "to_int64_int"
        | "to_int64_xrnint"
        | "to_int64_xrninta"
        | "to_int64_xceil"
        | "to_int64_xfloor"
        | "to_int64_xint"
        | "to_uint64_rnint"
        | "to_uint64_rninta"
        | "to_uint64_ceil"
        | "to_uint64_floor"
        | "to_uint64_int"
        | "to_uint64_xrnint"
        | "to_uint64_xrninta"
        | "to_uint64_xceil"
        | "to_uint64_xfloor"
        | "to_uint64_xint"
        | "fitsint64"
        | "fitsuint64"
        | "from_bid64"
        | "from_dpd64"
        | "parse"
        | "from_int64"
        | "from_uint64"
        | "parse_ctx"
        | "round_integral_mode"
        | "to_int64_xmode" => Some(1),
        _ => None,
    }
}

/// R-7 operand-count rule. Too few operands is always an error. Intel's own
/// runner (readtest.c) splits a line by token count and passes each function
/// only the operands it takes, so an Intel line may carry extra operands the op
/// ignores (18 nextup/nextdown lines do). Every other source must match.
fn operand_count_ok(case: &Case) -> bool {
    let Some(arity) = arity(&case.operation) else {
        return false;
    };
    let n = case.operands.len();
    if matches!(case.source, Source::Intel) {
        return n >= arity;
    }
    n == arity
}

// MARK: - Run loop

pub(super) struct Outcome {
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub failures: Vec<String>,
}

const FAILURE_CAP: usize = 40;

/// The dectest corpus files shipped under tests/resources/dectest (mirrors
/// RosettaDectestMaps.corpusFiles).
pub(super) const CORPUS_FILES: &[&str] = &[
    "_754_2019.dectest",
    "decQuad.decTest",
    "dqAbs.decTest",
    "dqAdd.decTest",
    "dqBase.decTest",
    "dqCanonical.decTest",
    "dqClass.decTest",
    "dqCompare.decTest",
    "dqCompareSig.decTest",
    "dqCompareTotal.decTest",
    "dqCompareTotalMag.decTest",
    "dqCopy.decTest",
    "dqCopyAbs.decTest",
    "dqCopyNegate.decTest",
    "dqCopySign.decTest",
    "dqDivide.decTest",
    "dqDivideInt.decTest",
    "dqEncode.decTest",
    "dqFMA.decTest",
    "dqLogB.decTest",
    "dqMax.decTest",
    "dqMaxMag.decTest",
    "dqMin.decTest",
    "dqMinMag.decTest",
    "dqMinus.decTest",
    "dqMultiply.decTest",
    "dqNextMinus.decTest",
    "dqNextPlus.decTest",
    "dqPlus.decTest",
    "dqQuantize.decTest",
    "dqReduce.decTest",
    "dqRemainder.decTest",
    "dqRemainderNear.decTest",
    "dqSameQuantum.decTest",
    "dqScaleB.decTest",
    "dqShift.decTest",
    "dqSubtract.decTest",
    "dqToIntegral.decTest",
    "exp.decTest",
    "ln.decTest",
    "log10.decTest",
];

pub(super) fn run_all() -> Outcome {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/rosetta");
    let mut out = Outcome {
        passed: 0,
        failed: 0,
        skipped: 0,
        failures: Vec::new(),
    };

    let dectest_dir = root.join("dectest");
    for file in CORPUS_FILES {
        let path = dectest_dir.join(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read corpus file {}: {e}", path.display()));
        for case in dectest::parse(&text) {
            run_case(&case, &mut out);
        }
    }

    let fptest_dir = root.join("fptest");
    for file in fptest::CORPUS_FILES {
        let path = fptest_dir.join(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read corpus file {}: {e}", path.display()));
        for case in fptest::parse(&text) {
            run_case(&case, &mut out);
        }
    }

    let intel_path = root.join("intel").join(intel::CORPUS_FILE);
    let text = std::fs::read_to_string(&intel_path)
        .unwrap_or_else(|e| panic!("cannot read corpus file {}: {e}", intel_path.display()));
    for case in intel::parse(&text) {
        run_case(&case, &mut out);
    }

    // Native: native.index minus this port's exclusions (native_corpus.rs).
    // Per-file counts, so a gate can compare each file's cases with its active
    // lines (D48RustWorkOrder.md R-10).
    for path in super::native_corpus::files(&root, "core") {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read corpus file {}: {e}", path.display()));
        let name = super::native_corpus::file_name(&path);
        let cases = native::parse(&text, &name);
        let (passed, failed) = (out.passed, out.failed);
        for case in &cases {
            run_case(case, &mut out);
        }
        println!(
            "    native core {name}: {} cases, {} passed, {} failed",
            cases.len(),
            out.passed - passed,
            out.failed - failed
        );
    }
    out
}

fn run_case(case: &Case, out: &mut Outcome) {
    // Per-line vector filters (sNaN / 2019-divergence; erroneous Intel rows).
    // fptest has no skip-list.
    let skipped = match case.source {
        Source::Dectest => SKIP_LINES.contains(&case.text.trim()),
        Source::Intel => intel::skips(&case.text),
        Source::Fptest | Source::Native => false,
    };
    if skipped {
        out.skipped += 1;
        return;
    }

    // R-7: a line whose operand count doesn't fit its op is a failure naming
    // it, never a crash or a silent drop. Skip-list it (with a reason) to
    // accept it.
    if !operand_count_ok(case) {
        out.failed += 1;
        if out.failures.len() < FAILURE_CAP {
            out.failures.push(format!(
                "[{}] {}\n  operand count {} does not fit op '{}' (arity {:?})",
                source_tag(case.source),
                case.text,
                case.operands.len(),
                case.operation,
                arity(&case.operation)
            ));
        }
        return;
    }

    let ctx = Context::with_rounding(case.rounding);
    let Some((observed, expected, value_only)) = dispatch(case, &ctx) else {
        // An included op with no dispatch arm is a failure, not a gap (R-7).
        out.failed += 1;
        if out.failures.len() < FAILURE_CAP {
            out.failures.push(format!(
                "[{}] {}\n  no dispatch arm for '{}'",
                source_tag(case.source),
                case.text,
                case.operation
            ));
        }
        return;
    };

    let observed_flags = ctx.exceptionLetters();
    let (pass, detail) = match case.source {
        Source::Dectest | Source::Intel | Source::Native => {
            reconcile_plain(case, &observed, &expected, value_only, &observed_flags)
        }
        Source::Fptest => reconcile_fptest(case, &observed, &expected, &observed_flags, &ctx),
    };

    if pass {
        out.passed += 1;
    } else {
        out.failed += 1;
        if out.failures.len() < FAILURE_CAP {
            out.failures.push(format!(
                "[{}] {}\n  {detail}",
                source_tag(case.source),
                case.text
            ));
        }
    }
}

fn source_tag(source: Source) -> &'static str {
    match source {
        Source::Dectest => "dectest",
        Source::Fptest => "fptest",
        Source::Intel => "intel",
        Source::Native => "native",
    }
}

// MARK: - Reconcile. The plain path serves dectest + Intel (value by kind, flags
// exact); fptest layers trap-unwrap + tininess-`u`-strip on top.

/// By-kind value match with the Intel invalid-sentinel allowance: an Int op that
/// signals invalid returns an implementation-defined sentinel. Signed ops use
/// Int32.min (Intel) or Int64.min (this library); the unsigned toUInt64 uses 0
/// (this library) or 2^63 = Int64.min bit-pattern (Intel). Accept any of those
/// pairings when invalid is signaled.
fn value_matches(observed: &Val, expected: &Val, invalid: bool) -> bool {
    if invalid && let (Val::Int(o), Val::Int(e)) = (observed, expected) {
        let sentinel = |v: i64| v == i64::MIN || v == i32::MIN as i64 || v == 0;
        if sentinel(*o) && sentinel(*e) {
            return true;
        }
    }
    observed.equals(expected)
}

fn reconcile_plain(
    case: &Case,
    observed: &Val,
    expected: &Val,
    value_only: bool,
    observed_flags: &str,
) -> (bool, String) {
    let invalid = observed_flags.contains('i');
    let value_ok = value_matches(observed, expected, invalid);
    // The flag-column leniency is the dectest quiet path's, not the op's: the
    // same canonical ops from Intel ARE flag-checked.
    let check_flags = !(case.source == Source::Dectest && value_only);
    let flags_ok = !check_flags || observed_flags == case.expected_flags;
    if value_ok && flags_ok {
        return (true, String::new());
    }
    (
        false,
        format!(
            "value obs: {observed}  exp: {expected}  ok={value_ok}\n  flags obs: '{observed_flags}'  exp: '{}'  ok={flags_ok} checked={check_flags}",
            case.expected_flags
        ),
    )
}

/// The d128 trap-handler wrapping bias (3·Emax/2).
const TRAP_WRAP_BIAS: i64 = 9216;

fn reconcile_fptest(
    case: &Case,
    observed: &Val,
    expected: &Val,
    observed_flags: &str,
    ctx: &Context,
) -> (bool, String) {
    let (Val::Dec(obs), Val::Dec(exp)) = (observed, expected) else {
        return (false, format!("fptest non-dec result: {observed}"));
    };
    let obs = *obs;
    let exp = *exp;

    // Value. `#` result = "any" → no value assertion (flags still checked).
    if case.result != "#" && !d128_bitwiseEQ(obs, exp) {
        // Trap-enabled overflow/underflow vector: un-wrap the 1985 trapped result
        // (scaleB by ∓bias) to recover our default value, assert it, skip flags.
        if let Some(delta) = trap_wrap_delta(case, obs, ctx.isOverflow()) {
            let unwrapped =
                d128_scaleB_ctxnull(exp, delta, Some(&Context::with_rounding(case.rounding)));
            if d128_bitwiseEQ(unwrapped, obs) {
                return (true, String::new());
            }
            return (
                false,
                format!(
                    "trap-unwrap mismatch: unwrapped {} vs obs {}",
                    d128_format(unwrapped, FORMAT_COEFFICIENT_QEXP),
                    d128_format(obs, FORMAT_COEFFICIENT_QEXP)
                ),
            );
        }
        return (
            false,
            format!(
                "value obs: {}  exp: {}",
                d128_format(obs, FORMAT_COEFFICIENT_QEXP),
                d128_format(exp, FORMAT_COEFFICIENT_QEXP)
            ),
        );
    }

    // Flags, with the tininess `u` divergence stripped from both sides (fptest
    // and this library disagree on tininess detection).
    let exp_sin_u: String = case.expected_flags.chars().filter(|&c| c != 'u').collect();
    let obs_sin_u: String = observed_flags.chars().filter(|&c| c != 'u').collect();
    if observed_flags.contains('u') && !case.expected_flags.contains('u') {
        return (
            false,
            format!("reported underflow but fptest did not: obs '{observed_flags}'"),
        );
    }
    if exp_sin_u != obs_sin_u {
        return (
            false,
            format!(
                "flags obs: '{observed_flags}'  exp: '{}' (u-stripped)",
                case.expected_flags
            ),
        );
    }
    (true, String::new())
}

/// The fptest trap un-wrap for the public-API (wrapper) runner
/// (WrapperSkipParityWorkOrder.md WS-2): the same delta and `scaleB` as the core
/// path above, with values crossing as public BID128 patterns. Returns the
/// un-wrapped expected value, or `None` if the line is not a trapped
/// overflow/underflow (then the value compares as written). On `Some` the caller
/// asserts the value only — trapped flags follow 1985 conventions.
pub(super) fn trap_unwrap_public(
    case: &Case,
    observed: u128,
    expected: u128,
    overflowed: bool,
) -> Option<u128> {
    let delta = trap_wrap_delta(case, d128_from_bid128(U128(observed)), overflowed)?;
    let exp = d128_from_bid128(U128(expected));
    let unwrapped = d128_scaleB_ctxnull(exp, delta, Some(&Context::with_rounding(case.rounding)));
    Some(d128_to_bid128(unwrapped).0)
}

/// The scaleB exponent delta to un-wrap a trap-enabled fptest vector, or None.
fn trap_wrap_delta(case: &Case, observed: D128, overflowed: bool) -> Option<i64> {
    if case.traps.contains('o') && case.expected_flags.contains('o') && overflowed {
        return Some(TRAP_WRAP_BIAS);
    }
    if case.traps.contains('u')
        && case.expected_flags.contains('u')
        && d128_isFinite(observed)
        && !d128_isNormal(observed)
    {
        return Some(-TRAP_WRAP_BIAS);
    }
    None
}

/// Per-line skips ported verbatim from RosettaDectestSkips.lines. Of the
/// implemented ops only the abs/minus entries can fire; the rest reference
/// not-yet-implemented ops (filtered earlier) and are kept for fidelity / future
/// waves.
pub(super) const SKIP_LINES: &[&str] = &[
    "dqabs523 abs  sNaN    ->  NaN   Invalid_operation",
    "dqabs525 abs  sNaN33  ->  NaN33 Invalid_operation",
    "dqabs526 abs  -NaN22  -> -NaN22",
    "dqabs527 abs -sNaN33  -> -NaN33 Invalid_operation",
    "dqabs900 abs  # -> NaN Invalid_operation",
    "dqbas561 toSci \"qNaN\"            -> NaN Conversion_syntax",
    "dqbas725 toSci 'NaN1234567890123456781234567890123456' -> NaN Conversion_syntax",
    "dqbas745 toSci 'sNaN1234567890123456787234561234567890' -> NaN Conversion_syntax",
    "dqmax161 max  sNaN -Inf   ->  NaN  Invalid_operation",
    "dqmax162 max  sNaN -1000  ->  NaN  Invalid_operation",
    "dqmax163 max  sNaN -1     ->  NaN  Invalid_operation",
    "dqmax164 max  sNaN -0     ->  NaN  Invalid_operation",
    "dqmax165 max  sNaN  0     ->  NaN  Invalid_operation",
    "dqmax166 max  sNaN  1     ->  NaN  Invalid_operation",
    "dqmax167 max  sNaN  1000  ->  NaN  Invalid_operation",
    "dqmax171 max -Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmax172 max -1000 sNaN   ->  NaN  Invalid_operation",
    "dqmax173 max -1    sNaN   ->  NaN  Invalid_operation",
    "dqmax174 max -0    sNaN   ->  NaN  Invalid_operation",
    "dqmax175 max  0    sNaN   ->  NaN  Invalid_operation",
    "dqmax176 max  1    sNaN   ->  NaN  Invalid_operation",
    "dqmax177 max  1000 sNaN   ->  NaN  Invalid_operation",
    "dqmax178 max  Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmax191 max  sNaN99 -Inf    ->  NaN99 Invalid_operation",
    "dqmax192 max  sNaN98 -1      ->  NaN98 Invalid_operation",
    "dqmax196 max -Inf    sNaN92  ->  NaN92 Invalid_operation",
    "dqmax197 max  0      sNaN91  ->  NaN91 Invalid_operation",
    "dqmax198 max  Inf   -sNaN90  -> -NaN90 Invalid_operation",
    "dqmin161 min  sNaN -Inf   ->  NaN  Invalid_operation",
    "dqmin162 min  sNaN -1000  ->  NaN  Invalid_operation",
    "dqmin163 min  sNaN -1     ->  NaN  Invalid_operation",
    "dqmin164 min  sNaN -0     ->  NaN  Invalid_operation",
    "dqmin165 min -sNaN  0     -> -NaN  Invalid_operation",
    "dqmin166 min -sNaN  1     -> -NaN  Invalid_operation",
    "dqmin167 min  sNaN  1000  ->  NaN  Invalid_operation",
    "dqmin171 min -Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmin172 min -1000 sNaN   ->  NaN  Invalid_operation",
    "dqmin173 min -1    sNaN   ->  NaN  Invalid_operation",
    "dqmin174 min -0    sNaN   ->  NaN  Invalid_operation",
    "dqmin175 min  0    sNaN   ->  NaN  Invalid_operation",
    "dqmin176 min  1    sNaN   ->  NaN  Invalid_operation",
    "dqmin177 min  1000 sNaN   ->  NaN  Invalid_operation",
    "dqmin178 min  Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmin191 min  sNaN99 -Inf    ->  NaN99 Invalid_operation",
    "dqmin192 min  sNaN98 -11     ->  NaN98 Invalid_operation",
    "dqmin196 min -Inf    sNaN92  ->  NaN92 Invalid_operation",
    "dqmin197 min  088    sNaN91  ->  NaN91 Invalid_operation",
    "dqmin198 min  Inf   -sNaN90  -> -NaN90 Invalid_operation",
    "dqmng161 minmag  sNaN -Inf   ->  NaN  Invalid_operation",
    "dqmng162 minmag  sNaN -1000  ->  NaN  Invalid_operation",
    "dqmng163 minmag  sNaN -1     ->  NaN  Invalid_operation",
    "dqmng164 minmag  sNaN -0     ->  NaN  Invalid_operation",
    "dqmng165 minmag -sNaN  0     -> -NaN  Invalid_operation",
    "dqmng166 minmag -sNaN  1     -> -NaN  Invalid_operation",
    "dqmng167 minmag  sNaN  1000  ->  NaN  Invalid_operation",
    "dqmng171 minmag -Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmng172 minmag -1000 sNaN   ->  NaN  Invalid_operation",
    "dqmng173 minmag -1    sNaN   ->  NaN  Invalid_operation",
    "dqmng174 minmag -0    sNaN   ->  NaN  Invalid_operation",
    "dqmng175 minmag  0    sNaN   ->  NaN  Invalid_operation",
    "dqmng176 minmag  1    sNaN   ->  NaN  Invalid_operation",
    "dqmng177 minmag  1000 sNaN   ->  NaN  Invalid_operation",
    "dqmng178 minmag  Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmng191 minmag  sNaN99 -Inf    ->  NaN99 Invalid_operation",
    "dqmng192 minmag  sNaN98 -11     ->  NaN98 Invalid_operation",
    "dqmng196 minmag -Inf    sNaN92  ->  NaN92 Invalid_operation",
    "dqmng197 minmag  088    sNaN91  ->  NaN91 Invalid_operation",
    "dqmng198 minmag  Inf   -sNaN90  -> -NaN90 Invalid_operation",
    "dqmns021 minus         NaN  -> NaN",
    "dqmns022 minus        -NaN  -> -NaN",
    "dqmns023 minus        sNaN  -> NaN  Invalid_operation",
    "dqmns024 minus       -sNaN  -> -NaN Invalid_operation",
    "dqmns031 minus       NaN13  -> NaN13",
    "dqmns032 minus      -NaN13  -> -NaN13",
    "dqmns033 minus      sNaN13  -> NaN13   Invalid_operation",
    "dqmns034 minus     -sNaN13  -> -NaN13  Invalid_operation",
    "dqmns035 minus       NaN70  -> NaN70",
    "dqmns036 minus      -NaN70  -> -NaN70",
    "dqmns037 minus      sNaN101 -> NaN101  Invalid_operation",
    "dqmns038 minus     -sNaN101 -> -NaN101 Invalid_operation",
    "dqmns111 minus          0   -> 0",
    "dqmns113 minus       0E+4   -> 0E+4",
    "dqmns115 minus     0.0000   -> 0.0000",
    "dqmns117 minus      0E-141  -> 0E-141",
    "dqmxg161 maxmag  sNaN -Inf   ->  NaN  Invalid_operation",
    "dqmxg162 maxmag  sNaN -1000  ->  NaN  Invalid_operation",
    "dqmxg163 maxmag  sNaN -1     ->  NaN  Invalid_operation",
    "dqmxg164 maxmag  sNaN -0     ->  NaN  Invalid_operation",
    "dqmxg165 maxmag  sNaN  0     ->  NaN  Invalid_operation",
    "dqmxg166 maxmag  sNaN  1     ->  NaN  Invalid_operation",
    "dqmxg167 maxmag  sNaN  1000  ->  NaN  Invalid_operation",
    "dqmxg171 maxmag -Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmxg172 maxmag -1000 sNaN   ->  NaN  Invalid_operation",
    "dqmxg173 maxmag -1    sNaN   ->  NaN  Invalid_operation",
    "dqmxg174 maxmag -0    sNaN   ->  NaN  Invalid_operation",
    "dqmxg175 maxmag  0    sNaN   ->  NaN  Invalid_operation",
    "dqmxg176 maxmag  1    sNaN   ->  NaN  Invalid_operation",
    "dqmxg177 maxmag  1000 sNaN   ->  NaN  Invalid_operation",
    "dqmxg178 maxmag  Inf  sNaN   ->  NaN  Invalid_operation",
    "dqmxg191 maxmag  sNaN99 -Inf    ->  NaN99 Invalid_operation",
    "dqmxg192 maxmag  sNaN98 -1      ->  NaN98 Invalid_operation",
    "dqmxg196 maxmag -Inf    sNaN92  ->  NaN92 Invalid_operation",
    "dqmxg197 maxmag  0      sNaN91  ->  NaN91 Invalid_operation",
    "dqmxg198 maxmag  Inf   -sNaN90  -> -NaN90 Invalid_operation",
    // remainder/remaindernear: IEEE 754-2019 §5.3.1 exact; GDAS signals
    // Division_impossible (RemainderExactWorkOrder.md RX-1/RX-2).
    "dqrem1051 remainder  1e+277  1e-311 ->  NaN Division_impossible",
    "dqrem1052 remainder  1e+277 -1e-311 ->  NaN Division_impossible",
    "dqrem1053 remainder -1e+277  1e-311 ->  NaN Division_impossible",
    "dqrem1054 remainder -1e+277 -1e-311 ->  NaN Division_impossible",
    "dqrem421 remainder   1E+6144        1  ->   NaN Division_impossible",
    "dqrem772  remainder  1234568888888887777777777890123456   0.1  ->  NaN Division_impossible",
    "dqrem773  remainder  1234568888888887777777777890123456   0.01 ->  NaN Division_impossible",
    "dqrmn1051 remaindernear  1e+277  1e-311 ->  NaN Division_impossible",
    "dqrmn1052 remaindernear  1e+277 -1e-311 ->  NaN Division_impossible",
    "dqrmn1053 remaindernear -1e+277  1e-311 ->  NaN Division_impossible",
    "dqrmn1054 remaindernear -1e+277 -1e-311 ->  NaN Division_impossible",
    "dqrmn421 remaindernear   1E+6144        1  ->   NaN Division_impossible",
    "dqrmn772  remaindernear  1234500000000000000000067890123456   0.1  ->  NaN Division_impossible",
    "dqrmn773  remaindernear  1234500000000000000000067890123456   0.01 ->  NaN Division_impossible",
    "dqscb018 scaleb  10  Infinity -> NaN Invalid_operation",
    "dqscb019 scaleb  10 -Infinity -> NaN Invalid_operation",
    "dqscb025 scaleb    4    NaN    -> NaN",
    "dqscb026 scaleb -Inf   -NaN    -> -NaN",
    "dqscb027 scaleb    4   sNaN    -> NaN Invalid_operation",
    "dqscb028 scaleb  Inf  -sNaN    -> -NaN Invalid_operation",
    "dqscb031 scaleb  1.23    1.00 ->  NaN Invalid_operation",
    "dqscb032 scaleb  1.23    1.1  ->  NaN Invalid_operation",
    "dqscb033 scaleb  1.23    1.01 ->  NaN Invalid_operation",
    "dqscb034 scaleb  1.23    0.01 ->  NaN Invalid_operation",
    "dqscb035 scaleb  1.23    0.11 ->  NaN Invalid_operation",
    "dqscb036 scaleb  1.23    0.999999999 ->  NaN Invalid_operation",
    "dqscb039 scaleb  1.23   -1.1  ->  NaN Invalid_operation",
    "dqscb040 scaleb  1.23   -1.01 ->  NaN Invalid_operation",
    "dqscb041 scaleb  1.23   -0.01 ->  NaN Invalid_operation",
    "dqscb042 scaleb  1.23   -0.11 ->  NaN Invalid_operation",
    "dqscb043 scaleb  1.23   -0.999999999 ->  NaN Invalid_operation",
    "dqscb044 scaleb  1.23    0.1         ->  NaN Invalid_operation",
    "dqscb045 scaleb  1.23    1E+1        ->  NaN Invalid_operation",
    "dqscb046 scaleb  1.23    1.1234E+6   ->  NaN Invalid_operation",
    "dqscb047 scaleb  1.23    1.123E+4    ->  NaN Invalid_operation",
    "dqscb0614 scaleb  1.23   -1.00 ->  NaN Invalid_operation",
    "dqscb122 scaleb  1.23    12357       ->  NaN Invalid_operation",
    "dqscb123 scaleb  1.23    12358       ->  NaN Invalid_operation",
    "dqscb126 scaleb  1.23   -12357       ->  NaN Invalid_operation",
    "dqscb127 scaleb  1.23   -12358       ->  NaN Invalid_operation",
    "dqscb861 scaleb  NaN01   -Inf     ->  NaN1",
    "dqscb864 scaleb  NaN04    Inf     ->  NaN4",
    "dqscb865 scaleb  NaN05    NaN61   ->  NaN5",
    "dqscb866 scaleb -Inf     -NaN71   -> -NaN71",
    "dqscb867 scaleb -1000     NaN81   ->  NaN81",
    "dqscb868 scaleb  1000     NaN91   ->  NaN91",
    "dqscb869 scaleb  Inf      NaN101  ->  NaN101",
    "dqscb871 scaleb  sNaN011  -Inf    ->  NaN11  Invalid_operation",
    "dqscb874 scaleb  sNaN014   NaN171 ->  NaN14  Invalid_operation",
    "dqscb875 scaleb  sNaN015  sNaN181 ->  NaN15  Invalid_operation",
    "dqscb876 scaleb  NaN016   sNaN191 ->  NaN191 Invalid_operation",
    "dqscb877 scaleb -Inf      sNaN201 ->  NaN201 Invalid_operation",
    "dqscb878 scaleb -1000     sNaN211 ->  NaN211 Invalid_operation",
    "dqscb879 scaleb  1000    -sNaN221 -> -NaN221 Invalid_operation",
    "dqscb880 scaleb  Inf      sNaN231 ->  NaN231 Invalid_operation",
    "dqscb881 scaleb  NaN025   sNaN241 ->  NaN241 Invalid_operation",
    "logx1308 log10 1.0000000000000000000000000000000001 -> 4.342944819032518276511289189166051E-35 Inexact Rounded",
    "qscb876 scaleb  NaN016   sNaN191 ->  NaN191 Invalid_operation",
];
