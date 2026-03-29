use crate::{
    db::{models::DbWaypoint, DbConn},
    error::{AppError, Result},
    models::response::WaypointResponse,
};

/// 指定 route の waypoint を seq 昇順で取得する
pub async fn list_by_route(db: &DbConn, route_id: &str) -> Result<Vec<WaypointResponse>> {
    let rows: Vec<serde_json::Value> = db
        .query("SELECT * FROM waypoint WHERE route = type::thing('route', $id) ORDER BY seq ASC")
        .bind(("id", route_id.to_string()))
        .await?
        .take(0)?;

    rows.into_iter()
        .map(|v| {
            serde_json::from_value::<DbWaypoint>(v)
                .map_err(|e| AppError::Internal(anyhow::anyhow!("Waypoint deserialization: {e}")))
                .and_then(|w| {
                    let (lat, lon) = w.lat_lon().ok_or_else(|| {
                        AppError::Internal(anyhow::anyhow!("Invalid waypoint location"))
                    })?;
                    Ok(WaypointResponse {
                        seq: w.seq,
                        latitude: lat,
                        longitude: lon,
                        distance_from_prev: w.distance_from_prev,
                        cumulative_distance: w.cumulative_distance,
                    })
                })
        })
        .collect()
}
