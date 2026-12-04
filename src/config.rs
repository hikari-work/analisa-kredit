use std::env;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub jwt_secret: Vec<u8>,
    pub bind_addr: String,
    pub app_origins: Vec<String>,
    pub s3_endpoint: String,
    pub s3_region: String,
    pub s3_bucket: String,
    pub s3_access_key: String,
    pub s3_secret_key: String,
    pub bootstrap_admin_username: String,
    pub bootstrap_admin_password: String,
    pub bootstrap_admin_nama: String,
    pub bootstrap_admin_kode_kantor: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let secret = env::var("JWT_SECRET").unwrap_or_default();
        if secret.len() < 32 {
            return Err("JWT_SECRET wajib minimal 32 byte.".into());
        }
        let database_url =
            env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi.".to_string())?;
        Ok(Self {
            database_url,
            jwt_secret: secret.into_bytes(),
            bind_addr: env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into()),
            app_origins: env::var("APP_ORIGINS")
                .unwrap_or_else(|_| "http://localhost:5173,http://localhost:8080".into())
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            s3_endpoint: env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:9000".into()),
            s3_region: env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".into()),
            s3_bucket: env::var("S3_BUCKET").unwrap_or_else(|_| "analisa-kredit".into()),
            s3_access_key: env::var("S3_ACCESS_KEY")
                .map_err(|_| "S3_ACCESS_KEY wajib diisi.".to_string())?,
            s3_secret_key: env::var("S3_SECRET_KEY")
                .map_err(|_| "S3_SECRET_KEY wajib diisi.".to_string())?,
            bootstrap_admin_username: env::var("BOOTSTRAP_ADMIN_USERNAME")
                .unwrap_or_else(|_| "admin".into()),
            bootstrap_admin_password: env::var("BOOTSTRAP_ADMIN_PASSWORD").unwrap_or_default(),
            bootstrap_admin_nama: env::var("BOOTSTRAP_ADMIN_NAMA")
                .unwrap_or_else(|_| "Administrator".into()),
            bootstrap_admin_kode_kantor: env::var("BOOTSTRAP_ADMIN_KODE_KANTOR")
                .unwrap_or_else(|_| "1075".into()),
        })
    }
}
