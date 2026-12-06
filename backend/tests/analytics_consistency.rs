use backend::{
    duration::DurationAccumulator,
    energy::{CalculationWindow, SeriesCalculator, SeriesKind, energy_balance},
    insights::InsightsAccumulator,
    night::NightAccumulator,
    patterns::PatternAccumulator,
    periods,
    quality::QualityRollup,
    reports::{Grouping, ReportAccumulator, ReportMeter},
};
use bigdecimal::BigDecimal;
use chrono::{Duration, Utc};
use serde_json::to_value;
use std::collections::BTreeMap;

#[derive(Clone)]
struct Reading {
    end: i64,
    direction: usize,
    energy: BigDecimal,
    annotated: bool,
}
fn reading(start: i64, slot: i64, direction: usize, energy: &str, annotated: bool) -> Reading {
    Reading {
        end: start + slot * 900,
        direction,
        energy: energy.parse().unwrap(),
        annotated,
    }
}
fn check(from: &str, to: &str, mut rows: Vec<Reading>) {
    let p = periods::date_range(from, to).unwrap();
    let start = p.start.timestamp();
    let end = p.end.timestamp();
    let expected = ((end - start) / 900) as usize;
    rows.sort_by_key(|r| r.end);
    let window = CalculationWindow::new(start, end, 900).unwrap();
    let mut calculators: [_; 2] =
        std::array::from_fn(|_| SeriesCalculator::new(window, SeriesKind::Energy));
    let mut report = ReportAccumulator::new(from, to, Grouping::Month).unwrap();
    let mut insights = InsightsAccumulator::new(from, to, 1.into(), 22, 6).unwrap();
    let mut night = NightAccumulator::new(&p, 22, 6).unwrap();
    for r in &rows {
        calculators[r.direction].observe(r.end, &r.energy, r.annotated);
        report
            .observe(r.end, r.direction, &r.energy, r.annotated)
            .unwrap();
        insights
            .observe(r.end, r.direction, &r.energy, r.annotated)
            .unwrap();
        night
            .observe(r.end, r.direction, &r.energy, r.annotated)
            .unwrap();
    }
    let report = report
        .finish(
            ReportMeter {
                id: 1,
                name: "Kontrola".into(),
            },
            Utc::now(),
        )
        .unwrap();
    let insights = insights.finish().unwrap();
    let balance = energy_balance(&calculators[0], &calculators[1]).unwrap();
    let mut usable: [BTreeMap<i64, &Reading>; 2] = std::array::from_fn(|_| BTreeMap::new());
    for i in 0..2 {
        let source: Vec<_> = rows.iter().filter(|r| r.direction == i).collect();
        let mut missing = 0;
        let mut duplicates = 0;
        for slot in 1..=expected {
            let end = start + slot as i64 * 900;
            let at: Vec<_> = source.iter().copied().filter(|r| r.end == end).collect();
            match at.as_slice() {
                [] => missing += 1,
                [r] if r.energy >= 0 => {
                    usable[i].insert(end, r);
                }
                [_] => {}
                _ => duplicates += 1,
            }
        }
        let invalid = source
            .iter()
            .filter(|r| (r.end - start) % 900 != 0 || r.energy < 0)
            .count();
        let a = calculators[i].analysis();
        assert_eq!(a.coverage.expected_intervals, expected);
        assert_eq!(a.coverage.usable_intervals, usable[i].len());
        assert_eq!(a.coverage.missing_intervals, missing);
        assert_eq!(a.coverage.duplicate_intervals, duplicates);
        assert_eq!(a.coverage.invalid_readings, invalid);
        assert_eq!(
            a.coverage.status == "complete",
            usable[i].len() == expected && invalid == 0
        );
        let mut quality = QualityRollup::new(window, SeriesKind::Energy);
        quality.push(&calculators[i]).unwrap();
        let q = quality.finish().unwrap();
        assert_eq!(to_value(&q.analysis).unwrap(), to_value(&a).unwrap());
        assert_eq!(
            q.zero_intervals,
            usable[i].values().filter(|r| r.energy == 0).count()
        );
        let mut duration = DurationAccumulator::new(window, 1.into()).unwrap();
        duration.push(&calculators[i]).unwrap();
        let d = duration
            .finish(if i == 0 { "import" } else { "export" })
            .unwrap();
        assert_eq!(to_value(&d.analysis).unwrap(), to_value(&a).unwrap());
        assert_eq!(
            to_value(&insights.series[i].analysis).unwrap(),
            to_value(&a).unwrap()
        );
        let summary = if i == 0 {
            &report.summary.import
        } else {
            &report.summary.export
        };
        assert_eq!(summary.energy_kwh, a.available.energy_kwh);
        assert_eq!(summary.average_power_kw, a.available.average_power_kw);
        assert_eq!(summary.maximum_power_kw, a.available.maximum_power_kw);
        assert_eq!(
            summary.peak_interval_end_utc,
            a.available.peak_interval_end_utc
        );
        assert_eq!(summary.complete, a.coverage.status == "complete");
        assert_eq!(summary.invalid_readings, invalid);
        let sum: BigDecimal = usable[i].values().map(|r| r.energy.clone()).sum();
        assert_eq!(
            a.available
                .energy_kwh
                .as_ref()
                .map(|v| v.parse::<BigDecimal>().unwrap()),
            (!usable[i].is_empty()).then_some(sum)
        );
        let above: Vec<_> = usable[i].values().filter(|r| &r.energy * 4 > 1).collect();
        assert_eq!(d.threshold.above_intervals, above.len());
        let mut runs = 0;
        let mut previous = None;
        for r in above {
            if previous != Some(r.end - 900) {
                runs += 1;
            }
            previous = Some(r.end);
        }
        assert_eq!(d.threshold.runs.total, runs);
    }
    let matched: Vec<_> = usable[0]
        .keys()
        .filter(|end| usable[1].contains_key(end))
        .collect();
    assert_eq!(balance.matched_intervals, matched.len());
    let complete = calculators
        .iter()
        .all(|c| c.analysis().coverage.status == "complete");
    assert_eq!(balance.complete, complete);
    assert_eq!(report.summary.matched_intervals, matched.len());
    assert_eq!(report.summary.net_import_kwh.is_some(), complete);
    if !matched.is_empty() {
        let net: BigDecimal = matched
            .iter()
            .map(|&&end| &usable[0][&end].energy - &usable[1][&end].energy)
            .sum();
        assert_eq!(
            balance
                .available
                .net_import_kwh
                .unwrap()
                .parse::<BigDecimal>()
                .unwrap(),
            net
        );
    }
    let night = night.finish().unwrap();
    for n in &night.nights {
        let a = chrono::DateTime::parse_from_rfc3339(&n.start_utc)
            .unwrap()
            .timestamp();
        let b = chrono::DateTime::parse_from_rfc3339(&n.end_utc)
            .unwrap()
            .timestamp();
        for (i, v) in [&n.import, &n.export].into_iter().enumerate() {
            let values: Vec<_> = usable[i]
                .range((std::ops::Bound::Excluded(a), std::ops::Bound::Included(b)))
                .map(|(_, r)| *r)
                .collect();
            assert_eq!(v.usable_intervals, values.len());
            let total: BigDecimal = values.iter().map(|r| r.energy.clone()).sum();
            assert_eq!(
                v.energy_kwh
                    .as_ref()
                    .map(|v| v.parse::<BigDecimal>().unwrap()),
                (!values.is_empty()).then_some(total)
            );
        }
    }
}

#[test]
fn mixed_source_data_has_identical_validity_and_exact_values_across_a_b_d_e_f() {
    let start = periods::date_range("2026-11-27", "2026-11-27")
        .unwrap()
        .start
        .timestamp();
    let mut rows = vec![
        reading(start, 1, 0, "0", true),
        reading(start, 2, 0, "0.1", false),
        reading(start, 3, 0, "0.2", false),
        reading(start, 3, 0, "1", true),
        reading(start, 4, 0, "-1", false),
        reading(start, 6, 0, "1.00000000000000000001", true),
        reading(start, 96, 0, "0.3", false),
        reading(start, 1, 1, "0.1", false),
        reading(start, 2, 1, "0.2", false),
        reading(start, 4, 1, "0.3", false),
        reading(start, 6, 1, "0", false),
        reading(start, 96, 1, "0.4", false),
    ];
    rows.push(Reading {
        end: start + 3601,
        direction: 0,
        energy: 9.into(),
        annotated: false,
    });
    check("2026-11-27", "2026-11-27", rows);
}

#[test]
fn extra_off_grid_data_cannot_turn_partial_sources_into_a_complete_balance() {
    let p = periods::date_range("2026-11-27", "2026-11-27").unwrap();
    let mut rows = vec![];
    for slot in 1..=96 {
        rows.push(reading(p.start.timestamp(), slot, 0, "1", false));
        rows.push(reading(p.start.timestamp(), slot, 1, "0", false));
    }
    rows.push(Reading {
        end: p.start.timestamp() + 1,
        direction: 1,
        energy: 9.into(),
        annotated: false,
    });
    check("2026-11-27", "2026-11-27", rows);
}

#[test]
fn empty_zero_dst_leap_day_and_month_boundaries_remain_distinct() {
    for (from, to) in [
        ("2026-03-29", "2026-03-29"),
        ("2026-10-25", "2026-10-25"),
        ("2024-02-28", "2024-03-02"),
        ("2025-12-31", "2026-01-03"),
    ] {
        check(from, to, vec![]);
        let p = periods::date_range(from, to).unwrap();
        let mut rows = vec![];
        for slot in 1..=(p.end - p.start).num_seconds() / 900 {
            for direction in 0..2 {
                rows.push(reading(
                    p.start.timestamp(),
                    slot,
                    direction,
                    if direction == 0 {
                        "0.1234567890123456789"
                    } else {
                        "0"
                    },
                    slot % 7 == 0,
                ));
            }
        }
        check(from, to, rows);
    }
}

#[test]
fn c_and_e_use_only_prior_days_and_weight_dst_by_actual_duration() {
    for (day, count) in [("2026-03-29", 92usize), ("2026-10-25", 100)] {
        let mut patterns = PatternAccumulator::new(day, day).unwrap();
        let mut insights = InsightsAccumulator::new(day, day, 9.into(), 22, 6).unwrap();
        let selected = patterns.analysis_period.start;
        let mut hour = patterns.history_period.start;
        while hour < patterns.history_period.end {
            let w = CalculationWindow::new(
                hour.timestamp(),
                (hour + Duration::hours(1)).timestamp(),
                900,
            )
            .unwrap();
            let mut c: [_; 2] =
                std::array::from_fn(|_| SeriesCalculator::new(w, SeriesKind::Energy));
            for slot in 1..=4 {
                let end = hour.timestamp() + slot * 900;
                for (i, calc) in c.iter_mut().enumerate() {
                    let value = BigDecimal::from(if i == 1 {
                        0
                    } else if hour >= selected {
                        2
                    } else {
                        1
                    });
                    calc.observe(end, &value, false);
                    insights.observe(end, i, &value, false).unwrap();
                }
            }
            patterns
                .push(hour, [&c[0].analysis(), &c[1].analysis()])
                .unwrap();
            hour += Duration::hours(1);
        }
        let result = patterns.finish().unwrap();
        let d = &result.days[0];
        assert_eq!(d.import.energy_kwh, Some((count * 2).to_string()));
        assert_eq!(d.import.reference_energy_kwh, Some(count.to_string()));
        assert_eq!(d.import.difference_kwh, Some(count.to_string()));
        assert_eq!(d.import.reference_power_kw.as_deref(), Some("4"));
        assert_eq!(d.import.average_power_kw.as_deref(), Some("8"));
        assert_eq!(d.import.percent_change.as_deref(), Some("100"));
        assert_eq!(
            result.summary.import.comparable_hours,
            if count == 92 { 23 } else { 24 }
        );
        let e = insights.finish().unwrap();
        let f = e
            .findings
            .iter()
            .find(|f| f.kind == "historicalDeviation" && f.direction == "import")
            .unwrap();
        assert_eq!(
            f.evidence
                .iter()
                .find(|v| v.key == "comparableHours")
                .unwrap()
                .value,
            result.summary.import.comparable_hours.to_string()
        );
        assert_eq!(
            e.series[0].analysis.available.energy_kwh,
            Some((count * 2).to_string())
        );
    }
}
