//! 標高統計情報の計算

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// 標高統計情報
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ElevationStats {
    /// 累積上昇量（メートル）
    pub total_ascent_m: f64,
    /// 累積下降量（メートル）
    pub total_descent_m: f64,
    /// 最低標高（メートル）
    pub min_elevation_m: f64,
    /// 最高標高（メートル）
    pub max_elevation_m: f64,
}

/// 標高データ配列から統計情報を計算する
///
/// # 引数
/// * `elevations` - 標高値の配列（メートル）
///
/// # 戻り値
/// 空配列の場合は `None`
pub fn calculate_elevation_stats(elevations: &[f64]) -> Option<ElevationStats> {
    if elevations.is_empty() {
        return None;
    }

    let mut total_ascent = 0.0;
    let mut total_descent = 0.0;
    let mut min_elev = f64::INFINITY;
    let mut max_elev = f64::NEG_INFINITY;

    for &elev in elevations {
        if elev < min_elev {
            min_elev = elev;
        }
        if elev > max_elev {
            max_elev = elev;
        }
    }

    for window in elevations.windows(2) {
        let diff = window[1] - window[0];
        if diff > 0.0 {
            total_ascent += diff;
        } else {
            total_descent += -diff;
        }
    }

    Some(ElevationStats {
        total_ascent_m: total_ascent,
        total_descent_m: total_descent,
        min_elevation_m: min_elev,
        max_elevation_m: max_elev,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_returns_none() {
        assert!(calculate_elevation_stats(&[]).is_none());
    }

    #[test]
    fn test_single_element() {
        let stats = calculate_elevation_stats(&[42.0]).unwrap();
        assert_eq!(stats.total_ascent_m, 0.0);
        assert_eq!(stats.total_descent_m, 0.0);
        assert_eq!(stats.min_elevation_m, 42.0);
        assert_eq!(stats.max_elevation_m, 42.0);
    }

    #[test]
    fn test_ascending_sequence() {
        let stats = calculate_elevation_stats(&[100.0, 200.0, 300.0]).unwrap();
        assert_eq!(stats.total_ascent_m, 200.0);
        assert_eq!(stats.total_descent_m, 0.0);
        assert_eq!(stats.min_elevation_m, 100.0);
        assert_eq!(stats.max_elevation_m, 300.0);
    }

    #[test]
    fn test_descending_sequence() {
        let stats = calculate_elevation_stats(&[300.0, 200.0, 100.0]).unwrap();
        assert_eq!(stats.total_ascent_m, 0.0);
        assert_eq!(stats.total_descent_m, 200.0);
        assert_eq!(stats.min_elevation_m, 100.0);
        assert_eq!(stats.max_elevation_m, 300.0);
    }

    #[test]
    fn test_mixed_sequence() {
        // [100, 300, 200, 400]:
        //   100->300: +200 ascent
        //   300->200: -100 descent
        //   200->400: +200 ascent
        //   total_ascent=400, total_descent=100, min=100, max=400
        let stats = calculate_elevation_stats(&[100.0, 300.0, 200.0, 400.0]).unwrap();
        assert_eq!(stats.total_ascent_m, 400.0);
        assert_eq!(stats.total_descent_m, 100.0);
        assert_eq!(stats.min_elevation_m, 100.0);
        assert_eq!(stats.max_elevation_m, 400.0);
    }

    #[test]
    fn test_negative_elevations() {
        // [-10, 5, -20]: ascent=15, descent=25, min=-20, max=5
        let stats = calculate_elevation_stats(&[-10.0, 5.0, -20.0]).unwrap();
        assert_eq!(stats.total_ascent_m, 15.0);
        assert_eq!(stats.total_descent_m, 25.0);
        assert_eq!(stats.min_elevation_m, -20.0);
        assert_eq!(stats.max_elevation_m, 5.0);
    }
}
