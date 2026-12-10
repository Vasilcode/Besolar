use crate::calculations::energy::{
    BalanceRollup, CalculationWindow, EnergyBalance, SeriesAnalysis, SeriesCalculator, SeriesKind,
    SeriesRollup,
};
use crate::calculations::periods::{self, Period, Resolution};
use bigdecimal::BigDecimal;
use chrono::{DateTime, Datelike, Duration, NaiveDate, SecondsFormat, TimeZone, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Grouping {
    Month,
    Year,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportMeter {
    pub id: u32,
    pub name: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportSeries {
    pub energy_kwh: Option<String>,
    pub average_power_kw: Option<String>,
    pub maximum_power_kw: Option<String>,
    pub peak_interval_end_utc: Option<String>,
    pub expected_intervals: usize,
    pub received_intervals: usize,
    pub usable_intervals: usize,
    pub missing_intervals: usize,
    pub duplicate_intervals: usize,
    pub invalid_readings: usize,
    pub annotated_intervals: usize,
    pub coverage_percent: String,
    pub complete: bool,
}
impl From<SeriesAnalysis> for ReportSeries {
    fn from(a: SeriesAnalysis) -> Self {
        let c = a.coverage;
        let v = a.available;
        Self {
            energy_kwh: v.energy_kwh,
            average_power_kw: v.average_power_kw,
            maximum_power_kw: v.maximum_power_kw,
            peak_interval_end_utc: v.peak_interval_end_utc,
            expected_intervals: c.expected_intervals,
            received_intervals: c.received_intervals,
            usable_intervals: c.usable_intervals,
            missing_intervals: c.missing_intervals,
            duplicate_intervals: c.duplicate_intervals,
            invalid_readings: c.invalid_readings,
            annotated_intervals: c.annotated_intervals,
            coverage_percent: c.usable_percent,
            complete: c.status == "complete",
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportSummary {
    pub import: ReportSeries,
    pub export: ReportSeries,
    pub matched_intervals: usize,
    pub net_import_kwh: Option<String>,
}
fn summary(analyses: [SeriesAnalysis; 2], balance: EnergyBalance) -> ReportSummary {
    let [a, b] = analyses;
    let complete =
        balance.complete && a.coverage.invalid_readings == 0 && b.coverage.invalid_readings == 0;
    ReportSummary {
        import: a.into(),
        export: b.into(),
        matched_intervals: balance.matched_intervals,
        net_import_kwh: if complete {
            balance.available.net_import_kwh
        } else {
            None
        },
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportRow {
    pub label: String,
    pub from: String,
    pub to: String,
    pub start_utc: String,
    pub end_utc: String,
    pub calendar_partial: bool,
    pub summary: ReportSummary,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<super::report_bundle::ReportEdition>,
    pub meter: ReportMeter,
    pub from: String,
    pub to: String,
    pub grouping: Grouping,
    pub timezone: String,
    pub interval_minutes: u16,
    pub timestamp_meaning: String,
    pub start_utc: String,
    pub end_utc: String,
    pub generated_at_utc: String,
    pub expires_at_utc: String,
    pub method: String,
    pub summary: ReportSummary,
    pub rows: Vec<ReportRow>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignedReport {
    pub report: ReportData,
    pub signature: String,
}
#[derive(Debug)]
pub struct ReportError;
fn iso(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}
struct Part {
    period: Period,
    label: String,
    partial: bool,
}
fn parts(period: &Period, grouping: Grouping) -> Result<Vec<Part>, ReportError> {
    if grouping == Grouping::Month {
        return periods::buckets(period, Resolution::Month)
            .map_err(|_| ReportError)
            .map(|p| {
                p.into_iter()
                    .map(|b| Part {
                        period: b.period,
                        label: b.label,
                        partial: b.calendar_partial,
                    })
                    .collect()
            });
    }
    let mut output = Vec::new();
    let mut start = period.start;
    while start < period.end {
        let year = start.with_timezone(&chrono_tz::Europe::Ljubljana).year();
        let midnight = |year| {
            chrono_tz::Europe::Ljubljana
                .from_local_datetime(
                    &NaiveDate::from_ymd_opt(year, 1, 1)
                        .ok_or(ReportError)?
                        .and_hms_opt(0, 0, 0)
                        .ok_or(ReportError)?,
                )
                .single()
                .map(|t| t.with_timezone(&Utc))
                .ok_or(ReportError)
        };
        let calendar = Period {
            start: midnight(year)?,
            end: midnight(year + 1)?,
        };
        let end = calendar.end.min(period.end);
        output.push(Part {
            period: Period { start, end },
            label: year.to_string(),
            partial: start != calendar.start || end != calendar.end,
        });
        start = end;
    }
    Ok(output)
}
fn window(p: &Period) -> Result<CalculationWindow, ReportError> {
    CalculationWindow::new(p.start.timestamp(), p.end.timestamp(), 900).map_err(|_| ReportError)
}
struct Rollups {
    series: [SeriesRollup; 2],
    balance: BalanceRollup,
}
impl Rollups {
    fn new(p: &Period) -> Result<Self, ReportError> {
        let w = window(p)?;
        Ok(Self {
            series: std::array::from_fn(|_| SeriesRollup::new(w, SeriesKind::Energy)),
            balance: BalanceRollup::new(w),
        })
    }
    fn push(&mut self, c: &[SeriesCalculator; 2]) -> Result<(), ReportError> {
        for (s, c) in self.series.iter_mut().zip(c) {
            s.push(c).map_err(|_| ReportError)?;
        }
        self.balance.push(&c[0], &c[1]).map_err(|_| ReportError)
    }
    fn finish(self) -> Result<ReportSummary, ReportError> {
        let [a, b] = self.series;
        Ok(summary(
            [
                a.finish().map_err(|_| ReportError)?,
                b.finish().map_err(|_| ReportError)?,
            ],
            self.balance.finish().map_err(|_| ReportError)?,
        ))
    }
}
pub struct ReportAccumulator {
    pub period: Period,
    from: String,
    to: String,
    grouping: Grouping,
    parts: Vec<Part>,
    index: usize,
    hour: DateTime<Utc>,
    last: Option<i64>,
    calculators: [SeriesCalculator; 2],
    total: Rollups,
    current: Option<Rollups>,
    rows: Vec<ReportRow>,
}
fn calculators(start: DateTime<Utc>) -> Result<[SeriesCalculator; 2], ReportError> {
    let w = CalculationWindow::new(
        start.timestamp(),
        (start + Duration::hours(1)).timestamp(),
        900,
    )
    .map_err(|_| ReportError)?;
    Ok(std::array::from_fn(|_| {
        SeriesCalculator::new(w, SeriesKind::Energy)
    }))
}
impl ReportAccumulator {
    pub fn new(from: &str, to: &str, grouping: Grouping) -> Result<Self, ReportError> {
        let period = periods::date_range(from, to).map_err(|_| ReportError)?;
        let parts = parts(&period, grouping)?;
        let current = Rollups::new(&parts[0].period)?;
        let hour = period.start;
        Ok(Self {
            total: Rollups::new(&period)?,
            current: Some(current),
            calculators: calculators(hour)?,
            period,
            from: from.to_string(),
            to: to.to_string(),
            grouping,
            parts,
            index: 0,
            hour,
            last: None,
            rows: Vec::new(),
        })
    }
    pub fn observe(
        &mut self,
        end: i64,
        direction: usize,
        energy: &BigDecimal,
        annotated: bool,
    ) -> Result<(), ReportError> {
        if direction > 1
            || end <= self.period.start.timestamp()
            || end > self.period.end.timestamp()
            || self.last.is_some_and(|last| end < last)
        {
            return Err(ReportError);
        }
        self.last = Some(end);
        while end > (self.hour + Duration::hours(1)).timestamp() {
            self.flush()?;
        }
        self.calculators[direction].observe(end, energy, annotated);
        Ok(())
    }
    fn flush(&mut self) -> Result<(), ReportError> {
        self.total.push(&self.calculators)?;
        self.current
            .as_mut()
            .ok_or(ReportError)?
            .push(&self.calculators)?;
        self.hour += Duration::hours(1);
        if self.hour == self.parts[self.index].period.end {
            let p = &self.parts[self.index];
            let summary = self.current.take().ok_or(ReportError)?.finish()?;
            self.rows.push(ReportRow {
                label: p.label.clone(),
                from: p
                    .period
                    .start
                    .with_timezone(&chrono_tz::Europe::Ljubljana)
                    .format("%Y-%m-%d")
                    .to_string(),
                to: (p.period.end - Duration::seconds(1))
                    .with_timezone(&chrono_tz::Europe::Ljubljana)
                    .format("%Y-%m-%d")
                    .to_string(),
                start_utc: iso(p.period.start),
                end_utc: iso(p.period.end),
                calendar_partial: p.partial,
                summary,
            });
            self.index += 1;
            if let Some(p) = self.parts.get(self.index) {
                self.current = Some(Rollups::new(&p.period)?);
            }
        }
        if self.hour < self.period.end {
            self.calculators = calculators(self.hour)?;
        }
        Ok(())
    }
    pub fn finish(
        mut self,
        meter: ReportMeter,
        now: DateTime<Utc>,
    ) -> Result<ReportData, ReportError> {
        while self.hour < self.period.end {
            self.flush()?;
        }
        Ok(ReportData {
            edition: None,
            meter,
            from: self.from,
            to: self.to,
            grouping: self.grouping,
            timezone: "Europe/Ljubljana".into(),
            interval_minutes: 15,
            timestamp_meaning: "intervalEnd".into(),
            start_utc: iso(self.period.start),
            end_utc: iso(self.period.end),
            generated_at_utc: iso(now),
            expires_at_utc: iso(now + Duration::minutes(30)),
            method: "energyReportV1".into(),
            summary: self.total.finish()?,
            rows: self.rows,
        })
    }
}

pub fn csv_cell(value: &str, text: bool) -> String {
    let trimmed = value.trim_start_matches(|c: char| c.is_whitespace() || c.is_control());
    let protect = text && trimmed.starts_with(['=', '+', '-', '@']);
    format!(
        "\"{}{}\"",
        if protect { "'" } else { "" },
        value.replace('"', "\"\"")
    )
}
pub fn csv_line(values: &[(String, bool)]) -> String {
    values
        .iter()
        .map(|(v, t)| csv_cell(v, *t))
        .collect::<Vec<_>>()
        .join(";")
        + "\r\n"
}
pub fn report_csv(report: &ReportData) -> Vec<u8> {
    let mut out = String::from("\u{feff}");
    let header = [
        "vrsta_vrstice",
        "merilno_mesto_id",
        "merilno_mesto",
        "obdobje",
        "od",
        "do_vkljucno",
        "zacetek_utc",
        "konec_utc",
        "casovni_pas",
        "del_koledarskega_obdobja",
        "prevzem_kwh",
        "oddaja_kwh",
        "razlika_kwh_samo_popolna",
        "odjem_povprecna_moc_kw",
        "odjem_najvisja_15min_moc_kw",
        "odjem_konec_konice_utc",
        "oddaja_povprecna_moc_kw",
        "oddaja_najvisja_15min_moc_kw",
        "oddaja_konec_konice_utc",
        "odjem_uporabni_intervali",
        "odjem_pricakovani_intervali",
        "odjem_prejetih",
        "odjem_manjka",
        "odjem_podvojeni",
        "odjem_neveljavni",
        "odjem_z_oznako",
        "oddaja_uporabni_intervali",
        "oddaja_pricakovani_intervali",
        "oddaja_prejetih",
        "oddaja_manjka",
        "oddaja_podvojeni",
        "oddaja_neveljavni",
        "oddaja_z_oznako",
        "skupni_uporabni_intervali",
        "pripravljeno_utc",
    ];
    out += &csv_line(
        &header
            .iter()
            .map(|v| (v.to_string(), true))
            .collect::<Vec<_>>(),
    );
    let mut add = |kind: &str,
                   label: &str,
                   from: &str,
                   to: &str,
                   start: &str,
                   end: &str,
                   partial: bool,
                   s: &ReportSummary| {
        let mut v = vec![
            (kind.to_string(), true),
            (report.meter.id.to_string(), false),
            (report.meter.name.clone(), true),
            (label.to_string(), true),
            (from.to_string(), true),
            (to.to_string(), true),
            (start.to_string(), true),
            (end.to_string(), true),
            (report.timezone.clone(), true),
            (partial.to_string(), true),
            (s.import.energy_kwh.clone().unwrap_or_default(), false),
            (s.export.energy_kwh.clone().unwrap_or_default(), false),
            (s.net_import_kwh.clone().unwrap_or_default(), false),
            (s.import.average_power_kw.clone().unwrap_or_default(), false),
            (s.import.maximum_power_kw.clone().unwrap_or_default(), false),
            (
                s.import.peak_interval_end_utc.clone().unwrap_or_default(),
                true,
            ),
        ];
        v.push((s.export.average_power_kw.clone().unwrap_or_default(), false));
        v.push((s.export.maximum_power_kw.clone().unwrap_or_default(), false));
        v.push((
            s.export.peak_interval_end_utc.clone().unwrap_or_default(),
            true,
        ));
        for x in [&s.import, &s.export] {
            for n in [
                x.usable_intervals,
                x.expected_intervals,
                x.received_intervals,
                x.missing_intervals,
                x.duplicate_intervals,
                x.invalid_readings,
                x.annotated_intervals,
            ] {
                v.push((n.to_string(), false));
            }
        }
        v.push((s.matched_intervals.to_string(), false));
        v.push((report.generated_at_utc.clone(), true));
        out += &csv_line(&v);
    };
    add(
        "summary",
        "celotni izbor",
        &report.from,
        &report.to,
        &report.start_utc,
        &report.end_utc,
        false,
        &report.summary,
    );
    for r in &report.rows {
        add(
            "period",
            &r.label,
            &r.from,
            &r.to,
            &r.start_utc,
            &r.end_utc,
            r.calendar_partial,
            &r.summary,
        );
    }
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn filled(from: &str, to: &str, grouping: Grouping, value: &str) -> ReportData {
        let mut a = ReportAccumulator::new(from, to, grouping).unwrap();
        let mut end = a.period.start.timestamp() + 900;
        let last = a.period.end.timestamp();
        while end <= last {
            a.observe(end, 0, &value.parse().unwrap(), true).unwrap();
            a.observe(end, 1, &"0.25".parse().unwrap(), false).unwrap();
            end += 900;
        }
        a.finish(
            ReportMeter {
                id: 1,
                name: "Čista hiša".into(),
            },
            DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn month_and_year_reports_preserve_exact_summary_and_calendar_edges() {
        for group in [Grouping::Month, Grouping::Year] {
            let r = filled("2025-12-31", "2026-02-01", group, "1");
            assert_eq!(r.summary.import.energy_kwh.as_deref(), Some("3168"));
            assert_eq!(r.summary.export.energy_kwh.as_deref(), Some("792"));
            assert_eq!(r.summary.net_import_kwh.as_deref(), Some("2376"));
            assert_eq!(r.rows.len(), if group == Grouping::Month { 3 } else { 2 });
            assert!(r.rows.first().unwrap().calendar_partial);
            assert!(r.rows.last().unwrap().calendar_partial);
            assert_eq!(r.rows[0].from, "2025-12-31");
            assert_eq!(r.rows.last().unwrap().to, "2026-02-01");
        }
    }
    #[test]
    fn dst_preserves_92_and_100_intervals_with_no_added_or_lost_energy() {
        for (day, count) in [("2026-03-29", 92), ("2026-10-25", 100)] {
            let r = filled(day, day, Grouping::Month, "1");
            assert_eq!(r.summary.import.expected_intervals, count);
            assert_eq!(r.summary.import.energy_kwh, Some(count.to_string()));
            assert_eq!(r.summary.import.average_power_kw.as_deref(), Some("4"));
            assert_eq!(r.summary.matched_intervals, count);
        }
    }
    #[test]
    fn missing_and_invalid_values_do_not_create_full_balance() {
        let mut a = ReportAccumulator::new("2026-11-27", "2026-11-27", Grouping::Month).unwrap();
        let start = a.period.start.timestamp();
        a.observe(start + 900, 0, &0.into(), true).unwrap();
        a.observe(start + 900, 1, &1.into(), false).unwrap();
        a.observe(start + 1800, 0, &(-1).into(), false).unwrap();
        a.observe(start + 2700, 0, &1.into(), false).unwrap();
        a.observe(start + 2700, 0, &1.into(), false).unwrap();
        let r = a
            .finish(
                ReportMeter {
                    id: 1,
                    name: "Demo".into(),
                },
                Utc::now(),
            )
            .unwrap();
        assert_eq!(r.summary.import.energy_kwh.as_deref(), Some("0"));
        assert_eq!(r.summary.import.invalid_readings, 1);
        assert_eq!(r.summary.import.duplicate_intervals, 1);
        assert_eq!(r.summary.import.annotated_intervals, 1);
        assert!(r.summary.net_import_kwh.is_none());
        assert_eq!(r.summary.matched_intervals, 1);
    }
    #[test]
    fn empty_is_not_zero_and_precision_is_not_lost() {
        let a = ReportAccumulator::new("2030-01-01", "2030-01-01", Grouping::Year).unwrap();
        let r = a
            .finish(
                ReportMeter {
                    id: 1,
                    name: "Demo".into(),
                },
                Utc::now(),
            )
            .unwrap();
        assert!(r.summary.import.energy_kwh.is_none());
        assert!(r.summary.import.maximum_power_kw.is_none());
        assert!(r.summary.net_import_kwh.is_none());
        let r = filled(
            "2026-11-27",
            "2026-11-27",
            Grouping::Month,
            "9007199254740993.00000000000000000001",
        );
        assert_eq!(
            r.summary.import.energy_kwh.as_deref(),
            Some("864691128455135328.00000000000000000096")
        );
    }
    #[test]
    fn csv_quotes_and_formula_protection_preserve_numeric_values() {
        assert_eq!(csv_cell(" =CMD()", true), "\"' =CMD()\"");
        assert_eq!(csv_cell("\t@SUM(1)", true), "\"'\t@SUM(1)\"");
        assert_eq!(csv_cell("-2.5", false), "\"-2.5\"");
        assert_eq!(csv_cell("Hiša \"A\"", true), "\"Hiša \"\"A\"\"\"");
        let r = filled("2026-11-27", "2026-11-27", Grouping::Month, "1");
        let csv = String::from_utf8(report_csv(&r)).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("Čista hiša"));
        assert_eq!(csv.lines().count(), 3);
    }
    #[test]
    fn full_month_and_year_flags_and_range_limits_are_correct() {
        let r = filled("2026-01-01", "2026-12-31", Grouping::Year, "1");
        assert_eq!(r.rows.len(), 1);
        assert!(!r.rows[0].calendar_partial);
        assert_eq!(r.summary.import.usable_intervals, 365 * 96);
        for (from, to) in [("1000-05-01", "1000-05-02"), ("9999-12-01", "9999-12-30")] {
            let a = ReportAccumulator::new(from, to, Grouping::Year).unwrap();
            let r = a
                .finish(
                    ReportMeter {
                        id: 1,
                        name: "Demo".into(),
                    },
                    Utc::now(),
                )
                .unwrap();
            assert_eq!(r.rows.len(), 1);
            assert!(r.rows[0].calendar_partial);
        }
        assert!(ReportAccumulator::new("2020-01-01", "2026-12-31", Grouping::Month).is_err());
        assert!(ReportAccumulator::new("2026-02-30", "2026-03-01", Grouping::Month).is_err());
        let mut a = ReportAccumulator::new("2026-11-27", "2026-11-27", Grouping::Month).unwrap();
        let t = a.period.start.timestamp();
        assert!(a.observe(t, 0, &1.into(), false).is_err());
        assert!(a.observe(t + 900, 2, &1.into(), false).is_err());
        a.observe(t + 1800, 0, &1.into(), false).unwrap();
        assert!(a.observe(t + 900, 0, &1.into(), false).is_err());
    }
}
