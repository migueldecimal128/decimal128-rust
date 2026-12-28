// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Rosetta — the shared run set (RosettaHarnessAlignmentWorkOrder.md R-1..R-3).
//
// What this harness runs from the dectest, fptest and Intel corpora is data in
// the resources submodule (resources/rosetta), read here, not tables in this
// port:
//
//   files.index      the corpus files
//   <source>.map     scope filters + operator include (-> canonical op) / exclude
//   <source>.skip    per-line skips, each with a reason tag
//   runner.exclude   operators one port's runner does not run
//   expected.tsv     exact cases / skipped per port x runner x source x file
//
// The only local table is CANONICAL below: canonical op name -> this harness's
// dispatch token (Rust dispatches on strings). An include value missing from it
// is a load error; `coverage::include_targets_have_arity` checks every token it
// names has a dispatch arm. A load error never panics here: the data falls back
// to empty, every count check fails, and `coverage::shared_data_loads` names it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use super::case::{Case, Source};

pub(super) const PORT: &str = "rust";

pub(super) const MAPPED_SOURCES: &[&str] = &["dectest", "fptest", "intel", "cairo"];

/// Canonical op name -> this harness's dispatch token.
pub(super) const CANONICAL: &[(&str, &str)] = &[
    ("d128_abs", "abs"),
    ("d128_add_ctx", "add"),
    ("d128_apply_ctx", "apply"),
    ("d128_compareSignaling_ctx", "comparesig"),
    ("d128_compareTotal", "comparetotal"),
    ("d128_compareTotalMag", "comparetotmag"),
    ("d128_compare_ctx", "compare"),
    ("d128_copy", "copy"),
    ("d128_copySign", "copysign"),
    ("d128_divideInteger_ctx", "divideint"),
    ("d128_divide_ctx", "divide"),
    ("d128_exp10_ctx", "exp10"),
    ("d128_exp2_ctx", "exp2"),
    ("d128_exp_ctx", "exp"),
    ("d128_expm1_ctx", "expm1"),
    ("d128_fma_ctx", "fma"),
    // Cairo `*-`, the fused a*b - c. Test-only: not a core or wrapper entry
    // point; the arms compose it from fma (CairoVectorsWorkOrder.md C-4, D-1).
    ("d128_fms_ctx", "fms"),
    ("d128_fromInt64", "from_int64"),
    ("d128_fromUInt64", "from_uint64"),
    ("d128_hypot_ctx", "hypot"),
    ("d128_ieeeClass", "ieeeclass"),
    ("d128_isEqual_ctx", "isequal"),
    ("d128_isFinite", "isfinite"),
    ("d128_isGreaterEqualSignaling_ctx", "sig_greater_equal"),
    ("d128_isGreaterEqual_ctx", "isgreaterequal"),
    ("d128_isGreaterSignaling_ctx", "sig_greater"),
    (
        "d128_isGreaterUnorderedSignaling_ctx",
        "sig_greater_unordered",
    ),
    ("d128_isGreaterUnordered_ctx", "isgreaterunordered"),
    ("d128_isGreater_ctx", "isgreater"),
    ("d128_isInf", "isinf"),
    ("d128_isLessEqualSignaling_ctx", "sig_less_equal"),
    ("d128_isLessEqual_ctx", "islessequal"),
    ("d128_isLessSignaling_ctx", "sig_less"),
    ("d128_isLessUnorderedSignaling_ctx", "sig_less_unordered"),
    ("d128_isLessUnordered_ctx", "islessunordered"),
    ("d128_isLess_ctx", "isless"),
    ("d128_isNaN", "isnan"),
    ("d128_isNormal", "isnormal"),
    ("d128_isNotEqual_ctx", "isnotequal"),
    ("d128_isNotGreaterSignaling_ctx", "sig_not_greater"),
    ("d128_isNotGreater_ctx", "isnotgreater"),
    ("d128_isNotLessSignaling_ctx", "sig_not_less"),
    ("d128_isNotLess_ctx", "isnotless"),
    ("d128_isOrdered_ctx", "isordered"),
    ("d128_isSignaling", "issignaling"),
    ("d128_isSigned", "issigned"),
    ("d128_isSubnormal", "issubnormal"),
    ("d128_isUnordered_ctx", "isunordered"),
    ("d128_isZero", "iszero"),
    ("d128_log_ctx", "log"),
    ("d128_logp1_ctx", "logp1"),
    ("d128_log10_ctx", "log10"),
    ("d128_log2_ctx", "log2"),
    ("d128_logB_ctxnull", "logb"),
    ("d128_maximumMagnitudeNumber_ctx", "maxmag"),
    ("d128_maximumNumber_ctx", "max"),
    ("d128_minimumMagnitudeNumber_ctx", "minmag"),
    ("d128_minimumNumber_ctx", "min"),
    ("d128_multiply_ctx", "multiply"),
    ("d128_negate", "minus"),
    ("d128_nextDown_ctxnull", "nextminus"),
    ("d128_nextUp_ctxnull", "nextplus"),
    ("d128_parse_ctx", "parse_ctx"),
    ("d128_pow_ctx", "pow"),
    ("d128_quantexp", "quantexp"),
    ("d128_quantize_ctx", "quantize"),
    ("d128_remainderNear_ctx", "remaindernear"),
    ("d128_remainderTrunc_ctx", "remainder"),
    ("d128_roundToIntegralSignalInexact", "tointegralx"),
    ("d128_roundToIntegral_ctx", "round_integral_mode"),
    (
        "d128_round_integral_nearest_away",
        "round_integral_nearest_away",
    ),
    (
        "d128_round_integral_nearest_even",
        "round_integral_nearest_even",
    ),
    ("d128_round_integral_negative", "round_integral_negative"),
    ("d128_round_integral_positive", "round_integral_positive"),
    ("d128_round_integral_zero", "round_integral_zero"),
    ("d128_sameQuantum", "samequantum"),
    ("d128_scaleB_ctxnull", "scaleb"),
    ("d128_sqrt_ctx", "sqrt"),
    ("d128_stripTrailingZeros", "reduce"),
    ("d128_subtract_ctx", "subtract"),
    ("d128_toEngString", "toeng"),
    ("d128_toInt64SignalInexact_ctx", "to_int64_xmode"),
    ("d128_toString", "tosci"),
    ("d128_to_int64_ceil", "to_int64_ceil"),
    ("d128_to_int64_floor", "to_int64_floor"),
    ("d128_to_int64_int", "to_int64_int"),
    ("d128_to_int64_rnint", "to_int64_rnint"),
    ("d128_to_int64_rninta", "to_int64_rninta"),
    ("d128_to_int64_xceil", "to_int64_xceil"),
    ("d128_to_int64_xfloor", "to_int64_xfloor"),
    ("d128_to_int64_xint", "to_int64_xint"),
    ("d128_to_int64_xrnint", "to_int64_xrnint"),
    ("d128_to_int64_xrninta", "to_int64_xrninta"),
    ("d128_to_uint64_ceil", "to_uint64_ceil"),
    ("d128_to_uint64_floor", "to_uint64_floor"),
    ("d128_to_uint64_int", "to_uint64_int"),
    ("d128_to_uint64_rnint", "to_uint64_rnint"),
    ("d128_to_uint64_rninta", "to_uint64_rninta"),
    ("d128_to_uint64_xceil", "to_uint64_xceil"),
    ("d128_to_uint64_xfloor", "to_uint64_xfloor"),
    ("d128_to_uint64_xint", "to_uint64_xint"),
    ("d128_to_uint64_xrnint", "to_uint64_xrnint"),
    ("d128_to_uint64_xrninta", "to_uint64_xrninta"),
    ("d128_totalOrder", "totalorder"),
    ("d128_totalOrderMag", "totalordermag"),
];

#[derive(Default)]
pub(super) struct SourceMap {
    pub scope: HashMap<String, String>,
    /// corpus token -> canonical op name
    pub include: HashMap<String, String>,
    pub exclude: HashMap<String, String>,
}

struct AttrSkip {
    tag: String,
    ops: HashSet<String>,
    attribute: String,
}

#[derive(Default)]
struct Skips {
    lines: HashMap<String, String>, // exact trimmed line -> reason tag
    attrs: Vec<AttrSkip>,
}

struct RunnerExclusion {
    port: String,
    runner: String, // "" = every runner
    source: String,
    token: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Expected {
    pub cases: u64,
    pub skipped: u64,
}

#[derive(Default)]
struct Data {
    files: HashMap<String, Vec<String>>,
    maps: HashMap<String, SourceMap>,
    skips: HashMap<String, Skips>,
    runner_exclusions: Vec<RunnerExclusion>,
    /// This port's rows: (runner, source, file) -> counts; keys in row order.
    expected: HashMap<(String, String, String), Expected>,
    expected_keys: Vec<(String, String, String)>,
    errors: Vec<String>,
}

pub(super) fn rosetta_root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/rosetta")
}

fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(load)
}

// MARK: - Access

/// Load errors (bad file, unknown canonical op name). Empty when usable.
pub(super) fn errors() -> &'static [String] {
    &data().errors
}

pub(super) fn map(source: &str) -> Option<&'static SourceMap> {
    data().maps.get(source)
}

pub(super) fn scope(source: &str, rule: &str) -> Option<&'static str> {
    map(source)
        .and_then(|m| m.scope.get(rule))
        .map(|s| s.as_str())
}

pub(super) fn files(source: &str) -> &'static [String] {
    data()
        .files
        .get(source)
        .map(|v| v.as_slice())
        .unwrap_or(&[])
}

/// This harness's dispatch token for a canonical op name.
pub(super) fn token_for_canonical(canonical: &str) -> Option<&'static str> {
    CANONICAL
        .iter()
        .find(|(k, _)| *k == canonical)
        .map(|(_, v)| *v)
}

/// The dispatch token for an included corpus token of `source`, or None when
/// the token is excluded, out of scope or undecided.
pub(super) fn op_for(source: &str, token: &str) -> Option<&'static str> {
    let canonical = map(source)?.include.get(token)?;
    token_for_canonical(canonical)
}

/// Tokens of `source` (native: canonical op names) this port's `runner` does
/// not run.
pub(super) fn excluded_tokens(runner: &str, source: &str) -> HashSet<String> {
    data()
        .runner_exclusions
        .iter()
        .filter(|e| {
            e.port == PORT && e.source == source && (e.runner.is_empty() || e.runner == runner)
        })
        .map(|e| e.token.clone())
        .collect()
}

pub(super) fn expected(runner: &str, source: &str, file: &str) -> Option<Expected> {
    data()
        .expected
        .get(&(runner.to_string(), source.to_string(), file.to_string()))
        .copied()
}

/// The files that have an expected.tsv row for runner / source, in row order.
pub(super) fn expected_files(runner: &str, source: &str) -> Vec<String> {
    data()
        .expected_keys
        .iter()
        .filter(|(r, s, _)| r == runner && s == source)
        .map(|(_, _, f)| f.clone())
        .collect()
}

fn source_name(s: Source) -> &'static str {
    match s {
        Source::Dectest => "dectest",
        Source::Fptest => "fptest",
        Source::Intel => "intel",
        Source::Native => "native",
        Source::Cairo => "cairo",
    }
}

/// The reason tag of the per-line skip that drops `case`, or None. Native has
/// no skips; a source without a .skip file has none either.
pub(super) fn skip_tag(case: &Case) -> Option<&'static str> {
    if case.source == Source::Native {
        return None;
    }
    let sk = data().skips.get(source_name(case.source))?;
    let text = case.text.trim();
    if !sk.attrs.is_empty() {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        for a in &sk.attrs {
            if !tokens.is_empty()
                && a.ops.contains(tokens[0])
                && tokens.contains(&a.attribute.as_str())
            {
                return Some(a.tag.as_str());
            }
        }
    }
    sk.lines.get(text).map(|s| s.as_str())
}

// MARK: - Load

fn load() -> Data {
    let mut d = Data::default();
    let root = rosetta_root();
    let read = |name: &str, d: &mut Data| -> Option<String> {
        match std::fs::read_to_string(root.join(name)) {
            Ok(t) => Some(t),
            Err(e) => {
                d.errors.push(format!("{name}: {e}"));
                None
            }
        }
    };
    if let Some(t) = read("files.index", &mut d) {
        load_files(&t, &mut d);
    }
    for src in MAPPED_SOURCES {
        if let Some(t) = read(&format!("{src}.map"), &mut d) {
            let m = load_map(src, &t, &mut d);
            d.maps.insert(src.to_string(), m);
        }
        // fptest has no skip file
        let skip = std::fs::read_to_string(root.join(format!("{src}.skip"))).ok();
        let sk = load_skips(src, skip.as_deref(), &mut d);
        d.skips.insert(src.to_string(), sk);
    }
    if let Some(t) = read("runner.exclude", &mut d) {
        load_runner_exclusions(&t, &mut d);
    }
    if let Some(t) = read("expected.tsv", &mut d) {
        load_expected(&t, &mut d);
    }
    d
}

/// (1-based number, line) for lines that are not blank or `#` comments. The
/// line keeps its tabs (the field separator).
fn data_lines(text: &str) -> Vec<(usize, &str)> {
    text.split('\n')
        .enumerate()
        .filter(|(_, l)| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#')
        })
        .map(|(i, l)| (i + 1, l))
        .collect()
}

/// Split on tabs into exactly `count` fields (the last keeps any further tabs),
/// or None when there are fewer or one is blank.
fn fields(line: &str, count: usize) -> Option<Vec<String>> {
    let parts: Vec<String> = line
        .splitn(count, '\t')
        .map(|p| p.trim().to_string())
        .collect();
    if parts.len() != count || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    Some(parts)
}

fn load_files(text: &str, d: &mut Data) {
    for (n, line) in data_lines(text) {
        match fields(line, 2) {
            Some(f) => d.files.entry(f[0].clone()).or_default().push(f[1].clone()),
            None => d
                .errors
                .push(format!("files.index:{n}: expected <source>\\t<file>")),
        }
    }
}

fn load_map(source: &str, text: &str, d: &mut Data) -> SourceMap {
    let mut m = SourceMap::default();
    for (n, line) in data_lines(text) {
        let at = format!("{source}.map:{n}");
        let Some(f) = fields(line, 3) else {
            d.errors
                .push(format!("{at}: expected 3 tab-separated fields"));
            continue;
        };
        match f[0].as_str() {
            "scope" => {
                m.scope.insert(f[1].clone(), f[2].clone());
            }
            "include" => {
                if token_for_canonical(&f[2]).is_none() {
                    d.errors.push(format!(
                        "{at}: {} includes {}, which has no entry in CANONICAL",
                        f[1], f[2]
                    ));
                } else {
                    m.include.insert(f[1].clone(), f[2].clone());
                }
            }
            "exclude" => {
                m.exclude.insert(f[1].clone(), f[2].clone());
            }
            other => d.errors.push(format!("{at}: unknown entry kind '{other}'")),
        }
    }
    m
}

fn load_skips(source: &str, text: Option<&str>, d: &mut Data) -> Skips {
    let mut sk = Skips::default();
    let Some(text) = text else { return sk };
    for (n, line) in data_lines(text) {
        let at = format!("{source}.skip:{n}");
        if line.starts_with('=') {
            continue; // a reason definition; the tag is what we report
        }
        if line.starts_with("line\t") {
            match fields(line, 3) {
                Some(f) => {
                    sk.lines.insert(f[2].clone(), f[1].clone());
                }
                None => d
                    .errors
                    .push(format!("{at}: expected line\\t<tag>\\t<line>")),
            }
            continue;
        }
        if line.starts_with("attr\t") {
            match fields(line, 4) {
                Some(f) => sk.attrs.push(AttrSkip {
                    tag: f[1].clone(),
                    ops: f[2].split(',').map(|s| s.to_string()).collect(),
                    attribute: f[3].clone(),
                }),
                None => d
                    .errors
                    .push(format!("{at}: expected attr\\t<tag>\\t<ops>\\t<attribute>")),
            }
            continue;
        }
        d.errors.push(format!("{at}: unknown entry"));
    }
    sk
}

fn load_runner_exclusions(text: &str, d: &mut Data) {
    for (n, line) in data_lines(text) {
        let Some(f) = fields(line, 4) else {
            d.errors.push(format!(
                "runner.exclude:{n}: expected 4 tab-separated fields"
            ));
            continue;
        };
        let (port, runner) = match f[0].split_once(':') {
            Some((p, r)) => (p.to_string(), r.to_string()),
            None => (f[0].clone(), String::new()),
        };
        d.runner_exclusions.push(RunnerExclusion {
            port,
            runner,
            source: f[1].clone(),
            token: f[2].clone(),
        });
    }
}

fn load_expected(text: &str, d: &mut Data) {
    for (n, line) in data_lines(text) {
        let Some(f) = fields(line, 6) else {
            d.errors
                .push(format!("expected.tsv:{n}: expected 6 tab-separated fields"));
            continue;
        };
        if f[0] != PORT {
            continue;
        }
        match (f[4].parse::<u64>(), f[5].parse::<u64>()) {
            (Ok(cases), Ok(skipped)) => {
                let key = (f[1].clone(), f[2].clone(), f[3].clone());
                d.expected.insert(key.clone(), Expected { cases, skipped });
                d.expected_keys.push(key);
            }
            _ => d
                .errors
                .push(format!("expected.tsv:{n}: counts are not integers")),
        }
    }
    if d.expected.is_empty() {
        d.errors
            .push(format!("expected.tsv: no rows for port {PORT}"));
    }
}

/// The distinct tokens the shared maps name, for the arity check.
pub(super) fn included_tokens() -> BTreeSet<&'static str> {
    let mut out = BTreeSet::new();
    for src in MAPPED_SOURCES {
        if let Some(m) = map(src) {
            for canonical in m.include.values() {
                if let Some(t) = token_for_canonical(canonical) {
                    out.insert(t);
                }
            }
        }
    }
    out
}
