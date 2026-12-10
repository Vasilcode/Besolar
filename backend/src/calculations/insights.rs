use super::{
    duration::{DurationAccumulator, DurationSeries},
    energy::{CalculationWindow, SeriesAnalysis, SeriesCalculator, SeriesKind},
    night::{NightAccumulator, NightAnalysis},
    patterns::{PatternAccumulator, PatternAnalysis},
    periods::Period,
    quality::QualityRollup,
};
use bigdecimal::BigDecimal;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::Serialize;

#[derive(Debug)]
pub struct InsightError;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub key: &'static str,
    pub value: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    pub start_utc: String,
    pub end_utc: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub kind: &'static str,
    pub priority: &'static str,
    pub direction: &'static str,
    pub source: &'static str,
    pub evidence: Vec<Evidence>,
    pub focus: Option<Focus>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InsightSeries {
    pub direction: &'static str,
    pub analysis: SeriesAnalysis,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InsightReport {
    pub series: Vec<InsightSeries>,
    pub findings: Vec<Finding>,
}
fn fact(key: &'static str, value: impl ToString) -> Evidence {
    Evidence {
        key,
        value: value.to_string(),
    }
}
fn iso(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Secs, true)
}
fn finding(
    kind: &'static str,
    priority: &'static str,
    direction: &'static str,
    source: &'static str,
    evidence: Vec<Evidence>,
    focus: Option<Focus>,
) -> Finding {
    Finding {
        id: format!("{kind}:{direction}"),
        kind,
        priority,
        direction,
        source,
        evidence,
        focus,
    }
}
fn positive(value: &str) -> bool {
    value.parse::<BigDecimal>().is_ok_and(|v| v > 0)
}

fn evaluate(
    analyses: [SeriesAnalysis; 2],
    night: &NightAnalysis,
    patterns: &PatternAnalysis,
    loads: &[DurationSeries; 2],
) -> InsightReport {
    let mut findings = Vec::new();
    for (i, analysis) in analyses.iter().enumerate() {
        let direction = if i == 0 { "import" } else { "export" };
        let c = &analysis.coverage;
        if c.usable_intervals == 0 {
            findings.push(finding(
                "noData",
                "data",
                direction,
                "quality",
                vec![
                    fact("missingIntervals", c.missing_intervals),
                    fact("duplicateIntervals", c.duplicate_intervals),
                    fact("invalidReadings", c.invalid_readings),
                ],
                None,
            ));
            continue;
        }
        if c.status != "complete" {
            findings.push(finding(
                "incompleteData",
                "data",
                direction,
                "quality",
                vec![
                    fact("missingIntervals", c.missing_intervals),
                    fact("duplicateIntervals", c.duplicate_intervals),
                    fact("invalidReadings", c.invalid_readings),
                ],
                None,
            ));
        }
        if c.annotated_intervals > 0 {
            findings.push(finding(
                "qualityAnnotations",
                "information",
                direction,
                "quality",
                vec![fact("annotatedIntervals", c.annotated_intervals)],
                None,
            ));
        }
        let (counts, runs) = if i == 0 {
            (&patterns.summary.import, &patterns.summary.import_runs)
        } else {
            (&patterns.summary.export, &patterns.summary.export_runs)
        };
        let history_facts = vec![
            fact("comparableHours", counts.comparable_hours),
            fact("aboveHours", counts.above_hours),
            fact("belowHours", counts.below_hours),
            fact(
                "insufficientHistoryHours",
                counts.insufficient_history_hours,
            ),
            fact("incompleteHours", counts.incomplete_hours),
        ];
        if let Some(run) = runs
            .iter()
            .max_by(|a, b| a.days.cmp(&b.days).then_with(|| b.from.cmp(&a.from)))
        {
            let mut evidence = history_facts;
            evidence.push(fact("runDays", run.days));
            evidence.push(fact("affectedHours", run.affected_hours));
            let p = crate::calculations::periods::date_range(&run.from, &run.to).unwrap();
            findings.push(finding(
                if run.direction == "above" {
                    "persistentAbove"
                } else {
                    "persistentBelow"
                },
                "review",
                direction,
                "patterns",
                evidence,
                Some(Focus {
                    start_utc: iso(p.start),
                    end_utc: iso(p.end),
                }),
            ));
        } else if counts.above_hours + counts.below_hours > 0 {
            findings.push(finding(
                "historicalDeviation",
                "review",
                direction,
                "patterns",
                history_facts,
                None,
            ));
        } else {
            findings.push(finding(
                if counts.comparable_hours > 0 {
                    "historicalWithinRange"
                } else {
                    "historyUnavailable"
                },
                "information",
                direction,
                "patterns",
                history_facts,
                None,
            ));
        }
        let load = &loads[i];
        let threshold = &load.threshold;
        if threshold.above_intervals > 0 {
            let mut evidence = vec![
                fact("thresholdKw", &threshold.power_kw),
                fact("aboveIntervals", threshold.above_intervals),
                fact(
                    "aboveDurationHours",
                    threshold.above_hours.as_ref().unwrap(),
                ),
                fact("abovePercent", threshold.above_percent.as_ref().unwrap()),
                fact("aboveEnergyKwh", threshold.energy_kwh.as_ref().unwrap()),
                fact("runCount", threshold.runs.total),
            ];
            let focus = threshold.runs.longest.as_ref().map(|run| {
                evidence.push(fact("longestHours", &run.hours));
                Focus {
                    start_utc: run.start_utc.clone(),
                    end_utc: run.end_utc.clone(),
                }
            });
            findings.push(finding(
                "thresholdDuration",
                "review",
                direction,
                "load",
                evidence,
                focus,
            ));
        } else if let Some(peak) = load.peaks.items.first() {
            findings.push(finding(
                if positive(&peak.power_kw) {
                    "measuredMaximum"
                } else {
                    "zeroMeasurements"
                },
                "information",
                direction,
                "load",
                vec![
                    fact("maximumPowerKw", &peak.power_kw),
                    fact("maximumOccurrences", load.peaks.maximum_occurrences),
                    fact("thresholdKw", &threshold.power_kw),
                ],
                Some(Focus {
                    start_utc: peak.start_utc.clone(),
                    end_utc: peak.end_utc.clone(),
                }),
            ));
        }
    }
    if analyses[0].coverage.usable_intervals > 0 {
        let baseline = &night.summary.baseline;
        let mut evidence = vec![
            fact("eligibleNights", baseline.eligible_nights),
            fact("minimumNights", baseline.minimum_nights),
        ];
        if let Some(value) = &baseline.estimate_kw {
            evidence.insert(0, fact("baselineKw", value));
        }
        findings.push(finding(
            if baseline.estimate_kw.is_some() {
                "nightBaseline"
            } else {
                "nightBaselineUnavailable"
            },
            "information",
            "import",
            "night",
            evidence,
            None,
        ));
    }
    findings.sort_by_key(|f| match f.priority {
        "data" => 0,
        "review" => 1,
        _ => 2,
    });
    InsightReport {
        series: analyses
            .into_iter()
            .enumerate()
            .map(|(i, analysis)| InsightSeries {
                direction: if i == 0 { "import" } else { "export" },
                analysis,
            })
            .collect(),
        findings,
    }
}

pub struct InsightsAccumulator {
    pub analysis_period: Period,
    pub history_period: Period,
    pub reference_from: String,
    pub reference_to: String,
    patterns: PatternAccumulator,
    quality: [QualityRollup; 2],
    loads: [DurationAccumulator; 2],
    night: NightAccumulator,
    hour: DateTime<Utc>,
    calculators: [SeriesCalculator; 2],
    last: Option<i64>,
}
fn calculators(start: DateTime<Utc>) -> Result<[SeriesCalculator; 2], InsightError> {
    let w = CalculationWindow::new(
        start.timestamp(),
        (start + Duration::hours(1)).timestamp(),
        900,
    )
    .map_err(|_| InsightError)?;
    Ok(std::array::from_fn(|_| {
        SeriesCalculator::new(w, SeriesKind::Energy)
    }))
}
impl InsightsAccumulator {
    pub fn new(
        from: &str,
        to: &str,
        threshold: BigDecimal,
        start_hour: u8,
        end_hour: u8,
    ) -> Result<Self, InsightError> {
        let patterns = PatternAccumulator::new(from, to).map_err(|_| InsightError)?;
        let period = patterns.analysis_period.clone();
        let history = patterns.history_period.clone();
        let w = CalculationWindow::new(period.start.timestamp(), period.end.timestamp(), 900)
            .map_err(|_| InsightError)?;
        let loads = [
            DurationAccumulator::new(w, threshold.clone()).map_err(|_| InsightError)?,
            DurationAccumulator::new(w, threshold).map_err(|_| InsightError)?,
        ];
        Ok(Self {
            analysis_period: period.clone(),
            history_period: history.clone(),
            reference_from: patterns.reference_from.clone(),
            reference_to: patterns.reference_to.clone(),
            patterns,
            quality: std::array::from_fn(|_| QualityRollup::new(w, SeriesKind::Energy)),
            loads,
            night: NightAccumulator::new(&period, start_hour, end_hour)
                .map_err(|_| InsightError)?,
            hour: history.start,
            calculators: calculators(history.start)?,
            last: None,
        })
    }
    pub fn observe(
        &mut self,
        end: i64,
        direction: usize,
        energy: &BigDecimal,
        annotated: bool,
    ) -> Result<(), InsightError> {
        if direction > 1
            || end <= self.history_period.start.timestamp()
            || end > self.history_period.end.timestamp()
            || self.last.is_some_and(|last| end < last)
        {
            return Err(InsightError);
        }
        self.last = Some(end);
        while end > (self.hour + Duration::hours(1)).timestamp() {
            self.flush()?;
        }
        self.calculators[direction].observe(end, energy, annotated);
        if end > self.analysis_period.start.timestamp() {
            self.night
                .observe(end, direction, energy, annotated)
                .map_err(|_| InsightError)?;
        }
        Ok(())
    }
    fn flush(&mut self) -> Result<(), InsightError> {
        self.patterns
            .push(
                self.hour,
                [
                    &self.calculators[0].analysis(),
                    &self.calculators[1].analysis(),
                ],
            )
            .map_err(|_| InsightError)?;
        if self.hour >= self.analysis_period.start {
            for i in 0..2 {
                self.quality[i]
                    .push(&self.calculators[i])
                    .map_err(|_| InsightError)?;
                self.loads[i]
                    .push(&self.calculators[i])
                    .map_err(|_| InsightError)?;
            }
        }
        self.hour += Duration::hours(1);
        if self.hour < self.history_period.end {
            self.calculators = calculators(self.hour)?;
        }
        Ok(())
    }
    pub fn finish(mut self) -> Result<InsightReport, InsightError> {
        while self.hour < self.history_period.end {
            self.flush()?;
        }
        let [a, b] = self.quality;
        let analyses = [
            a.finish().map_err(|_| InsightError)?.analysis,
            b.finish().map_err(|_| InsightError)?.analysis,
        ];
        let [a, b] = self.loads;
        let loads = [
            a.finish("import").map_err(|_| InsightError)?,
            b.finish("export").map_err(|_| InsightError)?,
        ];
        let night = self.night.finish().map_err(|_| InsightError)?;
        let patterns = self.patterns.finish().map_err(|_| InsightError)?;
        Ok(evaluate(analyses, &night, &patterns, &loads))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn filled(
        from: &str,
        to: &str,
        history: &str,
        current: &str,
        annotated: bool,
    ) -> InsightReport {
        let mut a = InsightsAccumulator::new(from, to, 5.into(), 22, 6).unwrap();
        let mut end = a.history_period.start.timestamp() + 900;
        let start = a.analysis_period.start.timestamp();
        let last = a.analysis_period.end.timestamp();
        while end <= last {
            a.observe(
                end,
                0,
                &(if end > start { current } else { history })
                    .parse()
                    .unwrap(),
                annotated && end > start,
            )
            .unwrap();
            a.observe(end, 1, &0.into(), false).unwrap();
            end += 900;
        }
        a.finish().unwrap()
    }
    fn get<'a>(r: &'a InsightReport, kind: &str, direction: &str) -> &'a Finding {
        r.findings
            .iter()
            .find(|f| f.kind == kind && f.direction == direction)
            .unwrap()
    }
    fn value<'a>(f: &'a Finding, key: &str) -> &'a str {
        &f.evidence.iter().find(|e| e.key == key).unwrap().value
    }
    #[test]
    fn complete_data_produces_traceable_rules_and_prioritizes_review() {
        let r = filled("2026-11-21", "2026-11-27", "0.25", "2", true);
        assert_eq!(r.findings.len(), 6);
        assert_eq!(r.findings[0].priority, "review");
        assert_eq!(value(get(&r, "persistentAbove", "import"), "runDays"), "7");
        assert_eq!(
            value(get(&r, "persistentAbove", "import"), "affectedHours"),
            "168"
        );
        let f = get(&r, "thresholdDuration", "import");
        assert_eq!(value(f, "aboveDurationHours"), "168");
        assert_eq!(value(f, "aboveEnergyKwh"), "1344");
        assert_eq!(value(f, "longestHours"), "168");
        assert_eq!(value(get(&r, "nightBaseline", "import"), "baselineKw"), "8");
        assert_eq!(
            value(
                get(&r, "qualityAnnotations", "import"),
                "annotatedIntervals"
            ),
            "672"
        );
        assert_eq!(
            value(get(&r, "zeroMeasurements", "export"), "maximumPowerKw"),
            "0"
        );
    }
    #[test]
    fn empty_data_has_only_data_limitations_without_invented_zero_results() {
        let a = InsightsAccumulator::new("2030-01-01", "2030-01-02", 5.into(), 22, 6).unwrap();
        let r = a.finish().unwrap();
        assert_eq!(r.findings.len(), 2);
        assert!(
            r.findings
                .iter()
                .all(|f| f.kind == "noData" && f.focus.is_none())
        );
        assert!(
            r.series
                .iter()
                .all(|s| s.analysis.available.maximum_power_kw.is_none())
        );
    }
    #[test]
    fn zero_is_observed_data_and_single_day_has_no_fabricated_night_baseline() {
        let r = filled("2026-11-27", "2026-11-27", "0", "0", false);
        assert_eq!(
            value(get(&r, "zeroMeasurements", "import"), "maximumOccurrences"),
            "96"
        );
        assert_eq!(
            value(
                get(&r, "nightBaselineUnavailable", "import"),
                "eligibleNights"
            ),
            "0"
        );
        assert!(
            r.findings
                .iter()
                .all(|f| f.kind != "thresholdDuration" && f.kind != "historicalDeviation")
        );
    }
    #[test]
    fn incomplete_history_and_current_measurements_remain_distinct() {
        let mut a = InsightsAccumulator::new("2024-11-14", "2024-11-14", 5.into(), 22, 6).unwrap();
        let t = a.analysis_period.start.timestamp();
        a.observe(t + 900, 0, &1.into(), true).unwrap();
        a.observe(t + 1800, 0, &2.into(), false).unwrap();
        a.observe(t + 1800, 0, &2.into(), false).unwrap();
        a.observe(t + 2700, 0, &(-1).into(), false).unwrap();
        let r = a.finish().unwrap();
        let f = get(&r, "incompleteData", "import");
        assert_eq!(value(f, "duplicateIntervals"), "1");
        assert_eq!(value(f, "invalidReadings"), "1");
        assert_eq!(value(f, "missingIntervals"), "93");
        assert_eq!(
            get(&r, "historyUnavailable", "import").priority,
            "information"
        );
        assert!(r.findings[..2].iter().all(|f| f.priority == "data"));
        assert_eq!(
            value(get(&r, "measuredMaximum", "import"), "maximumPowerKw"),
            "4"
        );
    }
    #[test]
    fn dst_duration_and_high_precision_match_underlying_calculations() {
        for (day, hours) in [("2026-03-29", "23"), ("2026-10-25", "25")] {
            let r = filled(day, day, "0", "2", false);
            let f = get(&r, "thresholdDuration", "import");
            assert_eq!(value(f, "aboveDurationHours"), hours);
            assert_eq!(value(f, "longestHours"), hours);
        }
        let r = filled(
            "2026-11-27",
            "2026-11-27",
            "0",
            "9007199254740993.00000000000000000001",
            false,
        );
        let f = get(&r, "thresholdDuration", "import");
        assert_eq!(
            value(f, "aboveEnergyKwh"),
            "864691128455135328.00000000000000000096"
        );
    }
    #[test]
    fn invalid_ranges_settings_and_out_of_order_input_are_rejected() {
        assert!(InsightsAccumulator::new("2026-01-01", "2026-02-01", 5.into(), 22, 6).is_err());
        assert!(InsightsAccumulator::new("2026-01-01", "2026-01-01", (-1).into(), 22, 6).is_err());
        assert!(InsightsAccumulator::new("2026-01-01", "2026-01-01", 5.into(), 6, 6).is_err());
        let mut a = InsightsAccumulator::new("2026-01-01", "2026-01-01", 5.into(), 22, 6).unwrap();
        let t = a.analysis_period.start.timestamp();
        assert!(a.observe(t, 2, &1.into(), false).is_err());
        a.observe(t + 900, 0, &1.into(), false).unwrap();
        assert!(a.observe(t, 0, &1.into(), false).is_err());
    }
}
