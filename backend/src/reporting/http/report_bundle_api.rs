use super::report_api;
use crate::{
    authentication::integrity::SigningKey,
    measurement_api::{analytics, measurements, models::ErrorResponse},
};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use backend::calculations::{finance_report, periods};
use backend::reporting::{
    report_bundle::{
        self as b, Bundle, HeatCell, Plot, ReportEdition, ReportProfile, Section, SectionOverview,
    },
    reports::{Grouping, ReportData, SignedReport},
};
use chrono::{DateTime, Duration, SecondsFormat, Timelike, Utc};
use chrono_tz::Europe::Ljubljana;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sqlx::{MySqlPool, mysql::MySqlPoolOptions};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
};
use tokio::sync::Semaphore;

type ApiError = (StatusCode, Json<ErrorResponse>);
fn err(code: StatusCode, text: &'static str) -> ApiError {
    (code, Json(ErrorResponse { error: text }))
}
static PREPARING: Semaphore = Semaphore::const_new(1);
struct Entry {
    bundle: Arc<Bundle>,
    expires: i64,
    size: usize,
}
static CACHE: OnceLock<Mutex<BTreeMap<String, Entry>>> = OnceLock::new();
const CACHE_BYTES: usize = 32 * 1024 * 1024;
fn cache() -> &'static Mutex<BTreeMap<String, Entry>> {
    CACHE.get_or_init(|| Mutex::new(BTreeMap::new()))
}
pub fn get(report: &ReportData) -> Result<Option<Arc<Bundle>>, ApiError> {
    let Some(edition) = &report.edition else {
        return Ok(None);
    };
    let mut entries = cache().lock().map_err(|_| {
        err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Poročila ni mogoče prebrati.",
        )
    })?;
    entries.retain(|_, e| e.expires > Utc::now().timestamp());
    let entry = entries
        .get(&edition.bundle_id)
        .filter(|e| e.bundle.profile == edition.profile)
        .ok_or_else(|| {
            err(
                StatusCode::GONE,
                "Podrobno poročilo je poteklo. Pripravite ga znova.",
            )
        })?;
    Ok(Some(entry.bundle.clone()))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrepareInput {
    from: String,
    to: String,
    grouping: Grouping,
    profile: ReportProfile,
    threshold_kw: String,
    start_hour: u8,
    end_hour: u8,
    detail_date: String,
    analysis_from: String,
    analysis_to: String,
    comparison_from: Option<String>,
    comparison_to: Option<String>,
    finance: Option<Value>,
    season_comparison: Option<SeasonComparison>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeasonComparison {
    kind: String,
    current_year: i32,
    previous_year: i32,
}
fn season_range(year: i32, kind: &str) -> Option<(String, String)> {
    if !(1001..=9999).contains(&year) {
        return None;
    }
    let (from, to) = match kind {
        "winter" => (
            format!("{}-12-01", year - 1),
            format!(
                "{year}-02-{}",
                if chrono::NaiveDate::from_ymd_opt(year, 2, 29).is_some() {
                    29
                } else {
                    28
                }
            ),
        ),
        "spring" => (format!("{year}-03-01"), format!("{year}-05-31")),
        "summer" => (format!("{year}-06-01"), format!("{year}-08-31")),
        "autumn" => (format!("{year}-09-01"), format!("{year}-11-30")),
        _ => return None,
    };
    Some((from, to))
}
fn query<T: DeserializeOwned>(value: Value) -> Result<Query<T>, ApiError> {
    serde_json::from_value(value).map(Query).map_err(|_| {
        err(
            StatusCode::BAD_REQUEST,
            "Nastavitve poročila niso veljavne.",
        )
    })
}
fn value<T: Serialize>(value: Json<T>) -> Result<Value, ApiError> {
    serde_json::to_value(value.0).map_err(|_| {
        err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Poročila ni mogoče pripraviti.",
        )
    })
}
pub async fn prepare(
    State(pool): State<MySqlPool>,
    Extension(key): Extension<SigningKey>,
    Path(id): Path<String>,
    Json(input): Json<PrepareInput>,
) -> Result<Json<SignedReport>, ApiError> {
    let _permit = PREPARING.try_acquire().map_err(|_| {
        err(
            StatusCode::TOO_MANY_REQUESTS,
            "Drugo poročilo se še pripravlja. Poskusite znova čez trenutek.",
        )
    })?;
    measurements::parse_meter_id(&id)?;
    periods::date_range(&input.from, &input.to).map_err(|_| {
        err(
            StatusCode::BAD_REQUEST,
            "Izberite veljavno obdobje do 1096 dni.",
        )
    })?;
    if input.detail_date < input.from
        || input.detail_date > input.to
        || periods::parse_date(&input.detail_date).is_err()
        || input.start_hour > 23
        || input.end_hour > 23
        || input.start_hour == input.end_hour
        || input.threshold_kw.len() > 43
        || !input
            .threshold_kw
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
        || input
            .threshold_kw
            .parse::<bigdecimal::BigDecimal>()
            .is_err()
    {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "Preverite dan za urni pregled, izbrane nočne ure in prag moči.",
        ));
    }
    if input.profile == ReportProfile::Lite
        && (input.finance.is_some()
            || input.comparison_from.is_some()
            || input.comparison_to.is_some()
            || input.season_comparison.is_some())
    {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "Finančni pregled in primerjava obdobij sodita v poročilo Pro.",
        ));
    }
    if input
        .finance
        .as_ref()
        .is_some_and(|f| f["from"] != input.from || f["to"] != input.to)
    {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "Potrjeni cenik mora veljati za isti izbor kot poročilo.",
        ));
    }
    let analysis = periods::date_range(&input.analysis_from, &input.analysis_to).map_err(|_| {
        err(
            StatusCode::BAD_REQUEST,
            "Preverite obdobje podrobnih analiz.",
        )
    })?;
    if input.analysis_from < input.from
        || input.analysis_to > input.to
        || (analysis.end - analysis.start).num_hours() > 25 * 31
        || input.detail_date < input.analysis_from
        || input.detail_date > input.analysis_to
        || (periods::parse_date(&input.analysis_to).unwrap()
            - periods::parse_date(&input.analysis_from).unwrap())
        .num_days()
            >= 31
    {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "Podrobne analize naj zajemajo največ 31 dni znotraj poročila.",
        ));
    }
    if input.comparison_from.is_some() != input.comparison_to.is_some() {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "Primerjava potrebuje oba datuma.",
        ));
    }
    if let (Some(a), Some(b)) = (&input.comparison_from, &input.comparison_to) {
        periods::date_range(a, b)
            .map_err(|_| err(StatusCode::BAD_REQUEST, "Primerjalno obdobje ni veljavno."))?;
    }
    analytics::parse_threshold(&input.threshold_kw)?;
    if let Some(f) = &input.finance {
        let input: finance_report::ReportInput = serde_json::from_value(f.clone())
            .map_err(|_| err(StatusCode::BAD_REQUEST, "Cenik ni veljaven."))?;
        finance_report::plan(&input).map_err(|_| {
            err(
                StatusCode::BAD_REQUEST,
                "Cenik potrebuje potrjen model, cene in celotno obdobje.",
            )
        })?;
    }
    if let Some(s) = &input.season_comparison
        && (s.current_year == s.previous_year
            || season_range(s.current_year, &s.kind).is_none()
            || season_range(s.previous_year, &s.kind).is_none())
    {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "Preverite leti in koledarski letni čas.",
        ));
    }
    let isolated = MySqlPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .max_lifetime(None)
        .idle_timeout(None)
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .map_err(|_| {
            err(
                StatusCode::SERVICE_UNAVAILABLE,
                "Povezave za poročilo ni mogoče pripraviti.",
            )
        })?;
    let result = tokio::time::timeout(std::time::Duration::from_secs(110), async {
        sqlx::query("SET time_zone = '+00:00'")
            .execute(&isolated)
            .await
            .map_err(|_| {
                err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Časovnega pasu ni mogoče nastaviti.",
                )
            })?;
        let session: u64 = sqlx::query_scalar("SELECT CONNECTION_ID()")
            .fetch_one(&isolated)
            .await
            .map_err(|_| {
                err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Posnetka ni mogoče pripraviti.",
                )
            })?;
        sqlx::raw_sql("SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&isolated)
            .await
            .map_err(|_| {
                err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Časovnega posnetka ni mogoče pripraviti.",
                )
            })?;
        sqlx::raw_sql("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY")
            .execute(&isolated)
            .await
            .map_err(|_| {
                err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Časovnega posnetka ni mogoče pripraviti.",
                )
            })?;
        build(isolated.clone(), key.clone(), id, input, session).await
    })
    .await;
    let _ = sqlx::raw_sql("ROLLBACK").execute(&isolated).await;
    isolated.close().await;
    result.map_err(|_| {
        err(
            StatusCode::GATEWAY_TIMEOUT,
            "Priprava poročila je trajala predolgo. Izberite krajše obdobje.",
        )
    })?
}
async fn build(
    pool: MySqlPool,
    key: SigningKey,
    id: String,
    input: PrepareInput,
    session: u64,
) -> Result<Json<SignedReport>, ApiError> {
    macro_rules! read {
        ($method:ident,$q:expr) => {
            value(analytics::$method(State(pool.clone()), Path(id.clone()), Ok(query($q)?)).await?)?
        };
    }
    let meter_id = measurements::parse_meter_id(&id)?;
    macro_rules! read_core {
        ($method:ident,$q:expr) => {
            value(analytics::$method(&pool, meter_id, query($q)?.0).await?)?
        };
    }
    macro_rules! read_in_snapshot {
        ($method:ident,$input:expr) => {{
            let mut connection = pool.acquire().await.map_err(|_| {
                err(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Posnetka meritev ni mogoče prebrati.",
                )
            })?;
            value(analytics::$method(&mut connection, meter_id, $input).await?)?
        }};
    }
    let Json(mut snapshot) = report_api::report(
        State(pool.clone()),
        Extension(key.clone()),
        Path(id.clone()),
        Ok(query(
            json!({"from":input.from,"to":input.to,"grouping":input.grouping}),
        )?),
    )
    .await?;
    let pro = input.profile == ReportProfile::Pro;
    let days = (periods::parse_date(&input.to).unwrap()
        - periods::parse_date(&input.from).unwrap())
    .num_days()
        + 1;
    let mut settings = vec![
        format!("Obdobje: {} do {}", input.from, input.to),
        format!(
            "Podrobne analize: {} do {}",
            input.analysis_from, input.analysis_to
        ),
        format!(
            "Nočno okno: {:02}:00-{:02}:00",
            input.start_hour, input.end_hour
        ),
        format!(
            "Analitični prag: {} kW (ni dogovorjena moč)",
            input.threshold_kw
        ),
        format!("Podrobni urni dan: {}", input.detail_date),
    ];
    let mut sections = vec![];
    if days == 1 {
        let daily = value(
            measurements::list_measurements(
                State(pool.clone()),
                Path(id.clone()),
                Ok(query(json!({"date":input.from}))?),
            )
            .await?,
        )?;
        sections.push(b::daily(&daily, pro));
    } else {
        let resolution = if days <= 800 { "day" } else { "month" };
        let overview = read!(
            analytics,
            json!({"from":input.from,"to":input.to,"resolution":resolution})
        );
        sections.push(b::overview(&overview, pro));
    }
    let quality = read_core!(read_quality, json!({"from":input.from,"to":input.to}));
    sections.push(b::quality(&quality, pro));
    let night = read_core!(
        read_night,
        json!({"from":input.analysis_from,"to":input.analysis_to,"startHour":input.start_hour,"endHour":input.end_hour})
    );
    let mut night_section = b::night(&night);
    night_section.notes.insert(
        0,
        format!(
            "Nočni pregled zajema obdobje od {} do {}.",
            input.analysis_from, input.analysis_to
        ),
    );
    sections.push(night_section);
    let descriptions: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/report-insights.sl.json"
    )))
    .map_err(|_| {
        err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Opisov ugotovitev ni mogoče prebrati.",
        )
    })?;
    let mut first = periods::parse_date(&input.analysis_from).unwrap();
    let last = periods::parse_date(&input.analysis_to).unwrap();
    while first <= last {
        let end = (first + Duration::days(30)).min(last);
        let from = first.to_string();
        let to = end.to_string();
        let scope = format!("{from} do {to}");
        let patterns = read!(patterns, json!({"from":from,"to":to}));
        sections.push(b::patterns(&patterns, &scope, &input.detail_date));
        let findings = read!(
            insights,
            json!({"from":from,"to":to,"thresholdKw":input.threshold_kw,"startHour":input.start_hour,"endHour":input.end_hour})
        );
        sections.push(b::insights(&findings, &scope, &descriptions));
        if pro {
            let hourly = read!(analytics, json!({"from":from,"to":to,"resolution":"hour"}));
            let mut section = Section::new(&format!("Toplotni zemljevid: {scope}"));
            section.notes.push("Vsako polje predstavlja eno uro meritev v UTC. Jeseni je polje za ponovljeno lokalno uro razdeljeno na dve polovici. Prazno polje pomeni, da ni uporabne meritve, pika pa označuje nepopolne podatke.".into());
            for (i, name) in [(0, "Prevzem"), (1, "Oddaja")] {
                let mut heat = vec![];
                for bucket in b::array(&hourly, "/buckets") {
                    let start = DateTime::parse_from_rfc3339(&b::label(bucket, "/startUtc"))
                        .map_err(|_| {
                            err(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                "Časovni podatki poročila niso veljavni.",
                            )
                        })?
                        .with_timezone(&Ljubljana);
                    heat.push(HeatCell {
                        date: start.date_naive().to_string(),
                        hour: start.hour(),
                        end_utc: b::label(bucket, "/endUtc"),
                        value: b::text(
                            bucket,
                            &format!("/series/{i}/analysis/available/energyKwh"),
                        ),
                        complete: bucket["series"][i]["analysis"]["coverage"]["status"]
                            == "complete",
                    });
                }
                section.charts.push(Plot {
                    title: format!("{name}: energija po urah"),
                    unit: "kWh/uro".into(),
                    kind: "heatmap".into(),
                    labels: vec![],
                    series: vec![],
                    heat,
                });
            }
            sections.push(section);
        }
        first = end + Duration::days(1);
    }
    let duration = read_core!(
        read_duration,
        json!({"from":input.from,"to":input.to,"thresholdKw":input.threshold_kw})
    );
    sections.push(b::duration(&duration, pro));
    if pro {
        let profile = read_core!(read_profile, json!({"from":input.from,"to":input.to}));
        sections.push(b::profile(&profile));
        let seasons = read_in_snapshot!(
            read_seasons,
            query(json!({"from":input.from,"to":input.to}))?.0
        );
        sections.push(b::seasons(&seasons));
        if let (Some(comparison_from), Some(comparison_to)) =
            (input.comparison_from, input.comparison_to)
        {
            let comparison = read_in_snapshot!(
                read_comparison,
                query(json!({"from":input.from,"to":input.to,"previousFrom":comparison_from,"previousTo":comparison_to}))?.0
            );
            sections.push(b::comparison(&comparison));
            settings.push(format!(
                "Primerjalno obdobje: {comparison_from} do {comparison_to}"
            ));
        }
        if let Some(s) = input.season_comparison {
            let (a, b) = season_range(s.current_year, &s.kind).unwrap();
            let (c, d) = season_range(s.previous_year, &s.kind).unwrap();
            let current = read_in_snapshot!(read_seasons, query(json!({"from":a,"to":b}))?.0);
            let previous = read_in_snapshot!(read_seasons, query(json!({"from":c,"to":d}))?.0);
            sections.push(b::season_comparison(
                &current,
                &previous,
                s.current_year,
                s.previous_year,
                &s.kind,
            ));
            settings.push(format!(
                "Isti letni čas med leti: {} / {} ({})",
                s.current_year, s.previous_year, s.kind
            ));
        }
        let finance = if let Some(f) = input.finance {
            let payload = serde_json::from_value(f)
                .map_err(|_| err(StatusCode::BAD_REQUEST, "Finančni podatki niso veljavni."))?;
            Some(read_in_snapshot!(read_finance_report, payload))
        } else {
            None
        };
        sections.push(b::finance(finance.as_ref()));
    }
    let final_session: u64 = sqlx::query_scalar("SELECT CONNECTION_ID()")
        .fetch_one(&pool)
        .await
        .map_err(|_| {
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Posnetka ni mogoče potrditi.",
            )
        })?;
    if final_session != session {
        return Err(err(
            StatusCode::SERVICE_UNAVAILABLE,
            "Povezava med pripravo poročila se je spremenila. Pripravite ga znova.",
        ));
    }
    let bundle = Bundle {
        created_at: Utc::now().to_rfc3339_opts(SecondsFormat::Nanos, true),
        profile: input.profile,
        settings: settings.clone(),
        sections,
    };
    let bytes = serde_json::to_vec(&bundle).map_err(|_| {
        err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Posnetka poročila ni mogoče pripraviti.",
        )
    })?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(err(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Poročilo je preobsežno. Izberite krajše obdobje.",
        ));
    }
    let token = key.sign_report(&bytes);
    let now = Utc::now();
    snapshot.report.generated_at_utc = now.to_rfc3339_opts(SecondsFormat::Secs, true);
    snapshot.report.expires_at_utc =
        (now + Duration::minutes(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    snapshot.report.edition = Some(ReportEdition {
        profile: input.profile,
        bundle_id: token.clone(),
        analysis_from: input.analysis_from,
        analysis_to: input.analysis_to,
        detail_date: input.detail_date,
        settings,
        sections: bundle
            .sections
            .iter()
            .map(|s| SectionOverview {
                title: s.title.clone(),
                charts: s.charts.len(),
                tables: s.tables.len(),
            })
            .collect(),
    });
    {
        let mut entries = cache().lock().map_err(|_| {
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Poročila ni mogoče shraniti za prenos.",
            )
        })?;
        entries.retain(|_, e| e.expires > now.timestamp());
        if entries.len() >= 64
            || entries.values().map(|e| e.size).sum::<usize>() + bytes.len() > CACHE_BYTES
        {
            return Err(err(
                StatusCode::TOO_MANY_REQUESTS,
                "Prostor za pripravljena poročila je zaseden. Poskusite pozneje.",
            ));
        }
        entries.insert(
            token,
            Entry {
                bundle: Arc::new(bundle),
                expires: now.timestamp() + 1800,
                size: bytes.len(),
            },
        );
    }
    snapshot.signature = key.sign_report(&serde_json::to_vec(&snapshot.report).map_err(|_| {
        err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Poročila ni mogoče podpisati.",
        )
    })?);
    Ok(Json(snapshot))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn invalid_report_settings_fail_before_opening_a_snapshot_connection() {
        let pool = MySqlPool::connect_lazy("mysql://test:test@127.0.0.1/test").unwrap();
        let base = json!({"from":"2026-11-27","to":"2026-11-27","grouping":"month","profile":"lite","thresholdKw":"5","startHour":22,"endHour":6,"detailDate":"2026-11-27","analysisFrom":"2026-11-27","analysisTo":"2026-11-27"});
        for (key, value) in [
            ("thresholdKw", json!("-1")),
            ("analysisFrom", json!("2026-11-26")),
            ("detailDate", json!("2026-11-28")),
            ("startHour", json!(6)),
            ("finance", json!({"from":"2026-11-27","to":"2026-11-27"})),
            ("comparisonFrom", json!("2026-11-26")),
            (
                "seasonComparison",
                json!({"kind":"winter","currentYear":2026,"previousYear":2025}),
            ),
        ] {
            let mut input = base.clone();
            input[key] = value;
            let result = prepare(
                State(pool.clone()),
                Extension(SigningKey::from_hex(&"0b".repeat(32)).unwrap()),
                Path("1".into()),
                Json(serde_json::from_value(input).unwrap()),
            )
            .await;
            assert_eq!(result.err().unwrap().0, StatusCode::BAD_REQUEST);
        }
        assert_eq!(pool.size(), 0);
    }
    #[test]
    fn season_comparison_uses_calendar_bounds_and_leap_winters() {
        assert_eq!(
            season_range(2024, "winter"),
            Some(("2023-12-01".into(), "2024-02-29".into()))
        );
        assert_eq!(
            season_range(2026, "winter"),
            Some(("2025-12-01".into(), "2026-02-28".into()))
        );
        assert!(season_range(1000, "winter").is_none());
        assert!(season_range(2026, "fake").is_none());
    }
}
