use axum::{
    Extension, Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::StatusCode,
    routing::{get, post},
};
use backend::calculations::periods::parse_date;
use bigdecimal::BigDecimal;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, MySqlPool};

use crate::measurement_api::access::{ApiError, Viewer, error};

pub fn routes(pool: MySqlPool) -> Router {
    Router::new()
        .route("/api/bills", get(list).post(create))
        .route("/api/bills/{id}/update", post(update))
        .route("/api/bills/{id}/delete", post(delete))
        .with_state(pool)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Input {
    from: String,
    to: String,
    amount_eur: String,
    energy_kwh: Option<String>,
    #[serde(default)]
    allow_duplicate: bool,
}

struct Values {
    from: NaiveDate,
    to: NaiveDate,
    amount: BigDecimal,
    energy: Option<BigDecimal>,
}

impl Values {
    fn parse(input: &Input) -> Result<Self, ApiError> {
        let invalid_dates = || {
            error(
                StatusCode::BAD_REQUEST,
                "Vnesite veljaven prvi in zadnji dan obračunskega obdobja.",
            )
        };
        let from = parse_date(&input.from).map_err(|_| invalid_dates())?;
        let to = parse_date(&input.to).map_err(|_| invalid_dates())?;
        if from > to {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Zadnji dan obračuna ne more biti pred prvim.",
            ));
        }
        let amount = decimal(&input.amount_eur, 12, 2).ok_or_else(|| {
            error(
                StatusCode::BAD_REQUEST,
                "Vnesite skupni znesek v evrih z največ dvema decimalkama, na primer 82,45.",
            )
        })?;
        let energy = input.energy_kwh.as_deref().map(str::trim).filter(|input| !input.is_empty())
            .map(|input| decimal(input, 18, 12).filter(|value| value >= &0).ok_or_else(|| error(
                StatusCode::BAD_REQUEST, "Za obračunano energijo vnesite nič ali več kWh z največ 12 decimalkami."
            ))).transpose()?;
        Ok(Self {
            from,
            to,
            amount,
            energy,
        })
    }
}

fn decimal(input: &str, max_integer: usize, max_fraction: usize) -> Option<BigDecimal> {
    let input = input.trim();
    let unsigned = input.strip_prefix('-').unwrap_or(input);
    let (whole, fraction) = unsigned.split_once([',', '.']).unwrap_or((unsigned, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty()
        || whole.len() > max_integer
        || !digits(whole)
        || fraction.len() > max_fraction
        || !digits(fraction)
        || unsigned.ends_with([',', '.'])
    {
        return None;
    }
    input.replace(',', ".").parse().ok()
}

#[derive(FromRow)]
struct StoredBill {
    id: u32,
    period_start: NaiveDate,
    period_end: NaiveDate,
    amount_eur: BigDecimal,
    energy_kwh: Option<BigDecimal>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bill {
    id: u32,
    from: NaiveDate,
    to: NaiveDate,
    days: i64,
    amount_eur: String,
    energy_kwh: Option<String>,
}

impl From<StoredBill> for Bill {
    fn from(row: StoredBill) -> Self {
        Self {
            id: row.id,
            from: row.period_start,
            to: row.period_end,
            days: (row.period_end - row.period_start).num_days() + 1,
            amount_eur: row.amount_eur.with_scale(2).to_plain_string(),
            energy_kwh: row
                .energy_kwh
                .map(|value| value.normalized().to_plain_string()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    bills: Vec<Bill>,
    recent_difference_eur: Option<String>,
}

async fn list(
    State(pool): State<MySqlPool>,
    Extension(viewer): Extension<Viewer>,
) -> Result<Json<Overview>, ApiError> {
    let user_id = owner(&viewer)?;
    let rows = sqlx::query_as::<_, StoredBill>(
        "SELECT id, period_start, period_end, amount_eur, energy_kwh FROM electricity_bills \
         WHERE user_id=? ORDER BY period_end DESC, period_start DESC, id DESC",
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(unavailable)?;
    let recent_difference_eur = match rows.as_slice() {
        [latest, previous, ..] if latest.period_start > previous.period_end => Some(
            (&latest.amount_eur - &previous.amount_eur)
                .with_scale(2)
                .to_plain_string(),
        ),
        _ => None,
    };
    Ok(Json(Overview {
        bills: rows.into_iter().map(Bill::from).collect(),
        recent_difference_eur,
    }))
}

async fn create(
    State(pool): State<MySqlPool>,
    Extension(viewer): Extension<Viewer>,
    body: Result<Json<Input>, JsonRejection>,
) -> Result<Json<Saved>, ApiError> {
    save(&pool, owner(&viewer)?, None, input(body)?).await
}

async fn update(
    State(pool): State<MySqlPool>,
    Extension(viewer): Extension<Viewer>,
    Path(id): Path<u32>,
    body: Result<Json<Input>, JsonRejection>,
) -> Result<Json<Saved>, ApiError> {
    save(&pool, owner(&viewer)?, Some(id), input(body)?).await
}

#[derive(Serialize)]
struct Saved {
    id: u32,
}

async fn save(
    pool: &MySqlPool,
    user_id: &str,
    id: Option<u32>,
    input: Input,
) -> Result<Json<Saved>, ApiError> {
    let values = Values::parse(&input)?;
    let mut tx = pool.begin().await.map_err(unavailable)?;
    let exists: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE id=? FOR UPDATE")
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable)?;
    if exists.is_none() {
        return Err(sign_in());
    }
    if let Some(id) = id {
        let present: Option<u32> = sqlx::query_scalar(
            "SELECT id FROM electricity_bills WHERE id=? AND user_id=? FOR UPDATE",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable)?;
        if present.is_none() {
            return Err(not_found());
        }
    }
    let amount = values.amount.to_plain_string();
    let energy = values.energy.map(|value| value.to_plain_string());
    if !input.allow_duplicate {
        let duplicate: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM electricity_bills WHERE user_id=? AND period_start=? \
             AND period_end=? AND amount_eur=CAST(? AS DECIMAL(14,2)) AND (? IS NULL OR id<>?))",
        )
        .bind(user_id)
        .bind(values.from)
        .bind(values.to)
        .bind(&amount)
        .bind(id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
        if duplicate {
            return Err(error(
                StatusCode::CONFLICT,
                "Račun z istim obdobjem in zneskom že obstaja. Če gre za drug račun, ga lahko vseeno shranite.",
            ));
        }
    }
    let id = if let Some(id) = id {
        sqlx::query("UPDATE electricity_bills SET period_start=?, period_end=?, amount_eur=?, energy_kwh=? WHERE id=? AND user_id=?")
            .bind(values.from).bind(values.to).bind(&amount).bind(&energy).bind(id).bind(user_id)
            .execute(&mut *tx).await.map_err(unavailable)?;
        id
    } else {
        let inserted = sqlx::query("INSERT INTO electricity_bills (user_id, period_start, period_end, amount_eur, energy_kwh) VALUES (?,?,?,?,?)")
            .bind(user_id).bind(values.from).bind(values.to).bind(&amount).bind(&energy)
            .execute(&mut *tx).await.map_err(unavailable)?;
        u32::try_from(inserted.last_insert_id()).map_err(|_| {
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Računa trenutno ni mogoče shraniti.",
            )
        })?
    };
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(Saved { id }))
}

async fn delete(
    State(pool): State<MySqlPool>,
    Extension(viewer): Extension<Viewer>,
    Path(id): Path<u32>,
) -> Result<Json<Saved>, ApiError> {
    let user_id = owner(&viewer)?;
    let deleted = sqlx::query("DELETE FROM electricity_bills WHERE id=? AND user_id=?")
        .bind(id)
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(unavailable)?;
    if deleted.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(Json(Saved { id }))
}

fn input(body: Result<Json<Input>, JsonRejection>) -> Result<Input, ApiError> {
    body.map(|Json(input)| input).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "Podatkov z računa ni mogoče prebrati. Preverite vnos.",
        )
    })
}

fn owner(viewer: &Viewer) -> Result<&str, ApiError> {
    viewer.user_id.as_deref().ok_or_else(sign_in)
}

fn sign_in() -> ApiError {
    error(
        StatusCode::UNAUTHORIZED,
        "Za pregled računov se prijavite v Elektrarna.si.",
    )
}

fn not_found() -> ApiError {
    error(StatusCode::NOT_FOUND, "Računa ni mogoče najti.")
}

fn unavailable(_: sqlx::Error) -> ApiError {
    error(
        StatusCode::SERVICE_UNAVAILABLE,
        "Računov trenutno ni mogoče obdelati. Poskusite znova.",
    )
}
