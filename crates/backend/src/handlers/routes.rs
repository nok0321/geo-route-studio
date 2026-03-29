use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    error::Result,
    models::{
        request::{CreateRouteRequest, RecalculateRequest, UpdateRouteRequest},
        response::{
            DataResponse, ListResponse, RouteDetail, RouteMeta, RouteSummary, WaypointSummary,
        },
    },
};

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default)]
    pub offset: u32,
}
fn default_limit() -> u32 {
    20
}

/// GET /api/routes
pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ListQuery>,
) -> Result<Json<ListResponse<RouteSummary>>> {
    let limit = q.limit.min(100);
    let routes = crate::db::route::list(&state.db, limit, q.offset).await?;
    let total = crate::db::route::count(&state.db).await?;
    Ok(Json(ListResponse {
        data: routes,
        total,
    }))
}

/// GET /api/routes/{id}
pub async fn get_one(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<DataResponse<RouteDetail>>> {
    let route = crate::db::route::find_with_waypoints(&state.db, &id)
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("route not found: {id}")))?;
    Ok(Json(DataResponse { data: route }))
}

/// POST /api/routes
pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateRouteRequest>,
) -> Result<(StatusCode, Json<DataResponse<RouteSummary>>)> {
    body.validate()?;
    let summary = crate::db::route::create_with_waypoints(&state.db, body).await?;
    Ok((StatusCode::CREATED, Json(DataResponse { data: summary })))
}

/// PATCH /api/routes/{id}
pub async fn update_meta(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateRouteRequest>,
) -> Result<Json<DataResponse<RouteMeta>>> {
    let updated = crate::db::route::update_meta(&state.db, &id, body)
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("route not found: {id}")))?;
    Ok(Json(DataResponse { data: updated }))
}

/// DELETE /api/routes/{id}
pub async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    crate::db::route::delete_with_waypoints(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/routes/{id}/waypoints
pub async fn recalculate_waypoints(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<RecalculateRequest>,
) -> Result<Json<DataResponse<WaypointSummary>>> {
    let result = crate::db::route::recalculate_waypoints(&state.db, &id, body.division_km).await?;
    Ok(Json(DataResponse { data: result }))
}
