use serde::{Deserialize, Serialize};

/// `route` テーブルに対応する Rust 型
/// SurrealDB からは serde_json::Value で受け取り、from_value で変換する
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbRoute {
    /// "route:xxxx" 形式の文字列、またはオブジェクト形式
    pub id: serde_json::Value,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub division_km: f64,
    pub segment_count: i64,
    /// GeoJSON LineString
    pub path: Option<serde_json::Value>,
    /// GeoJSON Point 配列 [[lon, lat], ...]
    pub input_coordinates: Vec<serde_json::Value>,
    pub created_at: serde_json::Value,
    pub updated_at: serde_json::Value,
}

impl DbRoute {
    /// SurrealDB ID を "table:id" 形式の文字列で返す
    pub fn id_str(&self) -> String {
        surreal_id_to_string(&self.id)
    }

    pub fn created_at_str(&self) -> String {
        value_to_str(&self.created_at)
    }

    pub fn updated_at_str(&self) -> String {
        value_to_str(&self.updated_at)
    }
}

/// `waypoint` テーブルに対応する Rust 型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbWaypoint {
    pub id: serde_json::Value,
    pub route: serde_json::Value,
    /// GeoJSON Point: { type: "Point", coordinates: [lon, lat] }
    pub location: serde_json::Value,
    pub seq: i64,
    pub distance_from_prev: f64,
    pub cumulative_distance: f64,
}

impl DbWaypoint {
    /// GeoJSON Point の (latitude, longitude) を返す
    pub fn lat_lon(&self) -> Option<(f64, f64)> {
        let coords = self.location.get("coordinates")?;
        let lon = coords.get(0)?.as_f64()?;
        let lat = coords.get(1)?.as_f64()?;
        Some((lat, lon))
    }
}

/// route + waypoints を一度に取得するクエリ結果型
#[derive(Debug, Deserialize)]
pub struct DbRouteWithWaypoints {
    pub id: serde_json::Value,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub division_km: f64,
    pub segment_count: i64,
    pub path: Option<serde_json::Value>,
    #[serde(default)]
    pub input_coordinates: Vec<serde_json::Value>,
    pub created_at: serde_json::Value,
    pub updated_at: serde_json::Value,
    #[serde(default)]
    pub waypoints: Vec<DbWaypoint>,
}

impl DbRouteWithWaypoints {
    pub fn id_str(&self) -> String {
        surreal_id_to_string(&self.id)
    }
    pub fn created_at_str(&self) -> String {
        value_to_str(&self.created_at)
    }
    pub fn updated_at_str(&self) -> String {
        value_to_str(&self.updated_at)
    }
}

// ---------------------------------------------------------------------------
// 共通ヘルパー
// ---------------------------------------------------------------------------

/// SurrealDB の ID Value を "table:id" 形式の文字列に変換する
pub fn surreal_id_to_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(map) => {
            // {"tb": "route", "id": "xxx"} または {"tb": "route", "id": {"String": "xxx"}}
            let tb = map.get("tb").and_then(|v| v.as_str()).unwrap_or("record");
            let id_part = map
                .get("id")
                .map(|id| {
                    if let Some(s) = id.as_str() {
                        s.to_string()
                    } else if let Some(obj) = id.as_object() {
                        obj.get("String")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| id.to_string().trim_matches('"').to_string())
                    } else {
                        id.to_string()
                    }
                })
                .unwrap_or_default();
            format!("{tb}:{id_part}")
        }
        other => other.to_string(),
    }
}

pub fn value_to_str(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
