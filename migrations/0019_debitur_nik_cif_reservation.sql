ALTER TABLE debitur ADD COLUMN nik CHAR(16);
-- Keep each debtor's real last-updated timestamp: the backfill is not a user edit.
ALTER TABLE debitur DISABLE TRIGGER trg_debitur_updated_at;
UPDATE debitur SET nik = cif;                     -- data lama: cif == NIK
ALTER TABLE debitur ENABLE TRIGGER trg_debitur_updated_at;
ALTER TABLE debitur ALTER COLUMN nik SET NOT NULL;
ALTER TABLE debitur ADD CONSTRAINT debitur_nik_format CHECK (nik ~ '^[0-9]{16}$');
CREATE UNIQUE INDEX debitur_nik_uniq ON debitur(nik);

CREATE TABLE debitur_cif_counter (
    id             SMALLINT PRIMARY KEY DEFAULT 1,
    last_allocated BIGINT NOT NULL DEFAULT 0,
    CONSTRAINT debitur_cif_counter_singleton CHECK (id = 1),
    CONSTRAINT debitur_cif_counter_range
        CHECK (last_allocated BETWEEN 0 AND 9999999999999999)
);
INSERT INTO debitur_cif_counter (id, last_allocated) VALUES (1, 0);

CREATE TABLE debitur_cif_reservation (
    cif         CHAR(16) PRIMARY KEY,
    status      TEXT NOT NULL,
    reserved_by UUID REFERENCES pengguna(id) ON DELETE CASCADE,
    expires_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT debitur_cif_reservation_format CHECK (cif ~ '^[0-9]{16}$'),
    CONSTRAINT debitur_cif_reservation_status CHECK (status IN ('RESERVED','FREE')),
    CONSTRAINT debitur_cif_reservation_state CHECK (
        (status = 'RESERVED' AND reserved_by IS NOT NULL AND expires_at IS NOT NULL)
        OR (status = 'FREE' AND reserved_by IS NULL AND expires_at IS NULL)
    )
);
CREATE INDEX debitur_cif_reservation_free_idx
    ON debitur_cif_reservation(cif) WHERE status = 'FREE';
CREATE INDEX debitur_cif_reservation_owner_idx
    ON debitur_cif_reservation(reserved_by) WHERE status = 'RESERVED';
CREATE TRIGGER trg_debitur_cif_reservation_updated_at
    BEFORE UPDATE ON debitur_cif_reservation FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();
