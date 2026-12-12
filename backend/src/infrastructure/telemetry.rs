use std::time::Instant;

use axum::{extract::Request, middleware::Next, response::Response};

const SLOW_REQUEST_MS: f64 = 1_000.0;

pub async fn track(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let started = Instant::now();
    let response = next.run(request).await;
    let status = response.status();
    let elapsed = started.elapsed();
    let elapsed_ms = elapsed.as_secs_f64() * 1_000.0;
    if elapsed_ms >= SLOW_REQUEST_MS {
        tracing::warn!(
            target: "backend::request",
            %method,
            path = %path,
            status = status.as_u16(),
            elapsed_ms,
            "slow request"
        );
    } else {
        tracing::info!(
            target: "backend::request",
            %method,
            path = %path,
            status = status.as_u16(),
            elapsed_ms,
            "request"
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, routing::get};
    use tower::ServiceExt;

    #[tokio::test]
    async fn tracks_without_changing_the_response() {
        let app = Router::new()
            .route("/health", get(|| async { "ok" }))
            .layer(axum::middleware::from_fn(track));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let body = axum::body::to_bytes(response.into_body(), 16)
            .await
            .unwrap();
        assert_eq!(&body[..], b"ok");
    }
}
