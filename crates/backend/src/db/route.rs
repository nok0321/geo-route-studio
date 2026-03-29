use geo_core::{calculate_point_details, divide_path, Coordinate};

use crate::{
    db::{models::DbRoute, models::DbWaypoint, DbConn},
    error::{AppError, Result},
    models::{
        convert::{coord_from_geojson, lon_lat_from_geojson, to_geojson_coord_array, to_geojson_point_value},
        request::CreateRouteRequest,
        response::{RouteDetail, RouteMeta, RouteSummary, WaypointResponse, WaypointSummary},
    },
};

// ---------------------------------------------------------------------------
// 経路作成（waypoint 込み）
// ---------------------------------------------------------------------------

pub async fn create_with_waypoints(db: &DbConn, req: CreateRouteRequest) -> Result<RouteSummary> {
    let input_coords: Vec<Coordinate> = req
        .coordinates
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    let all_points = build_path_points(&input_coords, req.division_km);
    let details = calculate_point_details(&all_points);

    let line_coords: Vec<[f64; 2]> = all_points
        .iter()
        .map(to_geojson_coord_array)
        .collect();
    let path = serde_json::json!({
        "type": "LineString",
        "coordinates": line_coords,
    });

    let input_geojson: Vec<serde_json::Value> = req
        .coordinates
        .iter()
        .map(|c| to_geojson_point_value(&Coordinate::new(c.latitude, c.longitude)))
        .collect();

    let segment_count = (req.coordinates.len() - 1) as i64;
    let now = chrono::Utc::now().to_rfc3339();

    let route_val: Option<serde_json::Value> = db
        .create("route")
        .content(serde_json::json!({
            "name": req.name,
            "description": req.description,
            "total_distance_km": details.total_distance,
            "division_km": req.division_km,
            "segment_count": segment_count,
            "input_coordinates": input_geojson,
            "path": path,
            // SCHEMALESS なので DEFAULT が効かない → 明示的に設定する
            "created_at": now,
            "updated_at": now,
        }))
        .await?;

    let route: DbRoute = serde_json::from_value(
        route_val.ok_or_else(|| AppError::Internal(anyhow::anyhow!("Failed to create route")))?,
    )
    .map_err(|e| AppError::Internal(anyhow::anyhow!("Route deserialization failed: {e}")))?;

    insert_waypoints(db, &route, &details.points).await?;

    let id = route.id_str();
    let created_at = route.created_at_str();

    Ok(RouteSummary {
        id,
        name: req.name,
        description: req.description,
        total_distance_km: details.total_distance,
        segment_count,
        division_km: req.division_km,
        waypoint_count: details.points.len(),
        created_at,
    })
}

// ---------------------------------------------------------------------------
// 一覧取得
// ---------------------------------------------------------------------------

pub async fn list(db: &DbConn, limit: u32, offset: u32) -> Result<Vec<RouteSummary>> {
    let rows: Vec<serde_json::Value> = db
        .query("SELECT * FROM route ORDER BY created_at DESC LIMIT $limit START $offset")
        .bind(("limit", limit))
        .bind(("offset", offset))
        .await?
        .take(0)?;

    rows.into_iter()
        .map(|v| {
            serde_json::from_value::<DbRoute>(v)
                .map(db_route_to_summary)
                .map_err(|e| AppError::Internal(anyhow::anyhow!("Route deserialization: {e}")))
        })
        .collect()
}

pub async fn count(db: &DbConn) -> Result<u64> {
    let result: Option<serde_json::Value> = db
        .query("SELECT count() FROM route GROUP ALL")
        .await?
        .take(0)?;

    Ok(result
        .and_then(|v| v.get("count").and_then(|c| c.as_u64()))
        .unwrap_or(0))
}

// ---------------------------------------------------------------------------
// 詳細取得（waypoint 込み）
// ---------------------------------------------------------------------------

pub async fn find_with_waypoints(db: &DbConn, id: &str) -> Result<Option<RouteDetail>> {
    // route レコードを直接 select
    let route_val: Option<serde_json::Value> = db.select(("route", id)).await?;
    let route = match route_val {
        None => return Ok(None),
        Some(v) => serde_json::from_value::<DbRoute>(v)
            .map_err(|e| AppError::Internal(anyhow::anyhow!("Route deserialization: {e}")))?,
    };

    // waypoint を別クエリで取得
    let wp_rows: Vec<serde_json::Value> = db
        .query("SELECT * FROM waypoint WHERE route = $rid ORDER BY seq ASC")
        .bind(("rid", route.id.clone()))
        .await?
        .take(0)?;

    let waypoints: Vec<WaypointResponse> = wp_rows
        .into_iter()
        .filter_map(|v| {
            let w: DbWaypoint = serde_json::from_value(v).ok()?;
            let (lat, lon) = w.lat_lon()?;
            Some(WaypointResponse {
                seq: w.seq,
                latitude: lat,
                longitude: lon,
                distance_from_prev: w.distance_from_prev,
                cumulative_distance: w.cumulative_distance,
            })
        })
        .collect();

    let input_coords: Vec<(f64, f64)> = route
        .input_coordinates
        .iter()
        .filter_map(lon_lat_from_geojson)
        .collect();

    let id_str = route.id_str();
    let created_at = route.created_at_str();
    let updated_at = route.updated_at_str();

    Ok(Some(RouteDetail {
        id: id_str,
        name: route.name,
        description: route.description,
        total_distance_km: route.total_distance_km,
        division_km: route.division_km,
        segment_count: route.segment_count,
        input_coordinates: input_coords,
        path: route.path,
        waypoints,
        created_at,
        updated_at,
    }))
}

// ---------------------------------------------------------------------------
// メタ情報更新
// ---------------------------------------------------------------------------

pub async fn update_meta(
    db: &DbConn,
    id: &str,
    body: crate::models::request::UpdateRouteRequest,
) -> Result<Option<RouteMeta>> {
    let mut patch = serde_json::json!({
        "updated_at": chrono::Utc::now().to_rfc3339(),
    });
    if let Some(name) = &body.name {
        patch["name"] = serde_json::Value::String(name.clone());
    }
    if let Some(desc) = &body.description {
        patch["description"] = serde_json::Value::String(desc.clone());
    }

    let updated: Option<serde_json::Value> = db.update(("route", id)).merge(patch).await?;

    match updated {
        None => Ok(None),
        Some(v) => {
            let r: DbRoute = serde_json::from_value(v).map_err(|e| {
                AppError::Internal(anyhow::anyhow!("RouteMeta deserialization: {e}"))
            })?;
            let id_str = r.id_str();
            let updated_at = r.updated_at_str();
            Ok(Some(RouteMeta {
                id: id_str,
                name: r.name,
                description: r.description,
                updated_at,
            }))
        }
    }
}

// ---------------------------------------------------------------------------
// 削除
// ---------------------------------------------------------------------------

pub async fn delete_with_waypoints(db: &DbConn, id: &str) -> Result<()> {
    // waypoint を削除（type::record() で文字列を Record ID に変換して比較、SurrealDB 3）
    let id_owned = id.to_string();
    db.query("DELETE waypoint WHERE route = type::record('route', $id)")
        .bind(("id", id_owned))
        .await?;
    // route 本体を削除（SDK の tuple 記法で Record ID を直接指定）
    let _: Option<serde_json::Value> = db.delete(("route", id)).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Waypoint 再計算
// ---------------------------------------------------------------------------

pub async fn recalculate_waypoints(
    db: &DbConn,
    id: &str,
    division_km: f64,
) -> Result<WaypointSummary> {
    let route_val: Option<serde_json::Value> = db.select(("route", id)).await?;
    let route: DbRoute = serde_json::from_value(
        route_val.ok_or_else(|| AppError::NotFound(format!("route not found: {id}")))?,
    )
    .map_err(|e| AppError::Internal(anyhow::anyhow!("Route deserialization: {e}")))?;

    let input_coords: Vec<Coordinate> = route
        .input_coordinates
        .iter()
        .filter_map(coord_from_geojson)
        .collect();

    if input_coords.len() < 2 {
        return Err(AppError::BadRequest(
            "route has insufficient input_coordinates".into(),
        ));
    }

    let all_points = build_path_points(&input_coords, division_km);
    let details = calculate_point_details(&all_points);

    db.query("DELETE waypoint WHERE route = $rid")
        .bind(("rid", route.id.clone()))
        .await?;

    insert_waypoints(db, &route, &details.points).await?;

    let _: Option<serde_json::Value> = db
        .update(("route", id))
        .merge(serde_json::json!({
            "total_distance_km": details.total_distance,
            "division_km": division_km,
            "updated_at": chrono::Utc::now().to_rfc3339(),
        }))
        .await?;

    Ok(WaypointSummary {
        waypoint_count: details.points.len(),
        total_distance_km: details.total_distance,
        division_km,
    })
}

// ---------------------------------------------------------------------------
// 内部ヘルパー
// ---------------------------------------------------------------------------

fn build_path_points(input: &[Coordinate], division_km: f64) -> Vec<Coordinate> {
    let mut all: Vec<Coordinate> = Vec::new();
    for window in input.windows(2) {
        let mut seg = divide_path(&window[0], &window[1], division_km);
        if !all.is_empty() {
            seg.remove(0);
        }
        all.extend(seg);
    }
    all
}

async fn insert_waypoints(
    db: &DbConn,
    route: &DbRoute,
    points: &[geo_core::PointDetail],
) -> Result<()> {
    for (i, p) in points.iter().enumerate() {
        let _: Option<serde_json::Value> = db
            .create("waypoint")
            .content(serde_json::json!({
                "route": route.id,
                "location": to_geojson_point_value(&p.coordinate),
                "seq": i as i64,
                "distance_from_prev": p.distance_from_prev,
                "cumulative_distance": p.cumulative_distance,
            }))
            .await?;
    }
    Ok(())
}

fn db_route_to_summary(r: DbRoute) -> RouteSummary {
    let id = r.id_str();
    let created_at = r.created_at_str();
    RouteSummary {
        id,
        name: r.name,
        description: r.description,
        total_distance_km: r.total_distance_km,
        segment_count: r.segment_count,
        division_km: r.division_km,
        waypoint_count: 0,
        created_at,
    }
}
