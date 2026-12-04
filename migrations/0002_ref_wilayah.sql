CREATE TABLE ref_provinsi (
  kode TEXT PRIMARY KEY,
  nama TEXT NOT NULL
);

CREATE TABLE ref_kabupaten (
  kode          TEXT PRIMARY KEY,
  kode_provinsi TEXT NOT NULL REFERENCES ref_provinsi(kode) ON DELETE RESTRICT,
  nama          TEXT NOT NULL
);

CREATE TABLE ref_kecamatan (
  kode           TEXT PRIMARY KEY,
  kode_kabupaten TEXT NOT NULL REFERENCES ref_kabupaten(kode) ON DELETE RESTRICT,
  nama           TEXT NOT NULL
);

CREATE TABLE ref_desa (
  kode            TEXT PRIMARY KEY,
  kode_kecamatan  TEXT NOT NULL REFERENCES ref_kecamatan(kode) ON DELETE RESTRICT,
  nama            TEXT NOT NULL
);

CREATE INDEX ref_kabupaten_prov_idx ON ref_kabupaten(kode_provinsi);
CREATE INDEX ref_kecamatan_kab_idx  ON ref_kecamatan(kode_kabupaten);
CREATE INDEX ref_desa_kec_idx       ON ref_desa(kode_kecamatan);
CREATE INDEX ref_desa_nama_trgm
  ON ref_desa USING gin (lower(f_unaccent(nama)) gin_trgm_ops);
CREATE INDEX ref_kecamatan_nama_trgm
  ON ref_kecamatan USING gin (lower(f_unaccent(nama)) gin_trgm_ops);


