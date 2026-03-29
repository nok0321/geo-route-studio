//! ルートの地形投影

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

/// 投影されたルート頂点
#[derive(Debug, Serialize, Deserialize)]
pub struct ProjectedRoute {
    /// 頂点座標 [x, y, z, ...]
    pub positions: Vec<f32>,
    /// 線分インデックス
    pub indices: Vec<u32>,
}

/// ルート座標を地形グリッド上に投影する
///
/// # 引数
/// * `route_lats` - ルートの緯度配列
/// * `route_lons` - ルートの経度配列
/// * `heights` - 標高グリッド
/// * `grid_width` - グリッド幅
/// * `grid_height` - グリッド高さ
/// * `bounds` - [min_lat, min_lon, max_lat, max_lon]
/// * `vertical_scale` - 垂直スケール
/// * `elevation_offset` - ルートの標高オフセット（地形面からの浮き）
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen]
pub fn project_route_on_terrain(
    route_lats: &[f64],
    route_lons: &[f64],
    heights: &[f32],
    grid_width: u32,
    grid_height: u32,
    bounds: &[f64], // [min_lat, min_lon, max_lat, max_lon]
    vertical_scale: f32,
    elevation_offset: f32,
) -> JsValue {
    if route_lats.len() != route_lons.len()
        || route_lats.is_empty()
        || bounds.len() != 4
        || heights.len() != (grid_width * grid_height) as usize
    {
        return JsValue::NULL;
    }

    let w = grid_width as usize;
    let h = grid_height as usize;
    let min_lat = bounds[0];
    let min_lon = bounds[1];
    let max_lat = bounds[2];
    let max_lon = bounds[3];
    let lat_range = max_lat - min_lat;
    let lon_range = max_lon - min_lon;

    // Find height range
    let mut min_h = f32::INFINITY;
    let mut max_h = f32::NEG_INFINITY;
    for &val in heights {
        if val < min_h {
            min_h = val;
        }
        if val > max_h {
            max_h = val;
        }
    }
    let h_range = if (max_h - min_h).abs() < 0.001 {
        1.0
    } else {
        max_h - min_h
    };

    let n = route_lats.len();
    let mut positions = Vec::with_capacity(n * 3);
    let mut indices = Vec::with_capacity((n - 1) * 2);

    for i in 0..n {
        let lat = route_lats[i];
        let lon = route_lons[i];

        // Normalize to grid coordinates
        let u = if lon_range.abs() > 1e-10 {
            ((lon - min_lon) / lon_range).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let v = if lat_range.abs() > 1e-10 {
            ((lat - min_lat) / lat_range).clamp(0.0, 1.0)
        } else {
            0.5
        };

        // Map to grid pixel
        let gx = (u * (w - 1) as f64) as usize;
        let gy = (v * (h - 1) as f64) as usize;
        let gx = gx.min(w - 1);
        let gy = gy.min(h - 1);

        let terrain_height = heights[gy * w + gx];

        // Convert to mesh space [-1, 1]
        let x = (u as f32) * 2.0 - 1.0;
        let z = (v as f32) * 2.0 - 1.0;
        let y = ((terrain_height - min_h) / h_range) * vertical_scale + elevation_offset;

        positions.push(x);
        positions.push(y);
        positions.push(z);
    }

    // Line strip indices
    for i in 0..(n - 1) {
        indices.push(i as u32);
        indices.push((i + 1) as u32);
    }

    let route = ProjectedRoute { positions, indices };
    serde_wasm_bindgen::to_value(&route).unwrap_or(JsValue::NULL)
}
