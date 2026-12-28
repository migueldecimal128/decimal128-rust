// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Ported from the Kotlin-legacy TestFinance. Tolerance-based (the legacy
// compared |actual − expected| ≤ tol); the Core finance ops are byte-identical
// compositions of d128 arithmetic, so the results match the legacy values.

use crate::core_::*;

fn dec(s: &str) -> D128 {
    d128_parse(s).unwrap()
}

fn check_tol(label: &str, expected: &str, actual: D128, tol: &str) {
    let diff = d128_abs(d128_subtract_tte(actual, dec(expected)));
    assert!(
        d128_isLessEqual(diff, dec(tol)),
        "{label}: expected {expected}, got {}, diff {}",
        d128_format(actual, FORMAT_AUTO),
        d128_format(diff, FORMAT_AUTO)
    );
}

fn check(label: &str, expected: &str, actual: D128) {
    check_tol(label, expected, actual, "1e-15");
}

#[test]
fn finance() {
    let flows: Vec<D128> = ["-1000", "400", "500", "400"]
        .iter()
        .map(|s| dec(s))
        .collect();
    // simple & compound interest
    check(
        "simpleInterest",
        "150",
        d128_simpleInterest_tte(dec("1000"), dec("0.05"), dec("3")),
    );
    check(
        "compoundInterest",
        "1628.894626777441406250",
        d128_compoundInterest_tte(dec("1000"), dec("0.05"), 10),
    );
    check(
        "effectiveAnnualRate",
        "0.12682503013196972066",
        d128_effectiveAnnualRate_tte(dec("0.12"), 12),
    );
    // mortgage payment
    check(
        "mortgagePayment",
        "1199.10105030550478918292",
        d128_mortgagePayment_tte(dec("200000"), dec("0.005"), 360),
    );
    check(
        "mortgagePayment zero-rate",
        "1000",
        d128_mortgagePayment_tte(dec("12000"), dec("0"), 12),
    );
    // amortization schedule
    let sched = d128_amortizationSchedule_tte(dec("200000"), dec("0.005"), 360);
    check_tol("amort row1 interest", "1000", sched[0].interest, "1e-10");
    check_tol(
        "amort final balance",
        "0",
        sched[sched.len() - 1].balance,
        "0.01",
    );
    // annuity PV / FV
    check(
        "presentValueAnnuity",
        "10621.6936288139243718",
        d128_presentValueAnnuity_tte(dec("500"), dec("0.01"), 24),
    );
    check(
        "futureValueAnnuity",
        "7867.2209929367732338",
        d128_futureValueAnnuity_tte(dec("200"), dec("0.005"), 36),
    );
    // NPV
    check(
        "npv r=0.10",
        "77.38542449286250939143",
        d128_npv_tte(dec("0.10"), &flows),
    );
    check(
        "npv r=0.20",
        "-87.96296296296296296296",
        d128_npv_tte(dec("0.20"), &flows),
    );
    // IRR + NPV-at-IRR ≈ 0
    let irr_result = d128_irr_tte(&flows, dec("0.1"), dec("1e-10"), 200);
    assert!(!d128_isNaN(irr_result), "IRR did not converge");
    check("irr", "0.14332259275356270085", irr_result);
    check_tol("npv at irr", "0", d128_npv_tte(irr_result, &flows), "1e-8");
    // MIRR
    check(
        "mirr",
        "0.13490286191516542854",
        d128_mirr_tte(&flows, dec("0.10"), dec("0.12")),
    );
    // single PV / FV / CAGR
    check(
        "presentValue",
        "680.58319703375316322003",
        d128_presentValue_tte(dec("1000"), dec("0.08"), 5),
    );
    check(
        "futureValue",
        "751.8151294956800000",
        d128_futureValue_tte(dec("500"), dec("0.06"), 7),
    );
    check(
        "cagr",
        "0.07177346253629316421",
        d128_cagr_tte(dec("1000"), dec("2000"), 10),
    );
}
