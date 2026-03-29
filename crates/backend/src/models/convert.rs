//! 座標変換ユーティリティ（geo_core ↔ SurrealDB/GeoJSON 形式）
//!
//! # 座標系の注意点
//! - geo_core: `Coordinate { latitude, longitude }` （別フィールド）
//! - SurrealDB / GeoJSON: `[longitude, latitude]` 順（GeoJSON 標準）
//! - API リクエスト/レスポンス: `{ latitude, longitude }` 明示的フィールド名
//!
//! **変換はここで一元管理し、他の場所では行わない。**

use geo_core::Coordinate;

/// geo_core::Coordinate → SurrealDB/GeoJSON 用タプル (lon, lat)
pub fn to_geojson_point(c: &Coordinate) -> (f64, f64) {
    (c.longitude, c.latitude)
}

/// geo_core::Coordinate → GeoJSON 用配列 [lon, lat]（JSON シリアライズ向け）
pub fn to_geojson_coord_array(c: &Coordinate) -> [f64; 2] {
    [c.longitude, c.latitude]
}

/// geo_core::Coordinate → GeoJSON Point JSON Value
pub fn to_geojson_point_value(c: &Coordinate) -> serde_json::Value {
    serde_json::json!({
        "type": "Point",
        "coordinates": [c.longitude, c.latitude]
    })
}

/// SurrealDB/GeoJSON タプル (lon, lat) → geo_core::Coordinate
pub fn from_geojson_point(lon: f64, lat: f64) -> Coordinate {
    Coordinate::new(lat, lon)
}

/// GeoJSON Point JSON Value から Coordinate を抽出する
pub fn coord_from_geojson(v: &serde_json::Value) -> Option<Coordinate> {
    let coords = v.get("coordinates")?;
    let lon = coords.get(0)?.as_f64()?;
    let lat = coords.get(1)?.as_f64()?;
    Some(Coordinate::new(lat, lon))
}

/// GeoJSON Point JSON Value から [lon, lat] タプルを抽出する
pub fn lon_lat_from_geojson(v: &serde_json::Value) -> Option<(f64, f64)> {
    let coords = v.get("coordinates")?;
    let lon = coords.get(0)?.as_f64()?;
    let lat = coords.get(1)?.as_f64()?;
    Some((lon, lat))
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo_core::Coordinate;

    /// to_geojson_point は (longitude, latitude) 順で返すこと
    #[test]
    fn test_to_geojson_point_swaps_lon_lat() {
        let c = Coordinate::new(35.68, 139.77);
        let (lon, lat) = to_geojson_point(&c);
        assert_eq!(lon, 139.77, "first element must be longitude");
        assert_eq!(lat, 35.68, "second element must be latitude");
    }

    /// to_geojson_coord_array は [longitude, latitude] 順の配列を返すこと
    #[test]
    fn test_to_geojson_coord_array_order() {
        let c = Coordinate::new(35.68, 139.77);
        let arr = to_geojson_coord_array(&c);
        assert_eq!(arr[0], 139.77, "[0] is longitude (GeoJSON standard)");
        assert_eq!(arr[1], 35.68, "[1] is latitude");
    }

    /// to_geojson_point_value は GeoJSON Point 構造を返し、座標順が正しいこと
    #[test]
    fn test_to_geojson_point_value_structure() {
        let c = Coordinate::new(35.68, 139.77);
        let v = to_geojson_point_value(&c);
        assert_eq!(v["type"], "Point");
        assert_eq!(v["coordinates"][0].as_f64().unwrap(), 139.77, "lon first");
        assert_eq!(v["coordinates"][1].as_f64().unwrap(), 35.68, "lat second");
    }

    /// from_geojson_point(lon, lat) が Coordinate { latitude, longitude } に正しく変換すること
    #[test]
    fn test_from_geojson_point_swaps_back() {
        let c = from_geojson_point(139.77, 35.68);
        assert_eq!(c.longitude, 139.77);
        assert_eq!(c.latitude, 35.68);
    }

    /// to_geojson_point_value → coord_from_geojson のラウンドトリップ
    #[test]
    fn test_coord_from_geojson_roundtrip() {
        let c_orig = Coordinate::new(35.68, 139.77);
        let value = to_geojson_point_value(&c_orig);
        let c_restored = coord_from_geojson(&value).unwrap();
        assert!((c_restored.latitude - c_orig.latitude).abs() < 1e-9);
        assert!((c_restored.longitude - c_orig.longitude).abs() < 1e-9);
    }

    /// coordinates フィールドがない場合は None を返すこと
    #[test]
    fn test_coord_from_geojson_missing_field_returns_none() {
        let v = serde_json::json!({ "type": "Point" });
        assert!(coord_from_geojson(&v).is_none());
    }

    /// lon_lat_from_geojson は (longitude, latitude) のタプルを返すこと
    #[test]
    fn test_lon_lat_from_geojson_order() {
        let v = serde_json::json!({
            "type": "Point",
            "coordinates": [139.77, 35.68]
        });
        let (lon, lat) = lon_lat_from_geojson(&v).unwrap();
        assert_eq!(lon, 139.77);
        assert_eq!(lat, 35.68);
    }

    /// 負値座標（南半球・東経）でも変換が正しいこと
    #[test]
    fn test_negative_latitude_coordinate() {
        let c = Coordinate::new(-33.87, 151.21); // シドニー
        let arr = to_geojson_coord_array(&c);
        assert_eq!(arr[0], 151.21, "longitude first");
        assert_eq!(arr[1], -33.87, "negative latitude preserved");
    }
}
