CREATE TABLE moj_elektro_file_meters (
    meter_id INT UNSIGNED NOT NULL,
    user_id VARCHAR(255) COLLATE utf8mb4_0900_as_cs NOT NULL,
    eimm VARCHAR(50) COLLATE utf8mb4_0900_as_cs NOT NULL,
    gsrn VARCHAR(50) COLLATE utf8mb4_0900_as_cs NOT NULL,
    PRIMARY KEY (meter_id),
    UNIQUE KEY uq_moj_elektro_file_owner_eimm (user_id, eimm),
    CONSTRAINT fk_moj_elektro_file_owner FOREIGN KEY (user_id, meter_id)
        REFERENCES merilna_mesta (owner_user_id, id) ON DELETE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_as_ci;
