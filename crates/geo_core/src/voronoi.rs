//! ボロノイ図 / ドロネー三角形分割
//!
//! Bowyer-Watson アルゴリズムによるドロネー三角形分割を実装し、
//! その双対としてボロノイ図を生成する。
//!
//! # 参考
//! - Bowyer, A. (1981). "Computing Dirichlet tessellations"
//! - Watson, D. F. (1981). "Computing the n-dimensional Delaunay tessellation"

extern crate alloc;
use alloc::vec;
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// 2D 平面上の点
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// ドロネー三角形（3頂点のインデックス）
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Triangle {
    /// 頂点インデックス（元の点配列 + super triangle の3点）
    pub v: [usize; 3],
}

/// ボロノイ辺
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct VoronoiEdge {
    pub start: Point2D,
    pub end: Point2D,
}

/// ボロノイセル（1母点の領域）
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct VoronoiCell {
    /// 母点インデックス
    pub site_index: usize,
    /// セルの頂点リスト（反時計回り）
    pub vertices: Vec<Point2D>,
}

/// ドロネー三角形分割の結果
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DelaunayResult {
    /// 三角形リスト（頂点インデックスは入力点配列に対応）
    pub triangles: Vec<[usize; 3]>,
}

/// ボロノイ図の結果
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct VoronoiResult {
    /// ボロノイ辺リスト
    pub edges: Vec<VoronoiEdge>,
    /// ボロノイセルリスト
    pub cells: Vec<VoronoiCell>,
}

/// 三角形の外接円の中心と半径の二乗を計算する
fn circumcircle(a: &Point2D, b: &Point2D, c: &Point2D) -> Option<(Point2D, f64)> {
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if libm::fabs(d) < 1e-10 {
        return None; // 退化（3点が同一直線上）
    }

    let a_sq = a.x * a.x + a.y * a.y;
    let b_sq = b.x * b.x + b.y * b.y;
    let c_sq = c.x * c.x + c.y * c.y;

    let ux = (a_sq * (b.y - c.y) + b_sq * (c.y - a.y) + c_sq * (a.y - b.y)) / d;
    let uy = (a_sq * (c.x - b.x) + b_sq * (a.x - c.x) + c_sq * (b.x - a.x)) / d;

    let center = Point2D { x: ux, y: uy };
    let r_sq = (a.x - ux) * (a.x - ux) + (a.y - uy) * (a.y - uy);

    Some((center, r_sq))
}

/// 点が外接円内にあるかチェック
fn in_circumcircle(p: &Point2D, center: &Point2D, r_sq: f64) -> bool {
    let dx = p.x - center.x;
    let dy = p.y - center.y;
    dx * dx + dy * dy < r_sq
}

/// Bowyer-Watson アルゴリズムによるドロネー三角形分割
///
/// # 引数
/// * `points` - 2D 点の配列（最低3点）
///
/// # 戻り値
/// 三角形の頂点インデックス配列
pub fn delaunay_triangulation(points: &[Point2D]) -> DelaunayResult {
    if points.len() < 3 {
        return DelaunayResult { triangles: vec![] };
    }

    let n = points.len();

    // Super triangle を計算（全点を囲む巨大三角形）
    let mut min_x = points[0].x;
    let mut max_x = points[0].x;
    let mut min_y = points[0].y;
    let mut max_y = points[0].y;

    for p in points.iter().skip(1) {
        if p.x < min_x {
            min_x = p.x;
        }
        if p.x > max_x {
            max_x = p.x;
        }
        if p.y < min_y {
            min_y = p.y;
        }
        if p.y > max_y {
            max_y = p.y;
        }
    }

    let dx = max_x - min_x;
    let dy = max_y - min_y;
    let d_max = if dx > dy { dx } else { dy };
    let mid_x = (min_x + max_x) / 2.0;
    let mid_y = (min_y + max_y) / 2.0;

    // 全点を含む super triangle を追加（点を alloc した作業配列に追加）
    let mut all_points: Vec<Point2D> = Vec::with_capacity(n + 3);
    all_points.extend_from_slice(points);
    all_points.push(Point2D {
        x: mid_x - 20.0 * d_max,
        y: mid_y - d_max,
    }); // index n
    all_points.push(Point2D {
        x: mid_x,
        y: mid_y + 20.0 * d_max,
    }); // index n+1
    all_points.push(Point2D {
        x: mid_x + 20.0 * d_max,
        y: mid_y - d_max,
    }); // index n+2

    // super triangle の外接円情報
    let super_tri = Triangle { v: [n, n + 1, n + 2] };
    let mut triangles: Vec<Triangle> = vec![super_tri];
    let mut circumcircles: Vec<Option<(Point2D, f64)>> = vec![circumcircle(
        &all_points[n],
        &all_points[n + 1],
        &all_points[n + 2],
    )];

    // 各点を追加
    for i in 0..n {
        let p = &all_points[i];

        // 外接円に点が含まれる三角形を検出
        let mut bad_triangles: Vec<usize> = Vec::new();
        for (j, _tri) in triangles.iter().enumerate() {
            if let Some((ref center, r_sq)) = circumcircles[j] {
                if in_circumcircle(p, center, r_sq) {
                    bad_triangles.push(j);
                }
            }
        }

        // Bad triangles の境界辺を抽出
        let mut polygon: Vec<[usize; 2]> = Vec::new();
        for &bi in &bad_triangles {
            let tri = &triangles[bi];
            for edge_idx in 0..3 {
                let e = [tri.v[edge_idx], tri.v[(edge_idx + 1) % 3]];
                // この辺が他の bad triangle と共有されていない場合のみ追加
                let shared = bad_triangles.iter().any(|&bj| {
                    bj != bi && {
                        let other = &triangles[bj];
                        edge_in_triangle(e, other)
                    }
                });
                if !shared {
                    polygon.push(e);
                }
            }
        }

        // Bad triangles を削除（逆順で）
        bad_triangles.sort_unstable();
        for &bi in bad_triangles.iter().rev() {
            triangles.swap_remove(bi);
            circumcircles.swap_remove(bi);
        }

        // 境界辺から新しい三角形を作成
        for edge in &polygon {
            let new_tri = Triangle {
                v: [edge[0], edge[1], i],
            };
            let cc = circumcircle(
                &all_points[new_tri.v[0]],
                &all_points[new_tri.v[1]],
                &all_points[new_tri.v[2]],
            );
            triangles.push(new_tri);
            circumcircles.push(cc);
        }
    }

    // Super triangle の頂点を含む三角形を除去
    let result: Vec<[usize; 3]> = triangles
        .into_iter()
        .filter(|tri| tri.v[0] < n && tri.v[1] < n && tri.v[2] < n)
        .map(|tri| tri.v)
        .collect();

    DelaunayResult { triangles: result }
}

/// 辺が三角形に含まれるかチェック（順序不問）
fn edge_in_triangle(edge: [usize; 2], tri: &Triangle) -> bool {
    for i in 0..3 {
        let e = [tri.v[i], tri.v[(i + 1) % 3]];
        if (edge[0] == e[0] && edge[1] == e[1]) || (edge[0] == e[1] && edge[1] == e[0]) {
            return true;
        }
    }
    false
}

/// ドロネー三角形分割からボロノイ図を構築する
///
/// # 引数
/// * `points` - 母点の配列
/// * `bounds` - バウンディングボックス `(min_x, min_y, max_x, max_y)`
pub fn voronoi_from_delaunay(
    points: &[Point2D],
    bounds: (f64, f64, f64, f64),
) -> VoronoiResult {
    let delaunay = delaunay_triangulation(points);
    let n = points.len();

    // 各三角形の外心を計算
    let circumcenters: Vec<Option<Point2D>> = delaunay
        .triangles
        .iter()
        .map(|tri| {
            circumcircle(&points[tri[0]], &points[tri[1]], &points[tri[2]])
                .map(|(center, _)| center)
        })
        .collect();

    // 隣接三角形を検出してボロノイ辺を生成
    let mut edges: Vec<VoronoiEdge> = Vec::new();
    let num_tri = delaunay.triangles.len();

    for i in 0..num_tri {
        for j in (i + 1)..num_tri {
            // 共有辺があるかチェック
            if triangles_share_edge(&delaunay.triangles[i], &delaunay.triangles[j]) {
                if let (Some(c1), Some(c2)) = (&circumcenters[i], &circumcenters[j]) {
                    // bounds 内にクリップ
                    if point_in_bounds(c1, bounds) || point_in_bounds(c2, bounds) {
                        edges.push(VoronoiEdge {
                            start: *c1,
                            end: *c2,
                        });
                    }
                }
            }
        }
    }

    // 各母点のボロノイセルを構築
    let mut cells: Vec<VoronoiCell> = Vec::with_capacity(n);
    for site_idx in 0..n {
        // この母点を含む三角形の外心を収集
        let mut cell_vertices: Vec<Point2D> = Vec::new();
        for (tri_idx, tri) in delaunay.triangles.iter().enumerate() {
            if tri.contains(&site_idx) {
                if let Some(ref cc) = circumcenters[tri_idx] {
                    cell_vertices.push(*cc);
                }
            }
        }

        // 重心からの角度でソート（反時計回り）
        if cell_vertices.len() >= 2 {
            let cx: f64 =
                cell_vertices.iter().map(|v| v.x).sum::<f64>() / cell_vertices.len() as f64;
            let cy: f64 =
                cell_vertices.iter().map(|v| v.y).sum::<f64>() / cell_vertices.len() as f64;
            cell_vertices.sort_by(|a, b| {
                let angle_a = libm::atan2(a.y - cy, a.x - cx);
                let angle_b = libm::atan2(b.y - cy, b.x - cx);
                angle_a.partial_cmp(&angle_b).unwrap_or(core::cmp::Ordering::Equal)
            });
        }

        cells.push(VoronoiCell {
            site_index: site_idx,
            vertices: cell_vertices,
        });
    }

    VoronoiResult { edges, cells }
}

/// 2つの三角形が辺を共有しているかチェック
fn triangles_share_edge(t1: &[usize; 3], t2: &[usize; 3]) -> bool {
    let mut shared = 0;
    for &v in t1 {
        if t2.contains(&v) {
            shared += 1;
        }
    }
    shared >= 2
}

/// 点がバウンディングボックス内にあるかチェック
fn point_in_bounds(p: &Point2D, bounds: (f64, f64, f64, f64)) -> bool {
    p.x >= bounds.0 && p.x <= bounds.2 && p.y >= bounds.1 && p.y <= bounds.3
}

/// 地理座標からボロノイ図を計算する
///
/// 正距円筒図法で投影してからボロノイ計算し、逆投影する。
pub fn voronoi_from_coordinates(
    coords: &[crate::coordinate::Coordinate],
    bounds: Option<(f64, f64, f64, f64)>,
) -> VoronoiResult {
    use crate::constants::EARTH_RADIUS_KM;

    if coords.len() < 3 {
        return VoronoiResult {
            edges: vec![],
            cells: vec![],
        };
    }

    // 中心緯度を求める
    let mean_lat: f64 = coords.iter().map(|c| c.latitude).sum::<f64>() / coords.len() as f64;
    let cos_lat = libm::cos(crate::coordinate::Coordinate::to_radians(mean_lat));

    // 正距円筒図法で投影
    let projected: Vec<Point2D> = coords
        .iter()
        .map(|c| Point2D {
            x: crate::coordinate::Coordinate::to_radians(c.longitude) * EARTH_RADIUS_KM * cos_lat,
            y: crate::coordinate::Coordinate::to_radians(c.latitude) * EARTH_RADIUS_KM,
        })
        .collect();

    // bounds を投影座標系に変換
    let proj_bounds = match bounds {
        Some((min_lat, min_lon, max_lat, max_lon)) => {
            let x_min = crate::coordinate::Coordinate::to_radians(min_lon) * EARTH_RADIUS_KM * cos_lat;
            let y_min = crate::coordinate::Coordinate::to_radians(min_lat) * EARTH_RADIUS_KM;
            let x_max = crate::coordinate::Coordinate::to_radians(max_lon) * EARTH_RADIUS_KM * cos_lat;
            let y_max = crate::coordinate::Coordinate::to_radians(max_lat) * EARTH_RADIUS_KM;
            (x_min, y_min, x_max, y_max)
        }
        None => {
            // 点群のバウンディングボックスを 20% 拡大
            let mut min_x = projected[0].x;
            let mut max_x = projected[0].x;
            let mut min_y = projected[0].y;
            let mut max_y = projected[0].y;
            for p in &projected {
                if p.x < min_x { min_x = p.x; }
                if p.x > max_x { max_x = p.x; }
                if p.y < min_y { min_y = p.y; }
                if p.y > max_y { max_y = p.y; }
            }
            let pad_x = (max_x - min_x) * 0.2;
            let pad_y = (max_y - min_y) * 0.2;
            (min_x - pad_x, min_y - pad_y, max_x + pad_x, max_y + pad_y)
        }
    };

    let voronoi = voronoi_from_delaunay(&projected, proj_bounds);

    // 逆投影（投影座標 → 地理座標）
    let inv = |p: &Point2D| -> Point2D {
        let lon_rad = p.x / (EARTH_RADIUS_KM * cos_lat);
        let lat_rad = p.y / EARTH_RADIUS_KM;
        Point2D {
            x: crate::coordinate::Coordinate::to_degrees(lon_rad),
            y: crate::coordinate::Coordinate::to_degrees(lat_rad),
        }
    };

    let edges = voronoi
        .edges
        .iter()
        .map(|e| VoronoiEdge {
            start: inv(&e.start),
            end: inv(&e.end),
        })
        .collect();

    let cells = voronoi
        .cells
        .iter()
        .map(|c| VoronoiCell {
            site_index: c.site_index,
            vertices: c.vertices.iter().map(&inv).collect(),
        })
        .collect();

    VoronoiResult { edges, cells }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3点のドロネー三角形分割
    #[test]
    fn test_delaunay_three_points() {
        let points = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 1.0, y: 0.0 },
            Point2D { x: 0.5, y: 1.0 },
        ];
        let result = delaunay_triangulation(&points);
        assert_eq!(result.triangles.len(), 1, "3点で1三角形");
    }

    /// 4点（正方形）のドロネー三角形分割
    #[test]
    fn test_delaunay_four_points_square() {
        let points = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 1.0, y: 0.0 },
            Point2D { x: 1.0, y: 1.0 },
            Point2D { x: 0.0, y: 1.0 },
        ];
        let result = delaunay_triangulation(&points);
        assert_eq!(result.triangles.len(), 2, "4点で2三角形");
    }

    /// 5点のドロネー → ボロノイ
    #[test]
    fn test_voronoi_five_points() {
        let points = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 4.0, y: 0.0 },
            Point2D { x: 4.0, y: 4.0 },
            Point2D { x: 0.0, y: 4.0 },
            Point2D { x: 2.0, y: 2.0 },
        ];
        let voronoi = voronoi_from_delaunay(&points, (-1.0, -1.0, 5.0, 5.0));
        assert!(
            !voronoi.edges.is_empty(),
            "5点でボロノイ辺が生成される"
        );
        assert_eq!(voronoi.cells.len(), 5, "5点で5セル");
    }

    /// 点が2点未満の場合は空を返す
    #[test]
    fn test_delaunay_too_few_points() {
        let result = delaunay_triangulation(&[Point2D { x: 0.0, y: 0.0 }]);
        assert!(result.triangles.is_empty());
    }

    /// 地理座標からのボロノイ（東京周辺5点）
    #[test]
    fn test_voronoi_from_geo_coords() {
        let coords = vec![
            crate::coordinate::Coordinate::new(35.68, 139.77), // 東京
            crate::coordinate::Coordinate::new(35.45, 139.64), // 横浜
            crate::coordinate::Coordinate::new(35.86, 139.65), // さいたま
            crate::coordinate::Coordinate::new(35.61, 140.12), // 千葉
            crate::coordinate::Coordinate::new(35.69, 139.41), // 八王子
        ];
        let result = voronoi_from_coordinates(&coords, None);
        assert_eq!(result.cells.len(), 5);
        assert!(!result.edges.is_empty());
    }

    /// 共線点（退化ケース）でパニックしないこと
    #[test]
    fn test_delaunay_collinear_points_no_panic() {
        let points = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 1.0, y: 0.0 },
            Point2D { x: 2.0, y: 0.0 }, // 3点が一直線上
        ];
        // circumcircle が None を返すため三角形が生成されないが、パニックしてはいけない
        let result = delaunay_triangulation(&points);
        // 共線なので有効な三角形は 0 個
        assert_eq!(result.triangles.len(), 0);
    }

    /// 重複点があってもパニックしないこと
    #[test]
    fn test_delaunay_duplicate_points_no_panic() {
        let points = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 0.0, y: 0.0 }, // 重複
            Point2D { x: 1.0, y: 1.0 },
        ];
        // 重複点は共線扱いになる可能性があるが、いずれにせよパニックしてはいけない
        let _ = delaunay_triangulation(&points);
    }

    /// 共線点のボロノイ計算でパニックしないこと
    #[test]
    fn test_voronoi_collinear_no_panic() {
        let points = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 1.0, y: 0.0 },
            Point2D { x: 2.0, y: 0.0 },
        ];
        let result = voronoi_from_delaunay(&points, (-1.0, -1.0, 3.0, 1.0));
        // 共線点では三角形が作れないため辺もセル頂点もないが、パニックしてはいけない
        assert!(result.edges.is_empty());
    }

    /// 外接円の計算精度チェック
    #[test]
    fn test_circumcircle_basic() {
        // 正三角形の外心は重心と一致
        let a = Point2D { x: 0.0, y: 0.0 };
        let b = Point2D { x: 2.0, y: 0.0 };
        let c = Point2D {
            x: 1.0,
            y: libm::sqrt(3.0),
        };
        let (center, _r_sq) = circumcircle(&a, &b, &c).unwrap();
        assert!(
            (center.x - 1.0).abs() < 1e-6,
            "cx={}",
            center.x
        );
        // 重心 y = sqrt(3)/3 ≈ 0.577
        assert!(
            (center.y - libm::sqrt(3.0) / 3.0).abs() < 1e-6,
            "cy={}",
            center.y
        );
    }
}
