use super::{
    energy::CalculationError,
    periods::{self, PeriodError},
};
use bigdecimal::{BigDecimal, RoundingMode};
use chrono::{Datelike, Duration, NaiveDate};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonWindow {
    pub kind: Season,
    pub label: String,
    pub season_from: String,
    pub season_to: String,
    pub from: String,
    pub to: String,
    pub calendar_partial: bool,
    pub selected_days: usize,
    pub season_days: usize,
    pub expected_season_intervals: usize,
}
fn date(year: i32, month: u32) -> Result<NaiveDate, PeriodError> {
    if !(1000..=9999).contains(&year) {
        return Err(PeriodError::InvalidDate);
    }
    NaiveDate::from_ymd_opt(year, month, 1).ok_or(PeriodError::InvalidDate)
}
pub fn windows(from: &str, to: &str) -> Result<Vec<SeasonWindow>, PeriodError> {
    periods::date_range(from, to)?;
    let first = periods::parse_date(from)?;
    let last = periods::parse_date(to)?;
    let mut current = first;
    let mut output = Vec::new();
    while current <= last {
        let year = current.year();
        let month = current.month();
        let (kind, start, end, label) = match month {
            3..=5 => (
                Season::Spring,
                date(year, 3)?,
                date(year, 6)?,
                format!("Pomlad {year}"),
            ),
            6..=8 => (
                Season::Summer,
                date(year, 6)?,
                date(year, 9)?,
                format!("Poletje {year}"),
            ),
            9..=11 => (
                Season::Autumn,
                date(year, 9)?,
                date(year, 12)?,
                format!("Jesen {year}"),
            ),
            _ => {
                let y = if month == 12 { year } else { year - 1 };
                (
                    Season::Winter,
                    date(y, 12)?,
                    date(y + 1, 3)?,
                    format!("Zima {y}/{}", y + 1),
                )
            }
        };
        let end = end - Duration::days(1);
        let selected_end = end.min(last);
        let season_from = start.to_string();
        let season_to = end.to_string();
        let period = periods::date_range(&season_from, &season_to)?;
        output.push(SeasonWindow {
            kind,
            label,
            season_from,
            season_to,
            from: current.to_string(),
            to: selected_end.to_string(),
            calendar_partial: current != start || selected_end != end,
            selected_days: ((selected_end - current).num_days() + 1) as usize,
            season_days: ((end - start).num_days() + 1) as usize,
            expected_season_intervals: ((period.end - period.start).num_seconds() / 900) as usize,
        });
        current = selected_end.succ_opt().ok_or(PeriodError::InvalidDate)?;
    }
    Ok(output)
}
pub fn daily_average(
    value: Option<&str>,
    complete: bool,
    days: usize,
) -> Result<Option<String>, CalculationError> {
    if !complete || days == 0 {
        return Ok(None);
    }
    let Some(value) = value else {
        return Ok(None);
    };
    let value: BigDecimal = value
        .parse()
        .map_err(|_| CalculationError::IncompatibleSeries)?;
    Ok(Some(
        (value / BigDecimal::from(days as u64))
            .with_scale_round(12, RoundingMode::HalfEven)
            .normalized()
            .to_plain_string(),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn winter_spans_years_includes_leap_day_and_preserves_partial_selections() {
        let w = windows("2023-12-01", "2024-02-29").unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].label, "Zima 2023/2024");
        assert_eq!(w[0].season_days, 91);
        assert!(!w[0].calendar_partial);
        let w = windows("2024-11-14", "2026-11-27").unwrap();
        assert_eq!(w.len(), 9);
        assert!(w[0].calendar_partial);
        assert!(w.last().unwrap().calendar_partial);
        for pair in w.windows(2) {
            assert_eq!(
                periods::parse_date(&pair[0].to)
                    .unwrap()
                    .succ_opt()
                    .unwrap()
                    .to_string(),
                pair[1].from
            );
        }
    }
    #[test]
    fn expected_intervals_include_dst_and_calendar_edges() {
        let w = windows("2026-01-01", "2026-12-31").unwrap();
        assert_eq!(w.len(), 5);
        assert_eq!(w[0].label, "Zima 2025/2026");
        assert_eq!(w[4].label, "Zima 2026/2027");
        assert_eq!(w[1].expected_season_intervals, 92 * 96 - 4);
        assert_eq!(w[3].expected_season_intervals, 91 * 96 + 4);
        assert!(windows("2026-02-30", "2026-03-01").is_err());
        assert!(windows("2020-01-01", "2026-01-01").is_err());
    }
    #[test]
    fn daily_averages_use_selected_calendar_days_only_with_complete_coverage() {
        assert_eq!(
            daily_average(Some("1"), true, 3).unwrap().as_deref(),
            Some("0.333333333333")
        );
        assert_eq!(
            daily_average(Some("-3"), true, 2).unwrap().as_deref(),
            Some("-1.5")
        );
        assert!(daily_average(Some("20"), false, 2).unwrap().is_none());
        assert_eq!(
            daily_average(Some("0"), true, 1).unwrap().as_deref(),
            Some("0")
        );
    }
}
