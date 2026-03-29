# 設計書 03: データベース（SurrealDB）

## 概要

SurrealDB 3.x を **embedded モード（SurrealKV）** で使用する。
別プロセス不要で、アプリバイナリ1つで完結する。

> **注意**: RocksDB（kv-rocksdb）は LLVM 依存のため Windows ビルドが困難。
> SurrealKV（純 Rust 実装）を使用することでクロスプラットフォーム対応が容易になる。

開発時は `mem://`（インメモリ）、本番は `surrealkv://path`（ファイル永続化）を切り替える。

---

## Cargo.toml（backend クレート）

```toml
[dependencies]
# kv-surrealkv: 純 Rust 実装、LLVM 不要 / kv-mem: テスト用インメモリ
surrealdb = { version = "3", features = ["kv-surrealkv", "kv-mem"] }
```

---

## 接続設定（Rust）

```rust
use surrealdb::{engine::any, Surreal};

/// 統一 DB 接続型（any::Any で mem:// / surrealkv:// 両方対応）
pub type DbConn = Surreal<any::Any>;

/// 本番: SurrealKV 永続化（LLVM 不要・純 Rust 実装）
pub async fn connect(db_path: &str) -> anyhow::Result<DbConn> {
    let url = format!("surrealkv://{db_path}");
    let db = any::connect(url).await?;
    db.use_ns("geo_route_studio").use_db("main").await?;
    Ok(db)
}

/// 開発/テスト: インメモリ
pub async fn connect_mem() -> anyhow::Result<DbConn> {
    let db = any::connect("mem://").await?;
    db.use_ns("geo_route_studio").use_db("main").await?;
    Ok(db)
}
```

---

## スキーマ設計

### ER図

```
route (1) ──── (N) waypoint
  │
  └── path: geometry<linestring>  ← 経路全体の LineString
  └── segments: 統計情報（区間数・総距離等）
```

### テーブル一覧

| テーブル名 | 役割 |
|---|---|
| `route` | 経路のメタデータ・LineString |
| `waypoint` | 経路上の各分割点 |
| `share` | 共有リンクトークン（F09） |

---

## SurrealQL スキーマ定義

> **実装方針**: SurrealDB 3.x の geometry 型構文が変更されたため、
> SCHEMALESS テーブルでインデックスのみ定義し、フィールドバリデーションは
> アプリ層（`models/request.rs`）で実施する。

```sql
-- ================================================
-- route / waypoint テーブル（SCHEMALESS）
-- ================================================
DEFINE TABLE IF NOT EXISTS route;
DEFINE TABLE IF NOT EXISTS waypoint;

-- route の作成日時でソート
DEFINE INDEX IF NOT EXISTS idx_route_created_at
    ON TABLE route FIELDS created_at;

-- waypoint を route + seq でソート取得
DEFINE INDEX IF NOT EXISTS idx_waypoint_route_seq
    ON TABLE waypoint FIELDS route, seq;

-- 共有リンク（F09）
DEFINE TABLE IF NOT EXISTS share;

-- share のトークン検索用ユニークインデックス
DEFINE INDEX IF NOT EXISTS idx_share_token
    ON TABLE share FIELDS token UNIQUE;
```

### 参考: 旧 SCHEMAFULL 定義（廃止・geometry 型構文問題のため使用不可）

```sql
-- ================================================
-- route テーブル（参考のみ・実装では使用しない）
-- ================================================
DEFINE TABLE route SCHEMAFULL;

DEFINE FIELD name
    ON TABLE route
    TYPE string
    ASSERT $value != NONE AND string::len($value) > 0;

DEFINE FIELD description
    ON TABLE route
    TYPE option<string>;

DEFINE FIELD created_at
    ON TABLE route
    TYPE datetime
    DEFAULT time::now();

DEFINE FIELD updated_at
    ON TABLE route
    TYPE datetime
    DEFAULT time::now();

-- GeoJSON LineString として経路全体を保存
-- 例: { type: "LineString", coordinates: [[139.65, 35.68], [135.50, 34.69]] }
DEFINE FIELD path
    ON TABLE route
    TYPE option<geometry<linestring>>;

-- 総距離（km）
DEFINE FIELD total_distance_km
    ON TABLE route
    TYPE float
    DEFAULT 0.0;

-- 分割間隔（km）
DEFINE FIELD division_km
    ON TABLE route
    TYPE float
    DEFAULT 1.0;

-- 元の入力座標リスト（緯度経度のみ、順序保持）
-- waypoint の parent として使うほか、再計算時の入力にも使う
DEFINE FIELD input_coordinates
    ON TABLE route
    TYPE array<geometry<point>>;

-- 区間数（入力座標数 - 1）
DEFINE FIELD segment_count
    ON TABLE route
    TYPE int
    DEFAULT 0;

-- ================================================
-- waypoint テーブル
-- route の各分割点（始点・中間点・終点）
-- ================================================
DEFINE TABLE waypoint SCHEMAFULL;

-- 親ルートへの参照
DEFINE FIELD route
    ON TABLE waypoint
    TYPE record<route>;

-- 点の位置（GeoJSON Point）
DEFINE FIELD location
    ON TABLE waypoint
    TYPE geometry<point>;

-- 経路上の順番（0始まり）
DEFINE FIELD seq
    ON TABLE waypoint
    TYPE int;

-- 前点からの距離（km、始点は 0.0）
DEFINE FIELD distance_from_prev
    ON TABLE waypoint
    TYPE float
    DEFAULT 0.0;

-- 始点からの累積距離（km）
DEFINE FIELD cumulative_distance
    ON TABLE waypoint
    TYPE float
    DEFAULT 0.0;

-- ================================================
-- インデックス
-- ================================================

-- route の作成日時でソート
DEFINE INDEX idx_route_created_at
    ON TABLE route
    FIELDS created_at;

-- waypoint を route + seq でソート取得
DEFINE INDEX idx_waypoint_route_seq
    ON TABLE waypoint
    FIELDS route, seq;
```

---

## Rust モデル型

> **実装注意**: SurrealDB 3.x の ID・日時フィールドは形式が可変（文字列 or オブジェクト）
> なため、`surrealdb::sql::Thing` ではなく `serde_json::Value` で受け取る。
> 変換は各モデルのメソッド（`id_str()`, `created_at_str()` 等）で行う。

```rust
use serde::{Deserialize, Serialize};

/// route テーブルに対応する DB 取得型（backend の db/models.rs を参照）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbRoute {
    /// "route:xxxx" 形式の文字列、またはオブジェクト形式
    pub id: serde_json::Value,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub division_km: f64,
    pub segment_count: i64,
    /// GeoJSON LineString
    pub path: Option<serde_json::Value>,
    /// GeoJSON Point 配列（SurrealDB が Point 形式で返すため Value で受け取る）
    /// 変換後は [longitude, latitude] 順の配列
    pub input_coordinates: Vec<serde_json::Value>,
    pub created_at: serde_json::Value,
    pub updated_at: serde_json::Value,
}

/// waypoint テーブルに対応する DB 取得型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbWaypoint {
    pub id: serde_json::Value,
    pub route: serde_json::Value,
    /// GeoJSON Point: { type: "Point", coordinates: [lon, lat] }
    pub location: serde_json::Value,
    pub seq: i64,
    pub distance_from_prev: f64,
    pub cumulative_distance: f64,
}

impl DbWaypoint {
    /// GeoJSON Point の (latitude, longitude) を返す
    pub fn lat_lon(&self) -> Option<(f64, f64)> {
        let coords = self.location.get("coordinates")?;
        let lon = coords.get(0)?.as_f64()?;
        let lat = coords.get(1)?.as_f64()?;
        Some((lat, lon))
    }
}

/// route + waypoints を一度に取得するクエリ結果型
#[derive(Debug, Deserialize)]
pub struct DbRouteWithWaypoints {
    pub id: serde_json::Value,
    pub name: String,
    pub description: Option<String>,
    pub total_distance_km: f64,
    pub division_km: f64,
    pub segment_count: i64,
    pub path: Option<serde_json::Value>,
    #[serde(default)]
    pub input_coordinates: Vec<serde_json::Value>,
    pub created_at: serde_json::Value,
    pub updated_at: serde_json::Value,
    #[serde(default)]
    pub waypoints: Vec<DbWaypoint>,
}
```

---

## CRUD クエリ例（SurrealQL）

### Route の作成

```sql
CREATE route:ulid() CONTENT {
    name: "東京〜大阪",
    description: "新幹線ルート",
    total_distance_km: 402.0,
    division_km: 10.0,
    segment_count: 1,
    input_coordinates: [
        { type: "Point", coordinates: [139.6503, 35.6762] },
        { type: "Point", coordinates: [135.5023, 34.6937] }
    ],
    path: {
        type: "LineString",
        coordinates: [
            [139.6503, 35.6762],
            [135.5023, 34.6937]
        ]
    }
};
```

### Route 一覧取得（作成日時降順）

```sql
SELECT id, name, description, total_distance_km, created_at
FROM route
ORDER BY created_at DESC
LIMIT 20;
```

### Route と全 Waypoint を同時取得

```sql
SELECT *,
    (SELECT * FROM waypoint WHERE route = $parent.id ORDER BY seq ASC) AS waypoints
FROM route
WHERE id = route:xxxxxxxx;
```

### 指定半径内の Waypoint 検索

```sql
-- SurrealDB の geo::distance は メートル 返し
-- 東京駅周辺 5km 以内
SELECT *, geo::distance(
    { type: "Point", coordinates: [139.7671, 35.6812] },
    location
) AS dist_m
FROM waypoint
WHERE geo::distance(
    { type: "Point", coordinates: [139.7671, 35.6812] },
    location
) < 5000
ORDER BY dist_m ASC;
```

### Route 削除（紐づく Waypoint も削除）

```sql
BEGIN TRANSACTION;
DELETE waypoint WHERE route = route:xxxxxxxx;
DELETE route:xxxxxxxx;
COMMIT TRANSACTION;
```

---

## Rust CRUD 実装例（backend クレート）

```rust
use crate::db::DbConn;

/// Route 一覧取得
pub async fn list_routes(db: &DbConn) -> surrealdb::Result<Vec<Route>> {
    db.query("SELECT id, name, description, total_distance_km, created_at FROM route ORDER BY created_at DESC LIMIT 50")
        .await?
        .take(0)
}

/// Route 1件取得（Waypoint込み）
pub async fn get_route(db: &DbConn, id: &str) -> surrealdb::Result<Option<Route>> {
    db.select(("route", id)).await
}

/// Route 作成
pub async fn create_route(db: &DbConn, data: CreateRoute) -> surrealdb::Result<Option<Route>> {
    db.create("route").content(data).await
}

/// Route 更新（名前・説明のみ）
pub async fn update_route_meta(
    db: &DbConn,
    id: &str,
    name: &str,
    description: Option<&str>,
) -> surrealdb::Result<Option<Route>> {
    db.update(("route", id))
        .merge(serde_json::json!({
            "name": name,
            "description": description,
            "updated_at": chrono::Utc::now().to_rfc3339(),
        }))
        .await
}

/// Route と Waypoint を一括削除
pub async fn delete_route(db: &DbConn, id: &str) -> surrealdb::Result<()> {
    // waypoint を削除（type::record() で文字列を Record ID に変換して比較、SurrealDB 3）
    db.query("DELETE waypoint WHERE route = type::record('route', $id)")
        .bind(("id", id.to_string()))
        .await?;
    // route 本体を削除（SDK の tuple 記法で Record ID を直接指定）
    let _: Option<serde_json::Value> = db.delete(("route", id)).await?;
    Ok(())
}

/// Waypoint 一括挿入
pub async fn insert_waypoints(
    db: &DbConn,
    waypoints: Vec<Waypoint>,
) -> surrealdb::Result<Vec<Waypoint>> {
    db.insert("waypoint").content(waypoints).await
}
```

---

## 座標系の注意点

SurrealDB の GeoJSON は **[経度, 緯度]** 順（GeoJSON 標準）。

| 層 | 緯度・経度の順序 |
|---|---|
| C++ / Rust `geo_core` | `latitude` → `longitude` |
| SurrealDB geometry | `[longitude, latitude]` ← GeoJSON準拠 |
| Leaflet.js | `[latitude, longitude]` |

変換は backend の `models/convert.rs` で一元管理し、各層が独自に変換しないようにする。

```rust
/// geo_core::Coordinate → SurrealDB/GeoJSON 用タプル (lon, lat)
pub fn to_geojson_point(c: &Coordinate) -> (f64, f64) {
    (c.longitude, c.latitude)
}

/// geo_core::Coordinate → GeoJSON 用配列 [lon, lat]（JSON シリアライズ向け）
pub fn to_geojson_coord_array(c: &Coordinate) -> [f64; 2] {
    [c.longitude, c.latitude]
}

/// geo_core::Coordinate → GeoJSON Point JSON Value
pub fn to_geojson_point_value(c: &Coordinate) -> serde_json::Value {
    serde_json::json!({
        "type": "Point",
        "coordinates": [c.longitude, c.latitude]
    })
}

/// SurrealDB/GeoJSON タプル (lon, lat) → geo_core::Coordinate
pub fn from_geojson_point(lon: f64, lat: f64) -> Coordinate {
    Coordinate::new(lat, lon)
}

/// GeoJSON Point JSON Value から Coordinate を抽出する
pub fn coord_from_geojson(v: &serde_json::Value) -> Option<Coordinate> {
    let coords = v.get("coordinates")?;
    let lon = coords.get(0)?.as_f64()?;
    let lat = coords.get(1)?.as_f64()?;
    Some(Coordinate::new(lat, lon))
}

/// GeoJSON Point JSON Value から [lon, lat] タプルを抽出する
pub fn lon_lat_from_geojson(v: &serde_json::Value) -> Option<(f64, f64)> {
    let coords = v.get("coordinates")?;
    let lon = coords.get(0)?.as_f64()?;
    let lat = coords.get(1)?.as_f64()?;
    Some((lon, lat))
}
```
