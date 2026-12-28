// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Rosetta — public-wrapper variant (WrapperLayer.md §7). Drives the dectest,
// fptest, and Intel corpora through the PUBLIC `Decimal128` API (no engine
// access), reusing the neutral case parsers; only the dispatch + comparison
// differ. The real proof that the wrapper transduces the validated engine.
//
//   - operands  -> public construction: from_bid128/from_dpd128 for hex, ctx.parse_or_nan
//                  for dectest decimals (round + flag on parse), Decimal128::parse
//                  elsewhere, + Q/S NaN literals.
//   - operation -> public Decimal128 methods, flag-tracked via DecimalContext.
//   - result    -> compared by rendered string / canonical BID pattern / Int /
//                  DecimalComparison; flags via DecimalFlags.
//
// Intel expected values go through the core runner's Intel expectation-normalize
// (NaN payload, min/max Number cohort) by reference before the compare
// (WrapperIntelNormalizeWorkOrder.md WN-1/WN-2), so every Intel line is checked
// exactly. fptest trap-enabled lines are un-wrapped by the core runner's trap
// un-wrap by reference (WrapperSkipParityWorkOrder.md WS-1/WS-2), and every other
// line the core runner checks is checked here too, so the only skips are the
// shared dectest/Intel skips (resources/rosetta/<source>.skip; counted by
// reason tag, never failed).

use crate::{Decimal128, DecimalComparison, DecimalContext, DecimalFlags, DecimalStyle, Rounding};

use super::case::{Case, Source};
use super::{dectest, dispatch, fptest, intel, native};

#[derive(Default)]
pub(super) struct Outcome {
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub failures: Vec<String>,
    /// Skip count per reason, printed after the totals (as Swift's runner does).
    pub skip_reasons: std::collections::BTreeMap<String, u64>,
}

impl Outcome {
    fn skip(&mut self, reason: impl Into<String>) {
        self.skipped += 1;
        *self.skip_reasons.entry(reason.into()).or_insert(0) += 1;
    }
}

const FAILURE_CAP: usize = 25;

// MARK: - Run

pub(super) fn evaluate(case: &Case, out: &mut Outcome) {
    // The shared per-line skips (resources/rosetta/<source>.skip), the same ones
    // the core runner applies, counted by reason tag.
    if let Some(tag) = super::shared::skip_tag(case) {
        out.skip(tag);
        return;
    }

    let mut ctx = DecimalContext::with_rounding(Rounding::from_core(case.rounding));
    // The direction-fixed convertToInteger ops carry their rounding in the op
    // name, not in `case.rounding`. Under modifier-as-receiver there is no
    // rounding parameter, so we set the context's rounding to the op's fixed
    // direction before dispatch and read it back inside `ctx.to_int64(_)`
    // (WrapperLayer.md §11.2.3).
    if let Some(dir) = convert_to_integer_direction(case.operation.as_str()) {
        ctx.set_rounding(dir);
    }
    let rnd = ctx.rounding();
    match plan(case, &ctx, rnd) {
        // A native line is written for this library, so a line the wrapper
        // can't run is a failure, not a skip (D48RustWorkOrder.md R-10).
        Plan::Skip(_) if matches!(case.source, Source::Native) => {
            out.failed += 1;
            if out.failures.len() < FAILURE_CAP {
                out.failures.push(format!(
                    "[native] {}\n  the wrapper runner has no plan for this op",
                    case.text
                ));
            }
        }
        Plan::Skip(reason) => out.skip(reason),
        Plan::Dec(actual, style, check_flags) => {
            compare_dec(case, actual, style, &ctx, check_flags, out)
        }
        Plan::DecRnd(ctx_result, rnd_result, check_flags) => {
            compare_dec_rnd(case, ctx_result, rnd_result, &ctx, check_flags, out)
        }
        Plan::Bool(actual, check_flags) => compare_bool(case, actual, &ctx, check_flags, out),
        Plan::Cmp(actual, check_flags) => compare_cmp(case, actual, &ctx, check_flags, out),
        Plan::Int(actual, check_flags) => compare_int(case, actual, &ctx, check_flags, out),
        Plan::Uint(actual, check_flags) => compare_uint(case, actual, &ctx, check_flags, out),
        Plan::Fail(why) => {
            out.failed += 1;
            if out.failures.len() < FAILURE_CAP {
                out.failures.push(why);
            }
        }
        Plan::Pass => out.passed += 1,
    }
}

// MARK: - Dispatch

enum Plan {
    Dec(Decimal128, DecimalStyle, bool),
    // A rounding-bearing op evaluated through BOTH the `_ctx` (flag-tracking) and
    // the `_rnd` (flag-free, direction-on-`Rounding`) wrapper surfaces. The two
    // must be bit-identical (they forward to the same core body); the `_ctx`
    // result then carries the usual value/flags check against expected.
    DecRnd(Decimal128, Decimal128, bool),
    Bool(bool, bool),
    Cmp(DecimalComparison, bool),
    Int(i64, bool),
    // An UNSIGNED convert-to-integer result: expected values reach 2^64-1 and
    // Intel's 2^63 invalid sentinel, so the payload is a raw u64 (compared
    // against an expected parsed as u64), value don't-care when `i` is signaled.
    Uint(u64, bool),
    Skip(String),
    // A hard failure with a ready-made message (e.g. a wrapper predicate method
    // disagreeing with the three-way reduction it must equal).
    Fail(String),
    // An unconditional pass the arm already adjudicated (e.g. parse correctly
    // rejected a malformed string -- there is no value/flag column to compare,
    // and the generic bool comparator maps a `FAIL` result to a skip).
    Pass,
}

/// The operand parse context: only dectest follows GDAS convertFromDecimalCharacter
/// (round + flag on parse). Intel/fptest decode context-free.
fn pctx<'a>(case: &Case, ctx: &'a DecimalContext) -> Option<&'a DecimalContext> {
    if case.source == Source::Dectest {
        Some(ctx)
    } else {
        None
    }
}

fn op_at(case: &Case, i: usize) -> &str {
    case.operands.get(i).map(|s| s.as_str()).unwrap_or("")
}

/// Parse a 16-hex decimal64 word (optionally bracketed) to its raw bits, for the
/// op-specific from_bid64/from_dpd64 operand.
fn decode64_hex(s: &str) -> u64 {
    let t = s.trim_start_matches('[').trim_end_matches(']');
    u64::from_str_radix(t, 16).unwrap_or(0)
}

fn plan(case: &Case, ctx: &DecimalContext, rnd: Rounding) -> Plan {
    let pc = pctx(case, ctx);
    let op = case.operation.as_str();

    // Quiet / signaling boolean compare predicates → derive from the three-way.
    if is_quiet_predicate(op) {
        return pred_cmp(case, ctx, pc, false);
    }
    if is_signaling_predicate(op) {
        return pred_cmp(case, ctx, pc, true);
    }

    match op {
        // Binary arithmetic (flag-tracked) — modifier-as-receiver: the context
        // is the receiver, operands are parameters (WrapperLayer.md §11).
        "add" => bin(case, pc, true, |x, y| ctx.add(x, y)),
        "subtract" => bin(case, pc, true, |x, y| ctx.subtract(x, y)),
        "multiply" => bin(case, pc, true, |x, y| ctx.multiply(x, y)),
        "divide" => bin(case, pc, true, |x, y| ctx.divide(x, y)),

        // Ternary fma: corpus fma(a,b,c) = a*b + c. Cross-checked through the
        // `_rnd` surface (`rnd.fma`) as well as `_ctx`.
        "fma" => {
            let (Some(a), Some(b), Some(c)) = (
                decode(op_at(case, 0), pc),
                decode(op_at(case, 1), pc),
                decode(op_at(case, 2), pc),
            ) else {
                return Plan::Skip("operand-form".into());
            };
            Plan::DecRnd(ctx.fma(a, b, c), rnd.fma(a, b, c), true)
        }
        // Cairo `*-` (a*b - c), test-only: composed from the public fma with -c,
        // except that a NaN c propagates unchanged (CairoVectorsWorkOrder.md
        // C-4, D-1 (a)). Cross-checked through `_rnd` as the fma arm is.
        "fms" => {
            let (Some(a), Some(b), Some(c)) = (
                decode(op_at(case, 0), pc),
                decode(op_at(case, 1), pc),
                decode(op_at(case, 2), pc),
            ) else {
                return Plan::Skip("operand-form".into());
            };
            let nc = if c.is_nan() { c } else { -c };
            Plan::DecRnd(ctx.fma(a, b, nc), rnd.fma(a, b, nc), true)
        }

        // Unary math (flag-tracked `_ctx`, cross-checked against `_rnd`).
        "sqrt" => un_rnd(case, pc, |x| ctx.sqrt(x), |x| rnd.sqrt(x)),
        "exp" => un_rnd(case, pc, |x| ctx.exp(x), |x| rnd.exp(x)),
        "exp10" => un_rnd(case, pc, |x| ctx.exp10(x), |x| rnd.exp10(x)),
        "log" => un_rnd(case, pc, |x| ctx.log(x), |x| rnd.log(x)),
        "log10" => un_rnd(case, pc, |x| ctx.log10(x), |x| rnd.log10(x)),
        "logp1" => un_rnd(case, pc, |x| ctx.logp1(x), |x| rnd.logp1(x)),
        "log2p1" => un_rnd(case, pc, |x| ctx.log2p1(x), |x| rnd.log2p1(x)),
        "log10p1" => un_rnd(case, pc, |x| ctx.log10p1(x), |x| rnd.log10p1(x)),
        "expm1" => un_rnd(case, pc, |x| ctx.expm1(x), |x| rnd.expm1(x)),
        "exp10m1" => un_rnd(case, pc, |x| ctx.exp10m1(x), |x| rnd.exp10m1(x)),
        "exp2" => un_rnd(case, pc, |x| ctx.exp2(x), |x| rnd.exp2(x)),
        "exp2m1" => un_rnd(case, pc, |x| ctx.exp2m1(x), |x| rnd.exp2m1(x)),
        "log2" => un_rnd(case, pc, |x| ctx.log2(x), |x| rnd.log2(x)),
        "rSqrt" => un_rnd(case, pc, |x| ctx.rSqrt(x), |x| rnd.rSqrt(x)),

        // Native-only power/root/compound corpus — cross-checked `_ctx` vs `_rnd`.
        "pow" => {
            let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc))
            else {
                return Plan::Skip("operand-form".into());
            };
            Plan::DecRnd(ctx.pow(x, y), rnd.pow(x, y), true)
        }
        "powr" => {
            let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc))
            else {
                return Plan::Skip("operand-form".into());
            };
            Plan::DecRnd(ctx.powr(x, y), rnd.powr(x, y), true)
        }
        "hypot" => {
            let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc))
            else {
                return Plan::Skip("operand-form".into());
            };
            Plan::DecRnd(ctx.hypot(x, y), rnd.hypot(x, y), true)
        }
        "pown" => {
            let (Some(x), Ok(n)) = (
                decode(op_at(case, 0), pc),
                strip_quotes(op_at(case, 1)).parse::<i64>(),
            ) else {
                return Plan::Skip("operand-form".into());
            };
            Plan::DecRnd(ctx.pown(x, n), rnd.pown(x, n), true)
        }
        "rootn" => {
            let (Some(x), Ok(n)) = (
                decode(op_at(case, 0), pc),
                strip_quotes(op_at(case, 1)).parse::<i64>(),
            ) else {
                return Plan::Skip("operand-form".into());
            };
            Plan::DecRnd(ctx.rootn(x, n), rnd.rootn(x, n), true)
        }
        "compound" => {
            let (Some(x), Ok(n)) = (
                decode(op_at(case, 0), pc),
                strip_quotes(op_at(case, 1)).parse::<i64>(),
            ) else {
                return Plan::Skip("operand-form".into());
            };
            Plan::DecRnd(ctx.compound(x, n), rnd.compound(x, n), true)
        }

        // square — unary `x*x` (flag-tracked `_ctx`, cross-checked vs `_rnd`).
        "square" => un_rnd(case, pc, |x| ctx.squared(x), |x| rnd.squared(x)),

        // Round to integral (flag-tracked on the context, then the quiet directed
        // forms on the Rounding direction).
        "tointegralx" => un(case, pc, true, DecimalStyle::Automatic, |x| {
            ctx.round_to_integral(x)
        }),
        "round_integral_nearest_even" => un(case, pc, false, DecimalStyle::Automatic, |x| {
            Rounding::TiesToEven.round_to_integral(x)
        }),
        "round_integral_nearest_away" => un(case, pc, false, DecimalStyle::Automatic, |x| {
            Rounding::TiesToAway.round_to_integral(x)
        }),
        "round_integral_zero" => un(case, pc, false, DecimalStyle::Automatic, |x| {
            Rounding::TowardZero.round_to_integral(x)
        }),
        "round_integral_positive" => un(case, pc, false, DecimalStyle::Automatic, |x| {
            Rounding::TowardPositive.round_to_integral(x)
        }),
        "round_integral_negative" => un(case, pc, false, DecimalStyle::Automatic, |x| {
            Rounding::TowardNegative.round_to_integral(x)
        }),

        // Remainder / integer division.
        "remaindernear" => bin(case, pc, true, |x, y| ctx.remainder_near(x, y)),
        "remainder" => bin(case, pc, true, |x, y| ctx.remainder_trunc(x, y)),
        "divideint" => bin(case, pc, true, |x, y| ctx.integer_divided_by(x, y)),

        // min/max NaN-propagating forms (flag-tracked; signal on sNaN).
        "maximum" => bin(case, pc, true, |x, y| ctx.maximum(x, y)),
        "minimum" => bin(case, pc, true, |x, y| ctx.minimum(x, y)),
        "maximummag" => bin(case, pc, true, |x, y| ctx.maximum_magnitude(x, y)),
        "minimummag" => bin(case, pc, true, |x, y| ctx.minimum_magnitude(x, y)),

        // min/max *Number forms.
        "max" => bin(case, pc, true, |x, y| ctx.maximum_number(x, y)),
        "min" => bin(case, pc, true, |x, y| ctx.minimum_number(x, y)),
        "maxmag" => bin(case, pc, true, |x, y| ctx.maximum_magnitude_number(x, y)),
        "minmag" => bin(case, pc, true, |x, y| ctx.minimum_magnitude_number(x, y)),

        // strip (quiet) / logB (flag-tracked).
        "reduce" => un(case, pc, false, DecimalStyle::Automatic, |x| {
            x.stripping_trailing_zeros()
        }),
        "logb" => un(case, pc, true, DecimalStyle::Automatic, |x| ctx.log_b(x)),

        // Bit-level magnitude/negate/copy/apply/next (no flags).
        "abs" | "copyabs" => un(case, pc, false, DecimalStyle::Automatic, |x| x.abs()),
        "minus" | "copynegate" => un(case, pc, false, DecimalStyle::Automatic, |x| -x),
        "copy" | "apply" => un(case, pc, false, DecimalStyle::Automatic, |x| x),
        "nextplus" => un(case, pc, false, DecimalStyle::Automatic, |x| x.next_up()),
        "nextminus" => un(case, pc, false, DecimalStyle::Automatic, |x| x.next_down()),
        "copysign" => {
            let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc))
            else {
                return Plan::Skip("operand-form".into());
            };
            // copysign(x, y): magnitude of x, sign of y.
            Plan::Dec(
                Decimal128::from_sign_magnitude(y, x),
                DecimalStyle::Automatic,
                false,
            )
        }

        // Quantum.
        "quantize" => bin(case, pc, true, |x, y| ctx.quantized_to(x, y)),
        "samequantum" => {
            let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc))
            else {
                return Plan::Skip("operand-form".into());
            };
            Plan::Bool(x.has_same_quantum(y), false)
        }
        "scaleb" => {
            let (Some(x), Ok(n)) = (
                decode(op_at(case, 0), pc),
                strip_quotes(op_at(case, 1)).parse::<i64>(),
            ) else {
                return Plan::Skip("operand-form".into());
            };
            Plan::Dec(ctx.scale_b(x, n), DecimalStyle::Automatic, true)
        }

        // → Int: classification code, quantum exponent, int64 conversions.
        "ieeeclass" => {
            let Some(x) = decode(op_at(case, 0), pc) else {
                return Plan::Skip("operand-form".into());
            };
            if matches!(case.source, Source::Dectest) {
                // dectest spells the class as a name ("+Normal", "sNaN", ...).
                let got = dectest_class_name(x.classify() as i64);
                return if got == case.result {
                    Plan::Pass
                } else {
                    Plan::Fail(format!("class: got {got} want {}", case.result))
                };
            }
            Plan::Int(x.classify() as i64, false)
        }
        "quantexp" => {
            let Some(x) = decode(op_at(case, 0), pc) else {
                return Plan::Skip("operand-form".into());
            };
            Plan::Int(ctx.quantum_exponent(x), true)
        }
        // Convert to Int64 — 5 directions × {quiet, signal-inexact}. Each op fixes
        // the direction; with flags wanted, that is a context whose `rounding()`
        // is that direction (modifier-as-receiver — no rounding parameter,
        // §11.2.3). `evaluate` pre-set the context's rounding for these ops.
        "to_int64_rnint" | "to_int64_rninta" | "to_int64_ceil" | "to_int64_floor"
        | "to_int64_int" => int_op(case, pc, |x| ctx.to_int64(x)),
        "to_int64_xrnint" | "to_int64_xrninta" | "to_int64_xceil" | "to_int64_xfloor"
        | "to_int64_xint" => int_op(case, pc, |x| ctx.to_int64_signaling_inexact(x)),

        // Convert to UInt64 — same 5 directions × {quiet, signal-inexact}, driving
        // the public `ctx.to_uint64[_signaling_inexact]`. The op's fixed direction
        // was pre-set on the context's rounding by `evaluate`.
        "to_uint64_rnint" | "to_uint64_rninta" | "to_uint64_ceil" | "to_uint64_floor"
        | "to_uint64_int" => uint_op(case, pc, |x| ctx.to_uint64(x)),
        "to_uint64_xrnint" | "to_uint64_xrninta" | "to_uint64_xceil" | "to_uint64_xfloor"
        | "to_uint64_xint" => uint_op(case, pc, |x| ctx.to_uint64_signaling_inexact(x)),

        // Unary class predicates (no flags).
        "isfinite" => pred(case, pc, |x| x.is_finite()),
        "isinf" => pred(case, pc, |x| x.is_infinite()),
        "isnan" => pred(case, pc, |x| x.is_nan()),
        "isqnan" => pred(case, pc, |x| x.is_nan() && !x.is_signaling_nan()),
        "issignaling" => pred(case, pc, |x| x.is_signaling_nan()),
        "isnormal" => pred(case, pc, |x| x.is_normal()),
        "issubnormal" => pred(case, pc, |x| x.is_subnormal()),
        "iszero" => pred(case, pc, |x| x.is_zero()),
        "issigned" => pred(case, pc, |x| x.is_sign_negative()),

        // Range predicates (quiet Bool) — public `fits_i64` / `fits_u64`.
        "fitsint64" => pred(case, pc, |x| x.fits_i64()),
        "fitsuint64" => pred(case, pc, |x| x.fits_u64()),

        // Decimal64 -> decimal128 widening decode via the public constructors.
        // Operand 0 is a 16-hex decimal64 word (op-specific parse), not a generic
        // bid128/dpd128 form. Quiet exact decode: no flags to check.
        "from_bid64" => Plan::Dec(
            Decimal128::from_bid64(decode64_hex(op_at(case, 0))),
            DecimalStyle::Automatic,
            false,
        ),
        "from_dpd64" => Plan::Dec(
            Decimal128::from_dpd64(decode64_hex(op_at(case, 0))),
            DecimalStyle::Automatic,
            false,
        ),

        // Strict parse (decimal character sequence -> Decimal128) through the
        // public failable `Decimal128::parse`. Native-only; the operand is the
        // RAW string (NOT the generic decode), and a `FAIL` result asserts the
        // parser returns None (an unconditional Pass -- the generic bool
        // comparator would otherwise skip a `FAIL` result column).
        "parse" => {
            let parsed = Decimal128::parse(op_at(case, 0));
            if case.result == "FAIL" {
                match parsed {
                    None => Plan::Pass,
                    Some(_) => Plan::Fail(format!(
                        "parse: '{}' should have failed to parse",
                        op_at(case, 0)
                    )),
                }
            } else {
                match parsed {
                    Some(v) => Plan::Dec(v, DecimalStyle::Automatic, false),
                    None => Plan::Fail(format!(
                        "parse: '{}' unexpectedly failed to parse",
                        op_at(case, 0)
                    )),
                }
            }
        }

        // Total order (no flags).
        "totalorder" => {
            let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc))
            else {
                return Plan::Skip("operand-form".into());
            };
            Plan::Bool(x.is_totally_ordered_below_or_equal_to(y), false)
        }
        "totalordermag" => {
            let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc))
            else {
                return Plan::Skip("operand-form".into());
            };
            Plan::Bool(
                x.is_totally_ordered_by_magnitude_below_or_equal_to(y),
                false,
            )
        }

        // Three-way comparisons.
        "compare" => cmp(case, pc, true, |x, y| ctx.compare_partial(x, y)),
        "comparesig" => cmp(case, pc, true, |x, y| ctx.compare_partial_signaling(x, y)),
        "comparetotal" => cmp(case, pc, false, |x, y| x.total_cmp(y)),
        "comparetotmag" => cmp(case, pc, false, |x, y| x.total_magnitude_ordering(y)),

        // Formatting (parse already rounded + flagged an over-precision literal).
        "tosci" => un(case, pc, true, DecimalStyle::Automatic, |x| x),
        "toeng" => un(case, pc, true, DecimalStyle::Engineering, |x| x),
        "toexp" => un(case, pc, true, DecimalStyle::Exponential, |x| x),
        "toraw" => un(case, pc, true, DecimalStyle::CoefficientExponent, |x| x),
        "tointellibbid" => un(case, pc, true, DecimalStyle::IntelLibbid, |x| x),

        // Intel-only conversions (RosettaCoveragePartitionWorkOrder.md Phase 1).
        // Integer operands are raw decimal strings, not the generic decode.
        "from_int64" => match op_at(case, 0).parse::<i64>() {
            Ok(n) => Plan::Dec(Decimal128::from(n), DecimalStyle::Automatic, false),
            Err(_) => Plan::Skip("operand-form".into()),
        },
        "from_uint64" => match op_at(case, 0).parse::<u64>() {
            Ok(n) => Plan::Dec(Decimal128::from(n), DecimalStyle::Automatic, false),
            Err(_) => Plan::Skip("operand-form".into()),
        },
        // Rounding parse: the context's direction, flags into the context.
        "parse_ctx" => Plan::Dec(
            ctx.parse_or_nan(op_at(case, 0)),
            DecimalStyle::Automatic,
            true,
        ),
        // Quiet round-to-integral in the case's direction. The public quiet form
        // lives on Rounding and is flag-free, so only the value is checked.
        "round_integral_mode" => un(case, pc, false, DecimalStyle::Automatic, |x| {
            rnd.round_to_integral(x)
        }),
        // Convert to Int64, signaling inexact, in the case's direction (the
        // context already carries it).
        "to_int64_xmode" => int_op(case, pc, |x| ctx.to_int64_signaling_inexact(x)),

        _ => Plan::Skip(format!("op:{}", case.operation)),
    }
}

// MARK: - Dispatch helpers

fn un(
    case: &Case,
    pc: Option<&DecimalContext>,
    check_flags: bool,
    style: DecimalStyle,
    body: impl Fn(Decimal128) -> Decimal128,
) -> Plan {
    let Some(x) = decode(op_at(case, 0), pc) else {
        return Plan::Skip("operand-form".into());
    };
    Plan::Dec(body(x), style, check_flags)
}

/// A unary op evaluated through both wrapper surfaces: `_ctx` (flag-tracking) and
/// `_rnd` (flag-free, direction on `Rounding`). The two results must be
/// bit-identical; the `_ctx` result carries the value/flags check.
fn un_rnd(
    case: &Case,
    pc: Option<&DecimalContext>,
    ctx_body: impl Fn(Decimal128) -> Decimal128,
    rnd_body: impl Fn(Decimal128) -> Decimal128,
) -> Plan {
    let Some(x) = decode(op_at(case, 0), pc) else {
        return Plan::Skip("operand-form".into());
    };
    Plan::DecRnd(ctx_body(x), rnd_body(x), true)
}

fn bin(
    case: &Case,
    pc: Option<&DecimalContext>,
    check_flags: bool,
    body: impl Fn(Decimal128, Decimal128) -> Decimal128,
) -> Plan {
    let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc)) else {
        return Plan::Skip("operand-form".into());
    };
    Plan::Dec(body(x, y), DecimalStyle::Automatic, check_flags)
}

fn pred(case: &Case, pc: Option<&DecimalContext>, body: impl Fn(Decimal128) -> bool) -> Plan {
    let Some(x) = decode(op_at(case, 0), pc) else {
        return Plan::Skip("operand-form".into());
    };
    Plan::Bool(body(x), false)
}

fn cmp(
    case: &Case,
    pc: Option<&DecimalContext>,
    check_flags: bool,
    body: impl Fn(Decimal128, Decimal128) -> DecimalComparison,
) -> Plan {
    let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc)) else {
        return Plan::Skip("operand-form".into());
    };
    Plan::Cmp(body(x, y), check_flags)
}

fn int_op(case: &Case, pc: Option<&DecimalContext>, body: impl Fn(Decimal128) -> i64) -> Plan {
    let Some(x) = decode(op_at(case, 0), pc) else {
        return Plan::Skip("operand-form".into());
    };
    Plan::Int(body(x), true)
}

fn uint_op(case: &Case, pc: Option<&DecimalContext>, body: impl Fn(Decimal128) -> u64) -> Plan {
    let Some(x) = decode(op_at(case, 0), pc) else {
        return Plan::Skip("operand-form".into());
    };
    Plan::Uint(body(x), true)
}

/// Evaluate an IEEE compare predicate, both ways, and require they agree: (1)
/// *derive* it from the three-way `compare_partial`/`compare_partial_signaling` result — the public
/// reduction the family is defined by, and also the flag source (quiet predicates
/// signal on sNaN, signaling on any NaN, accumulated into `ctx`); and (2) *validate*
/// the actual public wrapper predicate method (`x.is_not_greater(y)`,
/// `ctx.is_greater_signaling(x, y)`, …). The method must equal the derivation, and
/// both are then checked against the corpus (value + flags).
fn pred_cmp(
    case: &Case,
    ctx: &DecimalContext,
    pc: Option<&DecimalContext>,
    signaling: bool,
) -> Plan {
    let (Some(x), Some(y)) = (decode(op_at(case, 0), pc), decode(op_at(case, 1), pc)) else {
        return Plan::Skip("operand-form".into());
    };
    let op = case.operation.as_str();
    // The three-way call must still run so `ctx` accumulates flags.
    let c = if signaling {
        ctx.compare_partial_signaling(x, y)
    } else {
        ctx.compare_partial(x, y)
    };
    let derived = predicate_bool(c, op);
    let actual = if signaling {
        signaling_predicate(op, ctx, x, y)
    } else {
        quiet_predicate(op, x, y)
    };
    if actual != derived {
        return Plan::Fail(format!(
            "[{}] {}: wrapper method = {actual} but three-way reduction = {derived}: {}",
            source_tag(case.source),
            op,
            case.text,
        ));
    }
    Plan::Bool(actual, true)
}

/// The actual quiet wrapper predicate methods on the value type (flag-free).
fn quiet_predicate(op: &str, x: Decimal128, y: Decimal128) -> bool {
    match op {
        "isequal" => x.is_equal(y),
        "isnotequal" => x.is_not_equal(y),
        "isless" => x.is_less(y),
        "islessequal" => x.is_less_than_or_equal_to(y),
        "isgreater" => x.is_greater(y),
        "isgreaterequal" => x.is_greater_than_or_equal_to(y),
        "isunordered" => x.is_unordered(y),
        "isnotgreater" => x.is_not_greater(y),
        "isnotless" => x.is_not_less(y),
        "isordered" => x.is_ordered(y),
        "isgreaterunordered" => x.is_greater_unordered(y),
        "islessunordered" => x.is_less_unordered(y),
        _ => false,
    }
}

/// The actual signaling wrapper predicate methods on the context receiver (they
/// raise `invalidOperation` into `ctx` on any NaN operand).
fn signaling_predicate(op: &str, ctx: &DecimalContext, x: Decimal128, y: Decimal128) -> bool {
    match op {
        "sig_less" => ctx.is_less_signaling(x, y),
        "sig_less_equal" => ctx.is_less_than_or_equal_to_signaling(x, y),
        "sig_greater" => ctx.is_greater_signaling(x, y),
        "sig_greater_equal" => ctx.is_greater_than_or_equal_to_signaling(x, y),
        "sig_not_greater" => ctx.is_not_greater_signaling(x, y),
        "sig_not_less" => ctx.is_not_less_signaling(x, y),
        "sig_greater_unordered" => ctx.is_greater_unordered_signaling(x, y),
        "sig_less_unordered" => ctx.is_less_unordered_signaling(x, y),
        _ => false,
    }
}

fn predicate_bool(c: DecimalComparison, op: &str) -> bool {
    use DecimalComparison::{Ascending, Descending, Equal, Unordered};
    match op {
        "isequal" => c == Equal,
        "isnotequal" => c != Equal,
        "isless" | "sig_less" => c == Ascending,
        "islessequal" | "sig_less_equal" => c == Ascending || c == Equal,
        "isgreater" | "sig_greater" => c == Descending,
        "isgreaterequal" | "sig_greater_equal" => c == Descending || c == Equal,
        "isnotgreater" | "sig_not_greater" => c != Descending,
        "isnotless" | "sig_not_less" => c != Ascending,
        "isordered" => c != Unordered,
        "isunordered" => c == Unordered,
        "islessunordered" | "sig_less_unordered" => c == Ascending || c == Unordered,
        "isgreaterunordered" | "sig_greater_unordered" => c == Descending || c == Unordered,
        _ => false,
    }
}

/// The fixed rounding direction encoded in a direction-fixed convertToInteger op
/// name (§11.2.3), signed or unsigned, or `None` for any other op.
fn convert_to_integer_direction(op: &str) -> Option<Rounding> {
    match op {
        "to_int64_rnint" | "to_int64_xrnint" | "to_uint64_rnint" | "to_uint64_xrnint" => {
            Some(Rounding::TiesToEven)
        }
        "to_int64_rninta" | "to_int64_xrninta" | "to_uint64_rninta" | "to_uint64_xrninta" => {
            Some(Rounding::TiesToAway)
        }
        "to_int64_ceil" | "to_int64_xceil" | "to_uint64_ceil" | "to_uint64_xceil" => {
            Some(Rounding::TowardPositive)
        }
        "to_int64_floor" | "to_int64_xfloor" | "to_uint64_floor" | "to_uint64_xfloor" => {
            Some(Rounding::TowardNegative)
        }
        "to_int64_int" | "to_int64_xint" | "to_uint64_int" | "to_uint64_xint" => {
            Some(Rounding::TowardZero)
        }
        _ => None,
    }
}

fn is_quiet_predicate(op: &str) -> bool {
    matches!(
        op,
        "isequal"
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
    )
}

fn is_signaling_predicate(op: &str) -> bool {
    matches!(
        op,
        "sig_greater"
            | "sig_greater_equal"
            | "sig_greater_unordered"
            | "sig_less"
            | "sig_less_equal"
            | "sig_less_unordered"
            | "sig_not_greater"
            | "sig_not_less"
    )
}

// MARK: - Operand decode (public construction only)

fn decode(s: &str, pctx: Option<&DecimalContext>) -> Option<Decimal128> {
    if s == "Q" {
        return Some(Decimal128::NAN);
    }
    if s == "S" {
        return Some(Decimal128::SIGNALING_NAN);
    }
    if let Some(rest) = s.strip_prefix('#') {
        return hex_to_u128(rest).map(Decimal128::from_dpd128);
    }
    if s.starts_with('[') {
        return bid_hex_to_u128(s).map(Decimal128::from_bid128);
    }
    let t = strip_quotes(s);
    match pctx {
        Some(ctx) => Some(ctx.parse_or_nan(t)),
        None => Some(Decimal128::parse_or_nan(t)),
    }
}

fn hex_to_u128(hex: &str) -> Option<u128> {
    u128::from_str_radix(hex, 16).ok()
}

/// Intel bracketed BID: `[hi,lo]` (two 16-hex words) or `[hex32]`.
fn bid_hex_to_u128(s: &str) -> Option<u128> {
    let inner = s.strip_prefix('[')?.strip_suffix(']')?;
    if let Some((hi, lo)) = inner.split_once(',') {
        let hi = u128::from_str_radix(hi, 16).ok()?;
        let lo = u128::from_str_radix(lo, 16).ok()?;
        Some((hi << 64) | lo)
    } else {
        u128::from_str_radix(inner, 16).ok()
    }
}

fn strip_quotes(s: &str) -> &str {
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

// MARK: - Comparison

/// Verify the `_rnd` wrapper matches the `_ctx` wrapper bit-for-bit (they forward
/// to the same core `_rnd_ctxnull` body, so the flag-free result must equal the
/// flag-tracking one), then run the usual value/flags check on the `_ctx` result.
/// This is how the flag-free math surface is validated across every port from the
/// shared corpus — no new vectors required.
fn compare_dec_rnd(
    case: &Case,
    ctx_result: Decimal128,
    rnd_result: Decimal128,
    ctx: &DecimalContext,
    check_flags: bool,
    out: &mut Outcome,
) {
    if ctx_result.to_bid128() != rnd_result.to_bid128() {
        let got = format!(
            "{} (wrapper _rnd/_ctx diverge)",
            rnd_result.string(DecimalStyle::Automatic)
        );
        finish(case, false, false, ctx, &got, out);
        return;
    }
    compare_dec(
        case,
        ctx_result,
        DecimalStyle::Automatic,
        ctx,
        check_flags,
        out,
    );
}

fn compare_dec(
    case: &Case,
    actual: Decimal128,
    style: DecimalStyle,
    ctx: &DecimalContext,
    check_flags: bool,
    out: &mut Outcome,
) {
    if case.source == Source::Fptest {
        compare_fptest(case, actual, ctx, check_flags, out);
        return;
    }
    if case.source == Source::Cairo {
        compare_cairo(case, actual, ctx, out);
        return;
    }

    let expected = strip_quotes(&case.result);
    let text = rendered(actual, style);
    let value_ok = if expected.starts_with('#') || expected.starts_with('[') {
        // Hex result (dectest DPD / Intel BID): compare by canonical *value* via
        // the canonical BID pattern (a UBD library canonicalizes DPD on decode).
        let Some(mut want) = decode(expected, None) else {
            out.skip("result-form");
            return;
        };
        if case.source == Source::Intel {
            // Intel's first-NaN-wins payload and min/max Number cohort picks →
            // the library's, exactly as the core runner rewrites them.
            let Some(operands) = intel_operands(case) else {
                out.skip("operand-form");
                return;
            };
            want = Decimal128::from_bid128(dispatch::intel_public_expected(
                &case.operation,
                &operands,
                want.to_bid128(),
            ));
        }
        actual.to_bid128() == want.to_bid128()
    } else if expected == "Q" {
        actual.is_nan() && !actual.is_signaling_nan()
    } else if expected == "S" {
        actual.is_signaling_nan()
    } else if text == expected {
        true
    } else if is_format_op(&case.operation) {
        false // for a format op the rendered text IS the thing under test
    } else if let Some(parsed) = Decimal128::parse(expected) {
        // Cohort fallback (value-exact, spelling-agnostic): some vectors echo the
        // operand spelling (`-Inf`, `088`) rather than canonical toString.
        parsed.string(DecimalStyle::CoefficientExponent)
            == actual.string(DecimalStyle::CoefficientExponent)
    } else {
        false
    };

    let value_ok = value_ok && !text.starts_with("INTO-MISMATCH:");
    finish(case, value_ok, check_flags, ctx, &text, out);
}

/// `x.string(style)`, cross-checked against `format_into` and, for the automatic
/// style, `Display` (FormatIntoWorkOrder.md §2.3 item 2). `format_into` runs into a
/// 64-byte buffer (in-place render), an exact-fit buffer (scratch-and-copy) and a
/// one-byte-short buffer (must report `None`). Any disagreement comes back prefixed
/// `INTO-MISMATCH:`, which fails the case.
fn rendered(x: Decimal128, style: DecimalStyle) -> String {
    let text = x.string(style);
    let want = text.as_bytes();
    let mut wide = [0u8; 64];
    let wide_ok =
        x.format_into(style, &mut wide) == Some(want.len()) && &wide[..want.len()] == want;
    let mut exact = [0u8; 64];
    let exact_ok = x.format_into(style, &mut exact[..want.len()]) == Some(want.len())
        && &exact[..want.len()] == want;
    let short_ok = want.is_empty() || x.format_into(style, &mut exact[..want.len() - 1]).is_none();
    let display_ok = style != DecimalStyle::Automatic || x.to_string() == text;
    if wide_ok && exact_ok && short_ok && display_ok {
        text
    } else {
        format!("INTO-MISMATCH:{text}")
    }
}

/// Cairo results are cohort-exact: compare the BID128 pattern against the core
/// runner's decode of the expected, and every flag including `u`
/// (CairoVectorsWorkOrder.md C-6, D-2 (a)). A trap column or `#` result is a
/// failure (C-3), as in the core runner.
fn compare_cairo(case: &Case, actual: Decimal128, ctx: &DecimalContext, out: &mut Outcome) {
    let quirk = dispatch::cairo_quirk(case);
    let value_ok =
        quirk.is_none() && actual.to_bid128() == dispatch::cairo_expected_bid128(&case.result);
    let mut repr = actual.string(DecimalStyle::CoefficientExponent);
    if let Some(q) = quirk {
        repr.push_str(&format!(" [{q}]"));
    }
    finish(case, value_ok, true, ctx, &repr, out);
}

fn compare_fptest(
    case: &Case,
    actual: Decimal128,
    ctx: &DecimalContext,
    check_flags: bool,
    out: &mut Outcome,
) {
    let exp = strip_quotes(&case.result);
    let value_ok = if exp == "#" {
        true // `#` = any value; flags still checked
    } else if exp.starts_with('Q') {
        actual.is_nan() && !actual.is_signaling_nan()
    } else if exp.starts_with('S') {
        actual.is_signaling_nan()
    } else if exp == "+inf" {
        actual.is_infinite() && actual.is_sign_positive()
    } else if exp == "-inf" {
        actual.is_infinite() && actual.is_sign_negative()
    } else {
        fptest_to_coef_exp(exp) == actual.string(DecimalStyle::CoefficientExponent)
    };
    // Trap-enabled overflow/underflow line: the expected value is the 1985 trap
    // handler's (exponent offset by ±9216). Un-wrap it with the core runner's
    // un-wrap, assert the value, and skip the flag check (trapped flags follow
    // 1985 conventions) — exactly as the core runner does.
    if !value_ok && exp != "#" && !case.traps.is_empty() {
        if let Some(want) = Decimal128::parse(&fptest_to_coef_exp(exp)) {
            let overflowed = ctx.raised_flags().contains(DecimalFlags::OVERFLOW);
            if let Some(unwrapped) =
                dispatch::trap_unwrap_public(case, actual.to_bid128(), want.to_bid128(), overflowed)
            {
                let repr = actual.string(DecimalStyle::CoefficientExponent);
                finish(
                    case,
                    unwrapped == actual.to_bid128(),
                    false,
                    ctx,
                    &repr,
                    out,
                );
                return;
            }
        }
    }
    finish(
        case,
        value_ok,
        check_flags,
        ctx,
        &actual.string(DecimalStyle::CoefficientExponent),
        out,
    );
}

/// fptest finite result `+coeff e exp` → our `.coefficientExponent` spelling.
fn fptest_to_coef_exp(s: &str) -> String {
    let mut t = s.to_uppercase();
    if let Some(rest) = t.strip_prefix('+') {
        t = rest.to_string();
    }
    if let Some(e_idx) = t.find('E') {
        let after = e_idx + 1;
        if after < t.len() {
            let next = t.as_bytes()[after];
            if next != b'-' && next != b'+' {
                t.insert(after, '+');
            }
        }
    }
    t
}

fn compare_cmp(
    case: &Case,
    actual: DecimalComparison,
    ctx: &DecimalContext,
    check_flags: bool,
    out: &mut Outcome,
) {
    let exp = strip_quotes(&case.result);
    let want = if exp == "-1" {
        DecimalComparison::Ascending
    } else if exp == "0" {
        DecimalComparison::Equal
    } else if exp == "1" {
        DecimalComparison::Descending
    } else if exp.to_uppercase().contains("NAN") || exp.starts_with('Q') {
        DecimalComparison::Unordered
    } else if let Some(rest) = exp.strip_prefix('#') {
        // dqCanonical spells the result as a DPD bit pattern (-1, 0, 1, or a NaN):
        // decode and classify by NaN / zero / sign, as the core does.
        let Some(p) = hex_to_u128(rest) else {
            out.skip(format!("cmp-result:{exp}"));
            return;
        };
        let d = Decimal128::from_dpd128(p);
        if d.is_nan() {
            DecimalComparison::Unordered
        } else if d.is_zero() {
            DecimalComparison::Equal
        } else if d.is_sign_negative() {
            DecimalComparison::Ascending
        } else {
            DecimalComparison::Descending
        }
    } else {
        out.skip(format!("cmp-result:{exp}"));
        return;
    };
    finish(
        case,
        actual == want,
        check_flags,
        ctx,
        &format!("{actual:?}"),
        out,
    );
}

fn compare_int(
    case: &Case,
    actual: i64,
    ctx: &DecimalContext,
    check_flags: bool,
    out: &mut Outcome,
) {
    let exp = strip_quotes(&case.result);
    let Ok(want) = exp.parse::<i64>() else {
        out.skip(format!("int-result:{exp}"));
        return;
    };
    // Invalid conversion returns an unspecified sentinel; only the flag matters.
    let value_ok = case.expected_flags.contains('i') || actual == want;
    finish(case, value_ok, check_flags, ctx, &actual.to_string(), out);
}

fn compare_uint(
    case: &Case,
    actual: u64,
    ctx: &DecimalContext,
    check_flags: bool,
    out: &mut Outcome,
) {
    let exp = strip_quotes(&case.result);
    // Expected reaches 2^64-1 and Intel's 2^63 invalid sentinel; parse as u64.
    // Our core returns 0 on invalid while Intel returns 2^63 (written signed,
    // -9223372036854775808, which isn't a u64); the sentinel is
    // implementation-defined, so once `i` is expected the value is don't-care.
    let invalid = case.expected_flags.contains('i');
    let want = exp.parse::<u64>().ok();
    if want.is_none() && !invalid {
        out.skip(format!("uint-result:{exp}"));
        return;
    }
    let value_ok = invalid || Some(actual) == want;
    finish(case, value_ok, check_flags, ctx, &actual.to_string(), out);
}

fn compare_bool(
    case: &Case,
    actual: bool,
    ctx: &DecimalContext,
    check_flags: bool,
    out: &mut Outcome,
) {
    let exp = strip_quotes(&case.result);
    let want = match exp {
        "1" => true,
        "0" => false,
        _ => {
            out.skip(format!("bool-result:{exp}"));
            return;
        }
    };
    finish(
        case,
        actual == want,
        check_flags,
        ctx,
        &actual.to_string(),
        out,
    );
}

fn finish(
    case: &Case,
    value_ok: bool,
    check_flags: bool,
    ctx: &DecimalContext,
    got_repr: &str,
    out: &mut Outcome,
) {
    let flags_ok = !check_flags || flags_match(case, ctx);
    if value_ok && flags_ok {
        out.passed += 1;
    } else {
        out.failed += 1;
        if out.failures.len() < FAILURE_CAP {
            out.failures.push(format!(
                "[{}] {}: {}\n  value got {got_repr} want {} ok={value_ok}\n  flags got '{}' want '{}' ok={flags_ok}",
                source_tag(case.source),
                case.operation,
                case.text,
                case.result,
                flag_letters(ctx.raised_flags()),
                case.expected_flags,
            ));
        }
    }
}

// MARK: - Flags

fn flags_match(case: &Case, ctx: &DecimalContext) -> bool {
    let mut expected = flags_from_letters(&case.expected_flags);
    let mut got = ctx.raised_flags();
    // fptest accommodates a tininess (underflow) divergence: strip `u` both
    // sides — but, as the core runner does, a `u` we raise that fptest doesn't
    // expect is a mismatch.
    if case.source == Source::Fptest {
        if got.contains(DecimalFlags::UNDERFLOW) && !expected.contains(DecimalFlags::UNDERFLOW) {
            return false;
        }
        expected = expected.subtracting(DecimalFlags::UNDERFLOW);
        got = got.subtracting(DecimalFlags::UNDERFLOW);
    }
    got == expected
}

fn flags_from_letters(letters: &str) -> DecimalFlags {
    let mut f = DecimalFlags::NONE;
    for ch in letters.chars() {
        let bit = match ch {
            'x' => DecimalFlags::INEXACT,
            'u' => DecimalFlags::UNDERFLOW,
            'o' => DecimalFlags::OVERFLOW,
            'z' => DecimalFlags::DIVISION_BY_ZERO,
            'i' => DecimalFlags::INVALID_OPERATION,
            _ => DecimalFlags::NONE,
        };
        f = f.union(bit);
    }
    f
}

fn flag_letters(f: DecimalFlags) -> String {
    let mut s = String::new();
    if f.contains(DecimalFlags::INEXACT) {
        s.push('x');
    }
    if f.contains(DecimalFlags::UNDERFLOW) {
        s.push('u');
    }
    if f.contains(DecimalFlags::OVERFLOW) {
        s.push('o');
    }
    if f.contains(DecimalFlags::DIVISION_BY_ZERO) {
        s.push('z');
    }
    if f.contains(DecimalFlags::INVALID_OPERATION) {
        s.push('i');
    }
    s
}

fn is_format_op(op: &str) -> bool {
    matches!(op, "tosci" | "toeng" | "toexp" | "toraw" | "tointellibbid")
}

/// The case's operands decoded as the dispatch decodes Intel operands
/// (context-free), as BID patterns for the Intel expectation-normalize.
fn intel_operands(case: &Case) -> Option<Vec<u128>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < case.operands.len() {
        out.push(decode(op_at(case, i), None)?.to_bid128());
        i += 1;
    }
    Some(out)
}

fn source_tag(source: Source) -> &'static str {
    match source {
        Source::Dectest => "dectest",
        Source::Fptest => "fptest",
        Source::Intel => "intel",
        Source::Native => "native",
        Source::Cairo => "cairo",
    }
}

/// dectest's class names, indexed by the IEEE class code.
fn dectest_class_name(code: i64) -> &'static str {
    match code {
        0 => "sNaN",
        1 => "NaN",
        2 => "-Infinity",
        3 => "-Normal",
        4 => "-Subnormal",
        5 => "-Zero",
        6 => "+Zero",
        7 => "+Subnormal",
        8 => "+Normal",
        _ => "+Infinity",
    }
}
