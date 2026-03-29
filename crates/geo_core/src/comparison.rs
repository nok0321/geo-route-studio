//! ルート比較アルゴリズム
//!
//! 2つのルート間の偏差（corridor deviation）を計算する。

extern crate alloc;
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::calculator::calculate_distance;
use crate::coordinate::Coordinate;

/// 偏差解析の結果
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CorridorAnalysis {
    /// ルートA の各点からルートB への最短距離（km）
    pub deviations: Vec<f64>,
    /// 最大偏差（km）
    pub max_deviation_km: f64,
    /// 平均偏差（km）
    pub avg_deviation_km: f64,
}

/// ある点からルート（座標列）上の最も近い点までの距離を計算する
///
/// 各セグメントに対して垂線の足を求め、最短距離を返す。
/// セグメント上に垂線の足がない場合は端点までの距離を使用する。
pub fn nearest_point_distance(point: &Coordinate, path: &[Coordinate]) -> f64 {
    if path.is_empty() {
        return 0.0;
    }
    if path.len() == 1 {
        return calculate_distance(point, &path[0]);
    }

    let mut min_dist = f64::INFINITY;

    for window in path.windows(2) {
        let dist = distance_to_segment(point, &window[0], &window[1]);
        if dist < min_dist {
            min_dist = dist;
        }
    }

    min_dist
}

/// 点からセグメント（2点間の線分）までの最短距離（km）
///
/// 平面近似で垂線の足を求め、Haversine距離で評価する。
/// 短距離（<500km）では十分な精度。
fn distance_to_segment(point: &Coordinate, seg_start: &Coordinate, seg_end: &Coordinate) -> f64 {
    // ベクトル表現（平面近似）
    let dx = seg_end.longitude - seg_start.longitude;
    let dy = seg_end.latitude - seg_start.latitude;

    let seg_len_sq = dx * dx + dy * dy;

    if seg_len_sq < 1e-20 {
        // セグメントが点に退化
        return calculate_distance(point, seg_start);
    }

    // t = dot(point - seg_start, seg_end - seg_start) / |seg_end - seg_start|^2
    let px = point.longitude - seg_start.longitude;
    let py = point.latitude - seg_start.latitude;
    let t = (px * dx + py * dy) / seg_len_sq;

    // t を [0, 1] にクランプ
    let t_clamped = t.clamp(0.0, 1.0);

    // 垂線の足の座標
    let foot = Coordinate::new(
        seg_start.latitude + t_clamped * dy,
        seg_start.longitude + t_clamped * dx,
    );

    calculate_distance(point, &foot)
}

/// 2つのルート間の偏差解析を実行する
///
/// ルートAの各点についてルートBへの最短距離を計算し、
/// 統計情報を返す。
pub fn compute_corridor_deviations(
    route_a: &[Coordinate],
    route_b: &[Coordinate],
) -> CorridorAnalysis {
    if route_a.is_empty() || route_b.is_empty() {
        return CorridorAnalysis {
            deviations: Vec::new(),
            max_deviation_km: 0.0,
            avg_deviation_km: 0.0,
        };
    }

    let deviations: Vec<f64> = route_a
        .iter()
        .map(|p| nearest_point_distance(p, route_b))
        .collect();

    let max_deviation_km = deviations.iter().cloned().fold(0.0_f64, f64::max);
    let sum: f64 = deviations.iter().sum();
    let avg_deviation_km = if deviations.is_empty() {
        0.0
    } else {
        sum / deviations.len() as f64
    };

    CorridorAnalysis {
        deviations,
        max_deviation_km,
        avg_deviation_km,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 同一点への距離は 0
    #[test]
    fn test_nearest_point_same_point() {
        let p = Coordinate::new(35.6762, 139.6503);
        let path = alloc::vec![p];
        let dist = nearest_point_distance(&p, &path);
        assert!(dist < 1e-9, "same point distance should be ~0, got {dist}");
    }

    /// セグメント中点への距離はほぼ 0
    #[test]
    fn test_nearest_point_to_segment_midpoint() {
        let seg_start = Coordinate::new(35.0, 139.0);
        let seg_end = Coordinate::new(36.0, 140.0);
        // 中点
        let midpoint = Coordinate::new(35.5, 139.5);
        let path = alloc::vec![seg_start, seg_end];
        let dist = nearest_point_distance(&midpoint, &path);
        // 中点はセグメント上にあるので距離はほぼ 0
        assert!(dist < 0.01, "midpoint distance should be ~0 km, got {dist}");
    }

    /// 空パスは 0 を返す
    #[test]
    fn test_nearest_point_empty_path() {
        let p = Coordinate::new(35.6762, 139.6503);
        let path: alloc::vec::Vec<Coordinate> = alloc::vec![];
        let dist = nearest_point_distance(&p, &path);
        assert_eq!(dist, 0.0, "empty path should return 0.0");
    }

    /// 同一ルートの偏差はすべて ≈ 0
    #[test]
    fn test_corridor_identical_routes() {
        let route = alloc::vec![
            Coordinate::new(35.0, 139.0),
            Coordinate::new(35.5, 139.5),
            Coordinate::new(36.0, 140.0),
        ];
        let result = compute_corridor_deviations(&route, &route);
        for dev in &result.deviations {
            assert!(
                *dev < 1e-6,
                "deviation on identical routes should be ~0, got {dev}"
            );
        }
        assert!(
            result.max_deviation_km < 1e-6,
            "max deviation should be ~0, got {}",
            result.max_deviation_km
        );
        assert!(
            result.avg_deviation_km < 1e-6,
            "avg deviation should be ~0, got {}",
            result.avg_deviation_km
        );
    }

    /// 平行オフセットルートは非ゼロの偏差を持つ
    #[test]
    fn test_corridor_parallel_offset_routes() {
        // ルートA: 緯度 35 度ライン
        let route_a = alloc::vec![
            Coordinate::new(35.0, 139.0),
            Coordinate::new(35.0, 140.0),
            Coordinate::new(35.0, 141.0),
        ];
        // ルートB: 緯度 35.1 度ライン（約 11km オフセット）
        let route_b = alloc::vec![
            Coordinate::new(35.1, 139.0),
            Coordinate::new(35.1, 140.0),
            Coordinate::new(35.1, 141.0),
        ];
        let result = compute_corridor_deviations(&route_a, &route_b);
        // すべての偏差が正の値を持つ
        assert!(
            result.max_deviation_km > 1.0,
            "parallel offset should yield significant deviation, got {}",
            result.max_deviation_km
        );
        assert!(
            result.avg_deviation_km > 1.0,
            "average deviation should be positive, got {}",
            result.avg_deviation_km
        );
    }

    /// 空ルートが渡された場合は空の解析結果を返す
    #[test]
    fn test_corridor_empty_route() {
        let route = alloc::vec![Coordinate::new(35.0, 139.0)];
        let empty: alloc::vec::Vec<Coordinate> = alloc::vec![];
        let result = compute_corridor_deviations(&route, &empty);
        assert!(result.deviations.is_empty());
        assert_eq!(result.max_deviation_km, 0.0);
        assert_eq!(result.avg_deviation_km, 0.0);
    }
}
