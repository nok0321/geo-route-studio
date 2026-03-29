use geo_core::{
    calculate_bearing, calculate_destination, calculate_distance, calculate_point_details,
    divide_path, Coordinate,
};

#[test]
fn test_distance_tokyo_osaka() {
    let tokyo = Coordinate::new(35.6762, 139.6503);
    let osaka = Coordinate::new(34.6937, 135.5023);
    let dist = calculate_distance(&tokyo, &osaka);
    // Haversine 距離 約 392 km（設計書の402kmは概算、実計算値に合わせる）
    assert!((dist - 392.0).abs() < 5.0, "dist={dist}");
}

#[test]
fn test_distance_same_point() {
    let p = Coordinate::new(35.0, 139.0);
    let dist = calculate_distance(&p, &p);
    assert!(dist < 1e-10, "dist={dist}");
}

#[test]
fn test_bearing_east() {
    // 同緯度で東方向
    let start = Coordinate::new(0.0, 0.0);
    let end = Coordinate::new(0.0, 1.0);
    let bearing = calculate_bearing(&start, &end);
    // 東 = 90度
    assert!((bearing - 90.0).abs() < 0.1, "bearing={bearing}");
}

#[test]
fn test_bearing_north() {
    let start = Coordinate::new(0.0, 0.0);
    let end = Coordinate::new(1.0, 0.0);
    let bearing = calculate_bearing(&start, &end);
    // 北 = 0度
    assert!(bearing.abs() < 0.1, "bearing={bearing}");
}

#[test]
fn test_calculate_destination_roundtrip() {
    let start = Coordinate::new(35.6762, 139.6503);
    let end = Coordinate::new(34.6937, 135.5023);
    let dist = calculate_distance(&start, &end);
    let bearing = calculate_bearing(&start, &end);
    let dest = calculate_destination(&start, bearing, dist);

    assert!(
        (dest.latitude - end.latitude).abs() < 1e-6,
        "lat diff too large"
    );
    assert!(
        (dest.longitude - end.longitude).abs() < 1e-6,
        "lon diff too large"
    );
}

#[test]
fn test_divide_path_count() {
    let start = Coordinate::new(35.0, 139.0);
    let end = Coordinate::new(35.1, 139.1);
    let pts = divide_path(&start, &end, 5.0);
    // 約 14 km なので 5km 間隔で割ると始点・終点含め数点
    assert!(pts.len() >= 2);
    assert_eq!(pts.first().unwrap().latitude, start.latitude);
    assert_eq!(pts.last().unwrap().latitude, end.latitude);
}

#[test]
fn test_divide_path_short_segment() {
    // 分割距離より短い区間は始点と終点のみ
    let start = Coordinate::new(35.0, 139.0);
    let end = Coordinate::new(35.001, 139.001);
    let pts = divide_path(&start, &end, 100.0);
    assert_eq!(pts.len(), 2);
    assert_eq!(pts[0].latitude, start.latitude);
    assert_eq!(pts[1].latitude, end.latitude);
}

#[test]
fn test_calculate_point_details() {
    let points = vec![
        Coordinate::new(35.6762, 139.6503),
        Coordinate::new(34.6937, 135.5023),
    ];
    let details = calculate_point_details(&points);

    assert_eq!(details.points.len(), 2);
    assert_eq!(details.points[0].distance_from_prev, 0.0);
    assert_eq!(details.points[0].cumulative_distance, 0.0);
    assert!((details.total_distance - 392.0).abs() < 5.0);
    assert!((details.points[1].distance_from_prev - 392.0).abs() < 5.0);
    assert!((details.points[1].cumulative_distance - 392.0).abs() < 5.0);
}

#[test]
fn test_calculate_point_details_empty() {
    let details = calculate_point_details(&[]);
    assert_eq!(details.points.len(), 0);
    assert_eq!(details.total_distance, 0.0);
}

#[test]
fn test_coordinate_is_valid() {
    assert!(Coordinate::new(35.0, 139.0).is_valid());
    assert!(!Coordinate::new(91.0, 0.0).is_valid());
    assert!(!Coordinate::new(0.0, 181.0).is_valid());
}
