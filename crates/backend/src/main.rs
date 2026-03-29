use backend::{app, config, db};
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // ロギング初期化
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // 設定読み込み
    let cfg = config::Config::from_env();

    // DB 接続・マイグレーション
    let database = db::connect(&cfg.db_path).await?;
    db::migrate(&database).await?;

    // アプリ起動
    let state = Arc::new(app::AppState {
        db: Arc::new(database),
        config: cfg.clone(),
    });
    let router = app::create_router(state, &cfg);

    let addr = format!("{}:{}", cfg.host, cfg.port);
    tracing::info!("Listening on http://{addr}");

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    tracing::info!("Server stopped");
    Ok(())
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("failed to listen for ctrl_c");
    tracing::info!("Shutdown signal received");
}
