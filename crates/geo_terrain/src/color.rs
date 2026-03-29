//! 標高カラーマッピング

use wasm_bindgen::prelude::*;

/// 標高値から色を計算する（RGBA バイト配列）
///
/// 低地=緑、山地=茶、高山=白のグラデーション
///
/// # 引数
/// * `heights` - 標高値配列
/// * `min_elevation` - 最低標高
/// * `max_elevation` - 最高標高
///
/// # 戻り値
/// RGBA バイト配列（4バイト/ピクセル）
#[wasm_bindgen]
pub fn compute_elevation_colors(
    heights: &[f32],
    min_elevation: f32,
    max_elevation: f32,
) -> Vec<u8> {
    let range = if (max_elevation - min_elevation).abs() < 0.001 {
        1.0
    } else {
        max_elevation - min_elevation
    };

    let mut colors = Vec::with_capacity(heights.len() * 4);

    for &h in heights {
        let t = ((h - min_elevation) / range).clamp(0.0, 1.0);

        // Color gradient: green (0.0) → brown (0.5) → white (1.0)
        let (r, g, b) = if t < 0.5 {
            let s = t * 2.0;
            // Green to brown
            (
                lerp(76.0, 139.0, s),
                lerp(153.0, 90.0, s),
                lerp(0.0, 43.0, s),
            )
        } else {
            let s = (t - 0.5) * 2.0;
            // Brown to white
            (
                lerp(139.0, 250.0, s),
                lerp(90.0, 250.0, s),
                lerp(43.0, 250.0, s),
            )
        };

        colors.push(r as u8);
        colors.push(g as u8);
        colors.push(b as u8);
        colors.push(255); // alpha
    }

    colors
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
