mod parse;

use axum::{
    Extension, Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use chrono::Utc;
use serde::Serialize;
use sqlx::MySqlPool;

use super::{
    MojElektro,
    store::{self, StoreError},
};
use crate::{
    authentication::integrity::SigningKey,
    measurement_api::access::{ApiError, Viewer, error},
};
use parse::Parsed;

pub const MAX_FILE_SIZE: usize = 12 * 1024 * 1024;

pub(super) fn routes() -> Router<MojElektro> {
    Router::new()
        .route("/api/moj-elektro/file-preview", post(preview))
        .route("/api/moj-elektro/file-import", post(import))
        .layer(DefaultBodyLimit::max(MAX_FILE_SIZE))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    #[serde(flatten)]
    summary: parse::Summary,
    confirmation: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    meter_id: u32,
    readings: u32,
}

enum Rejection {
    Api(ApiError),
    Invalid(parse::FileError),
}

impl From<ApiError> for Rejection {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl IntoResponse for Rejection {
    fn into_response(self) -> Response {
        match self {
            Self::Api(error) => error.into_response(),
            Self::Invalid(error) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(serde_json::json!({ "error": error.message, "line": error.line })),
            )
                .into_response(),
        }
    }
}

async fn preview(
    State(service): State<MojElektro>,
    Extension(viewer): Extension<Viewer>,
    Extension(key): Extension<SigningKey>,
    headers: HeaderMap,
    file: Bytes,
) -> Result<Json<Preview>, Rejection> {
    let owner = viewer.require_user()?;
    require_csv(&headers)?;
    let _slot = service.slot()?;
    let parsed = parse_file(file.clone()).await?;
    let confirmation = key.sign_file_preview(owner, &file, Utc::now().timestamp() + 600);
    Ok(Json(Preview {
        summary: parsed.summary,
        confirmation,
    }))
}

async fn import(
    State(service): State<MojElektro>,
    Extension(viewer): Extension<Viewer>,
    Extension(key): Extension<SigningKey>,
    headers: HeaderMap,
    file: Bytes,
) -> Result<Json<Saved>, Rejection> {
    let owner = viewer.require_user()?;
    require_csv(&headers)?;
    let confirmation = headers
        .get("x-elektrarna-file-preview")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !key.verify_file_preview(owner, &file, confirmation, Utc::now().timestamp()) {
        return Err(error(
            StatusCode::CONFLICT,
            "Pred potrditvijo znova pripravite predogled iste datoteke.",
        )
        .into());
    }
    let _slot = service.slot()?;
    let parsed = parse_file(file).await?;
    persist(&service.pool, owner, parsed)
        .await
        .map(Json)
        .map_err(|err| file_store_error(err).into())
}

fn require_csv(headers: &HeaderMap) -> Result<(), ApiError> {
    let kind = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next());
    if kind.is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/csv")) {
        return Ok(());
    }
    Err(error(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "Izberite datoteko CSV iz portala Moj Elektro.",
    ))
}

async fn parse_file(file: Bytes) -> Result<Parsed, Rejection> {
    tokio::task::spawn_blocking(move || parse::parse(&file, Utc::now()))
        .await
        .map_err(|_| {
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Datoteke trenutno ni mogoče preveriti.",
            )
        })?
        .map_err(Rejection::Invalid)
}

fn file_store_error(err: StoreError) -> ApiError {
    match err {
        StoreError::IdentityChanged => error(
            StatusCode::CONFLICT,
            "Datoteka za ta EIMM vsebuje drugačen GSRN. Preverite, ali ste izvozili pravo merilno mesto.",
        ),
        _ => super::store_error(err),
    }
}

async fn persist(pool: &MySqlPool, owner: &str, file: Parsed) -> Result<Saved, StoreError> {
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, String>("SELECT id FROM users WHERE id=? FOR UPDATE")
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;
    let eimm = &file.summary.eimm;
    let previous: Option<(u32, String)> = sqlx::query_as(
        "SELECT meter_id, gsrn FROM moj_elektro_file_meters WHERE user_id=? AND eimm=? FOR UPDATE",
    )
    .bind(owner)
    .bind(eimm)
    .fetch_optional(&mut *tx)
    .await?;
    let meter_id = if let Some((id, gsrn)) = previous {
        if gsrn != file.gsrn {
            return Err(StoreError::IdentityChanged);
        }
        id
    } else {
        if store::owned_meters(&mut tx, owner).await? >= store::MAX_METERS {
            return Err(StoreError::TooManyMeters);
        }
        let id = store::create_meter(
            &mut tx,
            owner,
            &format!("Merilno mesto {eimm} (iz datoteke)"),
        )
        .await?;
        sqlx::query(
            "INSERT INTO moj_elektro_file_meters (meter_id,user_id,eimm,gsrn) VALUES (?,?,?,?)",
        )
        .bind(id)
        .bind(owner)
        .bind(eimm)
        .bind(&file.gsrn)
        .execute(&mut *tx)
        .await?;
        id
    };
    store::write_readings(&mut tx, meter_id, &file.readings).await?;
    sqlx::query(
        "INSERT INTO uvozi (merilno_mesto_id,datum_od,datum_do,zacetek,konec,status,stevilo_meritev,obdelano_do) \
         VALUES (?,?,?,UTC_TIMESTAMP(),UTC_TIMESTAMP(),'uspesen',?,?)",
    ).bind(meter_id).bind(file.summary.from).bind(file.summary.to)
        .bind(file.summary.readings).bind(file.summary.to).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Saved {
        meter_id,
        readings: file.summary.readings,
    })
}
