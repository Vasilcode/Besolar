mod authentication;
mod infrastructure;
mod measurement_api;
#[path = "reporting/http/mod.rs"]
mod report_http;

use axum::{
    Extension, Router, middleware,
    routing::{get, post},
};

use authentication::{auth, integrity};
use infrastructure::{config::Config, db, migrations};
use measurement_api::{
    analytics,
    handlers::{health, list_meters},
    measurements::list_measurements,
};
use report_http::{report_api, report_bundle_api};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let env_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env");
    if env_path.exists() {
        dotenvy::from_path(env_path).map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Neveljavna datoteka backend/.env.",
            )
        })?;
    }

    let config = Config::from_env()
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))?;

    let pool = db::connect(&config).await.map_err(|_| {
        std::io::Error::other("Povezava z MySQL ni uspela. Preveri Docker in DATABASE_URL.")
    })?;

    migrations::run(&pool)
        .await
        .map_err(std::io::Error::other)?;
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        println!("Migracije baze so uspešno izvedene.");
        return Ok(());
    }

    let auth_router = auth::router(&config, pool.clone())
        .await
        .map_err(std::io::Error::other)?;
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/meters", get(list_meters))
        .route("/api/meters/{id}/measurements", get(list_measurements))
        .route(
            "/api/meters/{id}/availability",
            get(analytics::availability),
        )
        .route("/api/meters/{id}/analytics", get(analytics::analytics))
        .route("/api/meters/{id}/quality", get(analytics::quality))
        .route("/api/meters/{id}/patterns", get(analytics::patterns))
        .route("/api/meters/{id}/insights", get(analytics::insights))
        .route("/api/meters/{id}/report", get(report_api::report))
        .route(
            "/api/meters/{id}/report-prepare",
            post(report_bundle_api::prepare),
        )
        .route(
            "/api/meters/{id}/report-export",
            post(report_api::export_report),
        )
        .route(
            "/api/meters/{id}/interval-export",
            get(report_api::intervals),
        )
        .route("/api/meters/{id}/night", get(analytics::night))
        .route("/api/meters/{id}/profile", get(analytics::profile))
        .route("/api/meters/{id}/finance", post(analytics::finance))
        .route(
            "/api/meters/{id}/finance-report",
            post(analytics::finance_report),
        )
        .route("/api/meters/{id}/seasons", get(analytics::seasons))
        .route("/api/meters/{id}/duration", get(analytics::duration_curve))
        .route("/api/meters/{id}/comparison", get(analytics::comparison))
        .layer(Extension(config.api_hmac_key.clone()))
        .with_state(pool)
        .nest("/api/auth", auth_router)
        .layer(middleware::from_fn_with_state(
            config.api_hmac_key.clone(),
            integrity::sign_response,
        ));

    let host = config.backend_host;
    let port = config.backend_port;
    let listener = tokio::net::TcpListener::bind((host, port)).await?;

    println!("Backend: http://{host}:{port}");

    axum::serve(listener, app).await
}
