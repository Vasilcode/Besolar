use sqlx::{MySqlPool, migrate::Migrator};

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

pub async fn run(pool: &MySqlPool) -> Result<(), String> {
    let value_type: Option<String> = sqlx::query_scalar(
        "SELECT CAST(DATA_TYPE AS CHAR CHARACTER SET utf8mb4) FROM information_schema.COLUMNS \
         WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'meritve' AND COLUMN_NAME = 'vrednost'",
    )
    .fetch_optional(pool)
    .await
    .map_err(|_| String::from("Sheme baze ni mogoče preveriti."))?;

    if value_type.as_deref() == Some("varchar") {
        let invalid_values: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM meritve WHERE \
             vrednost NOT REGEXP '^-?[0-9]+([.][0-9]+)?$' \
             OR CHAR_LENGTH(TRIM(LEADING '0' FROM SUBSTRING_INDEX(TRIM(LEADING '-' FROM vrednost), '.', 1))) > 20 \
             OR (INSTR(vrednost, '.') > 0 AND CHAR_LENGTH(TRIM(TRAILING '0' FROM SUBSTRING_INDEX(vrednost, '.', -1))) > 20)",
        )
        .fetch_one(pool)
        .await
        .map_err(|_| String::from("Decimalnih vrednosti ni mogoče preveriti."))?;
        let missing_customers: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM merilna_mesta WHERE narocnik IS NULL OR TRIM(narocnik) = ''",
        )
        .fetch_one(pool)
        .await
        .map_err(|_| String::from("Naročnikov ni mogoče preveriti."))?;
        let orphan_measurements: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM meritve v LEFT JOIN merilna_mesta m \
             ON m.id = v.merilno_mesto_id WHERE m.id IS NULL",
        )
        .fetch_one(pool)
        .await
        .map_err(|_| String::from("Povezav meritev ni mogoče preveriti."))?;
        let orphan_imports: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM uvozi u LEFT JOIN merilna_mesta m \
             ON m.id = u.merilno_mesto_id WHERE m.id IS NULL",
        )
        .fetch_one(pool)
        .await
        .map_err(|_| String::from("Povezav uvozov ni mogoče preveriti."))?;
        let invalid_periods: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM uvozi WHERE datum_do < datum_od \
             OR (konec IS NOT NULL AND zacetek IS NOT NULL AND konec < zacetek)",
        )
        .fetch_one(pool)
        .await
        .map_err(|_| String::from("Obdobij uvozov ni mogoče preveriti."))?;
        if [
            invalid_values,
            missing_customers,
            orphan_measurements,
            orphan_imports,
            invalid_periods,
        ]
        .iter()
        .any(|count| *count > 0)
        {
            return Err(String::from(
                "Migracija je ustavljena: preveri decimalne vrednosti, naročnike, povezave in obdobja uvozov. Podatki niso bili spremenjeni.",
            ));
        }
    }

    MIGRATOR.run(pool).await.map_err(|_| {
        String::from("Migracija baze ni uspela. MySQL sprememb sheme ne razveljavi kot celote; preveri stanje in varnostno kopijo pred ponovitvijo.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::{ConnectOptions, mysql::MySqlConnectOptions};

    #[tokio::test]
    #[ignore = "requires an empty, isolated MySQL database ending in _migration_test"]
    async fn legacy_and_fresh_database_migrations_preserve_data_and_enforce_constraints() {
        let url = std::env::var("BESOLAR_MIGRATION_TEST_URL").expect("isolated test database URL");
        let options: MySqlConnectOptions = url.parse().expect("valid test database URL");
        assert!(
            options
                .get_database()
                .is_some_and(|name| name.ends_with("_migration_test"))
        );
        let pool = MySqlPool::connect_with(options.disable_statement_logging())
            .await
            .unwrap();
        let tables: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE()",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(tables, 0, "test database must be empty");
        sqlx::raw_sql(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/migrations/0001_legacy_baseline.sql"
        )))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::raw_sql(
            "INSERT INTO merilna_mesta(id,usage_point,narocnik) VALUES(1,'qa-1','Podjetje'),(2,'qa-2','podjetje');
             INSERT INTO meritve(id,merilno_mesto_id,reading_type,cas_utc,cas_izvorni,vrednost)
             VALUES(1,1,'qa','2026-11-27','qa','0.12345678901234567890'),(2,2,'qa','2026-11-27','qa','-3.2500');
             INSERT INTO uvozi(merilno_mesto_id,datum_od,datum_do) VALUES(1,'2026-11-27','2026-11-27');",
        ).execute(&pool).await.unwrap();

        for (invalid, restore) in [
            (
                "UPDATE meritve SET vrednost='not-a-number' WHERE id=1",
                "UPDATE meritve SET vrednost='0.12345678901234567890' WHERE id=1",
            ),
            (
                "UPDATE meritve SET vrednost='0.123456789012345678901' WHERE id=1",
                "UPDATE meritve SET vrednost='0.12345678901234567890' WHERE id=1",
            ),
            (
                "UPDATE meritve SET vrednost='100000000000000000000' WHERE id=1",
                "UPDATE meritve SET vrednost='0.12345678901234567890' WHERE id=1",
            ),
            (
                "UPDATE merilna_mesta SET narocnik='' WHERE id=1",
                "UPDATE merilna_mesta SET narocnik='Podjetje' WHERE id=1",
            ),
            (
                "UPDATE meritve SET merilno_mesto_id=999 WHERE id=1",
                "UPDATE meritve SET merilno_mesto_id=1 WHERE id=1",
            ),
            (
                "UPDATE uvozi SET datum_do='2026-11-26'",
                "UPDATE uvozi SET datum_do='2026-11-27'",
            ),
        ] {
            sqlx::query(invalid).execute(&pool).await.unwrap();
            assert!(run(&pool).await.is_err());
            let tables: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE()",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
            assert_eq!(tables, 3, "preflight must not alter the schema");
            sqlx::query(restore).execute(&pool).await.unwrap();
        }
        run(&pool).await.unwrap();
        run(&pool).await.unwrap();
        let customers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM narocniki")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            customers, 2,
            "case-distinct source labels must not be merged"
        );
        let value: sqlx::types::BigDecimal =
            sqlx::query_scalar("SELECT vrednost FROM meritve WHERE id=1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(value.to_plain_string(), "0.12345678901234567890");
        for statement in [
            "DELETE FROM merilna_mesta WHERE id=1",
            "DELETE FROM narocniki WHERE id=(SELECT narocnik_id FROM merilna_mesta WHERE id=1)",
            "UPDATE meritve SET merilno_mesto_id=999 WHERE id=1",
            "UPDATE uvozi SET merilno_mesto_id=999",
            "UPDATE merilna_mesta SET narocnik_id=999 WHERE id=1",
            "UPDATE uvozi SET datum_do='2026-11-26'",
        ] {
            assert!(sqlx::query(statement).execute(&pool).await.is_err());
        }
        sqlx::raw_sql("DROP TABLE electricity_bills; DROP TABLE moj_elektro_file_meters; DROP TABLE moj_elektro_connections; DROP TABLE verifications; DROP TABLE sessions; DROP TABLE accounts; DROP TABLE meritve; DROP TABLE uvozi; DROP TABLE merilna_mesta; DROP TABLE users; DROP TABLE narocniki; DROP TABLE _sqlx_migrations;")
            .execute(&pool).await.unwrap();
        run(&pool).await.unwrap();
        let migrations: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations WHERE success=1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(migrations, MIGRATOR.iter().count() as i64);
        pool.close().await;
    }
}
