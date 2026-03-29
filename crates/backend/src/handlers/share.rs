use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};

use crate::{app::AppState, error::AppError};

#[derive(Debug, Deserialize)]
pub struct CreateShareRequest {
    pub route_id: String,
    #[serde(default = "default_expires_days")]
    pub expires_days: u32,
}

fn default_expires_days() -> u32 {
    30
}

#[derive(Debug, Serialize)]
pub struct ShareResponse {
    pub token: String,
    pub url: String,
    pub expires_at: String,
}

/// POST /api/share - 共有トークンを作成
pub async fn create_share(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateShareRequest>,
) -> Result<(StatusCode, Json<ShareResponse>), AppError> {
    let token = generate_token();

    // Store in SurrealDB
    let query = "CREATE share SET share_token = $share_token, route_id = $route_id, expires_at = time::now() + type::duration($ttl), accessed = 0";
    let ttl = format!("{}d", req.expires_days);

    state
        .db
        .query(query)
        .bind(("share_token", token.clone()))
        .bind(("route_id", req.route_id))
        .bind(("ttl", ttl))
        .await
        .map_err(AppError::Database)?;

    Ok((
        StatusCode::CREATED,
        Json(ShareResponse {
            url: format!("#/share/{}", token),
            token: token.clone(),
            expires_at: format!("{}d from now", req.expires_days),
        }),
    ))
}

/// GET /api/share/{token} - 共有ルートを取得
pub async fn get_share(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    // Find share record
    let mut result = state
        .db
        .query("SELECT * FROM share WHERE share_token = $share_token AND expires_at > time::now() LIMIT 1")
        .bind(("share_token", token.clone()))
        .await
        .map_err(AppError::Database)?;

    let share: Option<serde_json::Value> = result.take(0).map_err(AppError::Database)?;

    let share =
        share.ok_or_else(|| AppError::NotFound("Share not found or expired".into()))?;

    let route_id = share
        .get("route_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("Invalid share record")))?;

    // Increment access counter
    let _ = state
        .db
        .query("UPDATE share SET accessed += 1 WHERE share_token = $share_token")
        .bind(("share_token", token))
        .await;

    // Fetch the route
    let route_id_clean = route_id.trim_start_matches("route:");
    let route: Option<serde_json::Value> = state
        .db
        .select(("route", route_id_clean))
        .await
        .map_err(AppError::Database)?;

    let route =
        route.ok_or_else(|| AppError::NotFound("Shared route no longer exists".into()))?;

    Ok(Json(route))
}

/// 8文字のBase62トークンを生成
fn generate_token() -> String {
    use rand::Rng;
    const CHARSET: &[u8] =
        b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut rng = rand::thread_rng();
    (0..8)
        .map(|_| {
            let idx = rng.gen_range(0..CHARSET.len());
            CHARSET[idx] as char
        })
        .collect()
}
