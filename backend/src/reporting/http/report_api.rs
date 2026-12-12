use super::report_bundle_api;
use crate::{
    authentication::integrity::SigningKey,
    measurement_api::{
        measurements::{
            EXPORT_ENERGY, IMPORT_ENERGY, IMPORT_POWER, has_quality_flags, parse_meter_id,
            series_metadata,
        },
        models::{ErrorResponse, Meter},
    },
};
use axum::{
    Extension, Json,
    body::Body,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::{StatusCode, header},
    response::Response,
};
use backend::calculations::periods;
use backend::reporting::{
    report_bundle_files, report_files,
    reports::{self, Grouping, ReportAccumulator, ReportMeter, SignedReport},
};
use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use chrono_tz::Europe::Ljubljana;
use futures_util::TryStreamExt;
use serde::Deserialize;
use serde_json::Value;
use sqlx::{
    FromRow, MySqlPool,
    types::{BigDecimal, Json as SqlJson},
};
use std::{collections::BTreeMap, process::Stdio};
use tokio::sync::Semaphore;
static EXPORTS: Semaphore = Semaphore::const_new(2);
type ApiError = (StatusCode, Json<ErrorResponse>);
fn error(code: StatusCode, text: &'static str) -> ApiError {
    (code, Json(ErrorResponse { error: text }))
}
async fn meter(pool: &MySqlPool, id: u32) -> Result<Meter, ApiError> {
    let row: Option<(u32, String)> = sqlx::query_as(
        "SELECT id,COALESCE(NULLIF(TRIM(naziv),''),usage_point) FROM merilna_mesta WHERE id=?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Merilnega mesta ni mogoče prebrati.",
        )
    })?;
    row.map(|(id, name)| Meter { id, name })
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Merilno mesto ne obstaja."))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportQuery {
    from: String,
    to: String,
    #[serde(default = "default_grouping")]
    grouping: Grouping,
}
fn default_grouping() -> Grouping {
    Grouping::Month
}
#[derive(FromRow)]
struct Row {
    reading_type: String,
    cas_utc: NaiveDateTime,
    vrednost: BigDecimal,
    reading_qualities: Option<SqlJson<Value>>,
}
pub async fn report(
    State(pool): State<MySqlPool>,
    Extension(key): Extension<SigningKey>,
    Path(raw): Path<String>,
    q: Result<Query<ReportQuery>, QueryRejection>,
) -> Result<Json<SignedReport>, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = q.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite datuma from in to ter za grouping izberite month ali year.",
        )
    })?;
    let mut acc = ReportAccumulator::new(&q.from, &q.to, q.grouping).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Izberite veljavno obdobje do 1096 dni in združevanje po mesecih ali letih.",
        )
    })?;
    let m = meter(&pool, id).await?;
    let p = acc.period.clone();
    let mut rows=sqlx::query_as::<_,Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?) ORDER BY cas_utc,id").bind(id).bind(p.start.naive_utc()).bind(p.end.naive_utc()).bind(IMPORT_ENERGY).bind(EXPORT_ENERGY).fetch(&pool);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Poročila ni mogoče prebrati.",
        )
    })? {
        let direction = usize::from(row.reading_type == EXPORT_ENERGY);
        acc.observe(
            row.cas_utc.and_utc().timestamp(),
            direction,
            &row.vrednost,
            row.reading_qualities
                .as_ref()
                .is_some_and(|v| has_quality_flags(&v.0)),
        )
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Poročila ni mogoče pripraviti.",
            )
        })?;
    }
    let report = acc
        .finish(
            ReportMeter {
                id: m.id,
                name: m.name,
            },
            Utc::now(),
        )
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Poročila ni mogoče pripraviti.",
            )
        })?;
    let bytes = serde_json::to_vec(&report).map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Poročila ni mogoče podpisati.",
        )
    })?;
    Ok(Json(SignedReport {
        signature: key.sign_report(&bytes),
        report,
    }))
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Csv,
    Xlsx,
    Pdf,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportInput {
    snapshot: SignedReport,
    format: ExportFormat,
}
fn attachment(
    bytes: Vec<u8>,
    content_type: &'static str,
    name: &str,
) -> Result<Response, ApiError> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Izvoz je prevelik. Izberite krajše obdobje.",
        ));
    }
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Izvoza ni mogoče pripraviti.",
            )
        })
}
pub async fn export_report(
    Extension(key): Extension<SigningKey>,
    Path(raw): Path<String>,
    Json(input): Json<ExportInput>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let report = input.snapshot.report;
    let bytes = serde_json::to_vec(&report)
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Posnetek poročila ni veljaven."))?;
    if id != report.meter.id || !key.verify_report(&bytes, &input.snapshot.signature) {
        return Err(error(
            StatusCode::FORBIDDEN,
            "Posnetek poročila ni pravilno podpisan. Pripravite novo poročilo.",
        ));
    }
    let expiry = DateTime::parse_from_rfc3339(&report.expires_at_utc)
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Čas poročila ni veljaven."))?;
    if expiry <= Utc::now() {
        return Err(error(
            StatusCode::GONE,
            "Poročilo je poteklo. Za prenos ga pripravite znova.",
        ));
    }
    let bundle = report_bundle_api::get(&report)?;
    let permit = EXPORTS.try_acquire().map_err(|_| {
        error(
            StatusCode::TOO_MANY_REQUESTS,
            "Trenutno se pripravlja drug izvoz. Poskusite znova čez trenutek.",
        )
    })?;
    let format = input.format;
    let ext = match format {
        ExportFormat::Csv => "csv",
        ExportFormat::Xlsx => "xlsx",
        ExportFormat::Pdf => "pdf",
    };
    let name = format!("elektrarna-{id}-{}-{}.{ext}", report.from, report.to);
    let result = match format {
        ExportFormat::Csv => {
            let _permit = permit;
            match bundle {
                Some(bundle) => report_bundle_files::csv(&report, &bundle),
                None => reports::report_csv(&report),
            }
        }
        ExportFormat::Xlsx => tokio::task::spawn_blocking(move || {
            let _permit = permit;
            match bundle {
                Some(bundle) => report_bundle_files::xlsx(&report, &bundle),
                None => report_files::report_xlsx(&report),
            }
        })
        .await
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Excelove datoteke ni mogoče pripraviti.",
            )
        })?
        .map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Excelove datoteke ni mogoče pripraviti.",
            )
        })?,
        ExportFormat::Pdf => {
            let dir = tempfile::tempdir().map_err(|_| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "PDF-ja ni mogoče pripraviti.",
                )
            })?;
            let html = dir.path().join("report.html");
            let output = dir.path().join("report.pdf");
            let content = match bundle {
                Some(bundle) => report_bundle_files::html(&report, &bundle),
                None => report_files::report_html(&report),
            };
            std::fs::write(&html, content).map_err(|_| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "PDF-ja ni mogoče pripraviti.",
                )
            })?;
            let binary = std::env::var_os("IRONPRESS_BIN").unwrap_or_else(|| "ironpress".into());
            let mut child = tokio::process::Command::new(binary)
                .args(["--page-size", "a4", "--margin", "40"])
                .arg(&html)
                .arg(&output)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
                .map_err(|_| {
                    error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "Orodje za PDF ni na voljo.",
                    )
                })?;
            let status = match tokio::time::timeout(
                std::time::Duration::from_secs(45),
                child.wait(),
            )
            .await
            {
                Ok(result) => result.map_err(|_| {
                    error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "PDF-ja ni mogoče pripraviti.",
                    )
                })?,
                Err(_) => {
                    let _ = child.kill().await;
                    return Err(error(
                        StatusCode::GATEWAY_TIMEOUT,
                        "Izdelava PDF-ja je trajala predolgo. Izberite krajše obdobje.",
                    ));
                }
            };
            if !status.success() {
                return Err(error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "PDF-ja ni mogoče pripraviti.",
                ));
            }
            let data = std::fs::read(output).map_err(|_| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "PDF-ja ni mogoče prebrati.",
                )
            })?;
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                backend::reporting::report_pdf::number_content_pages(&data)
            })
            .await
            .map_err(|_| {
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "PDF-ja ni mogoče pripraviti.",
                )
            })?
            .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "PDF ni veljaven."))?
        }
    };
    let mime = match format {
        ExportFormat::Csv => "text/csv; charset=utf-8",
        ExportFormat::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ExportFormat::Pdf => "application/pdf",
    };
    attachment(result, mime, &name)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IntervalQuery {
    from: String,
    to: String,
    series: String,
}
#[derive(FromRow)]
struct RawRow {
    id: u64,
    reading_type: String,
    cas_utc: NaiveDateTime,
    vrednost: BigDecimal,
    reading_qualities: Option<SqlJson<Value>>,
}
pub async fn intervals(
    State(pool): State<MySqlPool>,
    Path(raw): Path<String>,
    q: Result<Query<IntervalQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = q.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite datuma from in to ter za series izberite energy, import, export, power ali all.",
        )
    })?;
    let p = periods::date_range(&q.from, &q.to).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Izberite veljavno obdobje meritev.",
        )
    })?;
    if (periods::parse_date(&q.to).unwrap() - periods::parse_date(&q.from).unwrap()).num_days()
        >= 31
    {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Izvoz posameznih meritev omogoča največ 31 dni na prenos.",
        ));
    }
    let codes = match q.series.as_str() {
        "energy" => vec![IMPORT_ENERGY, EXPORT_ENERGY],
        "import" => vec![IMPORT_ENERGY],
        "export" => vec![EXPORT_ENERGY],
        "power" => vec![IMPORT_POWER],
        "all" => vec![IMPORT_ENERGY, EXPORT_ENERGY, IMPORT_POWER],
        _ => return Err(error(StatusCode::BAD_REQUEST, "Vrsta izvoza ni veljavna.")),
    };
    let m = meter(&pool, id).await?;
    let _permit = EXPORTS.try_acquire().map_err(|_| {
        error(
            StatusCode::TOO_MANY_REQUESTS,
            "Trenutno se pripravlja drug izvoz. Poskusite znova čez trenutek.",
        )
    })?;
    let mut stream=sqlx::query_as::<_,RawRow>("SELECT id,reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?,?) ORDER BY cas_utc,id").bind(id).bind(p.start.naive_utc()).bind(p.end.naive_utc()).bind(IMPORT_ENERGY).bind(EXPORT_ENERGY).bind(IMPORT_POWER).fetch(&pool);
    let mut rows = Vec::new();
    let mut counts = BTreeMap::new();
    while let Some(row) = stream.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Meritev ni mogoče izvoziti.",
        )
    })? {
        if !codes.contains(&row.reading_type.as_str()) {
            continue;
        }
        if rows.len() >= 25000 {
            return Err(error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Preveč izvornih zapisov. Izberite krajše obdobje.",
            ));
        }
        *counts
            .entry((row.reading_type.clone(), row.cas_utc))
            .or_insert(0usize) += 1;
        rows.push(row);
    }
    let mut csv = String::from("\u{feff}");
    let headers = [
        "zapis_id",
        "merilno_mesto_id",
        "merilno_mesto",
        "interval_od_utc",
        "interval_do_utc",
        "interval_od_ljubljana",
        "interval_do_ljubljana",
        "vrsta_meritve",
        "naziv",
        "kolicina",
        "enota",
        "vrednost",
        "ima_oznake_kakovosti",
        "oznake_kakovosti",
        "na_pricakovani_mrezi",
        "stevilo_zapisov_intervala",
        "uporaben_interval",
    ];
    csv += &reports::csv_line(
        &headers
            .iter()
            .map(|v| (v.to_string(), true))
            .collect::<Vec<_>>(),
    );
    for row in rows {
        let end = row.cas_utc.and_utc();
        let on_grid = end.timestamp_subsec_nanos() == 0 && (end - p.start).num_seconds() % 900 == 0;
        let start = end - chrono::Duration::minutes(15);
        let meta = series_metadata(&row.reading_type);
        let flags = row
            .reading_qualities
            .as_ref()
            .is_some_and(|v| has_quality_flags(&v.0));
        let count = counts[&(row.reading_type.clone(), row.cas_utc)];
        let fields = vec![
            (row.id.to_string(), false),
            (id.to_string(), false),
            (m.name.clone(), true),
            (
                if on_grid {
                    start.to_rfc3339_opts(SecondsFormat::Secs, true)
                } else {
                    String::new()
                },
                true,
            ),
            (end.to_rfc3339_opts(SecondsFormat::AutoSi, true), true),
            (
                if on_grid {
                    start.with_timezone(&Ljubljana).to_rfc3339()
                } else {
                    String::new()
                },
                true,
            ),
            (end.with_timezone(&Ljubljana).to_rfc3339(), true),
            (row.reading_type, true),
            (meta.label.to_string(), true),
            (meta.quantity.to_string(), true),
            (meta.unit.unwrap_or("").to_string(), true),
            (row.vrednost.normalized().to_plain_string(), false),
            (flags.to_string(), true),
            (
                row.reading_qualities
                    .map(|v| v.0.to_string())
                    .unwrap_or_else(|| "null".into()),
                true,
            ),
            (on_grid.to_string(), true),
            (count.to_string(), false),
            (
                (on_grid && count == 1 && row.vrednost >= 0).to_string(),
                true,
            ),
        ];
        csv += &reports::csv_line(&fields);
    }
    attachment(
        csv.into_bytes(),
        "text/csv; charset=utf-8",
        &format!("elektrarna-{id}-{}-{}-meritve.csv", q.from, q.to),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot(key: &SigningKey, minutes_ago: i64) -> SignedReport {
        let acc = ReportAccumulator::new("2026-11-27", "2026-11-27", Grouping::Month).unwrap();
        let report = acc
            .finish(
                ReportMeter {
                    id: 1,
                    name: "Demo".into(),
                },
                Utc::now() - chrono::Duration::minutes(minutes_ago),
            )
            .unwrap();
        let signature = key.sign_report(&serde_json::to_vec(&report).unwrap());
        SignedReport { report, signature }
    }
    #[tokio::test]
    async fn exported_snapshot_rejects_tampering_expiry_and_cross_meter_use() {
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let r = export_report(
            Extension(key.clone()),
            Path("1".into()),
            Json(ExportInput {
                snapshot: snapshot(&key, 31),
                format: ExportFormat::Csv,
            }),
        )
        .await;
        assert_eq!(r.unwrap_err().0, StatusCode::GONE);
        let r = export_report(
            Extension(key.clone()),
            Path("4".into()),
            Json(ExportInput {
                snapshot: snapshot(&key, 0),
                format: ExportFormat::Csv,
            }),
        )
        .await;
        assert_eq!(r.unwrap_err().0, StatusCode::FORBIDDEN);
        let mut data = snapshot(&key, 0);
        data.report.summary.import.energy_kwh = Some("999".into());
        let r = export_report(
            Extension(key),
            Path("1".into()),
            Json(ExportInput {
                snapshot: data,
                format: ExportFormat::Csv,
            }),
        )
        .await;
        assert_eq!(r.unwrap_err().0, StatusCode::FORBIDDEN);
    }
}
