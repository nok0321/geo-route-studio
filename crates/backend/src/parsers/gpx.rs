//! GPX ファイルパーサー
//!
//! `<trk>/<trkseg>/<trkpt>` 形式の GPX 1.1 XML を event-driven で解析する。

use quick_xml::{events::Event, Reader};

use crate::error::{AppError, Result};

/// GPX トラックポイント
#[derive(Debug)]
pub struct GpxPoint {
    pub latitude: f64,
    pub longitude: f64,
    pub elevation: Option<f64>,
    pub timestamp: Option<String>,
}

/// 1ファイルあたりの最大ポイント数
const MAX_POINTS: usize = 10_000;

/// GPX XML 文字列をパースして `GpxPoint` のリストを返す。
///
/// `<trk>/<trkseg>/<trkpt lat="..." lon="...">` 要素を抽出する。
/// 不正な `trkpt` はスキップし、10,000 点を超える場合はエラーを返す。
pub fn parse(xml: &str) -> Result<Vec<GpxPoint>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut points: Vec<GpxPoint> = Vec::new();

    // 現在処理中の trkpt の作業領域
    let mut current_lat: Option<f64> = None;
    let mut current_lon: Option<f64> = None;
    let mut current_ele: Option<f64> = None;
    let mut current_time: Option<String> = None;

    // テキストをどの要素として読み取るか
    #[derive(PartialEq)]
    enum TextTarget {
        None,
        Ele,
        Time,
    }
    let mut text_target = TextTarget::None;
    let mut in_trkpt = false;

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                match e.name().as_ref() {
                    b"trkpt" => {
                        // lat / lon 属性を読み取る
                        let mut lat: Option<f64> = None;
                        let mut lon: Option<f64> = None;

                        for attr in e.attributes().flatten() {
                            let key = attr.key.as_ref();
                            let val = attr
                                .unescape_value()
                                .map_err(|e| {
                                    AppError::BadRequest(format!("GPX attribute error: {e}"))
                                })?
                                .to_string();
                            match key {
                                b"lat" => {
                                    lat = val.parse::<f64>().ok();
                                }
                                b"lon" => {
                                    lon = val.parse::<f64>().ok();
                                }
                                _ => {}
                            }
                        }

                        match (lat, lon) {
                            (Some(la), Some(lo))
                                if (-90.0..=90.0).contains(&la)
                                    && (-180.0..=180.0).contains(&lo) =>
                            {
                                current_lat = Some(la);
                                current_lon = Some(lo);
                                current_ele = None;
                                current_time = None;
                                in_trkpt = true;
                            }
                            _ => {
                                tracing::warn!("Skipping trkpt with invalid or missing lat/lon");
                                in_trkpt = false;
                            }
                        }
                    }
                    b"ele" if in_trkpt => {
                        text_target = TextTarget::Ele;
                    }
                    b"time" if in_trkpt => {
                        text_target = TextTarget::Time;
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                let text = e
                    .unescape()
                    .map_err(|e| AppError::BadRequest(format!("GPX text decode error: {e}")))?
                    .to_string();
                match text_target {
                    TextTarget::Ele => {
                        current_ele = text.trim().parse::<f64>().ok();
                    }
                    TextTarget::Time => {
                        current_time = Some(text.trim().to_string());
                    }
                    TextTarget::None => {}
                }
            }
            Ok(Event::End(ref e)) => {
                match e.name().as_ref() {
                    b"trkpt" => {
                        if in_trkpt {
                            if let (Some(lat), Some(lon)) = (current_lat.take(), current_lon.take())
                            {
                                if points.len() >= MAX_POINTS {
                                    return Err(AppError::Validation(format!(
                                        "GPX file exceeds maximum of {MAX_POINTS} points"
                                    )));
                                }
                                points.push(GpxPoint {
                                    latitude: lat,
                                    longitude: lon,
                                    elevation: current_ele.take(),
                                    timestamp: current_time.take(),
                                });
                            }
                            in_trkpt = false;
                        }
                        text_target = TextTarget::None;
                    }
                    b"ele" | b"time" => {
                        text_target = TextTarget::None;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(AppError::BadRequest(format!("GPX parse error: {e}")));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(points)
}
