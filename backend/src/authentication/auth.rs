use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use better_auth::{
    AuthConfig, BetterAuth,
    integrations::axum::AxumIntegration,
    middleware::{CsrfConfig, RateLimitConfig},
    plugins::{EmailPasswordPlugin, OAuthPlugin, SessionManagementPlugin, oauth::OAuthProvider},
    prelude::{AuthRequest, HttpMethod},
    seaorm::{DatabaseConnection, SeaOrmStore},
};
use sqlx::MySqlPool;
use tokio::sync::Semaphore;

use super::auth_schema::BesolarAuthSchema;
use super::google::GoogleFlow;
use crate::{infrastructure::config::Config, measurement_api::models::ErrorResponse};

pub type SessionAuth = Arc<BetterAuth<BesolarAuthSchema>>;

pub async fn build(config: &Config, pool: MySqlPool) -> Result<SessionAuth, String> {
    let mut settings = AuthConfig::new(config.auth_secret.clone())
        .base_url(config.auth_base_url.as_str())
        .trusted_origins(config.auth_trusted_origins.clone())
        .session_expires_in(chrono::Duration::seconds(config.auth_session_ttl_secs))
        .session_update_age(chrono::Duration::hours(24))
        .password_min_length(12)
        .password_max_length(128);
    settings.account.account_linking.disable_implicit_linking = true;
    settings.account.encrypt_oauth_tokens = Some(true);
    settings.api_error.error_url = Some(format!("{}/prijava", config.auth_base_url));
    let builder = BetterAuth::<BesolarAuthSchema>::new(settings.clone())
        .store(SeaOrmStore::<BesolarAuthSchema>::new(
            settings,
            DatabaseConnection::from(pool),
        ))
        .csrf(CsrfConfig::new().enabled(true))
        .rate_limit(
            RateLimitConfig::new()
                .enabled(true)
                .default_limit(Duration::from_secs(60), 100.0)
                .endpoint("/sign-in/email", Duration::from_secs(60), 10.0)
                .endpoint("/sign-up/email", Duration::from_secs(60), 5.0)
                .endpoint("/sign-in/social", Duration::from_secs(60), 10.0),
        )
        .plugin(EmailPasswordPlugin::new())
        .plugin(SessionManagementPlugin::new());
    let builder = match &config.google {
        Some(google) => {
            let mut provider = OAuthProvider::google(&google.client_id, &google.client_secret);
            provider.disable_id_token_sign_in = true;
            provider.require_email_verification = Some(true);
            builder.plugin(OAuthPlugin::new().add_provider("google", provider))
        }
        None => builder,
    };
    let auth = Arc::new(builder.build().await.map_err(|_| {
        String::from("Better Auth ni mogoče pripraviti. Preveri nastavitve in prijavno shemo.")
    })?);
    Ok(auth)
}

pub fn router(config: &Config, auth: SessionAuth) -> Router {
    let google = GoogleFlow::new(config);
    auth.clone()
        .axum_router()
        .with_state(auth)
        .route(
            "/providers",
            axum::routing::get({
                let google = google.clone();
                async move |headers: axum::http::HeaderMap| google.status(&headers)
            }),
        )
        .layer(middleware::from_fn_with_state(google, allowed_route))
        .layer(middleware::from_fn_with_state(
            Arc::new(Semaphore::new(config.auth_max_concurrent)),
            limit_password_work,
        ))
}

pub async fn session_user(
    auth: &SessionAuth,
    cookies: &str,
) -> better_auth::AuthResult<Option<String>> {
    let mut request = AuthRequest::new(HttpMethod::Get, "/get-session");
    request.headers.insert("cookie".into(), cookies.into());
    let manager = auth.session_manager();
    let Some(token) = manager.extract_session_token(&request) else {
        return Ok(None);
    };
    manager
        .get_session(&token)
        .await?
        .map(|session| session.user_id.typed().cloned())
        .transpose()
}

async fn allowed_route(State(google): State<GoogleFlow>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    match (request.method(), path) {
        (&Method::POST, "/sign-in/social") => return google.start(request, next).await,
        (&Method::GET, "/callback/google") if google.enabled() => {
            return google.callback(next.run(request).await);
        }
        _ => {}
    }
    let allowed = match *request.method() {
        Method::GET => matches!(path, "/get-session" | "/providers"),
        Method::POST => matches!(path, "/sign-up/email" | "/sign-in/email" | "/sign-out"),
        _ => false,
    };
    if !allowed {
        return (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Neznana prijavna pot.",
            }),
        )
            .into_response();
    }
    next.run(request).await
}

async fn limit_password_work(
    State(permits): State<Arc<Semaphore>>,
    request: Request,
    next: Next,
) -> Response {
    if request.method() == Method::POST
        && matches!(request.uri().path(), "/sign-in/email" | "/sign-up/email")
    {
        let Ok(_permit) = permits.try_acquire_owned() else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                [("retry-after", "1")],
                Json(ErrorResponse {
                    error: "Prijava je trenutno zasedena. Poskusi znova.",
                }),
            )
                .into_response();
        };
        return next.run(request).await;
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        routing::{get, post},
    };
    use tokio::sync::Notify;
    use tower::ServiceExt;

    #[tokio::test]
    async fn password_work_is_bounded_without_blocking_session_reads() {
        let entered = Arc::new(Notify::new());
        let finish = Arc::new(Notify::new());
        let app = Router::new()
            .route(
                "/sign-in/email",
                post({
                    let entered = entered.clone();
                    let finish = finish.clone();
                    move || {
                        let entered = entered.clone();
                        let finish = finish.clone();
                        async move {
                            entered.notify_one();
                            finish.notified().await;
                            "ok"
                        }
                    }
                }),
            )
            .route("/get-session", get(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(
                Arc::new(Semaphore::new(1)),
                limit_password_work,
            ));
        let first = tokio::spawn(
            app.clone().oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/sign-in/email")
                    .body(Body::empty())
                    .unwrap(),
            ),
        );
        entered.notified().await;
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/sign-in/email")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let session = app
            .oneshot(
                Request::builder()
                    .uri("/get-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(session.status(), StatusCode::OK);
        finish.notify_one();
        assert_eq!(first.await.unwrap().unwrap().status(), StatusCode::OK);
    }
}
