ALTER TABLE merilna_mesta
    ADD COLUMN owner_user_id VARCHAR(255) COLLATE utf8mb4_0900_as_cs DEFAULT NULL,
    ADD UNIQUE KEY uq_mesto_owner_id (owner_user_id, id),
    ADD CONSTRAINT fk_mesto_owner FOREIGN KEY (owner_user_id)
        REFERENCES users (id) ON DELETE RESTRICT;

CREATE TABLE moj_elektro_connections (
    meter_id INT UNSIGNED NOT NULL,
    user_id VARCHAR(255) COLLATE utf8mb4_0900_as_cs NOT NULL,
    eimm VARCHAR(50) COLLATE utf8mb4_0900_as_cs NOT NULL,
    gsrn VARCHAR(50) COLLATE utf8mb4_0900_as_cs NOT NULL,
    encrypted_token BLOB DEFAULT NULL,
    next_refresh_at DATETIME DEFAULT NULL,
    last_import_id BIGINT UNSIGNED DEFAULT NULL,
    last_success_at DATETIME DEFAULT NULL,
    PRIMARY KEY (meter_id),
    UNIQUE KEY uq_moj_elektro_user_eimm (user_id, eimm),
    KEY idx_moj_elektro_refresh (next_refresh_at),
    CONSTRAINT fk_moj_elektro_meter_owner FOREIGN KEY (user_id, meter_id)
        REFERENCES merilna_mesta (owner_user_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_moj_elektro_last_import FOREIGN KEY (last_import_id)
        REFERENCES uvozi (id) ON DELETE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_as_ci;
ALTER TABLE uvozi ADD COLUMN obdelano_do DATE DEFAULT NULL;
