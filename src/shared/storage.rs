use aws_sdk_s3::Client;
use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
use aws_sdk_s3::primitives::ByteStream;

use crate::config::Config;
use crate::error::{ApiError, ApiResult};

pub struct Storage {
    client: Client,
    bucket: String,
}

impl Storage {
    pub fn new(cfg: &Config) -> Self {
        let creds = Credentials::new(
            cfg.s3_access_key.clone(),
            cfg.s3_secret_key.clone(),
            None,
            None,
            "static",
        );
        let conf = aws_sdk_s3::Config::builder()
            .endpoint_url(&cfg.s3_endpoint)
            .region(Region::new(cfg.s3_region.clone()))
            .credentials_provider(creds)
            .force_path_style(true)
            .behavior_version(BehaviorVersion::latest())
            .build();
        Self {
            client: Client::from_conf(conf),
            bucket: cfg.s3_bucket.clone(),
        }
    }

    pub async fn ensure_bucket(&self) -> Result<(), String> {
        match self
            .client
            .create_bucket()
            .bucket(&self.bucket)
            .send()
            .await
        {
            Ok(_) => Ok(()),
            Err(e) => {
                let code = e
                    .as_service_error()
                    .and_then(|s| s.meta().code())
                    .unwrap_or_default();
                if code == "BucketAlreadyOwnedByYou" || code == "BucketAlreadyExists" {
                    Ok(())
                } else {
                    Err(e.to_string())
                }
            }
        }
    }

    pub async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> ApiResult<()> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .body(ByteStream::from(bytes))
            .send()
            .await
            .map_err(|e| {
                tracing::error!(error = %e, key, "s3 put gagal");
                ApiError::internal("Kesalahan penyimpanan.")
            })?;
        Ok(())
    }

    pub async fn get(&self, key: &str) -> ApiResult<Vec<u8>> {
        let out = match self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            Ok(v) => v,
            Err(e) => {
                if e.as_service_error().is_some_and(|s| s.is_no_such_key()) {
                    return Err(ApiError::not_found("Berkas tidak ditemukan."));
                }
                tracing::error!(error = %e, key, "s3 get gagal");
                return Err(ApiError::internal("Kesalahan penyimpanan."));
            }
        };
        let data = out
            .body
            .collect()
            .await
            .map_err(|e| {
                tracing::error!(error = %e, key, "s3 baca body gagal");
                ApiError::internal("Kesalahan penyimpanan.")
            })?
            .into_bytes()
            .to_vec();
        Ok(data)
    }

    pub async fn delete(&self, key: &str) {
        if let Err(e) = self
            .client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            tracing::warn!(error = %e, key, "s3 delete gagal");
        }
    }
}
