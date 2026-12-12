use axum::{Extension, Json, extract::State, http::StatusCode};
use sqlx::MySqlPool;

use super::access::Viewer;
use super::models::{ErrorResponse, HealthResponse, Meter};

#[derive(serde::Serialize)]
pub struct ListedMeter {
    #[serde(flatten)]
    meter: Meter,
    source: String,
}

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

pub async fn list_meters(
    State(pool): State<MySqlPool>,
    Extension(viewer): Extension<Viewer>,
) -> Result<Json<Vec<ListedMeter>>, (StatusCode, Json<ErrorResponse>)> {
    let rows: Vec<(u32, String, String)> = sqlx::query_as(
        "SELECT m.id, COALESCE(NULLIF(TRIM(m.naziv), ''), m.usage_point) AS name, \
                CASE WHEN m.owner_user_id IS NULL THEN 'demo' \
                     WHEN f.meter_id IS NOT NULL THEN 'mojElektroFile' ELSE 'mojElektro' END AS source \
         FROM merilna_mesta m LEFT JOIN moj_elektro_file_meters f ON f.meter_id=m.id \
         WHERE m.owner_user_id = ? OR (? AND m.owner_user_id IS NULL) \
         ORDER BY m.owner_user_id IS NULL, m.id",
    )
    .bind(viewer.user_id.as_deref())
    .bind(viewer.demo_enabled)
    .fetch_all(&pool)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Merilnih mest trenutno ni mogoče prebrati.",
            }),
        )
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|(id, name, source)| ListedMeter {
                meter: Meter { id, name },
                source,
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unavailable_pool_returns_a_safe_server_error() {
        let pool =
            MySqlPool::connect_lazy("mysql://test:test@127.0.0.1/test").expect("valid test URL");
        pool.close().await;

        match list_meters(
            State(pool),
            Extension(Viewer {
                user_id: None,
                demo_enabled: true,
            }),
        )
        .await
        {
            Err((status, Json(body))) => {
                assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
                assert_eq!(body.error, "Merilnih mest trenutno ni mogoče prebrati.");
            }
            Ok(_) => panic!("a closed pool must not return a successful meter list"),
        }
    }
}
