CREATE TABLE narocniki (
    id INT UNSIGNED NOT NULL AUTO_INCREMENT,
    naziv VARCHAR(150) NOT NULL,
    izvorna_oznaka VARCHAR(100) COLLATE utf8mb4_0900_bin DEFAULT NULL,
    ustvarjeno TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_narocnik_izvorna_oznaka (izvorna_oznaka),
    CONSTRAINT chk_narocnik_naziv CHECK (CHAR_LENGTH(TRIM(naziv)) > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

INSERT INTO narocniki (naziv, izvorna_oznaka)
SELECT DISTINCT TRIM(narocnik) COLLATE utf8mb4_0900_bin,
    narocnik COLLATE utf8mb4_0900_bin AS izvorna_oznaka
FROM merilna_mesta
ORDER BY izvorna_oznaka;

ALTER TABLE merilna_mesta ADD COLUMN narocnik_id INT UNSIGNED NULL AFTER usage_point;

UPDATE merilna_mesta m
JOIN narocniki n ON n.izvorna_oznaka = m.narocnik COLLATE utf8mb4_0900_bin
SET m.narocnik_id = n.id;

ALTER TABLE merilna_mesta
    MODIFY COLUMN narocnik_id INT UNSIGNED NOT NULL,
    ADD CONSTRAINT fk_mesto_narocnik FOREIGN KEY (narocnik_id)
        REFERENCES narocniki (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    DROP COLUMN narocnik;

ALTER TABLE meritve
    MODIFY COLUMN vrednost DECIMAL(40,20) NOT NULL,
    ADD KEY idx_meritve_mesto_cas (merilno_mesto_id, cas_utc),
    ADD CONSTRAINT fk_meritve_mesto FOREIGN KEY (merilno_mesto_id)
        REFERENCES merilna_mesta (id) ON DELETE RESTRICT ON UPDATE RESTRICT;

ALTER TABLE uvozi
    ADD CONSTRAINT fk_uvozi_mesto FOREIGN KEY (merilno_mesto_id)
        REFERENCES merilna_mesta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    ADD CONSTRAINT chk_uvoz_obdobje CHECK (datum_do >= datum_od),
    ADD CONSTRAINT chk_uvoz_trajanje CHECK (konec IS NULL OR zacetek IS NULL OR konec >= zacetek);
