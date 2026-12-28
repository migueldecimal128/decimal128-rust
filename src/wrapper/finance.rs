// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! Public financial functions over `Decimal128` (Finance.md §7), forwarding to
//! the Core `BasicFinance` engine (one byte-identical algorithm per platform).
//! All compute at ties-to-even, quiet. `Finance` is an uninstantiable namespace
//! (the analog of Swift's caseless `enum`). std-gated (the schedule / cash-flow
//! APIs allocate).

use super::Decimal128;
use crate::core_::{
    AmortizationRow as CoreRow, D128, d128_amortizationSchedule_tte, d128_cagr_tte,
    d128_compoundInterest_tte, d128_effectiveAnnualRate_tte, d128_futureValue_tte,
    d128_futureValueAnnuity_tte, d128_irr_tte, d128_mirr_tte, d128_mortgagePayment_tte,
    d128_npv_tte, d128_presentValue_tte, d128_presentValueAnnuity_tte, d128_simpleInterest_tte,
};

/// One row in an amortization schedule.
#[derive(Clone, Copy, Debug)]
pub struct AmortizationRow {
    /// The 1-based payment period.
    pub period: i64,
    /// The fixed payment made this period.
    pub payment: Decimal128,
    /// The interest portion of this period's payment.
    pub interest: Decimal128,
    /// The principal portion of this period's payment.
    pub principal_paid: Decimal128,
    /// The remaining balance after this period's payment.
    pub balance: Decimal128,
}

/// Financial calculations built on `Decimal128` (IEEE 754-2019 decimal128).
pub enum Finance {}

fn cores(cash_flows: &[Decimal128]) -> Vec<D128> {
    cash_flows.iter().map(|d| d.core()).collect()
}

impl Finance {
    /// Simple interest earned over `periods` periods: principal * rate * periods.
    pub fn simple_interest(
        principal: Decimal128,
        rate: Decimal128,
        periods: Decimal128,
    ) -> Decimal128 {
        Decimal128::from_core(d128_simpleInterest_tte(
            principal.core(),
            rate.core(),
            periods.core(),
        ))
    }

    /// Future value with compound interest: principal * (1 + rate)^numPeriods.
    pub fn compound_interest(
        principal: Decimal128,
        rate: Decimal128,
        num_periods: i64,
    ) -> Decimal128 {
        Decimal128::from_core(d128_compoundInterest_tte(
            principal.core(),
            rate.core(),
            num_periods,
        ))
    }

    /// Effective annual rate: (1 + nominalRate / timesPerYear)^timesPerYear - 1.
    pub fn effective_annual_rate(nominal_rate: Decimal128, times_per_year: i64) -> Decimal128 {
        Decimal128::from_core(d128_effectiveAnnualRate_tte(
            nominal_rate.core(),
            times_per_year,
        ))
    }

    /// Fixed-rate mortgage / annuity payment. `periodic_rate` = 0 -> principal / numPayments.
    pub fn mortgage_payment(
        principal: Decimal128,
        periodic_rate: Decimal128,
        num_payments: i64,
    ) -> Decimal128 {
        Decimal128::from_core(d128_mortgagePayment_tte(
            principal.core(),
            periodic_rate.core(),
            num_payments,
        ))
    }

    /// Full amortization schedule -- one `AmortizationRow` per payment period.
    pub fn amortization_schedule(
        principal: Decimal128,
        periodic_rate: Decimal128,
        num_payments: i64,
    ) -> Vec<AmortizationRow> {
        d128_amortizationSchedule_tte(principal.core(), periodic_rate.core(), num_payments)
            .into_iter()
            .map(|r: CoreRow| AmortizationRow {
                period: r.period,
                payment: Decimal128::from_core(r.payment),
                interest: Decimal128::from_core(r.interest),
                principal_paid: Decimal128::from_core(r.principalPaid),
                balance: Decimal128::from_core(r.balance),
            })
            .collect()
    }

    /// Present value of an ordinary annuity. `periodic_rate` = 0 -> payment * numPeriods.
    pub fn present_value_annuity(
        payment: Decimal128,
        periodic_rate: Decimal128,
        num_periods: i64,
    ) -> Decimal128 {
        Decimal128::from_core(d128_presentValueAnnuity_tte(
            payment.core(),
            periodic_rate.core(),
            num_periods,
        ))
    }

    /// Future value of an ordinary annuity. `periodic_rate` = 0 -> payment * numPeriods.
    pub fn future_value_annuity(
        payment: Decimal128,
        periodic_rate: Decimal128,
        num_periods: i64,
    ) -> Decimal128 {
        Decimal128::from_core(d128_futureValueAnnuity_tte(
            payment.core(),
            periodic_rate.core(),
            num_periods,
        ))
    }

    /// Present value of a single future cash flow: future_value / (1+rate)^num_periods.
    pub fn present_value(
        future_value: Decimal128,
        rate: Decimal128,
        num_periods: i64,
    ) -> Decimal128 {
        Decimal128::from_core(d128_presentValue_tte(
            future_value.core(),
            rate.core(),
            num_periods,
        ))
    }

    /// Future value of a single present cash flow: presentValue * (1+rate)^numPeriods.
    pub fn future_value(
        present_value: Decimal128,
        rate: Decimal128,
        num_periods: i64,
    ) -> Decimal128 {
        Decimal128::from_core(d128_futureValue_tte(
            present_value.core(),
            rate.core(),
            num_periods,
        ))
    }

    /// Compound annual growth rate: (futureValue/presentValue)^(1/numPeriods) - 1. `present_value`
    /// and `future_value` must be positive.
    pub fn cagr(
        present_value: Decimal128,
        future_value: Decimal128,
        num_periods: i64,
    ) -> Decimal128 {
        Decimal128::from_core(d128_cagr_tte(
            present_value.core(),
            future_value.core(),
            num_periods,
        ))
    }

    /// Net present value of `cash_flows` discounted at `rate`. `cash_flows[0]` is
    /// the immediate (t = 0, undiscounted) flow.
    pub fn npv(rate: Decimal128, cash_flows: &[Decimal128]) -> Decimal128 {
        Decimal128::from_core(d128_npv_tte(rate.core(), &cores(cash_flows)))
    }

    /// Internal rate of return -- the rate making NPV(cashFlows) = 0, via Newton-Raphson. Returns
    /// `None` if it does not converge. Needs >= 2 cash flows.
    pub fn irr(
        cash_flows: &[Decimal128],
        guess: Decimal128,
        tolerance: Decimal128,
        max_iter: i64,
    ) -> Option<Decimal128> {
        let r = Decimal128::from_core(d128_irr_tte(
            &cores(cash_flows),
            guess.core(),
            tolerance.core(),
            max_iter,
        ));
        if r.is_nan() { None } else { Some(r) }
    }

    /// `irr` with the conventional defaults (guess 0.1, tolerance 1e-10, 200 iters).
    pub fn irr_default(cash_flows: &[Decimal128]) -> Option<Decimal128> {
        Finance::irr(
            cash_flows,
            Decimal128::parse("0.1").unwrap(),
            Decimal128::parse("1e-10").unwrap(),
            200,
        )
    }

    /// Modified IRR -- positive flows reinvested at `reinvest_rate`, negative flows discounted at
    /// `finance_rate`. Needs at least one negative cash flow.
    pub fn mirr(
        cash_flows: &[Decimal128],
        finance_rate: Decimal128,
        reinvest_rate: Decimal128,
    ) -> Decimal128 {
        Decimal128::from_core(d128_mirr_tte(
            &cores(cash_flows),
            finance_rate.core(),
            reinvest_rate.core(),
        ))
    }
}
