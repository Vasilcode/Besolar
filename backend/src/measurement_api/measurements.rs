use std::collections::{BTreeMap, btree_map::Entry};

use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::StatusCode,
};
use backend::calculations::energy::{
    CalculationWindow, EnergyBalance, SeriesCalculator, SeriesKind, SeriesStatistics,
    energy_balance,
};
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, SecondsFormat, TimeZone, Utc};
use chrono_tz::Europe::Ljubljana;
use futures_util::TryStreamExt;
use serde_json::Value;
use sqlx::{
    FromRow, MySqlPool,
    types::{BigDecimal, Json as SqlJson},
};

use super::models::{
    DailyMeasurementsQuery, DailyMeasurementsResponse, ErrorResponse, Measurement,
    MeasurementSeries, Meter,
};

type ApiError = (StatusCode, Json<ErrorResponse>);

pub(crate) const IMPORT_ENERGY: &str = "32.0.2.4.1.2.12.0.0.0.0.0.0.0.0.3.72.0";
pub(crate) const EXPORT_ENERGY: &str = "32.0.2.4.19.2.12.0.0.0.0.0.0.0.0.3.72.0";
pub(crate) const IMPORT_POWER: &str = "32.0.2.4.1.2.37.0.0.0.0.0.0.0.0.3.38.0";

struct DayWindow {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

#[derive(FromRow)]
struct MeasurementRow {
    id: u64,
    reading_type: String,
    cas_utc: NaiveDateTime,
    vrednost: BigDecimal,
    reading_qualities: Option<SqlJson<Value>>,
}

fn api_error(status: StatusCode, message: &'static str) -> ApiError {
    (status, Json(ErrorResponse { error: message }))
}

pub(crate) fn parse_meter_id(raw: &str) -> Result<u32, ApiError> {
    raw.parse::<u32>().ok().filter(|id| *id > 0).ok_or_else(|| {
        api_error(
            StatusCode::BAD_REQUEST,
            "ID merilnega mesta mora biti pozitivno celo število.",
        )
    })
}

fn day_window(raw: &str) -> Result<DayWindow, ApiError> {
    let invalid = || {
        api_error(
            StatusCode::BAD_REQUEST,
            "Datum mora biti veljaven in zapisan kot YYYY-MM-DD.",
        )
    };
    let date = NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| invalid())?;
    if date.format("%Y-%m-%d").to_string() != raw || !(1000..=9999).contains(&date.year()) {
        return Err(invalid());
    }
    let next = date.succ_opt().ok_or_else(invalid)?;
    let midnight = |date: NaiveDate| {
        date.and_hms_opt(0, 0, 0)
            .and_then(|time| Ljubljana.from_local_datetime(&time).single())
            .map(|time| time.with_timezone(&Utc))
            .ok_or_else(invalid)
    };
    let start = midnight(date)?;
    let end = midnight(next)?;
    if start.year() < 1000 || end.year() > 9999 {
        return Err(invalid());
    }
    Ok(DayWindow { start, end })
}

pub(crate) fn series_metadata(reading_type: &str) -> MeasurementSeries {
    let (label, unit, quantity, direction) = match reading_type {
        IMPORT_ENERGY => ("Odjem iz omrežja", Some("kWh"), "energy", "import"),
        EXPORT_ENERGY => ("Oddaja v omrežje", Some("kWh"), "energy", "export"),
        IMPORT_POWER => ("Povprečna moč odjema", Some("kW"), "power", "import"),
        _ => ("Neznana vrsta meritve", None, "unknown", "unknown"),
    };
    MeasurementSeries {
        reading_type: reading_type.to_owned(),
        label,
        unit,
        quantity,
        direction,
        measurements: Vec::new(),
        summary: Default::default(),
        analysis: None,
    }
}

pub(crate) fn has_quality_flags(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
        _ => true,
    }
}

struct CollectedSeries {
    series: MeasurementSeries,
    stats: SeriesStatistics,
    calculator: Option<SeriesCalculator>,
}
struct SeriesCollector(BTreeMap<String, CollectedSeries>);

impl SeriesCollector {
    fn new(window: CalculationWindow) -> Self {
        Self(
            [IMPORT_ENERGY, EXPORT_ENERGY, IMPORT_POWER]
                .into_iter()
                .map(|code| {
                    (
                        code.to_owned(),
                        CollectedSeries {
                            series: series_metadata(code),
                            stats: SeriesStatistics::default(),
                            calculator: Some(SeriesCalculator::new(
                                window,
                                if code == IMPORT_POWER {
                                    SeriesKind::AveragePower
                                } else {
                                    SeriesKind::Energy
                                },
                            )),
                        },
                    )
                })
                .collect(),
        )
    }

    fn push(&mut self, row: MeasurementRow) {
        let qualities = row
            .reading_qualities
            .map(|value| value.0)
            .unwrap_or(Value::Null);
        let flagged = has_quality_flags(&qualities);
        let CollectedSeries {
            series,
            stats,
            calculator,
        } = match self.0.entry(row.reading_type) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let series = series_metadata(entry.key());
                entry.insert(CollectedSeries {
                    series,
                    stats: SeriesStatistics::default(),
                    calculator: None,
                })
            }
        };
        stats.observe(&row.vrednost, flagged);
        if let Some(calculator) = calculator {
            calculator.observe(row.cas_utc.and_utc().timestamp(), &row.vrednost, flagged);
        }
        series.measurements.push(Measurement {
            id: row.id.to_string(),
            timestamp: row
                .cas_utc
                .and_utc()
                .to_rfc3339_opts(SecondsFormat::Secs, true),
            value: row.vrednost.normalized().to_plain_string(),
            has_quality_flags: flagged,
            reading_qualities: qualities,
        });
    }

    fn finish(self) -> (Vec<MeasurementSeries>, Option<EnergyBalance>) {
        let balance = self
            .0
            .get(IMPORT_ENERGY)
            .and_then(|s| s.calculator.as_ref())
            .zip(
                self.0
                    .get(EXPORT_ENERGY)
                    .and_then(|s| s.calculator.as_ref()),
            )
            .and_then(|(i, x)| energy_balance(i, x).ok());
        let series = self
            .0
            .into_values()
            .map(
                |CollectedSeries {
                     mut series,
                     stats,
                     calculator,
                 }| {
                    series.summary = stats.into_summary();
                    series.analysis = calculator.map(|c| c.analysis());
                    series
                },
            )
            .collect();
        (series, balance)
    }
}

#[cfg(test)]
fn group_measurements(rows: Vec<MeasurementRow>) -> Vec<MeasurementSeries> {
    let start = rows
        .iter()
        .map(|r| r.cas_utc.and_utc().timestamp())
        .min()
        .unwrap_or(900)
        - 900;
    let end = rows
        .iter()
        .map(|r| r.cas_utc.and_utc().timestamp())
        .max()
        .unwrap_or(900);
    let mut collector = SeriesCollector::new(CalculationWindow::new(start, end, 900).unwrap());
    for row in rows {
        collector.push(row);
    }
    collector.finish().0
}

pub async fn list_measurements(
    State(pool): State<MySqlPool>,
    Path(raw_id): Path<String>,
    query: Result<Query<DailyMeasurementsQuery>, QueryRejection>,
) -> Result<Json<DailyMeasurementsResponse>, ApiError> {
    let meter_id = parse_meter_id(&raw_id)?;
    let Query(query) = query.map_err(|_| {
        api_error(
            StatusCode::BAD_REQUEST,
            "Navedite en parameter date v obliki YYYY-MM-DD.",
        )
    })?;
    let window = day_window(&query.date)?;

    let meter: Option<(u32, String)> = sqlx::query_as(
        "SELECT id, COALESCE(NULLIF(TRIM(naziv), ''), usage_point) AS name \
         FROM merilna_mesta WHERE id = ?",
    )
    .bind(meter_id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Merilnega mesta trenutno ni mogoče prebrati.",
        )
    })?;
    let (id, name) =
        meter.ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Merilno mesto ne obstaja."))?;

    let mut rows = sqlx::query_as::<_, MeasurementRow>(
        "SELECT id, reading_type, cas_utc, vrednost, reading_qualities \
         FROM meritve WHERE merilno_mesto_id = ? AND cas_utc > ? AND cas_utc <= ? \
         ORDER BY reading_type, cas_utc, id",
    )
    .bind(meter_id)
    .bind(window.start.naive_utc())
    .bind(window.end.naive_utc())
    .fetch(&pool);
    let calculation_window =
        CalculationWindow::new(window.start.timestamp(), window.end.timestamp(), 900).map_err(
            |_| {
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Časovnega okna ni mogoče pripraviti.",
                )
            },
        )?;
    let mut collector = SeriesCollector::new(calculation_window);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Meritev trenutno ni mogoče prebrati.",
        )
    })? {
        collector.push(row);
    }

    let (series, energy_balance) = collector.finish();
    Ok(Json(DailyMeasurementsResponse {
        meter: Meter { id, name },
        date: query.date,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        start_utc: window.start.to_rfc3339_opts(SecondsFormat::Secs, true),
        end_utc: window.end.to_rfc3339_opts(SecondsFormat::Secs, true),
        series,
        energy_balance,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normal_day_has_correct_utc_boundaries() {
        let window = day_window("2026-11-27").unwrap_or_else(|_| panic!("valid date"));
        assert_eq!(window.start.to_rfc3339(), "2026-11-26T23:00:00+00:00");
        assert_eq!(window.end.to_rfc3339(), "2026-11-27T23:00:00+00:00");
        assert_eq!((window.end - window.start).num_minutes() / 15, 96);
    }

    #[test]
    fn daylight_saving_days_have_92_and_100_intervals() {
        for (date, count) in [("2026-03-29", 92), ("2026-10-25", 100)] {
            let window = day_window(date).unwrap_or_else(|_| panic!("valid DST date"));
            assert_eq!((window.end - window.start).num_minutes() / 15, count);
        }
    }

    #[test]
    fn date_validation_rejects_invalid_and_noncanonical_dates() {
        for date in [
            "",
            "27.11.2026",
            "2026-2-01",
            "2026-02-29",
            "2026-04-31",
            "0000-01-01",
            "2026-11-27T00:00:00Z",
            "2026-11-27' OR 1=1",
        ] {
            assert!(day_window(date).is_err());
        }
        assert!(day_window("2024-02-29").is_ok());
    }

    #[test]
    fn invalid_meter_ids_are_rejected() {
        for id in ["0", "-1", "abc", "4294967296", "1 OR 1=1"] {
            assert!(parse_meter_id(id).is_err());
        }
        assert_eq!(parse_meter_id("4").unwrap_or_default(), 4);
    }

    #[test]
    fn quality_annotations_are_preserved_without_interpreting_them_as_errors() {
        assert!(!has_quality_flags(&Value::Null));
        assert!(!has_quality_flags(&json!([])));
        assert!(!has_quality_flags(&json!({})));
        assert!(has_quality_flags(&json!([{"readingQualityType": "3.8.0"}])));
    }

    #[test]
    fn grouping_preserves_precision_large_ids_and_unknown_types() {
        let timestamp = NaiveDate::from_ymd_opt(2026, 11, 27)
            .unwrap()
            .and_hms_opt(8, 15, 0)
            .unwrap();
        let rows = vec![
            MeasurementRow {
                id: u64::MAX,
                reading_type: IMPORT_ENERGY.to_owned(),
                cas_utc: timestamp,
                vrednost: "0.12345678901234567890".parse().unwrap(),
                reading_qualities: Some(SqlJson(json!([{"readingQualityType": "3.8.0"}]))),
            },
            MeasurementRow {
                id: 2,
                reading_type: "unknown-code".to_owned(),
                cas_utc: timestamp,
                vrednost: "0.0000".parse().unwrap(),
                reading_qualities: None,
            },
        ];
        let series = group_measurements(rows);
        let import = series
            .iter()
            .find(|item| item.reading_type == IMPORT_ENERGY)
            .unwrap();
        assert_eq!(import.unit, Some("kWh"));
        assert_eq!(import.measurements[0].id, u64::MAX.to_string());
        assert_eq!(import.measurements[0].value, "0.1234567890123456789");
        assert!(import.measurements[0].has_quality_flags);
        assert_eq!(import.measurements[0].timestamp, "2026-11-27T08:15:00Z");
        let unknown = series
            .iter()
            .find(|item| item.reading_type == "unknown-code")
            .unwrap();
        assert_eq!(unknown.unit, None);
        assert_eq!(unknown.quantity, "unknown");
        assert_eq!(unknown.measurements[0].reading_qualities, Value::Null);
    }

    #[test]
    fn empty_day_keeps_known_series_empty() {
        let series = group_measurements(Vec::new());
        assert_eq!(series.len(), 3);
        assert!(series.iter().all(|item| item.measurements.is_empty()));
    }

    #[tokio::test]
    async fn database_failure_returns_a_safe_json_error() {
        let pool = MySqlPool::connect_lazy("mysql://test:test@127.0.0.1/test").unwrap();
        pool.close().await;
        let result = list_measurements(
            State(pool),
            Path(String::from("1")),
            Ok(Query(DailyMeasurementsQuery {
                date: String::from("2026-11-27"),
            })),
        )
        .await;
        match result {
            Err((status, Json(body))) => {
                assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
                assert_eq!(body.error, "Merilnega mesta trenutno ni mogoče prebrati.");
            }
            Ok(_) => panic!("a closed pool must not return measurements"),
        }
    }
}
