use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
}

#[derive(Serialize)]
pub struct Meter {
    pub id: u32,
    pub name: String,
}

#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: &'static str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DailyMeasurementsQuery {
    pub date: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyMeasurementsResponse {
    pub meter: Meter,
    pub date: String,
    pub timezone: &'static str,
    pub interval_minutes: u16,
    pub timestamp_meaning: &'static str,
    pub start_utc: String,
    pub end_utc: String,
    pub series: Vec<MeasurementSeries>,
    pub energy_balance: Option<backend::calculations::energy::EnergyBalance>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementSeries {
    pub reading_type: String,
    pub label: &'static str,
    pub unit: Option<&'static str>,
    pub quantity: &'static str,
    pub direction: &'static str,
    pub measurements: Vec<Measurement>,
    pub summary: backend::calculations::energy::MeasurementSummary,
    pub analysis: Option<backend::calculations::energy::SeriesAnalysis>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    pub id: String,
    pub timestamp: String,
    pub value: String,
    pub has_quality_flags: bool,
    pub reading_qualities: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serde_requires_expected_fields_and_types() {
        let query: DailyMeasurementsQuery =
            serde_json::from_value(json!({"date": "2026-11-27"})).unwrap();
        assert_eq!(query.date, "2026-11-27");
        for value in [
            json!({}),
            json!({"date": 123}),
            json!({"date": "2026-11-27", "extra": true}),
        ] {
            assert!(serde_json::from_value::<DailyMeasurementsQuery>(value).is_err());
        }
    }
}
