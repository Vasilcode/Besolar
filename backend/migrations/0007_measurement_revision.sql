ALTER TABLE merilna_mesta
    ADD COLUMN measurements_revision BINARY(16) NULL;

UPDATE merilna_mesta
SET measurements_revision = UUID_TO_BIN(UUID());
