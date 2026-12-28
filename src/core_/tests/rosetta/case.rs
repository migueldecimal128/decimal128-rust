// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The neutral Rosetta case model shared by the corpus parsers (dectest, fptest).
// Operand/result strings stay verbatim; decoding to D128 is the dispatch
// layer's job, done at run time because each suite encodes operands differently
// (dectest: `#`DPD / ctx-parse; fptest: Q/S / parseOrNaN). Mirrors the Swift
// RosettaCase + Source.

use crate::core_::Round;

/// Which corpus a case came from — selects the operand/result dialect and the
/// source-specific compare quirks at run time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Dectest,
    Fptest,
    Intel,
    Native,
    /// The Cairo University decimal128 vectors: fptest syntax with `h>`
    /// (ties-to-away) and the `*+`/`*-`/`V` operators, cohort-exact, no trap
    /// column and no `#` result; reconciled strictly (bitwise value, every flag
    /// including `u`). CairoVectorsWorkOrder.md C-3, C-6, D-2.
    Cairo,
}

/// One in-scope, parsed case. `operation` is the canonical lower-case op token
/// (fptest's `+`/`-`/`*`/`/` are normalized to add/subtract/multiply/divide).
pub(super) struct Case {
    pub source: Source,
    pub text: String, // source line, for diagnostics / dectest skip-list key
    /// The corpus operator token (dectest lower-cased; native: the canonical op
    /// name), the key runner.exclude names.
    pub token: String,
    pub operation: String,
    pub operands: Vec<String>,
    pub result: String,
    pub expected_flags: String, // canonical xuozi letter string
    pub rounding: Round,
    pub traps: String, // fptest trap column (xuozi); empty elsewhere
}

/// Canonical `xuozi`-ordered flag string from a raw exception-letter string
/// (fptest's exceptions column). Unknown letters are ignored.
pub(super) fn flag_letters_canonical(letters: &str) -> String {
    let (mut x, mut u, mut o, mut z, mut i) = (false, false, false, false, false);
    for ch in letters.chars() {
        match ch {
            'x' => x = true,
            'u' => u = true,
            'o' => o = true,
            'z' => z = true,
            'i' => i = true,
            _ => {}
        }
    }
    let mut s = String::new();
    if x {
        s.push('x');
    }
    if u {
        s.push('u');
    }
    if o {
        s.push('o');
    }
    if z {
        s.push('z');
    }
    if i {
        s.push('i');
    }
    s
}
