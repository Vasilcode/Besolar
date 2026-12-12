use axum::{
    Json,
    body::Body,
    extract::Request,
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::{infrastructure::config::Config, measurement_api::models::ErrorResponse};

#[derive(Clone)]
pub(super) struct GoogleFlow {
    origin: String,
    enabled: bool,
}

impl GoogleFlow {
    pub fn new(config: &Config) -> Self {
        Self {
            origin: config.auth_base_url.clone(),
            enabled: config.google.is_some(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    fn available(&self, headers: &HeaderMap) -> bool {
        self.enabled
            && headers
                .get(header::ORIGIN)
                .and_then(|value| value.to_str().ok())
                == Some(self.origin.as_str())
    }

    pub fn status(&self, headers: &HeaderMap) -> Response {
        Json(json!({ "google": self.available(headers) })).into_response()
    }

    pub async fn start(&self, request: Request, next: Next) -> Response {
        if !self.available(request.headers()) {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ErrorResponse {
                    error: "Prijava z Googlom na tem naslovu trenutno ni na voljo.",
                }),
            )
                .into_response();
        }
        let (mut parts, _) = request.into_parts();
        parts.headers.remove(header::CONTENT_LENGTH);
        parts.headers.insert(
            header::CONTENT_TYPE,
            axum::http::HeaderValue::from_static("application/json"),
        );
        let payload = json!({
            "provider": "google",
            "callbackURL": format!("{}/", self.origin),
            "errorCallbackURL": format!("{}/prijava", self.origin),
            "disableRedirect": true,
        });
        next.run(Request::from_parts(parts, Body::from(payload.to_string())))
            .await
    }

    pub fn callback(&self, response: Response) -> Response {
        let outcome = self.outcome(&response);
        let mut result = Json(json!({ "google": outcome })).into_response();
        for cookie in response.headers().get_all(header::SET_COOKIE) {
            result
                .headers_mut()
                .append(header::SET_COOKIE, cookie.clone());
        }
        result
    }

    fn outcome(&self, response: &Response) -> &'static str {
        let destination = response
            .headers()
            .get(header::LOCATION)
            .and_then(|header| header.to_str().ok())
            .and_then(|location| reqwest::Url::parse(location).ok());
        let Some(destination) = destination else {
            return "failed";
        };
        if !response.status().is_redirection()
            || destination.origin().ascii_serialization() != self.origin
            || !destination.username().is_empty()
            || destination.password().is_some()
        {
            return "failed";
        }
        let error = destination.query_pairs().find(|(name, _)| name == "error");
        match (
            destination.path(),
            error.as_ref().map(|(_, code)| code.as_ref()),
        ) {
            ("/", None)
                if response
                    .headers()
                    .get_all(header::SET_COOKIE)
                    .iter()
                    .any(|value| {
                        value.to_str().ok().is_some_and(|cookie| {
                            let cookie = cookie.strip_prefix("__Secure-").unwrap_or(cookie);
                            cookie
                                .strip_prefix("better-auth.session_token=")
                                .is_some_and(|value| !value.is_empty() && !value.starts_with(';'))
                        })
                    }) =>
            {
                "success"
            }
            ("/prijava", Some("access_denied")) => "cancelled",
            ("/prijava", Some("account_not_linked")) => "existing",
            _ => "failed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback_requires_the_app_destination_and_a_session_cookie_for_success() {
        let flow = GoogleFlow {
            origin: "http://localhost:5180".into(),
            enabled: true,
        };
        let response = |location, cookie: Option<&str>| {
            let mut response = Response::builder()
                .status(StatusCode::FOUND)
                .header(header::LOCATION, location);
            if let Some(cookie) = cookie {
                response = response.header(header::SET_COOKIE, cookie);
            }
            response.body(Body::empty()).unwrap()
        };
        let cookie = "better-auth.session_token=fixture; Path=/; HttpOnly; SameSite=Lax";
        assert_eq!(
            flow.outcome(&response("http://localhost:5180/", Some(cookie))),
            "success"
        );
        assert_eq!(
            flow.outcome(&response("http://localhost:5180/", None)),
            "failed"
        );
        assert_eq!(
            flow.outcome(&response("https://unexpected.invalid/", Some(cookie))),
            "failed"
        );
        assert_eq!(
            flow.outcome(&response(
                "http://localhost:5180/prijava?error=account_not_linked",
                None
            )),
            "existing"
        );
        assert!(
            !flow
                .callback(response("http://localhost:5180/", Some(cookie)))
                .headers()
                .contains_key(header::LOCATION)
        );
    }
}
