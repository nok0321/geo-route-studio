use serde::{Deserialize, Serialize};

/// JS から渡される座標
#[derive(Debug, Serialize, Deserialize)]
pub struct JsCoordinate {
    pub latitude: f64,
    pub longitude: f64,
}

/// JS へ返す分割点の詳細
#[derive(Debug, Serialize, Deserialize)]
pub struct JsPointDetail {
    pub latitude: f64,
    pub longitude: f64,
    pub distance_from_prev: f64,
    pub cumulative_distance: f64,
}

/// JS へ返す経路全体の計算結果
#[derive(Debug, Serialize, Deserialize)]
pub struct JsPathResult {
    pub points: Vec<JsPointDetail>,
    pub total_distance: f64,
}

/// Rhumb Line 計算結果（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsRhumbResult {
    /// 等角方位角（度）
    pub bearing_deg: f64,
    /// 等角距離（km）
    pub distance_km: f64,
}

/// 大圏 vs 等角航路の比較結果（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsRouteComparisonResult {
    /// 大圏距離（km）
    pub great_circle_km: f64,
    /// 大圏初期方位角（度）
    pub gc_initial_bearing_deg: f64,
    /// 等角距離（km）
    pub rhumb_km: f64,
    /// 等角方位角（度）
    pub rhumb_bearing_deg: f64,
    /// 超過距離（km）
    pub distance_overhead_km: f64,
    /// 超過率（%）
    pub overhead_percent: f64,
}

/// Vincenty 逆解法の結果（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsVincentyInverseResult {
    /// 測地線距離（メートル）
    pub distance_m: f64,
    /// 初期方位角（度）
    pub azimuth1_deg: f64,
    /// 後方方位角（度）
    pub azimuth2_deg: f64,
}

/// Vincenty 順解法の結果（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsVincentyDirectResult {
    /// 終点緯度
    pub latitude: f64,
    /// 終点経度
    pub longitude: f64,
    /// 後方方位角（度）
    pub final_bearing_deg: f64,
}

/// Haversine と Vincenty の精度比較結果（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsMethodComparisonResult {
    /// Haversine による距離（km）
    pub haversine_km: f64,
    /// Vincenty による距離（km）。収束失敗時は None
    pub vincenty_km: Option<f64>,
    /// 差分（メートル）。収束失敗時は None
    pub difference_m: Option<f64>,
    /// 差分パーセント。収束失敗時は None
    pub difference_percent: Option<f64>,
}

// --- Voronoi 型 ---

/// ボロノイ辺（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsVoronoiEdge {
    pub start_x: f64,
    pub start_y: f64,
    pub end_x: f64,
    pub end_y: f64,
}

/// ボロノイセル（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsVoronoiCell {
    pub site_index: usize,
    pub vertices: Vec<JsCoordinate>,
}

/// ボロノイ結果（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsVoronoiResult {
    pub edges: Vec<JsVoronoiEdge>,
    pub cells: Vec<JsVoronoiCell>,
}

/// ドロネー三角形分割結果（JS 向け）
#[derive(Debug, Serialize, Deserialize)]
pub struct JsDelaunayResult {
    pub triangles: Vec<[usize; 3]>,
}
