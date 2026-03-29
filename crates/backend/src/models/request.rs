use serde::Deserialize;

use crate::error::{AppError, Result};

/// 座標入力（API リクエスト・CSV パース共通）
#[derive(Debug, Deserialize)]
pub struct CoordinateInput {
    pub latitude: f64,
    pub longitude: f64,
}

/// POST /api/routes リクエスト
#[derive(Debug, Deserialize)]
pub struct CreateRouteRequest {
    pub name: String,
    pub description: Option<String>,
    #[serde(default = "default_division")]
    pub division_km: f64,
    pub coordinates: Vec<CoordinateInput>,
}
fn default_division() -> f64 {
    1.0
}

impl CreateRouteRequest {
    /// 入力値バリデーション
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() || self.name.len() > 200 {
            return Err(AppError::BadRequest("name must be 1-200 characters".into()));
        }
        if !(0.1..=100.0).contains(&self.division_km) {
            return Err(AppError::BadRequest(
                "division_km must be between 0.1 and 100.0".into(),
            ));
        }
        if self.coordinates.len() < 2 {
            return Err(AppError::BadRequest(
                "coordinates must contain at least 2 points".into(),
            ));
        }
        if self.coordinates.len() > 500 {
            return Err(AppError::BadRequest(
                "coordinates must not exceed 500 points".into(),
            ));
        }
        for c in &self.coordinates {
            if !(-90.0..=90.0).contains(&c.latitude) {
                return Err(AppError::Validation(
                    "latitude must be between -90 and 90".into(),
                ));
            }
            if !(-180.0..=180.0).contains(&c.longitude) {
                return Err(AppError::Validation(
                    "longitude must be between -180 and 180".into(),
                ));
            }
        }
        Ok(())
    }
}

/// PATCH /api/routes/{id} リクエスト
#[derive(Debug, Deserialize)]
pub struct UpdateRouteRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// POST /api/routes/{id}/waypoints リクエスト
#[derive(Debug, Deserialize)]
pub struct RecalculateRequest {
    pub division_km: f64,
}

/// POST /api/calculate リクエスト（name 不要）
#[derive(Debug, Deserialize)]
pub struct CalculateRequest {
    #[serde(default = "default_division")]
    pub division_km: f64,
    pub coordinates: Vec<CoordinateInput>,
}

impl CalculateRequest {
    pub fn validate(&self) -> Result<()> {
        if !(0.1..=100.0).contains(&self.division_km) {
            return Err(AppError::BadRequest(
                "division_km must be between 0.1 and 100.0".into(),
            ));
        }
        if self.coordinates.len() < 2 {
            return Err(AppError::BadRequest(
                "coordinates must contain at least 2 points".into(),
            ));
        }
        for c in &self.coordinates {
            if !(-90.0..=90.0).contains(&c.latitude) {
                return Err(AppError::Validation(
                    "latitude must be between -90 and 90".into(),
                ));
            }
            if !(-180.0..=180.0).contains(&c.longitude) {
                return Err(AppError::Validation(
                    "longitude must be between -180 and 180".into(),
                ));
            }
        }
        Ok(())
    }
}
