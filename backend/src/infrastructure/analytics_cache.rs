use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};

use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use redis::{
    AsyncCommands,
    aio::{ConnectionManager, ConnectionManagerConfig},
};
use serde::Serialize;
use tokio::{sync::Mutex as AsyncMutex, time::timeout};

use crate::measurement_api::access::{ApiError, error};

const CACHE_TIMEOUT: Duration = Duration::from_millis(100);
const CACHE_TTL_SECONDS: u64 = 300;
const MAX_CACHE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone)]
pub struct AnalyticsCache {
    connection: Option<ConnectionManager>,
    flights: Arc<Mutex<HashMap<String, Weak<AsyncMutex<()>>>>>,
}

impl AnalyticsCache {
    pub fn new(client: Option<redis::Client>) -> redis::RedisResult<Self> {
        let config = ConnectionManagerConfig::new()
            .set_connection_timeout(Some(CACHE_TIMEOUT))
            .set_response_timeout(Some(CACHE_TIMEOUT))
            .set_number_of_retries(0);
        let connection = client
            .map(|client| ConnectionManager::new_lazy_with_config(client, config))
            .transpose()?;
        Ok(Self {
            connection,
            flights: Arc::default(),
        })
    }

    fn flight(&self, key: &str) -> Arc<AsyncMutex<()>> {
        let Ok(mut flights) = self.flights.lock() else {
            return Arc::new(AsyncMutex::new(()));
        };
        flights.retain(|_, flight| flight.strong_count() > 0);
        if let Some(flight) = flights.get(key).and_then(Weak::upgrade) {
            return flight;
        }
        let flight = Arc::new(AsyncMutex::new(()));
        flights.insert(key.to_owned(), Arc::downgrade(&flight));
        flight
    }

    pub async fn response<T: Serialize>(
        &self,
        meter_id: u32,
        revision: Option<&[u8]>,
        analysis: impl std::fmt::Display,
        compute: impl AsyncFnOnce() -> Result<Json<T>, ApiError>,
    ) -> Result<Response, ApiError> {
        let (Some(mut connection), Some(revision)) = (self.connection.clone(), revision) else {
            return Ok(compute().await?.into_response());
        };
        let key = format!(
            "elektrarna:analytics:v1:{meter_id}:{}:{analysis}",
            hex::encode(revision)
        );
        match timeout(CACHE_TIMEOUT, connection.get::<_, Option<Vec<u8>>>(&key)).await {
            Ok(Ok(Some(body))) => {
                tracing::debug!(
                    target: "backend::cache",
                    result = "hit",
                    key = %key,
                    bytes = body.len(),
                    "analytics cache"
                );
                return Ok(json_response(body));
            }
            Ok(Ok(None)) => {}
            _ => return Ok(compute().await?.into_response()),
        }

        // Only confirmed misses are coalesced, so a slow or unavailable Redis
        // never serializes concurrent requests behind one flight.
        let flight = self.flight(&key);
        let _flight = flight.lock().await;
        match timeout(CACHE_TIMEOUT, connection.get::<_, Option<Vec<u8>>>(&key)).await {
            Ok(Ok(Some(body))) => {
                tracing::debug!(
                    target: "backend::cache",
                    result = "hit_after_wait",
                    key = %key,
                    bytes = body.len(),
                    "analytics cache"
                );
                return Ok(json_response(body));
            }
            _ => {}
        }

        let started = Instant::now();
        let Json(value) = compute().await?;
        let compute_ms = started.elapsed().as_secs_f64() * 1000.0;
        let body = serde_json::to_vec(&value).map_err(|_| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Povzetka ni mogoče zapisati.",
            )
        })?;
        if body.len() <= MAX_CACHE_BYTES {
            let _ = timeout(
                CACHE_TIMEOUT,
                connection.set_ex::<_, _, ()>(&key, body.as_slice(), CACHE_TTL_SECONDS),
            )
            .await;
        }
        tracing::debug!(
            target: "backend::cache",
            result = "miss",
            key = %key,
            compute_ms,
            bytes = body.len(),
            "analytics cache"
        );
        Ok(json_response(body))
    }
}

fn json_response(body: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_requests_for_one_key_share_a_single_flight() {
        let cache = AnalyticsCache::new(None).unwrap();
        let first = cache.flight("same");
        let second = cache.flight("same");
        assert!(Arc::ptr_eq(&first, &second));
        let other = cache.flight("other");
        assert!(!Arc::ptr_eq(&first, &other));
    }

    #[test]
    fn flights_are_released_after_the_last_holder_drops() {
        let cache = AnalyticsCache::new(None).unwrap();
        let first = cache.flight("key");
        drop(first);
        let second = cache.flight("key");
        assert_eq!(Arc::strong_count(&second), 1);
    }
}
