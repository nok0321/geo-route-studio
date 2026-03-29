use serde::Serialize;

/// 単一データラッパー
#[derive(Serialize)]
pub struct DataResponse<T: Serialize> {
    pub data: T,
}

/// 一覧データラッパー（total を含む）
#[derive(Serialize)]
pub struct ListResponse<T: Serialize> {
    pub data: Vec<T>,
    pub total: u64,
}

/// 経路サマリー（一覧・作成レスポンス用）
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

/// 経路詳細（waypoint 込み）
#[derive(Serialize)]
pub struct RouteDetail {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub division_km: f64,
    pub segment_count: i64,
    /// [(lon, lat), ...] — GeoJSON 標準の [longitude, latitude] 順
    pub input_coordinates: Vec<(f64, f64)>,
    pub path: Option<serde_json::Value>,
    pub waypoints: Vec<WaypointResponse>,
    pub created_at: String,
    pub updated_at: String,
}

/// Waypoint レスポンス
#[derive(Serialize)]
pub struct WaypointResponse {
    pub seq: i64,
    pub latitude: f64,
    pub longitude: f64,
    pub distance_from_prev: f64,
    pub cumulative_distance: f64,
}

/// 経路メタ情報（PATCH レスポンス用）
#[derive(Serialize)]
pub struct RouteMeta {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub updated_at: String,
}

/// Waypoint 再計算サマリー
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
