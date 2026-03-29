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

// 主要型を再エクスポート
pub use calculator::{calculate_bearing, calculate_destination, calculate_distance};
pub use comparison::{compute_corridor_deviations, nearest_point_distance, CorridorAnalysis};
pub use coordinate::Coordinate;
pub use elevation::{calculate_elevation_stats, ElevationStats};
pub use path::{
    calculate_point_details, calculate_point_details_with_method, divide_path,
    divide_path_with_method, PathDetails, PointDetail,
};
pub use rhumb::{RhumbResult, RouteComparisonResult};
pub use vincenty::{
    VincentyDirectResult, VincentyError, VincentyInverseResult,
};

/// 経路種別
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PathType {
    /// 大圏航路（最短距離）
    #[default]
    GreatCircle,
    /// 等角航路（一定方位）
    RhumbLine,
}

/// 距離計算方式
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum DistanceMethod {
    /// Haversine公式（球体近似、高速・精度0.5%）
    #[default]
    Haversine,
    /// Vincenty公式（WGS84楕円体、精度0.5mm以内）
    Vincenty,
}
