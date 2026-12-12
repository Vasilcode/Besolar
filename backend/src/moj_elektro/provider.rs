use std::{collections::BTreeMap, time::Duration};

use backend::calculations::periods::date_range;
use bigdecimal::BigDecimal;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use reqwest::{Client, Response, StatusCode, Url, header};
use serde::Deserialize;
use serde_json::Value;

use crate::measurement_api::measurements::{EXPORT_ENERGY, IMPORT_ENERGY, IMPORT_POWER};

const REGISTERS: [&str; 3] = [IMPORT_ENERGY, EXPORT_ENERGY, IMPORT_POWER];
const MAX_RESPONSE: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderError {
    InvalidToken,
    Forbidden,
    RateLimited(u64),
    Unavailable,
    InvalidResponse,
}

#[derive(Clone)]
pub struct Provider {
    client: Client,
    base: Url,
}

#[derive(Deserialize)]
struct IdentityResponse {
    identifikator: Identity,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    enotni_identifikator_merilnega_mesta: String,
    gsrn: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MeterReadings {
    usage_point: String,
    interval_blocks: Vec<IntervalBlock>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IntervalBlock {
    reading_type: String,
    interval_readings: Vec<IntervalReading>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IntervalReading {
    timestamp: String,
    value: String,
    #[serde(default)]
    reading_qualities: Option<Vec<Value>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Reading {
    pub utc: NaiveDateTime,
    pub original: String,
    pub register: &'static str,
    pub value: BigDecimal,
    pub qualities: Vec<Value>,
}

pub fn valid_eimm(eimm: &str) -> bool {
    eimm.len() <= 50
        && eimm.split_once('-').is_some_and(|(prefix, suffix)| {
            (1..=2).contains(&prefix.len()) && digits(prefix) && digits(suffix)
        })
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) fn valid_gsrn(gsrn: &str) -> bool {
    gsrn.len() <= 50 && digits(gsrn)
}

impl Provider {
    pub fn from_env() -> Result<Self, String> {
        let base = match std::env::var("MOJ_ELEKTRO_ENVIRONMENT").as_deref() {
            Ok("production") | Err(std::env::VarError::NotPresent) => {
                "https://api.informatika.si/mojelektro/v1/"
            }
            Ok("test") => "https://api-test.informatika.si/mojelektro/v1/",
            _ => return Err("MOJ_ELEKTRO_ENVIRONMENT mora biti production ali test.".into()),
        };
        Self::new(Url::parse(base).expect("known Moj Elektro URL"))
    }

    pub(super) fn new(base: Url) -> Result<Self, String> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|_| "Odjemalca Moj Elektro ni mogoče pripraviti.".to_owned())?;
        Ok(Self { client, base })
    }

    fn endpoint(&self, path: &str) -> Url {
        self.base.join(path).expect("known Moj Elektro endpoint")
    }

    async fn get(&self, url: Url, token: &header::HeaderValue) -> Result<Response, ProviderError> {
        let response = self
            .client
            .get(url)
            .header("X-API-TOKEN", token.clone())
            .header(header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| ProviderError::Unavailable)?;
        match response.status() {
            StatusCode::OK => Ok(response),
            StatusCode::UNAUTHORIZED => Err(ProviderError::InvalidToken),
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => Err(ProviderError::Forbidden),
            StatusCode::TOO_MANY_REQUESTS => {
                let retry = response
                    .headers()
                    .get(header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| {
                        value.parse::<u64>().ok().or_else(|| {
                            let time = DateTime::parse_from_rfc2822(value).ok()?;
                            Some((time.timestamp() - Utc::now().timestamp()).max(0) as u64)
                        })
                    })
                    .unwrap_or(60)
                    .clamp(1, 86_400);
                Err(ProviderError::RateLimited(retry))
            }
            status if status.is_server_error() => Err(ProviderError::Unavailable),
            _ => Err(ProviderError::InvalidResponse),
        }
    }

    pub async fn verify(
        &self,
        eimm: &str,
        token: &header::HeaderValue,
    ) -> Result<String, ProviderError> {
        let response = self
            .get(self.endpoint(&format!("merilno-mesto/{eimm}")), token)
            .await?;
        let identity: IdentityResponse = decode(response).await?;
        let Identity {
            enotni_identifikator_merilnega_mesta,
            gsrn,
        } = identity.identifikator;
        if enotni_identifikator_merilnega_mesta != eimm || !valid_gsrn(&gsrn) {
            return Err(ProviderError::InvalidResponse);
        }
        Ok(gsrn)
    }

    pub async fn read(
        &self,
        eimm: &str,
        gsrn: &str,
        from: NaiveDate,
        to: NaiveDate,
        token: &header::HeaderValue,
    ) -> Result<Vec<Reading>, ProviderError> {
        let next = to.succ_opt().ok_or(ProviderError::InvalidResponse)?;
        let from = from.to_string();
        let to = to.to_string();
        let mut url = self.endpoint("meter-readings");
        url.query_pairs_mut()
            .append_pair("usagePoint", eimm)
            .append_pair("startTime", &from)
            .append_pair("endTime", &next.to_string())
            .extend_pairs(REGISTERS.map(|register| ("option", format!("ReadingType={register}"))));
        let response = self.get(url, token).await?;
        parse(decode(response).await?, eimm, gsrn, &from, &to)
    }
}

async fn decode<T: serde::de::DeserializeOwned>(
    mut response: Response,
) -> Result<T, ProviderError> {
    let mut buffer = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ProviderError::Unavailable)?
    {
        if chunk.len() > MAX_RESPONSE - buffer.len() {
            return Err(ProviderError::InvalidResponse);
        }
        buffer.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&buffer).map_err(|_| ProviderError::InvalidResponse)
}

fn parse(
    result: MeterReadings,
    eimm: &str,
    gsrn: &str,
    from: &str,
    to: &str,
) -> Result<Vec<Reading>, ProviderError> {
    let invalid = ProviderError::InvalidResponse;
    if result.usage_point != gsrn && result.usage_point != eimm {
        return Err(invalid);
    }
    let period = date_range(from, to).map_err(|_| invalid)?;
    let mut readings = BTreeMap::new();
    for block in result.interval_blocks {
        let Some(register) = REGISTERS
            .into_iter()
            .find(|code| *code == block.reading_type)
        else {
            continue;
        };
        for source in block.interval_readings {
            let time = DateTime::parse_from_rfc3339(&source.timestamp)
                .map_err(|_| invalid)?
                .to_utc();
            if time <= period.start || time > period.end {
                continue;
            }
            if time.timestamp().rem_euclid(900) != 0
                || time.timestamp_subsec_nanos() != 0
                || source.timestamp.len() > 40
            {
                return Err(invalid);
            }
            let value = decimal(&source.value).ok_or(invalid)?;
            let qualities = source.reading_qualities.unwrap_or_default();
            if qualities.iter().any(|entry| {
                entry
                    .get("readingQualityType")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
            }) {
                return Err(invalid);
            }
            let reading = Reading {
                utc: time.naive_utc(),
                original: source.timestamp,
                register,
                value,
                qualities,
            };
            let key = (reading.utc, register);
            if let Some(existing) = readings.get(&key) {
                let existing: &Reading = existing;
                if existing.value != reading.value || existing.qualities != reading.qualities {
                    return Err(invalid);
                }
            } else {
                readings.insert(key, reading);
            }
        }
    }
    Ok(readings.into_values().collect())
}

pub(super) fn decimal(raw: &str) -> Option<BigDecimal> {
    let unsigned = raw.strip_prefix('-').unwrap_or(raw);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if raw.len() > 64
        || !digits(whole)
        || (unsigned.contains('.') && !digits(fraction))
        || whole.trim_start_matches('0').len() > 20
        || fraction.trim_end_matches('0').len() > 20
    {
        return None;
    }
    let value = raw.parse::<BigDecimal>().ok()?;
    (value >= 0).then(|| value.normalized())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn imports_both_repeated_hours_and_the_end_boundary_without_rounding() {
        let source = json!({
            "usagePoint":"123456789012345678",
            "intervalBlocks":[{"readingType":IMPORT_ENERGY,"intervalReadings":[
                {"timestamp":"2026-10-25T00:00:00+02:00","value":"1"},
                {"timestamp":"2026-10-25T02:15:00+02:00","value":"0.12345678901234567891","readingQualities":[{"readingQualityType":"3.8.0"}]},
                {"timestamp":"2026-10-25T02:15:00+01:00","value":"0"},
                {"timestamp":"2026-10-26T00:00:00+01:00","value":"3"},
                {"timestamp":"2026-10-26T00:15:00+01:00","value":"4"}
            ]}]
        });
        let result = parse(
            serde_json::from_value(source).unwrap(),
            "1-123456",
            "123456789012345678",
            "2026-10-25",
            "2026-10-25",
        )
        .unwrap();
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].value.to_plain_string(), "0.12345678901234567891");
        assert_eq!(
            result[0].qualities,
            vec![json!({"readingQualityType":"3.8.0"})]
        );
        assert_eq!((result[1].utc - result[0].utc).num_hours(), 1);
        assert_eq!(result[1].value, 0);
        assert_eq!(result[2].value, 3);
    }

    #[test]
    fn rejects_overflow_and_conflicting_duplicates_without_losing_valid_zero() {
        assert!(decimal("100000000000000000000").is_none());
        assert!(decimal("0.000000000000000000001").is_none());
        assert!(decimal("0e-90000").is_none());
        assert!(decimal("-0.001").is_none());
        assert_eq!(decimal("0.00").unwrap(), 0);
        let source = json!({"usagePoint":"1-123", "intervalBlocks":[
            {"readingType": IMPORT_ENERGY, "intervalReadings":[
                {"timestamp":"2026-12-01T04:15:00+01:00","value":"1"},
                {"timestamp":"2026-12-01T03:15:00Z","value":"2"}
            ]}
        ]});
        assert_eq!(
            parse(
                serde_json::from_value(source).unwrap(),
                "1-123",
                "7123",
                "2026-12-01",
                "2026-12-01"
            ),
            Err(ProviderError::InvalidResponse)
        );
    }
}
