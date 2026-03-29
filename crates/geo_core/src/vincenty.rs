//! Vincenty 測地線公式（WGS84 楕円体）
//!
//! 逆解法（2点間の距離・方位角）と順解法（始点・方位角・距離→終点）を提供する。
//!
//! # 参考文献
//! Vincenty, T. (1975). "Direct and Inverse Solutions of Geodesics on the
//! Ellipsoid with Application of Nested Equations". Survey Review. 23 (176): 88-93.

use crate::constants::{WGS84_A, WGS84_B, WGS84_F};
use crate::coordinate::Coordinate;
use libm::{atan2, cos, fabs, sin, sqrt, tan};

/// 最大反復回数
const MAX_ITERATIONS: u32 = 200;

/// 収束閾値
const CONVERGENCE_THRESHOLD: f64 = 1e-12;

/// Vincenty 計算エラー
#[derive(Debug, Clone, PartialEq)]
pub enum VincentyError {
    /// 対蹠点付近で反復が収束しなかった
    ConvergenceFailure,
    /// 入力座標が無効（NaN, Inf, 範囲外）
    InvalidCoordinate,
}

/// Vincenty 逆解法の結果
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VincentyInverseResult {
    /// 測地線距離（メートル）
    pub distance_m: f64,
    /// 初期方位角（度、真北=0、時計回り）
    pub azimuth1_deg: f64,
    /// 後方方位角（度）
    pub azimuth2_deg: f64,
}

/// Vincenty 順解法の結果
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VincentyDirectResult {
    /// 終点座標
    pub destination: Coordinate,
    /// 後方方位角（度）
    pub final_bearing_deg: f64,
}

/// 2点の座標が有効かチェックする
fn validate_coordinates(p1: &Coordinate, p2: &Coordinate) -> Result<(), VincentyError> {
    if !p1.is_valid() || !p2.is_valid() {
        return Err(VincentyError::InvalidCoordinate);
    }
    // NaN/Inf チェック
    if p1.latitude.is_nan()
        || p1.longitude.is_nan()
        || p2.latitude.is_nan()
        || p2.longitude.is_nan()
        || p1.latitude.is_infinite()
        || p1.longitude.is_infinite()
        || p2.latitude.is_infinite()
        || p2.longitude.is_infinite()
    {
        return Err(VincentyError::InvalidCoordinate);
    }
    Ok(())
}

/// ラジアン値を [0, 360) 度に正規化する
fn normalize_bearing(rad: f64) -> f64 {
    let deg = Coordinate::to_degrees(rad);
    let result = deg % 360.0;
    if result < 0.0 {
        result + 360.0
    } else {
        result
    }
}

/// Vincenty 逆解法: 2点間の測地線距離と方位角を求める
///
/// # 引数
/// * `p1` - 始点座標（度）
/// * `p2` - 終点座標（度）
///
/// # 戻り値
/// 測地線距離（メートル）、初期方位角、後方方位角。
/// 対蹠点付近で収束しない場合は `VincentyError::ConvergenceFailure` を返す。
pub fn inverse(
    p1: &Coordinate,
    p2: &Coordinate,
) -> Result<VincentyInverseResult, VincentyError> {
    validate_coordinates(p1, p2)?;

    let phi1 = Coordinate::to_radians(p1.latitude);
    let phi2 = Coordinate::to_radians(p2.latitude);
    let l = Coordinate::to_radians(p2.longitude - p1.longitude);

    // 同一点の場合は即座に返す
    if fabs(phi1 - phi2) < 1e-15 && fabs(l) < 1e-15 {
        return Ok(VincentyInverseResult {
            distance_m: 0.0,
            azimuth1_deg: 0.0,
            azimuth2_deg: 0.0,
        });
    }

    // Step 1: 補助緯度（Reduced Latitude）
    let u1 = atan2((1.0 - WGS84_F) * tan(phi1), 1.0);
    let u2 = atan2((1.0 - WGS84_F) * tan(phi2), 1.0);

    let sin_u1 = sin(u1);
    let cos_u1 = cos(u1);
    let sin_u2 = sin(u2);
    let cos_u2 = cos(u2);

    // Step 2-3: 反復計算
    let mut lambda = l;
    let mut sin_sigma;
    let mut cos_sigma;
    let mut sigma;
    let mut sin_alpha;
    let mut cos2_alpha;
    let mut cos_2sigma_m;

    for _ in 0..MAX_ITERATIONS {
        let sin_lambda = sin(lambda);
        let cos_lambda = cos(lambda);

        let term1 = cos_u2 * sin_lambda;
        let term2 = cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_lambda;
        sin_sigma = sqrt(term1 * term1 + term2 * term2);

        if sin_sigma < 1e-15 {
            // 同一点（もしくはほぼ同一点）
            return Ok(VincentyInverseResult {
                distance_m: 0.0,
                azimuth1_deg: 0.0,
                azimuth2_deg: 0.0,
            });
        }

        cos_sigma = sin_u1 * sin_u2 + cos_u1 * cos_u2 * cos_lambda;
        sigma = atan2(sin_sigma, cos_sigma);
        sin_alpha = cos_u1 * cos_u2 * sin_lambda / sin_sigma;
        cos2_alpha = 1.0 - sin_alpha * sin_alpha;

        cos_2sigma_m = if fabs(cos2_alpha) < 1e-15 {
            // 赤道上の2点の場合
            0.0
        } else {
            cos_sigma - 2.0 * sin_u1 * sin_u2 / cos2_alpha
        };

        let c = WGS84_F / 16.0 * cos2_alpha * (4.0 + WGS84_F * (4.0 - 3.0 * cos2_alpha));

        let lambda_prev = lambda;
        lambda = l
            + (1.0 - c)
                * WGS84_F
                * sin_alpha
                * (sigma
                    + c * sin_sigma
                        * (cos_2sigma_m
                            + c * cos_sigma
                                * (-1.0 + 2.0 * cos_2sigma_m * cos_2sigma_m)));

        if fabs(lambda - lambda_prev) < CONVERGENCE_THRESHOLD {
            // Step 4: 距離計算
            let u_sq = cos2_alpha * (WGS84_A * WGS84_A - WGS84_B * WGS84_B)
                / (WGS84_B * WGS84_B);

            let a_coeff = 1.0
                + u_sq / 16384.0
                    * (4096.0 + u_sq * (-768.0 + u_sq * (320.0 - 175.0 * u_sq)));

            let b_coeff =
                u_sq / 1024.0 * (256.0 + u_sq * (-128.0 + u_sq * (74.0 - 47.0 * u_sq)));

            let delta_sigma = b_coeff
                * sin_sigma
                * (cos_2sigma_m
                    + b_coeff / 4.0
                        * (cos_sigma * (-1.0 + 2.0 * cos_2sigma_m * cos_2sigma_m)
                            - b_coeff / 6.0
                                * cos_2sigma_m
                                * (-3.0 + 4.0 * sin_sigma * sin_sigma)
                                * (-3.0 + 4.0 * cos_2sigma_m * cos_2sigma_m)));

            let distance_m = WGS84_B * a_coeff * (sigma - delta_sigma);

            // 方位角
            let sin_lambda = sin(lambda);
            let cos_lambda = cos(lambda);

            let alpha1 = atan2(
                cos_u2 * sin_lambda,
                cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_lambda,
            );
            let alpha2 = atan2(
                cos_u1 * sin_lambda,
                -sin_u1 * cos_u2 + cos_u1 * sin_u2 * cos_lambda,
            );

            return Ok(VincentyInverseResult {
                distance_m,
                azimuth1_deg: normalize_bearing(alpha1),
                azimuth2_deg: normalize_bearing(alpha2),
            });
        }
    }

    // 反復が収束しなかった
    Err(VincentyError::ConvergenceFailure)
}

/// Vincenty 順解法: 始点・方位角・距離から終点を求める
///
/// # 引数
/// * `start` - 始点座標（度）
/// * `bearing_deg` - 初期方位角（度、真北=0、時計回り）
/// * `distance_m` - 距離（メートル）
///
/// # 戻り値
/// 終点座標と後方方位角。
pub fn direct(
    start: &Coordinate,
    bearing_deg: f64,
    distance_m: f64,
) -> Result<VincentyDirectResult, VincentyError> {
    if !start.is_valid()
        || start.latitude.is_nan()
        || start.longitude.is_nan()
        || bearing_deg.is_nan()
        || distance_m.is_nan()
        || start.latitude.is_infinite()
        || start.longitude.is_infinite()
        || bearing_deg.is_infinite()
        || distance_m.is_infinite()
    {
        return Err(VincentyError::InvalidCoordinate);
    }

    // 距離0の場合は始点をそのまま返す
    if fabs(distance_m) < 1e-10 {
        return Ok(VincentyDirectResult {
            destination: *start,
            final_bearing_deg: bearing_deg,
        });
    }

    let phi1 = Coordinate::to_radians(start.latitude);
    let alpha1 = Coordinate::to_radians(bearing_deg);

    let sin_alpha1 = sin(alpha1);
    let cos_alpha1 = cos(alpha1);

    // Step 1: 補助緯度
    let tan_u1 = (1.0 - WGS84_F) * tan(phi1);
    let cos_u1 = 1.0 / sqrt(1.0 + tan_u1 * tan_u1);
    let sin_u1 = tan_u1 * cos_u1;

    let sigma1 = atan2(tan_u1, cos_alpha1);
    let sin_alpha = cos_u1 * sin_alpha1;
    let cos2_alpha = 1.0 - sin_alpha * sin_alpha;

    let u_sq = cos2_alpha * (WGS84_A * WGS84_A - WGS84_B * WGS84_B) / (WGS84_B * WGS84_B);

    // Step 2: A, B 係数
    let a_coeff = 1.0
        + u_sq / 16384.0 * (4096.0 + u_sq * (-768.0 + u_sq * (320.0 - 175.0 * u_sq)));
    let b_coeff = u_sq / 1024.0 * (256.0 + u_sq * (-128.0 + u_sq * (74.0 - 47.0 * u_sq)));

    // Step 3: 反復で sigma を求める
    let mut sigma = distance_m / (WGS84_B * a_coeff);
    let mut sigma_prev;

    for _ in 0..MAX_ITERATIONS {
        let two_sigma_m = 2.0 * sigma1 + sigma;
        let cos_2sigma_m = cos(two_sigma_m);
        let sin_sigma = sin(sigma);
        let cos_sigma = cos(sigma);

        let delta_sigma = b_coeff
            * sin_sigma
            * (cos_2sigma_m
                + b_coeff / 4.0
                    * (cos_sigma * (-1.0 + 2.0 * cos_2sigma_m * cos_2sigma_m)
                        - b_coeff / 6.0
                            * cos_2sigma_m
                            * (-3.0 + 4.0 * sin_sigma * sin_sigma)
                            * (-3.0 + 4.0 * cos_2sigma_m * cos_2sigma_m)));

        sigma_prev = sigma;
        sigma = distance_m / (WGS84_B * a_coeff) + delta_sigma;

        if fabs(sigma - sigma_prev) < CONVERGENCE_THRESHOLD {
            break;
        }
    }

    // Step 4: 終点座標
    let sin_sigma = sin(sigma);
    let cos_sigma = cos(sigma);
    let two_sigma_m = 2.0 * sigma1 + sigma;
    let cos_2sigma_m = cos(two_sigma_m);

    let phi2 = atan2(
        sin_u1 * cos_sigma + cos_u1 * sin_sigma * cos_alpha1,
        (1.0 - WGS84_F)
            * sqrt(
                sin_alpha * sin_alpha
                    + (sin_u1 * sin_sigma - cos_u1 * cos_sigma * cos_alpha1)
                        * (sin_u1 * sin_sigma - cos_u1 * cos_sigma * cos_alpha1),
            ),
    );

    let lambda = atan2(
        sin_sigma * sin_alpha1,
        cos_u1 * cos_sigma - sin_u1 * sin_sigma * cos_alpha1,
    );

    let c = WGS84_F / 16.0 * cos2_alpha * (4.0 + WGS84_F * (4.0 - 3.0 * cos2_alpha));

    let l_val = lambda
        - (1.0 - c)
            * WGS84_F
            * sin_alpha
            * (sigma
                + c * sin_sigma
                    * (cos_2sigma_m
                        + c * cos_sigma * (-1.0 + 2.0 * cos_2sigma_m * cos_2sigma_m)));

    let lon2 = Coordinate::to_radians(start.longitude) + l_val;

    // 後方方位角
    let alpha2 = atan2(
        sin_alpha,
        -sin_u1 * sin_sigma + cos_u1 * cos_sigma * cos_alpha1,
    );

    Ok(VincentyDirectResult {
        destination: Coordinate::new(Coordinate::to_degrees(phi2), Coordinate::to_degrees(lon2)),
        final_bearing_deg: normalize_bearing(alpha2),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 同一点の距離は0
    #[test]
    fn test_same_point() {
        let p = Coordinate::new(35.0, 139.0);
        let result = inverse(&p, &p).unwrap();
        assert!(result.distance_m.abs() < 1e-6);
    }

    /// 赤道上の2点（1度 ≈ 111.319 km）
    #[test]
    fn test_equatorial_one_degree() {
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(0.0, 1.0);
        let result = inverse(&p1, &p2).unwrap();
        let dist_km = result.distance_m / 1000.0;
        assert!(
            (dist_km - 111.319).abs() < 0.01,
            "赤道1度の距離: expected ~111.319 km, got {} km",
            dist_km
        );
    }

    /// 東京-大阪（短距離: Haversineとほぼ一致するはず）
    #[test]
    fn test_tokyo_osaka_short() {
        let tokyo = Coordinate::new(35.6762, 139.6503);
        let osaka = Coordinate::new(34.6937, 135.5023);
        let v = inverse(&tokyo, &osaka).unwrap();
        let h = crate::calculator::calculate_distance(&tokyo, &osaka);
        let v_km = v.distance_m / 1000.0;
        // 短距離では差が小さい（< 1.0 km）
        assert!(
            (v_km - h).abs() < 1.0,
            "Vincenty={} km, Haversine={} km, diff={} km",
            v_km,
            h,
            (v_km - h).abs()
        );
    }

    /// 東京-ニューヨーク（長距離）
    #[test]
    fn test_long_distance_tokyo_newyork() {
        let tokyo = Coordinate::new(35.6762, 139.6503);
        let ny = Coordinate::new(40.7128, -74.0060);
        let result = inverse(&tokyo, &ny).unwrap();
        let dist_km = result.distance_m / 1000.0;
        // 東京-NY は約 10,838 km
        assert!(
            (dist_km - 10838.0).abs() < 50.0,
            "Tokyo-NY distance: {} km",
            dist_km
        );
    }

    /// 順解法→逆解法のラウンドトリップ
    #[test]
    fn test_direct_inverse_roundtrip() {
        let start = Coordinate::new(35.6762, 139.6503);
        let bearing = 45.0;
        let dist_m = 100_000.0;
        let dest = direct(&start, bearing, dist_m).unwrap();
        let back = inverse(&start, &dest.destination).unwrap();
        assert!(
            (back.distance_m - dist_m).abs() < 0.01,
            "Roundtrip distance: expected {} m, got {} m",
            dist_m,
            back.distance_m
        );
    }

    /// 対蹠点付近で収束失敗を返す
    #[test]
    fn test_near_antipodal_convergence_failure() {
        let p1 = Coordinate::new(0.5, 0.0);
        let p2 = Coordinate::new(-0.5, 179.7);
        let result = inverse(&p1, &p2);
        // 対蹠点付近では収束失敗する可能性がある
        // ただし、完全な対蹠点でなければ収束する場合もある
        // ここでは結果がOKでもErrでも許容するが、パニックしないことを確認
        match result {
            Ok(r) => assert!(r.distance_m > 0.0),
            Err(e) => assert_eq!(e, VincentyError::ConvergenceFailure),
        }
    }

    /// 無効座標でエラーを返す
    #[test]
    fn test_invalid_coordinate() {
        let p1 = Coordinate::new(91.0, 0.0);
        let p2 = Coordinate::new(0.0, 0.0);
        assert_eq!(inverse(&p1, &p2), Err(VincentyError::InvalidCoordinate));
    }

    /// 順解法: 距離0は始点を返す
    #[test]
    fn test_direct_zero_distance() {
        let start = Coordinate::new(35.0, 139.0);
        let result = direct(&start, 90.0, 0.0).unwrap();
        assert!((result.destination.latitude - start.latitude).abs() < 1e-10);
        assert!((result.destination.longitude - start.longitude).abs() < 1e-10);
    }

    /// 順解法: 赤道上を東に111.319km → 経度1度移動
    #[test]
    fn test_direct_equatorial_eastward() {
        let start = Coordinate::new(0.0, 0.0);
        let result = direct(&start, 90.0, 111_319.0).unwrap();
        // 赤道上を東に → 緯度はほぼ0、経度は約1度
        assert!(
            result.destination.latitude.abs() < 0.01,
            "lat={}",
            result.destination.latitude
        );
        assert!(
            (result.destination.longitude - 1.0).abs() < 0.01,
            "lon={}",
            result.destination.longitude
        );
    }

    /// 北極方面へ向かう計算
    #[test]
    fn test_direct_northward() {
        let start = Coordinate::new(0.0, 0.0);
        let dist_m = 10_000_000.0; // 10,000 km
        let result = direct(&start, 0.0, dist_m).unwrap();
        // 北向き10000km → 緯度は約90度に近い
        assert!(
            result.destination.latitude > 80.0,
            "lat={}",
            result.destination.latitude
        );
    }
}
