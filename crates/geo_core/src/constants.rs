/// 地球の平均半径（キロメートル）
pub const EARTH_RADIUS_KM: f64 = 6371.0;

// --- WGS84 楕円体定数 ---

/// WGS84 長半径・赤道半径（メートル）
pub const WGS84_A: f64 = 6_378_137.0;

/// WGS84 扁平率
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;

/// WGS84 短半径・極半径（メートル）
pub const WGS84_B: f64 = WGS84_A * (1.0 - WGS84_F);
