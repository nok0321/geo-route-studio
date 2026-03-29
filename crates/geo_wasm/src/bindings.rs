use wasm_bindgen::prelude::*;

use geo_core::{
    calculate_bearing, calculate_distance, calculate_point_details,
    calculate_point_details_with_method, divide_path, divide_path_with_method, rhumb, vincenty,
    voronoi, Coordinate, DistanceMethod,
};

use crate::types::{
    JsCoordinate, JsDelaunayResult, JsMethodComparisonResult, JsPathResult, JsPointDetail,
    JsRhumbResult, JsRouteComparisonResult, JsVincentyDirectResult, JsVincentyInverseResult,
    JsVoronoiCell, JsVoronoiEdge, JsVoronoiResult,
};

/// 2点間の距離を計算（km）
///
/// # JS呼び出し例
/// ```js
/// const dist = geoWasm.distance(35.6762, 139.6503, 34.6937, 135.5023);
/// ```
#[wasm_bindgen]
pub fn distance(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    calculate_distance(&p1, &p2)
}

/// 2点間の方位角を計算（度、真北=0）
///
/// # JS呼び出し例
/// ```js
/// const bearing = geoWasm.bearing(35.6762, 139.6503, 34.6937, 135.5023);
/// ```
#[wasm_bindgen]
pub fn bearing(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let start = Coordinate::new(lat1, lon1);
    let end = Coordinate::new(lat2, lon2);
    calculate_bearing(&start, &end)
}

/// 2点間を指定距離(km)で分割し、全点の詳細を返す
///
/// # JS呼び出し例
/// ```js
/// const result = geoWasm.divide_and_calculate(
///   35.6762, 139.6503, 34.6937, 135.5023, 10.0
/// );
/// ```
#[wasm_bindgen]
pub fn divide_and_calculate(
    start_lat: f64,
    start_lon: f64,
    end_lat: f64,
    end_lon: f64,
    division_km: f64,
) -> Result<JsValue, JsValue> {
    if division_km <= 0.0 {
        return Err(JsValue::from_str("division_km must be greater than 0"));
    }
    let start = Coordinate::new(start_lat, start_lon);
    let end = Coordinate::new(end_lat, end_lon);

    let points = divide_path(&start, &end, division_km);
    let details = calculate_point_details(&points);

    let js_result = to_js_path_result(&details);
    serde_wasm_bindgen::to_value(&js_result).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// 複数座標リストから各点の詳細を計算
///
/// # JS呼び出し例
/// ```js
/// const coords = [{latitude:35.6, longitude:139.6}, {latitude:34.6, longitude:135.5}];
/// const result = geoWasm.calculate_route(JSON.stringify(coords), 5.0);
/// ```
#[wasm_bindgen]
pub fn calculate_route(coords_json: &str, division_km: f64) -> Result<JsValue, JsValue> {
    let js_coords: Vec<JsCoordinate> = serde_json::from_str(coords_json)
        .map_err(|e| JsValue::from_str(&format!("invalid coords: {e}")))?;

    if js_coords.len() < 2 {
        return Err(JsValue::from_str("At least 2 coordinates required"));
    }

    let coords: Vec<Coordinate> = js_coords
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    let all_points = build_route_points(&coords, division_km, DistanceMethod::Haversine);
    let details = calculate_point_details(&all_points);
    let js_result = to_js_path_result(&details);

    serde_wasm_bindgen::to_value(&js_result).map_err(|e| JsValue::from_str(&e.to_string()))
}

// --- Vincenty バインディング ---

/// Vincenty 逆解法: 2点間の測地線距離と方位角を計算
///
/// 収束失敗時は `null` を返す。
#[wasm_bindgen]
pub fn vincenty_distance(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> JsValue {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    match vincenty::inverse(&p1, &p2) {
        Ok(result) => {
            let js = JsVincentyInverseResult {
                distance_m: result.distance_m,
                azimuth1_deg: result.azimuth1_deg,
                azimuth2_deg: result.azimuth2_deg,
            };
            serde_wasm_bindgen::to_value(&js).unwrap_or(JsValue::NULL)
        }
        Err(_) => JsValue::NULL,
    }
}

/// Vincenty 順解法: 始点・方位角・距離から終点を計算
#[wasm_bindgen]
pub fn vincenty_destination(lat: f64, lon: f64, bearing_deg: f64, distance_m: f64) -> JsValue {
    let start = Coordinate::new(lat, lon);
    match vincenty::direct(&start, bearing_deg, distance_m) {
        Ok(result) => {
            let js = JsVincentyDirectResult {
                latitude: result.destination.latitude,
                longitude: result.destination.longitude,
                final_bearing_deg: result.final_bearing_deg,
            };
            serde_wasm_bindgen::to_value(&js).unwrap_or(JsValue::NULL)
        }
        Err(_) => JsValue::NULL,
    }
}

/// Haversine と Vincenty の距離を比較する
#[wasm_bindgen]
pub fn compare_distance_methods(
    lat1: f64,
    lon1: f64,
    lat2: f64,
    lon2: f64,
) -> Result<JsValue, JsValue> {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);

    let haversine_km = calculate_distance(&p1, &p2);

    let (vincenty_km, difference_m, difference_percent) = match vincenty::inverse(&p1, &p2) {
        Ok(result) => {
            let v_km = result.distance_m / 1000.0;
            let diff_m = (v_km - haversine_km).abs() * 1000.0;
            let diff_pct = if v_km > 0.0 {
                diff_m / (v_km * 1000.0) * 100.0
            } else {
                0.0
            };
            (Some(v_km), Some(diff_m), Some(diff_pct))
        }
        Err(_) => (None, None, None),
    };

    let js = JsMethodComparisonResult {
        haversine_km,
        vincenty_km,
        difference_m,
        difference_percent,
    };

    serde_wasm_bindgen::to_value(&js).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// 距離計算方式を指定してルートを計算する
///
/// # 引数
/// * `method` - `"haversine"` または `"vincenty"`
#[wasm_bindgen]
pub fn calculate_route_with_method(
    coords_json: &str,
    division_km: f64,
    method: &str,
) -> Result<JsValue, JsValue> {
    let js_coords: Vec<JsCoordinate> = serde_json::from_str(coords_json)
        .map_err(|e| JsValue::from_str(&format!("invalid coords: {e}")))?;

    if js_coords.len() < 2 {
        return Err(JsValue::from_str("At least 2 coordinates required"));
    }

    let distance_method = parse_method(method);

    let coords: Vec<Coordinate> = js_coords
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    let all_points = build_route_points(&coords, division_km, distance_method);
    let details = calculate_point_details_with_method(&all_points, distance_method);
    let js_result = to_js_path_result(&details);

    serde_wasm_bindgen::to_value(&js_result).map_err(|e| JsValue::from_str(&e.to_string()))
}

// --- ヘルパー関数 ---

/// PathDetails を JsPathResult に変換する
fn to_js_path_result(details: &geo_core::PathDetails) -> JsPathResult {
    JsPathResult {
        total_distance: details.total_distance,
        points: details
            .points
            .iter()
            .map(|p| JsPointDetail {
                latitude: p.coordinate.latitude,
                longitude: p.coordinate.longitude,
                distance_from_prev: p.distance_from_prev,
                cumulative_distance: p.cumulative_distance,
            })
            .collect(),
    }
}

/// 座標列からルート全体の分割点を構築する
fn build_route_points(
    coords: &[Coordinate],
    division_km: f64,
    method: DistanceMethod,
) -> Vec<Coordinate> {
    let mut all_points: Vec<Coordinate> = Vec::new();
    for window in coords.windows(2) {
        let mut seg = divide_path_with_method(&window[0], &window[1], division_km, method);
        if !all_points.is_empty() {
            seg.remove(0);
        }
        all_points.extend(seg);
    }
    all_points
}

/// 文字列から DistanceMethod を解析する
fn parse_method(method: &str) -> DistanceMethod {
    match method.to_lowercase().as_str() {
        "vincenty" => DistanceMethod::Vincenty,
        _ => DistanceMethod::Haversine,
    }
}

// --- Rhumb Line バインディング ---

/// 等角航路の距離と方位角を計算
#[wasm_bindgen]
pub fn rhumb_distance_bearing(
    lat1: f64, lon1: f64,
    lat2: f64, lon2: f64,
) -> Result<JsValue, JsValue> {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    let result = rhumb::rhumb_distance_bearing(&p1, &p2);
    let js = JsRhumbResult {
        bearing_deg: result.bearing_deg,
        distance_km: result.distance_km,
    };
    serde_wasm_bindgen::to_value(&js).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// 大圏航路 vs 等角航路の比較
#[wasm_bindgen]
pub fn compare_routes(
    lat1: f64, lon1: f64,
    lat2: f64, lon2: f64,
) -> Result<JsValue, JsValue> {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    let result = rhumb::compare_routes(&p1, &p2);
    let js = JsRouteComparisonResult {
        great_circle_km: result.great_circle_km,
        gc_initial_bearing_deg: result.gc_initial_bearing_deg,
        rhumb_km: result.rhumb_km,
        rhumb_bearing_deg: result.rhumb_bearing_deg,
        distance_overhead_km: result.distance_overhead_km,
        overhead_percent: result.overhead_percent,
    };
    serde_wasm_bindgen::to_value(&js).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// 大圏航路の中間点列を生成（地図描画用）
#[wasm_bindgen]
pub fn great_circle_path(
    lat1: f64, lon1: f64,
    lat2: f64, lon2: f64,
    num_segments: u32,
) -> Result<JsValue, JsValue> {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    let points = rhumb::great_circle_intermediate_points(&p1, &p2, num_segments);
    let js_points: Vec<crate::types::JsCoordinate> = points
        .iter()
        .map(|c| crate::types::JsCoordinate {
            latitude: c.latitude,
            longitude: c.longitude,
        })
        .collect();
    serde_wasm_bindgen::to_value(&js_points).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// 等角航路の中間点列を生成（地図描画用）
#[wasm_bindgen]
pub fn rhumb_path(
    lat1: f64, lon1: f64,
    lat2: f64, lon2: f64,
    num_segments: u32,
) -> Result<JsValue, JsValue> {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    let points = rhumb::rhumb_intermediate_points(&p1, &p2, num_segments);
    let js_points: Vec<crate::types::JsCoordinate> = points
        .iter()
        .map(|c| crate::types::JsCoordinate {
            latitude: c.latitude,
            longitude: c.longitude,
        })
        .collect();
    serde_wasm_bindgen::to_value(&js_points).map_err(|e| JsValue::from_str(&e.to_string()))
}

// --- Voronoi バインディング ---

/// 地理座標からボロノイ図を計算する
#[wasm_bindgen]
pub fn compute_voronoi(coords_json: &str) -> Result<JsValue, JsValue> {
    let js_coords: Vec<JsCoordinate> = serde_json::from_str(coords_json)
        .map_err(|e| JsValue::from_str(&format!("invalid coords: {e}")))?;

    if js_coords.len() < 3 {
        return Err(JsValue::from_str(
            "At least 3 coordinates required for Voronoi",
        ));
    }

    let coords: Vec<Coordinate> = js_coords
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    let result = voronoi::voronoi_from_coordinates(&coords, None);

    let js_result = JsVoronoiResult {
        edges: result
            .edges
            .iter()
            .map(|e| JsVoronoiEdge {
                start_x: e.start.x,
                start_y: e.start.y,
                end_x: e.end.x,
                end_y: e.end.y,
            })
            .collect(),
        cells: result
            .cells
            .iter()
            .map(|c| JsVoronoiCell {
                site_index: c.site_index,
                vertices: c
                    .vertices
                    .iter()
                    .map(|v| JsCoordinate {
                        latitude: v.y,
                        longitude: v.x,
                    })
                    .collect(),
            })
            .collect(),
    };

    serde_wasm_bindgen::to_value(&js_result).map_err(|e| JsValue::from_str(&e.to_string()))
}

// --- Route Comparison バインディング ---

/// ルート比較: コリドー偏差解析
///
/// ルートAの各点からルートBへの最短距離を計算し、最大・平均偏差を返す。
///
/// # JS呼び出し例
/// ```js
/// const routeA = JSON.stringify([{latitude:35.0, longitude:139.0}, ...]);
/// const routeB = JSON.stringify([{latitude:35.1, longitude:139.0}, ...]);
/// const result = geoWasm.corridor_analysis(routeA, routeB);
/// // result: { deviations: [...], max_deviation_km: f64, avg_deviation_km: f64 }
/// ```
#[wasm_bindgen]
pub fn corridor_analysis(
    route_a_json: &str,
    route_b_json: &str,
) -> Result<JsValue, JsValue> {
    let coords_a: Vec<JsCoordinate> = serde_json::from_str(route_a_json)
        .map_err(|e| JsValue::from_str(&format!("invalid route_a: {e}")))?;
    let coords_b: Vec<JsCoordinate> = serde_json::from_str(route_b_json)
        .map_err(|e| JsValue::from_str(&format!("invalid route_b: {e}")))?;

    let route_a: Vec<Coordinate> = coords_a
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();
    let route_b: Vec<Coordinate> = coords_b
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    let result = geo_core::comparison::compute_corridor_deviations(&route_a, &route_b);

    serde_wasm_bindgen::to_value(&result).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// ドロネー三角形分割を計算する
#[wasm_bindgen]
pub fn compute_delaunay(coords_json: &str) -> Result<JsValue, JsValue> {
    let js_coords: Vec<JsCoordinate> = serde_json::from_str(coords_json)
        .map_err(|e| JsValue::from_str(&format!("invalid coords: {e}")))?;

    if js_coords.len() < 3 {
        return Err(JsValue::from_str("At least 3 coordinates required"));
    }

    let points: Vec<voronoi::Point2D> = js_coords
        .iter()
        .map(|c| voronoi::Point2D {
            x: c.longitude,
            y: c.latitude,
        })
        .collect();

    let result = voronoi::delaunay_triangulation(&points);
    let js = JsDelaunayResult {
        triangles: result.triangles,
    };

    serde_wasm_bindgen::to_value(&js).map_err(|e| JsValue::from_str(&e.to_string()))
}
