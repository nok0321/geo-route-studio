#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// 地理座標（緯度・経度）
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Coordinate {
    /// 緯度（度単位、北緯がプラス、範囲: -90.0 ～ 90.0）
    pub latitude: f64,
    /// 経度（度単位、東経がプラス、範囲: -180.0 ～ 180.0）
    pub longitude: f64,
}

impl Coordinate {
    /// 新しい座標を作成する
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
        }
    }

    /// 度 → ラジアン変換
    #[inline]
    pub fn to_radians(degrees: f64) -> f64 {
        degrees * core::f64::consts::PI / 180.0
    }

    /// ラジアン → 度変換
    #[inline]
    pub fn to_degrees(radians: f64) -> f64 {
        radians * 180.0 / core::f64::consts::PI
    }

    /// 入力値バリデーション
    ///
    /// NaN・Infinity も無効値として拒否する。
    /// `f64` は NaN との比較が常に `false` を返すため、
    /// 範囲チェックだけでは NaN を通過させてしまう点に注意。
    pub fn is_valid(&self) -> bool {
        self.latitude.is_finite()
            && self.longitude.is_finite()
            && self.latitude >= -90.0
            && self.latitude <= 90.0
            && self.longitude >= -180.0
            && self.longitude <= 180.0
    }
}
