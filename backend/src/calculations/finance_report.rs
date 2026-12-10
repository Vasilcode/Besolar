use super::{
    finance::{self, EnergyValuation},
    periods, seasons,
};
use bigdecimal::BigDecimal;
use chrono::{Datelike, Duration, Months};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Model {
    SeparateEnergy,
    PeriodNetting,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
    ExcludingVat,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PricePeriod {
    pub from: String,
    pub to: String,
    pub import_price_eur_kwh: String,
    pub export_price_eur_kwh: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportInput {
    pub from: String,
    pub to: String,
    pub model: Model,
    pub price_basis: Basis,
    pub price_periods: Vec<PricePeriod>,
    pub prices_confirmed: bool,
    pub billing_period_confirmed: bool,
}
#[derive(Debug)]
pub struct ReportError;
#[derive(PartialEq, Eq)]
pub struct Slice {
    pub from: String,
    pub to: String,
    pub import_price: BigDecimal,
    pub export_price: BigDecimal,
}
pub fn plan(input: &ReportInput) -> Result<Vec<Slice>, ReportError> {
    periods::date_range(&input.from, &input.to).map_err(|_| ReportError)?;
    seasons::windows(&input.from, &input.to).map_err(|_| ReportError)?;
    if !input.prices_confirmed
        || input.price_periods.is_empty()
        || input.price_periods.len() > 48
        || input.model == Model::PeriodNetting
            && (!input.billing_period_confirmed || input.price_periods.len() != 1)
    {
        return Err(ReportError);
    }
    let first = periods::parse_date(&input.from).map_err(|_| ReportError)?;
    let last = periods::parse_date(&input.to).map_err(|_| ReportError)?;
    let end = last.succ_opt().ok_or(ReportError)?;
    let mut bounds = BTreeSet::from([first, end]);
    let mut next = first;
    let mut prices = Vec::new();
    for p in &input.price_periods {
        let a = periods::parse_date(&p.from).map_err(|_| ReportError)?;
        let b = periods::parse_date(&p.to).map_err(|_| ReportError)?;
        if a != next || b < a || b > last {
            return Err(ReportError);
        }
        next = b.succ_opt().ok_or(ReportError)?;
        bounds.insert(a);
        bounds.insert(next);
        prices.push((
            a,
            b,
            finance::parse_price(&p.import_price_eur_kwh).map_err(|_| ReportError)?,
            finance::parse_price(&p.export_price_eur_kwh).map_err(|_| ReportError)?,
        ));
    }
    if next != end {
        return Err(ReportError);
    }
    let mut month = first
        .with_day(1)
        .ok_or(ReportError)?
        .checked_add_months(Months::new(1))
        .ok_or(ReportError)?;
    while month < end {
        bounds.insert(month);
        month = month
            .checked_add_months(Months::new(1))
            .ok_or(ReportError)?;
    }
    let bounds: Vec<_> = bounds.into_iter().collect();
    bounds
        .windows(2)
        .map(|w| {
            let a = w[0];
            let b = w[1] - Duration::days(1);
            let p = prices
                .iter()
                .find(|p| p.0 <= a && p.1 >= b)
                .ok_or(ReportError)?;
            Ok(Slice {
                from: a.to_string(),
                to: b.to_string(),
                import_price: p.2.clone(),
                export_price: p.3.clone(),
            })
        })
        .collect()
}
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub expected_intervals: usize,
    pub import_intervals: usize,
    pub export_intervals: usize,
    pub matched_intervals: usize,
    pub import_annotations: usize,
    pub export_annotations: usize,
    pub invalid_readings: usize,
}
impl Coverage {
    pub fn complete(&self) -> bool {
        self.expected_intervals > 0
            && self.invalid_readings == 0
            && self.import_intervals == self.expected_intervals
            && self.export_intervals == self.expected_intervals
            && self.matched_intervals == self.expected_intervals
    }
    fn add(&mut self, c: &Self) {
        self.expected_intervals += c.expected_intervals;
        self.import_intervals += c.import_intervals;
        self.export_intervals += c.export_intervals;
        self.matched_intervals += c.matched_intervals;
        self.import_annotations += c.import_annotations;
        self.export_annotations += c.export_annotations;
        self.invalid_readings += c.invalid_readings;
    }
}
pub struct SliceData {
    pub from: String,
    pub to: String,
    pub import_kwh: Option<String>,
    pub export_kwh: Option<String>,
    pub net_kwh: Option<String>,
    pub coverage: Coverage,
}
#[derive(Clone, Default)]
struct Acc {
    coverage: Coverage,
    import: BigDecimal,
    export: BigDecimal,
    net: BigDecimal,
    cost: BigDecimal,
    revenue: BigDecimal,
    rounded_cost: BigDecimal,
    rounded_revenue: BigDecimal,
}
impl Acc {
    fn add(&mut self, d: &SliceData, p: &Slice) -> Result<(), ReportError> {
        let read =
            |raw: &Option<String>, count: usize, signed: bool| -> Result<BigDecimal, ReportError> {
                if count == 0 {
                    if raw.is_some() {
                        return Err(ReportError);
                    }
                    return Ok(0.into());
                }
                let v: BigDecimal = raw
                    .as_ref()
                    .ok_or(ReportError)?
                    .parse()
                    .map_err(|_| ReportError)?;
                if !signed && v < 0 {
                    return Err(ReportError);
                }
                Ok(v)
            };
        let c = &d.coverage;
        if c.import_intervals > c.expected_intervals
            || c.export_intervals > c.expected_intervals
            || c.matched_intervals > c.import_intervals.min(c.export_intervals)
            || c.matched_intervals
                < c.import_intervals
                    .saturating_sub(c.expected_intervals - c.export_intervals)
            || c.import_annotations > c.import_intervals
            || c.export_annotations > c.export_intervals
        {
            return Err(ReportError);
        }
        let i = read(&d.import_kwh, c.import_intervals, false)?;
        let e = read(&d.export_kwh, c.export_intervals, false)?;
        let n = read(&d.net_kwh, c.matched_intervals, true)?;
        if c.matched_intervals == c.expected_intervals && n != &i - &e {
            return Err(ReportError);
        }
        self.cost += &i * &p.import_price;
        self.revenue += &e * &p.export_price;
        self.import += i;
        self.export += e;
        self.net += n;
        self.coverage.add(c);
        Ok(())
    }
    fn merge(&mut self, a: &Self) {
        self.coverage.add(&a.coverage);
        self.import += &a.import;
        self.export += &a.export;
        self.net += &a.net;
        self.cost += &a.cost;
        self.revenue += &a.revenue;
        self.rounded_cost += &a.rounded_cost;
        self.rounded_revenue += &a.rounded_revenue;
    }
    fn energy(&self) -> Energy {
        let value = |v: &BigDecimal, n| {
            if n > 0 {
                Some(v.normalized().to_plain_string())
            } else {
                None
            }
        };
        Energy {
            import_kwh: value(&self.import, self.coverage.import_intervals),
            export_kwh: value(&self.export, self.coverage.export_intervals),
            net_import_kwh: value(&self.net, self.coverage.matched_intervals),
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Energy {
    pub import_kwh: Option<String>,
    pub export_kwh: Option<String>,
    pub net_import_kwh: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub label: String,
    pub from: String,
    pub to: String,
    pub calendar_partial: bool,
    pub coverage: Coverage,
    pub energy: Energy,
    pub valuation: Option<EnergyValuation>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub model: Model,
    pub price_basis: Basis,
    pub price_periods: Vec<PricePeriod>,
    pub rounding: &'static str,
    pub coverage: Coverage,
    pub energy: Energy,
    pub valuation: EnergyValuation,
    pub whole_period_reference: EnergyValuation,
    pub rounding_difference_eur: Option<String>,
    pub months: Vec<Row>,
    pub seasons: Vec<Row>,
}
fn valuation(cost: &BigDecimal, revenue: &BigDecimal, complete: bool) -> EnergyValuation {
    if !complete {
        return EnergyValuation {
            status: "incomplete",
            currency: "EUR",
            rounding: "lineItemsHalfEven2",
            import_cost_eur: None,
            export_value_eur: None,
            balance_eur: None,
            direction: "unavailable",
        };
    }
    let c = finance::cents(cost.clone());
    let r = finance::cents(revenue.clone());
    let b = &r - &c;
    EnergyValuation {
        status: "ready",
        currency: "EUR",
        rounding: "lineItemsHalfEven2",
        import_cost_eur: Some(finance::money(&c)),
        export_value_eur: Some(finance::money(&r)),
        balance_eur: Some(finance::money(&b)),
        direction: if b > 0 {
            "positive"
        } else if b < 0 {
            "negative"
        } else {
            "balanced"
        },
    }
}
pub fn build(
    input: ReportInput,
    slices: &[Slice],
    data: Vec<SliceData>,
) -> Result<Report, ReportError> {
    if slices.len() != data.len() || plan(&input)? != slices {
        return Err(ReportError);
    }
    let mut months: BTreeMap<String, (String, String, Acc)> = BTreeMap::new();
    for (p, d) in slices.iter().zip(&data) {
        if p.from != d.from || p.to != d.to {
            return Err(ReportError);
        }
        let period = periods::date_range(&d.from, &d.to).map_err(|_| ReportError)?;
        if d.coverage.expected_intervals
            != ((period.end - period.start).num_seconds() / 900) as usize
        {
            return Err(ReportError);
        }
        let entry = months
            .entry(d.from[..7].to_owned())
            .or_insert_with(|| (d.from.clone(), d.to.clone(), Acc::default()));
        entry.1 = d.to.clone();
        entry.2.add(d, p)?;
    }
    let windows = seasons::windows(&input.from, &input.to).map_err(|_| ReportError)?;
    let mut seasonal: Vec<Acc> = windows.iter().map(|_| Acc::default()).collect();
    let mut total = Acc::default();
    let mut month_rows = Vec::new();
    for (label, (from, to, mut a)) in months {
        a.rounded_cost = finance::cents(a.cost.clone());
        a.rounded_revenue = finance::cents(a.revenue.clone());
        let season = windows
            .iter()
            .position(|w| w.from <= from && w.to >= to)
            .ok_or(ReportError)?;
        seasonal[season].merge(&a);
        total.merge(&a);
        let first = periods::parse_date(&from).map_err(|_| ReportError)?;
        let last = periods::parse_date(&to).map_err(|_| ReportError)?;
        let next = last.succ_opt().ok_or(ReportError)?;
        let partial = first.day() != 1 || next.day() != 1;
        let v = (input.model == Model::SeparateEnergy)
            .then(|| valuation(&a.rounded_cost, &a.rounded_revenue, a.coverage.complete()));
        month_rows.push(Row {
            label,
            from,
            to,
            calendar_partial: partial,
            coverage: a.coverage.clone(),
            energy: a.energy(),
            valuation: v,
        });
    }
    let mut season_rows = Vec::new();
    for (w, a) in windows.into_iter().zip(seasonal) {
        let v = (input.model == Model::SeparateEnergy)
            .then(|| valuation(&a.rounded_cost, &a.rounded_revenue, a.coverage.complete()));
        season_rows.push(Row {
            label: w.label,
            from: w.from,
            to: w.to,
            calendar_partial: w.calendar_partial,
            coverage: a.coverage.clone(),
            energy: a.energy(),
            valuation: v,
        });
    }
    let complete = total.coverage.complete();
    let reference = valuation(&total.cost, &total.revenue, complete);
    let result = if input.model == Model::SeparateEnergy {
        valuation(&total.rounded_cost, &total.rounded_revenue, complete)
    } else {
        let p = slices.first().ok_or(ReportError)?;
        let deficit = if total.net > 0 {
            total.net.clone()
        } else {
            0.into()
        };
        let surplus = if total.net < 0 {
            -total.net.clone()
        } else {
            0.into()
        };
        valuation(
            &(deficit * &p.import_price),
            &(surplus * &p.export_price),
            complete,
        )
    };
    let difference = if input.model == Model::SeparateEnergy && complete {
        Some(finance::money(
            &((&total.rounded_revenue - &total.rounded_cost)
                - (finance::cents(total.revenue.clone()) - finance::cents(total.cost.clone()))),
        ))
    } else {
        None
    };
    let reference = if input.model == Model::PeriodNetting {
        valuation(&0.into(), &0.into(), false)
    } else {
        reference
    };
    Ok(Report {
        model: input.model,
        price_basis: Basis::ExcludingVat,
        price_periods: input.price_periods,
        rounding: if input.model == Model::SeparateEnergy {
            "monthlyLineItemsHalfEven2"
        } else {
            "billingPeriodLineItemsHalfEven2"
        },
        coverage: total.coverage.clone(),
        energy: total.energy(),
        valuation: result,
        whole_period_reference: reference,
        rounding_difference_eur: difference,
        months: month_rows,
        seasons: season_rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(model: Model) -> ReportInput {
        ReportInput {
            from: "2025-01-31".into(),
            to: "2025-02-01".into(),
            model,
            price_basis: Basis::ExcludingVat,
            price_periods: vec![PricePeriod {
                from: "2025-01-31".into(),
                to: "2025-02-01".into(),
                import_price_eur_kwh: "0.005".into(),
                export_price_eur_kwh: "0.005".into(),
            }],
            prices_confirmed: true,
            billing_period_confirmed: true,
        }
    }
    fn data(p: &Slice, i: &str, e: &str) -> SliceData {
        SliceData {
            from: p.from.clone(),
            to: p.to.clone(),
            import_kwh: Some(i.into()),
            export_kwh: Some(e.into()),
            net_kwh: Some(
                (i.parse::<BigDecimal>().unwrap() - e.parse::<BigDecimal>().unwrap())
                    .to_plain_string(),
            ),
            coverage: Coverage {
                expected_intervals: 96,
                import_intervals: 96,
                export_intervals: 96,
                matched_intervals: 96,
                ..Coverage::default()
            },
        }
    }
    #[test]
    fn monthly_rounding_reconciles_every_table_and_explains_reference_difference() {
        let q = input(Model::SeparateEnergy);
        let p = plan(&q).unwrap();
        assert_eq!(p.len(), 2);
        let d = p.iter().map(|p| data(p, "1", "0")).collect();
        let r = build(q, &p, d).unwrap();
        assert_eq!(r.valuation.balance_eur.as_deref(), Some("0.00"));
        assert_eq!(
            r.whole_period_reference.balance_eur.as_deref(),
            Some("-0.01")
        );
        assert_eq!(r.rounding_difference_eur.as_deref(), Some("0.01"));
        assert_eq!(
            r.seasons[0]
                .valuation
                .as_ref()
                .unwrap()
                .balance_eur
                .as_deref(),
            Some("0.00")
        );
    }
    #[test]
    fn netting_is_not_the_sum_of_independent_months() {
        let q = input(Model::PeriodNetting);
        let p = plan(&q).unwrap();
        let d = vec![data(&p[0], "100", "0"), data(&p[1], "0", "100")];
        let r = build(q, &p, d).unwrap();
        assert_eq!(r.valuation.balance_eur.as_deref(), Some("0.00"));
        assert!(r.months.iter().all(|m| m.valuation.is_none()));
        assert!(r.seasons.iter().all(|m| m.valuation.is_none()));
    }
    #[test]
    fn pricing_changes_must_partition_the_range_and_netting_needs_one_confirmed_period() {
        let mut q = input(Model::SeparateEnergy);
        q.price_periods[0].to = "2025-01-31".into();
        assert!(plan(&q).is_err());
        q.price_periods.push(PricePeriod {
            from: "2025-02-01".into(),
            to: "2025-02-01".into(),
            import_price_eur_kwh: "0.20".into(),
            export_price_eur_kwh: "0.10".into(),
        });
        let p = plan(&q).unwrap();
        let d = p.iter().map(|p| data(p, "100", "10")).collect();
        let r = build(q, &p, d).unwrap();
        assert_eq!(r.valuation.balance_eur.as_deref(), Some("-19.45"));
        let mut q = input(Model::PeriodNetting);
        q.billing_period_confirmed = false;
        assert!(plan(&q).is_err());
    }
    #[test]
    fn missing_energy_blocks_totals_but_not_other_complete_months() {
        let q = input(Model::SeparateEnergy);
        let p = plan(&q).unwrap();
        let mut d = vec![data(&p[0], "1", "0"), data(&p[1], "1", "0")];
        d[1].coverage = Coverage {
            expected_intervals: 96,
            ..Coverage::default()
        };
        d[1].import_kwh = None;
        d[1].export_kwh = None;
        d[1].net_kwh = None;
        let r = build(q, &p, d).unwrap();
        assert!(r.valuation.balance_eur.is_none());
        assert_eq!(r.months[0].valuation.as_ref().unwrap().status, "ready");
        assert_eq!(r.months[1].valuation.as_ref().unwrap().status, "incomplete");
    }
    #[test]
    fn invalid_extra_readings_block_currency_even_with_all_intervals_present() {
        let q = input(Model::SeparateEnergy);
        let p = plan(&q).unwrap();
        let mut d: Vec<_> = p.iter().map(|p| data(p, "1", "0")).collect();
        d[0].coverage.invalid_readings = 1;
        let r = build(q, &p, d).unwrap();
        assert_eq!(r.coverage.matched_intervals, r.coverage.expected_intervals);
        assert_eq!(r.valuation.status, "incomplete");
        assert_eq!(r.months[0].valuation.as_ref().unwrap().status, "incomplete");
        assert_eq!(r.months[1].valuation.as_ref().unwrap().status, "ready");
    }

    #[test]
    fn report_rejects_missing_price_slices_and_inconsistent_net_energy() {
        let q = input(Model::PeriodNetting);
        let p = plan(&q).unwrap();
        let data_for_first_month = vec![data(&p[0], "1", "0")];
        assert!(build(q, &p[..1], data_for_first_month).is_err());

        let q = input(Model::PeriodNetting);
        let mut d: Vec<_> = p.iter().map(|p| data(p, "1", "0")).collect();
        d[0].net_kwh = Some("0".into());
        assert!(build(q, &p, d).is_err());
    }
}
