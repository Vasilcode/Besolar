use super::energy::{
    CalculationError, CalculationWindow, SeriesAnalysis, SeriesCalculator, SeriesKind, SeriesRollup,
};
use bigdecimal::{BigDecimal, RoundingMode};
use chrono::{DateTime, SecondsFormat};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationPoint {
    pub power_kw: String,
    pub at_or_above_intervals: usize,
    pub hours: String,
    pub percent: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThresholdResult {
    pub power_kw: String,
    pub above_intervals: usize,
    pub above_hours: Option<String>,
    pub above_percent: Option<String>,
    pub energy_kwh: Option<String>,
    pub runs: ThresholdRuns,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationSeries {
    pub direction: &'static str,
    pub analysis: SeriesAnalysis,
    pub source_level_count: usize,
    pub sampled: bool,
    pub points: Vec<DurationPoint>,
    pub threshold: ThresholdResult,
    pub peaks: PeakList,
}
const PEAK_LIMIT: usize = 20;
const RUN_LIMIT: usize = 50;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeakInterval {
    pub start_utc: String,
    pub end_utc: String,
    pub energy_kwh: String,
    pub power_kw: String,
    pub annotated: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeakList {
    pub limit: usize,
    pub truncated: bool,
    pub maximum_occurrences: usize,
    pub items: Vec<PeakInterval>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThresholdRun {
    pub start_utc: String,
    pub end_utc: String,
    pub intervals: usize,
    pub hours: String,
    pub energy_kwh: String,
    pub maximum_power_kw: String,
    pub peak_interval_end_utc: String,
    pub annotated_intervals: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThresholdRuns {
    pub limit: usize,
    pub total: usize,
    pub truncated: bool,
    pub longest: Option<ThresholdRun>,
    pub items: Vec<ThresholdRun>,
}
#[derive(Clone)]
struct Run {
    start: i64,
    end: i64,
    intervals: usize,
    energy: BigDecimal,
    maximum: BigDecimal,
    peak_end: i64,
    annotated: usize,
}
impl Run {
    fn public(&self) -> ThresholdRun {
        ThresholdRun {
            start_utc: timestamp(self.start),
            end_utc: timestamp(self.end),
            intervals: self.intervals,
            hours: hours(self.intervals),
            energy_kwh: decimal(self.energy.clone()),
            maximum_power_kw: decimal(self.maximum.clone()),
            peak_interval_end_utc: timestamp(self.peak_end),
            annotated_intervals: self.annotated,
        }
    }
}
fn timestamp(value: i64) -> String {
    DateTime::from_timestamp(value, 0)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}
pub struct DurationAccumulator {
    rollup: SeriesRollup,
    levels: BTreeMap<BigDecimal, usize>,
    threshold: BigDecimal,
    peaks: BTreeMap<(Reverse<BigDecimal>, i64), bool>,
    active: Option<Run>,
    runs: Vec<ThresholdRun>,
    run_count: usize,
    longest: Option<Run>,
    above_energy: BigDecimal,
}
fn decimal(value: BigDecimal) -> String {
    value.normalized().to_plain_string()
}
fn percent(count: usize, total: usize) -> String {
    decimal(
        (BigDecimal::from(count as u64) * BigDecimal::from(100) / BigDecimal::from(total as u64))
            .with_scale_round(12, RoundingMode::HalfEven),
    )
}
fn hours(count: usize) -> String {
    decimal(BigDecimal::from(count as u64) / BigDecimal::from(4))
}
impl DurationAccumulator {
    pub fn new(window: CalculationWindow, threshold: BigDecimal) -> Result<Self, CalculationError> {
        if window.interval_seconds() != 900 || threshold < 0 {
            return Err(CalculationError::InvalidWindow);
        }
        Ok(Self {
            rollup: SeriesRollup::new(window, SeriesKind::Energy),
            levels: BTreeMap::new(),
            threshold,
            peaks: BTreeMap::new(),
            active: None,
            runs: Vec::new(),
            run_count: 0,
            longest: None,
            above_energy: BigDecimal::from(0),
        })
    }
    pub fn push(&mut self, calculator: &SeriesCalculator) -> Result<(), CalculationError> {
        self.rollup.push(calculator)?;
        for (end, energy, annotated) in calculator.usable() {
            let power = energy * BigDecimal::from(4);
            *self.levels.entry(power.clone()).or_default() += 1;
            self.peaks.insert((Reverse(energy.clone()), end), annotated);
            if self.peaks.len() > PEAK_LIMIT {
                self.peaks.pop_last();
            }
            if self.active.as_ref().is_some_and(|run| run.end + 900 != end)
                || power <= self.threshold
            {
                self.close_run();
            }
            if power > self.threshold {
                self.above_energy += energy;
                if let Some(run) = &mut self.active {
                    run.end = end;
                    run.intervals += 1;
                    run.energy += energy;
                    run.annotated += usize::from(annotated);
                    if power > run.maximum {
                        run.maximum = power;
                        run.peak_end = end;
                    }
                } else {
                    self.active = Some(Run {
                        start: end - 900,
                        end,
                        intervals: 1,
                        energy: energy.clone(),
                        maximum: power,
                        peak_end: end,
                        annotated: usize::from(annotated),
                    });
                }
            }
        }
        Ok(())
    }
    fn close_run(&mut self) {
        if let Some(run) = self.active.take() {
            self.run_count += 1;
            if self.runs.len() < RUN_LIMIT {
                self.runs.push(run.public());
            }
            if self.longest.as_ref().is_none_or(|previous| {
                run.intervals > previous.intervals
                    || run.intervals == previous.intervals && run.maximum > previous.maximum
            }) {
                self.longest = Some(run);
            }
        }
    }
    pub fn finish(mut self, direction: &'static str) -> Result<DurationSeries, CalculationError> {
        self.close_run();
        let analysis = self.rollup.finish()?;
        let total = analysis.coverage.usable_intervals;
        let above = self
            .levels
            .iter()
            .filter(|(power, _)| *power > &self.threshold)
            .map(|(_, n)| *n)
            .sum();
        let maximum_occurrences = self.levels.last_key_value().map_or(0, |(_, count)| *count);
        let length = self.levels.len();
        let stride = length.saturating_sub(1).div_ceil(255).max(1);
        let mut points = Vec::with_capacity(length.min(257));
        let mut cumulative = 0;
        for (index, (power, count)) in self.levels.into_iter().rev().enumerate() {
            cumulative += count;
            if index % stride == 0 || index + 1 == length {
                points.push(DurationPoint {
                    power_kw: decimal(power),
                    at_or_above_intervals: cumulative,
                    hours: hours(cumulative),
                    percent: percent(cumulative, total),
                });
            }
        }
        Ok(DurationSeries {
            direction,
            analysis,
            source_level_count: length,
            sampled: stride > 1,
            points,
            threshold: ThresholdResult {
                power_kw: decimal(self.threshold),
                above_intervals: above,
                above_hours: (total > 0).then(|| hours(above)),
                above_percent: (total > 0).then(|| percent(above, total)),
                energy_kwh: (total > 0).then(|| decimal(self.above_energy)),
                runs: ThresholdRuns {
                    limit: RUN_LIMIT,
                    total: self.run_count,
                    truncated: self.run_count > RUN_LIMIT,
                    longest: self.longest.map(|run| run.public()),
                    items: self.runs,
                },
            },
            peaks: PeakList {
                limit: PEAK_LIMIT,
                truncated: total > PEAK_LIMIT,
                maximum_occurrences,
                items: self
                    .peaks
                    .into_iter()
                    .map(|((Reverse(energy), end), annotated)| PeakInterval {
                        start_utc: timestamp(end - 900),
                        end_utc: timestamp(end),
                        power_kw: decimal(&energy * 4),
                        energy_kwh: decimal(energy),
                        annotated,
                    })
                    .collect(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn calculator(start: i64, count: i64, values: &[(i64, &str, bool)]) -> SeriesCalculator {
        let mut c = SeriesCalculator::new(
            CalculationWindow::new(start, start + count * 900, 900).unwrap(),
            SeriesKind::Energy,
        );
        for &(end, value, flag) in values {
            c.observe(end, &value.parse().unwrap(), flag);
        }
        c
    }
    #[test]
    fn exact_ties_strict_threshold_zero_missing_duplicates_and_flags() {
        let w = CalculationWindow::new(0, 7200, 900).unwrap();
        let mut d = DurationAccumulator::new(w, 4.into()).unwrap();
        let c = calculator(
            0,
            8,
            &[
                (900, "2", true),
                (1800, "1", false),
                (2700, "1", false),
                (3600, "0", false),
                (4500, "-1", true),
                (5400, "9", false),
                (5400, "9", false),
            ],
        );
        d.push(&c).unwrap();
        let s = d.finish("import").unwrap();
        assert_eq!(s.analysis.coverage.usable_intervals, 4);
        assert_eq!(s.analysis.coverage.annotated_intervals, 1);
        assert_eq!(
            s.points
                .iter()
                .map(|p| p.power_kw.as_str())
                .collect::<Vec<_>>(),
            ["8", "4", "0"]
        );
        assert_eq!(s.points[1].at_or_above_intervals, 3);
        assert_eq!(s.points[1].percent, "75");
        assert_eq!(s.threshold.above_intervals, 1);
        assert_eq!(s.threshold.above_hours.as_deref(), Some("0.25"));
        assert_eq!(s.threshold.above_percent.as_deref(), Some("25"));
    }
    #[test]
    fn empty_is_not_zero_and_precision_survives() {
        let w = CalculationWindow::new(0, 900, 900).unwrap();
        let mut d = DurationAccumulator::new(w, 0.into()).unwrap();
        d.push(&calculator(0, 1, &[])).unwrap();
        let s = d.finish("export").unwrap();
        assert!(s.points.is_empty());
        assert!(s.threshold.above_hours.is_none());
        let mut d = DurationAccumulator::new(w, 0.into()).unwrap();
        d.push(&calculator(
            0,
            1,
            &[(900, "9007199254740993.00000000000000000001", false)],
        ))
        .unwrap();
        let s = d.finish("import").unwrap();
        assert_eq!(
            s.points[0].power_kw,
            "36028797018963972.00000000000000000004"
        );
    }
    #[test]
    fn sampled_points_are_bounded_but_threshold_counts_remain_exact() {
        let w = CalculationWindow::new(0, 900000, 900).unwrap();
        let mut c = SeriesCalculator::new(w, SeriesKind::Energy);
        for i in 1..=1000 {
            c.observe(i * 900, &BigDecimal::from(i), false);
        }
        let mut d = DurationAccumulator::new(w, 2000.into()).unwrap();
        d.push(&c).unwrap();
        let s = d.finish("import").unwrap();
        assert!(s.sampled);
        assert!(s.points.len() <= 257);
        assert_eq!(s.points.last().unwrap().percent, "100");
        assert_eq!(s.threshold.above_intervals, 500);
        assert_eq!(s.points.first().unwrap().power_kw, "4000");
    }

    #[test]
    fn runs_cross_buckets_but_not_gaps_duplicates_invalids_or_equal_threshold() {
        let w = CalculationWindow::new(0, 10800, 900).unwrap();
        let mut d = DurationAccumulator::new(w, 4.into()).unwrap();
        for (start, values) in [
            (
                0,
                vec![(900, "2", true), (1800, "3", false), (3600, "2", false)],
            ),
            (
                3600,
                vec![
                    (4500, "2", false),
                    (5400, "1", false),
                    (6300, "2", false),
                    (6300, "2", false),
                    (7200, "-2", false),
                ],
            ),
            (
                7200,
                vec![
                    (8100, "0", false),
                    (9000, "2", false),
                    (9900, "4", true),
                    (10800, "2", false),
                ],
            ),
        ] {
            d.push(&calculator(start, 4, &values)).unwrap();
        }
        let s = d.finish("import").unwrap();
        assert_eq!(s.threshold.above_intervals, 7);
        assert_eq!(s.threshold.energy_kwh.as_deref(), Some("17"));
        assert_eq!(s.threshold.runs.total, 3);
        assert_eq!(
            s.threshold
                .runs
                .items
                .iter()
                .map(|r| r.intervals)
                .collect::<Vec<_>>(),
            [2, 2, 3]
        );
        assert_eq!(s.threshold.runs.items[1].start_utc, timestamp(2700));
        assert_eq!(s.threshold.runs.items[1].end_utc, timestamp(4500));
        let longest = s.threshold.runs.longest.unwrap();
        assert_eq!(longest.hours, "0.75");
        assert_eq!(longest.maximum_power_kw, "16");
        assert_eq!(longest.peak_interval_end_utc, timestamp(9900));
        assert_eq!(longest.annotated_intervals, 1);
        assert_eq!(s.peaks.items.len(), 9);
        assert_eq!(s.peaks.items[0].end_utc, timestamp(9900));
        assert!(s.peaks.items[0].annotated);
    }

    #[test]
    fn bounded_lists_retain_true_longest_run_and_all_counts() {
        let w = CalculationWindow::new(0, 240 * 900, 900).unwrap();
        let mut c = SeriesCalculator::new(w, SeriesKind::Energy);
        for i in 1..=240 {
            c.observe(
                i * 900,
                &BigDecimal::from(if i > 120 || i % 2 == 1 { 2 } else { 0 }),
                false,
            );
        }
        let mut d = DurationAccumulator::new(w, 4.into()).unwrap();
        d.push(&c).unwrap();
        let s = d.finish("import").unwrap();
        assert_eq!(s.threshold.runs.total, 61);
        assert!(s.threshold.runs.truncated);
        assert_eq!(s.threshold.runs.items.len(), 50);
        assert_eq!(s.threshold.runs.longest.unwrap().intervals, 120);
        assert_eq!(s.threshold.above_intervals, 180);
        assert_eq!(s.peaks.maximum_occurrences, 180);
        assert_eq!(s.peaks.items.len(), 20);
        assert!(s.peaks.truncated);
        assert_eq!(s.peaks.items[0].end_utc, timestamp(900));
        assert_eq!(s.peaks.items[19].end_utc, timestamp(39 * 900));
    }

    #[test]
    fn peak_ordering_preserves_decimal_precision_and_earliest_ties() {
        let w = CalculationWindow::new(0, 3600, 900).unwrap();
        let c = calculator(
            0,
            4,
            &[
                (900, "9007199254740993.00000000000000000001", false),
                (1800, "9007199254740993.00000000000000000002", true),
                (2700, "9007199254740993.00000000000000000002", false),
                (3600, "0", false),
            ],
        );
        let mut d = DurationAccumulator::new(w, 0.into()).unwrap();
        d.push(&c).unwrap();
        let s = d.finish("import").unwrap();
        assert_eq!(s.peaks.maximum_occurrences, 2);
        assert_eq!(
            s.peaks
                .items
                .iter()
                .map(|p| p.end_utc.clone())
                .collect::<Vec<_>>(),
            [
                timestamp(1800),
                timestamp(2700),
                timestamp(900),
                timestamp(3600)
            ]
        );
        assert_eq!(
            s.peaks.items[0].power_kw,
            "36028797018963972.00000000000000000008"
        );
        assert_eq!(
            s.threshold.runs.longest.unwrap().peak_interval_end_utc,
            timestamp(1800)
        );
        let w = CalculationWindow::new(0, 4500, 900).unwrap();
        let mut d = DurationAccumulator::new(w, 4.into()).unwrap();
        d.push(&calculator(
            0,
            5,
            &[
                (900, "2", false),
                (1800, "0", false),
                (2700, "3", false),
                (3600, "0", false),
                (4500, "3", false),
            ],
        ))
        .unwrap();
        assert_eq!(
            d.finish("import")
                .unwrap()
                .threshold
                .runs
                .longest
                .unwrap()
                .peak_interval_end_utc,
            timestamp(2700)
        );
    }

    #[test]
    fn empty_and_zero_have_different_threshold_and_peak_results() {
        for zero in [false, true] {
            let w = CalculationWindow::new(0, 900, 900).unwrap();
            let mut d = DurationAccumulator::new(w, 0.into()).unwrap();
            d.push(&calculator(
                0,
                1,
                if zero { &[(900, "0", true)] } else { &[] },
            ))
            .unwrap();
            let s = d.finish("export").unwrap();
            assert_eq!(s.threshold.energy_kwh.as_deref(), zero.then_some("0"));
            assert_eq!(s.peaks.maximum_occurrences, usize::from(zero));
            assert_eq!(s.peaks.items.len(), usize::from(zero));
            assert_eq!(s.threshold.runs.total, 0);
            assert!(s.threshold.runs.longest.is_none());
        }
    }

    #[test]
    fn dst_uses_real_duration_and_keeps_repeated_intervals_distinct() {
        for (date, count) in [("2026-03-29", 92), ("2026-10-25", 100)] {
            let p = crate::calculations::periods::date_range(date, date).unwrap();
            let start = p.start.timestamp();
            let w = CalculationWindow::new(start, p.end.timestamp(), 900).unwrap();
            let mut c = SeriesCalculator::new(w, SeriesKind::Energy);
            for i in 1..=count {
                c.observe(start + i * 900, &2.into(), false);
            }
            let mut d = DurationAccumulator::new(w, 4.into()).unwrap();
            d.push(&c).unwrap();
            let s = d.finish("import").unwrap();
            assert_eq!(s.threshold.above_intervals, count as usize);
            assert_eq!(s.threshold.above_hours, Some((count / 4).to_string()));
            let run = s.threshold.runs.longest.unwrap();
            assert_eq!(run.start_utc, timestamp(start));
            assert_eq!(run.end_utc, timestamp(p.end.timestamp()));
            assert_eq!(s.peaks.maximum_occurrences, count as usize);
            assert_eq!(s.peaks.items[0].end_utc, timestamp(start + 900));
        }
    }

    #[test]
    fn rejects_negative_threshold_wrong_interval_and_unfinished_window() {
        assert!(
            DurationAccumulator::new(CalculationWindow::new(0, 900, 900).unwrap(), (-1).into())
                .is_err()
        );
        assert!(
            DurationAccumulator::new(CalculationWindow::new(0, 3600, 3600).unwrap(), 0.into())
                .is_err()
        );
        assert!(
            DurationAccumulator::new(CalculationWindow::new(0, 3600, 900).unwrap(), 0.into())
                .unwrap()
                .finish("import")
                .is_err()
        );
        let mut d =
            DurationAccumulator::new(CalculationWindow::new(0, 3600, 900).unwrap(), 0.into())
                .unwrap();
        assert!(d.push(&calculator(900, 3, &[])).is_err());
    }
}
