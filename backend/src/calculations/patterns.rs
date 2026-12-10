use super::{
    energy::SeriesAnalysis,
    periods::{self, Period},
};
use bigdecimal::{BigDecimal, RoundingMode};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike, Utc};
use chrono_tz::Europe::Ljubljana;
use serde::Serialize;
use std::collections::BTreeMap;

pub const MAX_DAYS: i64 = 31;
const LOOKBACK_DAYS: i64 = 56;
const MIN_SAMPLES: usize = 4;

#[derive(Debug)]
pub struct PatternError;

fn text(value: BigDecimal) -> String {
    value.normalized().to_plain_string()
}
fn rounded(value: BigDecimal) -> BigDecimal {
    value.with_scale_round(12, RoundingMode::HalfEven)
}
fn divide(a: BigDecimal, b: BigDecimal) -> BigDecimal {
    rounded(a / b)
}
fn number(value: &Option<BigDecimal>) -> Option<String> {
    value.clone().map(text)
}

#[derive(Default)]
struct RawValue {
    expected: usize,
    usable: usize,
    annotated: usize,
    invalid: usize,
    energy: BigDecimal,
}
impl RawValue {
    fn complete(&self) -> bool {
        self.expected > 0 && self.usable == self.expected && self.invalid == 0
    }
    fn power(&self) -> Option<BigDecimal> {
        (self.usable > 0).then(|| &self.energy * 4 / BigDecimal::from(self.usable as u64))
    }
    fn add(&mut self, other: &Self) {
        self.expected += other.expected;
        self.usable += other.usable;
        self.annotated += other.annotated;
        self.invalid += other.invalid;
        self.energy += &other.energy;
    }
}
struct Sample {
    date: NaiveDate,
    power: BigDecimal,
    annotated: usize,
}
#[derive(Default)]
struct Model {
    samples: Vec<Sample>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceValue {
    pub sample_days: usize,
    pub dates: Vec<String>,
    pub annotated_intervals: usize,
    pub median_power_kw: Option<String>,
    pub lower_quartile_kw: Option<String>,
    pub upper_quartile_kw: Option<String>,
    pub lower_fence_kw: Option<String>,
    pub upper_fence_kw: Option<String>,
    pub minimum_deviation_kw: Option<String>,
}
struct Baseline {
    public: ReferenceValue,
    median: Option<BigDecimal>,
    lower: Option<BigDecimal>,
    upper: Option<BigDecimal>,
    deviation: Option<BigDecimal>,
}
impl Model {
    fn finish(mut self) -> Baseline {
        let count = self.samples.len();
        let dates = self.samples.iter().map(|s| s.date.to_string()).collect();
        let annotated = self.samples.iter().map(|s| s.annotated).sum();
        self.samples.sort_by(|a, b| a.power.cmp(&b.power));
        let (median, q1, q3, lower, upper, deviation) = if count >= MIN_SAMPLES {
            let median = if count % 2 == 1 {
                self.samples[count / 2].power.clone()
            } else {
                (&self.samples[count / 2 - 1].power + &self.samples[count / 2].power) / 2
            };
            let q1 = self.samples[count.div_ceil(4) - 1].power.clone();
            let q3 = self.samples[(count * 3).div_ceil(4) - 1].power.clone();
            let margin = (&q3 - &q1) * BigDecimal::from(15) / BigDecimal::from(10);
            let lower = (&q1 - &margin).max(BigDecimal::from(0));
            let upper = &q3 + margin;
            let deviation =
                (&median / BigDecimal::from(4)).max(BigDecimal::from(25) / BigDecimal::from(100));
            (
                Some(median),
                Some(q1),
                Some(q3),
                Some(lower),
                Some(upper),
                Some(deviation),
            )
        } else {
            (None, None, None, None, None, None)
        };
        Baseline {
            public: ReferenceValue {
                sample_days: count,
                dates,
                annotated_intervals: annotated,
                median_power_kw: number(&median),
                lower_quartile_kw: number(&q1),
                upper_quartile_kw: number(&q3),
                lower_fence_kw: number(&lower),
                upper_fence_kw: number(&upper),
                minimum_deviation_kw: number(&deviation),
            },
            median,
            lower,
            upper,
            deviation,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceHour {
    pub hour: usize,
    pub import: ReferenceValue,
    pub export: ReferenceValue,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceProfile {
    pub weekday: usize,
    pub hours: Vec<ReferenceHour>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternValue {
    pub expected_intervals: usize,
    pub usable_intervals: usize,
    pub annotated_intervals: usize,
    pub invalid_readings: usize,
    pub energy_kwh: Option<String>,
    pub average_power_kw: Option<String>,
    pub reference_sample_days: usize,
    pub reference_energy_kwh: Option<String>,
    pub reference_power_kw: Option<String>,
    pub difference_kwh: Option<String>,
    pub difference_power_kw: Option<String>,
    pub percent_change: Option<String>,
    pub percent_unavailable_reason: Option<&'static str>,
    pub status: &'static str,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternHour {
    pub hour: usize,
    pub import: PatternValue,
    pub export: PatternValue,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternDay {
    pub date: String,
    pub weekday: usize,
    pub import: PatternValue,
    pub export: PatternValue,
    pub hours: Vec<PatternHour>,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternCounts {
    pub comparable_hours: usize,
    pub above_hours: usize,
    pub below_hours: usize,
    pub incomplete_hours: usize,
    pub insufficient_history_hours: usize,
    pub nonexistent_hours: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternRun {
    pub from: String,
    pub to: String,
    pub days: usize,
    pub direction: &'static str,
    pub affected_hours: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupValue {
    pub complete_days: usize,
    pub comparable_days: usize,
    pub average_measured_kwh_per_day: Option<String>,
    pub average_reference_kwh_per_day: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternGroup {
    pub kind: &'static str,
    pub selected_days: usize,
    pub import: GroupValue,
    pub export: GroupValue,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternSummary {
    pub import: PatternCounts,
    pub export: PatternCounts,
    pub import_runs: Vec<PatternRun>,
    pub export_runs: Vec<PatternRun>,
}
pub struct PatternAnalysis {
    pub references: Vec<ReferenceProfile>,
    pub days: Vec<PatternDay>,
    pub summary: PatternSummary,
    pub groups: Vec<PatternGroup>,
}

fn value(
    raw: &RawValue,
    reference: Option<BigDecimal>,
    samples: usize,
    baseline: Option<&Baseline>,
) -> PatternValue {
    let power = raw.power();
    let reference_power = reference.as_ref().and_then(|e| {
        (raw.expected > 0).then(|| divide(e * 4, BigDecimal::from(raw.expected as u64)))
    });
    let mut result = PatternValue {
        expected_intervals: raw.expected,
        usable_intervals: raw.usable,
        annotated_intervals: raw.annotated,
        invalid_readings: raw.invalid,
        energy_kwh: (raw.usable > 0).then(|| text(raw.energy.clone())),
        average_power_kw: power.as_ref().map(|p| text(rounded(p.clone()))),
        reference_sample_days: samples,
        reference_energy_kwh: number(&reference),
        reference_power_kw: number(&reference_power),
        difference_kwh: None,
        difference_power_kw: None,
        percent_change: None,
        percent_unavailable_reason: None,
        status: if raw.expected == 0 {
            "nonexistentHour"
        } else if !raw.complete() {
            "incompleteCurrent"
        } else if reference.is_none() {
            "insufficientHistory"
        } else {
            "compared"
        },
    };
    if result.status == "compared" {
        let reference = reference.unwrap();
        let delta = &raw.energy - &reference;
        let power_delta = &delta * 4i32 / BigDecimal::from(raw.expected as u64);
        result.difference_kwh = Some(text(delta.clone()));
        result.difference_power_kw = Some(text(rounded(power_delta.clone())));
        if reference > 0 {
            result.percent_change = Some(text(divide(delta * 100, reference)));
        } else {
            result.percent_unavailable_reason = Some("zeroBaseline");
        }
        if let Some(b) = baseline {
            let current = power.unwrap();
            let magnitude = power_delta.abs();
            result.status = if current > *b.upper.as_ref().unwrap()
                && magnitude >= *b.deviation.as_ref().unwrap()
            {
                "above"
            } else if current < *b.lower.as_ref().unwrap()
                && magnitude >= *b.deviation.as_ref().unwrap()
            {
                "below"
            } else {
                "withinRange"
            };
        }
    }
    result
}
fn hour_value(raw: &RawValue, baseline: &Baseline) -> PatternValue {
    let reference = baseline.median.as_ref().and_then(|m| {
        (raw.expected > 0).then(|| m * BigDecimal::from(raw.expected as u64) / BigDecimal::from(4))
    });
    value(raw, reference, baseline.public.sample_days, Some(baseline))
}
fn day_value(raw: &[&RawValue], models: &[&Baseline]) -> PatternValue {
    let mut total = RawValue::default();
    let mut reference = Some(BigDecimal::from(0));
    let mut samples = usize::MAX;
    for (r, b) in raw.iter().zip(models) {
        total.add(r);
        if r.expected > 0 {
            samples = samples.min(b.public.sample_days);
            if let (Some(sum), Some(m)) = (&mut reference, &b.median) {
                *sum += m * BigDecimal::from(r.expected as u64) / BigDecimal::from(4);
            } else {
                reference = None;
            }
        }
    }
    value(
        &total,
        reference,
        if samples == usize::MAX { 0 } else { samples },
        None,
    )
}
fn counts(days: &[PatternDay], direction: usize) -> PatternCounts {
    let mut counts = PatternCounts::default();
    for day in days {
        for hour in &day.hours {
            let v = if direction == 0 {
                &hour.import
            } else {
                &hour.export
            };
            match v.status {
                "above" => {
                    counts.comparable_hours += 1;
                    counts.above_hours += 1;
                }
                "below" => {
                    counts.comparable_hours += 1;
                    counts.below_hours += 1;
                }
                "withinRange" => counts.comparable_hours += 1,
                "incompleteCurrent" => counts.incomplete_hours += 1,
                "insufficientHistory" => counts.insufficient_history_hours += 1,
                _ => counts.nonexistent_hours += 1,
            }
        }
    }
    counts
}
fn runs(days: &[PatternDay], direction: usize) -> Vec<PatternRun> {
    let mut output = Vec::new();
    let mut run: Option<PatternRun> = None;
    for day in days {
        let v = if direction == 0 {
            &day.import
        } else {
            &day.export
        };
        let above = day
            .hours
            .iter()
            .filter(|h| (if direction == 0 { &h.import } else { &h.export }).status == "above")
            .count();
        let below = day
            .hours
            .iter()
            .filter(|h| (if direction == 0 { &h.import } else { &h.export }).status == "below")
            .count();
        let sign = if v.status != "compared" {
            None
        } else if above >= 3 && below == 0 {
            Some(("above", above))
        } else if below >= 3 && above == 0 {
            Some(("below", below))
        } else {
            None
        };
        match (run.take(), sign) {
            (Some(mut r), Some((s, n))) if r.direction == s => {
                r.to = day.date.clone();
                r.days += 1;
                r.affected_hours += n;
                run = Some(r);
            }
            (previous, next) => {
                if let Some(r) = previous
                    && r.days >= 3
                {
                    output.push(r);
                }
                if let Some((s, n)) = next {
                    run = Some(PatternRun {
                        from: day.date.clone(),
                        to: day.date.clone(),
                        days: 1,
                        direction: s,
                        affected_hours: n,
                    });
                }
            }
        }
    }
    if let Some(r) = run
        && r.days >= 3
    {
        output.push(r);
    }
    output
}
fn groups(days: &[PatternDay]) -> Vec<PatternGroup> {
    (0..2)
        .map(|kind| {
            let selected: Vec<_> = days
                .iter()
                .filter(|d| usize::from(d.weekday >= 6) == kind)
                .collect();
            let group_value = |direction: usize| {
                let values: Vec<_> = selected
                    .iter()
                    .map(|d| if direction == 0 { &d.import } else { &d.export })
                    .collect();
                let compared: Vec<_> = values.iter().filter(|v| v.status == "compared").collect();
                let n = compared.len();
                let sum = |reference: bool| {
                    compared
                        .iter()
                        .map(|v| {
                            (if reference {
                                &v.reference_energy_kwh
                            } else {
                                &v.energy_kwh
                            })
                            .as_ref()
                            .unwrap()
                            .parse::<BigDecimal>()
                            .unwrap()
                        })
                        .sum::<BigDecimal>()
                };
                GroupValue {
                    complete_days: values
                        .iter()
                        .filter(|v| {
                            v.expected_intervals == v.usable_intervals && v.invalid_readings == 0
                        })
                        .count(),
                    comparable_days: n,
                    average_measured_kwh_per_day: (n > 0)
                        .then(|| text(divide(sum(false), BigDecimal::from(n as u64)))),
                    average_reference_kwh_per_day: (n > 0)
                        .then(|| text(divide(sum(true), BigDecimal::from(n as u64)))),
                }
            };
            PatternGroup {
                kind: if kind == 0 { "weekday" } else { "weekend" },
                selected_days: selected.len(),
                import: group_value(0),
                export: group_value(1),
            }
        })
        .collect()
}

pub struct PatternAccumulator {
    pub analysis_period: Period,
    pub history_period: Period,
    pub reference_from: String,
    pub reference_to: String,
    next: DateTime<Utc>,
    data: BTreeMap<NaiveDate, [[RawValue; 2]; 24]>,
}
impl PatternAccumulator {
    pub fn new(from: &str, to: &str) -> Result<Self, PatternError> {
        let first = periods::parse_date(from).map_err(|_| PatternError)?;
        let last = periods::parse_date(to).map_err(|_| PatternError)?;
        if last < first || (last - first).num_days() + 1 > MAX_DAYS {
            return Err(PatternError);
        }
        let reference_first = first
            .checked_sub_signed(Duration::days(LOOKBACK_DAYS))
            .ok_or(PatternError)?;
        let reference_last = first.pred_opt().ok_or(PatternError)?;
        let analysis_period = periods::date_range(from, to).map_err(|_| PatternError)?;
        let history_period =
            periods::date_range(&reference_first.to_string(), to).map_err(|_| PatternError)?;
        if (history_period.end - history_period.start).num_seconds() % 3600 != 0 {
            return Err(PatternError);
        }
        let next = history_period.start;
        Ok(Self {
            analysis_period,
            history_period,
            reference_from: reference_first.to_string(),
            reference_to: reference_last.to_string(),
            next,
            data: BTreeMap::new(),
        })
    }
    pub fn push(
        &mut self,
        start: DateTime<Utc>,
        analyses: [&SeriesAnalysis; 2],
    ) -> Result<(), PatternError> {
        if start != self.next || start >= self.history_period.end {
            return Err(PatternError);
        }
        let local = start.with_timezone(&Ljubljana);
        let day = self.data.entry(local.date_naive()).or_insert_with(|| {
            std::array::from_fn(|_| std::array::from_fn(|_| RawValue::default()))
        });
        for (target, analysis) in day[local.hour() as usize].iter_mut().zip(analyses) {
            let c = &analysis.coverage;
            if c.expected_intervals != 4
                || c.usable_intervals > 4
                || c.annotated_intervals > c.usable_intervals
            {
                return Err(PatternError);
            }
            target.expected += 4;
            target.usable += c.usable_intervals;
            target.annotated += c.annotated_intervals;
            target.invalid += c.invalid_readings;
            if c.usable_intervals > 0 {
                let energy = analysis
                    .available
                    .energy_kwh
                    .as_ref()
                    .ok_or(PatternError)?
                    .parse::<BigDecimal>()
                    .map_err(|_| PatternError)?;
                if energy < 0 {
                    return Err(PatternError);
                }
                target.energy += energy;
            }
        }
        self.next += Duration::hours(1);
        Ok(())
    }
    pub fn finish(self) -> Result<PatternAnalysis, PatternError> {
        if self.next != self.history_period.end {
            return Err(PatternError);
        }
        let first = self
            .analysis_period
            .start
            .with_timezone(&Ljubljana)
            .date_naive();
        let mut models: [[[Model; 2]; 24]; 7] = std::array::from_fn(|_| {
            std::array::from_fn(|_| std::array::from_fn(|_| Model::default()))
        });
        for (date, hours) in &self.data {
            if *date >= first {
                break;
            }
            let weekday = date.weekday().num_days_from_monday() as usize;
            for (hour, values) in hours.iter().enumerate() {
                for (direction, r) in values.iter().enumerate() {
                    if r.complete() {
                        models[weekday][hour][direction].samples.push(Sample {
                            date: *date,
                            power: r.power().unwrap(),
                            annotated: r.annotated,
                        });
                    }
                }
            }
        }
        let models = models.map(|day| day.map(|hour| hour.map(Model::finish)));
        let references = models
            .iter()
            .enumerate()
            .map(|(weekday, hours)| ReferenceProfile {
                weekday: weekday + 1,
                hours: hours
                    .iter()
                    .enumerate()
                    .map(|(hour, b)| ReferenceHour {
                        hour,
                        import: b[0].public.clone(),
                        export: b[1].public.clone(),
                    })
                    .collect(),
            })
            .collect();
        let mut days = Vec::new();
        for (date, hours) in self.data.range(first..) {
            let weekday = date.weekday().num_days_from_monday() as usize;
            let reference = &models[weekday];
            let raw_i: Vec<_> = hours.iter().map(|h| &h[0]).collect();
            let raw_e: Vec<_> = hours.iter().map(|h| &h[1]).collect();
            let refs_i: Vec<_> = reference.iter().map(|h| &h[0]).collect();
            let refs_e: Vec<_> = reference.iter().map(|h| &h[1]).collect();
            days.push(PatternDay {
                date: date.to_string(),
                weekday: weekday + 1,
                import: day_value(&raw_i, &refs_i),
                export: day_value(&raw_e, &refs_e),
                hours: hours
                    .iter()
                    .zip(reference)
                    .enumerate()
                    .map(|(hour, (r, b))| PatternHour {
                        hour,
                        import: hour_value(&r[0], &b[0]),
                        export: hour_value(&r[1], &b[1]),
                    })
                    .collect(),
            });
        }
        let summary = PatternSummary {
            import: counts(&days, 0),
            export: counts(&days, 1),
            import_runs: runs(&days, 0),
            export_runs: runs(&days, 1),
        };
        let groups = groups(&days);
        Ok(PatternAnalysis {
            references,
            days,
            summary,
            groups,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculations::energy::{CalculationWindow, SeriesCalculator, SeriesKind};

    fn report(
        from: &str,
        to: &str,
        spec: impl Fn(DateTime<Utc>, bool, usize) -> (&'static str, usize, bool),
    ) -> PatternAnalysis {
        let mut acc = PatternAccumulator::new(from, to).unwrap();
        let mut time = acc.history_period.start;
        while time < acc.history_period.end {
            let current = time >= acc.analysis_period.start;
            let series: [SeriesCalculator; 2] = std::array::from_fn(|direction| {
                let (energy, count, annotated) = spec(time, current, direction);
                let mut c = SeriesCalculator::new(
                    CalculationWindow::new(time.timestamp(), time.timestamp() + 3600, 900).unwrap(),
                    SeriesKind::Energy,
                );
                for i in 1..=count {
                    c.observe(
                        time.timestamp() + if i > 4 { 1 } else { i as i64 * 900 },
                        &energy.parse().unwrap(),
                        annotated && i == 1,
                    );
                }
                c
            });
            acc.push(time, [&series[0].analysis(), &series[1].analysis()])
                .unwrap();
            time += Duration::hours(1);
        }
        acc.finish().unwrap()
    }

    #[test]
    fn current_period_never_enters_reference_and_runs_require_three_complete_days() {
        let result = report("2026-11-20", "2026-11-23", |time, current, _| {
            let day = time.with_timezone(&Ljubljana).day();
            let hour = time.with_timezone(&Ljubljana).hour();
            (
                if current && day < 23 && hour < 3 {
                    "1"
                } else {
                    "0.25"
                },
                4,
                false,
            )
        });
        let reference = &result.references[4].hours[0].import;
        assert_eq!(reference.sample_days, 8);
        assert_eq!(reference.median_power_kw.as_deref(), Some("1"));
        assert!(reference.dates.iter().all(|d| d.as_str() < "2026-11-20"));
        assert_eq!(
            result.days[0].import.reference_energy_kwh.as_deref(),
            Some("24")
        );
        assert_eq!(result.days[0].import.energy_kwh.as_deref(), Some("33"));
        assert_eq!(result.summary.import.above_hours, 9);
        let run = &result.summary.import_runs[0];
        assert_eq!(run.from, "2026-11-20");
        assert_eq!(run.to, "2026-11-22");
        assert_eq!(run.days, 3);
        assert_eq!(run.affected_hours, 9);
        assert_eq!(result.groups[1].selected_days, 2);
        assert_eq!(result.groups[1].import.comparable_days, 2);
    }

    #[test]
    fn zero_is_comparable_but_missing_data_and_zero_baseline_percent_are_not_invented() {
        let result = report("2026-11-20", "2026-11-20", |_, current, direction| {
            (
                if current && direction == 0 {
                    "0.125"
                } else {
                    "0"
                },
                if direction == 0 { 4 } else { 0 },
                true,
            )
        });
        let current = &result.days[0].hours[0].import;
        assert_eq!(current.status, "above");
        assert_eq!(current.reference_power_kw.as_deref(), Some("0"));
        assert_eq!(current.percent_unavailable_reason, Some("zeroBaseline"));
        assert!(current.percent_change.is_none());
        assert_eq!(result.days[0].hours[0].export.status, "incompleteCurrent");
        assert!(result.days[0].export.energy_kwh.is_none());
        assert_eq!(result.references[4].hours[0].import.annotated_intervals, 8);
        assert_eq!(current.annotated_intervals, 1);
    }

    #[test]
    fn robust_quartiles_and_absolute_relative_limits_are_explicit() {
        let result = report("2026-11-20", "2026-11-20", |time, current, _| {
            let extreme = time.with_timezone(&Ljubljana).date_naive().to_string() == "2026-09-25";
            (
                if current {
                    "0.3125"
                } else if extreme {
                    "25"
                } else {
                    "0.25"
                },
                4,
                false,
            )
        });
        let b = &result.references[4].hours[0].import;
        assert_eq!(b.median_power_kw.as_deref(), Some("1"));
        assert_eq!(b.upper_fence_kw.as_deref(), Some("1"));
        assert_eq!(b.minimum_deviation_kw.as_deref(), Some("0.25"));
        assert_eq!(result.days[0].hours[0].import.status, "above");
        let below = report("2026-11-20", "2026-11-20", |_, current, _| {
            (if current { "0.1875" } else { "0.25" }, 4, false)
        });
        assert_eq!(below.days[0].hours[0].import.status, "below");
        let small = report("2026-11-20", "2026-11-20", |_, current, _| {
            (if current { "0.30" } else { "0.25" }, 4, false)
        });
        assert_eq!(small.days[0].hours[0].import.status, "withinRange");
    }

    #[test]
    fn historical_limits_and_energy_use_unrounded_measurements() {
        let result = report("2026-11-20", "2026-11-20", |time, current, _| {
            let hour = time.with_timezone(&Ljubljana).hour();
            let energy = match (hour, current) {
                (0, true) => "0.31249999999999999999",
                (1, _) => "0.00000000000000000001",
                _ => "0.25",
            };
            (energy, 4, false)
        });
        let hours = &result.days[0].hours;
        assert_eq!(hours[0].import.average_power_kw.as_deref(), Some("1.25"));
        assert_eq!(hours[0].import.status, "withinRange");
        assert_eq!(
            hours[1].import.reference_energy_kwh.as_deref(),
            Some("0.00000000000000000004")
        );
        assert_eq!(hours[1].import.difference_kwh.as_deref(), Some("0"));
        assert_eq!(hours[1].import.percent_change.as_deref(), Some("0"));
    }

    #[test]
    fn incomplete_hours_and_too_few_reference_days_have_no_difference() {
        let result = report("2026-11-20", "2026-11-20", |time, current, _| {
            let recent = time
                .with_timezone(&Ljubljana)
                .date_naive()
                .to_string()
                .as_str()
                >= "2026-10-30";
            let hour = time.with_timezone(&Ljubljana).hour();
            (
                "1",
                if current && hour == 1 {
                    3
                } else if !current && !recent {
                    0
                } else {
                    4
                },
                false,
            )
        });
        assert_eq!(result.days[0].hours[0].import.reference_sample_days, 3);
        assert_eq!(result.days[0].hours[0].import.status, "insufficientHistory");
        assert!(result.days[0].hours[0].import.difference_kwh.is_none());
        assert_eq!(result.days[0].hours[1].import.status, "incompleteCurrent");
        assert!(result.days[0].import.difference_kwh.is_none());
        assert!(result.summary.import_runs.is_empty());
    }

    #[test]
    fn dst_uses_actual_duration_and_one_sample_per_local_day() {
        for (day, intervals, hour_intervals) in [("2026-03-29", 92, 0), ("2026-10-25", 100, 8)] {
            let result = report(day, day, |_, _, _| ("0.25", 4, false));
            let value = &result.days[0].import;
            assert_eq!(value.expected_intervals, intervals);
            assert_eq!(
                value.energy_kwh.as_deref(),
                Some((intervals / 4).to_string().as_str())
            );
            assert_eq!(value.energy_kwh, value.reference_energy_kwh);
            assert_eq!(
                result.days[0].hours[2].import.expected_intervals,
                hour_intervals
            );
            if hour_intervals == 0 {
                assert_eq!(result.days[0].hours[2].import.status, "nonexistentHour");
            }
        }
        let result = report("2026-11-01", "2026-11-01", |_, _, _| ("0.25", 4, false));
        let reference = &result.references[6].hours[2].import;
        assert_eq!(reference.sample_days, 8);
        assert_eq!(
            reference
                .dates
                .iter()
                .filter(|d| d.as_str() == "2026-10-25")
                .count(),
            1
        );
    }

    #[test]
    fn invalid_extra_readings_exclude_reference_and_current_hours_even_with_all_intervals() {
        let result = report("2026-11-20", "2026-11-20", |time, current, _| {
            let older = time
                .with_timezone(&Ljubljana)
                .date_naive()
                .to_string()
                .as_str()
                < "2026-10-23";
            ("0.25", if current || older { 5 } else { 4 }, false)
        });
        let baseline = &result.references[4].hours[0].import;
        assert_eq!(baseline.sample_days, 4);
        assert!(baseline.dates.iter().all(|d| d.as_str() >= "2026-10-23"));
        let hour = &result.days[0].hours[0].import;
        assert_eq!(hour.usable_intervals, 4);
        assert_eq!(hour.invalid_readings, 1);
        assert_eq!(hour.status, "incompleteCurrent");
        assert!(hour.difference_power_kw.is_none());
        assert!(result.days[0].import.difference_kwh.is_none());
    }

    #[test]
    fn decimal_energy_precision_and_unfinished_or_oversized_windows_are_rejected() {
        let result = report("2026-11-20", "2026-11-20", |_, _, _| {
            ("9007199254740993.000000000001", 4, false)
        });
        assert_eq!(
            result.days[0].hours[0].import.energy_kwh.as_deref(),
            Some("36028797018963972.000000000004")
        );
        assert_eq!(
            result.days[0].hours[0]
                .import
                .difference_power_kw
                .as_deref(),
            Some("0")
        );
        assert!(PatternAccumulator::new("2026-11-01", "2026-12-02").is_err());
        assert!(PatternAccumulator::new("2026-11-02", "2026-11-01").is_err());
        assert!(PatternAccumulator::new("2026-02-30", "2026-03-01").is_err());
        assert!(
            PatternAccumulator::new("2026-11-20", "2026-11-20")
                .unwrap()
                .finish()
                .is_err()
        );
    }
}
