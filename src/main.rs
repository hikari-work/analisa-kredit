use std::time::Duration;

use sqlx::postgres::PgPoolOptions;

use analisa_kredit::app;
use analisa_kredit::config::Config;
use analisa_kredit::modules::auth;
use analisa_kredit::shared::storage::Storage;
use analisa_kredit::state::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=warn".into()),
        )
        .init();

    let cfg = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .min_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .idle_timeout(Duration::from_secs(600))
        .max_lifetime(Duration::from_secs(1800))
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    auth::ensure_bootstrap_admin(&pool, &cfg).await?;
    let storage = std::sync::Arc::new(Storage::new(&cfg));
    storage
        .ensure_bucket()
        .await
        .map_err(|e| format!("gagal menyiapkan bucket S3: {e}"))?;

    let bind = cfg.bind_addr.clone();
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!("listening on {bind}");
    axum::serve(listener, app::build(AppState::new(pool, cfg, storage))).await?;
    Ok(())
}
