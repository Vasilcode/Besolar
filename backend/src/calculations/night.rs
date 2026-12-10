use super::{
    energy::{CalculationWindow, SeriesCalculator, SeriesKind},
    periods::Period,
};
use bigdecimal::{BigDecimal, RoundingMode};
use chrono::{DateTime, Datelike, Duration, LocalResult, NaiveDate, SecondsFormat, TimeZone, Utc};
use chrono_tz::Europe::Ljubljana;
use serde::Serialize;

const STEP: i64 = 900;
const MIN_NIGHTS: usize = 3;
const MIN_INTERVALS: usize = 12;

#[derive(Debug, PartialEq, Eq)]
pub enum NightError {
    InvalidWindow,
    OutOfOrder,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightValue {
    pub expected_intervals: usize,
    pub received_intervals: usize,
    pub usable_intervals: usize,
    pub missing_intervals: usize,
    pub duplicate_intervals: usize,
    pub invalid_readings: usize,
    pub annotated_intervals: usize,
    pub covered_seconds: u64,
    pub coverage_percent: Option<String>,
    pub energy_kwh: Option<String>,
    pub average_power_kw: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightResult {
    pub date: String,
    pub full_start_utc: String,
    pub full_end_utc: String,
    pub start_utc: String,
    pub end_utc: String,
    pub calendar_partial: bool,
    pub expected_full_intervals: usize,
    pub import: NightValue,
    pub export: NightValue,
    pub lower_decile_import_power_kw: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightBaseline {
    pub method: &'static str,
    pub minimum_nights: usize,
    pub minimum_intervals_per_night: usize,
    pub eligible_nights: usize,
    pub annotated_intervals: usize,
    pub estimate_kw: Option<String>,
    pub unavailable_reason: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightSummary {
    pub import: NightValue,
    pub export: NightValue,
    pub whole_nights: usize,
    pub partial_nights: usize,
    pub nonexistent_windows: usize,
    pub baseline: NightBaseline,
}

pub struct NightAnalysis {
    pub summary: NightSummary,
    pub nights: Vec<NightResult>,
}

struct NightWindow {
    date: NaiveDate,
    full_start: DateTime<Utc>,
    full_end: DateTime<Utc>,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

pub struct NightAccumulator {
    windows: Vec<NightWindow>,
    index: usize,
    calculators: Option<[SeriesCalculator; 2]>,
    last_end: Option<i64>,
    nights: Vec<NightResult>,
    totals: [Totals; 2],
    low_powers: Vec<BigDecimal>,
    baseline_annotations: usize,
}

fn decimal(value: BigDecimal) -> String {
    value.normalized().to_plain_string()
}

fn divide(value: BigDecimal, by: BigDecimal) -> String {
    decimal((value / by).with_scale_round(12, RoundingMode::HalfEven))
}

fn iso(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn boundary(date: NaiveDate, hour: u8) -> Result<DateTime<Utc>, NightError> {
    if !(1000..=9999).contains(&date.year()) {
        return Err(NightError::InvalidWindow);
    }
    let mut time = date
        .and_hms_opt(u32::from(hour), 0, 0)
        .ok_or(NightError::InvalidWindow)?;
    for _ in 0..=8 {
        match Ljubljana.from_local_datetime(&time) {
            LocalResult::Single(value) => return Ok(value.with_timezone(&Utc)),
            LocalResult::Ambiguous(a, b) => return Ok(a.min(b).with_timezone(&Utc)),
            LocalResult::None => time += Duration::minutes(15),
        }
    }
    Err(NightError::InvalidWindow)
}

#[derive(Default)]
struct Totals {
    value: NightValue,
    energy: BigDecimal,
}

impl Totals {
    fn add(&mut self, value: &NightValue) {
        self.value.expected_intervals += value.expected_intervals;
        self.value.received_intervals += value.received_intervals;
        self.value.usable_intervals += value.usable_intervals;
        self.value.missing_intervals += value.missing_intervals;
        self.value.duplicate_intervals += value.duplicate_intervals;
        self.value.invalid_readings += value.invalid_readings;
        self.value.annotated_intervals += value.annotated_intervals;
        self.value.covered_seconds += value.covered_seconds;
        if let Some(energy) = &value.energy_kwh {
            self.energy += energy.parse::<BigDecimal>().unwrap();
        }
    }

    fn finish(mut self) -> NightValue {
        if self.value.expected_intervals > 0 {
            self.value.coverage_percent = Some(divide(
                BigDecimal::from(self.value.usable_intervals as u64) * 100,
                BigDecimal::from(self.value.expected_intervals as u64),
            ));
        }
        if self.value.usable_intervals > 0 {
            self.value.average_power_kw = Some(divide(
                &self.energy * 3600,
                BigDecimal::from(self.value.covered_seconds),
            ));
            self.value.energy_kwh = Some(decimal(self.energy));
        }
        self.value
    }
}

fn value(calculator: Option<&SeriesCalculator>) -> NightValue {
    let Some(calculator) = calculator else {
        return NightValue::default();
    };
    let analysis = calculator.analysis();
    let c = analysis.coverage;
    NightValue {
        expected_intervals: c.expected_intervals,
        received_intervals: c.received_intervals,
        usable_intervals: c.usable_intervals,
        missing_intervals: c.missing_intervals,
        duplicate_intervals: c.duplicate_intervals,
        invalid_readings: c.invalid_readings,
        annotated_intervals: c.annotated_intervals,
        covered_seconds: c.covered_seconds,
        coverage_percent: Some(c.usable_percent),
        energy_kwh: analysis.available.energy_kwh,
        average_power_kw: analysis.available.average_power_kw,
    }
}

impl NightAccumulator {
    pub fn new(period: &Period, start_hour: u8, end_hour: u8) -> Result<Self, NightError> {
        if start_hour > 23 || end_hour > 23 || start_hour == end_hour || period.start >= period.end
        {
            return Err(NightError::InvalidWindow);
        }
        let wraps = start_hour > end_hour;
        let first = period.start.with_timezone(&Ljubljana).date_naive();
        let last = (period.end - Duration::seconds(1))
            .with_timezone(&Ljubljana)
            .date_naive();
        if (last - first).num_days() >= crate::calculations::periods::MAX_RANGE_DAYS {
            return Err(NightError::InvalidWindow);
        }
        let mut date = if wraps {
            first.pred_opt().ok_or(NightError::InvalidWindow)?
        } else {
            first
        };
        let mut windows = Vec::new();
        while date <= last {
            let full_start = boundary(date, start_hour)?;
            let end_date = if wraps {
                date.succ_opt().ok_or(NightError::InvalidWindow)?
            } else {
                date
            };
            let full_end = boundary(end_date, end_hour)?;
            let start = full_start.max(period.start);
            let end = full_end.min(period.end);
            if (start < end || (full_start == full_end && start == end && start < period.end))
                && start >= period.start
            {
                if (end - start).num_seconds() % STEP != 0
                    || (full_end - full_start).num_seconds() % STEP != 0
                {
                    return Err(NightError::InvalidWindow);
                }
                windows.push(NightWindow {
                    date,
                    full_start,
                    full_end,
                    start,
                    end,
                });
            }
            date = date.succ_opt().ok_or(NightError::InvalidWindow)?;
        }
        let mut result = Self {
            windows,
            index: 0,
            calculators: None,
            last_end: None,
            nights: Vec::new(),
            totals: [Totals::default(), Totals::default()],
            low_powers: Vec::new(),
            baseline_annotations: 0,
        };
        result.prepare()?;
        Ok(result)
    }

    fn prepare(&mut self) -> Result<(), NightError> {
        self.calculators = match self.windows.get(self.index) {
            Some(w) if w.start < w.end => {
                let window =
                    CalculationWindow::new(w.start.timestamp(), w.end.timestamp(), STEP as u32)
                        .map_err(|_| NightError::InvalidWindow)?;
                Some(std::array::from_fn(|_| {
                    SeriesCalculator::new(window, SeriesKind::Energy)
                }))
            }
            _ => None,
        };
        Ok(())
    }

    pub fn observe(
        &mut self,
        end: i64,
        direction: usize,
        energy_kwh: &BigDecimal,
        annotated: bool,
    ) -> Result<(), NightError> {
        if direction > 1 || self.last_end.is_some_and(|last| end < last) {
            return Err(NightError::OutOfOrder);
        }
        self.last_end = Some(end);
        while self
            .windows
            .get(self.index)
            .is_some_and(|w| end > w.end.timestamp())
        {
            self.finalize_current()?;
        }
        if let Some(w) = self.windows.get(self.index)
            && end > w.start.timestamp()
            && let Some(calculators) = &mut self.calculators
        {
            calculators[direction].observe(end, energy_kwh, annotated);
        }
        Ok(())
    }

    fn finalize_current(&mut self) -> Result<(), NightError> {
        let w = &self.windows[self.index];
        let import = value(self.calculators.as_ref().map(|c| &c[0]));
        let export = value(self.calculators.as_ref().map(|c| &c[1]));
        let partial = w.start != w.full_start || w.end != w.full_end;
        let eligible = !partial
            && import.expected_intervals >= MIN_INTERVALS
            && import.usable_intervals == import.expected_intervals
            && import.invalid_readings == 0;
        let low = if eligible {
            let mut powers: Vec<BigDecimal> = self.calculators.as_ref().unwrap()[0]
                .usable()
                .map(|(_, energy, _)| energy * BigDecimal::from(4))
                .collect();
            powers.sort();
            let low = powers[powers.len().div_ceil(10) - 1].clone();
            self.low_powers.push(low.clone());
            self.baseline_annotations += import.annotated_intervals;
            Some(decimal(low))
        } else {
            None
        };
        self.totals[0].add(&import);
        self.totals[1].add(&export);
        self.nights.push(NightResult {
            date: w.date.to_string(),
            full_start_utc: iso(w.full_start),
            full_end_utc: iso(w.full_end),
            start_utc: iso(w.start),
            end_utc: iso(w.end),
            calendar_partial: partial,
            expected_full_intervals: ((w.full_end - w.full_start).num_seconds() / STEP) as usize,
            import,
            export,
            lower_decile_import_power_kw: low,
        });
        self.index += 1;
        self.prepare()
    }

    pub fn finish(mut self) -> Result<NightAnalysis, NightError> {
        while self.index < self.windows.len() {
            self.finalize_current()?;
        }
        self.low_powers.sort();
        let count = self.low_powers.len();
        let estimate = (count >= MIN_NIGHTS).then(|| {
            if count % 2 == 1 {
                decimal(self.low_powers[count / 2].clone())
            } else {
                decimal((&self.low_powers[count / 2 - 1] + &self.low_powers[count / 2]) / 2)
            }
        });
        let [import, export] = self.totals;
        Ok(NightAnalysis {
            summary: NightSummary {
                import: import.finish(),
                export: export.finish(),
                whole_nights: self
                    .nights
                    .iter()
                    .filter(|n| !n.calendar_partial && n.expected_full_intervals > 0)
                    .count(),
                partial_nights: self.nights.iter().filter(|n| n.calendar_partial).count(),
                nonexistent_windows: self
                    .nights
                    .iter()
                    .filter(|n| n.expected_full_intervals == 0)
                    .count(),
                baseline: NightBaseline {
                    method: "medianNightP10NearestRank",
                    minimum_nights: MIN_NIGHTS,
                    minimum_intervals_per_night: MIN_INTERVALS,
                    eligible_nights: count,
                    annotated_intervals: self.baseline_annotations,
                    estimate_kw: estimate,
                    unavailable_reason: (count < MIN_NIGHTS)
                        .then_some("insufficientCompleteNights"),
                },
            },
            nights: self.nights,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculations::periods::date_range;

    fn filled(from: &str, to: &str, start: u8, end: u8) -> NightAnalysis {
        let period = date_range(from, to).unwrap();
        let mut acc = NightAccumulator::new(&period, start, end).unwrap();
        let mut time = period.start.timestamp() + STEP;
        while time <= period.end.timestamp() {
            acc.observe(time, 0, &BigDecimal::from(1), false).unwrap();
            acc.observe(time, 1, &BigDecimal::from(0), false).unwrap();
            time += STEP;
        }
        acc.finish().unwrap()
    }

    #[test]
    fn clips_calendar_edges_and_uses_end_stamped_intervals() {
        let report = filled("2026-11-20", "2026-11-23", 22, 6);
        assert_eq!(report.nights.len(), 5);
        assert_eq!(report.nights[0].date, "2026-11-19");
        assert_eq!(report.nights[0].import.expected_intervals, 24);
        assert_eq!(report.nights[4].import.expected_intervals, 8);
        assert_eq!(report.summary.import.expected_intervals, 128);
        assert_eq!(report.summary.import.energy_kwh.as_deref(), Some("128"));
        assert_eq!(report.summary.import.average_power_kw.as_deref(), Some("4"));
        assert_eq!(report.summary.export.energy_kwh.as_deref(), Some("0"));
        assert_eq!(report.summary.baseline.eligible_nights, 3);
        assert_eq!(report.summary.baseline.estimate_kw.as_deref(), Some("4"));
        assert!(report.nights[0].lower_decile_import_power_kw.is_none());
        assert_eq!(report.summary.partial_nights, 2);
    }

    #[test]
    fn actual_dst_nights_include_repeated_hours_and_skip_nonexistent_hours() {
        for (from, to, intervals) in [
            ("2026-03-28", "2026-03-29", 28),
            ("2026-10-24", "2026-10-25", 36),
        ] {
            let report = filled(from, to, 22, 6);
            assert_eq!(report.nights[1].import.expected_intervals, intervals);
            assert_eq!(
                report.nights[1].import.energy_kwh.as_deref(),
                Some(intervals.to_string().as_str())
            );
            assert_eq!(
                report.nights[1].import.average_power_kw.as_deref(),
                Some("4")
            );
        }
        let spring = filled("2026-03-29", "2026-03-29", 2, 3);
        assert_eq!(spring.summary.nonexistent_windows, 1);
        assert_eq!(spring.summary.import.expected_intervals, 0);
        assert!(spring.summary.import.energy_kwh.is_none());
        assert!(spring.summary.import.coverage_percent.is_none());
        let autumn = filled("2026-10-25", "2026-10-25", 2, 3);
        assert_eq!(autumn.summary.import.expected_intervals, 8);
        assert_eq!(
            filled("2026-10-25", "2026-10-25", 1, 2)
                .summary
                .import
                .expected_intervals,
            4
        );
    }

    #[test]
    fn robust_low_level_is_median_of_nearest_rank_p10_including_zero() {
        let period = date_range("2026-11-20", "2026-11-23").unwrap();
        let mut acc = NightAccumulator::new(&period, 0, 3).unwrap();
        for day in 0..4 {
            for index in 1..=12 {
                let end = period.start.timestamp() + day * 86400 + index * STEP;
                let energy = if index == 1 {
                    BigDecimal::from(0)
                } else if index == 12 {
                    BigDecimal::from(1000)
                } else {
                    format!("0.{}", day + 1).parse().unwrap()
                };
                acc.observe(end, 0, &energy, day == 0).unwrap();
            }
        }
        let report = acc.finish().unwrap();
        assert_eq!(report.summary.baseline.eligible_nights, 4);
        assert_eq!(report.summary.baseline.estimate_kw.as_deref(), Some("1"));
        assert_eq!(report.summary.baseline.annotated_intervals, 12);
        assert_eq!(
            report.nights[0].lower_decile_import_power_kw.as_deref(),
            Some("0.4")
        );
        assert!(report.summary.export.energy_kwh.is_none());
        let zero = filled("2026-11-20", "2026-11-22", 0, 3);
        assert_eq!(zero.summary.export.energy_kwh.as_deref(), Some("0"));
    }

    #[test]
    fn missing_duplicates_and_invalid_readings_exclude_nights_but_keep_usable_energy() {
        let period = date_range("2026-11-20", "2026-11-22").unwrap();
        let mut acc = NightAccumulator::new(&period, 0, 3).unwrap();
        for day in 0..3 {
            for index in 1..=12 {
                let end = period.start.timestamp() + day * 86400 + index * STEP;
                if day == 0 && index == 1 {
                    continue;
                }
                let value = BigDecimal::from(if day == 1 && index == 1 { -1 } else { 1 });
                acc.observe(end, 0, &value, false).unwrap();
                if day == 2 && index == 1 {
                    acc.observe(end, 0, &value, false).unwrap();
                }
            }
        }
        let report = acc.finish().unwrap();
        assert_eq!(report.summary.import.usable_intervals, 33);
        assert_eq!(report.summary.import.missing_intervals, 1);
        assert_eq!(report.summary.import.duplicate_intervals, 1);
        assert_eq!(report.summary.import.invalid_readings, 1);
        assert_eq!(report.summary.import.average_power_kw.as_deref(), Some("4"));
        assert_eq!(report.summary.baseline.eligible_nights, 0);
        assert!(report.summary.baseline.estimate_kw.is_none());
        assert_eq!(
            report.summary.baseline.unavailable_reason,
            Some("insufficientCompleteNights")
        );
    }

    #[test]
    fn summary_weights_covered_hours_and_excludes_daytime() {
        let period = date_range("2026-11-20", "2026-11-20").unwrap();
        let mut acc = NightAccumulator::new(&period, 22, 6).unwrap();
        for index in 1..=96 {
            let energy = if index <= 24 {
                "0.25"
            } else if index > 88 {
                "0.75"
            } else {
                "1000"
            };
            acc.observe(
                period.start.timestamp() + index * STEP,
                0,
                &energy.parse().unwrap(),
                false,
            )
            .unwrap();
        }
        let report = acc.finish().unwrap();
        assert_eq!(report.summary.import.energy_kwh.as_deref(), Some("12"));
        assert_eq!(
            report.summary.import.average_power_kw.as_deref(),
            Some("1.5")
        );
        assert_eq!(
            report.nights[0].import.average_power_kw.as_deref(),
            Some("1")
        );
        assert_eq!(
            report.nights[1].import.average_power_kw.as_deref(),
            Some("3")
        );
    }

    #[test]
    fn zero_baseline_and_large_decimal_energy_survive_without_floats() {
        for (energy, expected) in [
            ("0", "0"),
            (
                "9007199254740993.000000000001",
                "36028797018963972.000000000004",
            ),
        ] {
            let period = date_range("2026-11-20", "2026-11-22").unwrap();
            let mut acc = NightAccumulator::new(&period, 0, 3).unwrap();
            for day in 0..3 {
                for index in 1..=12 {
                    acc.observe(
                        period.start.timestamp() + day * 86400 + index * STEP,
                        0,
                        &energy.parse().unwrap(),
                        false,
                    )
                    .unwrap();
                }
            }
            let report = acc.finish().unwrap();
            assert_eq!(
                report.summary.baseline.estimate_kw.as_deref(),
                Some(expected)
            );
            assert_eq!(
                report.nights[0].lower_decile_import_power_kw.as_deref(),
                Some(expected)
            );
        }
    }

    #[test]
    fn even_number_of_nights_keeps_exact_median() {
        let period = date_range("2026-11-20", "2026-11-23").unwrap();
        let mut acc = NightAccumulator::new(&period, 0, 3).unwrap();
        for (day, energy) in [
            "0",
            "0.00000000000000000001",
            "0.00000000000000000002",
            "0.00000000000000000003",
        ]
        .into_iter()
        .enumerate()
        {
            for index in 1..=12 {
                acc.observe(
                    period.start.timestamp() + day as i64 * 86400 + index * STEP,
                    0,
                    &energy.parse().unwrap(),
                    false,
                )
                .unwrap();
            }
        }
        let report = acc.finish().unwrap();
        assert_eq!(report.summary.baseline.eligible_nights, 4);
        assert_eq!(
            report.summary.baseline.estimate_kw.as_deref(),
            Some("0.00000000000000000006")
        );
    }

    #[test]
    fn short_windows_and_empty_data_do_not_invent_baselines() {
        let short = filled("2026-11-20", "2026-11-23", 1, 3);
        assert_eq!(short.summary.baseline.eligible_nights, 0);
        let period = date_range("2026-11-20", "2026-11-23").unwrap();
        let empty = NightAccumulator::new(&period, 22, 6)
            .unwrap()
            .finish()
            .unwrap();
        assert_eq!(empty.summary.import.missing_intervals, 128);
        assert!(empty.summary.import.energy_kwh.is_none());
        assert_eq!(empty.summary.import.coverage_percent.as_deref(), Some("0"));
        assert!(NightAccumulator::new(&period, 24, 6).is_err());
        assert!(NightAccumulator::new(&period, 6, 6).is_err());
        let mut acc = NightAccumulator::new(&period, 0, 3).unwrap();
        acc.observe(
            period.start.timestamp() + 1800,
            0,
            &BigDecimal::from(1),
            false,
        )
        .unwrap();
        assert_eq!(
            acc.observe(
                period.start.timestamp() + 900,
                0,
                &BigDecimal::from(1),
                false
            ),
            Err(NightError::OutOfOrder)
        );
    }
}
