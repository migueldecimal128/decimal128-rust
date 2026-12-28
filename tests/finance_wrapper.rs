// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Exercises the public `Finance` API (over `Decimal128`). Same checks as the
// core finance test, but through the wrapper, confirming it forwards correctly.

use decimal128::{Decimal128, Finance};

fn p(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap()
}

fn check_tol(label: &str, expected: &str, actual: Decimal128, tol: &str) {
    let diff = (actual - p(expected)).abs();
    assert!(diff <= p(tol), "{label}: expected {expected}, got {actual}");
}

fn check(label: &str, expected: &str, actual: Decimal128) {
    check_tol(label, expected, actual, "1e-15");
}

#[test]
fn finance() {
    let flows: Vec<Decimal128> = ["-1000", "400", "500", "400"]
        .iter()
        .map(|s| p(s))
        .collect();
    check(
        "simpleInterest",
        "150",
        Finance::simple_interest(p("1000"), p("0.05"), p("3")),
    );
    check(
        "compoundInterest",
        "1628.894626777441406250",
        Finance::compound_interest(p("1000"), p("0.05"), 10),
    );
    check(
        "effectiveAnnualRate",
        "0.12682503013196972066",
        Finance::effective_annual_rate(p("0.12"), 12),
    );
    check(
        "mortgagePayment",
        "1199.10105030550478918292",
        Finance::mortgage_payment(p("200000"), p("0.005"), 360),
    );
    check(
        "mortgagePayment zero-rate",
        "1000",
        Finance::mortgage_payment(p("12000"), p("0"), 12),
    );
    let sched = Finance::amortization_schedule(p("200000"), p("0.005"), 360);
    check_tol("amort row1 interest", "1000", sched[0].interest, "1e-10");
    check_tol(
        "amort final balance",
        "0",
        sched[sched.len() - 1].balance,
        "0.01",
    );
    check(
        "presentValueAnnuity",
        "10621.6936288139243718",
        Finance::present_value_annuity(p("500"), p("0.01"), 24),
    );
    check(
        "futureValueAnnuity",
        "7867.2209929367732338",
        Finance::future_value_annuity(p("200"), p("0.005"), 36),
    );
    check(
        "npv r=0.10",
        "77.38542449286250939143",
        Finance::npv(p("0.10"), &flows),
    );
    check(
        "npv r=0.20",
        "-87.96296296296296296296",
        Finance::npv(p("0.20"), &flows),
    );
    let irr = Finance::irr_default(&flows);
    assert!(irr.is_some(), "IRR did not converge");
    let irr = irr.unwrap();
    check("irr", "0.14332259275356270085", irr);
    check_tol("npv at irr", "0", Finance::npv(irr, &flows), "1e-8");
    check(
        "mirr",
        "0.13490286191516542854",
        Finance::mirr(&flows, p("0.10"), p("0.12")),
    );
    check(
        "presentValue",
        "680.58319703375316322003",
        Finance::present_value(p("1000"), p("0.08"), 5),
    );
    check(
        "futureValue",
        "751.8151294956800000",
        Finance::future_value(p("500"), p("0.06"), 7),
    );
    check(
        "cagr",
        "0.07177346253629316421",
        Finance::cagr(p("1000"), p("2000"), 10),
    );
}
