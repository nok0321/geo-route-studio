# F07: GPX/KML 入出力

## 概要

GPX（GPS Exchange Format）および KML（Keyhole Markup Language）形式のファイルを入出力する機能を実装する。これにより、Garmin・Strava・Google Earth などの外部ツールとのルートデータ交換が可能となる。加えて GeoJSON 形式のエクスポートも提供し、既存のデータモデルを最大限に活用する。

| 項目 | 内容 |
|------|------|
| 機能ID | F07 |
| 優先度 | 高 |
| 依存機能 | F01（標高データ）, F04（CSV インポート基盤） |
| 関連クレート | `backend`（quick-xml パーサ）, `frontend`（FileUpload 拡張） |

---

## アーキテクチャ

```
frontend (FileUpload.svelte 拡張)
    │  multipart/form-data (.gpx / .kml ファイル)
    ▼
POST /api/import/gpx
POST /api/import/kml
    │
    ▼
crates/backend/src/handlers/import.rs
    │  quick-xml でパース
    │  座標正規化（latitude/longitude）
    │  バリデーション（件数・範囲）
    ▼
crates/backend/src/models/route.rs
    │  RouteRecord / WaypointRecord 生成
    ▼
SurrealDB（kv-surrealkv）

frontend (RouteHistory.svelte 拡張)
    │  クエリパラメータ ?format=gpx|kml|geojson
    ▼
GET /api/routes/{id}/export?format=gpx
GET /api/routes/{id}/export?format=kml
GET /api/routes/{id}/export?format=geojson
    │
    ▼
crates/backend/src/handlers/export.rs
    │  DB からルート + ウェイポイント取得
    │  XML / JSON 生成
    ▼
HTTP レスポンス（Content-Disposition: attachment）
```

---

## データモデル

### GPX 入力トラックポイント（内部表現）

```rust
/// GPX トラックポイントの中間表現
#[derive(Debug)]
pub struct GpxPoint {
    pub latitude: f64,
    pub longitude: f64,
    pub elevation_m: Option<f64>,  // <ele> 要素（メートル）。フィールド名は F01 と統一。
    pub timestamp: Option<String>, // <time> 要素（RFC3339）
}
```

### KML 入力座標（内部表現）

```rust
/// KML LineString の座標1点の中間表現
#[derive(Debug)]
pub struct KmlPoint {
    pub longitude: f64,          // KML は lon,lat,alt 順
    pub latitude: f64,
    pub altitude: Option<f64>,   // オプション（存在しない場合は 0.0 として読み捨て）
}
```

### インポートリクエスト/レスポンス

```rust
// レスポンス（CSV インポートと共通化）
#[derive(Debug, Serialize)]
pub struct ImportResponse {
    pub route_id: String,
    pub name: String,
    pub point_count: usize,
    pub warnings: Vec<String>,  // 省略・変換時の注記
}
```

### SurrealDB スキーマへの影響

既存の `waypoints` テーブルに `elevation_m` と `captured_at` フィールドを追加する（オプション）。

> **注意**: F01 でも `elevation_m` を追加する。F01 と F07 を別々に実装する場合は
> 同じ `DEFINE FIELD` を2回実行しないよう、先に実装した Feature でのみ定義すること。

```sql
-- マイグレーション相当（SurrealDB スキーマ定義）
-- フィールド名は F01 と統一: elevation_m（単位を名前に含めて明示）
DEFINE FIELD elevation_m  ON waypoints TYPE option<float>;
DEFINE FIELD captured_at  ON waypoints TYPE option<datetime>;
```

---

## API 設計

### POST /api/import/gpx

| 項目 | 値 |
|------|----|
| メソッド | POST |
| パス | `/api/import/gpx` |
| Content-Type | `multipart/form-data` |
| フィールド | `file`: GPX ファイル（必須）, `name`: ルート名（省略時はファイル名） |

**成功レスポンス（201 Created）**

```json
{
  "route_id": "routes:abc123",
  "name": "Tokyo Loop",
  "point_count": 352,
  "warnings": []
}
```

**エラーレスポンス**

| ステータス | 原因 |
|-----------|------|
| 400 | XML 解析失敗・座標範囲外・ポイント数 0 |
| 413 | ファイルサイズ上限超過（**最大 10MB**。CSV インポートと同一） |
| 415 | `.kmz`（圧縮 KML）を含む非対応ファイル形式（`.kmz` は非対応・解凍して `.kml` として再インポートすること） |
| 422 | バリデーションエラー（点数上限 10000 超過） |

---

### POST /api/import/kml

| 項目 | 値 |
|------|----|
| メソッド | POST |
| パス | `/api/import/kml` |
| Content-Type | `multipart/form-data` |
| フィールド | `file`: KML ファイル（必須）, `name`: ルート名（省略時は `<name>` 要素） |

成功レスポンスは GPX と同形式。

---

### GET /api/routes/{id}/export

| 項目 | 値 |
|------|----|
| メソッド | GET |
| パス | `/api/routes/{id}/export` |
| クエリパラメータ | `format`: `gpx` \| `kml` \| `geojson`（必須） |

**成功レスポンス**

| format | Content-Type | ファイル名例 |
|--------|-------------|------------|
| `gpx` | `application/gpx+xml` | `route_abc123.gpx` |
| `kml` | `application/vnd.google-earth.kml+xml` | `route_abc123.kml` |
| `geojson` | `application/geo+json` | `route_abc123.geojson` |

全形式で `Content-Disposition: attachment; filename="route_{id}.{ext}"` ヘッダを付与する。

**エラーレスポンス**

| ステータス | 原因 |
|-----------|------|
| 400 | `format` パラメータ不正 |
| 404 | 指定 ID のルートが存在しない |

---

## フロントエンド設計

### FileUpload.svelte の拡張

既存の CSV インポート処理を汎用化し、ファイル形式に応じてエンドポイントを切り替える。

```typescript
// lib/api.ts への追加
export async function importGpx(file: File, name?: string): Promise<ImportResponse> {
  const fd = new FormData();
  fd.append('file', file);
  if (name) fd.append('name', name);
  const res = await fetch('/api/import/gpx', { method: 'POST', body: fd });
  if (!res.ok) throw new ApiError(await res.json());
  return res.json();
}

export async function importKml(file: File, name?: string): Promise<ImportResponse> {
  const fd = new FormData();
  fd.append('file', file);
  if (name) fd.append('name', name);
  const res = await fetch('/api/import/kml', { method: 'POST', body: fd });
  if (!res.ok) throw new ApiError(await res.json());
  return res.json();
}
```

`FileUpload.svelte` の `accept` 属性を拡張する。

```svelte
<!-- 変更前 -->
<input type="file" accept=".csv" ... />

<!-- 変更後 -->
<input type="file" accept=".csv,.gpx,.kml" ... />
```

ファイル拡張子による振り分けロジックを追加する。

```typescript
function detectFormat(file: File): 'csv' | 'gpx' | 'kml' | null {
  const ext = file.name.split('.').pop()?.toLowerCase();
  if (ext === 'csv') return 'csv';
  if (ext === 'gpx') return 'gpx';
  if (ext === 'kml') return 'kml';
  return null;
}
```

### RouteHistory.svelte のエクスポートボタン

各ルートカードに「エクスポート」ドロップダウンを追加する。

```svelte
<script lang="ts">
  import { exportRoute } from '$lib/api';

  async function handleExport(routeId: string, format: 'gpx' | 'kml' | 'geojson') {
    const blob = await exportRoute(routeId, format);
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `route_${routeId}.${format}`;
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<!-- エクスポートボタン群 -->
<div class="export-group">
  <button onclick={() => handleExport(route.id, 'gpx')}>GPX</button>
  <button onclick={() => handleExport(route.id, 'kml')}>KML</button>
  <button onclick={() => handleExport(route.id, 'geojson')}>GeoJSON</button>
</div>
```

---

## 実装ステップ

### Step 1: バックエンド依存関係の追加

`crates/backend/Cargo.toml` に以下を追加する。

```toml
[dependencies]
quick-xml = { version = "0.37", features = ["serialize"] }
```

### Step 2: GPX パーサの実装

`crates/backend/src/parsers/gpx.rs` を新規作成する。

- `quick-xml` の `Reader` を使ったイベント駆動パース
- `<trkpt lat="" lon="">` 属性から latitude/longitude を抽出
- `<ele>` 子要素から elevation を抽出
- `<time>` 子要素から timestamp を抽出
- ネストされた `<trk>/<trkseg>/<trkpt>` 構造に対応
- UTF-8 以外のエンコーディングは 400 エラーとして処理

```rust
pub fn parse_gpx(xml: &str) -> Result<Vec<GpxPoint>, AppError> {
    // quick-xml イベントループ実装
}
```

### Step 3: KML パーサの実装

`crates/backend/src/parsers/kml.rs` を新規作成する。

- `<Placemark><LineString><coordinates>` のテキストノードをパース
- スペース・改行区切りで座標タプルを分割
- 各タプルをカンマ区切りで `lon,lat,alt` として解析
- `alt` は省略可能（省略時は `None`）

```rust
pub fn parse_kml(xml: &str) -> Result<Vec<KmlPoint>, AppError> {
    // quick-xml イベントループ実装
}
```

### Step 4: バリデーション共通化

`crates/backend/src/parsers/validate.rs` を作成する。

```rust
const MAX_POINTS: usize = 10_000;

pub fn validate_lat(lat: f64) -> bool { (-90.0..=90.0).contains(&lat) }
pub fn validate_lon(lon: f64) -> bool { (-180.0..=180.0).contains(&lon) }
pub fn validate_point_count(n: usize) -> Result<(), AppError> { ... }
```

### Step 5: インポートハンドラの実装

`crates/backend/src/handlers/import.rs` に GPX/KML ハンドラを追加する。CSV インポートのパターンを踏襲する。

```rust
pub async fn import_gpx(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, AppError> {
    // multipart からファイルバイト列と name フィールドを取得
    // parse_gpx() でパース
    // validate_point_count() でバリデーション
    // DB にルート + ウェイポイントを INSERT
    // ImportResponse を返す
}
```

### Step 6: エクスポートハンドラの実装

`crates/backend/src/handlers/export.rs` を新規作成する。

```rust
pub async fn export_route(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(params): Query<ExportParams>,
) -> Result<impl IntoResponse, AppError> {
    let route = fetch_route_with_waypoints(&state.db, &id).await?;
    match params.format.as_str() {
        "gpx"     => render_gpx(route),
        "kml"     => render_kml(route),
        "geojson" => render_geojson(route),
        _         => Err(AppError::BadRequest("format must be gpx, kml, or geojson".into())),
    }
}
```

### Step 7: ルーターへの登録

`crates/backend/src/router.rs` に新ルートを追加する。

```rust
.route("/api/import/gpx",              post(import::import_gpx))
.route("/api/import/kml",              post(import::import_kml))
.route("/api/routes/{id}/export",      get(export::export_route))
```

### Step 8: フロントエンドの実装

- `lib/api.ts`: `importGpx`, `importKml`, `exportRoute` 関数を追加
- `FileUpload.svelte`: `accept` 拡張・形式振り分けロジック追加
- `RouteHistory.svelte`: エクスポートボタン群を追加

---

## テスト計画

### ユニットテスト（cargo test）

| テストケース | 検証内容 |
|------------|---------|
| `test_parse_gpx_basic` | 標準的な GPX ファイルのパース |
| `test_parse_gpx_no_elevation` | `<ele>` なし GPX の正常処理 |
| `test_parse_gpx_invalid_xml` | 不正 XML での AppError 返却 |
| `test_parse_gpx_out_of_range` | 座標範囲外での 400 エラー |
| `test_parse_gpx_over_limit` | 10000 点超過での 422 エラー |
| `test_parse_kml_basic` | 標準的な KML ファイルのパース |
| `test_parse_kml_no_altitude` | 高度省略 KML の正常処理 |
| `test_render_gpx_roundtrip` | DB データ → GPX 生成の妥当性 |
| `test_render_kml_roundtrip` | DB データ → KML 生成の妥当性 |
| `test_render_geojson_coord_order` | GeoJSON の `[longitude, latitude]` 順確認 |

### 統合テスト（axum::test）

| テストケース | 検証内容 |
|------------|---------|
| `test_import_gpx_endpoint` | multipart POST → 201 + ImportResponse |
| `test_import_kml_endpoint` | multipart POST → 201 + ImportResponse |
| `test_export_gpx_endpoint` | GET → 200 + Content-Disposition ヘッダ |
| `test_export_format_invalid` | `format=xyz` → 400 |
| `test_export_route_not_found` | 存在しない ID → 404 |

### フロントエンドテスト（手動確認）

- `.gpx` / `.kml` ファイルのドラッグ＆ドロップが動作すること
- インポート後にルートが地図上に表示されること
- エクスポートボタン押下でファイルダウンロードが開始されること
- ダウンロードした GPX を再インポートして往復一致すること（ラウンドトリップ）

---

## 技術的リスク

| リスク | 影響 | 対策 |
|--------|------|------|
| GPX/KML の方言対応（Garmin 独自拡張など） | 一部ファイルのパース失敗 | 標準仕様外タグは無視して継続。警告を `ImportResponse.warnings` に記録 |
| quick-xml の XML インジェクション | セキュリティ問題 | エクスポート時は `quick-xml::escape::escape_str()` でエスケープ |
| 大規模ファイルのメモリ消費 | OOM / タイムアウト | 10MB / 10000 点の上限をミドルウェアで事前チェック（ファイル全読み前にサイズ検証） |
| KML の多様な構造（Folder/Document ネスト等） | 座標抽出漏れ | `<coordinates>` タグを深さに関係なく検索する方針とし、複数 LineString は連結して1ルートとする |
| SurrealDB スキーマ変更（elevation/captured_at 追加） | 既存データとの互換性 | `option<float>` で `None` 許容のため後方互換あり。マイグレーション不要 |
| coordinate 変換バグ（KML は lon,lat 順） | ルートが反転表示 | `parsers/kml.rs` 内で明示的に `latitude = tokens[1]`, `longitude = tokens[0]` と記述し、コードコメントで GeoJSON 準拠を明記 |
