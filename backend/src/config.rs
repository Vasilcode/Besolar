use std::{env, net::IpAddr, str::FromStr};

use sqlx::mysql::MySqlConnectOptions;

use crate::integrity::SigningKey;

pub struct Config {
    pub api_hmac_key: SigningKey,
    pub database_options: MySqlConnectOptions,
    pub db_max_connections: u32,
    pub db_acquire_timeout_secs: u64,
    pub backend_host: IpAddr,
    pub backend_port: u16,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|key| env::var(key))
    }

    fn from_lookup(lookup: impl Fn(&str) -> Result<String, env::VarError>) -> Result<Self, String> {
        let database_url = lookup("DATABASE_URL")
            .map_err(|_| String::from("DATABASE_URL manjka ali ni veljavno besedilo."))?;
        if database_url.trim().is_empty() {
            return Err(String::from("DATABASE_URL ne sme biti prazen."));
        }
        if !database_url.starts_with("mysql://") {
            return Err(String::from(
                "DATABASE_URL mora uporabljati shemo mysql://.",
            ));
        }

        let database_options = database_url
            .parse::<MySqlConnectOptions>()
            .map_err(|_| String::from("DATABASE_URL ni veljaven naslov MySQL baze."))?;
        match database_options.get_database() {
            Some(name) if !name.trim().is_empty() => {}
            _ => return Err(String::from("DATABASE_URL mora vsebovati ime baze.")),
        }

        let backend_host = read_or_default(&lookup, "BACKEND_HOST", "127.0.0.1")?
            .parse()
            .map_err(|_| String::from("BACKEND_HOST mora biti veljaven naslov IP."))?;

        let api_hmac_key = lookup("API_HMAC_KEY")
            .map_err(|_| String::from("API_HMAC_KEY manjka ali ni veljavno besedilo."))?;

        Ok(Self {
            api_hmac_key: SigningKey::from_hex(&api_hmac_key)?,
            database_options,
            db_max_connections: positive_number(&lookup, "DB_MAX_CONNECTIONS", "5")?,
            db_acquire_timeout_secs: positive_number(&lookup, "DB_ACQUIRE_TIMEOUT_SECS", "5")?,
            backend_host,
            backend_port: positive_number(&lookup, "BACKEND_PORT", "3000")?,
        })
    }
}

fn read_or_default(
    lookup: &impl Fn(&str) -> Result<String, env::VarError>,
    key: &str,
    default: &str,
) -> Result<String, String> {
    match lookup(key) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => Ok(String::from(default)),
        Err(env::VarError::NotUnicode(_)) => Err(format!("{key} ni veljavno besedilo.")),
    }
}

fn positive_number<T: FromStr + Default + PartialEq>(
    lookup: &impl Fn(&str) -> Result<String, env::VarError>,
    key: &str,
    default: &str,
) -> Result<T, String> {
    let value = read_or_default(lookup, key, default)?;
    let parsed = value
        .trim()
        .parse::<T>()
        .map_err(|_| format!("{key} mora biti pozitivno celo število v dovoljenem obsegu."))?;
    if parsed == T::default() {
        return Err(format!("{key} mora biti večji od 0."));
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(values: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_lookup(|key| {
            values
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| String::from(*value))
                .or_else(|| (key == "API_HMAC_KEY").then(|| "0b".repeat(32)))
                .ok_or(env::VarError::NotPresent)
        })
    }

    const TEST_URL: &str = "mysql://test:test@127.0.0.1/test";

    #[test]
    fn missing_optional_values_use_local_defaults() {
        let config = config(&[("DATABASE_URL", TEST_URL)]).unwrap();
        assert_eq!(config.db_max_connections, 5);
        assert_eq!(config.db_acquire_timeout_secs, 5);
        assert_eq!(config.backend_host.to_string(), "127.0.0.1");
        assert_eq!(config.backend_port, 3000);
    }

    #[test]
    fn explicit_values_override_defaults() {
        let config = config(&[
            ("DATABASE_URL", TEST_URL),
            ("DB_MAX_CONNECTIONS", "12"),
            ("DB_ACQUIRE_TIMEOUT_SECS", "9"),
            ("BACKEND_HOST", "0.0.0.0"),
            ("BACKEND_PORT", "4000"),
        ])
        .unwrap();
        assert_eq!(config.db_max_connections, 12);
        assert_eq!(config.db_acquire_timeout_secs, 9);
        assert_eq!(config.backend_host.to_string(), "0.0.0.0");
        assert_eq!(config.backend_port, 4000);
    }

    #[test]
    fn invalid_numbers_are_rejected_instead_of_using_defaults() {
        for key in [
            "DB_MAX_CONNECTIONS",
            "DB_ACQUIRE_TIMEOUT_SECS",
            "BACKEND_PORT",
        ] {
            for value in ["0", "-1", "", "abc", "1.5", "18446744073709551616"] {
                let error = config(&[("DATABASE_URL", TEST_URL), (key, value)])
                    .err()
                    .expect("invalid setting must fail");
                assert!(error.contains(key), "error must identify the setting");
            }
        }
        assert!(config(&[("DATABASE_URL", TEST_URL), ("BACKEND_PORT", "65536")]).is_err());
        assert!(
            config(&[
                ("DATABASE_URL", TEST_URL),
                ("DB_MAX_CONNECTIONS", "4294967296")
            ])
            .is_err()
        );
    }

    #[test]
    fn database_url_must_exist_and_include_a_database() {
        assert!(config(&[]).is_err());
        for url in [
            "",
            "   ",
            "not-a-url",
            "postgres://localhost/test",
            "mysql://localhost",
        ] {
            assert!(config(&[("DATABASE_URL", url)]).is_err());
        }
    }

    #[test]
    fn invalid_signing_keys_are_rejected_without_echoing_secrets() {
        for value in ["", "private-secret", &"0b".repeat(31), &"gg".repeat(32)] {
            let error = config(&[("DATABASE_URL", TEST_URL), ("API_HMAC_KEY", value)])
                .err()
                .expect("invalid signing key must fail");
            assert!(error.contains("API_HMAC_KEY"));
            assert!(!error.contains("private-secret"));
        }
        assert!(
            Config::from_lookup(|key| match key {
                "DATABASE_URL" => Ok(TEST_URL.to_owned()),
                _ => Err(env::VarError::NotPresent),
            })
            .is_err()
        );
    }

    #[test]
    fn invalid_host_is_rejected() {
        assert!(config(&[("DATABASE_URL", TEST_URL), ("BACKEND_HOST", "not-an-ip")]).is_err());
    }

    #[test]
    fn malformed_url_error_does_not_echo_credentials() {
        let error = config(&[("DATABASE_URL", "invalid://user:private-password@host/db")])
            .err()
            .unwrap();
        assert!(!error.contains("private-password"));
    }
}
