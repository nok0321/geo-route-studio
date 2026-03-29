# 設計書 05: backend クレート（Axum + SurrealDB）

## 概要

Axum 0.8 を使った REST API サーバー。
SurrealDB を embedded (RocksDB) で組み込み、Webサーバーと一体化する。
ビルド成果物の静的ファイル（Svelteフロントエンド）も配信する。

---

## Cargo.toml

```toml
[package]
name = "backend"
version = "0.1.0"
edition = "2021"

[lib]
name = "backend"
path = "src/lib.rs"

[[bin]]
name = "geo_route_studio"
path = "src/main.rs"

[dependencies]
# コアライブラリ（ワークスペースメンバー）
geo_core = { path = "../geo_core", features = ["serde"] }

# Webフレームワーク
axum       = { version = "0.8", features = ["multipart"] }
tokio      = { version = "1",   features = ["full"] }
tower      = "0.5"
tower-http = { version = "0.6", features = ["cors", "fs", "trace"] }

# データベース（kv-surrealkv: 純 Rust 実装、LLVM 不要 / kv-mem: テスト用インメモリ）
surrealdb = { version = "3", features = ["kv-surrealkv", "kv-mem"] }

# シリアライズ
serde      = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

# XML パーサー（GPX / KML インポート・エクスポート）
quick-xml = "0.37"

# HTTP クライアント（外部 API プロキシ用: 標高 / 逆ジオコーディング）
reqwest = { version = "0.12", features = ["json"] }

# トークン生成（共有リンク F09）
rand = "0.8"

# その他
chrono             = { version = "0.4", features = ["serde"] }
tracing            = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
thiserror          = "2"
anyhow             = "1"

[dev-dependencies]
axum-test = "17"   # Axum 統合テスト用
```

---

## ディレクトリ構成

```
crates/backend/src/
├── main.rs          # エントリポイント
├── lib.rs           # ライブラリルート（pub mod 集約）
├── app.rs           # Router 組み立て・AppState 定義
├── config.rs        # 環境変数・設定
├── error.rs         # AppError（IntoResponse 実装）
├── db/
│   ├── mod.rs       # DB接続・スキーマ初期化
│   ├── models.rs    # DbRoute / DbWaypoint / DbRouteWithWaypoints 型定義
│   ├── route.rs     # Route CRUD
│   └── waypoint.rs  # Waypoint CRUD
├── handlers/
│   ├── mod.rs
│   ├── routes.rs    # /routes エンドポイント
│   ├── calculate.rs # /calculate エンドポイント
│   ├── import.rs    # /import/csv, /import/gpx, /import/kml エンドポイント
│   ├── elevation.rs # /elevation エンドポイント（F01）
│   ├── export.rs    # /routes/{id}/export エンドポイント（F07）
│   ├── geocode.rs   # /geocode/reverse エンドポイント（F08）
│   └── share.rs     # /share エンドポイント（F09）
├── models/
│   ├── mod.rs
│   ├── request.rs   # リクエスト型
│   ├── response.rs  # レスポンス型
│   └── convert.rs   # geo_core ↔ DB型の変換
└── parsers/
    ├── mod.rs
    ├── gpx.rs       # GPX ファイルパーサー（F07）
    └── kml.rs       # KML ファイルパーサー（F07）
```

---

## main.rs

```rust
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
    // AppState.db は Arc<DbConn> なのでここで Arc で包む
    let state = Arc::new(app::AppState {
        db: Arc::new(database),
    });
    let router = app::create_router(state, &cfg);

    let addr = format!("{}:{}", cfg.host, cfg.port);
    tracing::info!("Listening on http://{addr}");

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, router).await?;
    Ok(())
}
```

---

## config.rs

```rust
pub struct Config {
    pub host: String,
    pub port: u16,
    pub db_path: String,
    pub static_dir: String,
    /// 許可する CORS オリジン一覧（カンマ区切り）。
    /// 本番環境では `CORS_ORIGINS=https://example.com` のように必ず設定すること。
    /// 未設定時は開発用として `*`（全許可）にフォールバックするが、本番では使用禁止。
    pub cors_origins: Vec<String>,
}

impl Config {
    pub fn from_env() -> Self {
        let cors_origins = std::env::var("CORS_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        Self {
            host:       std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port:       std::env::var("PORT")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(3000),
            db_path:    std::env::var("DB_PATH").unwrap_or_else(|_| "./data/db".into()),
            static_dir: std::env::var("STATIC_DIR").unwrap_or_else(|_| "./dist".into()),
            cors_origins,
        }
    }
}
```

---

## app.rs（AppState・Router）

```rust
use std::sync::Arc;
use axum::{Router, routing::{get, post}, Json};
use serde_json::json;
use tower_http::{cors::CorsLayer, services::ServeDir, trace::TraceLayer};

use crate::{db::DbConn, handlers::{calculate, elevation, export, geocode, import, routes, share}};

/// DB 接続型（any::Any で mem:// / surrealkv:// 両方対応）
/// ※ RocksDb 型は使用しない（LLVM 依存のため）
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<DbConn>,
}

/// GET /api/health — ヘルスチェック
async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

pub fn create_router(state: Arc<AppState>, config: &crate::config::Config) -> Router {
    let api = Router::new()
        // ヘルスチェック
        .route("/health", get(health))
        // Route CRUD
        .route("/routes",      get(routes::list).post(routes::create))
        .route("/routes/{id}", get(routes::get_one)
                               .patch(routes::update_meta)
                               .delete(routes::delete))
        .route("/routes/{id}/waypoints", post(routes::recalculate_waypoints))
        .route("/routes/{id}/export", get(export::export_route))
        // 計算のみ（保存なし）
        .route("/calculate", post(calculate::calculate_only))
        // インポート
        .route("/import/csv", post(import::import_csv))
        .route("/import/gpx", post(import::import_gpx))
        .route("/import/kml", post(import::import_kml))
        // 標高プロキシ（F01）
        .route("/elevation", get(elevation::get_elevation))
        // 逆ジオコーディング（F08）
        .route("/geocode/reverse", get(geocode::reverse_geocode))
        // 共有リンク（F09）
        .route("/share",         post(share::create_share))
        .route("/share/{token}", get(share::get_share))
        .with_state(state);

    // CORS設定
    // 本番: 環境変数 CORS_ORIGINS にカンマ区切りで許可オリジンを設定
    // 開発時（CORS_ORIGINS 未設定）: 全許可（本番では必ず CORS_ORIGINS を設定すること）
    let cors = if config.cors_origins.is_empty() {
        CorsLayer::new()
            .allow_origin(tower_http::cors::Any)
            .allow_methods([
                axum::http::Method::GET,
                axum::http::Method::POST,
                axum::http::Method::PATCH,
                axum::http::Method::DELETE,
            ])
            .allow_headers(tower_http::cors::Any)
    } else {
        let origins: Vec<_> = config.cors_origins.iter()
            .filter_map(|o| o.parse::<axum::http::HeaderValue>().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                axum::http::Method::GET,
                axum::http::Method::POST,
                axum::http::Method::PATCH,
                axum::http::Method::DELETE,
            ])
            .allow_headers(tower_http::cors::Any)
    };

    Router::new()
        .nest("/api", api)
        // フロントエンド静的ファイル（Svelte ビルド出力）
        // SPA のフォールバックとして index.html を返す
        .fallback_service(ServeDir::new(&config.static_dir))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}
```

---

## error.rs

```rust
use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("not found: {0}")]
    NotFound(String),

    #[error("bad request: {0}")]
    BadRequest(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("unsupported media type: {0}")]
    UnsupportedMediaType(String),

    #[error("database error: {0}")]
    Database(#[from] surrealdb::Error),

    #[error("internal error")]
    Internal(#[from] anyhow::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            AppError::NotFound(msg)             => (StatusCode::NOT_FOUND, msg.clone()),
            AppError::BadRequest(msg)           => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::Validation(msg)           => (StatusCode::UNPROCESSABLE_ENTITY, msg.clone()),
            AppError::UnsupportedMediaType(msg) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, msg.clone()),
            AppError::Database(e)               => {
                tracing::error!("DB error: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal server error".into())
            }
            AppError::Internal(e) => {
                tracing::error!("Internal error: {e:#}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal server error".into())
            }
        };

        (status, Json(json!({ "error": message, "code": status.as_u16() }))).into_response()
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
```

---

## handlers/routes.rs（主要ハンドラ）

```rust
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use std::sync::Arc;
use serde::Deserialize;

use crate::{app::AppState, error::Result, models::{request::*, response::*}};

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default)]
    pub offset: u32,
}
fn default_limit() -> u32 { 20 }

/// GET /api/routes
pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ListQuery>,
) -> Result<Json<ListResponse<RouteSummary>>> {
    let limit = q.limit.min(100);
    let routes = crate::db::route::list(&state.db, limit, q.offset).await?;
    let total  = crate::db::route::count(&state.db).await?;
    Ok(Json(ListResponse { data: routes, total }))
}

/// GET /api/routes/{id}
pub async fn get_one(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<DataResponse<RouteDetail>>> {
    let route = crate::db::route::find_with_waypoints(&state.db, &id)
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("route not found: {id}")))?;
    Ok(Json(DataResponse { data: route }))
}

/// POST /api/routes
pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateRouteRequest>,
) -> Result<(StatusCode, Json<DataResponse<RouteSummary>>)> {
    body.validate()?;

    // geo_core で計算
    let summary = crate::db::route::create_with_waypoints(&state.db, body).await?;
    Ok((StatusCode::CREATED, Json(DataResponse { data: summary })))
}

/// PATCH /api/routes/{id}
pub async fn update_meta(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateRouteRequest>,
) -> Result<Json<DataResponse<RouteMeta>>> {
    let updated = crate::db::route::update_meta(&state.db, &id, body)
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("route not found: {id}")))?;
    Ok(Json(DataResponse { data: updated }))
}

/// DELETE /api/routes/{id}
pub async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    crate::db::route::delete_with_waypoints(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/routes/{id}/waypoints
pub async fn recalculate_waypoints(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<RecalculateRequest>,
) -> Result<Json<DataResponse<WaypointSummary>>> {
    let result = crate::db::route::recalculate_waypoints(&state.db, &id, body.division_km).await?;
    Ok(Json(DataResponse { data: result }))
}
```

---

## handlers/import.rs（CSVインポート）

```rust
use axum::{extract::{Multipart, State}, http::StatusCode, Json};
use std::sync::Arc;

use crate::{app::AppState, error::{AppError, Result}, models::{request::*, response::*}};

/// POST /api/import/csv
pub async fn import_csv(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,  // ← 必ず最後の引数
) -> Result<(StatusCode, Json<DataResponse<RouteSummary>>)> {
    let mut csv_bytes: Option<Vec<u8>> = None;
    let mut name = String::new();
    let mut description: Option<String> = None;
    let mut division_km: f64 = 1.0;
    let mut has_header = true;

    // multipart フィールドを順次処理
    while let Some(field) = multipart.next_field().await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        match field.name() {
            Some("file") => {
                let fname = field.file_name().unwrap_or("").to_string();
                if !fname.ends_with(".csv") {
                    return Err(AppError::UnsupportedMediaType("only CSV files are accepted".into()));
                }
                let data = field.bytes().await
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                if data.len() > 10 * 1024 * 1024 {
                    return Err(AppError::BadRequest("file too large (max 10MB)".into()));
                }
                csv_bytes = Some(data.to_vec());
            }
            Some("name")        => { name = field.text().await.unwrap_or_default(); }
            Some("description") => { description = Some(field.text().await.unwrap_or_default()); }
            Some("division_km") => {
                division_km = field.text().await.unwrap_or_default()
                    .parse().unwrap_or(1.0);
            }
            Some("has_header")  => {
                has_header = field.text().await.unwrap_or_default() != "false";
            }
            _ => {}
        }
    }

    let bytes = csv_bytes.ok_or_else(|| AppError::BadRequest("no CSV file provided".into()))?;
    let csv_text = String::from_utf8(bytes)
        .map_err(|_| AppError::BadRequest("CSV must be UTF-8".into()))?;

    // CSV パース
    let coordinates = parse_csv(&csv_text, has_header)?;

    let req = CreateRouteRequest {
        name: if name.is_empty() { "Imported Route".into() } else { name },
        description,
        division_km,
        coordinates,
    };
    req.validate()?;

    let summary = crate::db::route::create_with_waypoints(&state.db, req).await?;
    Ok((StatusCode::CREATED, Json(DataResponse { data: summary })))
}

fn parse_csv(text: &str, has_header: bool) -> Result<Vec<CoordinateInput>> {
    let mut coords = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i == 0 && has_header { continue; }
        let line = line.trim();
        if line.is_empty() { continue; }

        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 2 {
            tracing::warn!("Skipping invalid CSV line {i}: {line}");
            continue;
        }
        let lat = parts[0].trim().parse::<f64>()
            .map_err(|_| AppError::BadRequest(format!("invalid latitude at line {i}")))?;
        let lon = parts[1].trim().parse::<f64>()
            .map_err(|_| AppError::BadRequest(format!("invalid longitude at line {i}")))?;
        coords.push(CoordinateInput { latitude: lat, longitude: lon });
    }

    if coords.len() < 2 {
        return Err(AppError::BadRequest("CSV must contain at least 2 valid coordinates".into()));
    }
    Ok(coords)
}
```

---

## models/request.rs

```rust
use serde::{Deserialize, Serialize};
use crate::error::{AppError, Result};

#[derive(Debug, Deserialize)]
pub struct CoordinateInput {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Deserialize)]
pub struct CreateRouteRequest {
    pub name: String,
    pub description: Option<String>,
    #[serde(default = "default_division")]
    pub division_km: f64,
    pub coordinates: Vec<CoordinateInput>,
}
fn default_division() -> f64 { 1.0 }

impl CreateRouteRequest {
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() || self.name.len() > 200 {
            return Err(AppError::BadRequest("name must be 1-200 characters".into()));
        }
        if !(0.1..=100.0).contains(&self.division_km) {
            return Err(AppError::BadRequest("division_km must be between 0.1 and 100.0".into()));
        }
        if self.coordinates.len() < 2 {
            return Err(AppError::BadRequest("coordinates must contain at least 2 points".into()));
        }
        if self.coordinates.len() > 500 {
            return Err(AppError::BadRequest("coordinates must not exceed 500 points".into()));
        }
        for c in &self.coordinates {
            if !(-90.0..=90.0).contains(&c.latitude) {
                return Err(AppError::Validation("latitude must be between -90 and 90".into()));
            }
            if !(-180.0..=180.0).contains(&c.longitude) {
                return Err(AppError::Validation("longitude must be between -180 and 180".into()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateRouteRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RecalculateRequest {
    pub division_km: f64,
}

/// POST /api/calculate リクエスト（name 不要）
#[derive(Debug, Deserialize)]
pub struct CalculateRequest {
    #[serde(default = "default_division")]
    pub division_km: f64,
    pub coordinates: Vec<CoordinateInput>,
}

impl CalculateRequest {
    pub fn validate(&self) -> Result<()> {
        if !(0.1..=100.0).contains(&self.division_km) {
            return Err(AppError::BadRequest(
                "division_km must be between 0.1 and 100.0".into(),
            ));
        }
        if self.coordinates.len() < 2 {
            return Err(AppError::BadRequest(
                "coordinates must contain at least 2 points".into(),
            ));
        }
        for c in &self.coordinates {
            if !(-90.0..=90.0).contains(&c.latitude) {
                return Err(AppError::Validation(
                    "latitude must be between -90 and 90".into(),
                ));
            }
            if !(-180.0..=180.0).contains(&c.longitude) {
                return Err(AppError::Validation(
                    "longitude must be between -180 and 180".into(),
                ));
            }
        }
        Ok(())
    }
}
```

---

## models/response.rs

```rust
use serde::Serialize;

#[derive(Serialize)]
pub struct DataResponse<T: Serialize> {
    pub data: T,
}

#[derive(Serialize)]
pub struct ListResponse<T: Serialize> {
    pub data: Vec<T>,
    pub total: u64,
}

#[derive(Serialize)]
pub struct RouteSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub segment_count: i64,
    pub division_km: f64,
    pub waypoint_count: usize,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct RouteDetail {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub division_km: f64,
    pub segment_count: i64,
    pub input_coordinates: Vec<(f64, f64)>,
    pub path: Option<serde_json::Value>,
    pub waypoints: Vec<WaypointResponse>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct WaypointResponse {
    pub seq: i64,
    pub latitude: f64,
    pub longitude: f64,
    pub distance_from_prev: f64,
    pub cumulative_distance: f64,
}

#[derive(Serialize)]
pub struct RouteMeta {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct WaypointSummary {
    pub waypoint_count: usize,
    pub total_distance_km: f64,
    pub division_km: f64,
}

/// POST /calculate レスポンス（保存なし）
#[derive(Serialize)]
pub struct CalculateResponse {
    pub total_distance_km: f64,
    pub segment_count: i64,
    pub waypoints: Vec<WaypointResponse>,
}
```

---

## db/models.rs（DBレイヤー型定義）

DB から取得した生のレコードを表す型。API レスポンス型（`models/response.rs`）とは別に定義し、変換は `models/convert.rs` で行う。

```rust
use serde::{Deserialize, Serialize};

/// SurrealDB の route テーブルから取得したレコード
///
/// SurrealDB 3.x の ID・日時フィールドは形式が可変（文字列 or オブジェクト）
/// なため、`serde_json::Value` で受け取る。
/// 変換は各モデルのメソッド（`id_str()`, `created_at_str()` 等）で行う。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbRoute {
    /// "route:xxxx" 形式の文字列、またはオブジェクト形式
    pub id: serde_json::Value,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub division_km: f64,
    pub segment_count: i64,
    /// GeoJSON LineString
    pub path: Option<serde_json::Value>,
    /// GeoJSON Point 配列 [[lon, lat], ...]
    pub input_coordinates: Vec<serde_json::Value>,
    pub created_at: serde_json::Value,
    pub updated_at: serde_json::Value,
}

/// SurrealDB の waypoint テーブルから取得したレコード
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbWaypoint {
    pub id: serde_json::Value,
    pub route: serde_json::Value,
    /// GeoJSON Point {"type":"Point","coordinates":[longitude, latitude]}
    pub location: serde_json::Value,
    pub seq: i64,
    pub distance_from_prev: f64,
    pub cumulative_distance: f64,
}
```

---

## db/route.rs（DB操作）

```rust
use geo_core::{calculate_point_details, divide_path, Coordinate};

use crate::{
    db::{models::DbRoute, DbConn},
    error::{AppError, Result},
    models::{
        convert::{to_geojson_coord_array, to_geojson_point_value},
        request::CreateRouteRequest,
        response::*,
    },
};

pub async fn create_with_waypoints(db: &DbConn, req: CreateRouteRequest) -> Result<RouteSummary> {
    // geo_core で全分割点計算
    let input_coords: Vec<Coordinate> = req.coordinates
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    let all_points = build_path_points(&input_coords, req.division_km);
    let details = calculate_point_details(&all_points);

    // LineString 生成（GeoJSON: [longitude, latitude] 順、convert.rs で一元管理）
    let line_coords: Vec<[f64; 2]> = all_points.iter()
        .map(to_geojson_coord_array)
        .collect();
    let path = serde_json::json!({
        "type": "LineString",
        "coordinates": line_coords,
    });

    // input_coordinates を GeoJSON Point 配列として保存（convert.rs で一元管理）
    let input_geojson: Vec<serde_json::Value> = req.coordinates.iter()
        .map(|c| to_geojson_point_value(&Coordinate::new(c.latitude, c.longitude)))
        .collect();

    let segment_count = (req.coordinates.len() - 1) as i64;
    let now = chrono::Utc::now().to_rfc3339();

    // Route 挿入（SCHEMALESS なので created_at / updated_at を明示的に設定）
    let route_val: Option<serde_json::Value> = db.create("route").content(serde_json::json!({
        "name": req.name,
        "description": req.description,
        "total_distance_km": details.total_distance,
        "division_km": req.division_km,
        "segment_count": segment_count,
        "input_coordinates": input_geojson,
        "path": path,
        "created_at": now,
        "updated_at": now,
    })).await?;

    let route: DbRoute = serde_json::from_value(
        route_val.ok_or_else(|| AppError::Internal(anyhow::anyhow!("Failed to create route")))?,
    ).map_err(|e| AppError::Internal(anyhow::anyhow!("Route deserialization failed: {e}")))?;

    // Waypoint を1件ずつ挿入
    insert_waypoints(db, &route, &details.points).await?;

    let id = route.id_str();
    let created_at = route.created_at_str();

    Ok(RouteSummary {
        id,
        name: req.name,
        description: req.description,
        total_distance_km: details.total_distance,
        segment_count,
        division_km: req.division_km,
        waypoint_count: details.points.len(),
        created_at,
    })
}

/// 2点間分割の共通ヘルパー
fn build_path_points(input: &[Coordinate], division_km: f64) -> Vec<Coordinate> {
    let mut all: Vec<Coordinate> = Vec::new();
    for window in input.windows(2) {
        let mut seg = divide_path(&window[0], &window[1], division_km);
        if !all.is_empty() { seg.remove(0); }
        all.extend(seg);
    }
    all
}

/// Waypoint を1件ずつ挿入するヘルパー（座標変換は convert.rs で一元管理）
async fn insert_waypoints(
    db: &DbConn,
    route: &DbRoute,
    points: &[geo_core::PointDetail],
) -> Result<()> {
    for (i, p) in points.iter().enumerate() {
        let _: Option<serde_json::Value> = db.create("waypoint").content(serde_json::json!({
            "route": route.id,
            "location": to_geojson_point_value(&p.coordinate),
            "seq": i as i64,
            "distance_from_prev": p.distance_from_prev,
            "cumulative_distance": p.cumulative_distance,
        })).await?;
    }
    Ok(())
}
```

---

## テスト方針

```rust
// tests/routes_test.rs
use axum_test::TestServer;

#[tokio::test]
async fn test_create_route() {
    let db = crate::db::connect_mem().await.unwrap();
    let state = Arc::new(AppState { db });
    let app = create_router(state, &Config::default());
    let server = TestServer::new(app).unwrap();

    let res = server.post("/api/routes")
        .json(&serde_json::json!({
            "name": "Test Route",
            "division_km": 10.0,
            "coordinates": [
                { "latitude": 35.6762, "longitude": 139.6503 },
                { "latitude": 34.6937, "longitude": 135.5023 }
            ]
        }))
        .await;

    res.assert_status_created();
    let body: serde_json::Value = res.json();
    assert!(body["data"]["total_distance_km"].as_f64().unwrap() > 0.0);
}
```
