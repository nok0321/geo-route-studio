# 設計書 01: geo_core クレート

## 概要

C++の地理計算ロジックをRustに移植した共有ライブラリ。
`no_std` + `alloc` 対応とし、バックエンドとWASMの両方から使い回す。

---

## Cargo.toml

```toml
[package]
name = "geo_core"
version = "0.1.0"
edition = "2021"

[lib]
# デフォルト rlib のみ（cdylibはgeo_wasmクレート側で設定）

[dependencies]
# no_std 対応のため libm で数学関数を提供
libm = "0.2"

# serde は optional feature として提供
serde = { version = "1.0", features = ["derive"], optional = true }

[features]
default = []
serde = ["dep:serde"]
```

---

## モジュール構成

```
crates/geo_core/src/
├── lib.rs           # pub use で公開API集約、PathType/DistanceMethod enum
├── coordinate.rs    # Coordinate 構造体
├── calculator.rs    # GeoCalculator（距離・方位角・目的地点）
├── path.rs          # PathDivider, PointDetail, PathDetails
│                    # divide_path_with_method, calculate_point_details_with_method
├── constants.rs     # 定数（地球半径等）
├── vincenty.rs      # Vincenty 楕円体モデル（F04）inverse/direct
├── rhumb.rs         # 等角航路計算（F05）rhumb_distance_bearing, compare_routes 等
├── voronoi.rs       # ボロノイ図・ドロネー三角形分割（F06）
├── elevation.rs     # 標高統計計算（F01）calculate_elevation_stats, ElevationStats
└── comparison.rs    # コリドー偏差解析（F03）nearest_point_distance, compute_corridor_deviations
```

### lib.rs — 公開 API

```rust
// 列挙型
pub enum PathType { GreatCircle, RhumbLine }
pub enum DistanceMethod { Haversine, Vincenty }

// base
pub use calculator::{calculate_bearing, calculate_destination, calculate_distance};
pub use coordinate::Coordinate;
pub use path::{calculate_point_details, calculate_point_details_with_method,
               divide_path, divide_path_with_method, PathDetails, PointDetail};

// Feature 拡張（実装済み）
pub use elevation::{calculate_elevation_stats, ElevationStats};              // F01
pub use comparison::{compute_corridor_deviations, nearest_point_distance,    // F03
                     CorridorAnalysis};
pub use vincenty::{VincentyDirectResult, VincentyError, VincentyInverseResult}; // F04
pub use rhumb::{RhumbResult, RouteComparisonResult};                         // F05
// voronoi は pub mod voronoi として公開（型が多いため直接 pub use しない）
```

---

## constants.rs

```rust
/// 地球の平均半径（キロメートル）
pub const EARTH_RADIUS_KM: f64 = 6371.0;

// --- WGS84 楕円体定数 ---

/// WGS84 長半径・赤道半径（メートル）
pub const WGS84_A: f64 = 6_378_137.0;

/// WGS84 扁平率
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;

/// WGS84 短半径・極半径（メートル）
pub const WGS84_B: f64 = WGS84_A * (1.0 - WGS84_F);
```

---

## coordinate.rs

C++ `Coordinate` 構造体に対応。

```rust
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
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self { latitude, longitude }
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
```

---

## calculator.rs

C++ `GeoCalculator` クラスのメソッドをフリー関数として実装。

```rust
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
pub fn calculate_destination(
    start: &Coordinate,
    bearing: f64,
    distance: f64,
) -> Coordinate {
    let lat1 = Coordinate::to_radians(start.latitude);
    let lon1 = Coordinate::to_radians(start.longitude);
    let bearing_rad = Coordinate::to_radians(bearing);
    let angular_dist = distance / EARTH_RADIUS_KM;

    let lat2 = asin(
        sin(lat1) * cos(angular_dist)
            + cos(lat1) * sin(angular_dist) * cos(bearing_rad),
    );

    let lon2 = lon1
        + atan2(
            sin(bearing_rad) * sin(angular_dist) * cos(lat1),
            cos(angular_dist) - sin(lat1) * sin(lat2),
        );

    Coordinate::new(
        Coordinate::to_degrees(lat2),
        Coordinate::to_degrees(lon2),
    )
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
```

---

## path.rs

C++ `PathDivider`, `PointDetail`, `PathDetails`, `calculatePointDetails` に対応。

```rust
extern crate alloc;
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::calculator::{calculate_bearing, calculate_destination, calculate_distance};
use crate::coordinate::Coordinate;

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
///   0.0 以下を渡すと `while current < total` が無限ループになるため、
///   呼び出し側（APIバリデーション・WASMラッパー）で事前チェックすること。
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
    debug_assert!(division_length_km > 0.0, "division_length_km must be > 0");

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
```

---

## lib.rs

```rust
#![no_std]
extern crate alloc;

pub mod calculator;
pub mod comparison;
pub mod constants;
pub mod coordinate;
pub mod elevation;
pub mod path;
pub mod rhumb;
pub mod vincenty;
pub mod voronoi;

// 列挙型
pub enum PathType { GreatCircle, RhumbLine }
pub enum DistanceMethod { Haversine, Vincenty }

// base
pub use calculator::{calculate_bearing, calculate_destination, calculate_distance};
pub use coordinate::Coordinate;
pub use path::{calculate_point_details, calculate_point_details_with_method,
               divide_path, divide_path_with_method, PathDetails, PointDetail};

// Feature 拡張
pub use elevation::{calculate_elevation_stats, ElevationStats};              // F01
pub use comparison::{compute_corridor_deviations, nearest_point_distance,    // F03
                     CorridorAnalysis};
pub use vincenty::{VincentyDirectResult, VincentyError, VincentyInverseResult}; // F04
pub use rhumb::{RhumbResult, RouteComparisonResult};                         // F05
// voronoi は pub mod voronoi として公開（型が多いため直接 pub use しない）
```

---

## C++ → Rust 対応表

| C++ クラス / 関数 | Rust モジュール / 関数 |
|---|---|
| `Coordinate` 構造体 | `coordinate::Coordinate` |
| `Coordinate::toRadians` | `Coordinate::to_radians` |
| `GeoCalculator::calculateDistance` | `calculator::calculate_distance` |
| `GeoCalculator::calculateBearing` | `calculator::calculate_bearing` |
| `GeoCalculator::calculateDestinationPoint` | `calculator::calculate_destination` |
| `PathDivider::dividePath` | `path::divide_path` |
| `PointDetail` 構造体 | `path::PointDetail` |
| `PathDetails` 構造体 | `path::PathDetails` |
| `calculatePointDetails` | `path::calculate_point_details` |
| `FileReader` | backend クレート側で実装 |
| `OutputFormatter` | frontend 側で表示 |

---

## テスト方針

`tests/` ディレクトリにC++の動作を保証する統合テストを配置。

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use geo_core::{calculate_distance, Coordinate};

    #[test]
    fn test_distance_tokyo_osaka() {
        let tokyo  = Coordinate::new(35.6762, 139.6503);
        let osaka  = Coordinate::new(34.6937, 135.5023);
        let dist   = calculate_distance(&tokyo, &osaka);
        // 実距離 約 402 km
        assert!((dist - 402.0).abs() < 5.0, "dist={dist}");
    }

    #[test]
    fn test_divide_path_count() {
        let start = Coordinate::new(35.0, 139.0);
        let end   = Coordinate::new(35.1, 139.1);
        let pts   = divide_path(&start, &end, 5.0);
        // 約 14 km なので 5km 間隔で割ると始点・終点含め数点
        assert!(pts.len() >= 2);
        assert_eq!(pts.first().unwrap().latitude, start.latitude);
        assert_eq!(pts.last().unwrap().latitude, end.latitude);
    }
}
```
