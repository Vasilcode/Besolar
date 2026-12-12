use std::sync::atomic::{AtomicU32, Ordering};

use axum::{
    body::{Body, to_bytes},
    extract::{Path, RawQuery},
    http::{Request, header},
};
use chrono::NaiveDate;
use serde_json::{Value, json};
use sqlx::{ConnectOptions, mysql::MySqlConnectOptions};
use tower::ServiceExt;

use super::*;
use crate::{
    application,
    authentication::{
        auth,
        integrity::{SigningKey, sign_test_request},
    },
    infrastructure::{
        config::{Config, GoogleCredentials},
        migrations,
    },
    measurement_api::measurements::{EXPORT_ENERGY, IMPORT_ENERGY, IMPORT_POWER},
};

const EIMM: &str = "4-123456";
const GSRN: &str = "123456789012345678";
const TOKEN: &str = "provider-test-token";
const ORIGIN: &str = "http://localhost:5180";
const KEY: &str = "4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e";

async fn call(
    app: &Router,
    key: &SigningKey,
    path: &str,
    body: Option<Value>,
    cookie: Option<&str>,
) -> (StatusCode, Value, Option<String>) {
    let payload = body
        .as_ref()
        .map(serde_json::to_vec)
        .transpose()
        .unwrap()
        .unwrap_or_default();
    let mut request = Request::builder().uri(path).header(header::ORIGIN, ORIGIN);
    if body.is_some() {
        request = request
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json");
    }
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let mut request = request.body(payload).unwrap();
    sign_test_request(key, &mut request);
    let response = app.clone().oneshot(request.map(Body::from)).await.unwrap();
    let cookie = response.headers().get(header::SET_COOKIE).map(|value| {
        value
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned()
    });
    let status = response.status();
    let payload = to_bytes(response.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    let parsed = serde_json::from_slice(&payload)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&payload).into_owned()));
    (status, parsed, cookie)
}

async fn signup(app: &Router, key: &SigningKey, name: &str) -> String {
    let (status, body, cookie) = call(app, key, "/api/auth/sign-up/email", Some(json!({
        "name": name, "email": format!("{name}@example.test"), "password":"testing-long-password",
    })), None).await;
    assert!(status.is_success(), "signup {status}: {body}");
    cookie.expect("session cookie")
}

async fn wait_for(app: &Router, key: &SigningKey, cookie: &str, expected: &str) -> Value {
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let (status, body, _) =
                call(app, key, "/api/moj-elektro/connections", None, Some(cookie)).await;
            assert_eq!(status, StatusCode::OK, "{body}");
            let entry = &body["connections"][0];
            if entry["status"] == expected {
                return entry.clone();
            }
            assert_eq!(entry["status"], "v_teku", "{entry}");
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    })
    .await
    .expect("import finished")
}

#[tokio::test]
#[ignore = "requires an empty, isolated MySQL database ending in _moj_elektro_test"]
async fn owner_can_import_refresh_and_export_while_other_accounts_are_denied() {
    let url = std::env::var("BESOLAR_MOJ_ELEKTRO_TEST_URL").unwrap();
    let options: MySqlConnectOptions = url.parse().unwrap();
    assert!(
        options
            .get_database()
            .unwrap()
            .ends_with("_moj_elektro_test")
    );
    let pool = MySqlPool::connect_with(options.clone().disable_statement_logging())
        .await
        .unwrap();
    let tables: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE()",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tables, 0, "test database must be empty");
    migrations::run(&pool).await.unwrap();

    let mutation = Arc::new(AtomicU32::new(0));
    let provider_app = Router::new()
        .route("/merilno-mesto/{eimm}", get(|Path(eimm): Path<String>, headers: reqwest::header::HeaderMap| async move {
            if headers.get("x-api-token").is_none_or(|value| value != TOKEN) || eimm != EIMM {
                return (StatusCode::FORBIDDEN, Json(json!({})));
            }
            (StatusCode::OK, Json(json!({
                "identifikator": { "enotniIdentifikatorMerilnegaMesta": EIMM, "gsrn": GSRN }
            })))
        }))
        .route("/meter-readings", get({
            let mutation = mutation.clone();
            move |RawQuery(query): RawQuery, headers: reqwest::header::HeaderMap| {
                let mutation = mutation.clone();
                async move {
                    assert_eq!(headers["x-api-token"], TOKEN);
                    let query = query.unwrap();
                    assert!(query.contains("usagePoint=4-123456"));
                    assert_eq!(query.matches("option=ReadingType%3D").count(), 3);
                    let from = query.split('&').find_map(|part| part.strip_prefix("startTime=")).unwrap();
                    let to = query.split('&').find_map(|part| part.strip_prefix("endTime=")).unwrap();
                    let from = parse_date(from).unwrap();
                    assert!(parse_date(to).unwrap() > from);
                    let offset = Ljubljana.from_local_datetime(&from.and_hms_opt(3, 0, 0).unwrap()).single().unwrap();
                    let value = match mutation.load(Ordering::SeqCst) {
                        1 => "0.22345678901234567891",
                        _ => "0.12345678901234567891",
                    };
                    let at = offset.to_rfc3339();
                    Json(json!({"usagePoint":GSRN, "intervalBlocks":[
                        {"readingType":IMPORT_ENERGY,"intervalReadings":[
                            {"timestamp":at,"value":value,"readingQualities":[{"readingQualityType":"3.8.0"}]}
                        ]},
                        {"readingType":EXPORT_ENERGY,"intervalReadings":[{"timestamp":at,"value":"0"}]},
                        {"readingType":IMPORT_POWER,"intervalReadings":[{"timestamp":at,"value":"0.5"}]}
                    ]}))
                }
            }
        }));
    use chrono::TimeZone;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let provider_url =
        reqwest::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let upstream = tokio::spawn(async move { axum::serve(listener, provider_app).await.unwrap() });

    let signing_key = SigningKey::from_hex(KEY).unwrap();
    let config = Config {
        google: Some(GoogleCredentials {
            client_id: "fixture.apps.googleusercontent.com".into(),
            client_secret: "test-google-fixture-secret".into(),
        }),
        auth_secret: "mock-auth-secret-independent-of-hmac".into(),
        auth_base_url: ORIGIN.into(),
        auth_trusted_origins: vec![ORIGIN.into()],
        auth_session_ttl_secs: 604800,
        auth_max_concurrent: 2,
        api_hmac_key: signing_key.clone(),
        database_options: options,
        db_max_connections: 5,
        db_acquire_timeout_secs: 5,
        backend_host: "127.0.0.1".parse().unwrap(),
        backend_port: 3000,
        demo_meters_enabled: true,
        redis: std::env::var("BESOLAR_MOJ_ELEKTRO_TEST_REDIS_URL")
            .ok()
            .map(|url| redis::Client::open(url).unwrap()),
    };
    let auth = auth::build(&config, pool.clone()).await.unwrap();
    let service = MojElektro {
        pool: pool.clone(),
        provider: Provider::new(provider_url).unwrap(),
        key: Some(TokenKey::from_hex(&"12".repeat(32)).unwrap()),
        slots: Arc::new(Semaphore::new(3)),
    };
    let app = application(&config, pool.clone(), auth, service.clone()).unwrap();
    verify_google_handshake(&app, &signing_key).await;
    let owner = signup(&app, &signing_key, "owner").await;
    let other = signup(&app, &signing_key, "other").await;

    let connect = |token| json!({"eimm":EIMM,"token":token,"autoRefresh":true});
    for (cookie, token, expected) in [
        (None, TOKEN, StatusCode::UNAUTHORIZED),
        (Some(owner.as_str()), "wrong-key", StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(
            call(
                &app,
                &signing_key,
                "/api/moj-elektro/connect",
                Some(connect(token)),
                cookie
            )
            .await
            .0,
            expected
        );
    }
    let (status, response, _) = call(
        &app,
        &signing_key,
        "/api/moj-elektro/connect",
        Some(connect(TOKEN)),
        Some(&owner),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{response}");
    let meter = response["meterId"].as_u64().unwrap();
    let done = wait_for(&app, &signing_key, &owner, "uspesen").await;
    assert_eq!(done["readings"], 3);
    assert_eq!(done["autoRefresh"], true);
    assert_eq!(done["latestDate"], done["from"]);
    assert!(!done.to_string().contains(TOKEN));
    let encrypted: Vec<u8> =
        sqlx::query_scalar("SELECT encrypted_token FROM moj_elektro_connections WHERE meter_id=?")
            .bind(meter)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        !encrypted
            .windows(TOKEN.len())
            .any(|window| window == TOKEN.as_bytes())
    );

    let (status, body, _) = call(&app, &signing_key, "/api/meters", None, Some(&owner)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body[0]["id"], meter);
    assert_eq!(body[0]["source"], "mojElektro");
    let date = done["from"].as_str().unwrap();
    let daily_path = format!("/api/meters/{meter}/measurements?date={date}");
    let report_path = format!("/api/meters/{meter}/report?from={date}&to={date}");
    let season_path = format!("/api/meters/{meter}/seasons?from={date}&to={date}");
    let (status, before, _) = call(&app, &signing_key, &season_path, None, Some(&owner)).await;
    assert_eq!(status, StatusCode::OK, "{before}");
    assert!(before.to_string().contains("0.12345678901234567891"));
    if let Some(client) = &config.redis {
        let revision: Vec<u8> =
            sqlx::query_scalar("SELECT measurements_revision FROM merilna_mesta WHERE id=?")
                .bind(meter)
                .fetch_one(&pool)
                .await
                .unwrap();
        let key = format!(
            "elektrarna:analytics:v1:{meter}:{}:seasons:{date}:{date}",
            hex::encode(revision)
        );
        let mut redis = client.get_multiplexed_async_connection().await.unwrap();
        let body: Vec<u8> = redis::cmd("GET")
            .arg(key)
            .query_async(&mut redis)
            .await
            .unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), before);
    }
    for cookie in [Some(other.as_str()), None] {
        assert_eq!(
            call(&app, &signing_key, "/api/meters", None, cookie)
                .await
                .1,
            json!([])
        );
        assert_eq!(
            call(&app, &signing_key, &daily_path, None, cookie).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            call(&app, &signing_key, &season_path, None, cookie).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            call(
                &app,
                &signing_key,
                &format!("/api/meters/{meter}/report-prepare"),
                Some(json!({})),
                cookie
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            call(
                &app,
                &signing_key,
                &format!("/api/meters/{meter}/report-export"),
                Some(json!({})),
                cookie
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            call(
                &app,
                &signing_key,
                &format!("/api/meters/{meter}/interval-export?from={date}&to={date}"),
                None,
                cookie
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(
        call(
            &app,
            &signing_key,
            "/api/moj-elektro/connections",
            None,
            Some(&other)
        )
        .await
        .1["connections"],
        json!([])
    );
    let (status, body, _) = call(&app, &signing_key, &daily_path, None, Some(&owner)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.to_string().contains("0.12345678901234567891"));

    mutation.store(1, Ordering::SeqCst);
    let request = json!({"meterId":meter,"from":date,"to":date});
    assert_eq!(
        call(
            &app,
            &signing_key,
            "/api/moj-elektro/import",
            Some(request.clone()),
            Some(&other)
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &app,
            &signing_key,
            "/api/moj-elektro/import",
            Some(request.clone()),
            Some(&owner)
        )
        .await
        .0,
        StatusCode::ACCEPTED
    );
    wait_for(&app, &signing_key, &owner, "uspesen").await;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM meritve WHERE merilno_mesto_id=?")
        .bind(meter)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 3);
    let (status, after, _) = call(&app, &signing_key, &season_path, None, Some(&owner)).await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert!(after.to_string().contains("0.22345678901234567891"));
    assert!(
        call(&app, &signing_key, &report_path, None, Some(&owner))
            .await
            .1
            .to_string()
            .contains("0.22345678901234567891")
    );

    sqlx::query(
        "UPDATE moj_elektro_connections SET next_refresh_at=UTC_TIMESTAMP() WHERE meter_id=?",
    )
    .bind(meter)
    .execute(&pool)
    .await
    .unwrap();
    service.start_scheduler();
    tokio::time::timeout(Duration::from_secs(8), async {
        while sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM uvozi WHERE merilno_mesto_id=? AND status='uspesen'",
        )
        .bind(meter)
        .fetch_one(&pool)
        .await
        .unwrap()
            < 3
        {
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(
        call(
            &app,
            &signing_key,
            "/api/moj-elektro/disconnect",
            Some(json!({"meterId":meter})),
            Some(&owner)
        )
        .await
        .0,
        StatusCode::OK
    );
    let cleared: (Option<Vec<u8>>, Option<chrono::NaiveDateTime>) = sqlx::query_as(
        "SELECT encrypted_token,next_refresh_at FROM moj_elektro_connections WHERE meter_id=?",
    )
    .bind(meter)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(cleared, (None, None));
    assert_eq!(
        call(
            &app,
            &signing_key,
            "/api/moj-elektro/import",
            Some(request),
            Some(&owner)
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&app, &signing_key, &daily_path, None, Some(&owner))
            .await
            .0,
        StatusCode::OK
    );
    verify_file_import(&app, &signing_key, &pool, &owner, &other, meter).await;
    verify_bills(&app, &signing_key, &owner, &other).await;
    upstream.abort();
}

async fn verify_bills(app: &Router, key: &SigningKey, owner: &str, other: &str) {
    let bills = "/api/bills";
    let first = json!({"from":"2024-02-01","to":"2024-02-29","amountEur":"-0,25","energyKwh":"0"});
    let second = json!({"from":"2024-03-01","to":"2024-03-31","amountEur":"7.10","energyKwh":null});
    assert_eq!(
        call(app, key, bills, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(app, key, bills, Some(first.clone()), None).await.0,
        StatusCode::UNAUTHORIZED
    );
    for (field, invalid) in [
        ("amountEur", "0,001"),
        ("to", "2024-02-30"),
        ("energyKwh", "-1"),
    ] {
        let mut data = first.clone();
        data[field] = json!(invalid);
        assert_eq!(
            call(app, key, bills, Some(data), Some(owner)).await.0,
            StatusCode::BAD_REQUEST
        );
    }

    let (status, record, _) = call(app, key, bills, Some(first.clone()), Some(owner)).await;
    assert_eq!(status, StatusCode::OK, "{record}");
    let first_id = record["id"].as_u64().unwrap();
    let update = format!("{bills}/{first_id}/update");
    let delete = format!("{bills}/{first_id}/delete");
    assert_eq!(
        call(app, key, &update, Some(first.clone()), Some(owner))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(app, key, &update, Some(second.clone()), Some(other))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(app, key, &delete, Some(json!({})), Some(other))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(app, key, bills, None, Some(other)).await.1["bills"],
        json!([])
    );

    let mut repeated = first.clone();
    repeated["amountEur"] = json!("-0.25");
    assert_eq!(
        call(app, key, bills, Some(repeated.clone()), Some(owner))
            .await
            .0,
        StatusCode::CONFLICT
    );
    repeated["allowDuplicate"] = json!(true);
    let (status, duplicate, _) = call(app, key, bills, Some(repeated), Some(owner)).await;
    assert_eq!(status, StatusCode::OK);
    let duplicate_id = duplicate["id"].as_u64().unwrap();
    assert_ne!(first_id, duplicate_id);
    assert_eq!(
        call(app, key, bills, None, Some(owner)).await.1["recentDifferenceEur"],
        Value::Null
    );
    assert_eq!(
        call(
            app,
            key,
            &format!("{bills}/{duplicate_id}/delete"),
            Some(json!({})),
            Some(owner)
        )
        .await
        .0,
        StatusCode::OK
    );

    let (status, _, _) = call(app, key, bills, Some(second), Some(owner)).await;
    assert_eq!(status, StatusCode::OK);
    let (status, list, _) = call(app, key, bills, None, Some(owner)).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["recentDifferenceEur"], "7.35");
    assert_eq!(list["bills"][0]["energyKwh"], Value::Null);
    assert_eq!(list["bills"][1]["energyKwh"], "0");
    assert_eq!(list["bills"][1]["days"], 29);
    let changed =
        json!({"from":"2024-02-01","to":"2024-02-29","amountEur":"7,11","energyKwh":"250,125"});
    assert_eq!(
        call(app, key, &update, Some(changed), Some(owner)).await.0,
        StatusCode::OK
    );
    let list = call(app, key, bills, None, Some(owner)).await.1;
    assert_eq!(list["bills"][1]["amountEur"], "7.11");
    assert_eq!(list["bills"][1]["energyKwh"], "250.125");
    assert_eq!(list["recentDifferenceEur"], "-0.01");
    assert_eq!(
        call(app, key, &delete, Some(json!({})), Some(owner))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(app, key, bills, None, Some(owner)).await.1["bills"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

async fn verify_google_handshake(app: &Router, key: &SigningKey) {
    let (_, providers, _) = call(app, key, "/api/auth/providers", None, None).await;
    assert_eq!(providers["google"], true);
    let (status, data, cookie) = call(
        app,
        key,
        "/api/auth/sign-in/social",
        Some(json!({
            "provider":"github", "callbackURL":"https://unexpected.invalid",
            "scopes":["https://www.googleapis.com/auth/drive"]
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{data}");
    let target = reqwest::Url::parse(data["url"].as_str().unwrap()).unwrap();
    assert_eq!(
        target.origin().ascii_serialization(),
        "https://accounts.google.com"
    );
    let params: std::collections::BTreeMap<_, _> = target.query_pairs().into_owned().collect();
    assert_eq!(
        params["redirect_uri"],
        format!("{ORIGIN}/api/auth/callback/google")
    );
    assert_eq!(params["code_challenge_method"], "S256");
    let mut scopes = params["scope"].split_whitespace().collect::<Vec<_>>();
    scopes.sort_unstable();
    assert_eq!(scopes, ["email", "openid", "profile"]);
    assert!(!params["state"].is_empty());
    let cookie = cookie.expect("Google state cookie");
    let callback = format!(
        "/api/auth/callback/google?error=access_denied&state={}",
        params["state"]
    );
    let (_, without_cookie, _) = call(app, key, &callback, None, None).await;
    assert_eq!(without_cookie["google"], "failed");
    let (status, cancelled, _) = call(app, key, &callback, None, Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cancelled["google"], "cancelled");
    let (_, replay, _) = call(app, key, &callback, None, Some(&cookie)).await;
    assert_eq!(replay["google"], "failed");
}

async fn verify_file_import(
    app: &Router,
    key: &SigningKey,
    pool: &MySqlPool,
    owner: &str,
    other: &str,
    api_meter: u64,
) {
    let csv = format!(
        "Merilno mesto;GSRN MM;Časovna značka;Energija A+;Energija A-\n\
         {EIMM};{GSRN};2024-04-16T00:15;0,04300000000000000001;0\n"
    );
    let upload = async |action: &str, csv: &str, user: Option<&str>, confirmation: Option<&str>| {
        let mut request = Request::builder()
            .method("POST")
            .uri(format!("/api/moj-elektro/{action}"))
            .header(header::CONTENT_TYPE, "text/csv")
            .header(header::ORIGIN, ORIGIN);
        if let Some(user) = user {
            request = request.header(header::COOKIE, user);
        }
        if let Some(confirmation) = confirmation {
            request = request.header("x-elektrarna-file-preview", confirmation);
        }
        let mut request = request.body(csv.as_bytes().to_vec()).unwrap();
        sign_test_request(key, &mut request);
        let response = app.clone().oneshot(request.map(Body::from)).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 65_536).await.unwrap();
        (status, serde_json::from_slice::<Value>(&body).unwrap())
    };
    assert_eq!(
        upload("file-preview", &csv, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, preview) = upload("file-preview", &csv, Some(owner), None).await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["readings"], 2);
    assert_eq!(preview["series"][0]["missingIntervals"], 95);
    let meter_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM moj_elektro_file_meters")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(meter_count, 0);
    let proof = preview["confirmation"].as_str().unwrap();
    assert_eq!(
        upload("file-import", &csv, Some(owner), None).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        upload("file-import", &csv, Some(other), Some(proof))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        upload(
            "file-import",
            &(csv.clone() + "\n"),
            Some(owner),
            Some(proof)
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (status, result) = upload("file-import", &csv, Some(owner), Some(proof)).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    let meter = result["meterId"].as_u64().unwrap();
    assert_ne!(meter, api_meter);
    assert_eq!(
        upload("file-import", &csv, Some(owner), Some(proof))
            .await
            .1["meterId"],
        meter
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM meritve WHERE merilno_mesto_id=?")
        .bind(meter)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
    let owner_meters = call(app, key, "/api/meters", None, Some(owner)).await.1;
    assert!(
        owner_meters
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["id"] == meter && entry["source"] == "mojElektroFile")
    );
    let path = format!("/api/meters/{meter}/measurements?date=2024-04-16");
    let (status, body, _) = call(app, key, &path, None, Some(owner)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.to_string().contains("0.04300000000000000001"));
    assert_eq!(
        call(app, key, &path, None, Some(other)).await.0,
        StatusCode::NOT_FOUND
    );
    let period =
        format!("/api/meters/{meter}/analytics?from=2024-04-16&to=2024-04-16&resolution=day");
    let (status, before, _) = call(app, key, &period, None, Some(owner)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(before.to_string().contains("0.04300000000000000001"));

    let corrected = csv.replace("0,04300000000000000001", "0,05300000000000000001");
    let (status, preview) = upload("file-preview", &corrected, Some(owner), None).await;
    assert_eq!(status, StatusCode::OK);
    let proof = preview["confirmation"].as_str().unwrap();
    assert_eq!(
        upload("file-import", &corrected, Some(owner), Some(proof))
            .await
            .0,
        StatusCode::OK
    );
    let (status, after, _) = call(app, key, &period, None, Some(owner)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(after.to_string().contains("0.05300000000000000001"));
}

#[test]
fn rejects_future_and_reversed_local_date_ranges() {
    let max = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    assert!(range("2026-12-10", "2026-12-10", max).is_err());
    assert!(range("2026-12-08", "2026-12-07", max).is_err());
    assert!(range("2025-01-01", "2026-12-08", max).is_ok());
}
