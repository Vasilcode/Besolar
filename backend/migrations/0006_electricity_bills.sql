CREATE TABLE electricity_bills (
    id INT UNSIGNED NOT NULL AUTO_INCREMENT,
    user_id VARCHAR(255) COLLATE utf8mb4_0900_as_cs NOT NULL,
    period_start DATE NOT NULL,
    period_end DATE NOT NULL,
    amount_eur DECIMAL(14,2) NOT NULL,
    energy_kwh DECIMAL(30,12) DEFAULT NULL,
    PRIMARY KEY (id),
    KEY idx_electricity_bills_owner_period (user_id, period_end, period_start, amount_eur),
    CONSTRAINT fk_electricity_bills_owner FOREIGN KEY (user_id)
        REFERENCES users (id) ON DELETE CASCADE,
    CONSTRAINT chk_electricity_bills_period CHECK (period_end >= period_start),
    CONSTRAINT chk_electricity_bills_energy CHECK (energy_kwh >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_as_ci;
