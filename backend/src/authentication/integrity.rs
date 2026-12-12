use crate::measurement_api::models::ErrorResponse;
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, OnceLock},
};

const REPLAY_WINDOW_SECONDS: i64 = 60;
const REPLAY_CAPACITY: usize = 65_536;

#[derive(Clone)]
pub struct SigningKey([u8; 32]);

impl SigningKey {
    pub fn from_hex(value: &str) -> Result<Self, String> {
        let mut key = [0; 32];
        hex::decode_to_slice(value, &mut key).map_err(|_| {
            String::from("API_HMAC_KEY mora vsebovati natanko 64 šestnajstiških znakov.")
        })?;
        Ok(Self(key))
    }

    pub(crate) fn sign_report(&self, body: &[u8]) -> String {
        self.sign("elektrarna-report-v1\n", body)
    }
    pub(crate) fn verify_report(&self, body: &[u8], signature: &str) -> bool {
        let Ok(bytes) = hex::decode(signature) else {
            return false;
        };
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).expect("32-byte HMAC key");
        mac.update(b"elektrarna-report-v1\n");
        mac.update(body);
        mac.verify_slice(&bytes).is_ok()
    }

    pub(crate) fn sign_file_preview(&self, user: &str, body: &[u8], expires: i64) -> String {
        let frame = file_preview_frame(user, body, expires);
        format!("{expires}.{}", self.sign(&frame, b""))
    }

    pub(crate) fn verify_file_preview(
        &self,
        user: &str,
        body: &[u8],
        token: &str,
        now: i64,
    ) -> bool {
        let Some((expires, signature)) = token.split_once('.') else {
            return false;
        };
        let Ok(expires) = expires.parse::<i64>() else {
            return false;
        };
        (now..=now.saturating_add(600)).contains(&expires)
            && signature.len() == 64
            && self.verify(&file_preview_frame(user, body, expires), signature)
    }
    fn sign(&self, prefix: &str, body: &[u8]) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).expect("32-byte HMAC key");
        mac.update(prefix.as_bytes());
        mac.update(body);
        hex::encode(mac.finalize().into_bytes())
    }

    fn verify(&self, prefix: &str, signature: &str) -> bool {
        let Ok(bytes) = hex::decode(signature) else {
            return false;
        };
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).expect("32-byte HMAC key");
        mac.update(prefix.as_bytes());
        mac.verify_slice(&bytes).is_ok()
    }
}

fn file_preview_frame(user: &str, body: &[u8], expires: i64) -> String {
    let digest = framed_digest([Some(user.as_bytes()), Some(body)]);
    format!("elektrarna-file-preview-v1\n{expires}\n{digest}\n")
}

fn framed_digest<'a>(parts: impl IntoIterator<Item = Option<&'a [u8]>>) -> String {
    let mut digest = Sha256::new();
    for part in parts {
        digest.update(
            part.map_or(u64::MAX, |value| value.len() as u64)
                .to_be_bytes(),
        );
        if let Some(value) = part {
            digest.update(value);
        }
    }
    hex::encode(digest.finalize())
}

#[derive(Default)]
struct ReplayCache {
    seen: HashMap<String, i64>,
    order: VecDeque<(i64, String)>,
}

impl ReplayCache {
    /// Records the one-time nonce and returns false when it was already used.
    fn accept(&mut self, nonce: &str, now: i64) -> bool {
        while let Some((expires, _)) = self.order.front() {
            if *expires > now {
                break;
            }
            let (expires, key) = self.order.pop_front().expect("checked front");
            if self.seen.get(&key) == Some(&expires) {
                self.seen.remove(&key);
            }
        }
        if self.seen.contains_key(nonce) {
            return false;
        }
        if self.seen.len() >= REPLAY_CAPACITY
            && let Some((expires, key)) = self.order.pop_front()
            && self.seen.get(&key) == Some(&expires)
        {
            self.seen.remove(&key);
        }
        let expires = now + REPLAY_WINDOW_SECONDS;
        self.seen.insert(nonce.to_owned(), expires);
        self.order.push_back((expires, nonce.to_owned()));
        true
    }
}

fn replay_nonce(nonce: &str, now: i64) -> bool {
    static CACHE: OnceLock<Mutex<ReplayCache>> = OnceLock::new();
    CACHE
        .get_or_init(|| Mutex::new(ReplayCache::default()))
        .lock()
        .is_ok_and(|mut cache| cache.accept(nonce, now))
}

fn rejected(status: StatusCode, error: &'static str) -> Response {
    (status, Json(ErrorResponse { error })).into_response()
}

#[cfg(test)]
fn test_nonce() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!(
        "{:032x}",
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}

#[cfg(test)]
pub(crate) fn sign_test_request(key: &SigningKey, request: &mut axum::http::Request<Vec<u8>>) {
    let nonce = test_nonce();
    let timestamp = chrono::Utc::now().timestamp().to_string();
    let digest = framed_digest(
        std::iter::once(Some(request.body().as_slice())).chain(
            ["cookie", "origin", "user-agent", "x-forwarded-for"]
                .map(|name| request.headers().get(name).map(HeaderValue::as_bytes)),
        ),
    );
    let prefix = format!(
        "besolar-request-v2\n{}\n{}\n{nonce}\n{timestamp}\n{digest}\n",
        request.method(),
        request.uri()
    );
    let headers = request.headers_mut();
    headers.insert("x-besolar-nonce", nonce.parse().expect("hex nonce"));
    headers.insert("x-besolar-request-time", timestamp.parse().unwrap());
    headers.insert(
        "x-besolar-request-signature",
        key.sign(&prefix, b"").parse().unwrap(),
    );
}

pub async fn sign_response(
    State(key): State<SigningKey>,
    request: Request,
    next: Next,
) -> Response {
    let nonce = match request.headers().get("x-besolar-nonce") {
        None => String::new(),
        Some(value) => match value.to_str() {
            Ok(value) if value.len() == 32 && value.bytes().all(|c| c.is_ascii_hexdigit()) => {
                value.to_owned()
            }
            _ => return rejected(StatusCode::BAD_REQUEST, "Neveljavna oznaka zahteve."),
        },
    };
    let method = request.method().to_string();
    let uri = request.uri().to_string();
    let path = request.uri().path();
    let auth_request = path.starts_with("/api/auth/")
        || path == "/api/meters"
        || path.starts_with("/api/meters/")
        || path == "/api/bills"
        || path.starts_with("/api/bills/")
        || path.starts_with("/api/moj-elektro/");
    let body_limit = if matches!(
        path,
        "/api/moj-elektro/file-preview" | "/api/moj-elektro/file-import"
    ) {
        crate::moj_elektro::file_import::MAX_FILE_SIZE
    } else {
        64 * 1024
    };
    let (parts, body) = request.into_parts();
    let body = match to_bytes(body, body_limit).await {
        Ok(body) => body,
        Err(_) => return rejected(StatusCode::PAYLOAD_TOO_LARGE, "Zahteva je prevelika."),
    };
    let mut inputs = vec![Some(body.as_ref())];
    for name in ["cookie", "origin", "user-agent", "x-forwarded-for"] {
        inputs.push(parts.headers.get(name).map(HeaderValue::as_bytes));
    }
    let request_digest = framed_digest(inputs);
    if auth_request {
        let time = parts
            .headers
            .get("x-besolar-request-time")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        let signature = parts
            .headers
            .get("x-besolar-request-signature")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        let now = chrono::Utc::now().timestamp();
        let fresh = time
            .parse::<i64>()
            .ok()
            .is_some_and(|time| now.abs_diff(time) <= 30);
        let prefix =
            format!("besolar-request-v2\n{method}\n{uri}\n{nonce}\n{time}\n{request_digest}\n");
        if nonce.is_empty() || !fresh || !key.verify(&prefix, signature) {
            return rejected(StatusCode::UNAUTHORIZED, "Zahteva ni pravilno podpisana.");
        }
        if !replay_nonce(&nonce, now) {
            return rejected(StatusCode::UNAUTHORIZED, "Zahteva je bila že uporabljena.");
        }
    }
    let response = next.run(Request::from_parts(parts, Body::from(body))).await;
    let (mut parts, body) = response.into_parts();
    let body = match to_bytes(body, 16 * 1024 * 1024).await {
        Ok(body) => body,
        Err(_) => {
            return rejected(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Odgovora trenutno ni mogoče pripraviti.",
            );
        }
    };
    let cookies_digest = framed_digest(
        parts
            .headers
            .get_all("set-cookie")
            .iter()
            .map(|value| Some(value.as_bytes())),
    );
    let timestamp = chrono::Utc::now().timestamp().to_string();
    let prefix = format!(
        "besolar-response-v2\n{method}\n{uri}\n{}\n{nonce}\n{timestamp}\n{request_digest}\n{cookies_digest}\n",
        parts.status.as_u16()
    );
    let signature = key.sign(&prefix, &body);
    parts.headers.insert(
        "x-besolar-timestamp",
        HeaderValue::from_str(&timestamp).expect("Unix timestamp"),
    );
    parts.headers.insert(
        "x-besolar-signature",
        HeaderValue::from_str(&signature).expect("hex signature"),
    );
    parts
        .headers
        .insert("cache-control", HeaderValue::from_static("no-store"));
    Response::from_parts(parts, Body::from(body))
}
#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, middleware, routing::get};
    use tower::ServiceExt;

    #[test]
    fn hmac_sha256_matches_rfc_4231() {
        let mut mac = Hmac::<Sha256>::new_from_slice(&[0x0b; 20]).unwrap();
        mac.update(b"Hi There");
        let expected =
            hex::decode("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7")
                .unwrap();
        assert!(mac.verify_slice(&expected).is_ok());
    }

    #[test]
    fn report_signature_is_bound_to_exact_snapshot_and_domain() {
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let body = br#"{"meter":1,"energy":"1.00000000000000000001"}"#;
        let signature = key.sign_report(body);
        assert!(key.verify_report(body, &signature));
        assert!(!key.verify_report(
            br#"{"meter":4,"energy":"1.00000000000000000001"}"#,
            &signature
        ));
        assert!(!key.verify_report(body, &key.sign("other-domain\n", body)));
        assert!(!key.verify_report(body, "invalid"));
    }

    #[test]
    fn signature_matches_shared_utf8_fixture() {
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let prefix = "besolar-response-v2\nGET\n/api/meters/1/measurements?date=2026-11-27\n200\n0123456789abcdef0123456789abcdef\n1800000000\nab73cee2e10a2d800af1fe7345f2102126eecdf434e6f67e92c78117ac9968b3\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n";
        let body = r#"{"value":"0.12345678901234567890","name":"Čšž"}"#;
        assert_eq!(
            key.sign(prefix, body.as_bytes()),
            "6fa3e7943e86e6f3f5a17f60c4f96214778feb71ad0e7f83f98d3abf7c290078"
        );
    }

    #[tokio::test]
    async fn signs_exact_body_and_binds_request_context() {
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let app = Router::new()
            .route(
                "/api/example",
                get(|| async { "čšž 0.12345678901234567890" }),
            )
            .layer(middleware::from_fn_with_state(key.clone(), sign_response));
        let nonce = "0123456789abcdef0123456789abcdef";
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/example?date=2026-11-27")
                    .header("x-besolar-nonce", nonce)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let signature = response.headers()["x-besolar-signature"]
            .to_str()
            .unwrap()
            .to_owned();
        let timestamp = response.headers()["x-besolar-timestamp"]
            .to_str()
            .unwrap()
            .to_owned();
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        let request_digest = framed_digest([Some(b"".as_slice()), None, None, None, None]);
        let cookies_digest = framed_digest(std::iter::empty());
        let prefix = format!(
            "besolar-response-v2\nGET\n/api/example?date=2026-11-27\n200\n{nonce}\n{timestamp}\n{request_digest}\n{cookies_digest}\n"
        );
        assert_eq!(signature, key.sign(&prefix, &body));
        assert_ne!(signature, key.sign(&prefix, b"altered"));
        assert_ne!(
            signature,
            key.sign(&prefix.replace("2026-11-27", "2026-11-26"), &body)
        );
        assert_ne!(
            signature,
            key.sign(
                &prefix.replace(nonce, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
                &body
            )
        );
    }

    #[tokio::test]
    async fn malformed_nonce_is_rejected() {
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let app = Router::new()
            .route("/api/health", get(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(key, sign_response));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header("x-besolar-nonce", "bad")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    #[test]
    fn replay_cache_rejects_reuse_expires_entries_and_stays_bounded() {
        let mut cache = ReplayCache::default();
        assert!(cache.accept("a", 100));
        assert!(!cache.accept("a", 100));
        assert!(!cache.accept("a", 159));
        assert!(cache.accept("b", 159));
        assert!(cache.accept("a", 160));
        for index in 0..REPLAY_CAPACITY {
            assert!(cache.accept(&format!("n{index}"), 1_000));
        }
        assert_eq!(cache.seen.len(), REPLAY_CAPACITY);
        assert!(cache.accept("extra", 1_000));
        assert_eq!(cache.seen.len(), REPLAY_CAPACITY);
    }

    #[tokio::test]
    async fn replayed_signed_request_is_rejected_after_first_use() {
        use axum::routing::post;
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let app = Router::new()
            .route("/api/auth/sign-out", post(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(key.clone(), sign_response));
        let nonce = test_nonce();
        let time = chrono::Utc::now().timestamp().to_string();
        let digest = framed_digest([Some(b"".as_slice()), None, None, None, None]);
        let prefix =
            format!("besolar-request-v2\nPOST\n/api/auth/sign-out\n{nonce}\n{time}\n{digest}\n");
        let signature = key.sign(&prefix, b"");
        for expected in [StatusCode::OK, StatusCode::UNAUTHORIZED] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/auth/sign-out")
                        .header("x-besolar-nonce", &nonce)
                        .header("x-besolar-request-time", &time)
                        .header("x-besolar-request-signature", &signature)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), expected);
        }
    }

    #[tokio::test]
    async fn auth_requires_a_fresh_signature_bound_to_credentials_and_cookies() {
        use axum::routing::post;
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let app = Router::new()
            .route("/api/auth/sign-in/email", post(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(key.clone(), sign_response));
        let original = br#"{"email":"test@example.invalid","password":"test"}"#;
        let digest = framed_digest([
            Some(original.as_slice()),
            Some(b"session=ABC".as_slice()),
            Some(b"http://localhost:5180".as_slice()),
            None,
            None,
        ]);
        let time = chrono::Utc::now().timestamp().to_string();
        for (body, cookie, valid_signature, expected) in [
            (original.as_slice(), "session=ABC", true, StatusCode::OK),
            (
                b"{}".as_slice(),
                "session=ABC",
                true,
                StatusCode::UNAUTHORIZED,
            ),
            (
                original.as_slice(),
                "session=OTHER",
                true,
                StatusCode::UNAUTHORIZED,
            ),
            (
                original.as_slice(),
                "session=ABC",
                false,
                StatusCode::UNAUTHORIZED,
            ),
        ] {
            let nonce = test_nonce();
            let prefix = format!(
                "besolar-request-v2\nPOST\n/api/auth/sign-in/email\n{nonce}\n{time}\n{digest}\n"
            );
            let signed = if valid_signature {
                key.sign(&prefix, b"")
            } else {
                String::from("00")
            };
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/auth/sign-in/email")
                        .header("origin", "http://localhost:5180")
                        .header("cookie", cookie)
                        .header("x-besolar-nonce", &nonce)
                        .header("x-besolar-request-time", &time)
                        .header("x-besolar-request-signature", signed)
                        .body(Body::from(body.to_vec()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), expected);
        }
    }
}
