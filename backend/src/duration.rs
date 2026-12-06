use crate::energy::{
    CalculationError, CalculationWindow, SeriesAnalysis, SeriesCalculator, SeriesKind, SeriesRollup,
};
use bigdecimal::{BigDecimal, RoundingMode};
use serde::Serialize;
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
}
pub struct DurationAccumulator {
    rollup: SeriesRollup,
    levels: BTreeMap<BigDecimal, usize>,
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
    pub fn new(window: CalculationWindow) -> Result<Self, CalculationError> {
        if window.interval_seconds() != 900 {
            return Err(CalculationError::InvalidWindow);
        }
        Ok(Self {
            rollup: SeriesRollup::new(window, SeriesKind::Energy),
            levels: BTreeMap::new(),
        })
    }
    pub fn push(&mut self, calculator: &SeriesCalculator) -> Result<(), CalculationError> {
        self.rollup.push(calculator)?;
        for (_, energy, _) in calculator.usable() {
            *self.levels.entry(energy * BigDecimal::from(4)).or_default() += 1;
        }
        Ok(())
    }
    pub fn finish(
        self,
        direction: &'static str,
        threshold: &BigDecimal,
    ) -> Result<DurationSeries, CalculationError> {
        if threshold < &BigDecimal::from(0) {
            return Err(CalculationError::InvalidWindow);
        }
        let analysis = self.rollup.finish()?;
        let total = analysis.coverage.usable_intervals;
        let above = self
            .levels
            .iter()
            .filter(|(power, _)| *power > threshold)
            .map(|(_, n)| *n)
            .sum();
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
                power_kw: decimal(threshold.clone()),
                above_intervals: above,
                above_hours: (total > 0).then(|| hours(above)),
                above_percent: (total > 0).then(|| percent(above, total)),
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
        let mut d = DurationAccumulator::new(w).unwrap();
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
        let s = d.finish("import", &"4".parse().unwrap()).unwrap();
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
        let mut d = DurationAccumulator::new(w).unwrap();
        d.push(&calculator(0, 1, &[])).unwrap();
        let s = d.finish("export", &0.into()).unwrap();
        assert!(s.points.is_empty());
        assert!(s.threshold.above_hours.is_none());
        let mut d = DurationAccumulator::new(w).unwrap();
        d.push(&calculator(
            0,
            1,
            &[(900, "9007199254740993.00000000000000000001", false)],
        ))
        .unwrap();
        let s = d.finish("import", &0.into()).unwrap();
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
        let mut d = DurationAccumulator::new(w).unwrap();
        d.push(&c).unwrap();
        let s = d.finish("import", &2000.into()).unwrap();
        assert!(s.sampled);
        assert!(s.points.len() <= 257);
        assert_eq!(s.points.last().unwrap().percent, "100");
        assert_eq!(s.threshold.above_intervals, 500);
        assert_eq!(s.points.first().unwrap().power_kw, "4000");
    }
}
