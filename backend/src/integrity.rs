use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::models::ErrorResponse;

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

    fn sign(&self, prefix: &str, body: &[u8]) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).expect("32-byte HMAC key");
        mac.update(prefix.as_bytes());
        mac.update(body);
        hex::encode(mac.finalize().into_bytes())
    }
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
            _ => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorResponse {
                        error: "Neveljavna oznaka zahteve.",
                    }),
                )
                    .into_response();
            }
        },
    };
    let method = request.method().to_string();
    let uri = request.uri().to_string();
    let response = next.run(request).await;
    let (mut parts, body) = response.into_parts();
    let body = match to_bytes(body, 16 * 1024 * 1024).await {
        Ok(body) => body,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "Odgovora trenutno ni mogoče pripraviti.",
                }),
            )
                .into_response();
        }
    };
    let timestamp = chrono::Utc::now().timestamp().to_string();
    let prefix = format!(
        "besolar-response-v1\n{method}\n{uri}\n{}\n{nonce}\n{timestamp}\n",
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
    fn signature_matches_shared_utf8_fixture() {
        let key = SigningKey::from_hex(&"0b".repeat(32)).unwrap();
        let prefix = "besolar-response-v1\nGET\n/api/meters/1/measurements?date=2026-11-27\n200\n0123456789abcdef0123456789abcdef\n1800000000\n";
        let body = r#"{"value":"0.12345678901234567890","name":"Čšž"}"#;
        assert_eq!(
            key.sign(prefix, body.as_bytes()),
            "b6d1b64d05e3d24cde1866caced1d519970f4f08b9cd27dd33f01c0e7d3e8789"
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
        let prefix = format!(
            "besolar-response-v1\nGET\n/api/example?date=2026-11-27\n200\n{nonce}\n{timestamp}\n"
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
}
