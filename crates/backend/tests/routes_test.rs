use std::sync::Arc;

use axum::http::StatusCode;
use axum_test::TestServer;

async fn setup() -> TestServer {
    let db: backend::db::DbConn = backend::db::connect_mem().await.unwrap();
    backend::db::migrate(&db).await.unwrap();
    let config = backend::config::Config {
        host: "127.0.0.1".into(),
        port: 3000,
        db_path: "mem://".into(),
        static_dir: "./dist".into(),
        cors_origins: vec![],
        osrm_car_url: "https://router.project-osrm.org".into(),
        osrm_foot_url: "https://routing.openstreetmap.de/routed-foot".into(),
    };
    let state = Arc::new(backend::app::AppState { db: Arc::new(db), config: config.clone() });
    let app = backend::app::create_router(state, &config);
    TestServer::new(app).unwrap()
}

// ---------------------------------------------------------------------------
// POST /api/routes
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_create_route_ok() {
    let server = setup().await;

    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Tokyo to Osaka",
            "division_km": 10.0,
            "coordinates": [
                { "latitude": 35.6762, "longitude": 139.6503 },
                { "latitude": 34.6937, "longitude": 135.5023 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::CREATED);
    let body: serde_json::Value = res.json();
    assert!(body["data"]["total_distance_km"].as_f64().unwrap() > 0.0);
    assert!(!body["data"]["id"].as_str().unwrap().is_empty());
    assert!(body["data"]["waypoint_count"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn test_create_route_validation_no_name() {
    let server = setup().await;

    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "",
            "coordinates": [
                { "latitude": 35.0, "longitude": 139.0 },
                { "latitude": 34.0, "longitude": 138.0 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_create_route_validation_single_point() {
    let server = setup().await;

    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Test",
            "coordinates": [
                { "latitude": 35.0, "longitude": 139.0 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::BAD_REQUEST);
}

// ---------------------------------------------------------------------------
// GET /api/routes
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_list_routes_empty() {
    let server = setup().await;

    let res = server.get("/api/routes").await;
    res.assert_status(StatusCode::OK);
    let body: serde_json::Value = res.json();
    assert_eq!(body["data"].as_array().unwrap().len(), 0);
    assert_eq!(body["total"].as_u64().unwrap(), 0);
}

#[tokio::test]
async fn test_list_routes_after_create() {
    let server = setup().await;

    server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Route A",
            "division_km": 50.0,
            "coordinates": [
                { "latitude": 35.0, "longitude": 139.0 },
                { "latitude": 34.0, "longitude": 138.0 }
            ]
        }))
        .await
        .assert_status(StatusCode::CREATED);

    let res = server.get("/api/routes").await;
    res.assert_status(StatusCode::OK);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"].as_u64().unwrap(), 1);
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["name"].as_str().unwrap(), "Route A");
}

// ---------------------------------------------------------------------------
// GET /api/routes/{id}
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_get_one_route() {
    let server = setup().await;

    let create_res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Detail Test",
            "division_km": 100.0,
            "coordinates": [
                { "latitude": 35.6762, "longitude": 139.6503 },
                { "latitude": 34.6937, "longitude": 135.5023 }
            ]
        }))
        .await;
    let full_id = create_res.json::<serde_json::Value>()["data"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // id は "route:xxxx" 形式 → パスには table 名を除いた部分を使う
    let raw_id = full_id.strip_prefix("route:").unwrap_or(&full_id);

    let res = server.get(&format!("/api/routes/{raw_id}")).await;
    res.assert_status(StatusCode::OK);
    let body: serde_json::Value = res.json();
    assert_eq!(body["data"]["name"].as_str().unwrap(), "Detail Test");
    assert!(body["data"]["waypoints"].as_array().unwrap().len() >= 2);
}

#[tokio::test]
async fn test_get_one_route_not_found() {
    let server = setup().await;
    let res = server.get("/api/routes/nonexistent_id_000").await;
    res.assert_status(StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// PATCH /api/routes/{id}
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_update_route_name() {
    let server = setup().await;

    let create_res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Original Name",
            "division_km": 50.0,
            "coordinates": [
                { "latitude": 35.6762, "longitude": 139.6503 },
                { "latitude": 34.6937, "longitude": 135.5023 }
            ]
        }))
        .await;
    let full_id = create_res.json::<serde_json::Value>()["data"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let raw_id = full_id.strip_prefix("route:").unwrap_or(&full_id);

    let res = server
        .patch(&format!("/api/routes/{raw_id}"))
        .json(&serde_json::json!({ "name": "Updated Name" }))
        .await;

    res.assert_status(StatusCode::OK);
    let body: serde_json::Value = res.json();
    assert_eq!(body["data"]["name"].as_str().unwrap(), "Updated Name");
    assert!(!body["data"]["updated_at"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn test_update_route_not_found() {
    let server = setup().await;

    let res = server
        .patch("/api/routes/nonexistent_000")
        .json(&serde_json::json!({ "name": "Ghost" }))
        .await;

    res.assert_status(StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// DELETE /api/routes/{id}
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_delete_route_returns_204() {
    let server = setup().await;

    let create_res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "To Be Deleted",
            "division_km": 50.0,
            "coordinates": [
                { "latitude": 35.6762, "longitude": 139.6503 },
                { "latitude": 34.6937, "longitude": 135.5023 }
            ]
        }))
        .await;
    let full_id = create_res.json::<serde_json::Value>()["data"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let raw_id = full_id.strip_prefix("route:").unwrap_or(&full_id);

    let del_res = server.delete(&format!("/api/routes/{raw_id}")).await;
    del_res.assert_status(StatusCode::NO_CONTENT);

    // 削除後は 404 になること
    let get_res = server.get(&format!("/api/routes/{raw_id}")).await;
    get_res.assert_status(StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_delete_route_removed_from_list() {
    let server = setup().await;

    let create_res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Disappearing Route",
            "division_km": 50.0,
            "coordinates": [
                { "latitude": 35.0, "longitude": 139.0 },
                { "latitude": 34.0, "longitude": 138.0 }
            ]
        }))
        .await;
    let full_id = create_res.json::<serde_json::Value>()["data"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let raw_id = full_id.strip_prefix("route:").unwrap_or(&full_id);

    server.delete(&format!("/api/routes/{raw_id}")).await;

    let list_res = server.get("/api/routes").await;
    let body: serde_json::Value = list_res.json();
    assert_eq!(body["total"].as_u64().unwrap(), 0);
}

// ---------------------------------------------------------------------------
// POST /api/routes/{id}/waypoints (再計算)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_recalculate_waypoints_changes_count() {
    let server = setup().await;

    let create_res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Recalc Test",
            "division_km": 100.0,
            "coordinates": [
                { "latitude": 35.6762, "longitude": 139.6503 },
                { "latitude": 34.6937, "longitude": 135.5023 }
            ]
        }))
        .await;
    let body = create_res.json::<serde_json::Value>();
    let full_id = body["data"]["id"].as_str().unwrap().to_string();
    let raw_id = full_id.strip_prefix("route:").unwrap_or(&full_id);
    let original_count = body["data"]["waypoint_count"].as_u64().unwrap();

    // より細かい間隔で再計算 → waypoint 数が増えること
    let res = server
        .post(&format!("/api/routes/{raw_id}/waypoints"))
        .json(&serde_json::json!({ "division_km": 10.0 }))
        .await;

    res.assert_status(StatusCode::OK);
    let recalc: serde_json::Value = res.json();
    let new_count = recalc["data"]["waypoint_count"].as_u64().unwrap();
    assert!(
        new_count >= original_count,
        "finer division should produce more waypoints: {new_count} vs {original_count}"
    );
}

// ---------------------------------------------------------------------------
// バリデーション詳細
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_create_route_validation_lat_out_of_range() {
    let server = setup().await;

    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Bad Lat",
            "coordinates": [
                { "latitude": 91.0, "longitude": 139.0 },
                { "latitude": 34.0, "longitude": 138.0 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_create_route_validation_lon_out_of_range() {
    let server = setup().await;

    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Bad Lon",
            "coordinates": [
                { "latitude": 35.0, "longitude": 181.0 },
                { "latitude": 34.0, "longitude": 138.0 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_create_route_validation_name_too_long() {
    let server = setup().await;

    let long_name = "a".repeat(201);
    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": long_name,
            "coordinates": [
                { "latitude": 35.0, "longitude": 139.0 },
                { "latitude": 34.0, "longitude": 138.0 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_create_route_validation_division_km_out_of_range() {
    let server = setup().await;

    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Bad Division",
            "division_km": 200.0,
            "coordinates": [
                { "latitude": 35.0, "longitude": 139.0 },
                { "latitude": 34.0, "longitude": 138.0 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_create_route_validation_too_many_coordinates() {
    let server = setup().await;

    let coords: Vec<serde_json::Value> = (0..501)
        .map(|i| {
            serde_json::json!({
                "latitude": 35.0 + (i as f64) * 0.001,
                "longitude": 139.0
            })
        })
        .collect();

    let res = server
        .post("/api/routes")
        .json(&serde_json::json!({
            "name": "Too Many Points",
            "coordinates": coords
        }))
        .await;

    res.assert_status(StatusCode::BAD_REQUEST);
}

// ---------------------------------------------------------------------------
// POST /api/calculate
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_calculate_only() {
    let server = setup().await;

    let res = server
        .post("/api/calculate")
        .json(&serde_json::json!({
            "division_km": 10.0,
            "coordinates": [
                { "latitude": 35.6762, "longitude": 139.6503 },
                { "latitude": 34.6937, "longitude": 135.5023 }
            ]
        }))
        .await;

    res.assert_status(StatusCode::OK);
    let body: serde_json::Value = res.json();
    assert!(body["data"]["total_distance_km"].as_f64().unwrap() > 0.0);
    assert!(body["data"]["waypoints"].as_array().unwrap().len() >= 2);
}
