//! KML ファイルパーサー
//!
//! `<coordinates>` テキストと `<name>` 要素を event-driven で解析する。
//!
//! KML 座標形式: `longitude,latitude[,altitude]` （カンマ区切り、タプル間は空白区切り）
//! 注意: KML の座標順は **経度, 緯度** であり通常の lat/lon とは逆順。

use quick_xml::{events::Event, Reader};

use crate::error::{AppError, Result};

/// KML ポイント（KML coordinates テキストから取得）
#[derive(Debug)]
pub struct KmlPoint {
    pub latitude: f64,
    pub longitude: f64,
    pub altitude: Option<f64>,
}

/// 1ファイルあたりの最大ポイント数
const MAX_POINTS: usize = 10_000;

/// KML XML 文字列をパースして `(Vec<KmlPoint>, Option<String>)` を返す。
///
/// `<coordinates>` 要素のテキスト（`lon,lat[,alt]` 空白区切り）と
/// `<name>` 要素のテキストを抽出する。
/// 10,000 点を超える場合はエラーを返す。
pub fn parse(xml: &str) -> Result<(Vec<KmlPoint>, Option<String>)> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut points: Vec<KmlPoint> = Vec::new();
    let mut route_name: Option<String> = None;

    #[derive(PartialEq)]
    enum TextTarget {
        None,
        Coordinates,
        Name,
    }
    let mut text_target = TextTarget::None;

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                // ローカル名のみ比較（名前空間プレフィックスを無視）
                let elem_name = e.name();
                let local = local_name(elem_name.as_ref());
                match local {
                    b"coordinates" => {
                        text_target = TextTarget::Coordinates;
                    }
                    b"name" if route_name.is_none() => {
                        // 最初の <name> だけ取得
                        text_target = TextTarget::Name;
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                let text = e
                    .unescape()
                    .map_err(|e| AppError::BadRequest(format!("KML text decode error: {e}")))?
                    .to_string();
                match text_target {
                    TextTarget::Coordinates => {
                        let parsed = parse_coordinates(&text)?;
                        if points.len() + parsed.len() > MAX_POINTS {
                            return Err(AppError::Validation(format!(
                                "KML file exceeds maximum of {MAX_POINTS} points"
                            )));
                        }
                        points.extend(parsed);
                    }
                    TextTarget::Name => {
                        let trimmed = text.trim().to_string();
                        if !trimmed.is_empty() {
                            route_name = Some(trimmed);
                        }
                    }
                    TextTarget::None => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let end_name = e.name();
                let local = local_name(end_name.as_ref());
                match local {
                    b"coordinates" | b"name" => {
                        text_target = TextTarget::None;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(AppError::BadRequest(format!("KML parse error: {e}")));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok((points, route_name))
}

/// KML `<coordinates>` テキストをパースする。
///
/// 形式: `"lon,lat[,alt] lon,lat[,alt] ..."` （空白区切りのタプル、各タプルはカンマ区切り）
/// 注意: KML の順序は **経度, 緯度** （GeoJSON と同じ順序）。
fn parse_coordinates(text: &str) -> Result<Vec<KmlPoint>> {
    let mut points = Vec::new();
    for token in text.split_whitespace() {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let parts: Vec<&str> = token.split(',').collect();
        if parts.len() < 2 {
            tracing::warn!("Skipping invalid KML coordinate token: {token}");
            continue;
        }
        let lon = parts[0]
            .trim()
            .parse::<f64>()
            .map_err(|_| AppError::BadRequest(format!("Invalid KML longitude: {}", parts[0])))?;
        let lat = parts[1]
            .trim()
            .parse::<f64>()
            .map_err(|_| AppError::BadRequest(format!("Invalid KML latitude: {}", parts[1])))?;
        let alt = parts.get(2).and_then(|s| s.trim().parse::<f64>().ok());

        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            tracing::warn!("Skipping KML coordinate with out-of-range lat/lon: {lat},{lon}");
            continue;
        }

        points.push(KmlPoint {
            latitude: lat,
            longitude: lon,
            altitude: alt,
        });
    }
    Ok(points)
}

/// XML 要素名からローカル名（名前空間プレフィックスを除いた部分）を返す。
///
/// 例: `kml:coordinates` → `coordinates`
fn local_name(name: &[u8]) -> &[u8] {
    if let Some(pos) = name.iter().rposition(|&b| b == b':') {
        &name[pos + 1..]
    } else {
        name
    }
}
