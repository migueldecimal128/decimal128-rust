// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Financial functions built on the decimal128 Core ops. They live in Core (not the
// wrapper) so every platform shares one byte-identical implementation. These are
// compositions of the IEEE primitives, not IEEE operations themselves, so they expose
// no rounding/flag ladder -- a single ties-to-even (_tte) form each. compound(x, n) is
// (1+x)^n (d128_compound); rootn is the integer root.
//
// In Rust: std-gated; the schedule and cash-flow APIs use Vec.

use super::*;
use crate::verify::demand;

const FIN_ONE: D128 = d128_fromInt64(1);
const FIN_HALF_CENT: D128 = D128 {
    ubdLo64: 5,
    ubdHi64: 0xFFF4_0000_0000_0000_u64 as i64,
}; // 0.005

// MARK: - Simple & compound interest

/// Simple interest earned over `periods` periods: principal * rate * periods.
pub(crate) fn d128_simpleInterest_tte(principal: D128, rate: D128, periods: D128) -> D128 {
    d128_multiply_tte(d128_multiply_tte(principal, rate), periods)
}

/// Future value with compound interest: principal * (1 + rate)^numPeriods.
pub(crate) fn d128_compoundInterest_tte(principal: D128, rate: D128, numPeriods: i64) -> D128 {
    d128_multiply_tte(principal, d128_compound_tte(rate, numPeriods))
}

/// Effective annual rate: (1 + nominalRate / timesPerYear)^timesPerYear - 1.
pub(crate) fn d128_effectiveAnnualRate_tte(nominalRate: D128, timesPerYear: i64) -> D128 {
    let per_period = d128_divide_tte(nominalRate, d128_fromInt64(timesPerYear));
    d128_subtract_tte(d128_compound_tte(per_period, timesPerYear), FIN_ONE)
}

// MARK: - Mortgage / annuity payment

/// Fixed-rate mortgage / annuity payment: PV * r * (1+r)^n / ((1+r)^n - 1).
/// r = 0 -> PV / n (interest-free loan).
pub(crate) fn d128_mortgagePayment_tte(
    principal: D128,
    periodicRate: D128,
    numPayments: i64,
) -> D128 {
    if d128_isZero(periodicRate) {
        return d128_divide_tte(principal, d128_fromInt64(numPayments));
    }
    let factor = d128_compound_tte(periodicRate, numPayments); // (1+r)^n
    let num = d128_multiply_tte(d128_multiply_tte(principal, periodicRate), factor);
    let denom = d128_subtract_tte(factor, FIN_ONE);
    d128_divide_tte(num, denom)
}

/// One row in an amortization schedule.
pub(crate) struct AmortizationRow {
    pub(crate) period: i64,
    pub(crate) payment: D128,
    pub(crate) interest: D128,
    pub(crate) principalPaid: D128,
    pub(crate) balance: D128,
}

/// Full amortization schedule -- one `AmortizationRow` per payment period. The
/// final balance is clamped to exactly zero when its magnitude is below half a
/// cent (fixed-payment rounding artifact).
pub(crate) fn d128_amortizationSchedule_tte(
    principal: D128,
    periodicRate: D128,
    numPayments: i64,
) -> Vec<AmortizationRow> {
    demand(
        "amortizationSchedule: numPayments exceeds 100000",
        numPayments <= 100_000,
    );
    let payment = d128_mortgagePayment_tte(principal, periodicRate, numPayments);
    let mut rows: Vec<AmortizationRow> = Vec::with_capacity(numPayments.max(0) as usize);
    let mut balance = principal;
    let mut p = 1;
    while p <= numPayments {
        let interest = d128_multiply_tte(balance, periodicRate);
        let principal_paid = d128_subtract_tte(payment, interest);
        balance = d128_subtract_tte(balance, principal_paid);
        if p == numPayments && d128_isLess(d128_abs(balance), FIN_HALF_CENT) {
            balance = D128_ZERO;
        }
        rows.push(AmortizationRow {
            period: p,
            payment,
            interest,
            principalPaid: principal_paid,
            balance,
        });
        p += 1;
    }
    rows
}

// MARK: - Annuity present / future value

/// Present value of an ordinary annuity: PMT * (1 - (1+r)^-n) / r. r = 0 -> PMT * n.
pub(crate) fn d128_presentValueAnnuity_tte(
    payment: D128,
    periodicRate: D128,
    numPeriods: i64,
) -> D128 {
    if d128_isZero(periodicRate) {
        return d128_multiply_tte(payment, d128_fromInt64(numPeriods));
    }
    let discount = d128_divide_tte(FIN_ONE, d128_compound_tte(periodicRate, numPeriods));
    let one_minus = d128_subtract_tte(FIN_ONE, discount);
    d128_divide_tte(d128_multiply_tte(payment, one_minus), periodicRate)
}

/// Future value of an ordinary annuity: PMT * ((1+r)^n - 1) / r. r = 0 -> PMT * n.
pub(crate) fn d128_futureValueAnnuity_tte(
    payment: D128,
    periodicRate: D128,
    numPeriods: i64,
) -> D128 {
    if d128_isZero(periodicRate) {
        return d128_multiply_tte(payment, d128_fromInt64(numPeriods));
    }
    let growth = d128_subtract_tte(d128_compound_tte(periodicRate, numPeriods), FIN_ONE);
    d128_divide_tte(d128_multiply_tte(payment, growth), periodicRate)
}

// MARK: - Single cash-flow helpers

/// Present value of a single future cash flow: FV / (1+r)^n.
pub(crate) fn d128_presentValue_tte(futureValue: D128, rate: D128, numPeriods: i64) -> D128 {
    d128_divide_tte(futureValue, d128_compound_tte(rate, numPeriods))
}

/// Future value of a single present cash flow: PV * (1+r)^n.
pub(crate) fn d128_futureValue_tte(presentValue: D128, rate: D128, numPeriods: i64) -> D128 {
    d128_multiply_tte(presentValue, d128_compound_tte(rate, numPeriods))
}

/// Compound annual growth rate: (FV/PV)^(1/n) - 1. PV and FV must be positive.
pub(crate) fn d128_cagr_tte(presentValue: D128, futureValue: D128, numPeriods: i64) -> D128 {
    verify!(
        "cagr: presentValue must be positive",
        d128_isGreater(presentValue, D128_ZERO)
    );
    verify!(
        "cagr: futureValue must be positive",
        d128_isGreater(futureValue, D128_ZERO)
    );
    let ratio = d128_divide_tte(futureValue, presentValue);
    d128_subtract_tte(d128_rootn_tte(ratio, numPeriods), FIN_ONE)
}

// MARK: - NPV / IRR / MIRR

/// Net present value of `cashFlows` discounted at `rate`. `cashFlows[0]` is the
/// immediate (t = 0, undiscounted) flow. NPV = sum CF_t / (1+rate)^t.
pub(crate) fn d128_npv_tte(rate: D128, cashFlows: &[D128]) -> D128 {
    let mut result = D128_ZERO;
    let mut t: i64 = 0;
    while (t as usize) < cashFlows.len() {
        let factor = d128_compound_tte(rate, t); // (1+rate)^t
        result = d128_add_tte(result, d128_divide_tte(cashFlows[t as usize], factor));
        t += 1;
    }
    result
}

/// Internal rate of return -- the rate making NPV(cashFlows) = 0, via
/// Newton-Raphson with the analytic derivative. Returns NaN if the derivative
/// vanishes or it fails to converge within `maxIter`. Needs >= 2 cash flows.
pub(crate) fn d128_irr_tte(cashFlows: &[D128], guess: D128, tolerance: D128, maxIter: i64) -> D128 {
    verify!("irr: need at least 2 cash flows", cashFlows.len() >= 2);
    let mut rate = guess;
    let mut iter = 0;
    while iter < maxIter {
        let mut npv_val = D128_ZERO;
        let mut npv_deriv = D128_ZERO;
        let mut divisor = FIN_ONE;
        let one_plus_r = d128_add_tte(FIN_ONE, rate);
        let mut t: i64 = 0;
        while (t as usize) < cashFlows.len() {
            let cf = cashFlows[t as usize];
            npv_val = d128_add_tte(npv_val, d128_divide_tte(cf, divisor));
            if t > 0 {
                // derivative term: −t · CF_t / (divisor · (1+r))
                let cf_t = d128_multiply_tte(cf, d128_fromInt64(t));
                let denom = d128_multiply_tte(divisor, one_plus_r);
                npv_deriv = d128_subtract_tte(npv_deriv, d128_divide_tte(cf_t, denom));
            }
            divisor = d128_multiply_tte(divisor, one_plus_r);
            t += 1;
        }
        if d128_isZero(npv_deriv) {
            return D128_QNAN0;
        }
        let step = d128_divide_tte(npv_val, npv_deriv);
        rate = d128_subtract_tte(rate, step);
        if d128_isLess(d128_abs(step), tolerance) {
            return rate;
        }
        iter += 1;
    }
    D128_QNAN0 // did not converge
}

/// Modified IRR -- positive flows reinvested at `reinvestRate`, negative flows
/// discounted at `financeRate`: (FV_pos / |PV_neg|)^(1/(n-1)) - 1. Needs at
/// least one negative cash flow.
pub(crate) fn d128_mirr_tte(cashFlows: &[D128], financeRate: D128, reinvestRate: D128) -> D128 {
    let n = cashFlows.len() as i64;
    let mut pv_neg = D128_ZERO;
    let mut fv_pos = D128_ZERO;
    let mut t: i64 = 0;
    while t < n {
        let cf = cashFlows[t as usize];
        if d128_isLess(cf, D128_ZERO) {
            pv_neg = d128_add_tte(
                pv_neg,
                d128_divide_tte(cf, d128_compound_tte(financeRate, t)),
            );
        } else if d128_isGreater(cf, D128_ZERO) {
            fv_pos = d128_add_tte(
                fv_pos,
                d128_multiply_tte(cf, d128_compound_tte(reinvestRate, n - 1 - t)),
            );
        }
        t += 1;
    }
    verify!("mirr: no negative cash flows found", !d128_isZero(pv_neg));
    let ratio = d128_divide_tte(fv_pos, d128_negate(pv_neg));
    d128_subtract_tte(d128_rootn_tte(ratio, n - 1), FIN_ONE)
}
