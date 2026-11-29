use std::time::Duration;

use crate::config::Config;
use sqlx::{ConnectOptions, MySqlPool, mysql::MySqlPoolOptions};

pub async fn connect(config: &Config) -> Result<MySqlPool, sqlx::Error> {
    let options = config.database_options.clone().disable_statement_logging();

    MySqlPoolOptions::new()
        .max_connections(config.db_max_connections)
        .acquire_timeout(Duration::from_secs(config.db_acquire_timeout_secs))
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET time_zone = '+00:00'")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect_with(options)
        .await
}
