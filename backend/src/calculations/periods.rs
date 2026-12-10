use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, TimeZone, Utc};
use chrono_tz::Europe::Ljubljana;
use serde::{Deserialize, Serialize};

pub const MAX_RANGE_DAYS: i64 = 1096;
pub const MAX_BUCKETS: usize = 800;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Resolution {
    Hour,
    #[default]
    Day,
    Month,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PeriodError {
    InvalidDate,
    InvalidOrder,
    TooManyDays,
    TooManyBuckets,
}

#[derive(Clone)]
pub struct Period {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}
pub struct Bucket {
    pub period: Period,
    pub label: String,
    pub calendar_partial: bool,
}

pub fn parse_date(raw: &str) -> Result<NaiveDate, PeriodError> {
    let d = NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| PeriodError::InvalidDate)?;
    if !(1000..=9999).contains(&d.year()) || d.format("%Y-%m-%d").to_string() != raw {
        return Err(PeriodError::InvalidDate);
    }
    Ok(d)
}
fn midnight(d: NaiveDate) -> Result<DateTime<Utc>, PeriodError> {
    let time = d.and_hms_opt(0, 0, 0).ok_or(PeriodError::InvalidDate)?;
    Ljubljana
        .from_local_datetime(&time)
        .single()
        .map(|t| t.with_timezone(&Utc))
        .filter(|t| (1000..=9999).contains(&t.year()))
        .ok_or(PeriodError::InvalidDate)
}
pub fn date_range(from: &str, to: &str) -> Result<Period, PeriodError> {
    let first = parse_date(from)?;
    let last = parse_date(to)?;
    if last < first {
        return Err(PeriodError::InvalidOrder);
    }
    if (last - first).num_days() + 1 > MAX_RANGE_DAYS {
        return Err(PeriodError::TooManyDays);
    }
    let next = last
        .succ_opt()
        .filter(|d| d.year() <= 9999)
        .ok_or(PeriodError::InvalidDate)?;
    Ok(Period {
        start: midnight(first)?,
        end: midnight(next)?,
    })
}
pub fn buckets(period: &Period, resolution: Resolution) -> Result<Vec<Bucket>, PeriodError> {
    let mut result = Vec::new();
    let mut start = period.start;
    while start < period.end {
        if result.len() == MAX_BUCKETS {
            return Err(PeriodError::TooManyBuckets);
        }
        let local = start.with_timezone(&Ljubljana);
        let (next, label, partial) = match resolution {
            Resolution::Hour => (start + Duration::hours(1), local.to_rfc3339(), false),
            Resolution::Day => (
                midnight(
                    local
                        .date_naive()
                        .succ_opt()
                        .ok_or(PeriodError::InvalidDate)?,
                )?,
                local.format("%Y-%m-%d").to_string(),
                false,
            ),
            Resolution::Month => {
                let next = local
                    .date_naive()
                    .with_day(1)
                    .and_then(|d| d.checked_add_months(Months::new(1)))
                    .ok_or(PeriodError::InvalidDate)?;
                let end = midnight(next)?;
                (
                    end,
                    local.format("%Y-%m").to_string(),
                    local.day() != 1 || end > period.end,
                )
            }
        };
        let end = next.min(period.end);
        result.push(Bucket {
            period: Period { start, end },
            label,
            calendar_partial: partial,
        });
        start = end;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_dates_and_dst_are_consecutive_utc_windows() {
        for (day, hours) in [("2026-03-29", 23), ("2026-10-25", 25), ("2026-11-27", 24)] {
            let p = date_range(day, day).unwrap();
            assert_eq!((p.end - p.start).num_hours(), hours);
            let parts = buckets(&p, Resolution::Hour).unwrap();
            assert_eq!(parts.len(), hours as usize);
            assert!(
                parts
                    .windows(2)
                    .all(|w| w[0].period.end == w[1].period.start)
            );
            assert_eq!(parts.first().unwrap().period.start, p.start);
            assert_eq!(parts.last().unwrap().period.end, p.end);
        }
        let repeated = buckets(
            &date_range("2026-10-25", "2026-10-25").unwrap(),
            Resolution::Hour,
        )
        .unwrap();
        assert!(
            repeated
                .iter()
                .any(|b| b.label == "2026-10-25T02:00:00+02:00")
        );
        assert!(
            repeated
                .iter()
                .any(|b| b.label == "2026-10-25T02:00:00+01:00")
        );
    }
    #[test]
    fn months_are_clipped_and_leap_days_preserved() {
        let p = date_range("2024-02-20", "2024-03-03").unwrap();
        let parts = buckets(&p, Resolution::Month).unwrap();
        assert_eq!(parts.len(), 2);
        assert!(parts.iter().all(|b| b.calendar_partial));
        assert_eq!((parts[0].period.end - parts[0].period.start).num_days(), 10);
        let full = buckets(
            &date_range("2024-02-01", "2024-02-29").unwrap(),
            Resolution::Month,
        )
        .unwrap();
        assert!(!full[0].calendar_partial);
    }
    #[test]
    fn invalid_and_unbounded_requests_are_rejected() {
        assert!(date_range("2026-2-01", "2026-02-02").is_err());
        assert!(date_range("2026-02-30", "2026-03-01").is_err());
        assert!(date_range("2026-01-02", "2026-01-01").is_err());
        assert!(date_range("2020-01-01", "2026-01-01").is_err());
        assert_eq!(
            buckets(
                &date_range("2026-01-01", "2026-12-31").unwrap(),
                Resolution::Hour
            )
            .err(),
            Some(PeriodError::TooManyBuckets)
        );
    }
}
