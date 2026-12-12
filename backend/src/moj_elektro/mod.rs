pub(crate) mod file_import;
mod provider;
mod store;
#[cfg(test)]
mod tests;
mod token;

use std::{sync::Arc, time::Duration};

use axum::{
    Extension, Json, Router,
    extract::State,
    http::StatusCode,
    middleware,
    routing::{get, post},
};
use backend::calculations::periods::parse_date;
use chrono::{Datelike, Days, NaiveDate, Utc};
use chrono_tz::Europe::Ljubljana;
use provider::{Provider, ProviderError};
use serde::{Deserialize, Serialize};
use sqlx::MySqlPool;
use store::{Job, JobError, Overview, StoreError};
use token::TokenKey;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::measurement_api::access::{ApiError, Viewer, error};

#[derive(Clone)]
pub struct MojElektro {
    pool: MySqlPool,
    provider: Provider,
    key: Option<TokenKey>,
    slots: Arc<Semaphore>,
}

impl MojElektro {
    pub fn from_env(pool: MySqlPool) -> Result<Self, String> {
        Ok(Self {
            pool,
            provider: Provider::from_env()?,
            key: TokenKey::from_env()?,
            slots: Arc::new(Semaphore::new(3)),
        })
    }

    pub fn routes(self) -> Router {
        Router::new()
            .route("/api/moj-elektro/connections", get(connections))
            .route("/api/moj-elektro/connect", post(connect))
            .route("/api/moj-elektro/import", post(import))
            .route("/api/moj-elektro/cancel", post(cancel))
            .route("/api/moj-elektro/disconnect", post(disconnect))
            .merge(file_import::routes())
            .layer(middleware::from_fn(require_account))
            .with_state(self)
    }

    pub fn start_scheduler(&self) {
        let Some(key) = self.key.clone() else {
            return;
        };
        let service = self.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(60));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                let Ok(meters) = store::due_meters(&service.pool).await else {
                    continue;
                };
                for meter in meters {
                    let Ok(slot) = service.slot() else {
                        break;
                    };
                    if let Ok(Some(job)) = store::scheduled(&service.pool, meter, &key).await {
                        service.start_job(job, slot);
                    }
                }
            }
        });
    }

    fn slot(&self) -> Result<OwnedSemaphorePermit, ApiError> {
        self.slots.clone().try_acquire_owned().map_err(|_| {
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Uvoz je trenutno zaseden. Poskusite znova čez nekaj trenutkov.",
            )
        })
    }

    fn start_job(&self, job: Job, slot: OwnedSemaphorePermit) {
        let service = self.clone();
        tokio::spawn(async move {
            let _slot = slot;
            let outcome = tokio::time::timeout(
                Duration::from_secs(25 * 60),
                store::run(&service.pool, &service.provider, &job),
            )
            .await
            .unwrap_or(Err(JobError::Timeout));
            if store::finish(&service.pool, &job, outcome).await.is_err() {
                eprintln!("Končnega stanja uvoza Moj Elektro ni bilo mogoče shraniti.");
            }
        });
    }
}

async fn require_account(
    Extension(viewer): Extension<Viewer>,
    request: axum::extract::Request,
    next: middleware::Next,
) -> Result<axum::response::Response, ApiError> {
    viewer.require_user()?;
    Ok(next.run(request).await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Connections {
    auto_refresh_available: bool,
    connections: Vec<ConnectionStatus>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionStatus {
    #[serde(flatten)]
    entry: Overview,
    latest_date: Option<String>,
    last_success_at: Option<String>,
}

async fn connections(
    State(service): State<MojElektro>,
    Extension(viewer): Extension<Viewer>,
) -> Result<Json<Connections>, ApiError> {
    let owner = viewer.require_user()?;
    let entries = store::overview(&service.pool, owner)
        .await
        .map_err(store_error)?;
    let connections = entries
        .into_iter()
        .map(|mut entry| {
            let latest_date = entry.latest.map(|value| {
                (value.and_utc() - chrono::TimeDelta::seconds(1))
                    .with_timezone(&Ljubljana)
                    .date_naive()
                    .to_string()
            });
            let last_success_at = entry
                .last_success_at
                .map(|value| value.and_utc().to_rfc3339());
            entry.auto_refresh &= service.key.is_some();
            ConnectionStatus {
                entry,
                latest_date,
                last_success_at,
            }
        })
        .collect();
    Ok(Json(Connections {
        auto_refresh_available: service.key.is_some(),
        connections,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Connect {
    eimm: String,
    token: String,
    auto_refresh: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Started {
    meter_id: u32,
}

async fn connect(
    State(service): State<MojElektro>,
    Extension(viewer): Extension<Viewer>,
    Json(input): Json<Connect>,
) -> Result<(StatusCode, Json<Started>), ApiError> {
    let owner = viewer.require_user()?;
    let eimm = input.eimm.trim();
    if !provider::valid_eimm(eimm) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Vpišite EIMM v obliki 4-123456.",
        ));
    }
    let token = store::supplied_token(input.token).ok_or_else(invalid_token)?;
    let key = if input.auto_refresh {
        Some(service.key.as_ref().ok_or_else(|| {
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Samodejno osveževanje trenutno ni na voljo.",
            )
        })?)
    } else {
        None
    };
    let slot = service.slot()?;
    let gsrn = service
        .provider
        .verify(eimm, &token)
        .await
        .map_err(provider_error)?;
    let to = last_full_day();
    let from = to - Days::new(6);
    let job = store::link(&service.pool, owner, eimm, &gsrn, (from, to), token, key)
        .await
        .map_err(store_error)?;
    let meter_id = job.meter_id;
    service.start_job(job, slot);
    Ok((StatusCode::ACCEPTED, Json(Started { meter_id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Import {
    meter_id: u32,
    from: String,
    to: String,
    token: Option<String>,
}

async fn import(
    State(service): State<MojElektro>,
    Extension(viewer): Extension<Viewer>,
    Json(input): Json<Import>,
) -> Result<(StatusCode, Json<Started>), ApiError> {
    let owner = viewer.require_user()?;
    let (from, to) = range(&input.from, &input.to, last_full_day())?;
    let token = input
        .token
        .filter(|value| !value.trim().is_empty())
        .map(|value| store::supplied_token(value).ok_or_else(invalid_token))
        .transpose()?;
    let slot = service.slot()?;
    let job = store::import(
        &service.pool,
        owner,
        input.meter_id,
        from,
        to,
        token,
        service.key.as_ref(),
    )
    .await
    .map_err(store_error)?;
    let meter_id = job.meter_id;
    service.start_job(job, slot);
    Ok((StatusCode::ACCEPTED, Json(Started { meter_id })))
}

fn last_full_day() -> NaiveDate {
    Utc::now()
        .with_timezone(&Ljubljana)
        .date_naive()
        .pred_opt()
        .expect("current local date")
}

fn range(
    from: &str,
    to: &str,
    last_full_day: NaiveDate,
) -> Result<(NaiveDate, NaiveDate), ApiError> {
    let invalid = || {
        error(
            StatusCode::BAD_REQUEST,
            "Izberite do 1096 dni. Zadnji datum je lahko včeraj.",
        )
    };
    let from = parse_date(from).map_err(|_| invalid())?;
    let to = parse_date(to).map_err(|_| invalid())?;
    if from > to || to > last_full_day || (to - from).num_days() >= 1096 || from.year() < 1900 {
        return Err(invalid());
    }
    Ok((from, to))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MeterInput {
    meter_id: u32,
}

async fn cancel(
    State(service): State<MojElektro>,
    Extension(viewer): Extension<Viewer>,
    Json(input): Json<MeterInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    change_connection(&service, &viewer, input.meter_id, false).await
}

async fn disconnect(
    State(service): State<MojElektro>,
    Extension(viewer): Extension<Viewer>,
    Json(input): Json<MeterInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    change_connection(&service, &viewer, input.meter_id, true).await
}

async fn change_connection(
    service: &MojElektro,
    viewer: &Viewer,
    meter_id: u32,
    disconnect: bool,
) -> Result<Json<serde_json::Value>, ApiError> {
    store::stop(&service.pool, viewer.require_user()?, meter_id, disconnect)
        .await
        .map_err(store_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

fn invalid_token() -> ApiError {
    error(
        StatusCode::BAD_REQUEST,
        "Prilepite veljaven žeton iz razdelka API storitve.",
    )
}

fn provider_error(reason: ProviderError) -> ApiError {
    let (status, message) = match reason {
        ProviderError::InvalidToken => (
            StatusCode::BAD_REQUEST,
            "Moj Elektro žetona ni sprejel. Preverite, ali je še veljaven.",
        ),
        ProviderError::Forbidden => (
            StatusCode::BAD_REQUEST,
            "Moj Elektro ni potrdil dostopa. Preverite EIMM in veljavnost žetona.",
        ),
        ProviderError::RateLimited(_) => (
            StatusCode::TOO_MANY_REQUESTS,
            "Moj Elektro omejuje število zahtev. Poskusite znova pozneje.",
        ),
        ProviderError::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Moj Elektro trenutno ni dosegljiv. Poskusite znova pozneje.",
        ),
        ProviderError::InvalidResponse => (
            StatusCode::BAD_GATEWAY,
            "Odgovora Moj Elektro ni bilo mogoče preveriti.",
        ),
    };
    error(status, message)
}

fn store_error(reason: StoreError) -> ApiError {
    let (status, message) = match reason {
        StoreError::NotFound => (StatusCode::NOT_FOUND, "Merilnega mesta ni mogoče najti."),
        StoreError::Busy => (StatusCode::CONFLICT, "Za to merilno mesto uvoz že poteka."),
        StoreError::NeedsToken => (
            StatusCode::BAD_REQUEST,
            "Za ta uvoz ponovno prilepite žeton Moj Elektro.",
        ),
        StoreError::IdentityChanged => (
            StatusCode::CONFLICT,
            "Moj Elektro za ta EIMM vrača drug GSRN. Obrnite se na podporo.",
        ),
        StoreError::TooManyMeters => (
            StatusCode::CONFLICT,
            "V računu ste dosegli omejitev 20 merilnih mest.",
        ),
        StoreError::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Uvoza trenutno ni mogoče pripraviti. Poskusite znova.",
        ),
    };
    error(status, message)
}
