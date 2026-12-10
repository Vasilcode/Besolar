use super::energy::{
    CalculationError, CalculationWindow, IntervalCondition, SeriesAnalysis, SeriesCalculator,
    SeriesKind, SeriesRollup,
};
use chrono::{DateTime, SecondsFormat};
use serde::Serialize;

pub const RANGE_LIMIT: usize = 100;

fn iso(end: i64) -> String {
    DateTime::from_timestamp(end, 0)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityRange {
    pub start_utc: String,
    pub end_utc: String,
    pub intervals: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RangeGroup {
    pub interval_count: usize,
    pub total_ranges: usize,
    pub truncated: bool,
    pub items: Vec<QualityRange>,
}

#[derive(Default)]
struct Ranges {
    count: usize,
    total: usize,
    last: Option<i64>,
    stored: Vec<(i64, i64, usize)>,
}
impl Ranges {
    fn add(&mut self, end: i64, step: i64) {
        self.count += 1;
        if self.last == Some(end - step) {
            if self.total <= RANGE_LIMIT {
                let item = self.stored.last_mut().unwrap();
                item.1 = end;
                item.2 += 1;
            }
        } else {
            self.total += 1;
            if self.stored.len() < RANGE_LIMIT {
                self.stored.push((end - step, end, 1));
            }
        }
        self.last = Some(end);
    }
    fn finish(self) -> RangeGroup {
        RangeGroup {
            interval_count: self.count,
            total_ranges: self.total,
            truncated: self.total > RANGE_LIMIT,
            items: self
                .stored
                .into_iter()
                .map(|(start, end, intervals)| QualityRange {
                    start_utc: iso(start),
                    end_utc: iso(end),
                    intervals,
                })
                .collect(),
        }
    }
}

pub struct QualityRollup {
    summary: SeriesRollup,
    groups: [Ranges; 4],
    zeros: usize,
    last_received: Option<i64>,
    last_usable: Option<i64>,
    step: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityAnalysis {
    pub analysis: SeriesAnalysis,
    pub zero_intervals: usize,
    pub last_received_interval_end_utc: Option<String>,
    pub last_usable_interval_end_utc: Option<String>,
    pub missing: RangeGroup,
    pub duplicate: RangeGroup,
    pub invalid: RangeGroup,
    pub annotated: RangeGroup,
}

impl QualityRollup {
    pub fn new(window: CalculationWindow, kind: SeriesKind) -> Self {
        Self {
            summary: SeriesRollup::new(window, kind),
            groups: std::array::from_fn(|_| Ranges::default()),
            zeros: 0,
            last_received: None,
            last_usable: None,
            step: i64::from(window.interval_seconds()),
        }
    }
    pub fn push(&mut self, part: &SeriesCalculator) -> Result<(), CalculationError> {
        self.summary.push(part)?;
        for (end, condition, zero) in part.interval_diagnostics() {
            let group = match condition {
                IntervalCondition::Missing => Some(0),
                IntervalCondition::Duplicate => Some(1),
                IntervalCondition::Invalid => Some(2),
                IntervalCondition::Annotated => Some(3),
                IntervalCondition::Usable => None,
            };
            if let Some(i) = group {
                self.groups[i].add(end, self.step);
            }
            if !matches!(condition, IntervalCondition::Missing) {
                self.last_received = Some(end);
            }
            if matches!(
                condition,
                IntervalCondition::Usable | IntervalCondition::Annotated
            ) {
                self.last_usable = Some(end);
            }
            self.zeros += usize::from(zero);
        }
        Ok(())
    }
    pub fn finish(self) -> Result<QualityAnalysis, CalculationError> {
        let [missing, duplicate, invalid, annotated] = self.groups;
        Ok(QualityAnalysis {
            analysis: self.summary.finish()?,
            zero_intervals: self.zeros,
            last_received_interval_end_utc: self.last_received.map(iso),
            last_usable_interval_end_utc: self.last_usable.map(iso),
            missing: missing.finish(),
            duplicate: duplicate.finish(),
            invalid: invalid.finish(),
            annotated: annotated.finish(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn calc(start: i64, end: i64) -> SeriesCalculator {
        SeriesCalculator::new(
            CalculationWindow::new(start, end, 900).unwrap(),
            SeriesKind::Energy,
        )
    }
    #[test]
    fn missing_zero_annotation_duplicate_invalid_are_distinct() {
        let mut c = calc(0, 5400);
        for (end, value, flag) in [
            (1800, "0", false),
            (2700, "0", true),
            (3600, "2", false),
            (3600, "2", true),
            (4500, "-1", true),
            (4600, "1", false),
            (5400, "4", false),
        ] {
            c.observe(end, &value.parse().unwrap(), flag);
        }
        let mut r = QualityRollup::new(
            CalculationWindow::new(0, 5400, 900).unwrap(),
            SeriesKind::Energy,
        );
        r.push(&c).unwrap();
        let r = r.finish().unwrap();
        assert_eq!(r.missing.interval_count, 1);
        assert_eq!(r.duplicate.interval_count, 1);
        assert_eq!(r.invalid.interval_count, 1);
        assert_eq!(r.annotated.interval_count, 1);
        assert_eq!(r.zero_intervals, 2);
        assert_eq!(r.analysis.coverage.usable_intervals, 3);
        assert_eq!(r.analysis.coverage.invalid_readings, 2);
        assert_eq!(
            r.last_received_interval_end_utc.as_deref(),
            Some("1970-01-01T01:30:00Z")
        );
        assert_eq!(r.missing.items[0].start_utc, "1970-01-01T00:00:00Z");
        assert_eq!(r.missing.items[0].end_utc, "1970-01-01T00:15:00Z");
    }
    #[test]
    fn merges_adjacent_ranges_across_rollup_parts_and_keeps_real_boundaries() {
        let mut r = QualityRollup::new(
            CalculationWindow::new(0, 5400, 900).unwrap(),
            SeriesKind::Energy,
        );
        r.push(&calc(0, 1800)).unwrap();
        let mut b = calc(1800, 5400);
        b.observe(3600, &"0".parse().unwrap(), false);
        b.observe(5400, &"-1".parse().unwrap(), false);
        r.push(&b).unwrap();
        let r = r.finish().unwrap();
        assert_eq!(r.missing.total_ranges, 2);
        assert_eq!(r.missing.items[0].intervals, 3);
        assert_eq!(r.missing.items[0].end_utc, "1970-01-01T00:45:00Z");
        assert_eq!(
            r.last_received_interval_end_utc.as_deref(),
            Some("1970-01-01T01:30:00Z")
        );
        assert_eq!(
            r.last_usable_interval_end_utc.as_deref(),
            Some("1970-01-01T01:00:00Z")
        );
    }
    #[test]
    fn bounded_lists_retain_exact_counts_and_do_not_extend_the_last_stored_range() {
        let mut c = calc(0, 900 * 420);
        for i in (2..=420).step_by(2) {
            c.observe(i * 900, &"0".parse().unwrap(), false);
        }
        let mut r = QualityRollup::new(
            CalculationWindow::new(0, 900 * 420, 900).unwrap(),
            SeriesKind::Energy,
        );
        r.push(&c).unwrap();
        let r = r.finish().unwrap();
        assert_eq!(r.missing.total_ranges, 210);
        assert!(r.missing.truncated);
        assert_eq!(r.missing.items.len(), 100);
        assert!(r.missing.items.iter().all(|i| i.intervals == 1));
        assert_eq!(r.missing.interval_count, 210);
    }
    #[test]
    fn empty_and_dst_windows_have_no_invented_last_reading() {
        for (date, n) in [("2026-03-29", 92), ("2026-10-25", 100)] {
            let p = crate::calculations::periods::date_range(date, date).unwrap();
            let w = CalculationWindow::new(p.start.timestamp(), p.end.timestamp(), 900).unwrap();
            let mut r = QualityRollup::new(w, SeriesKind::Energy);
            r.push(&SeriesCalculator::new(w, SeriesKind::Energy))
                .unwrap();
            let r = r.finish().unwrap();
            assert_eq!(r.missing.interval_count, n);
            assert_eq!(r.missing.total_ranges, 1);
            assert_eq!(r.missing.items[0].intervals, n);
            assert!(r.last_received_interval_end_utc.is_none());
            assert!(r.last_usable_interval_end_utc.is_none());
            assert_eq!(r.zero_intervals, 0);
        }
    }
}
