# F12: 道路ルーティング (Road Routing)

## 概要

地図上の2点以上のウェイポイント間を、実際の道路ネットワークに沿ったルートで接続する機能。現在は測地線（直線）で結んでいるが、本機能により車・徒歩の実用的な経路探索が可能になる。

外部ルーティングエンジンとして [OSRM (Open Source Routing Machine)](http://project-osrm.org/) を使用する。開発時は公開デモサーバー (`router.project-osrm.org`)、本番環境では Docker セルフホストで運用する。バックエンドにプロキシエンドポイントを設け、CORS 回避・エラーハンドリング・レスポンス正規化を行う。

---

## アーキテクチャ

```
frontend/src/components/MapEditor.svelte       ← ルーティングモード切り替え・道路ルート描画
frontend/src/components/RouteForm.svelte        ← モード選択 UI（直線/車/徒歩）
frontend/src/lib/api.ts                         ← /api/routing エンドポイント呼び出し追加
frontend/src/lib/routeStore.svelte.ts           ← routingMode, roadRoute ステート追加
crates/backend/src/handlers/routing.rs          ← 新規（OSRM プロキシハンドラ）
crates/backend/src/app.rs                       ← ルート追加
crates/backend/src/config.rs                    ← OSRM_URL 環境変数追加
```

### データフロー

```
ユーザーが座標を追加 (MapEditor)
  ↓
routingMode が "car" or "foot" の場合
  ↓
frontend → POST /api/routing (coordinates + profile)
  ↓
backend → GET {OSRM_URL}/route/v1/{profile}/{coords}?...
  ↓
OSRM レスポンス (GeoJSON geometry + distance + duration)
  ↓
backend → 正規化して返却
  ↓
frontend → Leaflet にデコード済みポリラインを描画
         → 距離・所要時間を表示
         → 標高取得は道路ルート上の分割点で実行可能
```

### OSRM デプロイ構成

| 環境 | OSRM_URL | 備考 |
|------|----------|------|
| 開発 | `https://router.project-osrm.org` | 無料デモ。レート制限あり。`car` プロファイルのみ |
| 本番 | `http://localhost:5000` | Docker セルフホスト。全プロファイル対応 |

環境変数 `OSRM_URL` で切り替え。デフォルトは公開デモサーバー。

---

## OSRM API 仕様（使用するエンドポイント）

### Route Service

```
GET /route/v1/{profile}/{coordinates}?overview=full&geometries=geojson&steps=true&annotations=distance,duration
```

| パラメータ | 説明 | 例 |
|-----------|------|-----|
| `profile` | 移動手段 | `car`, `foot`（`bicycle` は将来対応） |
| `coordinates` | `lon,lat;lon,lat;...` 形式 | `139.77,35.68;139.64,35.45` |
| `overview` | ルート概要の精度 | `full`（全ポイント） |
| `geometries` | 形式 | `geojson`（GeoJSON LineString） |
| `steps` | ターンバイターン指示 | `true` |
| `annotations` | 区間メタデータ | `distance,duration` |

**注意**: OSRM の座標順序は `longitude,latitude`（GeoJSON 準拠）。

### レスポンス例

```json
{
  "code": "Ok",
  "routes": [
    {
      "distance": 12345.6,
      "duration": 890.5,
      "geometry": {
        "type": "LineString",
        "coordinates": [[139.77, 35.68], [139.75, 35.67], ...]
      },
      "legs": [
        {
          "distance": 6000.0,
          "duration": 450.0,
          "steps": [
            {
              "maneuver": { "type": "depart", "location": [139.77, 35.68] },
              "name": "国道1号",
              "distance": 1200.0,
              "duration": 60.0
            }
          ]
        }
      ]
    }
  ],
  "waypoints": [
    { "location": [139.7701, 35.6801], "name": "国道1号" }
  ]
}
```

---

## データモデル

### フロントエンド — routeStore 追加フィールド

```typescript
// frontend/src/lib/routeStore.svelte.ts に追加

/** ルーティングモード */
type RoutingMode = 'straight' | 'car' | 'foot';

/** 道路ルーティング結果 */
interface RoadRoute {
  /** 道路に沿ったジオメトリ（[lat, lon][] — Leaflet 用） */
  geometry: [number, number][];
  /** 道路距離（m） */
  distance_m: number;
  /** 所要時間（秒） */
  duration_s: number;
  /** 区間情報 */
  legs: Array<{
    distance_m: number;
    duration_s: number;
    steps: Array<{
      name: string;
      distance_m: number;
      duration_s: number;
      maneuver_type: string;
    }>;
  }>;
}

// editor ステートに追加
{
  routingMode: RoutingMode;  // デフォルト: 'straight'
  roadRoute: RoadRoute | null;
  routingLoading: boolean;
  routingError: string | null;
}
```

### バックエンド — リクエスト・レスポンス構造体

```rust
// crates/backend/src/handlers/routing.rs

use serde::{Deserialize, Serialize};

/// ルーティングリクエスト
#[derive(Debug, Deserialize)]
pub struct RoutingRequest {
    /// 座標リスト（latitude, longitude 順 — API 共通規約）
    pub coordinates: Vec<[f64; 2]>,
    /// 移動手段
    pub profile: RoutingProfile,
}

/// 移動手段
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum RoutingProfile {
    Car,
    Foot,
}

impl RoutingProfile {
    /// OSRM API のプロファイル文字列
    fn as_osrm_str(&self) -> &'static str {
        match self {
            Self::Car => "car",
            Self::Foot => "foot",
        }
    }
}

/// ルーティングレスポンス
#[derive(Debug, Serialize)]
pub struct RoutingResponse {
    /// 道路に沿ったジオメトリ（[longitude, latitude][] — GeoJSON 順）
    pub geometry: Vec<[f64; 2]>,
    /// 総距離（m）
    pub distance_m: f64,
    /// 総所要時間（秒）
    pub duration_s: f64,
    /// 区間情報
    pub legs: Vec<RoutingLeg>,
}

#[derive(Debug, Serialize)]
pub struct RoutingLeg {
    pub distance_m: f64,
    pub duration_s: f64,
    pub steps: Vec<RoutingStep>,
}

#[derive(Debug, Serialize)]
pub struct RoutingStep {
    pub name: String,
    pub distance_m: f64,
    pub duration_s: f64,
    pub maneuver_type: String,
}
```

### 座標変換の注意

| 層 | 座標順序 | 変換箇所 |
|---|---|---|
| フロントエンド API 呼び出し | `[latitude, longitude]` | api.ts |
| バックエンド → OSRM | `longitude,latitude` | routing.rs 内で変換 |
| OSRM レスポンス geometry | `[longitude, latitude]` | GeoJSON 準拠 |
| バックエンド → フロントエンド | `[longitude, latitude]` | GeoJSON のまま返す |
| フロントエンド → Leaflet 描画 | `[latitude, longitude]` | coords.ts で変換 |

**重要**: 既存の `models/convert.rs`（バックエンド）と `utils/coords.ts`（フロントエンド）の変換パターンに従う。routing.rs 内で独自に座標変換しない。

---

## API 仕様

### POST /api/routing — 道路ルーティング

ウェイポイント間の道路ルートを計算する。

#### リクエスト

```json
{
  "coordinates": [
    [35.6812, 139.7671],
    [35.4437, 139.6380]
  ],
  "profile": "car"
}
```

| フィールド | 型 | 必須 | 説明 |
|-----------|-----|------|------|
| `coordinates` | `[f64; 2][]` | Yes | `[latitude, longitude]` の配列。2点以上 |
| `profile` | `string` | Yes | `"car"` or `"foot"` |

#### レスポンス (200 OK)

```json
{
  "data": {
    "geometry": [[139.7671, 35.6812], [139.7550, 35.6700], ...],
    "distance_m": 32450.5,
    "duration_s": 2340.0,
    "legs": [
      {
        "distance_m": 32450.5,
        "duration_s": 2340.0,
        "steps": [
          {
            "name": "国道1号",
            "distance_m": 1200.0,
            "duration_s": 60.0,
            "maneuver_type": "depart"
          }
        ]
      }
    ]
  }
}
```

#### エラーケース

| ステータス | 条件 | レスポンス |
|-----------|------|-----------|
| 400 | 座標が2点未満 | `{"error": "2点以上の座標が必要です"}` |
| 400 | 無効なプロファイル | `{"error": "無効なプロファイル: xxx"}` |
| 502 | OSRM がルートを見つけられない | `{"error": "ルートが見つかりません"}` |
| 502 | OSRM への接続失敗 | `{"error": "ルーティングサーバーに接続できません"}` |
| 500 | OSRM レスポンスのパースエラー | `{"error": "ルーティング結果の解析に失敗しました"}` |

---

## 設定

### 環境変数

| 変数名 | デフォルト | 説明 |
|--------|----------|------|
| `OSRM_URL` | `https://router.project-osrm.org` | OSRM サーバーの URL |

```rust
// crates/backend/src/config.rs に追加
pub struct Config {
    // ...既存フィールド...
    /// OSRM サーバー URL
    pub osrm_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            // ...
            osrm_url: std::env::var("OSRM_URL")
                .unwrap_or_else(|_| "https://router.project-osrm.org".into()),
        }
    }
}
```

### Docker セルフホスト（本番用）

```yaml
# docker-compose.yml（参考）
services:
  osrm-car:
    image: osrm/osrm-backend:latest
    ports:
      - "5000:5000"
    volumes:
      - ./osrm-data:/data
    command: osrm-routed --algorithm mld /data/japan-latest.osrm

  osrm-foot:
    image: osrm/osrm-backend:latest
    ports:
      - "5001:5000"
    volumes:
      - ./osrm-data-foot:/data
    command: osrm-routed --algorithm mld /data/japan-latest.osrm
```

**OSM データ準備手順**:
```bash
# 日本の OSM データをダウンロード
wget https://download.geofabrik.de/asia/japan-latest.osm.pbf

# car プロファイルで前処理
docker run -t -v $(pwd):/data osrm/osrm-backend osrm-extract -p /opt/car.lua /data/japan-latest.osm.pbf
docker run -t -v $(pwd):/data osrm/osrm-backend osrm-partition /data/japan-latest.osrm
docker run -t -v $(pwd):/data osrm/osrm-backend osrm-customize /data/japan-latest.osrm

# foot プロファイルは別ディレクトリで同様に（-p /opt/foot.lua）
```

**注意**: `foot` プロファイルを使う場合は別のプリプロセス済みデータが必要。本番で複数プロファイル対応する場合は `OSRM_CAR_URL` / `OSRM_FOOT_URL` のように分離する設計も検討する。

---

## フロントエンド UI 設計

### RouteForm — モード選択

計算方式トグル（Haversine / Vincenty）の上に「経路モード」を追加:

```
経路モード
┌──────────┬──────────┬──────────┐
│  直線    │   車     │  徒歩    │
└──────────┴──────────┴──────────┘
```

- `直線`: 現在の測地線計算（既存動作）
- `車`: OSRM `car` プロファイル
- `徒歩`: OSRM `foot` プロファイル

車・徒歩モードでは:
- 計算方式トグル（Haversine / Vincenty）は非表示（道路距離のため不要）
- 分割距離スライダーは非表示（OSRM が道路に沿った点列を返すため不要）
- 代わりに「距離」「所要時間」を表示

### MapEditor — 道路ルート描画

車・徒歩モードの場合:
- 既存の直線ポリラインに代えて、OSRM から返されたジオメトリを描画
- 色: 車 = `#3388ff`（既存と同じ青）、徒歩 = `#27ae60`（緑）
- ウェイポイントマーカーは座標リストの入力点のまま（OSRM がスナップした位置ではない）
- 分割点マーカーは非表示（代わりにターンバイターン指示点を表示可能 — 将来拡張）

### 距離・時間の表示

現在の「総距離: XX.XX km / 分割点: N 点」の位置に:

```
道路距離: 32.5 km
所要時間: 約 39 分
区間: 2
```

所要時間のフォーマット:
- 60分未満: `約 X 分`
- 60分以上: `約 X 時間 Y 分`

---

## バックエンド実装詳細

### ハンドラ (routing.rs)

```rust
// crates/backend/src/handlers/routing.rs

use std::sync::Arc;
use axum::{extract::State, Json};

use crate::{app::AppState, error::AppError};

/// POST /api/routing
pub async fn route(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RoutingRequest>,
) -> Result<Json<RoutingResponse>, AppError> {
    // 1. バリデーション
    if req.coordinates.len() < 2 {
        return Err(AppError::BadRequest("2点以上の座標が必要です".into()));
    }

    // 2. OSRM 用座標文字列を構築
    //    入力: [latitude, longitude] → OSRM: longitude,latitude
    let coords_str: String = req.coordinates
        .iter()
        .map(|c| format!("{},{}", c[1], c[0]))  // lon,lat
        .collect::<Vec<_>>()
        .join(";");

    // 3. OSRM API 呼び出し
    let profile = req.profile.as_osrm_str();
    let url = format!(
        "{}/route/v1/{}/{}?overview=full&geometries=geojson&steps=true&annotations=distance,duration",
        state.config.osrm_url, profile, coords_str
    );

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "GeoRouteStudio/1.0")
        .send()
        .await
        .map_err(|e| AppError::Internal(
            anyhow::anyhow!("ルーティングサーバーに接続できません: {}", e)
        ))?;

    if !response.status().is_success() {
        return Err(AppError::Internal(
            anyhow::anyhow!("OSRM returned status: {}", response.status())
        ));
    }

    // 4. OSRM レスポンスをパース
    let osrm: OsrmResponse = response.json().await
        .map_err(|e| AppError::Internal(
            anyhow::anyhow!("ルーティング結果の解析に失敗しました: {}", e)
        ))?;

    if osrm.code != "Ok" || osrm.routes.is_empty() {
        return Err(AppError::BadRequest("ルートが見つかりません".into()));
    }

    let route = &osrm.routes[0];

    // 5. レスポンス構築
    let legs = route.legs.iter().map(|leg| {
        RoutingLeg {
            distance_m: leg.distance,
            duration_s: leg.duration,
            steps: leg.steps.iter().map(|step| {
                RoutingStep {
                    name: step.name.clone(),
                    distance_m: step.distance,
                    duration_s: step.duration,
                    maneuver_type: step.maneuver.r#type.clone(),
                }
            }).collect(),
        }
    }).collect();

    Ok(Json(RoutingResponse {
        geometry: route.geometry.coordinates.clone(),
        distance_m: route.distance,
        duration_s: route.duration,
        legs,
    }))
}

/// OSRM API レスポンスの内部型
#[derive(Debug, Deserialize)]
struct OsrmResponse {
    code: String,
    routes: Vec<OsrmRoute>,
}

#[derive(Debug, Deserialize)]
struct OsrmRoute {
    distance: f64,
    duration: f64,
    geometry: OsrmGeometry,
    legs: Vec<OsrmLeg>,
}

#[derive(Debug, Deserialize)]
struct OsrmGeometry {
    coordinates: Vec<[f64; 2]>,
}

#[derive(Debug, Deserialize)]
struct OsrmLeg {
    distance: f64,
    duration: f64,
    steps: Vec<OsrmStep>,
}

#[derive(Debug, Deserialize)]
struct OsrmStep {
    name: String,
    distance: f64,
    duration: f64,
    maneuver: OsrmManeuver,
}

#[derive(Debug, Deserialize)]
struct OsrmManeuver {
    r#type: String,
}
```

### AppState への config 追加

```rust
// crates/backend/src/app.rs
pub struct AppState {
    pub db: Arc<Surreal<Any>>,
    pub config: Config,  // ← 追加（現在は db のみ）
}
```

### ルーター登録

```rust
// app.rs の create_router 内に追加
.route("/api/routing", post(handlers::routing::route))
```

---

## 既存機能との統合

### 標高プロファイル (F01)

道路ルーティング時も標高取得は利用可能:
- `roadRoute.geometry` から等間隔サンプリングした座標を `fetchElevation` に渡す
- ElevationChart はそのまま使用可能

### アニメーション走行 (F02)

- `routingMode` が `car` or `foot` の場合、AnimationPlayer は `roadRoute.geometry` を使ってアニメーション
- 直線モードでは既存の `preview.points` を使う

### ルート保存

道路ルーティング結果を保存する場合:
- `input_coordinates`（ユーザー入力点）は従来通り保存
- `road_geometry`（道路ルートの座標列）を追加フィールドとして保存（将来対応）
- 初期実装ではリアルタイム表示のみ。保存時は入力座標のみ保存する

### 3D 地形ビュー (F10)

道路ルーティング時:
- `roadRoute.geometry` をそのまま `project_route_on_terrain` に渡してオーバーレイ可能
- 直線モードの座標列より高密度なので、3D ルートがよりスムーズに描画される

---

## 制約・注意事項

### 公開デモサーバーの制限

- レート制限あり（明示的な値は非公開だが、高頻度リクエストは 429 になる）
- `car` プロファイルのみ対応（`foot`, `bicycle` は非対応）
- 商用利用禁止
- 開発・テスト用途のみ

### セルフホスト時の考慮

- 日本全土の OSM データ前処理に 8-16GB RAM が必要
- 前処理済みデータは約 2-4GB のディスク消費
- プロファイルごとに別のデータセット・別のポートが必要
- 起動時にデータをメモリにロードするため、初回起動に数十秒かかる

### パフォーマンス

- OSRM のルート計算は通常 50ms 以下（セルフホスト時）
- 公開デモはネットワーク遅延を含めて 200-500ms 程度
- フロントエンドではルーティングリクエスト中にローディング表示を行う
- 座標変更のたびにリクエストを送らず、デバウンス（300ms）を適用する

---

## プリフェッチ・キャッシュアーキテクチャ

### 課題

タブ切替（直線→車→徒歩）のたびに OSRM API を呼ぶと 1-2 秒の待ちが発生し UX が悪い。

### 設計方針

座標が2点以上になった時点で **routingMode に関係なく** car/foot 両プロファイルをバックグラウンドで並列取得し、キャッシュに保持する。タブ切替時はキャッシュから即座に表示する。

### データフロー

```
座標変更（2点以上）
  ↓ デバウンス 300ms
  ↓ routingMode に関係なく発火
prefetchRoutes(coords)
  ├─ coordsKey で既存キャッシュと比較
  ├─ キャッシュヒット → スキップ
  └─ キャッシュミス → fetchRouting(car) + fetchRouting(foot) を並列実行
       ├─ 前回の AbortController をキャンセル
       └─ 結果を routeCache[profile] に格納
            └─ 表示中プロファイルなら editor.roadRoute に即反映

タブ切替（RouteForm）
  ↓ handleRoutingModeChange(mode)
  ├─ applyCachedRoute(profile) → ヒット → 即表示（API 不要）
  └─ ミス → routingLoading = true（プリフェッチ完了待ち）
```

### キャッシュ構造（routeStore.svelte.ts）

```typescript
interface CachedRoute {
  coordsKey: string;    // 座標の一意キー（"lat,lon;lat,lon;..."）
  route: RoadRoute;     // Leaflet 座標変換済みの結果
}

// プロファイルごとに1件ずつ保持
const routeCache: Record<'car' | 'foot', CachedRoute | null>;
```

- **キャッシュキー**: 座標配列を `latitude.toFixed(6),longitude.toFixed(6)` で連結
- **無効化**: 座標が変わると `coordsKey` が変わりミスになる → 再フェッチ
- **リクエスト制御**: `AbortController` で座標変更時に進行中リクエストをキャンセル
- **クリア**: `clearEditor()` 時に `clearRouteCache()` を呼出

### $effect の分離（MapEditor.svelte）

| $effect | 監視対象 | 責務 |
|---------|----------|------|
| プリフェッチ effect | `editor.coordinates` | 座標変更時に `prefetchRoutes()` をデバウンス呼出 |
| 地図描画 effect | `editor.routingMode`, `editor.roadRoute`, `editor.divisionKm` | roadRoute の変更を地図ポリラインに反映 |
| 主 effect | `editor.coordinates`, `editor.routingMode`, `editor.divisionKm` | マーカー・直線ポリライン・WASM計算、道路モード時はキャッシュ表示 |

---

## 代替ルート表示

### OSRM の制約

OSRM は **2点間（中間 waypoint なし）の場合のみ** `alternatives` を返す。3点以上の waypoint がある場合は代替ルートが空になる。

### 対応策: 区間分割フェッチ

3点以上の場合、メインルート（全 waypoint 経由）のリクエストと並行して、**各区間（隣接2点）ごとに代替ルートを個別取得**し、結合して全体の代替ルートを構成する。

```
A → B → C（3点の場合）
  ├─ メインリクエスト: fetchRouting([A, B, C]) → 最短ルート（alternatives 空）
  ├─ 区間1: fetchRouting([A, B]) → 最短 + alternatives
  └─ 区間2: fetchRouting([B, C]) → 最短 + alternatives
       ↓ 結合
  代替ルート = 区間1の代替 + 区間2の代替（or 最短）
```

- 各区間で代替がある → その区間は代替ルートを使用
- 各区間で代替がない → その区間はメインルート（最短）を使用
- 全区間を結合して1本の代替ルートとして表示
- 区間フェッチの失敗は個別に無視（メインルート表示に影響しない）

### 代替ルートの色分け

| ルート | 色 | スタイル |
|--------|-----|----------|
| 最短（車） | `#3388ff` (青) | 実線, weight: 5 |
| 最短（徒歩） | `#27ae60` (緑) | 実線, weight: 5 |
| 代替 1 | `#e67e22` (オレンジ) | 破線, weight: 4 |
| 代替 2 | `#8e44ad` (紫) | 破線, weight: 4 |
| 代替 3 | `#16a085` (ティール) | 破線, weight: 4 |

RouteForm のサイドバー情報も対応するボーダー色で表示。

---

## 実装ステップ

```
Step 1: バックエンド
  1.1 config.rs に osrm_url フィールド追加
  1.2 AppState に config 追加（現在の db のみから拡張）
  1.3 handlers/routing.rs 新規作成
  1.4 app.rs にルート登録
  1.5 テスト（モックサーバーまたは公開APIで結合テスト）

Step 2: フロントエンド — ストア・API
  2.1 routeStore.svelte.ts に routingMode, roadRoute 等追加
  2.2 api.ts に routing() 関数追加
  2.3 coords.ts に GeoJSON→Leaflet 座標変換ヘルパー追加（既存パターン準拠）

Step 3: フロントエンド — UI
  3.1 RouteForm にモード選択トグル追加
  3.2 MapEditor で道路ルート描画対応
  3.3 距離・時間表示の切り替え
  3.4 ローディング・エラー表示

Step 4: 統合・検証
  4.1 標高プロファイルとの統合確認
  4.2 アニメーション走行との統合確認
  4.3 2D/3D 切り替えでの動作確認
  4.4 公開デモサーバーでの E2E テスト
```

---

## テスト計画

### バックエンド

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// 座標が2点未満の場合は 400
    #[tokio::test]
    async fn test_routing_too_few_coords() { ... }

    /// 無効なプロファイルは 400
    #[tokio::test]
    async fn test_routing_invalid_profile() { ... }

    /// 正常なリクエストで OSRM レスポンスが正しくパースされる
    #[tokio::test]
    async fn test_routing_success_parse() { ... }

    /// OSRM がルートを見つけられない場合（海上の座標など）
    #[tokio::test]
    async fn test_routing_no_route() { ... }
}
```

### フロントエンド

- モード切り替えで UI 要素の表示/非表示が正しく動作する
- `routingMode: 'car'` で座標追加時にルーティング API が呼ばれる
- レスポンスのジオメトリが Leaflet ポリラインとして正しく描画される
- 座標順序が正しく変換されている（lat/lon の入れ替えミスがないこと）
