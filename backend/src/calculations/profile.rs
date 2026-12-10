use super::{energy::SeriesAnalysis, periods::Period};
use bigdecimal::{BigDecimal, RoundingMode};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike, Utc};
use chrono_tz::Europe::Ljubljana;
use serde::Serialize;

#[derive(Debug)]
pub struct ProfileError;
#[derive(Default)]
struct Totals {
    energy: BigDecimal,
    usable: usize,
    annotated: usize,
    days: usize,
    last_day: Option<NaiveDate>,
}
#[derive(Default)]
struct Hour {
    expected: usize,
    totals: [Totals; 2],
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileValue {
    pub usable_intervals: usize,
    pub annotated_intervals: usize,
    pub contributing_days: usize,
    pub energy_kwh: Option<String>,
    pub average_power_kw: Option<String>,
    pub coverage_percent: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileHour {
    pub hour: usize,
    pub expected_intervals: usize,
    pub import: ProfileValue,
    pub export: ProfileValue,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileGroup {
    pub kind: &'static str,
    pub day_count: usize,
    pub hours: Vec<ProfileHour>,
}
pub struct ProfileAccumulator {
    next: DateTime<Utc>,
    end: DateTime<Utc>,
    days: [usize; 2],
    hours: [[Hour; 24]; 2],
}
fn group(date: NaiveDate) -> usize {
    usize::from(date.weekday().number_from_monday() >= 6)
}
fn quotient(a: BigDecimal, b: usize) -> String {
    (a / BigDecimal::from(b as u64))
        .with_scale_round(12, RoundingMode::HalfEven)
        .normalized()
        .to_plain_string()
}
impl ProfileAccumulator {
    pub fn new(period: &Period) -> Result<Self, ProfileError> {
        if period.end <= period.start || (period.end - period.start).num_seconds() % 3600 != 0 {
            return Err(ProfileError);
        }
        let mut days = [0; 2];
        let mut date = period.start.with_timezone(&Ljubljana).date_naive();
        let last = period.end.with_timezone(&Ljubljana).date_naive();
        while date < last {
            days[group(date)] += 1;
            date = date.succ_opt().ok_or(ProfileError)?;
        }
        Ok(Self {
            next: period.start,
            end: period.end,
            days,
            hours: std::array::from_fn(|_| std::array::from_fn(|_| Hour::default())),
        })
    }
    pub fn push(
        &mut self,
        start: DateTime<Utc>,
        analyses: [&SeriesAnalysis; 2],
    ) -> Result<(), ProfileError> {
        if start != self.next || start >= self.end {
            return Err(ProfileError);
        }
        let local = start.with_timezone(&Ljubljana);
        let day = local.date_naive();
        let hour = &mut self.hours[group(day)][local.hour() as usize];
        for (total, analysis) in hour.totals.iter_mut().zip(analyses) {
            let coverage = &analysis.coverage;
            if coverage.expected_intervals != 4
                || coverage.usable_intervals > 4
                || coverage.annotated_intervals > coverage.usable_intervals
            {
                return Err(ProfileError);
            }
            if coverage.usable_intervals > 0 {
                let value: BigDecimal = analysis
                    .available
                    .energy_kwh
                    .as_ref()
                    .ok_or(ProfileError)?
                    .parse()
                    .map_err(|_| ProfileError)?;
                if value < 0 {
                    return Err(ProfileError);
                }
                total.energy += value;
                total.usable += coverage.usable_intervals;
                total.annotated += coverage.annotated_intervals;
                if total.last_day != Some(day) {
                    total.days += 1;
                    total.last_day = Some(day);
                }
            }
        }
        hour.expected += 4;
        self.next += Duration::hours(1);
        Ok(())
    }
    pub fn finish(self) -> Result<Vec<ProfileGroup>, ProfileError> {
        if self.next != self.end {
            return Err(ProfileError);
        }
        Ok(self
            .hours
            .into_iter()
            .enumerate()
            .map(|(index, hours)| ProfileGroup {
                kind: if index == 0 { "weekday" } else { "weekend" },
                day_count: self.days[index],
                hours: hours
                    .into_iter()
                    .enumerate()
                    .map(|(hour, data)| {
                        let value = |t: Totals| ProfileValue {
                            usable_intervals: t.usable,
                            annotated_intervals: t.annotated,
                            contributing_days: t.days,
                            energy_kwh: (t.usable > 0)
                                .then(|| t.energy.normalized().to_plain_string()),
                            average_power_kw: (t.usable > 0)
                                .then(|| quotient(&t.energy * BigDecimal::from(4), t.usable)),
                            coverage_percent: (data.expected > 0).then(|| {
                                quotient(
                                    BigDecimal::from(t.usable as u64) * BigDecimal::from(100),
                                    data.expected,
                                )
                            }),
                        };
                        let [import, export] = data.totals;
                        ProfileHour {
                            hour,
                            expected_intervals: data.expected,
                            import: value(import),
                            export: value(export),
                        }
                    })
                    .collect(),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculations::{
        energy::{CalculationWindow, SeriesCalculator, SeriesKind},
        periods::date_range,
    };
    fn analysis(start: i64, count: usize, energy: &str) -> SeriesAnalysis {
        let mut c = SeriesCalculator::new(
            CalculationWindow::new(start, start + 3600, 900).unwrap(),
            SeriesKind::Energy,
        );
        for i in 1..=count {
            c.observe(start + i as i64 * 900, &energy.parse().unwrap(), i == 1);
        }
        c.analysis()
    }
    #[test]
    fn profile_weights_covered_intervals_preserves_exact_sums_and_keeps_empty_groups_null() {
        let p = date_range("2026-11-26", "2026-11-27").unwrap();
        let mut a = ProfileAccumulator::new(&p).unwrap();
        let mut time = p.start;
        while time < p.end {
            let n = if time == p.start {
                4
            } else if time == p.start + Duration::days(1) {
                1
            } else {
                0
            };
            let v = analysis(
                time.timestamp(),
                n,
                if n == 4 {
                    "1.00000000000000000001"
                } else {
                    "2"
                },
            );
            let empty = analysis(time.timestamp(), 0, "0");
            a.push(time, [&v, &empty]).unwrap();
            time += Duration::hours(1);
        }
        let groups = a.finish().unwrap();
        let hour = &groups[0].hours[0];
        assert_eq!(groups[0].day_count, 2);
        assert_eq!(hour.expected_intervals, 8);
        assert_eq!(
            hour.import.energy_kwh.as_deref(),
            Some("6.00000000000000000004")
        );
        assert_eq!(hour.import.average_power_kw.as_deref(), Some("4.8"));
        assert_eq!(hour.import.coverage_percent.as_deref(), Some("62.5"));
        assert_eq!(hour.import.contributing_days, 2);
        assert_eq!(hour.import.annotated_intervals, 2);
        assert!(hour.export.average_power_kw.is_none());
        assert_eq!(hour.export.coverage_percent.as_deref(), Some("0"));
        assert!(groups[1].hours[0].import.coverage_percent.is_none());
    }
    #[test]
    fn profile_keeps_dst_expected_counts_and_counts_repeated_day_once() {
        for (date, total, repeated) in [("2026-03-29", 92, 0), ("2026-10-25", 100, 8)] {
            let p = date_range(date, date).unwrap();
            let mut a = ProfileAccumulator::new(&p).unwrap();
            let mut time = p.start;
            while time < p.end {
                let v = analysis(time.timestamp(), 4, "0");
                a.push(time, [&v, &v]).unwrap();
                time += Duration::hours(1);
            }
            let g = a.finish().unwrap();
            assert_eq!(g[1].day_count, 1);
            assert_eq!(
                g[1].hours
                    .iter()
                    .map(|h| h.expected_intervals)
                    .sum::<usize>(),
                total
            );
            let h = &g[1].hours[2];
            assert_eq!(h.expected_intervals, repeated);
            assert_eq!(h.import.contributing_days, usize::from(repeated > 0));
            assert_eq!(
                h.import.average_power_kw.as_deref(),
                (repeated > 0).then_some("0")
            );
        }
    }
    #[test]
    fn profile_rejects_missing_or_repeated_partitions() {
        let p = date_range("2026-11-27", "2026-11-27").unwrap();
        let mut a = ProfileAccumulator::new(&p).unwrap();
        let v = analysis(p.start.timestamp(), 4, "1");
        assert!(a.push(p.start + Duration::hours(1), [&v, &v]).is_err());
        a.push(p.start, [&v, &v]).unwrap();
        assert!(a.push(p.start, [&v, &v]).is_err());
        assert!(a.finish().is_err());
    }
}
