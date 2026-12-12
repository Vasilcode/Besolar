use std::{env, net::IpAddr, str::FromStr};

use sqlx::mysql::MySqlConnectOptions;

use crate::authentication::integrity::SigningKey;

pub struct Config {
    pub auth_secret: String,
    pub auth_base_url: String,
    pub auth_trusted_origins: Vec<String>,
    pub auth_session_ttl_secs: i64,
    pub auth_max_concurrent: usize,
    pub google: Option<GoogleCredentials>,
    pub api_hmac_key: SigningKey,
    pub database_options: MySqlConnectOptions,
    pub db_max_connections: u32,
    pub db_acquire_timeout_secs: u64,
    pub backend_host: IpAddr,
    pub backend_port: u16,
    pub demo_meters_enabled: bool,
    pub redis: Option<redis::Client>,
}

pub struct GoogleCredentials {
    pub client_id: String,
    pub client_secret: String,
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

        let auth_secret = lookup("AUTH_SECRET")
            .map_err(|_| String::from("AUTH_SECRET manjka ali ni veljavno besedilo."))?;
        if auth_secret.len() < 32 || auth_secret == api_hmac_key {
            return Err(String::from(
                "AUTH_SECRET mora biti ločena skrivnost z najmanj 32 znaki.",
            ));
        }
        let auth_base_url = origin(&read_or_default(
            &lookup,
            "AUTH_BASE_URL",
            "http://localhost:5180",
        )?)?;
        let auth_trusted_origins =
            read_or_default(&lookup, "AUTH_TRUSTED_ORIGINS", &auth_base_url)?
                .split(',')
                .map(|value| origin(value.trim()))
                .collect::<Result<Vec<_>, _>>()?;
        if !auth_trusted_origins.contains(&auth_base_url) {
            return Err(String::from(
                "AUTH_TRUSTED_ORIGINS mora vključevati AUTH_BASE_URL.",
            ));
        }
        let auth_session_ttl_secs: i64 =
            positive_number(&lookup, "AUTH_SESSION_TTL_SECS", "604800")?;
        if !(3600..=2_592_000).contains(&auth_session_ttl_secs) {
            return Err(String::from(
                "AUTH_SESSION_TTL_SECS mora biti med 3600 in 2592000.",
            ));
        }
        let auth_max_concurrent: usize = positive_number(&lookup, "AUTH_MAX_CONCURRENT", "2")?;
        if auth_max_concurrent > 16 {
            return Err(String::from("AUTH_MAX_CONCURRENT mora biti med 1 in 16."));
        }
        let client_id = read_or_default(&lookup, "GOOGLE_CLIENT_ID", "")?;
        let client_secret = read_or_default(&lookup, "GOOGLE_CLIENT_SECRET", "")?;
        let google = match (client_id.trim(), client_secret.trim()) {
            ("", "") => None,
            ("", _) | (_, "") => {
                return Err(
                    "Za Google prijavo nastavite GOOGLE_CLIENT_ID in GOOGLE_CLIENT_SECRET.".into(),
                );
            }
            (id, secret) => Some(GoogleCredentials {
                client_id: id.to_owned(),
                client_secret: secret.to_owned(),
            }),
        };
        let redis_url = read_or_default(&lookup, "REDIS_URL", "")?;
        let redis = match redis_url.trim() {
            "" => None,
            url => Some(
                redis::Client::open(url)
                    .map_err(|_| "REDIS_URL ni veljaven naslov Redis.".to_owned())?,
            ),
        };
        Ok(Self {
            redis,
            google,
            auth_max_concurrent,
            auth_secret,
            auth_base_url,
            auth_trusted_origins,
            auth_session_ttl_secs,
            api_hmac_key: SigningKey::from_hex(&api_hmac_key)?,
            database_options,
            db_max_connections: positive_number(&lookup, "DB_MAX_CONNECTIONS", "5")?,
            db_acquire_timeout_secs: positive_number(&lookup, "DB_ACQUIRE_TIMEOUT_SECS", "5")?,
            backend_host,
            backend_port: positive_number(&lookup, "BACKEND_PORT", "3000")?,
            demo_meters_enabled: read_or_default(&lookup, "DEMO_METERS_ENABLED", "false")?
                .parse()
                .map_err(|_| "DEMO_METERS_ENABLED mora biti true ali false.".to_owned())?,
        })
    }
}

fn origin(value: &str) -> Result<String, String> {
    let invalid = || {
        String::from(
            "Prijavni izvor mora biti naslov http(s) brez poti, poizvedbe ali prijavnih podatkov.",
        )
    };
    let uri: axum::http::Uri = value.parse().map_err(|_| invalid())?;
    if !matches!(uri.scheme_str(), Some("http" | "https"))
        || uri.authority().is_none_or(|authority| {
            authority.as_str().contains('@') || authority.host().contains('*')
        })
        || uri.path() != "/"
        || uri.query().is_some()
    {
        return Err(invalid());
    }
    Ok(format!(
        "{}://{}",
        uri.scheme_str().unwrap(),
        uri.authority().unwrap()
    ))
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
                .or_else(|| {
                    (key == "AUTH_SECRET")
                        .then(|| "public-test-auth-secret-32-characters".to_owned())
                })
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
    fn auth_settings_reject_invalid_origins_secrets_and_lifetimes() {
        for (key, value) in [
            ("AUTH_SECRET", "short"),
            ("AUTH_BASE_URL", "http://localhost:5180/path"),
            ("AUTH_BASE_URL", "https://user:password@example.com"),
            ("AUTH_TRUSTED_ORIGINS", "https://*.example.com"),
            ("AUTH_TRUSTED_ORIGINS", "https://other.example.com"),
            ("AUTH_MAX_CONCURRENT", "0"),
            ("AUTH_MAX_CONCURRENT", "17"),
            ("AUTH_SESSION_TTL_SECS", "0"),
            ("AUTH_SESSION_TTL_SECS", "2592001"),
        ] {
            assert!(config(&[("DATABASE_URL", TEST_URL), (key, value)]).is_err());
        }
        assert!(
            config(&[
                ("DATABASE_URL", TEST_URL),
                ("AUTH_SECRET", &"0b".repeat(32))
            ])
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
