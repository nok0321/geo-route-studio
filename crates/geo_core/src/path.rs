extern crate alloc;
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::calculator::{calculate_bearing, calculate_destination, calculate_distance};
use crate::coordinate::Coordinate;
use crate::vincenty;
use crate::DistanceMethod;

/// 分割点の詳細情報（C++ `PointDetail` に対応）
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PointDetail {
    pub coordinate: Coordinate,
    /// 前点からの距離（km、始点は 0.0）
    pub distance_from_prev: f64,
    /// 始点からの累積距離（km）
    pub cumulative_distance: f64,
}

/// 経路全体の詳細情報（C++ `PathDetails` に対応）
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PathDetails {
    pub points: Vec<PointDetail>,
    /// 始点〜終点の総距離（km）
    pub total_distance: f64,
}

impl PathDetails {
    /// 全座標を (latitude, longitude) のタプル配列として返す
    pub fn coordinate_pairs(&self) -> Vec<(f64, f64)> {
        self.points
            .iter()
            .map(|p| (p.coordinate.latitude, p.coordinate.longitude))
            .collect()
    }

    /// 累積距離配列を返す
    pub fn cumulative_distances(&self) -> Vec<f64> {
        self.points.iter().map(|p| p.cumulative_distance).collect()
    }
}

/// 2点間を指定距離（km）で等分割し、中間点リストを返す
///
/// # Arguments
/// * `division_length_km` - 分割間隔（km）。**必ず 0.0 より大きい値を渡すこと。**
///   0.0 以下を渡すと無限ループになる。呼び出し側（APIバリデーション・WASMラッパー）で
///   事前チェックすること。
///
/// # Panics（デバッグビルドのみ）
/// `division_length_km <= 0.0` の場合は `debug_assert!` でパニック。
///
/// # C++対応
/// `PathDivider::dividePath`
pub fn divide_path(
    start: &Coordinate,
    end: &Coordinate,
    division_length_km: f64,
) -> Vec<Coordinate> {
    debug_assert!(
        division_length_km > 0.0,
        "division_length_km must be > 0, got {}",
        division_length_km
    );
    let mut points = Vec::new();
    points.push(*start);

    let total = calculate_distance(start, end);
    let bearing = calculate_bearing(start, end);

    let mut current = division_length_km;
    while current < total {
        points.push(calculate_destination(start, bearing, current));
        current += division_length_km;
    }

    points.push(*end);
    points
}

/// 距離計算方式を指定して 2 点間を等分割する
///
/// `DistanceMethod::Vincenty` の場合、WGS84 楕円体上の測地線に沿って分割する。
/// Vincenty が収束しない場合は Haversine にフォールバックする。
pub fn divide_path_with_method(
    start: &Coordinate,
    end: &Coordinate,
    division_length_km: f64,
    method: DistanceMethod,
) -> Vec<Coordinate> {
    match method {
        DistanceMethod::Haversine => divide_path(start, end, division_length_km),
        DistanceMethod::Vincenty => {
            vincenty_divide_path_impl(start, end, division_length_km)
        }
    }
}

/// Vincenty 方式でのパス分割実装
fn vincenty_divide_path_impl(
    start: &Coordinate,
    end: &Coordinate,
    division_length_km: f64,
) -> Vec<Coordinate> {
    let mut points = Vec::new();
    points.push(*start);

    // Vincenty で総距離と方位角を求める。失敗時は Haversine にフォールバック
    let (total_m, bearing_deg) = match vincenty::inverse(start, end) {
        Ok(result) => (result.distance_m, result.azimuth1_deg),
        Err(_) => {
            // フォールバック: Haversine で分割
            return divide_path(start, end, division_length_km);
        }
    };

    let division_m = division_length_km * 1000.0;
    let mut current_m = division_m;

    while current_m < total_m {
        match vincenty::direct(start, bearing_deg, current_m) {
            Ok(result) => points.push(result.destination),
            Err(_) => {
                // 中間点の計算に失敗した場合はスキップ
                break;
            }
        }
        current_m += division_m;
    }

    points.push(*end);
    points
}

/// 距離計算方式を指定して座標列の距離情報を計算する
pub fn calculate_point_details_with_method(
    points: &[Coordinate],
    method: DistanceMethod,
) -> PathDetails {
    let mut details = Vec::with_capacity(points.len());
    let mut cumulative = 0.0;

    for (i, coord) in points.iter().enumerate() {
        let dist_from_prev = if i == 0 {
            0.0
        } else {
            match method {
                DistanceMethod::Haversine => calculate_distance(&points[i - 1], coord),
                DistanceMethod::Vincenty => {
                    match vincenty::inverse(&points[i - 1], coord) {
                        Ok(result) => result.distance_m / 1000.0, // m → km
                        Err(_) => calculate_distance(&points[i - 1], coord), // fallback
                    }
                }
            }
        };
        cumulative += dist_from_prev;

        details.push(PointDetail {
            coordinate: *coord,
            distance_from_prev: dist_from_prev,
            cumulative_distance: cumulative,
        });
    }

    let total = details.last().map(|p| p.cumulative_distance).unwrap_or(0.0);

    PathDetails {
        points: details,
        total_distance: total,
    }
}

/// 座標列から各点の距離情報を計算（C++ `calculatePointDetails` に対応）
pub fn calculate_point_details(points: &[Coordinate]) -> PathDetails {
    let mut details = Vec::with_capacity(points.len());
    let mut cumulative = 0.0;

    for (i, coord) in points.iter().enumerate() {
        let dist_from_prev = if i == 0 {
            0.0
        } else {
            calculate_distance(&points[i - 1], coord)
        };
        cumulative += dist_from_prev;

        details.push(PointDetail {
            coordinate: *coord,
            distance_from_prev: dist_from_prev,
            cumulative_distance: cumulative,
        });
    }

    let total = details.last().map(|p| p.cumulative_distance).unwrap_or(0.0);

    PathDetails {
        points: details,
        total_distance: total,
    }
}
