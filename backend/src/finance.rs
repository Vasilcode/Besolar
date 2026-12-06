use bigdecimal::{BigDecimal, RoundingMode};
use serde::Serialize;

#[derive(Debug, PartialEq, Eq)]
pub enum FinanceError {
    InvalidPrice,
    InvalidEnergy,
}
pub fn parse_price(raw: &str) -> Result<BigDecimal, FinanceError> {
    let parts: Vec<_> = raw.split('.').collect();
    if parts.is_empty()
        || parts.len() > 2
        || parts[0].is_empty()
        || parts[0].len() > 6
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        || parts.get(1).is_some_and(|p| p.len() > 6)
    {
        return Err(FinanceError::InvalidPrice);
    }
    raw.parse().map_err(|_| FinanceError::InvalidPrice)
}
pub(crate) fn cents(value: BigDecimal) -> BigDecimal {
    value.with_scale_round(2, RoundingMode::HalfEven)
}
pub(crate) fn money(value: &BigDecimal) -> String {
    let raw = value.to_plain_string();
    let (whole, fraction) = raw.split_once('.').unwrap_or((&raw, ""));
    format!("{whole}.{fraction:0<2}")
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyValuation {
    pub status: &'static str,
    pub currency: &'static str,
    pub rounding: &'static str,
    pub import_cost_eur: Option<String>,
    pub export_value_eur: Option<String>,
    pub balance_eur: Option<String>,
    pub direction: &'static str,
}
pub fn value_energy(
    import: Option<&str>,
    export: Option<&str>,
    complete: bool,
    import_price: &BigDecimal,
    export_price: &BigDecimal,
) -> Result<EnergyValuation, FinanceError> {
    if import_price < &BigDecimal::from(0) || export_price < &BigDecimal::from(0) {
        return Err(FinanceError::InvalidPrice);
    }
    let empty = EnergyValuation {
        status: "incomplete",
        currency: "EUR",
        rounding: "lineItemsHalfEven2",
        import_cost_eur: None,
        export_value_eur: None,
        balance_eur: None,
        direction: "unavailable",
    };
    if !complete {
        return Ok(empty);
    }
    let (Some(import), Some(export)) = (import, export) else {
        return Err(FinanceError::InvalidEnergy);
    };
    let import: BigDecimal = import.parse().map_err(|_| FinanceError::InvalidEnergy)?;
    let export: BigDecimal = export.parse().map_err(|_| FinanceError::InvalidEnergy)?;
    if import < 0 || export < 0 {
        return Err(FinanceError::InvalidEnergy);
    }
    let cost = cents(import * import_price);
    let revenue = cents(export * export_price);
    let balance = &revenue - &cost;
    Ok(EnergyValuation {
        status: "ready",
        currency: "EUR",
        rounding: "lineItemsHalfEven2",
        import_cost_eur: Some(money(&cost)),
        export_value_eur: Some(money(&revenue)),
        balance_eur: Some(money(&balance)),
        direction: if balance > 0 {
            "positive"
        } else if balance < 0 {
            "negative"
        } else {
            "balanced"
        },
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_separate_flows_not_net_energy_and_keeps_cents_consistent() {
        let v = value_energy(
            Some("100"),
            Some("100"),
            true,
            &parse_price("0.15").unwrap(),
            &parse_price("0.05").unwrap(),
        )
        .unwrap();
        assert_eq!(v.import_cost_eur.as_deref(), Some("15.00"));
        assert_eq!(v.export_value_eur.as_deref(), Some("5.00"));
        assert_eq!(v.balance_eur.as_deref(), Some("-10.00"));
        assert_eq!(v.direction, "negative");
        let v = value_energy(
            Some("1"),
            Some("3"),
            true,
            &parse_price("0.005").unwrap(),
            &parse_price("0.005").unwrap(),
        )
        .unwrap();
        assert_eq!(v.import_cost_eur.as_deref(), Some("0.00"));
        assert_eq!(v.export_value_eur.as_deref(), Some("0.02"));
        assert_eq!(v.balance_eur.as_deref(), Some("0.02"));
    }
    #[test]
    fn zero_prices_are_known_values_while_missing_coverage_has_no_money() {
        let v = value_energy(
            Some("1"),
            Some("2"),
            true,
            &parse_price("0").unwrap(),
            &parse_price("0").unwrap(),
        )
        .unwrap();
        assert_eq!(v.balance_eur.as_deref(), Some("0.00"));
        assert_eq!(v.direction, "balanced");
        let v = value_energy(Some("1"), None, false, &0.into(), &0.into()).unwrap();
        assert!(v.balance_eur.is_none());
        assert_eq!(v.status, "incomplete");
    }
    #[test]
    fn precision_is_decimal_and_prices_are_bounded_and_explicit() {
        for raw in ["", "-1", "1e2", "NaN", "0,15", "1.", "1000000", "0.1234567"] {
            assert!(parse_price(raw).is_err());
        }
        let v = value_energy(
            Some("9007199254740993.10"),
            Some("0"),
            true,
            &parse_price("0.10").unwrap(),
            &0.into(),
        )
        .unwrap();
        assert_eq!(v.import_cost_eur.as_deref(), Some("900719925474099.31"));
        assert!(value_energy(Some("-1"), Some("0"), true, &0.into(), &0.into()).is_err());
    }
}
