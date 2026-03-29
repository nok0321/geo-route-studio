use std::sync::Arc;

use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};

use crate::{app::AppState, error::AppError};

// ---------------------------------------------------------------------------
// リクエスト / レスポンス型
// ---------------------------------------------------------------------------

/// POST /api/routing リクエスト
#[derive(Debug, Deserialize)]
pub struct RoutingRequest {
    /// 座標リスト（[latitude, longitude] 順 — API 共通規約）
    pub coordinates: Vec<[f64; 2]>,
    /// 移動手段
    pub profile: RoutingProfile,
}

/// 移動手段
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum RoutingProfile {
    Car,
    Foot,
}

impl RoutingProfile {
    /// OSRM API のプロファイル文字列
    fn as_osrm_str(self) -> &'static str {
        match self {
            Self::Car => "car",
            Self::Foot => "foot",
        }
    }
}

/// POST /api/routing レスポンス
#[derive(Debug, Serialize)]
pub struct RoutingResponse {
    /// 最短ルートのジオメトリ（[longitude, latitude][] — GeoJSON 順）
    pub geometry: Vec<[f64; 2]>,
    /// 最短ルートの総距離（m）
    pub distance_m: f64,
    /// 最短ルートの総所要時間（秒）
    pub duration_s: f64,
    /// 区間情報
    pub legs: Vec<RoutingLeg>,
    /// 代替ルート（最短以外、最大2件）
    pub alternatives: Vec<AlternativeRoute>,
}

/// 代替ルート情報
#[derive(Debug, Serialize)]
pub struct AlternativeRoute {
    /// ジオメトリ（[longitude, latitude][] — GeoJSON 順）
    pub geometry: Vec<[f64; 2]>,
    /// 総距離（m）
    pub distance_m: f64,
    /// 総所要時間（秒）
    pub duration_s: f64,
}

#[derive(Debug, Serialize)]
pub struct RoutingLeg {
    pub distance_m: f64,
    pub duration_s: f64,
    pub steps: Vec<RoutingStep>,
}

#[derive(Debug, Serialize)]
pub struct RoutingStep {
    pub name: String,
    pub distance_m: f64,
    pub duration_s: f64,
    pub maneuver_type: String,
}

// ---------------------------------------------------------------------------
// OSRM 内部型
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct OsrmResponse {
    code: String,
    routes: Vec<OsrmRoute>,
}

#[derive(Debug, Deserialize)]
struct OsrmRoute {
    distance: f64,
    duration: f64,
    geometry: OsrmGeometry,
    legs: Vec<OsrmLeg>,
}

#[derive(Debug, Deserialize)]
struct OsrmGeometry {
    coordinates: Vec<[f64; 2]>,
}

#[derive(Debug, Deserialize)]
struct OsrmLeg {
    distance: f64,
    duration: f64,
    steps: Vec<OsrmStep>,
}

#[derive(Debug, Deserialize)]
struct OsrmStep {
    name: String,
    distance: f64,
    duration: f64,
    maneuver: OsrmManeuver,
}

#[derive(Debug, Deserialize)]
struct OsrmManeuver {
    r#type: String,
}

// ---------------------------------------------------------------------------
// ハンドラ
// ---------------------------------------------------------------------------

/// POST /api/routing — OSRM プロキシ
pub async fn route(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RoutingRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    // 1. バリデーション
    if req.coordinates.len() < 2 {
        return Err(AppError::BadRequest("2点以上の座標が必要です".into()));
    }

    // 2. OSRM 用座標文字列を構築
    //    入力: [latitude, longitude] → OSRM: longitude,latitude
    let coords_str: String = req
        .coordinates
        .iter()
        .map(|c| format!("{},{}", c[1], c[0])) // lon,lat
        .collect::<Vec<_>>()
        .join(";");

    // 3. プロファイル別 OSRM サーバー URL を選択
    let profile = req.profile.as_osrm_str();
    let base_url = match req.profile {
        RoutingProfile::Car => &state.config.osrm_car_url,
        RoutingProfile::Foot => &state.config.osrm_foot_url,
    };
    let url = format!(
        "{}/route/v1/{}/{}?overview=full&geometries=geojson&steps=true&annotations=distance,duration&alternatives=3",
        base_url, profile, coords_str
    );

    // 4. OSRM API 呼び出し
    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "GeoRouteStudio/1.0")
        .send()
        .await
        .map_err(|e| {
            AppError::Internal(anyhow::anyhow!(
                "ルーティングサーバーに接続できません: {}",
                e
            ))
        })?;

    if !response.status().is_success() {
        let status = response.status();
        return Err(AppError::Internal(anyhow::anyhow!(
            "OSRM returned status: {}",
            status
        )));
    }

    // 5. OSRM レスポンスをパース
    let osrm: OsrmResponse = response.json().await.map_err(|e| {
        AppError::Internal(anyhow::anyhow!(
            "ルーティング結果の解析に失敗しました: {}",
            e
        ))
    })?;

    if osrm.code != "Ok" || osrm.routes.is_empty() {
        return Err(AppError::BadRequest("ルートが見つかりません".into()));
    }

    // 6. 最短ルート（index 0）と代替ルートに分割
    let main_route = &osrm.routes[0];

    let legs: Vec<RoutingLeg> = main_route
        .legs
        .iter()
        .map(|leg| RoutingLeg {
            distance_m: leg.distance,
            duration_s: leg.duration,
            steps: leg
                .steps
                .iter()
                .map(|step| RoutingStep {
                    name: step.name.clone(),
                    distance_m: step.distance,
                    duration_s: step.duration,
                    maneuver_type: step.maneuver.r#type.clone(),
                })
                .collect(),
        })
        .collect();

    let alternatives: Vec<AlternativeRoute> = osrm
        .routes
        .iter()
        .skip(1) // index 0 は最短ルートなのでスキップ
        .map(|r| AlternativeRoute {
            geometry: r.geometry.coordinates.clone(),
            distance_m: r.distance,
            duration_s: r.duration,
        })
        .collect();

    let result = RoutingResponse {
        geometry: main_route.geometry.coordinates.clone(),
        distance_m: main_route.distance,
        duration_s: main_route.duration,
        legs,
        alternatives,
    };

    Ok(Json(serde_json::json!({ "data": result })))
}
