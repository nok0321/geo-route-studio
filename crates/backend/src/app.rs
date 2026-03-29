use std::sync::Arc;

use axum::{routing::{get, post}, Json, Router};
use serde_json::json;
use tower_http::{cors::CorsLayer, services::ServeDir, trace::TraceLayer};

use crate::{
    db::DbConn,
    handlers::{calculate, export, geocode, import, routes, routing, share},
};

/// アプリケーション共有状態
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<DbConn>,
    pub config: crate::config::Config,
}

/// GET /api/health — ヘルスチェック（F11 PWA のオフライン接続性チェック用）
async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

/// Router を組み立てて返す
pub fn create_router(state: Arc<AppState>, config: &crate::config::Config) -> Router {
    let api = Router::new()
        // ヘルスチェック
        .route("/health", get(health))
        // Route CRUD
        .route("/routes", get(routes::list).post(routes::create))
        .route(
            "/routes/{id}",
            get(routes::get_one)
                .patch(routes::update_meta)
                .delete(routes::delete),
        )
        .route(
            "/routes/{id}/waypoints",
            post(routes::recalculate_waypoints),
        )
        // 計算のみ（保存なし）
        .route("/calculate", post(calculate::calculate_only))
        // 逆ジオコーディング
        .route("/geocode/reverse", get(geocode::reverse_geocode))
        // CSV インポート
        .route("/import/csv", post(import::import_csv))
        // GPX / KML インポート
        .route("/import/gpx", post(import::import_gpx))
        .route("/import/kml", post(import::import_kml))
        // エクスポート
        .route("/routes/{id}/export", get(export::export_route))
        // 共有リンク
        .route("/share", post(share::create_share))
        .route("/share/{token}", get(share::get_share))
        // 道路ルーティング
        .route("/routing", post(routing::route))
        .with_state(state);

    // CORS 設定
    // 本番: 環境変数 CORS_ORIGINS にカンマ区切りで許可オリジンを設定
    // 開発（CORS_ORIGINS 未設定）: 全許可（本番では必ず CORS_ORIGINS を設定すること）
    let allowed_methods = [
        axum::http::Method::GET,
        axum::http::Method::POST,
        axum::http::Method::PATCH,
        axum::http::Method::DELETE,
    ];
    let cors = if config.cors_origins.is_empty() {
        CorsLayer::new()
            .allow_origin(tower_http::cors::Any)
            .allow_methods(allowed_methods)
            .allow_headers(tower_http::cors::Any)
    } else {
        let origins: Vec<axum::http::HeaderValue> = config
            .cors_origins
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods(allowed_methods)
            .allow_headers(tower_http::cors::Any)
    };

    Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new(&config.static_dir))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}
