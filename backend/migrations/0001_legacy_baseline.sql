CREATE TABLE IF NOT EXISTS merilna_mesta (
    id INT UNSIGNED NOT NULL AUTO_INCREMENT,
    usage_point VARCHAR(50) NOT NULL,
    narocnik VARCHAR(100) DEFAULT NULL,
    naziv VARCHAR(150) DEFAULT NULL,
    ustvarjeno TIMESTAMP NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY usage_point (usage_point)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS meritve (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    merilno_mesto_id INT UNSIGNED NOT NULL,
    reading_type VARCHAR(100) NOT NULL,
    cas_utc DATETIME NOT NULL,
    cas_izvorni VARCHAR(40) NOT NULL,
    vrednost VARCHAR(50) NOT NULL,
    reading_qualities JSON DEFAULT NULL,
    uvozeno TIMESTAMP NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY unikatna_meritev (merilno_mesto_id, reading_type, cas_utc)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS uvozi (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    merilno_mesto_id INT UNSIGNED NOT NULL,
    datum_od DATE NOT NULL,
    datum_do DATE NOT NULL,
    zacetek DATETIME DEFAULT CURRENT_TIMESTAMP,
    konec DATETIME DEFAULT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'v_teku',
    stevilo_meritev INT UNSIGNED DEFAULT '0',
    napaka TEXT,
    PRIMARY KEY (id),
    KEY idx_mesto_obdobje (merilno_mesto_id, datum_od, datum_do)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;
