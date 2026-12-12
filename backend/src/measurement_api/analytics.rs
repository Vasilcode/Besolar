use super::{
    access::MeasurementRevision,
    measurements::{
        EXPORT_ENERGY, IMPORT_ENERGY, IMPORT_POWER, has_quality_flags, parse_meter_id,
        series_metadata,
    },
    models::{ErrorResponse, Meter},
};
use axum::{
    Json,
    extract::{Extension, Path, Query, State, rejection::QueryRejection},
    http::StatusCode,
    response::Response,
};
use backend::calculations::{
    self,
    energy::{
        BalanceRollup, CalculationWindow, EnergyBalance, SeriesAnalysis, SeriesCalculator,
        SeriesKind, SeriesRollup, energy_balance,
    },
    periods::{self, Period, PeriodError, Resolution},
};
use chrono::{DateTime, Duration, NaiveDateTime, SecondsFormat, Utc};
use chrono_tz::Europe::Ljubljana;
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{
    Connection, Executor, FromRow, MySql, MySqlConnection, MySqlPool,
    types::{BigDecimal, Json as SqlJson},
};

use crate::infrastructure::analytics_cache::AnalyticsCache;

type ApiError = (StatusCode, Json<ErrorResponse>);
const CODES: [&str; 3] = [IMPORT_ENERGY, EXPORT_ENERGY, IMPORT_POWER];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NightQuery {
    from: String,
    to: String,
    #[serde(default = "default_night_start")]
    start_hour: u8,
    #[serde(default = "default_night_end")]
    end_hour: u8,
}
fn default_night_start() -> u8 {
    22
}
fn default_night_end() -> u8 {
    6
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    timestamp_meaning: &'static str,
    value_basis: &'static str,
    division_decimal_places: u32,
    start_utc: String,
    end_utc: String,
    start_hour: u8,
    end_hour: u8,
    summary: calculations::night::NightSummary,
    nights: Vec<calculations::night::NightResult>,
}

pub async fn night(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    query: Result<Query<NightQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite from, to in veljavni uri startHour ter endHour.",
        )
    })?;
    let key = format!("night:{}:{}:{}:{}", q.from, q.to, q.start_hour, q.end_hour);
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            read_night(&pool, id, q).await
        })
        .await
}

pub(crate) async fn read_night(
    pool: &MySqlPool,
    id: u32,
    q: NightQuery,
) -> Result<Json<NightResponse>, ApiError> {
    let period = periods::date_range(&q.from, &q.to).map_err(period_error)?;
    let mut accumulator =
        calculations::night::NightAccumulator::new(&period, q.start_hour, q.end_hour).map_err(
            |_| {
                error(
                    StatusCode::BAD_REQUEST,
                    "Izberite različni uri od 0 do 23 in veljavno obdobje.",
                )
            },
        )?;
    let meter = meter(pool, id).await?;
    let mut rows = sqlx::query_as::<_, Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?) ORDER BY cas_utc,id")
        .bind(id).bind(period.start.naive_utc()).bind(period.end.naive_utc()).bind(CODES[0]).bind(CODES[1]).fetch(pool);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Nočnih meritev ni mogoče prebrati.",
        )
    })? {
        if let Some(direction) = CODES[..2].iter().position(|code| *code == row.reading_type) {
            accumulator
                .observe(
                    row.cas_utc.and_utc().timestamp(),
                    direction,
                    &row.vrednost,
                    row.reading_qualities
                        .as_ref()
                        .is_some_and(|v| has_quality_flags(&v.0)),
                )
                .map_err(|_| calculation_error())?;
        }
    }
    let result = accumulator.finish().map_err(|_| calculation_error())?;
    Ok(Json(NightResponse {
        meter,
        from: q.from,
        to: q.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        value_basis: "availableNightIntervals",
        division_decimal_places: 12,
        start_utc: iso(period.start),
        end_utc: iso(period.end),
        start_hour: q.start_hour,
        end_hour: q.end_hour,
        summary: result.summary,
        nights: result.nights,
    }))
}
fn error(status: StatusCode, text: &'static str) -> ApiError {
    (status, Json(ErrorResponse { error: text }))
}
fn calculation_error() -> ApiError {
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Povzetka meritev ni mogoče pripraviti.",
    )
}
async fn in_measurement_snapshot<T>(
    pool: &MySqlPool,
    read: impl AsyncFnOnce(&mut MySqlConnection) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let unavailable = |_| {
        error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Enotnega posnetka meritev trenutno ni mogoče prebrati.",
        )
    };
    let mut connection = pool.acquire().await.map_err(unavailable)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *connection)
        .await
        .map_err(unavailable)?;
    let mut transaction = connection
        .begin_with("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY")
        .await
        .map_err(unavailable)?;
    let result = read(&mut transaction).await?;
    transaction.commit().await.map_err(unavailable)?;
    Ok(result)
}
fn iso(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Secs, true)
}
fn kind(index: usize) -> SeriesKind {
    if index == 2 {
        SeriesKind::AveragePower
    } else {
        SeriesKind::Energy
    }
}
fn window(period: &Period) -> Result<CalculationWindow, ApiError> {
    CalculationWindow::new(period.start.timestamp(), period.end.timestamp(), 900)
        .map_err(|_| calculation_error())
}
async fn meter<'a>(
    executor: impl Executor<'a, Database = MySql>,
    id: u32,
) -> Result<Meter, ApiError> {
    let row: Option<(u32, String)> = sqlx::query_as(
        "SELECT id,COALESCE(NULLIF(TRIM(naziv),''),usage_point) FROM merilna_mesta WHERE id=?",
    )
    .bind(id)
    .fetch_optional(executor)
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilitySeries {
    reading_type: &'static str,
    label: &'static str,
    first_date: String,
    last_date: String,
    first_interval_start_utc: String,
    last_interval_end_utc: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Availability {
    meter: Meter,
    timezone: &'static str,
    interval_minutes: u16,
    timestamp_meaning: &'static str,
    first_date: Option<String>,
    last_date: Option<String>,
    series: Vec<AvailabilitySeries>,
}
pub async fn availability(
    State(pool): State<MySqlPool>,
    Path(raw): Path<String>,
) -> Result<Json<Availability>, ApiError> {
    let id = parse_meter_id(&raw)?;
    let meter = meter(&pool, id).await?;
    let mut query = sqlx::query_as::<_, (String, Option<NaiveDateTime>, Option<NaiveDateTime>)>(
        "SELECT ? AS reading_type,MIN(cas_utc),MAX(cas_utc) FROM meritve WHERE merilno_mesto_id=? AND reading_type=? \
         UNION ALL SELECT ?,MIN(cas_utc),MAX(cas_utc) FROM meritve WHERE merilno_mesto_id=? AND reading_type=? \
         UNION ALL SELECT ?,MIN(cas_utc),MAX(cas_utc) FROM meritve WHERE merilno_mesto_id=? AND reading_type=?",
    );
    for code in CODES {
        query = query.bind(code).bind(id).bind(code);
    }
    let rows = query.fetch_all(&pool).await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Razpoložljivosti meritev ni mogoče prebrati.",
        )
    })?;
    let series: Vec<_> = rows
        .into_iter()
        .filter_map(|(code, first, last)| {
            let code = CODES.iter().copied().find(|c| *c == code)?;
            let first = first?.and_utc() - Duration::minutes(15);
            let end = last?.and_utc();
            let metadata = series_metadata(code);
            Some(AvailabilitySeries {
                reading_type: code,
                label: metadata.label,
                first_date: first
                    .with_timezone(&Ljubljana)
                    .format("%Y-%m-%d")
                    .to_string(),
                last_date: (end - Duration::minutes(15))
                    .with_timezone(&Ljubljana)
                    .format("%Y-%m-%d")
                    .to_string(),
                first_interval_start_utc: iso(first),
                last_interval_end_utc: iso(end),
            })
        })
        .collect();
    let first_date = series.iter().map(|s| &s.first_date).min().cloned();
    let last_date = series.iter().map(|s| &s.last_date).max().cloned();
    Ok(Json(Availability {
        meter,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        first_date,
        last_date,
        series,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalyticsQuery {
    from: String,
    to: String,
    #[serde(default)]
    resolution: Resolution,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticSeries {
    reading_type: &'static str,
    label: &'static str,
    unit: Option<&'static str>,
    quantity: &'static str,
    direction: &'static str,
    analysis: SeriesAnalysis,
}
fn analytic_series(index: usize, analysis: SeriesAnalysis) -> AnalyticSeries {
    let meta = series_metadata(CODES[index]);
    AnalyticSeries {
        reading_type: CODES[index],
        label: meta.label,
        unit: meta.unit,
        quantity: meta.quantity,
        direction: meta.direction,
        analysis,
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsSummary {
    series: Vec<AnalyticSeries>,
    energy_balance: EnergyBalance,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsBucket {
    label: String,
    start_utc: String,
    end_utc: String,
    calendar_partial: bool,
    series: Vec<AnalyticSeries>,
    energy_balance: EnergyBalance,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    timestamp_meaning: &'static str,
    resolution: Resolution,
    start_utc: String,
    end_utc: String,
    summary: AnalyticsSummary,
    buckets: Vec<AnalyticsBucket>,
}
#[derive(FromRow)]
struct Row {
    reading_type: String,
    cas_utc: NaiveDateTime,
    vrednost: BigDecimal,
    reading_qualities: Option<SqlJson<Value>>,
}
struct BucketState {
    calculators: [SeriesCalculator; 3],
}
impl BucketState {
    fn new(period: &Period) -> Result<Self, ApiError> {
        let w = window(period)?;
        Ok(Self {
            calculators: std::array::from_fn(|i| SeriesCalculator::new(w, kind(i))),
        })
    }
    fn accumulate(
        &self,
        rollups: &mut [SeriesRollup; 3],
        balance: &mut BalanceRollup,
    ) -> Result<(), ApiError> {
        for (total, part) in rollups.iter_mut().zip(&self.calculators) {
            total.push(part).map_err(|_| calculation_error())?;
        }
        balance
            .push(&self.calculators[0], &self.calculators[1])
            .map_err(|_| calculation_error())?;
        Ok(())
    }
    fn emit(
        &self,
        bucket: &periods::Bucket,
        rollups: &mut [SeriesRollup; 3],
        balance: &mut BalanceRollup,
    ) -> Result<AnalyticsBucket, ApiError> {
        self.accumulate(rollups, balance)?;
        let net = energy_balance(&self.calculators[0], &self.calculators[1])
            .map_err(|_| calculation_error())?;
        Ok(AnalyticsBucket {
            label: bucket.label.clone(),
            start_utc: iso(bucket.period.start),
            end_utc: iso(bucket.period.end),
            calendar_partial: bucket.calendar_partial,
            series: self
                .calculators
                .iter()
                .enumerate()
                .map(|(i, c)| analytic_series(i, c.analysis()))
                .collect(),
            energy_balance: net,
        })
    }
}
fn period_error(e: PeriodError) -> ApiError {
    let text = match e {
        PeriodError::InvalidDate => "Datuma morata biti veljavna in zapisana kot YYYY-MM-DD.",
        PeriodError::InvalidOrder => "Končni datum ne sme biti pred začetnim.",
        PeriodError::TooManyDays => "Obdobje lahko zajema največ 1096 dni.",
        PeriodError::TooManyBuckets => {
            "Zahteva lahko vrne največ 800 skupin. Izberite krajše obdobje ali večjo časovno skupino."
        }
    };
    error(StatusCode::BAD_REQUEST, text)
}
pub async fn analytics(
    State(pool): State<MySqlPool>,
    Path(raw): Path<String>,
    query: Result<Query<AnalyticsQuery>, QueryRejection>,
) -> Result<Json<AnalyticsResponse>, ApiError> {
    let id = parse_meter_id(&raw)?;
    let query = parse_analytics_query(query)?;
    let period = periods::date_range(&query.from, &query.to).map_err(period_error)?;
    analytics_for_period(&pool, id, query, period).await
}

pub async fn cached_analytics(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    query: Result<Query<AnalyticsQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let query = parse_analytics_query(query)?;
    let period = periods::date_range(&query.from, &query.to).map_err(period_error)?;
    let key = format!("period:{:?}:{}:{}", query.resolution, query.from, query.to);
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            analytics_for_period(&pool, id, query, period).await
        })
        .await
}

fn parse_analytics_query(
    query: Result<Query<AnalyticsQuery>, QueryRejection>,
) -> Result<AnalyticsQuery, ApiError> {
    query.map(|Query(query)| query).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite datuma from in to ter za resolution izberite hour, day ali month.",
        )
    })
}

async fn analytics_for_period(
    pool: &MySqlPool,
    id: u32,
    query: AnalyticsQuery,
    period: Period,
) -> Result<Json<AnalyticsResponse>, ApiError> {
    let parts = periods::buckets(&period, query.resolution).map_err(period_error)?;
    let mut connection = pool.acquire().await.map_err(|_| calculation_error())?;
    read_analytics(&mut connection, id, query, period, parts).await
}

struct AnalyticsComputation {
    summary: AnalyticsSummary,
    buckets: Vec<AnalyticsBucket>,
}

async fn read_analytics(
    connection: &mut MySqlConnection,
    id: u32,
    query: AnalyticsQuery,
    period: Period,
    parts: Vec<periods::Bucket>,
) -> Result<Json<AnalyticsResponse>, ApiError> {
    let meter = meter(&mut *connection, id).await?;
    let start_utc = iso(period.start);
    let end_utc = iso(period.end);
    let computation = scan_analytics(connection, id, &period, &parts, true).await?;
    Ok(Json(AnalyticsResponse {
        meter,
        from: query.from,
        to: query.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        resolution: query.resolution,
        start_utc,
        end_utc,
        summary: computation.summary,
        buckets: computation.buckets,
    }))
}

async fn scan_analytics(
    connection: &mut MySqlConnection,
    id: u32,
    period: &Period,
    parts: &[periods::Bucket],
    collect_buckets: bool,
) -> Result<AnalyticsComputation, ApiError> {
    let w = window(period)?;
    let mut totals: [SeriesRollup; 3] = std::array::from_fn(|i| SeriesRollup::new(w, kind(i)));
    let mut balance = BalanceRollup::new(w);
    let mut output = Vec::with_capacity(if collect_buckets { parts.len() } else { 0 });
    let mut index = 0;
    let mut state = BucketState::new(&parts[0].period)?;
    let mut rows=sqlx::query_as::<_,Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?,?) ORDER BY cas_utc,id")
        .bind(id).bind(period.start.naive_utc()).bind(period.end.naive_utc()).bind(CODES[0]).bind(CODES[1]).bind(CODES[2]).fetch(&mut *connection);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Meritev za obdobje ni mogoče prebrati.",
        )
    })? {
        let end = row.cas_utc.and_utc().timestamp();
        while index + 1 < parts.len() && end > parts[index].period.end.timestamp() {
            push_bucket(
                &state,
                &parts[index],
                &mut totals,
                &mut balance,
                &mut output,
                collect_buckets,
            )?;
            index += 1;
            state = BucketState::new(&parts[index].period)?;
        }
        if let Some(i) = CODES.iter().position(|c| *c == row.reading_type) {
            let flags = row
                .reading_qualities
                .as_ref()
                .is_some_and(|v| has_quality_flags(&v.0));
            state.calculators[i].observe(end, &row.vrednost, flags);
        }
    }
    loop {
        push_bucket(
            &state,
            &parts[index],
            &mut totals,
            &mut balance,
            &mut output,
            collect_buckets,
        )?;
        index += 1;
        if index == parts.len() {
            break;
        }
        state = BucketState::new(&parts[index].period)?;
    }
    let series = totals
        .into_iter()
        .enumerate()
        .map(|(i, c)| c.finish().map(|a| analytic_series(i, a)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| calculation_error())?;
    let net = balance.finish().map_err(|_| calculation_error())?;
    Ok(AnalyticsComputation {
        summary: AnalyticsSummary {
            series,
            energy_balance: net,
        },
        buckets: output,
    })
}

fn push_bucket(
    state: &BucketState,
    bucket: &periods::Bucket,
    totals: &mut [SeriesRollup; 3],
    balance: &mut BalanceRollup,
    output: &mut Vec<AnalyticsBucket>,
    collect: bool,
) -> Result<(), ApiError> {
    if collect {
        output.push(state.emit(bucket, totals, balance)?);
    } else {
        state.accumulate(totals, balance)?;
    }
    Ok(())
}

struct MonthlyAnalytics {
    start_utc: String,
    end_utc: String,
    summary: AnalyticsSummary,
}

async fn monthly_analytics(
    connection: &mut MySqlConnection,
    id: u32,
    from: String,
    to: String,
) -> Result<MonthlyAnalytics, ApiError> {
    let period = periods::date_range(&from, &to).map_err(period_error)?;
    let resolution = Resolution::Month;
    let parts = periods::buckets(&period, resolution).map_err(period_error)?;
    let computation = scan_analytics(connection, id, &period, &parts, false).await?;
    Ok(MonthlyAnalytics {
        start_utc: iso(period.start),
        end_utc: iso(period.end),
        summary: computation.summary,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComparisonQuery {
    from: String,
    to: String,
    previous_from: String,
    previous_to: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonMetric {
    key: &'static str,
    unit: &'static str,
    current: Option<String>,
    previous: Option<String>,
    change: Option<calculations::energy::ValueComparison>,
    current_complete: bool,
    previous_complete: bool,
    has_annotations: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonResponse {
    meter_id: u32,
    from: String,
    to: String,
    previous_from: String,
    previous_to: String,
    same_duration: bool,
    metrics: Vec<ComparisonMetric>,
}
fn comparison_metrics(
    current: &AnalyticsSummary,
    previous: &AnalyticsSummary,
) -> Result<Vec<ComparisonMetric>, ApiError> {
    fn exact<'a>(summary: &'a AnalyticsSummary, key: &str) -> Option<&'a BigDecimal> {
        if key == "netImport" {
            summary.energy_balance.available.exact_net_import_kwh()
        } else {
            summary.series[usize::from(key == "exportEnergy")]
                .analysis
                .available
                .exact_energy_kwh()
        }
    }
    let mut metrics = Vec::new();
    for key in [
        "importEnergy",
        "exportEnergy",
        "netImport",
        "averagePower",
        "maximumPower",
    ] {
        let values = |summary: &AnalyticsSummary| {
            if key == "netImport" {
                let b = &summary.energy_balance;
                (
                    b.available.net_import_kwh.clone(),
                    b.complete,
                    b.annotated_intervals > 0,
                )
            } else {
                let a = &summary.series[usize::from(key == "exportEnergy")].analysis;
                let value = match key {
                    "averagePower" => a.available.average_power_kw.clone(),
                    "maximumPower" => a.available.maximum_power_kw.clone(),
                    _ => a.available.energy_kwh.clone(),
                };
                (
                    value,
                    a.coverage.status == "complete",
                    a.coverage.annotated_intervals > 0,
                )
            }
        };
        let (now, now_complete, now_flags) = values(current);
        let (before, before_complete, before_flags) = values(previous);
        let change = if key == "averagePower" {
            calculations::energy::compare_average_power(
                &current.series[0].analysis,
                &previous.series[0].analysis,
            )
            .map_err(|_| calculation_error())?
        } else if key == "maximumPower" {
            match (&now, &before) {
                (Some(a), Some(b)) => Some(calculations::energy::compare_values(
                    &a.parse::<BigDecimal>().map_err(|_| calculation_error())?,
                    &b.parse::<BigDecimal>().map_err(|_| calculation_error())?,
                )),
                _ => None,
            }
        } else {
            match (exact(current, key), exact(previous, key)) {
                (Some(a), Some(b)) => Some(calculations::energy::compare_values(a, b)),
                _ => None,
            }
        };
        metrics.push(ComparisonMetric {
            key,
            unit: if key.ends_with("Power") { "kW" } else { "kWh" },
            current: now,
            previous: before,
            change,
            current_complete: now_complete,
            previous_complete: before_complete,
            has_annotations: now_flags || before_flags,
        });
    }
    Ok(metrics)
}
pub async fn comparison(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    query: Result<Query<ComparisonQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite from, to, previousFrom in previousTo.",
        )
    })?;
    periods::date_range(&q.from, &q.to).map_err(period_error)?;
    periods::date_range(&q.previous_from, &q.previous_to).map_err(period_error)?;
    let key = format!(
        "comparison:{}:{}:{}:{}",
        q.from, q.to, q.previous_from, q.previous_to
    );
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            in_measurement_snapshot(&pool, async |connection| {
                read_comparison(connection, id, q).await
            })
            .await
        })
        .await
}

pub(crate) async fn read_comparison(
    connection: &mut MySqlConnection,
    id: u32,
    q: ComparisonQuery,
) -> Result<Json<ComparisonResponse>, ApiError> {
    let a = periods::date_range(&q.from, &q.to).map_err(period_error)?;
    let b = periods::date_range(&q.previous_from, &q.previous_to).map_err(period_error)?;
    let same_duration = a.end - a.start == b.end - b.start;
    let current = monthly_analytics(connection, id, q.from.clone(), q.to.clone()).await?;
    let previous = monthly_analytics(
        connection,
        id,
        q.previous_from.clone(),
        q.previous_to.clone(),
    )
    .await?;
    Ok(Json(ComparisonResponse {
        meter_id: id,
        from: q.from,
        to: q.to,
        previous_from: q.previous_from,
        previous_to: q.previous_to,
        same_duration,
        metrics: comparison_metrics(&current.summary, &previous.summary)?,
    }))
}

#[cfg(test)]
mod comparison_tests {
    use super::*;
    fn summary(import: Option<&str>, export: Option<&str>, flagged: bool) -> AnalyticsSummary {
        summary_over_intervals(import, export, flagged, 1)
    }

    fn summary_over_intervals(
        import: Option<&str>,
        export: Option<&str>,
        flagged: bool,
        intervals: i64,
    ) -> AnalyticsSummary {
        let w = CalculationWindow::new(0, intervals * 900, 900).unwrap();
        let mut calculators: [SeriesCalculator; 3] =
            std::array::from_fn(|i| SeriesCalculator::new(w, kind(i)));
        for (i, value) in [import, export].into_iter().enumerate() {
            if let Some(value) = value {
                for interval in 1..=intervals {
                    let value = if interval == 1 { value } else { "0" };
                    calculators[i].observe(interval * 900, &value.parse().unwrap(), flagged);
                }
            }
        }
        AnalyticsSummary {
            energy_balance: energy_balance(&calculators[0], &calculators[1]).unwrap(),
            series: calculators
                .iter()
                .enumerate()
                .map(|(i, c)| analytic_series(i, c.analysis()))
                .collect(),
        }
    }
    #[test]
    fn comparison_keeps_decimal_precision_and_units() {
        let a = summary(
            Some("9007199254740993.00000000000000000001"),
            Some("0"),
            false,
        );
        let b = summary(Some("9007199254740993"), Some("0"), false);
        let metrics = comparison_metrics(&a, &b).ok().unwrap();
        assert_eq!(
            metrics[0].change.as_ref().unwrap().difference,
            "0.00000000000000000001"
        );
        assert_eq!(
            metrics[2].change.as_ref().unwrap().difference,
            "0.00000000000000000001"
        );
        assert_eq!(
            metrics.iter().map(|m| m.unit).collect::<Vec<_>>(),
            ["kWh", "kWh", "kWh", "kW", "kW"]
        );
        assert!(metrics[0].current_complete);
    }
    #[test]
    fn comparison_missing_values_remain_absent_and_annotations_are_disclosed() {
        let a = summary(Some("1"), None, true);
        let b = summary(Some("2"), Some("0"), false);
        let metrics = comparison_metrics(&a, &b).ok().unwrap();
        assert_eq!(metrics[0].change.as_ref().unwrap().difference, "-1");
        assert!(metrics[0].has_annotations);
        assert!(metrics[1].change.is_none());
        assert!(metrics[2].current.is_none());
        assert!(!metrics[2].current_complete);
    }

    #[test]
    fn average_power_change_rounds_after_comparing_exact_energy_and_covered_time() {
        let a = summary_over_intervals(Some("2"), Some("0"), false, 3);
        let b = summary_over_intervals(Some("1"), Some("0"), false, 3);
        let metrics = comparison_metrics(&a, &b).ok().unwrap();
        let power = &metrics[3];
        assert_eq!(power.current.as_deref(), Some("2.666666666667"));
        assert_eq!(power.previous.as_deref(), Some("1.333333333333"));
        let change = power.change.as_ref().unwrap();
        assert_eq!(change.difference, "1.333333333333");
        assert_eq!(change.percent_change.as_deref(), Some("100"));
        let maximum = &metrics[4];
        assert_eq!(maximum.current.as_deref(), Some("8"));
        assert_eq!(maximum.previous.as_deref(), Some("4"));
        assert_eq!(maximum.change.as_ref().unwrap().difference, "4");

        let small = summary(Some("0.00000000000000000001"), Some("0"), false);
        let larger = summary(Some("0.00000000000000000002"), Some("0"), false);
        let metrics = comparison_metrics(&larger, &small).ok().unwrap();
        assert_eq!(metrics[3].previous.as_deref(), Some("0"));
        assert_eq!(
            metrics[3]
                .change
                .as_ref()
                .unwrap()
                .percent_change
                .as_deref(),
            Some("100")
        );
    }
    #[test]
    fn comparison_zero_and_negative_baselines_have_no_percentage() {
        let metrics = comparison_metrics(
            &summary(Some("1"), Some("2"), false),
            &summary(Some("0"), Some("3"), false),
        )
        .ok()
        .unwrap();
        assert_eq!(
            metrics[0]
                .change
                .as_ref()
                .unwrap()
                .percent_unavailable_reason,
            Some("nonPositiveBaseline")
        );
        assert_eq!(metrics[2].change.as_ref().unwrap().difference, "2");
        assert!(metrics[2].change.as_ref().unwrap().percent_change.is_none());
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;
    use sqlx::mysql::MySqlConnectOptions;

    #[tokio::test]
    #[ignore = "requires an empty, isolated MySQL database ending in _snapshot_test"]
    async fn concurrent_import_does_not_change_the_values_seen_inside_one_calculation() {
        let url =
            std::env::var("BESOLAR_SNAPSHOT_TEST_URL").expect("isolated snapshot database URL");
        let options: MySqlConnectOptions = url.parse().expect("valid test database URL");
        assert!(
            options
                .get_database()
                .is_some_and(|name| name.ends_with("_snapshot_test"))
        );
        let pool = MySqlPool::connect_with(options).await.unwrap();
        let tables: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE()",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(tables, 0, "test database must be empty");
        sqlx::raw_sql(
            "CREATE TABLE snapshot_sample (energy DECIMAL(40,20) NOT NULL) ENGINE=InnoDB; \
             INSERT INTO snapshot_sample (energy) VALUES (10);",
        )
        .execute(&pool)
        .await
        .unwrap();

        let (before, during) = in_measurement_snapshot(&pool, async |connection| {
            let before: BigDecimal = sqlx::query_scalar("SELECT energy FROM snapshot_sample")
                .fetch_one(&mut *connection)
                .await
                .unwrap();
            sqlx::query("UPDATE snapshot_sample SET energy=20")
                .execute(&pool)
                .await
                .unwrap();
            let during: BigDecimal = sqlx::query_scalar("SELECT energy FROM snapshot_sample")
                .fetch_one(&mut *connection)
                .await
                .unwrap();
            Ok((before, during))
        })
        .await
        .ok()
        .unwrap();
        assert_eq!(before, 10);
        assert_eq!(during, before);
        let after: BigDecimal = sqlx::query_scalar("SELECT energy FROM snapshot_sample")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(after, 20);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileQuery {
    from: String,
    to: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    value_basis: &'static str,
    division_decimal_places: u32,
    groups: Vec<calculations::profile::ProfileGroup>,
}
pub async fn profile(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    query: Result<Query<ProfileQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| error(StatusCode::BAD_REQUEST, "Navedite from in to."))?;
    let key = format!("profile:{}:{}", q.from, q.to);
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            read_profile(&pool, id, q).await
        })
        .await
}

pub(crate) async fn read_profile(
    pool: &MySqlPool,
    id: u32,
    q: ProfileQuery,
) -> Result<Json<ProfileResponse>, ApiError> {
    let period = periods::date_range(&q.from, &q.to).map_err(period_error)?;
    let mut profile =
        calculations::profile::ProfileAccumulator::new(&period).map_err(|_| calculation_error())?;
    let meter = meter(pool, id).await?;
    let mut start = period.start;
    let mut state = BucketState::new(&Period {
        start,
        end: start + Duration::hours(1),
    })?;
    let mut rows=sqlx::query_as::<_,Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?) ORDER BY cas_utc,id")
        .bind(id).bind(period.start.naive_utc()).bind(period.end.naive_utc()).bind(CODES[0]).bind(CODES[1]).fetch(pool);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Profila meritev ni mogoče prebrati.",
        )
    })? {
        while row.cas_utc.and_utc() > start + Duration::hours(1) {
            profile
                .push(
                    start,
                    [
                        &state.calculators[0].analysis(),
                        &state.calculators[1].analysis(),
                    ],
                )
                .map_err(|_| calculation_error())?;
            start += Duration::hours(1);
            state = BucketState::new(&Period {
                start,
                end: start + Duration::hours(1),
            })?;
        }
        if let Some(i) = CODES[..2].iter().position(|c| *c == row.reading_type) {
            state.calculators[i].observe(
                row.cas_utc.and_utc().timestamp(),
                &row.vrednost,
                row.reading_qualities
                    .as_ref()
                    .is_some_and(|v| has_quality_flags(&v.0)),
            );
        }
    }
    while start < period.end {
        profile
            .push(
                start,
                [
                    &state.calculators[0].analysis(),
                    &state.calculators[1].analysis(),
                ],
            )
            .map_err(|_| calculation_error())?;
        start += Duration::hours(1);
        if start < period.end {
            state = BucketState::new(&Period {
                start,
                end: start + Duration::hours(1),
            })?;
        }
    }
    Ok(Json(ProfileResponse {
        meter,
        from: q.from,
        to: q.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        value_basis: "coveredIntervals",
        division_decimal_places: 12,
        groups: profile.finish().map_err(|_| calculation_error())?,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DurationQuery {
    from: String,
    to: String,
    #[serde(default = "default_threshold")]
    threshold_kw: String,
}
fn default_threshold() -> String {
    "5".to_owned()
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    timestamp_meaning: &'static str,
    start_utc: String,
    end_utc: String,
    value_basis: &'static str,
    series: Vec<calculations::duration::DurationSeries>,
}
pub async fn duration_curve(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    query: Result<Query<DurationQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite from, to in veljaven thresholdKw.",
        )
    })?;
    let threshold = parse_threshold(&q.threshold_kw)?;
    let threshold_key = threshold.normalized().to_plain_string();
    let key = format!("duration:{}:{}:{threshold_key}", q.from, q.to);
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            read_duration(&pool, id, q).await
        })
        .await
}

pub(crate) async fn read_duration(
    pool: &MySqlPool,
    id: u32,
    q: DurationQuery,
) -> Result<Json<DurationResponse>, ApiError> {
    let period = periods::date_range(&q.from, &q.to).map_err(period_error)?;
    let threshold = parse_threshold(&q.threshold_kw)?;
    let meter = meter(pool, id).await?;
    let w = window(&period)?;
    let mut totals = [
        calculations::duration::DurationAccumulator::new(w, threshold.clone())
            .map_err(|_| calculation_error())?,
        calculations::duration::DurationAccumulator::new(w, threshold)
            .map_err(|_| calculation_error())?,
    ];
    let mut start = period.start;
    let mut state = BucketState::new(&Period {
        start,
        end: start + Duration::hours(1),
    })?;
    let mut rows=sqlx::query_as::<_,Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?) ORDER BY cas_utc,id")
        .bind(id).bind(period.start.naive_utc()).bind(period.end.naive_utc()).bind(CODES[0]).bind(CODES[1]).fetch(pool);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Krivulje trajanja ni mogoče prebrati.",
        )
    })? {
        while row.cas_utc.and_utc() > start + Duration::hours(1) {
            for (i, total) in totals.iter_mut().enumerate() {
                total
                    .push(&state.calculators[i])
                    .map_err(|_| calculation_error())?;
            }
            start += Duration::hours(1);
            state = BucketState::new(&Period {
                start,
                end: start + Duration::hours(1),
            })?;
        }
        if let Some(i) = CODES[..2].iter().position(|c| *c == row.reading_type) {
            state.calculators[i].observe(
                row.cas_utc.and_utc().timestamp(),
                &row.vrednost,
                row.reading_qualities
                    .as_ref()
                    .is_some_and(|v| has_quality_flags(&v.0)),
            );
        }
    }
    while start < period.end {
        for (i, total) in totals.iter_mut().enumerate() {
            total
                .push(&state.calculators[i])
                .map_err(|_| calculation_error())?;
        }
        start += Duration::hours(1);
        if start < period.end {
            state = BucketState::new(&Period {
                start,
                end: start + Duration::hours(1),
            })?;
        }
    }
    let [import, export] = totals;
    Ok(Json(DurationResponse {
        meter,
        from: q.from,
        to: q.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        start_utc: iso(period.start),
        end_utc: iso(period.end),
        value_basis: "usableIntervals",
        series: vec![
            import.finish("import").map_err(|_| calculation_error())?,
            export.finish("export").map_err(|_| calculation_error())?,
        ],
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonalAverages {
    import_kwh: Option<String>,
    export_kwh: Option<String>,
    net_import_kwh: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonalResult {
    #[serde(flatten)]
    window: calculations::seasons::SeasonWindow,
    start_utc: String,
    end_utc: String,
    complete: bool,
    summary: AnalyticsSummary,
    daily_average: SeasonalAverages,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonsResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    seasons: Vec<SeasonalResult>,
}
pub async fn seasons(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    query: Result<Query<ProfileQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| error(StatusCode::BAD_REQUEST, "Navedite from in to."))?;
    periods::date_range(&q.from, &q.to).map_err(period_error)?;
    let key = format!("seasons:{}:{}", q.from, q.to);
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            in_measurement_snapshot(&pool, async |connection| {
                read_seasons(connection, id, q).await
            })
            .await
        })
        .await
}

pub(crate) async fn read_seasons(
    connection: &mut MySqlConnection,
    id: u32,
    q: ProfileQuery,
) -> Result<Json<SeasonsResponse>, ApiError> {
    let windows = calculations::seasons::windows(&q.from, &q.to).map_err(period_error)?;
    let meter = meter(&mut *connection, id).await?;
    let mut seasons = Vec::with_capacity(windows.len());
    for w in windows {
        let a = monthly_analytics(connection, id, w.from.clone(), w.to.clone()).await?;
        let import = &a.summary.series[0].analysis;
        let export = &a.summary.series[1].analysis;
        let balance = &a.summary.energy_balance;
        let import_complete = import.coverage.status == "complete";
        let export_complete = export.coverage.status == "complete";
        let avg = |value: Option<&BigDecimal>, complete| {
            calculations::seasons::daily_average(value, complete, w.selected_days)
        };
        let daily_average = SeasonalAverages {
            import_kwh: avg(import.available.exact_energy_kwh(), import_complete),
            export_kwh: avg(export.available.exact_energy_kwh(), export_complete),
            net_import_kwh: avg(balance.available.exact_net_import_kwh(), balance.complete),
        };
        let complete =
            !w.calendar_partial && import_complete && export_complete && balance.complete;
        seasons.push(SeasonalResult {
            window: w,
            start_utc: a.start_utc,
            end_utc: a.end_utc,
            complete,
            summary: a.summary,
            daily_average,
        });
    }
    Ok(Json(SeasonsResponse {
        meter,
        from: q.from,
        to: q.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        seasons,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FinanceInput {
    from: String,
    to: String,
    model: FinanceModel,
    price_basis: PriceBasis,
    import_price_eur_kwh: String,
    export_price_eur_kwh: String,
    flat_prices_confirmed: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FinanceModel {
    SeparateEnergy,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PriceBasis {
    ExcludingVat,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceResponse {
    meter: Meter,
    from: String,
    to: String,
    start_utc: String,
    end_utc: String,
    timezone: &'static str,
    interval_minutes: u16,
    model: &'static str,
    price_basis: &'static str,
    import_price_eur_kwh: String,
    export_price_eur_kwh: String,
    summary: AnalyticsSummary,
    valuation: calculations::finance::EnergyValuation,
}
pub async fn finance(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    payload: Result<Json<FinanceInput>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Json(q) = payload.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite veljaven model, obdobje, obe decimalni ceni brez DDV in potrditev enotnih cen.",
        )
    })?;
    let _ = (&q.model, &q.price_basis);
    let period = periods::date_range(&q.from, &q.to).map_err(period_error)?;
    if !q.flat_prices_confirmed {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Potrdite, da enotni ceni veljata za celotno izbrano obdobje.",
        ));
    }
    let import_price=calculations::finance::parse_price(&q.import_price_eur_kwh).map_err(|_|error(StatusCode::BAD_REQUEST,"Cena odjema mora biti nenegativna, z največ šestimi celimi in šestimi decimalnimi mesti."))?;
    let export_price=calculations::finance::parse_price(&q.export_price_eur_kwh).map_err(|_|error(StatusCode::BAD_REQUEST,"Cena oddaje mora biti nenegativna, z največ šestimi celimi in šestimi decimalnimi mesti."))?;
    let import_price_key = import_price.clone().normalized().to_plain_string();
    let export_price_key = export_price.clone().normalized().to_plain_string();
    let parts = periods::buckets(&period, Resolution::Month).map_err(period_error)?;
    let key = format!(
        "finance:{}:{}:{import_price_key}:{export_price_key}",
        q.from, q.to
    );
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            let mut connection = pool.acquire().await.map_err(|_| calculation_error())?;
            let meter = meter(&mut *connection, id).await?;
            let computation = scan_analytics(&mut connection, id, &period, &parts, false).await?;
            let summary = computation.summary;
            let import = &summary.series[0].analysis;
            let export = &summary.series[1].analysis;
            let complete = import.coverage.status == "complete"
                && export.coverage.status == "complete"
                && summary.energy_balance.complete;
            let valuation = calculations::finance::value_energy(
                import.available.energy_kwh.as_deref(),
                export.available.energy_kwh.as_deref(),
                complete,
                &import_price,
                &export_price,
            )
            .map_err(|_| calculation_error())?;
            Ok(Json(FinanceResponse {
                meter,
                from: q.from,
                to: q.to,
                start_utc: iso(period.start),
                end_utc: iso(period.end),
                timezone: "Europe/Ljubljana",
                interval_minutes: 15,
                model: "separateEnergy",
                price_basis: "excludingVat",
                import_price_eur_kwh: import_price.normalized().to_plain_string(),
                export_price_eur_kwh: export_price.normalized().to_plain_string(),
                summary,
                valuation,
            }))
        })
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceReportResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    report: calculations::finance_report::Report,
}
pub async fn finance_report(
    State(pool): State<MySqlPool>,
    Path(raw): Path<String>,
    payload: Result<
        Json<calculations::finance_report::ReportInput>,
        axum::extract::rejection::JsonRejection,
    >,
) -> Result<Json<FinanceReportResponse>, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Json(q) = payload.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite veljaven model, cenovna obdobja in potrebne potrditve.",
        )
    })?;
    in_measurement_snapshot(&pool, async |connection| {
        read_finance_report(connection, id, q).await
    })
    .await
}

pub(crate) async fn read_finance_report(
    connection: &mut MySqlConnection,
    id: u32,
    q: calculations::finance_report::ReportInput,
) -> Result<Json<FinanceReportResponse>, ApiError> {
    let slices=calculations::finance_report::plan(&q).map_err(|_|error(StatusCode::BAD_REQUEST,"Cenik mora brez vrzeli ali prekrivanja pokriti celotno obdobje. Netiranje zahteva eno cenovno obdobje in potrditev celotnega obračunskega obdobja."))?;
    let meter = meter(&mut *connection, id).await?;
    let mut data = Vec::with_capacity(slices.len());
    for p in &slices {
        let a = monthly_analytics(connection, id, p.from.clone(), p.to.clone()).await?;
        let i = &a.summary.series[0].analysis;
        let e = &a.summary.series[1].analysis;
        let b = &a.summary.energy_balance;
        data.push(calculations::finance_report::SliceData {
            from: p.from.clone(),
            to: p.to.clone(),
            import_kwh: i.available.energy_kwh.clone(),
            export_kwh: e.available.energy_kwh.clone(),
            net_kwh: b.available.net_import_kwh.clone(),
            coverage: calculations::finance_report::Coverage {
                expected_intervals: i.coverage.expected_intervals,
                import_intervals: i.coverage.usable_intervals,
                export_intervals: e.coverage.usable_intervals,
                matched_intervals: b.matched_intervals,
                import_annotations: i.coverage.annotated_intervals,
                export_annotations: e.coverage.annotated_intervals,
                invalid_readings: i.coverage.invalid_readings + e.coverage.invalid_readings,
            },
        });
    }
    let from = q.from.clone();
    let to = q.to.clone();
    let report =
        calculations::finance_report::build(q, &slices, data).map_err(|_| calculation_error())?;
    Ok(Json(FinanceReportResponse {
        meter,
        from,
        to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        report,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualityQuery {
    from: String,
    to: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualitySeries {
    reading_type: &'static str,
    label: &'static str,
    quantity: &'static str,
    direction: &'static str,
    unit: Option<&'static str>,
    #[serde(flatten)]
    quality: calculations::quality::QualityAnalysis,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    timestamp_meaning: &'static str,
    start_utc: String,
    end_utc: String,
    range_limit: usize,
    series: Vec<QualitySeries>,
}
pub async fn quality(
    State(pool): State<MySqlPool>,
    Extension(cache): Extension<AnalyticsCache>,
    Extension(revision): Extension<MeasurementRevision>,
    Path(raw): Path<String>,
    query: Result<Query<QualityQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite začetni in končni lokalni datum (from in to). Oba sta vključena v obdobje.",
        )
    })?;
    let key = format!("quality:{}:{}", q.from, q.to);
    cache
        .response(id, revision.0.as_deref(), key, async move || {
            read_quality(&pool, id, q).await
        })
        .await
}

pub(crate) async fn read_quality(
    pool: &MySqlPool,
    id: u32,
    q: QualityQuery,
) -> Result<Json<QualityResponse>, ApiError> {
    let period = periods::date_range(&q.from, &q.to).map_err(period_error)?;
    let parts = periods::buckets(&period, Resolution::Month).map_err(period_error)?;
    let meter = meter(pool, id).await?;
    let w = window(&period)?;
    let mut totals: [calculations::quality::QualityRollup; 3] =
        std::array::from_fn(|i| calculations::quality::QualityRollup::new(w, kind(i)));
    let mut index = 0;
    let mut state = BucketState::new(&parts[0].period)?;
    let mut rows=sqlx::query_as::<_,Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?,?) ORDER BY cas_utc,id")
        .bind(id).bind(period.start.naive_utc()).bind(period.end.naive_utc()).bind(CODES[0]).bind(CODES[1]).bind(CODES[2]).fetch(pool);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Kakovosti meritev ni mogoče prebrati.",
        )
    })? {
        let end = row.cas_utc.and_utc().timestamp();
        while index + 1 < parts.len() && end > parts[index].period.end.timestamp() {
            for (r, c) in totals.iter_mut().zip(&state.calculators) {
                r.push(c).map_err(|_| calculation_error())?;
            }
            index += 1;
            state = BucketState::new(&parts[index].period)?;
        }
        if let Some(i) = CODES.iter().position(|c| *c == row.reading_type) {
            state.calculators[i].observe(
                end,
                &row.vrednost,
                row.reading_qualities
                    .as_ref()
                    .is_some_and(|v| has_quality_flags(&v.0)),
            );
        }
    }
    loop {
        for (r, c) in totals.iter_mut().zip(&state.calculators) {
            r.push(c).map_err(|_| calculation_error())?;
        }
        index += 1;
        if index == parts.len() {
            break;
        }
        state = BucketState::new(&parts[index].period)?;
    }
    let series = totals
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let meta = series_metadata(CODES[i]);
            Ok(QualitySeries {
                reading_type: CODES[i],
                label: meta.label,
                quantity: meta.quantity,
                direction: meta.direction,
                unit: meta.unit,
                quality: r.finish().map_err(|_| calculation_error())?,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(QualityResponse {
        meter,
        from: q.from,
        to: q.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        start_utc: iso(period.start),
        end_utc: iso(period.end),
        range_limit: calculations::quality::RANGE_LIMIT,
        series,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternQuery {
    from: String,
    to: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    timestamp_meaning: &'static str,
    start_utc: String,
    end_utc: String,
    reference_from: String,
    reference_to: String,
    reference_start_utc: String,
    reference_end_utc: String,
    method: &'static str,
    value_basis: &'static str,
    division_decimal_places: u32,
    lookback_days: u16,
    minimum_reference_days: u8,
    fence_multiplier: &'static str,
    minimum_absolute_deviation_kw: &'static str,
    minimum_relative_deviation_percent: &'static str,
    persistent_minimum_days: u8,
    persistent_minimum_hours_per_day: u8,
    reference_profiles: Vec<calculations::patterns::ReferenceProfile>,
    days: Vec<calculations::patterns::PatternDay>,
    summary: calculations::patterns::PatternSummary,
    groups: Vec<calculations::patterns::PatternGroup>,
}
pub async fn patterns(
    State(pool): State<MySqlPool>,
    Path(raw): Path<String>,
    query: Result<Query<PatternQuery>, QueryRejection>,
) -> Result<Json<PatternResponse>, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite from in to brez dodatnih parametrov.",
        )
    })?;
    let mut accumulator =
        calculations::patterns::PatternAccumulator::new(&q.from, &q.to).map_err(|_| {
            error(
                StatusCode::BAD_REQUEST,
                "Izberite veljavno obdobje do 31 dni z veljavnimi mejami osmih predhodnih tednov.",
            )
        })?;
    let meter = meter(&pool, id).await?;
    let from_utc = accumulator.analysis_period.start;
    let end_utc = accumulator.analysis_period.end;
    let reference_from = accumulator.reference_from.clone();
    let reference_to = accumulator.reference_to.clone();
    let reference_start = accumulator.history_period.start;
    let mut start = reference_start;
    let mut state = BucketState::new(&Period {
        start,
        end: start + Duration::hours(1),
    })?;
    let mut rows=sqlx::query_as::<_,Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?) ORDER BY cas_utc,id")
        .bind(id).bind(reference_start.naive_utc()).bind(end_utc.naive_utc()).bind(CODES[0]).bind(CODES[1]).fetch(&pool);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Zgodovinskih vzorcev ni mogoče prebrati.",
        )
    })? {
        while row.cas_utc.and_utc() > start + Duration::hours(1) {
            accumulator
                .push(
                    start,
                    [
                        &state.calculators[0].analysis(),
                        &state.calculators[1].analysis(),
                    ],
                )
                .map_err(|_| calculation_error())?;
            start += Duration::hours(1);
            state = BucketState::new(&Period {
                start,
                end: start + Duration::hours(1),
            })?;
        }
        if let Some(i) = CODES[..2].iter().position(|code| *code == row.reading_type) {
            state.calculators[i].observe(
                row.cas_utc.and_utc().timestamp(),
                &row.vrednost,
                row.reading_qualities
                    .as_ref()
                    .is_some_and(|v| has_quality_flags(&v.0)),
            );
        }
    }
    while start < end_utc {
        accumulator
            .push(
                start,
                [
                    &state.calculators[0].analysis(),
                    &state.calculators[1].analysis(),
                ],
            )
            .map_err(|_| calculation_error())?;
        start += Duration::hours(1);
        if start < end_utc {
            state = BucketState::new(&Period {
                start,
                end: start + Duration::hours(1),
            })?;
        }
    }
    let result = accumulator.finish().map_err(|_| calculation_error())?;
    Ok(Json(PatternResponse {
        meter,
        from: q.from,
        to: q.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        start_utc: iso(from_utc),
        end_utc: iso(end_utc),
        reference_from,
        reference_to,
        reference_start_utc: iso(reference_start),
        reference_end_utc: iso(from_utc),
        method: "sameWeekdayHourMedianIqrV1",
        value_basis: "completeLocalHours",
        division_decimal_places: 12,
        lookback_days: 56,
        minimum_reference_days: 4,
        fence_multiplier: "1.5",
        minimum_absolute_deviation_kw: "0.25",
        minimum_relative_deviation_percent: "25",
        persistent_minimum_days: 3,
        persistent_minimum_hours_per_day: 3,
        reference_profiles: result.references,
        days: result.days,
        summary: result.summary,
        groups: result.groups,
    }))
}

pub(crate) fn parse_threshold(value: &str) -> Result<BigDecimal, ApiError> {
    let parts: Vec<_> = value.split('.').collect();
    if parts.is_empty()
        || parts.len() > 2
        || parts[0].is_empty()
        || parts[0].len() > 22
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        || parts.get(1).is_some_and(|p| p.len() > 20)
    {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Prag mora biti nenegativno decimalno število v kW.",
        ));
    }
    let threshold = value
        .parse::<BigDecimal>()
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Prag ni veljaven."))?;
    Ok(threshold)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InsightsQuery {
    from: String,
    to: String,
    #[serde(default = "default_threshold")]
    threshold_kw: String,
    #[serde(default = "default_night_start")]
    start_hour: u8,
    #[serde(default = "default_night_end")]
    end_hour: u8,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InsightsResponse {
    meter: Meter,
    from: String,
    to: String,
    timezone: &'static str,
    interval_minutes: u16,
    timestamp_meaning: &'static str,
    start_utc: String,
    end_utc: String,
    reference_from: String,
    reference_to: String,
    method: &'static str,
    start_hour: u8,
    end_hour: u8,
    threshold_kw: String,
    #[serde(flatten)]
    report: calculations::insights::InsightReport,
}
pub async fn insights(
    State(pool): State<MySqlPool>,
    Path(raw): Path<String>,
    query: Result<Query<InsightsQuery>, QueryRejection>,
) -> Result<Json<InsightsResponse>, ApiError> {
    let id = parse_meter_id(&raw)?;
    let Query(q) = query.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Navedite from, to ter veljavne nastavitve analize brez dodatnih parametrov.",
        )
    })?;
    let threshold = parse_threshold(&q.threshold_kw)?;
    let normalized_threshold = threshold.normalized().to_plain_string();
    let mut accumulator = calculations::insights::InsightsAccumulator::new(
        &q.from,
        &q.to,
        threshold,
        q.start_hour,
        q.end_hour,
    )
    .map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Izberite veljavno obdobje do 31 dni, različni nočni uri 0–23 in nenegativen prag.",
        )
    })?;
    let period = accumulator.analysis_period.clone();
    let history = accumulator.history_period.clone();
    let reference_from = accumulator.reference_from.clone();
    let reference_to = accumulator.reference_to.clone();
    let meter = meter(&pool, id).await?;
    let mut rows = sqlx::query_as::<_, Row>("SELECT reading_type,cas_utc,vrednost,reading_qualities FROM meritve FORCE INDEX (idx_meritve_mesto_cas) WHERE merilno_mesto_id=? AND cas_utc>? AND cas_utc<=? AND reading_type IN (?,?) ORDER BY cas_utc,id")
        .bind(id).bind(history.start.naive_utc()).bind(history.end.naive_utc()).bind(CODES[0]).bind(CODES[1]).fetch(&pool);
    while let Some(row) = rows.try_next().await.map_err(|_| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Ugotovitev ni mogoče pripraviti.",
        )
    })? {
        if let Some(i) = CODES[..2].iter().position(|code| *code == row.reading_type) {
            accumulator
                .observe(
                    row.cas_utc.and_utc().timestamp(),
                    i,
                    &row.vrednost,
                    row.reading_qualities
                        .as_ref()
                        .is_some_and(|v| has_quality_flags(&v.0)),
                )
                .map_err(|_| calculation_error())?;
        }
    }
    let report = accumulator.finish().map_err(|_| calculation_error())?;
    Ok(Json(InsightsResponse {
        meter,
        from: q.from,
        to: q.to,
        timezone: "Europe/Ljubljana",
        interval_minutes: 15,
        timestamp_meaning: "intervalEnd",
        start_utc: iso(period.start),
        end_utc: iso(period.end),
        reference_from,
        reference_to,
        method: "evidenceRulesV1",
        start_hour: q.start_hour,
        end_hour: q.end_hour,
        threshold_kw: normalized_threshold,
        report,
    }))
}
