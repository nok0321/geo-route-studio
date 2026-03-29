//! 経路エクスポートハンドラ
//!
//! GET /api/routes/{id}/export?format=gpx|kml|geojson

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    error::{AppError, Result},
    models::response::RouteDetail,
};

/// エクスポート形式クエリパラメータ
#[derive(Debug, Deserialize)]
pub struct ExportParams {
    pub format: String,
}

/// GET /api/routes/{id}/export?format=gpx|kml|geojson — 経路をファイル形式でエクスポートする
pub async fn export_route(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(params): Query<ExportParams>,
) -> Result<Response> {
    let detail = crate::db::route::find_with_waypoints(&state.db, &id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("route not found: {id}")))?;

    let fmt = params.format.to_lowercase();
    match fmt.as_str() {
        "gpx" => build_gpx_response(&detail),
        "kml" => build_kml_response(&detail),
        "geojson" => build_geojson_response(&detail),
        other => Err(AppError::BadRequest(format!(
            "unsupported export format: {other}. Use gpx, kml, or geojson"
        ))),
    }
}

// ---------------------------------------------------------------------------
// GPX エクスポート
// ---------------------------------------------------------------------------

/// GPX XML 文字列を構築してレスポンスを返す。
fn build_gpx_response(detail: &RouteDetail) -> Result<Response> {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<gpx version=\"1.1\" creator=\"Geo Route Studio\">\n");
    xml.push_str("  <trk>\n");
    xml.push_str(&format!("    <name>{}</name>\n", escape_xml(&detail.name)));
    xml.push_str("    <trkseg>\n");

    for wp in &detail.waypoints {
        xml.push_str(&format!(
            "      <trkpt lat=\"{}\" lon=\"{}\">\n",
            wp.latitude, wp.longitude
        ));
        xml.push_str("      </trkpt>\n");
    }

    xml.push_str("    </trkseg>\n");
    xml.push_str("  </trk>\n");
    xml.push_str("</gpx>\n");

    let filename = format!("{}.gpx", sanitize_filename(&detail.name));
    build_file_response(
        xml,
        "application/gpx+xml; charset=utf-8",
        &filename,
        StatusCode::OK,
    )
}

// ---------------------------------------------------------------------------
// KML エクスポート
// ---------------------------------------------------------------------------

/// KML XML 文字列を構築してレスポンスを返す。
fn build_kml_response(detail: &RouteDetail) -> Result<Response> {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n");
    xml.push_str("  <Document>\n");
    xml.push_str(&format!(
        "    <name>{}</name>\n",
        escape_xml(&detail.name)
    ));
    xml.push_str("    <Placemark>\n");
    xml.push_str(&format!(
        "      <name>{}</name>\n",
        escape_xml(&detail.name)
    ));
    xml.push_str("      <LineString>\n");
    xml.push_str("        <coordinates>");

    let coord_str: Vec<String> = detail
        .waypoints
        .iter()
        .map(|wp| format!("{},{},0", wp.longitude, wp.latitude))
        .collect();
    xml.push_str(&coord_str.join(" "));

    xml.push_str("</coordinates>\n");
    xml.push_str("      </LineString>\n");
    xml.push_str("    </Placemark>\n");
    xml.push_str("  </Document>\n");
    xml.push_str("</kml>\n");

    let filename = format!("{}.kml", sanitize_filename(&detail.name));
    build_file_response(
        xml,
        "application/vnd.google-earth.kml+xml; charset=utf-8",
        &filename,
        StatusCode::OK,
    )
}

// ---------------------------------------------------------------------------
// GeoJSON エクスポート
// ---------------------------------------------------------------------------

/// 保存済み path フィールドを FeatureCollection として返す。
fn build_geojson_response(detail: &RouteDetail) -> Result<Response> {
    let feature_collection = serde_json::json!({
        "type": "FeatureCollection",
        "features": [
            {
                "type": "Feature",
                "properties": {
                    "name": detail.name,
                    "description": detail.description,
                    "total_distance_km": detail.total_distance_km,
                    "division_km": detail.division_km,
                },
                "geometry": detail.path,
            }
        ]
    });

    let body = feature_collection.to_string();
    let filename = format!("{}.geojson", sanitize_filename(&detail.name));
    build_file_response(
        body,
        "application/geo+json; charset=utf-8",
        &filename,
        StatusCode::OK,
    )
}

// ---------------------------------------------------------------------------
// 内部ヘルパー
// ---------------------------------------------------------------------------

/// ダウンロード用のレスポンスを組み立てる。
fn build_file_response(
    body: String,
    content_type: &str,
    filename: &str,
    status: StatusCode,
) -> Result<Response> {
    let content_disposition = format!("attachment; filename=\"{filename}\"");

    let ct_header = HeaderValue::from_str(content_type)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Invalid content-type header: {e}")))?;
    let cd_header = HeaderValue::from_str(&content_disposition)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Invalid content-disposition header: {e}")))?;

    let response = axum::response::Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, ct_header)
        .header(header::CONTENT_DISPOSITION, cd_header)
        .body(axum::body::Body::from(body))
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Response build error: {e}")))?;

    Ok(response)
}

/// XML 特殊文字をエスケープする（`&`, `<`, `>`, `"`, `'`）。
fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// ファイル名として使用できない文字を置換する。
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
