use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn test_distance_wasm() {
    // 東京〜大阪 Haversine 距離 約 392 km（設計書の 402km は概算値）
    let dist = geo_wasm::bindings::distance(35.6762, 139.6503, 34.6937, 135.5023);
    assert!((dist - 392.0).abs() < 5.0, "distance was {dist}");
}

#[wasm_bindgen_test]
fn test_bearing_wasm() {
    let b = geo_wasm::bindings::bearing(35.6762, 139.6503, 34.6937, 135.5023);
    // 東京→大阪は西南西方向（約 248〜260 度）
    assert!(b > 240.0 && b < 270.0, "bearing was {b}");
}

#[wasm_bindgen_test]
fn test_divide_and_calculate_wasm() {
    let result =
        geo_wasm::bindings::divide_and_calculate(35.6762, 139.6503, 34.6937, 135.5023, 50.0)
            .expect("divide_and_calculate failed");

    // JsValue を serde_wasm_bindgen でデシリアライズして確認
    let parsed: serde_json::Value = serde_wasm_bindgen::from_value(result).unwrap();
    let total = parsed["total_distance"].as_f64().unwrap();
    assert!(total > 380.0 && total < 410.0, "total_distance was {total}");

    let points = parsed["points"].as_array().unwrap();
    assert!(
        points.len() >= 2,
        "expected >=2 points, got {}",
        points.len()
    );
}

#[wasm_bindgen_test]
fn test_calculate_route_wasm() {
    let coords_json = r#"[
        {"latitude": 35.6762, "longitude": 139.6503},
        {"latitude": 34.6937, "longitude": 135.5023}
    ]"#;
    let result =
        geo_wasm::bindings::calculate_route(coords_json, 50.0).expect("calculate_route failed");

    let parsed: serde_json::Value = serde_wasm_bindgen::from_value(result).unwrap();
    let total = parsed["total_distance"].as_f64().unwrap();
    assert!(total > 380.0 && total < 410.0, "total_distance was {total}");
}

#[wasm_bindgen_test]
fn test_calculate_route_error_single_coord() {
    let coords_json = r#"[{"latitude": 35.6762, "longitude": 139.6503}]"#;
    let result = geo_wasm::bindings::calculate_route(coords_json, 10.0);
    assert!(result.is_err(), "expected error for single coordinate");
}
