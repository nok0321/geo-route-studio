//! 地形メッシュ生成

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

/// メッシュ生成結果
#[derive(Debug, Serialize, Deserialize)]
pub struct TerrainMesh {
    /// 頂点座標 [x, y, z, x, y, z, ...]
    pub positions: Vec<f32>,
    /// 法線ベクトル [nx, ny, nz, ...]
    pub normals: Vec<f32>,
    /// UV座標 [u, v, ...]
    pub uvs: Vec<f32>,
    /// インデックス配列（三角形リスト）
    pub indices: Vec<u32>,
}

/// 標高グリッドから三角形メッシュを生成する
///
/// # 引数
/// * `heights` - 標高値の1次元配列（行優先、メートル）
/// * `grid_width` - グリッド幅
/// * `grid_height` - グリッド高さ
/// * `vertical_scale` - 垂直スケール係数（誇張表現用）
#[wasm_bindgen]
pub fn generate_terrain_mesh(
    heights: &[f32],
    grid_width: u32,
    grid_height: u32,
    vertical_scale: f32,
) -> JsValue {
    let w = grid_width as usize;
    let h = grid_height as usize;

    if heights.len() != w * h || w < 2 || h < 2 {
        return JsValue::NULL;
    }

    // Find height range for normalization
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

    let num_verts = w * h;
    let mut positions = Vec::with_capacity(num_verts * 3);
    let mut normals = Vec::with_capacity(num_verts * 3);
    let mut uvs = Vec::with_capacity(num_verts * 2);

    // Generate vertices
    for row in 0..h {
        for col in 0..w {
            let x = (col as f32 / (w - 1) as f32) * 2.0 - 1.0;
            let z = (row as f32 / (h - 1) as f32) * 2.0 - 1.0;
            let y = ((heights[row * w + col] - min_h) / h_range) * vertical_scale;

            positions.push(x);
            positions.push(y);
            positions.push(z);

            uvs.push(col as f32 / (w - 1) as f32);
            uvs.push(row as f32 / (h - 1) as f32);
        }
    }

    // Compute normals using finite differences
    for row in 0..h {
        for col in 0..w {
            let idx = row * w + col;
            let hl = if col > 0 { heights[idx - 1] } else { heights[idx] };
            let hr = if col < w - 1 {
                heights[idx + 1]
            } else {
                heights[idx]
            };
            let hd = if row > 0 { heights[idx - w] } else { heights[idx] };
            let hu = if row < h - 1 {
                heights[idx + w]
            } else {
                heights[idx]
            };

            // Normal from cross product of tangent vectors
            let dx = (hr - hl) * vertical_scale / h_range;
            let dz = (hu - hd) * vertical_scale / h_range;
            let len = (dx * dx + 1.0 + dz * dz).sqrt();

            normals.push(-dx / len);
            normals.push(1.0 / len);
            normals.push(-dz / len);
        }
    }

    // Generate triangle indices
    let num_quads = (w - 1) * (h - 1);
    let mut indices = Vec::with_capacity(num_quads * 6);

    for row in 0..(h - 1) {
        for col in 0..(w - 1) {
            let tl = (row * w + col) as u32;
            let tr = tl + 1;
            let bl = ((row + 1) * w + col) as u32;
            let br = bl + 1;

            // Two triangles per quad
            indices.push(tl);
            indices.push(bl);
            indices.push(tr);

            indices.push(tr);
            indices.push(bl);
            indices.push(br);
        }
    }

    let mesh = TerrainMesh {
        positions,
        normals,
        uvs,
        indices,
    };

    serde_wasm_bindgen::to_value(&mesh).unwrap_or(JsValue::NULL)
}
