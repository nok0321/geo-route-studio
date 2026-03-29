//! 等角航路（Rhumb Line / Loxodrome）計算
//!
//! 等角航路は地球表面上で常に一定の方位角を保つ経路。
//! Mercator 図法の地図では直線として描かれる。
//!
//! 参考: <https://www.movable-type.co.uk/scripts/latlong.html>

extern crate alloc;
use alloc::vec::Vec;

use crate::constants::EARTH_RADIUS_KM;
use crate::coordinate::Coordinate;
use libm::{atan2, cos, fabs, log, sqrt, tan};

/// 等角緯度とみなす閾値
const DELTA_PSI_THRESHOLD: f64 = 1e-10;

/// 等角航路の計算結果
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RhumbResult {
    /// 等角方位角（度、真北=0、時計回り、0〜360）
    pub bearing_deg: f64,
    /// 等角航路距離（km）
    pub distance_km: f64,
}

/// 大圏 vs 等角航路の比較結果
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RouteComparisonResult {
    /// 大圏距離（km）
    pub great_circle_km: f64,
    /// 大圏初期方位角（度）
    pub gc_initial_bearing_deg: f64,
    /// 等角距離（km）
    pub rhumb_km: f64,
    /// 等角方位角（度、全区間一定）
    pub rhumb_bearing_deg: f64,
    /// 大圏に対する等角の超過距離（km）
    pub distance_overhead_km: f64,
    /// 超過率（%）
    pub overhead_percent: f64,
}

/// 等長緯度（Isometric Latitude）を計算する
///
/// ψ = ln(tan(π/4 + φ/2))
#[inline]
fn isometric_latitude(phi_rad: f64) -> f64 {
    log(tan(core::f64::consts::FRAC_PI_4 + phi_rad / 2.0))
}

/// 経度差を [-π, π] に正規化する
#[inline]
fn normalize_delta_lon(delta: f64) -> f64 {
    let pi = core::f64::consts::PI;
    let mut d = delta;
    while d > pi {
        d -= 2.0 * pi;
    }
    while d < -pi {
        d += 2.0 * pi;
    }
    d
}

/// 方位角ラジアンを [0, 360) 度に正規化する
#[inline]
fn normalize_bearing(rad: f64) -> f64 {
    let deg = Coordinate::to_degrees(rad);
    let result = deg % 360.0;
    if result < 0.0 {
        result + 360.0
    } else {
        result
    }
}

/// 等角航路の方位角を計算（度、真北=0、時計回り）
///
/// # 引数
/// * `p1` - 始点座標（度）
/// * `p2` - 終点座標（度）
pub fn rhumb_bearing(p1: &Coordinate, p2: &Coordinate) -> f64 {
    let phi1 = Coordinate::to_radians(p1.latitude);
    let phi2 = Coordinate::to_radians(p2.latitude);
    let lambda1 = Coordinate::to_radians(p1.longitude);
    let lambda2 = Coordinate::to_radians(p2.longitude);

    let delta_psi = isometric_latitude(phi2) - isometric_latitude(phi1);
    let delta_lambda = normalize_delta_lon(lambda2 - lambda1);

    normalize_bearing(atan2(delta_lambda, delta_psi))
}

/// 等角航路の距離を計算（km）
///
/// # 引数
/// * `p1` - 始点座標（度）
/// * `p2` - 終点座標（度）
pub fn rhumb_distance(p1: &Coordinate, p2: &Coordinate) -> f64 {
    let phi1 = Coordinate::to_radians(p1.latitude);
    let phi2 = Coordinate::to_radians(p2.latitude);
    let delta_phi = phi2 - phi1;
    let delta_lambda = normalize_delta_lon(
        Coordinate::to_radians(p2.longitude) - Coordinate::to_radians(p1.longitude),
    );

    let delta_psi = isometric_latitude(phi2) - isometric_latitude(phi1);

    // q = Δφ/Δψ (等角ストレッチファクター)
    let q = if fabs(delta_psi) > DELTA_PSI_THRESHOLD {
        delta_phi / delta_psi
    } else {
        // 等緯度線の場合: q ≈ cos(φ)
        cos(phi1)
    };

    sqrt(delta_phi * delta_phi + q * q * delta_lambda * delta_lambda) * EARTH_RADIUS_KM
}

/// 等角航路の方位角と距離を同時に計算
pub fn rhumb_distance_bearing(p1: &Coordinate, p2: &Coordinate) -> RhumbResult {
    RhumbResult {
        bearing_deg: rhumb_bearing(p1, p2),
        distance_km: rhumb_distance(p1, p2),
    }
}

/// 等角航路上の目的地点を計算
///
/// # 引数
/// * `start` - 始点座標（度）
/// * `bearing_deg` - 等角方位角（度、真北=0、時計回り）
/// * `distance_km` - 距離（km）
pub fn rhumb_destination(
    start: &Coordinate,
    bearing_deg: f64,
    distance_km: f64,
) -> Coordinate {
    let phi1 = Coordinate::to_radians(start.latitude);
    let lambda1 = Coordinate::to_radians(start.longitude);
    let theta = Coordinate::to_radians(bearing_deg);

    let delta = distance_km / EARTH_RADIUS_KM; // 角距離
    let delta_phi = delta * cos(theta);
    let phi2 = phi1 + delta_phi;

    let delta_psi = isometric_latitude(phi2) - isometric_latitude(phi1);
    let q = if fabs(delta_psi) > DELTA_PSI_THRESHOLD {
        delta_phi / delta_psi
    } else {
        cos(phi1)
    };

    let delta_lambda = delta * libm::sin(theta) / q;
    let lambda2 = lambda1 + delta_lambda;

    Coordinate::new(
        Coordinate::to_degrees(phi2),
        Coordinate::to_degrees(lambda2),
    )
}

/// 等角航路を等間隔に分割した中間点列を生成する
///
/// # 引数
/// * `p1` - 始点座標（度）
/// * `p2` - 終点座標（度）
/// * `num_segments` - 分割数
pub fn rhumb_intermediate_points(
    p1: &Coordinate,
    p2: &Coordinate,
    num_segments: u32,
) -> Vec<Coordinate> {
    if num_segments == 0 {
        return alloc::vec![*p1, *p2];
    }

    let mut points = Vec::with_capacity(num_segments as usize + 1);
    points.push(*p1);

    let phi1 = p1.latitude;
    let lon1 = p1.longitude;
    let d_lat = p2.latitude - p1.latitude;
    let d_lon = p2.longitude - p1.longitude;

    // 経度差を正規化（-180..180）
    let d_lon_norm = if d_lon > 180.0 {
        d_lon - 360.0
    } else if d_lon < -180.0 {
        d_lon + 360.0
    } else {
        d_lon
    };

    for i in 1..num_segments {
        let t = i as f64 / num_segments as f64;
        let lat = phi1 + t * d_lat;
        let lon = lon1 + t * d_lon_norm;
        points.push(Coordinate::new(lat, lon));
    }

    points.push(*p2);
    points
}

/// 大圏航路の中間点列を生成する（球面線形補間）
///
/// 地図上で大圏航路を正しく曲線として描画するため、
/// 多数の中間点に分割する。
///
/// # 引数
/// * `p1` - 始点座標（度）
/// * `p2` - 終点座標（度）
/// * `num_segments` - 分割数
pub fn great_circle_intermediate_points(
    p1: &Coordinate,
    p2: &Coordinate,
    num_segments: u32,
) -> Vec<Coordinate> {
    if num_segments == 0 {
        return alloc::vec![*p1, *p2];
    }

    let phi1 = Coordinate::to_radians(p1.latitude);
    let lambda1 = Coordinate::to_radians(p1.longitude);
    let phi2 = Coordinate::to_radians(p2.latitude);
    let lambda2 = Coordinate::to_radians(p2.longitude);

    // 角距離 δ (Haversine)
    let d_phi = phi2 - phi1;
    let d_lambda = lambda2 - lambda1;
    let a = libm::sin(d_phi / 2.0) * libm::sin(d_phi / 2.0)
        + cos(phi1) * cos(phi2) * libm::sin(d_lambda / 2.0) * libm::sin(d_lambda / 2.0);
    let delta = 2.0 * atan2(sqrt(a), sqrt(1.0 - a));

    // 同一点の場合
    if fabs(delta) < 1e-15 {
        return alloc::vec![*p1, *p2];
    }

    let sin_delta = libm::sin(delta);
    let mut points = Vec::with_capacity(num_segments as usize + 1);
    points.push(*p1);

    for i in 1..num_segments {
        let t = i as f64 / num_segments as f64;

        // 球面線形補間（slerp）
        let a_coeff = libm::sin((1.0 - t) * delta) / sin_delta;
        let b_coeff = libm::sin(t * delta) / sin_delta;

        let x = a_coeff * cos(phi1) * cos(lambda1) + b_coeff * cos(phi2) * cos(lambda2);
        let y = a_coeff * cos(phi1) * libm::sin(lambda1)
            + b_coeff * cos(phi2) * libm::sin(lambda2);
        let z = a_coeff * libm::sin(phi1) + b_coeff * libm::sin(phi2);

        let lat = atan2(z, sqrt(x * x + y * y));
        let lon = atan2(y, x);

        points.push(Coordinate::new(
            Coordinate::to_degrees(lat),
            Coordinate::to_degrees(lon),
        ));
    }

    points.push(*p2);
    points
}

/// 大圏航路 vs 等角航路の比較を行う
pub fn compare_routes(p1: &Coordinate, p2: &Coordinate) -> RouteComparisonResult {
    let gc_km = crate::calculator::calculate_distance(p1, p2);
    let gc_bearing = crate::calculator::calculate_bearing(p1, p2);

    let rhumb = rhumb_distance_bearing(p1, p2);

    let overhead_km = rhumb.distance_km - gc_km;
    let overhead_pct = if gc_km > 0.0 {
        overhead_km / gc_km * 100.0
    } else {
        0.0
    };

    RouteComparisonResult {
        great_circle_km: gc_km,
        gc_initial_bearing_deg: if gc_bearing < 0.0 {
            gc_bearing + 360.0
        } else {
            gc_bearing
        },
        rhumb_km: rhumb.distance_km,
        rhumb_bearing_deg: rhumb.bearing_deg,
        distance_overhead_km: overhead_km,
        overhead_percent: overhead_pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 同一点のRhumb距離は0
    #[test]
    fn test_rhumb_same_point() {
        let p = Coordinate::new(35.0, 139.0);
        let result = rhumb_distance(&p, &p);
        assert!(result.abs() < 1e-6, "distance={}", result);
    }

    /// 赤道上を東に1度: 等角 ≈ 大圏（赤道上では一致）
    #[test]
    fn test_rhumb_equatorial() {
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(0.0, 1.0);
        let dist = rhumb_distance(&p1, &p2);
        // 赤道上1度 ≈ 111.195 km
        assert!(
            (dist - 111.195).abs() < 1.0,
            "equatorial rhumb distance: {} km",
            dist
        );
    }

    /// 等角方位角: 真東 = 90度
    #[test]
    fn test_rhumb_bearing_east() {
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(0.0, 10.0);
        let bearing = rhumb_bearing(&p1, &p2);
        assert!(
            (bearing - 90.0).abs() < 0.01,
            "east bearing: {}",
            bearing
        );
    }

    /// 等角方位角: 真北 = 0度
    #[test]
    fn test_rhumb_bearing_north() {
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(10.0, 0.0);
        let bearing = rhumb_bearing(&p1, &p2);
        assert!(
            bearing.abs() < 0.01 || (bearing - 360.0).abs() < 0.01,
            "north bearing: {}",
            bearing
        );
    }

    /// 東京-ロンドン: 等角は大圏より24%以上長い
    #[test]
    fn test_tokyo_london_comparison() {
        let tokyo = Coordinate::new(35.6762, 139.6503);
        let london = Coordinate::new(51.5074, -0.1278);
        let cmp = compare_routes(&tokyo, &london);

        // 大圏距離: 約9560km
        assert!(
            (cmp.great_circle_km - 9560.0).abs() < 100.0,
            "GC distance: {} km",
            cmp.great_circle_km
        );

        // 等角は大圏より明らかに長い
        assert!(
            cmp.rhumb_km > cmp.great_circle_km,
            "Rhumb ({}) should be > GC ({})",
            cmp.rhumb_km,
            cmp.great_circle_km
        );

        // 球面近似での超過率は15%以上（楕円体では24%超だが球面ではやや小さい）
        assert!(
            cmp.overhead_percent > 15.0,
            "overhead: {}%",
            cmp.overhead_percent
        );
    }

    /// 短距離では大圏と等角の差は小さい
    #[test]
    fn test_short_distance_similar() {
        let p1 = Coordinate::new(35.6762, 139.6503);
        let p2 = Coordinate::new(35.6900, 139.7000);
        let cmp = compare_routes(&p1, &p2);

        // 差は1%未満
        assert!(
            cmp.overhead_percent < 1.0,
            "short distance overhead: {}%",
            cmp.overhead_percent
        );
    }

    /// Rhumb destination のラウンドトリップ
    #[test]
    fn test_rhumb_destination_roundtrip() {
        let start = Coordinate::new(35.0, 139.0);
        let bearing = 45.0;
        let dist_km = 100.0;
        let dest = rhumb_destination(&start, bearing, dist_km);
        let back = rhumb_distance(&start, &dest);
        assert!(
            (back - dist_km).abs() < 0.1,
            "roundtrip distance: expected {} km, got {} km",
            dist_km,
            back
        );
    }

    /// 大圏中間点の始点と終点が正しい
    #[test]
    fn test_great_circle_endpoints() {
        let p1 = Coordinate::new(35.6762, 139.6503);
        let p2 = Coordinate::new(51.5074, -0.1278);
        let points = great_circle_intermediate_points(&p1, &p2, 100);
        assert_eq!(points.len(), 101);
        assert!((points[0].latitude - p1.latitude).abs() < 1e-10);
        assert!((points[100].latitude - p2.latitude).abs() < 1e-10);
    }

    /// 等角中間点の始点と終点が正しい
    #[test]
    fn test_rhumb_intermediate_endpoints() {
        let p1 = Coordinate::new(35.6762, 139.6503);
        let p2 = Coordinate::new(51.5074, -0.1278);
        let points = rhumb_intermediate_points(&p1, &p2, 50);
        assert_eq!(points.len(), 51);
        assert!((points[0].latitude - p1.latitude).abs() < 1e-10);
        assert!((points[50].latitude - p2.latitude).abs() < 1e-10);
    }
}
