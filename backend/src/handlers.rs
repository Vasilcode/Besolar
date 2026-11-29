use axum::{Json, extract::State, http::StatusCode};
use sqlx::MySqlPool;

use crate::models::{ErrorResponse, HealthResponse, Meter};

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

pub async fn list_meters(
    State(pool): State<MySqlPool>,
) -> Result<Json<Vec<Meter>>, (StatusCode, Json<ErrorResponse>)> {
    let rows: Vec<(u32, String)> = sqlx::query_as(
        "SELECT id, COALESCE(NULLIF(TRIM(naziv), ''), usage_point) AS name \
         FROM merilna_mesta ORDER BY id",
    )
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
            .map(|(id, name)| Meter { id, name })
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

        match list_meters(State(pool)).await {
            Err((status, Json(body))) => {
                assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
                assert_eq!(body.error, "Merilnih mest trenutno ni mogoče prebrati.");
            }
            Ok(_) => panic!("a closed pool must not return a successful meter list"),
        }
    }
}
