use bigdecimal::BigDecimal;
use serde::Serialize;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementSummary {
    pub count: usize,
    pub quality_flag_count: usize,
    pub maximum: Option<String>,
}

#[derive(Default)]
pub struct SeriesStatistics {
    count: usize,
    quality_flag_count: usize,
    maximum: Option<BigDecimal>,
}

impl SeriesStatistics {
    pub fn observe(&mut self, value: &BigDecimal, has_quality_flags: bool) {
        self.count += 1;
        self.quality_flag_count += usize::from(has_quality_flags);
        if self.maximum.as_ref().is_none_or(|maximum| value > maximum) {
            self.maximum = Some(value.clone());
        }
    }

    pub fn into_summary(self) -> MeasurementSummary {
        MeasurementSummary {
            count: self.count,
            quality_flag_count: self.quality_flag_count,
            maximum: self
                .maximum
                .map(|value| value.normalized().to_plain_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximum_preserves_precision_beyond_floating_point() {
        let mut stats = SeriesStatistics::default();
        for (value, flagged) in [
            ("9007199254740992.00000000000000000001", false),
            ("9007199254740992.00000000000000000002", true),
        ] {
            stats.observe(&value.parse().unwrap(), flagged);
        }
        let summary = stats.into_summary();
        assert_eq!(summary.count, 2);
        assert_eq!(summary.quality_flag_count, 1);
        assert_eq!(
            summary.maximum.as_deref(),
            Some("9007199254740992.00000000000000000002")
        );
    }

    #[test]
    fn negative_values_and_zero_are_real_measurements() {
        let mut stats = SeriesStatistics::default();
        stats.observe(&"-3.25".parse().unwrap(), false);
        assert_eq!(stats.maximum.as_ref().unwrap().to_plain_string(), "-3.25");
        stats.observe(&"0.0000".parse().unwrap(), false);
        assert_eq!(stats.into_summary().maximum.as_deref(), Some("0"));
    }

    #[test]
    fn empty_series_has_no_invented_maximum() {
        let summary = SeriesStatistics::default().into_summary();
        assert_eq!(summary.count, 0);
        assert_eq!(summary.quality_flag_count, 0);
        assert!(summary.maximum.is_none());
    }
}

use bigdecimal::RoundingMode;
use chrono::{DateTime, SecondsFormat};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SeriesKind {
    Energy,
    AveragePower,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CalculationWindow {
    start: i64,
    end: i64,
    interval_seconds: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CalculationError {
    InvalidWindow,
    IncompatibleSeries,
}

impl CalculationWindow {
    pub fn new(start: i64, end: i64, interval_seconds: u32) -> Result<Self, CalculationError> {
        let duration = end
            .checked_sub(start)
            .ok_or(CalculationError::InvalidWindow)?;
        if interval_seconds == 0
            || duration <= 0
            || duration % i64::from(interval_seconds) != 0
            || DateTime::from_timestamp(start, 0).is_none()
            || DateTime::from_timestamp(end, 0).is_none()
            || usize::try_from(duration / i64::from(interval_seconds)).is_err()
        {
            return Err(CalculationError::InvalidWindow);
        }
        Ok(Self {
            start,
            end,
            interval_seconds,
        })
    }
    pub(crate) fn interval_seconds(self) -> u32 {
        self.interval_seconds
    }
    fn expected(self) -> usize {
        ((self.end - self.start) / i64::from(self.interval_seconds)) as usize
    }
    fn accepts(self, end: i64) -> bool {
        end > self.start
            && end <= self.end
            && (end - self.start) % i64::from(self.interval_seconds) == 0
    }
}

struct Sample {
    value: Option<BigDecimal>,
    annotated: bool,
    occurrences: usize,
}

pub struct SeriesCalculator {
    window: CalculationWindow,
    kind: SeriesKind,
    readings: BTreeMap<i64, Sample>,
    invalid_readings: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub expected_intervals: usize,
    pub received_intervals: usize,
    pub usable_intervals: usize,
    pub missing_intervals: usize,
    pub duplicate_intervals: usize,
    pub invalid_readings: usize,
    pub annotated_intervals: usize,
    pub unannotated_intervals: usize,
    pub covered_seconds: u64,
    pub received_percent: String,
    pub usable_percent: String,
    pub status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculatedValues {
    pub interval_count: usize,
    pub energy_kwh: Option<String>,
    pub average_power_kw: Option<String>,
    pub maximum_power_kw: Option<String>,
    pub peak_interval_end_utc: Option<String>,
    #[serde(skip)]
    exact_energy_kwh: Option<BigDecimal>,
}

impl CalculatedValues {
    pub fn exact_energy_kwh(&self) -> Option<&BigDecimal> {
        self.exact_energy_kwh.as_ref()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesAnalysis {
    pub value_basis: &'static str,
    pub quality_status: &'static str,
    pub division_decimal_places: u32,
    pub coverage: Coverage,
    pub available: CalculatedValues,
    pub unannotated: CalculatedValues,
}

fn decimal(value: BigDecimal) -> String {
    value.normalized().to_plain_string()
}
fn divided(numerator: BigDecimal, denominator: BigDecimal) -> String {
    decimal((numerator / denominator).with_scale_round(12, RoundingMode::HalfEven))
}
fn percent(count: usize, total: usize) -> String {
    divided(
        BigDecimal::from(count as u64) * BigDecimal::from(100),
        BigDecimal::from(total as u64),
    )
}
fn timestamp(value: i64) -> String {
    DateTime::from_timestamp(value, 0)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[derive(Default)]
struct Accumulator {
    count: usize,
    sum: BigDecimal,
    peak: Option<(i64, BigDecimal)>,
}

impl Accumulator {
    fn add(&mut self, end: i64, value: &BigDecimal) {
        self.count += 1;
        self.sum += value;
        if self
            .peak
            .as_ref()
            .is_none_or(|(_, maximum)| value > maximum)
        {
            self.peak = Some((end, value.clone()));
        }
    }
    fn finish(self, kind: SeriesKind, interval_seconds: u32) -> CalculatedValues {
        if self.count == 0 {
            return CalculatedValues {
                interval_count: 0,
                energy_kwh: None,
                average_power_kw: None,
                maximum_power_kw: None,
                peak_interval_end_utc: None,
                exact_energy_kwh: None,
            };
        }
        let power = |value: BigDecimal| match kind {
            SeriesKind::Energy if 3600 % interval_seconds == 0 => {
                decimal(value * BigDecimal::from(3600 / interval_seconds))
            }
            SeriesKind::Energy => divided(
                value * BigDecimal::from(3600),
                BigDecimal::from(interval_seconds),
            ),
            SeriesKind::AveragePower => decimal(value),
        };
        let average = match kind {
            SeriesKind::Energy => divided(
                &self.sum * BigDecimal::from(3600),
                BigDecimal::from(self.count as u64) * BigDecimal::from(interval_seconds),
            ),
            SeriesKind::AveragePower => {
                divided(self.sum.clone(), BigDecimal::from(self.count as u64))
            }
        };
        let (end, maximum) = self.peak.unwrap();
        let exact_energy_kwh = (kind == SeriesKind::Energy).then(|| self.sum.clone());
        CalculatedValues {
            interval_count: self.count,
            energy_kwh: (kind == SeriesKind::Energy).then(|| decimal(self.sum)),
            average_power_kw: Some(average),
            maximum_power_kw: Some(power(maximum)),
            peak_interval_end_utc: Some(timestamp(end)),
            exact_energy_kwh,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum IntervalCondition {
    Missing,
    Duplicate,
    Invalid,
    Annotated,
    Usable,
}

impl SeriesCalculator {
    pub fn new(window: CalculationWindow, kind: SeriesKind) -> Self {
        Self {
            window,
            kind,
            readings: BTreeMap::new(),
            invalid_readings: 0,
        }
    }
    pub fn observe(&mut self, end: i64, value: &BigDecimal, annotated: bool) {
        if !self.window.accepts(end) || DateTime::from_timestamp(end, 0).is_none() {
            self.invalid_readings += 1;
            return;
        }
        let valid = value >= &BigDecimal::from(0);
        if !valid {
            self.invalid_readings += 1;
        }
        self.readings
            .entry(end)
            .and_modify(|sample| {
                sample.occurrences += 1;
                sample.value = None;
                sample.annotated |= annotated;
            })
            .or_insert_with(|| Sample {
                value: valid.then(|| value.clone()),
                annotated,
                occurrences: 1,
            });
    }
    pub(crate) fn usable(&self) -> impl Iterator<Item = (i64, &BigDecimal, bool)> {
        self.readings.iter().filter_map(|(&end, sample)| {
            sample
                .value
                .as_ref()
                .map(|value| (end, value, sample.annotated))
        })
    }
    pub(crate) fn interval_diagnostics(
        &self,
    ) -> impl Iterator<Item = (i64, IntervalCondition, bool)> + '_ {
        let step = i64::from(self.window.interval_seconds);
        (1..=self.window.expected()).map(move |index| {
            let end = self.window.start + index as i64 * step;
            let (condition, zero) = match self.readings.get(&end) {
                None => (IntervalCondition::Missing, false),
                Some(s) if s.occurrences > 1 => (IntervalCondition::Duplicate, false),
                Some(s) => match &s.value {
                    None => (IntervalCondition::Invalid, false),
                    Some(v) => (
                        if s.annotated {
                            IntervalCondition::Annotated
                        } else {
                            IntervalCondition::Usable
                        },
                        v == &BigDecimal::from(0),
                    ),
                },
            };
            (end, condition, zero)
        })
    }
    pub fn analysis(&self) -> SeriesAnalysis {
        let mut available = Accumulator::default();
        let mut unannotated = Accumulator::default();
        for (end, value, annotated) in self.usable() {
            available.add(end, value);
            if !annotated {
                unannotated.add(end, value);
            }
        }
        summarize(
            self.window,
            self.kind,
            AnalysisCounts {
                received: self.readings.len(),
                duplicates: self.readings.values().filter(|s| s.occurrences > 1).count(),
                invalid: self.invalid_readings,
                annotated: self.readings.values().any(|s| s.annotated),
            },
            available,
            unannotated,
        )
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceValues {
    pub interval_count: usize,
    pub import_energy_kwh: Option<String>,
    pub export_energy_kwh: Option<String>,
    pub net_import_kwh: Option<String>,
    pub direction: &'static str,
    #[serde(skip)]
    exact_net_import_kwh: Option<BigDecimal>,
}

impl BalanceValues {
    pub fn exact_net_import_kwh(&self) -> Option<&BigDecimal> {
        self.exact_net_import_kwh.as_ref()
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyBalance {
    pub value_basis: &'static str,
    pub expected_intervals: usize,
    pub matched_intervals: usize,
    pub complete: bool,
    pub annotated_intervals: usize,
    pub available: BalanceValues,
    pub unannotated: BalanceValues,
}

fn balance_values(import: BigDecimal, export: BigDecimal, count: usize) -> BalanceValues {
    if count == 0 {
        return BalanceValues {
            interval_count: 0,
            import_energy_kwh: None,
            export_energy_kwh: None,
            net_import_kwh: None,
            direction: "unavailable",
            exact_net_import_kwh: None,
        };
    }
    let net = &import - &export;
    let direction = if net > 0 {
        "netImport"
    } else if net < 0 {
        "netExport"
    } else {
        "balanced"
    };
    BalanceValues {
        interval_count: count,
        import_energy_kwh: Some(decimal(import)),
        export_energy_kwh: Some(decimal(export)),
        net_import_kwh: Some(decimal(net.clone())),
        direction,
        exact_net_import_kwh: Some(net),
    }
}

pub fn energy_balance(
    import: &SeriesCalculator,
    export: &SeriesCalculator,
) -> Result<EnergyBalance, CalculationError> {
    if import.window != export.window
        || import.kind != SeriesKind::Energy
        || export.kind != SeriesKind::Energy
    {
        return Err(CalculationError::IncompatibleSeries);
    }
    let mut sums = BalanceSums::default();
    sums.add(import, export);
    Ok(sums.finish(import.window.expected()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueComparison {
    pub difference: String,
    pub percent_change: Option<String>,
    pub percent_unavailable_reason: Option<&'static str>,
}

pub fn compare_values(current: &BigDecimal, previous: &BigDecimal) -> ValueComparison {
    let difference = current - previous;
    value_comparison(decimal(difference.clone()), difference, previous)
}

pub fn compare_average_power(
    current: &SeriesAnalysis,
    previous: &SeriesAnalysis,
) -> Result<Option<ValueComparison>, CalculationError> {
    let (Some(current_energy), Some(previous_energy)) = (
        current.available.exact_energy_kwh(),
        previous.available.exact_energy_kwh(),
    ) else {
        return Ok(None);
    };
    let current_seconds = BigDecimal::from(current.coverage.covered_seconds);
    let previous_seconds = BigDecimal::from(previous.coverage.covered_seconds);
    if current_seconds == 0 || previous_seconds == 0 {
        return Err(CalculationError::IncompatibleSeries);
    }
    let previous_scaled = previous_energy * &current_seconds;
    let delta = current_energy * &previous_seconds - &previous_scaled;
    let difference = divided(&delta * 3600, current_seconds * previous_seconds);
    Ok(Some(value_comparison(difference, delta, &previous_scaled)))
}

fn value_comparison(
    difference: String,
    delta: BigDecimal,
    previous: &BigDecimal,
) -> ValueComparison {
    let positive = previous > &BigDecimal::from(0);
    ValueComparison {
        difference,
        percent_change: positive.then(|| divided(delta * 100, previous.clone())),
        percent_unavailable_reason: (!positive).then_some("nonPositiveBaseline"),
    }
}

#[cfg(test)]
mod calculation_tests {
    use super::*;
    fn calculator(count: i64, kind: SeriesKind) -> SeriesCalculator {
        SeriesCalculator::new(CalculationWindow::new(0, count * 900, 900).unwrap(), kind)
    }
    fn add(c: &mut SeriesCalculator, index: i64, value: &str, flagged: bool) {
        c.observe(index * 900, &value.parse().unwrap(), flagged);
    }
    #[test]
    fn precise_energy_and_covered_time_power() {
        let mut c = calculator(4, SeriesKind::Energy);
        add(&mut c, 1, "1.216", false);
        add(&mut c, 4, "1.314", false);
        let a = c.analysis();
        assert_eq!(a.available.energy_kwh.as_deref(), Some("2.53"));
        assert_eq!(a.available.average_power_kw.as_deref(), Some("5.06"));
        assert_eq!(a.available.maximum_power_kw.as_deref(), Some("5.256"));
        assert_eq!(
            a.available.peak_interval_end_utc.as_deref(),
            Some("1970-01-01T01:00:00Z")
        );
        assert_eq!(a.coverage.covered_seconds, 1800);
        assert_eq!(a.coverage.missing_intervals, 2);
        assert_eq!(a.coverage.usable_percent, "50");
        assert_eq!(a.coverage.status, "partial");
    }
    #[test]
    fn totals_preserve_digits_beyond_float_precision() {
        let mut c = calculator(2, SeriesKind::Energy);
        add(&mut c, 1, "9007199254740992.00000000000000000001", false);
        add(&mut c, 2, "0.00000000000000000002", false);
        assert_eq!(
            c.analysis().available.energy_kwh.as_deref(),
            Some("9007199254740992.00000000000000000003")
        );
        assert_eq!(
            c.analysis().available.maximum_power_kw.as_deref(),
            Some("36028797018963968.00000000000000000004")
        );
    }
    #[test]
    fn empty_is_not_zero_and_real_zero_has_peak() {
        let mut c = calculator(1, SeriesKind::Energy);
        assert!(c.analysis().available.energy_kwh.is_none());
        add(&mut c, 1, "0", false);
        assert_eq!(c.analysis().available.energy_kwh.as_deref(), Some("0"));
        assert_eq!(
            c.analysis().available.maximum_power_kw.as_deref(),
            Some("0")
        );
        assert!(c.analysis().available.peak_interval_end_utc.is_some());
        assert_eq!(c.analysis().coverage.status, "complete");
    }
    #[test]
    fn duplicate_intervals_are_entirely_excluded() {
        let mut c = calculator(2, SeriesKind::Energy);
        add(&mut c, 1, "4", false);
        add(&mut c, 1, "5", false);
        add(&mut c, 2, "1", false);
        let a = c.analysis();
        assert_eq!(a.available.energy_kwh.as_deref(), Some("1"));
        assert_eq!(a.coverage.received_percent, "100");
        assert_eq!(a.coverage.usable_percent, "50");
        assert_eq!(a.coverage.duplicate_intervals, 1);
    }
    #[test]
    fn invalid_time_and_negative_values_do_not_enter_sums() {
        let mut c = calculator(2, SeriesKind::Energy);
        c.observe(0, &9.into(), false);
        c.observe(901, &9.into(), false);
        c.observe(2700, &9.into(), false);
        add(&mut c, 1, "-4", false);
        add(&mut c, 2, "0.25", false);
        let a = c.analysis();
        assert_eq!(a.coverage.invalid_readings, 4);
        assert_eq!(a.coverage.usable_intervals, 1);
        assert_eq!(a.available.energy_kwh.as_deref(), Some("0.25"));
    }
    #[test]
    fn annotations_have_separate_explicit_subset() {
        let mut c = calculator(2, SeriesKind::Energy);
        add(&mut c, 1, "1", true);
        add(&mut c, 2, "2", false);
        let a = c.analysis();
        assert_eq!(a.available.energy_kwh.as_deref(), Some("3"));
        assert_eq!(a.unannotated.energy_kwh.as_deref(), Some("2"));
        assert_eq!(a.coverage.annotated_intervals, 1);
        assert_eq!(a.quality_status, "annotationsUnclassified");
        assert_eq!(a.coverage.status, "complete");
    }
    #[test]
    fn power_values_are_averaged_and_never_reported_as_energy() {
        let mut c = calculator(3, SeriesKind::AveragePower);
        add(&mut c, 1, "4", false);
        add(&mut c, 3, "8", false);
        let a = c.analysis();
        assert_eq!(a.available.average_power_kw.as_deref(), Some("6"));
        assert_eq!(a.available.maximum_power_kw.as_deref(), Some("8"));
        assert!(a.available.energy_kwh.is_none());
    }
    #[test]
    fn duration_is_used_instead_of_assuming_quarter_hours() {
        let mut c = SeriesCalculator::new(
            CalculationWindow::new(0, 1800, 1800).unwrap(),
            SeriesKind::Energy,
        );
        c.observe(1800, &1.into(), false);
        assert_eq!(
            c.analysis().available.average_power_kw.as_deref(),
            Some("2")
        );
    }
    #[test]
    fn peak_ties_choose_earliest_interval_even_for_unsorted_input() {
        let mut c = calculator(2, SeriesKind::Energy);
        add(&mut c, 2, "1", false);
        add(&mut c, 1, "1", false);
        assert_eq!(
            c.analysis().available.peak_interval_end_utc.as_deref(),
            Some("1970-01-01T00:15:00Z")
        );
    }
    #[test]
    fn balance_uses_only_common_intervals_and_keeps_quality_subset() {
        let mut i = calculator(3, SeriesKind::Energy);
        let mut x = calculator(3, SeriesKind::Energy);
        add(&mut i, 1, "100", false);
        add(&mut i, 2, "1", false);
        add(&mut i, 3, "2", true);
        add(&mut x, 2, "3", false);
        add(&mut x, 3, "1", false);
        let b = energy_balance(&i, &x).unwrap();
        assert_eq!(b.available.net_import_kwh.as_deref(), Some("-1"));
        assert_eq!(b.available.direction, "netExport");
        assert_eq!(b.matched_intervals, 2);
        assert_eq!(b.unannotated.net_import_kwh.as_deref(), Some("-2"));
        assert!(!b.complete);
    }
    #[test]
    fn no_matched_intervals_is_not_a_zero_balance() {
        let mut i = calculator(2, SeriesKind::Energy);
        let mut x = calculator(2, SeriesKind::Energy);
        add(&mut i, 1, "1", false);
        add(&mut x, 2, "1", false);
        assert!(
            energy_balance(&i, &x)
                .unwrap()
                .available
                .net_import_kwh
                .is_none()
        );
        assert!(energy_balance(&i, &calculator(1, SeriesKind::Energy)).is_err());
        assert!(energy_balance(&i, &calculator(2, SeriesKind::AveragePower)).is_err());
    }
    #[test]
    fn percentages_handle_zero_and_non_positive_baselines() {
        assert_eq!(
            compare_values(&125.into(), &100.into())
                .percent_change
                .as_deref(),
            Some("25")
        );
        assert_eq!(
            compare_values(&75.into(), &100.into())
                .percent_change
                .as_deref(),
            Some("-25")
        );
        assert!(
            compare_values(&1.into(), &0.into())
                .percent_change
                .is_none()
        );
        assert!(
            compare_values(&1.into(), &(-1).into())
                .percent_change
                .is_none()
        );
    }
    #[test]
    fn invalid_windows_are_rejected_without_panics() {
        for (start, end, step) in [
            (0, 0, 900),
            (0, 900, 0),
            (0, 901, 900),
            (i64::MIN, i64::MAX, 900),
        ] {
            assert!(CalculationWindow::new(start, end, step).is_err());
        }
    }
    #[test]
    fn short_and_long_days_have_their_actual_duration() {
        for count in [92, 96, 100] {
            let mut c = calculator(count, SeriesKind::Energy);
            for i in 1..=count {
                add(&mut c, i, "1", false);
            }
            let a = c.analysis();
            assert_eq!(a.available.energy_kwh, Some(count.to_string()));
            assert_eq!(a.available.average_power_kw.as_deref(), Some("4"));
            assert_eq!(a.coverage.status, "complete");
        }
    }
}

#[derive(Default)]
struct AnalysisCounts {
    received: usize,
    duplicates: usize,
    invalid: usize,
    annotated: bool,
}
fn summarize(
    window: CalculationWindow,
    kind: SeriesKind,
    counts: AnalysisCounts,
    available: Accumulator,
    unannotated: Accumulator,
) -> SeriesAnalysis {
    let expected = window.expected();
    let usable = available.count;
    let clean = unannotated.count;
    let coverage = Coverage {
        expected_intervals: expected,
        received_intervals: counts.received,
        usable_intervals: usable,
        missing_intervals: expected - counts.received,
        duplicate_intervals: counts.duplicates,
        invalid_readings: counts.invalid,
        annotated_intervals: usable - clean,
        unannotated_intervals: clean,
        covered_seconds: usable as u64 * u64::from(window.interval_seconds),
        received_percent: percent(counts.received, expected),
        usable_percent: percent(usable, expected),
        status: if usable == 0 {
            "empty"
        } else if usable == expected && counts.invalid == 0 {
            "complete"
        } else {
            "partial"
        },
    };
    SeriesAnalysis {
        value_basis: "availableIntervals",
        quality_status: if counts.annotated {
            "annotationsUnclassified"
        } else {
            "unannotated"
        },
        division_decimal_places: 12,
        coverage,
        available: available.finish(kind, window.interval_seconds),
        unannotated: unannotated.finish(kind, window.interval_seconds),
    }
}

pub struct SeriesRollup {
    window: CalculationWindow,
    kind: SeriesKind,
    next: i64,
    counts: AnalysisCounts,
    available: Accumulator,
    unannotated: Accumulator,
}
impl SeriesRollup {
    pub fn new(window: CalculationWindow, kind: SeriesKind) -> Self {
        Self {
            window,
            kind,
            next: window.start,
            counts: AnalysisCounts::default(),
            available: Accumulator::default(),
            unannotated: Accumulator::default(),
        }
    }
    pub fn push(&mut self, part: &SeriesCalculator) -> Result<(), CalculationError> {
        if part.window.start != self.next
            || part.window.end > self.window.end
            || part.window.interval_seconds != self.window.interval_seconds
            || part.kind != self.kind
        {
            return Err(CalculationError::IncompatibleSeries);
        }
        self.counts.received += part.readings.len();
        self.counts.invalid += part.invalid_readings;
        self.counts.duplicates += part.readings.values().filter(|s| s.occurrences > 1).count();
        self.counts.annotated |= part.readings.values().any(|s| s.annotated);
        for (end, value, annotated) in part.usable() {
            self.available.add(end, value);
            if !annotated {
                self.unannotated.add(end, value);
            }
        }
        self.next = part.window.end;
        Ok(())
    }
    pub fn finish(self) -> Result<SeriesAnalysis, CalculationError> {
        if self.next != self.window.end {
            return Err(CalculationError::IncompatibleSeries);
        }
        Ok(summarize(
            self.window,
            self.kind,
            self.counts,
            self.available,
            self.unannotated,
        ))
    }
}

#[derive(Default)]
struct BalanceSums {
    import: BigDecimal,
    export: BigDecimal,
    clean_import: BigDecimal,
    clean_export: BigDecimal,
    count: usize,
    clean_count: usize,
    invalid_readings: usize,
}
impl BalanceSums {
    fn add(&mut self, import: &SeriesCalculator, export: &SeriesCalculator) {
        self.invalid_readings += import.invalid_readings + export.invalid_readings;
        for (end, value, annotated) in import.usable() {
            if let Some(sample) = export.readings.get(&end)
                && let Some(other) = &sample.value
            {
                self.count += 1;
                self.import += value;
                self.export += other;
                if !annotated && !sample.annotated {
                    self.clean_count += 1;
                    self.clean_import += value;
                    self.clean_export += other;
                }
            }
        }
    }
    fn finish(self, expected: usize) -> EnergyBalance {
        EnergyBalance {
            value_basis: "matchedIntervals",
            expected_intervals: expected,
            matched_intervals: self.count,
            complete: self.count == expected && self.invalid_readings == 0,
            annotated_intervals: self.count - self.clean_count,
            available: balance_values(self.import, self.export, self.count),
            unannotated: balance_values(self.clean_import, self.clean_export, self.clean_count),
        }
    }
}
pub struct BalanceRollup {
    window: CalculationWindow,
    next: i64,
    sums: BalanceSums,
}
impl BalanceRollup {
    pub fn new(window: CalculationWindow) -> Self {
        Self {
            window,
            next: window.start,
            sums: BalanceSums::default(),
        }
    }
    pub fn push(
        &mut self,
        import: &SeriesCalculator,
        export: &SeriesCalculator,
    ) -> Result<(), CalculationError> {
        if import.window != export.window
            || import.kind != SeriesKind::Energy
            || export.kind != SeriesKind::Energy
            || import.window.start != self.next
            || import.window.end > self.window.end
            || import.window.interval_seconds != self.window.interval_seconds
        {
            return Err(CalculationError::IncompatibleSeries);
        }
        self.sums.add(import, export);
        self.next = import.window.end;
        Ok(())
    }
    pub fn finish(self) -> Result<EnergyBalance, CalculationError> {
        if self.next != self.window.end {
            return Err(CalculationError::IncompatibleSeries);
        }
        Ok(self.sums.finish(self.window.expected()))
    }
}

#[cfg(test)]
mod rollup_tests {
    use super::*;
    fn part(start: i64, end: i64, rows: &[(i64, &str, bool)]) -> SeriesCalculator {
        let mut c = SeriesCalculator::new(
            CalculationWindow::new(start, end, 900).unwrap(),
            SeriesKind::Energy,
        );
        for (t, v, q) in rows {
            c.observe(*t, &v.parse().unwrap(), *q);
        }
        c
    }
    #[test]
    fn rollup_weights_actual_covered_time_and_preserves_quality_and_precision() {
        let w = CalculationWindow::new(0, 2700, 900).unwrap();
        let mut rollup = SeriesRollup::new(w, SeriesKind::Energy);
        rollup.push(&part(0, 900, &[(900, "3", true)])).unwrap();
        rollup
            .push(&part(900, 2700, &[(1800, "0", false), (2700, "0", false)]))
            .unwrap();
        let a = rollup.finish().unwrap();
        assert_eq!(a.available.average_power_kw.as_deref(), Some("4"));
        assert_eq!(a.unannotated.energy_kwh.as_deref(), Some("0"));
        assert_eq!(a.coverage.annotated_intervals, 1);
        let mut full = part(0, 2700, &[(900, "3", true), (1800, "0", false)]);
        full.observe(2700, &0.into(), false);
        assert_eq!(
            serde_json::to_value(a).unwrap(),
            serde_json::to_value(full.analysis()).unwrap()
        );
    }
    #[test]
    fn empty_part_is_counted_and_overlaps_or_gaps_are_rejected() {
        let w = CalculationWindow::new(0, 2700, 900).unwrap();
        let mut r = SeriesRollup::new(w, SeriesKind::Energy);
        assert!(r.push(&part(900, 1800, &[])).is_err());
        r.push(&part(0, 900, &[])).unwrap();
        assert!(r.push(&part(0, 900, &[])).is_err());
        r.push(&part(900, 2700, &[(2700, "1", false)])).unwrap();
        let a = r.finish().unwrap();
        assert_eq!(a.coverage.missing_intervals, 2);
        assert_eq!(a.available.average_power_kw.as_deref(), Some("4"));
        assert!(SeriesRollup::new(w, SeriesKind::Energy).finish().is_err());
    }
    #[test]
    fn balance_never_matches_values_across_separate_parts() {
        let mut r = BalanceRollup::new(CalculationWindow::new(0, 1800, 900).unwrap());
        r.push(&part(0, 900, &[(900, "1", false)]), &part(0, 900, &[]))
            .unwrap();
        r.push(
            &part(900, 1800, &[]),
            &part(900, 1800, &[(1800, "1", false)]),
        )
        .unwrap();
        let b = r.finish().unwrap();
        assert_eq!(b.matched_intervals, 0);
        assert!(b.available.net_import_kwh.is_none());
    }
    #[test]
    fn decimals_are_not_rounded_before_combining_parts() {
        let mut r = SeriesRollup::new(
            CalculationWindow::new(0, 1800, 900).unwrap(),
            SeriesKind::Energy,
        );
        r.push(&part(
            0,
            900,
            &[(900, "9007199254740992.00000000000000000001", false)],
        ))
        .unwrap();
        r.push(&part(900, 1800, &[(1800, "0.00000000000000000002", false)]))
            .unwrap();
        assert_eq!(
            r.finish().unwrap().available.energy_kwh.as_deref(),
            Some("9007199254740992.00000000000000000003")
        );
    }
}
