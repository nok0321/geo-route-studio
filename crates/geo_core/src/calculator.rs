use libm::{asin, atan2, cos, sin, sqrt};

use crate::constants::EARTH_RADIUS_KM;
use crate::coordinate::Coordinate;

/// 2点間の距離をHaversine公式で計算（km）
///
/// # C++対応
/// `GeoCalculator::calculateDistance`
pub fn calculate_distance(p1: &Coordinate, p2: &Coordinate) -> f64 {
    let lat1 = Coordinate::to_radians(p1.latitude);
    let lon1 = Coordinate::to_radians(p1.longitude);
    let lat2 = Coordinate::to_radians(p2.latitude);
    let lon2 = Coordinate::to_radians(p2.longitude);

    let d_lat = lat2 - lat1;
    let d_lon = lon2 - lon1;

    let a = sin(d_lat / 2.0) * sin(d_lat / 2.0)
        + cos(lat1) * cos(lat2) * sin(d_lon / 2.0) * sin(d_lon / 2.0);

    let c = 2.0 * atan2(sqrt(a), sqrt(1.0 - a));

    EARTH_RADIUS_KM * c
}

/// 始点から方位角と距離で目的地点を計算
///
/// # 引数
/// * `start`    - 始点座標
/// * `bearing`  - 方位角（度、真北=0、時計回り）
/// * `distance` - 距離（km）
///
/// # C++対応
/// `GeoCalculator::calculateDestinationPoint`
pub fn calculate_destination(start: &Coordinate, bearing: f64, distance: f64) -> Coordinate {
    let lat1 = Coordinate::to_radians(start.latitude);
    let lon1 = Coordinate::to_radians(start.longitude);
    let bearing_rad = Coordinate::to_radians(bearing);
    let angular_dist = distance / EARTH_RADIUS_KM;

    let lat2 =
        asin(sin(lat1) * cos(angular_dist) + cos(lat1) * sin(angular_dist) * cos(bearing_rad));

    let lon2 = lon1
        + atan2(
            sin(bearing_rad) * sin(angular_dist) * cos(lat1),
            cos(angular_dist) - sin(lat1) * sin(lat2),
        );

    Coordinate::new(Coordinate::to_degrees(lat2), Coordinate::to_degrees(lon2))
}

/// 2点間の初期方位角を計算（度、真北=0）
///
/// # C++対応
/// `GeoCalculator::calculateBearing`
pub fn calculate_bearing(start: &Coordinate, end: &Coordinate) -> f64 {
    let lat1 = Coordinate::to_radians(start.latitude);
    let lon1 = Coordinate::to_radians(start.longitude);
    let lat2 = Coordinate::to_radians(end.latitude);
    let lon2 = Coordinate::to_radians(end.longitude);

    let d_lon = lon2 - lon1;

    let y = sin(d_lon) * cos(lat2);
    let x = cos(lat1) * sin(lat2) - sin(lat1) * cos(lat2) * cos(d_lon);

    Coordinate::to_degrees(atan2(y, x))
}
