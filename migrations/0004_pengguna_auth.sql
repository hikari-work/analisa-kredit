CREATE TABLE pengguna (
  id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  username             CITEXT NOT NULL UNIQUE,
  password_hash        TEXT NOT NULL,
  nama                 TEXT NOT NULL,
  email                CITEXT,
  no_hp                TEXT,
  role                 TEXT NOT NULL CHECK (role IN (
                         'ADMIN','AO','ANALIS','KOMITE','KEPALA_CABANG','KEPALA_WILAYAH',
                         'DIREKTUR_BISNIS','DIREKTUR_UTAMA','AUDITOR')),
  kode_kantor          TEXT NOT NULL REFERENCES ref_kantor(kode) ON DELETE RESTRICT,
  kode_wilayah         TEXT,
  aktif                BOOLEAN NOT NULL DEFAULT true,
  must_change_password BOOLEAN NOT NULL DEFAULT true,
  failed_attempts      SMALLINT NOT NULL DEFAULT 0,
  locked_until         TIMESTAMPTZ,
  reset_token_hash     BYTEA,
  reset_token_expires_at TIMESTAMPTZ,
  created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
  deleted_at           TIMESTAMPTZ,
  CONSTRAINT pengguna_username_format CHECK (username ~ '^[A-Za-z0-9_.-]{3,32}$'),
  CONSTRAINT pengguna_email_format
    CHECK (email IS NULL OR email ~ '^[^@[:space:]]+@[^@[:space:]]+\.[^@[:space:]]+$'),
  CONSTRAINT pengguna_no_hp_format
    CHECK (no_hp IS NULL OR no_hp ~ '^[0-9+]{8,15}$')
);
CREATE INDEX pengguna_kantor_idx ON pengguna(kode_kantor) WHERE deleted_at IS NULL;
CREATE INDEX pengguna_role_idx   ON pengguna(role) WHERE aktif AND deleted_at IS NULL;

CREATE TRIGGER trg_pengguna_updated_at
BEFORE UPDATE ON pengguna FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE refresh_token (
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  pengguna_id UUID NOT NULL REFERENCES pengguna(id) ON DELETE CASCADE,
  family_id   UUID NOT NULL,
  token_hash  BYTEA NOT NULL UNIQUE,
  issued_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  expires_at  TIMESTAMPTZ NOT NULL,
  revoked_at  TIMESTAMPTZ,
  replaced_by UUID REFERENCES refresh_token(id) ON DELETE SET NULL,
  ip          INET,
  user_agent  TEXT,
  CONSTRAINT refresh_expiry CHECK (expires_at > issued_at)
);
CREATE INDEX refresh_token_pengguna_idx ON refresh_token(pengguna_id) WHERE revoked_at IS NULL;
CREATE INDEX refresh_token_family_idx   ON refresh_token(family_id) WHERE revoked_at IS NULL;

CREATE TABLE audit_log (
  id          BIGSERIAL PRIMARY KEY,
  aktor_id    UUID REFERENCES pengguna(id) ON DELETE SET NULL,
  aktor       TEXT NOT NULL,
  aksi        TEXT NOT NULL,
  entitas     TEXT NOT NULL,
  entitas_id  TEXT,
  perubahan   JSONB,
  ip          INET,
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_entitas_idx ON audit_log(entitas, entitas_id, created_at DESC);
CREATE INDEX audit_log_created_idx ON audit_log(created_at DESC);
CREATE INDEX audit_log_aktor_idx   ON audit_log(aktor_id, created_at DESC);
