mod config;
mod db;
mod handlers;
mod integrity;
mod measurements;
mod models;

use axum::{Router, middleware, routing::get};

use crate::config::Config;
use crate::handlers::{health, list_meters};
use crate::measurements::list_measurements;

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

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/meters", get(list_meters))
        .route("/api/meters/{id}/measurements", get(list_measurements))
        .with_state(pool)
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
