// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The `quantize` `_rnd` rung, through the public wrapper: `Rounding::quantized_to`
// carries a rounding direction with NO flag sink, and agrees with the
// `DecimalContext::quantized_to` (flag-bearing) rung fed the same direction.

use decimal128::{Decimal128, DecimalContext, Rounding};

fn p(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap()
}

#[test]
fn rounding_quantize_honors_direction() {
    let x = p("2.175");
    let q = p("0.01");
    // toward-zero truncates, ties-even rounds — direction is load-bearing.
    assert!(Rounding::TowardZero.quantized_to(x, q) == p("2.17"));
    assert!(Rounding::TiesToEven.quantized_to(x, q) == p("2.18"));
    // bare instance method is the ties-even form.
    assert!(x.quantized_to(q) == p("2.18"));
}

#[test]
fn rnd_agrees_with_ctx() {
    let x = p("2.175");
    let q = p("0.01");
    for r in [
        Rounding::TowardZero,
        Rounding::TiesToEven,
        Rounding::TowardPositive,
        Rounding::TowardNegative,
        Rounding::TiesToAway,
    ] {
        let ctx = DecimalContext::with_rounding(r);
        assert!(
            r.quantized_to(x, q) == ctx.quantized_to(x, q),
            "quantize _rnd vs _ctx disagree for {r:?}"
        );
    }
}
