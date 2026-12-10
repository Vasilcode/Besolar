use super::BesolarAuthSchema;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use better_auth::integrations::axum::AxumIntegration;
use better_auth::plugins::{EmailPasswordPlugin, SessionManagementPlugin};
use better_auth::prelude::CreateVerification;
use better_auth::seaorm::{Database, SeaOrmStore};
use better_auth::{AuthConfig, BetterAuth};
use serde_json::{Value, json};
use sqlx::{ConnectOptions, MySqlPool, mysql::MySqlConnectOptions};
use std::sync::Arc;
use tower::ServiceExt;

async fn request(
    app: &Router,
    path: &str,
    body: Option<Value>,
    cookie: Option<&str>,
) -> (StatusCode, Value, String) {
    let mut request = Request::builder()
        .uri(format!("/api/auth/{path}"))
        .method(if body.is_some() { "POST" } else { "GET" })
        .header("host", "localhost:3001")
        .header("origin", "http://localhost:5180")
        .header("content-type", "application/json");
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    let response = app
        .clone()
        .oneshot(
            request
                .body(body.map_or_else(Body::empty, |value| Body::from(value.to_string())))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let cookie = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| {
            value
                .to_str()
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("; ");
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body, cookie)
}

#[tokio::test]
#[ignore = "requires an empty, isolated MySQL database ending in _auth_test"]
async fn better_auth_schema_supports_signup_login_sessions_and_verifications() {
    let url = std::env::var("BESOLAR_AUTH_TEST_URL").expect("isolated auth test database URL");
    let options: MySqlConnectOptions = url.parse().expect("valid test database URL");
    assert!(
        options
            .get_database()
            .is_some_and(|name| name.ends_with("_auth_test"))
    );
    let pool = MySqlPool::connect_with(options.disable_statement_logging())
        .await
        .unwrap();
    let tables: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE()",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tables, 0, "auth test database must be empty");
    crate::infrastructure::migrations::run(&pool).await.unwrap();
    crate::infrastructure::migrations::run(&pool).await.unwrap();

    let database = Database::connect(&url).await.unwrap();
    let config = AuthConfig::new("public-test-fixture-secret-at-least-32-characters")
        .base_url("http://localhost:3001")
        .trusted_origins(vec!["http://localhost:5180".to_owned()])
        .password_min_length(12);
    let auth = Arc::new(
        BetterAuth::<BesolarAuthSchema>::new(config.clone())
            .store(SeaOrmStore::<BesolarAuthSchema>::new(config, database))
            .plugin(EmailPasswordPlugin::new())
            .plugin(SessionManagementPlugin::new())
            .build()
            .await
            .unwrap(),
    );
    let app = Router::new()
        .nest("/api/auth", auth.clone().axum_router())
        .with_state(auth.clone());
    let email = "schema-fixture@example.invalid";
    let password = "Only-for-isolated-schema-test-7!";
    let (status, signup, cookie_a) = request(
        &app,
        "sign-up/email",
        Some(json!({"name":"Schema Fixture", "email":email, "password":password})),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "Better Auth signup must accept the SQL schema"
    );
    assert!(!cookie_a.is_empty());
    let user_id = signup["user"]["id"]
        .as_str()
        .expect("signup user id")
        .to_owned();
    assert!(signup["user"].get("password").is_none());
    let stored_hash: String = sqlx::query_scalar("SELECT password FROM accounts WHERE user_id=?")
        .bind(&user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(stored_hash, password);
    assert!(!stored_hash.contains(password));
    let (status, session, _) = request(&app, "get-session", None, Some(&cookie_a)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(session["user"]["id"], user_id);
    let (status, _, _) = request(
        &app,
        "sign-in/email",
        Some(json!({"email":email, "password":"Incorrect-password-7!"})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, cookie_b) = request(
        &app,
        "sign-in/email",
        Some(json!({"email":email, "password":password})),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!cookie_b.is_empty());
    let (status, session_b, _) = request(&app, "get-session", None, Some(&cookie_b)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(session_b["user"]["id"], user_id);
    let (status, _, _) = request(&app, "sign-out", Some(json!({})), Some(&cookie_b)).await;
    assert_eq!(status, StatusCode::OK);
    let (_, signed_out, _) = request(&app, "get-session", None, Some(&cookie_b)).await;
    assert!(
        signed_out.is_null(),
        "signed-out sessions must not identify a user"
    );
    sqlx::query("UPDATE sessions SET expires_at=UTC_TIMESTAMP(6)-INTERVAL 1 HOUR WHERE user_id=?")
        .bind(&user_id)
        .execute(&pool)
        .await
        .unwrap();
    let (_, expired, _) = request(&app, "get-session", None, Some(&cookie_a)).await;
    assert!(
        expired.is_null(),
        "expired sessions must not identify a user"
    );

    auth.store()
        .create_verification(CreateVerification {
            identifier: "schema-only".into(),
            value: "schema-verification-value".into(),
            expires_at: (chrono::Utc::now() + chrono::Duration::minutes(10)).into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM verifications WHERE identifier='schema-only'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    let duplicate = sqlx::query("INSERT INTO users(id,email,email_verified,created_at,updated_at) VALUES('duplicate',?,FALSE,UTC_TIMESTAMP(6),UTC_TIMESTAMP(6))")
        .bind(email.to_uppercase()).execute(&pool).await;
    assert!(duplicate.is_err(), "email uniqueness must ignore case");
    let orphan = sqlx::query("UPDATE accounts SET user_id='missing-user' WHERE user_id=?")
        .bind(&user_id)
        .execute(&pool)
        .await;
    assert!(orphan.is_err());
    sqlx::query("INSERT INTO sessions(id,user_id,token,expires_at,created_at,updated_at) VALUES('case-token',?,'CaseSensitiveSessionToken',UTC_TIMESTAMP(6)+INTERVAL 1 HOUR,UTC_TIMESTAMP(6),UTC_TIMESTAMP(6))")
        .bind(&user_id).execute(&pool).await.unwrap();
    assert!(
        auth.store()
            .get_session("casesensitivesessiontoken")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        auth.store()
            .get_session("CaseSensitiveSessionToken")
            .await
            .unwrap()
            .is_some()
    );
    sqlx::query("DELETE FROM users WHERE id=?")
        .bind(&user_id)
        .execute(&pool)
        .await
        .unwrap();
    for table in ["accounts", "sessions"] {
        let count: i64 =
            sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table} WHERE user_id=?"))
                .bind(&user_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
    }
    pool.close().await;
}
