use std::sync::Arc;

use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    Json,
};

use crate::{
    app::AppState,
    error::{AppError, Result},
    models::{
        request::{CoordinateInput, CreateRouteRequest},
        response::{DataResponse, RouteSummary},
    },
    parsers,
};

/// POST /api/import/csv — CSV ファイルから経路を作成する
pub async fn import_csv(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<DataResponse<RouteSummary>>)> {
    let mut csv_bytes: Option<Vec<u8>> = None;
    let mut name = String::new();
    let mut description: Option<String> = None;
    let mut division_km: f64 = 1.0;
    let mut has_header = true;

    // multipart フィールドを順次処理
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        match field.name() {
            Some("file") => {
                let fname = field.file_name().unwrap_or("").to_string();
                if !fname.ends_with(".csv") {
                    return Err(AppError::UnsupportedMediaType(
                        "only CSV files are accepted".into(),
                    ));
                }
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                if data.len() > 10 * 1024 * 1024 {
                    return Err(AppError::BadRequest("file too large (max 10MB)".into()));
                }
                csv_bytes = Some(data.to_vec());
            }
            Some("name") => {
                name = field.text().await.unwrap_or_default();
            }
            Some("description") => {
                description = Some(field.text().await.unwrap_or_default());
            }
            Some("division_km") => {
                division_km = field
                    .text()
                    .await
                    .unwrap_or_default()
                    .parse()
                    .unwrap_or(1.0);
            }
            Some("has_header") => {
                has_header = field.text().await.unwrap_or_default() != "false";
            }
            _ => {}
        }
    }

    let bytes = csv_bytes.ok_or_else(|| AppError::BadRequest("no CSV file provided".into()))?;
    let csv_text =
        String::from_utf8(bytes).map_err(|_| AppError::BadRequest("CSV must be UTF-8".into()))?;

    let coordinates = parse_csv(&csv_text, has_header)?;

    let req = CreateRouteRequest {
        name: if name.is_empty() {
            "Imported Route".into()
        } else {
            name
        },
        description,
        division_km,
        coordinates,
    };
    req.validate()?;

    let summary = crate::db::route::create_with_waypoints(&state.db, req).await?;
    Ok((StatusCode::CREATED, Json(DataResponse { data: summary })))
}

/// CSV テキストをパースして座標リストを返す
fn parse_csv(text: &str, has_header: bool) -> Result<Vec<CoordinateInput>> {
    let mut coords = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i == 0 && has_header {
            continue;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 2 {
            tracing::warn!("Skipping invalid CSV line {i}: {line}");
            continue;
        }
        let lat = parts[0]
            .trim()
            .parse::<f64>()
            .map_err(|_| AppError::BadRequest(format!("invalid latitude at line {i}")))?;
        let lon = parts[1]
            .trim()
            .parse::<f64>()
            .map_err(|_| AppError::BadRequest(format!("invalid longitude at line {i}")))?;
        coords.push(CoordinateInput {
            latitude: lat,
            longitude: lon,
        });
    }

    if coords.len() < 2 {
        return Err(AppError::BadRequest(
            "CSV must contain at least 2 valid coordinates".into(),
        ));
    }
    Ok(coords)
}

// ---------------------------------------------------------------------------
// GPX インポート
// ---------------------------------------------------------------------------

/// POST /api/import/gpx — GPX ファイルから経路を作成する
pub async fn import_gpx(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<DataResponse<RouteSummary>>)> {
    let mut gpx_bytes: Option<Vec<u8>> = None;
    let mut name = String::new();
    let mut description: Option<String> = None;
    let mut division_km: f64 = 1.0;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        match field.name() {
            Some("file") => {
                let fname = field.file_name().unwrap_or("").to_string();
                if !fname.to_lowercase().ends_with(".gpx") {
                    return Err(AppError::UnsupportedMediaType(
                        "only GPX files are accepted".into(),
                    ));
                }
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                if data.len() > 10 * 1024 * 1024 {
                    return Err(AppError::BadRequest("file too large (max 10MB)".into()));
                }
                gpx_bytes = Some(data.to_vec());
            }
            Some("name") => {
                name = field.text().await.unwrap_or_default();
            }
            Some("description") => {
                description = Some(field.text().await.unwrap_or_default());
            }
            Some("division_km") => {
                division_km = field
                    .text()
                    .await
                    .unwrap_or_default()
                    .parse()
                    .unwrap_or(1.0);
            }
            _ => {}
        }
    }

    let bytes =
        gpx_bytes.ok_or_else(|| AppError::BadRequest("no GPX file provided".into()))?;
    let xml_text =
        String::from_utf8(bytes).map_err(|_| AppError::BadRequest("GPX must be UTF-8".into()))?;

    let gpx_points = parsers::gpx::parse(&xml_text)?;

    if gpx_points.len() < 2 {
        return Err(AppError::BadRequest(
            "GPX must contain at least 2 valid track points".into(),
        ));
    }

    let coordinates: Vec<CoordinateInput> = gpx_points
        .into_iter()
        .map(|p| CoordinateInput {
            latitude: p.latitude,
            longitude: p.longitude,
        })
        .collect();

    let req = CreateRouteRequest {
        name: if name.is_empty() {
            "Imported GPX Route".into()
        } else {
            name
        },
        description,
        division_km,
        coordinates,
    };
    req.validate()?;

    let summary = crate::db::route::create_with_waypoints(&state.db, req).await?;
    Ok((StatusCode::CREATED, Json(DataResponse { data: summary })))
}

// ---------------------------------------------------------------------------
// KML インポート
// ---------------------------------------------------------------------------

/// POST /api/import/kml — KML ファイルから経路を作成する
pub async fn import_kml(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<DataResponse<RouteSummary>>)> {
    let mut kml_bytes: Option<Vec<u8>> = None;
    let mut name = String::new();
    let mut description: Option<String> = None;
    let mut division_km: f64 = 1.0;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        match field.name() {
            Some("file") => {
                let fname = field.file_name().unwrap_or("").to_string();
                if !fname.to_lowercase().ends_with(".kml") {
                    return Err(AppError::UnsupportedMediaType(
                        "only KML files are accepted".into(),
                    ));
                }
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                if data.len() > 10 * 1024 * 1024 {
                    return Err(AppError::BadRequest("file too large (max 10MB)".into()));
                }
                kml_bytes = Some(data.to_vec());
            }
            Some("name") => {
                name = field.text().await.unwrap_or_default();
            }
            Some("description") => {
                description = Some(field.text().await.unwrap_or_default());
            }
            Some("division_km") => {
                division_km = field
                    .text()
                    .await
                    .unwrap_or_default()
                    .parse()
                    .unwrap_or(1.0);
            }
            _ => {}
        }
    }

    let bytes =
        kml_bytes.ok_or_else(|| AppError::BadRequest("no KML file provided".into()))?;
    let xml_text =
        String::from_utf8(bytes).map_err(|_| AppError::BadRequest("KML must be UTF-8".into()))?;

    let (kml_points, parsed_name) = parsers::kml::parse(&xml_text)?;

    if kml_points.len() < 2 {
        return Err(AppError::BadRequest(
            "KML must contain at least 2 valid coordinate points".into(),
        ));
    }

    let coordinates: Vec<CoordinateInput> = kml_points
        .into_iter()
        .map(|p| CoordinateInput {
            latitude: p.latitude,
            longitude: p.longitude,
        })
        .collect();

    // 明示的な name フィールド > KML <name> 要素 > デフォルト
    let resolved_name = if !name.is_empty() {
        name
    } else {
        parsed_name.unwrap_or_else(|| "Imported KML Route".into())
    };

    let req = CreateRouteRequest {
        name: resolved_name,
        description,
        division_km,
        coordinates,
    };
    req.validate()?;

    let summary = crate::db::route::create_with_waypoints(&state.db, req).await?;
    Ok((StatusCode::CREATED, Json(DataResponse { data: summary })))
}
