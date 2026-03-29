use std::sync::Arc;

use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::{app::AppState, error::AppError};

/// 逆ジオコーディングのクエリパラメータ
#[derive(Debug, Deserialize)]
pub struct ReverseGeocodeQuery {
    pub lat: f64,
    pub lon: f64,
}

/// 逆ジオコーディングのレスポンス
#[derive(Debug, Serialize)]
pub struct GeocodeResponse {
    pub display_name: String,
    pub city: Option<String>,
    pub country: Option<String>,
}

/// Nominatim API レスポンス（必要なフィールドのみ）
#[derive(Debug, Deserialize)]
struct NominatimResponse {
    display_name: Option<String>,
    address: Option<NominatimAddress>,
}

#[derive(Debug, Deserialize)]
struct NominatimAddress {
    city: Option<String>,
    town: Option<String>,
    village: Option<String>,
    country: Option<String>,
}

/// GET /api/geocode/reverse?lat=xx&lon=yy
///
/// Nominatim を使った逆ジオコーディングエンドポイント。
/// 座標（緯度・経度）から地名・都市名・国名を返す。
pub async fn reverse_geocode(
    State(_state): State<Arc<AppState>>,
    Query(params): Query<ReverseGeocodeQuery>,
) -> Result<Json<GeocodeResponse>, AppError> {
    // 座標範囲チェック
    if !(-90.0..=90.0).contains(&params.lat) || !(-180.0..=180.0).contains(&params.lon) {
        return Err(AppError::BadRequest("Invalid coordinates".into()));
    }

    let url = format!(
        "https://nominatim.openstreetmap.org/reverse?format=json&lat={}&lon={}&zoom=14&addressdetails=1",
        params.lat, params.lon
    );

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "GeoRouteStudio/1.0 (educational)")
        .send()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Nominatim request failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(AppError::Internal(anyhow::anyhow!(
            "Nominatim returned status: {}",
            response.status()
        )));
    }

    let data: NominatimResponse = response
        .json()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Nominatim parse error: {}", e)))?;

    let city = data.address.as_ref().and_then(|a| {
        a.city
            .clone()
            .or_else(|| a.town.clone())
            .or_else(|| a.village.clone())
    });

    Ok(Json(GeocodeResponse {
        display_name: data.display_name.unwrap_or_default(),
        city,
        country: data.address.and_then(|a| a.country),
    }))
}
