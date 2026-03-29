use std::sync::Arc;

use axum::{extract::State, Json};
use geo_core::{calculate_point_details, divide_path, Coordinate};

use crate::{
    app::AppState,
    error::Result,
    models::{
        request::CalculateRequest,
        response::{CalculateResponse, DataResponse, WaypointResponse},
    },
};

/// POST /api/calculate — DB に保存せず計算のみ返す（プレビュー用）
pub async fn calculate_only(
    State(_state): State<Arc<AppState>>,
    Json(body): Json<CalculateRequest>,
) -> Result<Json<DataResponse<CalculateResponse>>> {
    body.validate()?;

    let input_coords: Vec<Coordinate> = body
        .coordinates
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    // 分割点を計算
    let mut all_points: Vec<Coordinate> = Vec::new();
    for window in input_coords.windows(2) {
        let mut seg = divide_path(&window[0], &window[1], body.division_km);
        if !all_points.is_empty() {
            seg.remove(0);
        }
        all_points.extend(seg);
    }
    let details = calculate_point_details(&all_points);
    let segment_count = (body.coordinates.len() - 1) as i64;

    let waypoints: Vec<WaypointResponse> = details
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| WaypointResponse {
            seq: i as i64,
            latitude: p.coordinate.latitude,
            longitude: p.coordinate.longitude,
            distance_from_prev: p.distance_from_prev,
            cumulative_distance: p.cumulative_distance,
        })
        .collect();

    Ok(Json(DataResponse {
        data: CalculateResponse {
            total_distance_km: details.total_distance,
            segment_count,
            waypoints,
        },
    }))
}
