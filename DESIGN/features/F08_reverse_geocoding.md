# F08: 逆ジオコーディング

## 概要

地図上の座標（緯度・経度）から人間が読めるプレイス名（地名・都市名・国名）を取得する逆ジオコーディング機能を実装する。OSM ベースの無料 API である Nominatim を利用し、バックエンドをプロキシとして挟むことでレート制限の遵守・応答キャッシュを一元管理する。

| 項目 | 内容 |
|------|------|
| 機能ID | F08 |
| 優先度 | 中 |
| 依存機能 | なし（F03 マップクリック座標追加との連携が主） |
| 外部依存 | Nominatim API（`nominatim.openstreetmap.org`） |

---

## アーキテクチャ

```
[フロントエンド]
  CoordinateList / MapEditor
    │  クリックイベント・座標追加
    ▼
  GET /api/geocode/reverse?lat=xx&lon=yy
    │
    ▼
[バックエンド: handlers/geocode.rs]
    │  1. SurrealDB キャッシュテーブル参照
    │     ヒット → キャッシュ応答（< 1ms）
    │     ミス  → レート制限トークンバケット待機
    ▼
[Nominatim API: nominatim.openstreetmap.org]
    │  HTTP GET /reverse?lat=xx&lon=yy&format=jsonv2
    │  User-Agent: GeoRouteStudio/1.0
    ▼
[バックエンド]
    │  応答パース → SurrealDB にキャッシュ保存（TTL 30日）
    │  フロントエンドへ返却
    ▼
[フロントエンド]
  routeStore.svelte.ts の座標エントリに place_name を追加
  CoordinateList で表示
  マーカーツールチップに表示
```

### バッチ逆ジオコーディングフロー（インポート後）

```
[フロントエンド]
  インポート完了 → POST /api/geocode/batch
    │  { coordinates: [{lat, lon}, ...] }
    ▼
[バックエンド]
  バックグラウンドタスク（tokio::spawn）
    │  各座標を 1 req/sec でキュー処理
    │  キャッシュヒットはレート制限をスキップ
    ▼
  SSE または WebSocket でプログレスを push
    ▼
[フロントエンド]
  プログレスバー更新 → 完了後に地名をリスト表示
```

---

## データモデル

### SurrealDB キャッシュテーブル

```sql
DEFINE TABLE geocode_cache SCHEMAFULL;

DEFINE FIELD coord_hash   ON geocode_cache TYPE string;   -- "lat_4dp:lon_4dp" 形式
DEFINE FIELD latitude     ON geocode_cache TYPE float;
DEFINE FIELD longitude    ON geocode_cache TYPE float;
DEFINE FIELD display_name ON geocode_cache TYPE string;
DEFINE FIELD city         ON geocode_cache TYPE option<string>;
DEFINE FIELD country      ON geocode_cache TYPE option<string>;
DEFINE FIELD country_code ON geocode_cache TYPE option<string>;
DEFINE FIELD cached_at    ON geocode_cache TYPE datetime;
DEFINE FIELD expires_at   ON geocode_cache TYPE datetime;

DEFINE INDEX idx_coord_hash ON geocode_cache COLUMNS coord_hash UNIQUE;
```

キャッシュキーは小数点4桁丸め（約 11m 精度）で正規化する。

```
coord_hash = format!("{:.4}:{:.4}", latitude, longitude)
```

### Rust 型定義

```rust
/// 逆ジオコーディング応答（フロントエンドへの返却型）
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GeocodedPlace {
    pub display_name: String,
    pub city: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
}

/// キャッシュエントリ（SurrealDB 保存用）
#[derive(Debug, Serialize, Deserialize)]
pub struct GeocodeCacheEntry {
    pub coord_hash: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(flatten)]
    pub place: GeocodedPlace,
    pub cached_at: String,    // ISO8601
    pub expires_at: String,   // ISO8601
}
```

### フロントエンド座標エントリの拡張

```typescript
// routeStore.svelte.ts
export interface CoordinateEntry {
  index: number;
  latitude: number;
  longitude: number;
  place_name?: string;        // F08 で追加
  geocoding_status?: 'pending' | 'loading' | 'done' | 'error'; // F08 で追加
}
```

---

## API 設計

### GET /api/geocode/reverse

| 項目 | 値 |
|------|----|
| メソッド | GET |
| パス | `/api/geocode/reverse` |
| クエリパラメータ | `lat`: 緯度（必須, -90.0〜90.0）, `lon`: 経度（必須, -180.0〜180.0） |

**成功レスポンス（200 OK）**

```json
{
  "display_name": "渋谷スクランブル交差点, 渋谷区, 東京都, 日本",
  "city": "渋谷区",
  "country": "日本",
  "country_code": "jp"
}
```

**エラーレスポンス**

| ステータス | 原因 |
|-----------|------|
| 400 | lat/lon パラメータ欠損または範囲外 |
| 429 | レート制限超過（リトライ後も取得不可） |
| 502 | Nominatim への接続失敗 |
| 504 | Nominatim タイムアウト |

---

### POST /api/geocode/batch

| 項目 | 値 |
|------|----|
| メソッド | POST |
| パス | `/api/geocode/batch` |
| Content-Type | `application/json` |
| リクエストボディ | `{ "coordinates": [{"lat": number, "lon": number}, ...] }` |
| 最大座標数 | 500 点 |

**成功レスポンス（202 Accepted）**

```json
{
  "job_id": "geocode_job_abc123",
  "total": 120,
  "estimated_seconds": 60
}
```

バッチ処理の進捗はフロントエンドが `/api/geocode/batch/{job_id}/status` をポーリングして取得する（SSE は将来対応）。

**GET /api/geocode/batch/{job_id}/status**

```json
{
  "job_id": "geocode_job_abc123",
  "status": "running",
  "completed": 45,
  "total": 120,
  "results": [
    { "lat": 35.6595, "lon": 139.7004, "place_name": "渋谷区, 東京都, 日本" },
    ...
  ]
}
```

`status` は `"pending"` | `"running"` | `"completed"` | `"failed"` のいずれか。

---

## フロントエンド設計

### CoordinateList.svelte の拡張

座標リストに地名カラムを追加する。

```svelte
<script lang="ts">
  import { fetchReverseGeocode } from '$lib/api';
  import { coordinateEntries } from '$lib/routeStore.svelte';

  // 座標追加時に自動フェッチ（デバウンス 500ms）
  let debounceTimer: ReturnType<typeof setTimeout>;

  function onCoordinateAdded(lat: number, lon: number, index: number) {
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(async () => {
      coordinateEntries[index].geocoding_status = 'loading';
      try {
        const place = await fetchReverseGeocode(lat, lon);
        coordinateEntries[index].place_name = place.display_name;
        coordinateEntries[index].geocoding_status = 'done';
      } catch {
        coordinateEntries[index].geocoding_status = 'error';
      }
    }, 500);
  }
</script>

<table>
  <thead>
    <tr>
      <th>#</th>
      <th>緯度</th>
      <th>経度</th>
      <th>地名</th>
    </tr>
  </thead>
  <tbody>
    {#each coordinateEntries as entry}
      <tr>
        <td>{entry.index + 1}</td>
        <td>{entry.latitude.toFixed(6)}</td>
        <td>{entry.longitude.toFixed(6)}</td>
        <td>
          {#if entry.geocoding_status === 'loading'}
            <span class="loading-dots">取得中…</span>
          {:else if entry.geocoding_status === 'error'}
            <span class="error-text">取得失敗</span>
          {:else}
            {entry.place_name ?? '—'}
          {/if}
        </td>
      </tr>
    {/each}
  </tbody>
</table>
```

### MapEditor.svelte のツールチップ拡張

マーカー生成時に地名をツールチップとして設定する。

```typescript
// マーカー生成ロジック
marker.bindTooltip(
  entry.place_name
    ? `${entry.place_name}\n${entry.latitude.toFixed(5)}, ${entry.longitude.toFixed(5)}`
    : `${entry.latitude.toFixed(5)}, ${entry.longitude.toFixed(5)}`,
  { permanent: false, direction: 'top' }
);
```

### バッチ処理プログレスバー

インポート完了後にバッチジオコーディングを開始し、進捗を表示する。

```svelte
<!-- BatchGeocodeProgress.svelte -->
<script lang="ts">
  let { jobId, total }: { jobId: string; total: number } = $props();
  let completed = $state(0);
  let status = $state<'running' | 'completed' | 'failed'>('running');

  async function pollStatus() {
    const res = await fetch(`/api/geocode/batch/${jobId}/status`);
    const data = await res.json();
    completed = data.completed;
    status = data.status;
    if (status === 'running') setTimeout(pollStatus, 2000); // 2秒ごとにポーリング
  }

  $effect(() => { pollStatus(); });
</script>

{#if status === 'running'}
  <div class="progress-bar">
    <div class="progress" style="width: {(completed / total) * 100}%"></div>
    <span>地名取得中 {completed}/{total}</span>
  </div>
{/if}
```

### api.ts への追加

```typescript
export async function fetchReverseGeocode(lat: number, lon: number): Promise<GeocodedPlace> {
  const res = await fetch(`/api/geocode/reverse?lat=${lat}&lon=${lon}`);
  if (!res.ok) throw new ApiError(await res.json());
  return res.json();
}

export async function startBatchGeocode(
  coordinates: { lat: number; lon: number }[]
): Promise<{ job_id: string; total: number; estimated_seconds: number }> {
  const res = await fetch('/api/geocode/batch', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ coordinates }),
  });
  if (!res.ok) throw new ApiError(await res.json());
  return res.json();
}
```

---

## 実装ステップ

### Step 1: バックエンド依存関係の追加

`crates/backend/Cargo.toml` に以下を追加する。

```toml
[dependencies]
reqwest = { version = "0.12", features = ["json"] }
tokio = { version = "1", features = ["sync", "time"] }
```

reqwest はバックエンドクレートのみで使用し、`geo_core` には持ち込まない。

### Step 2: レート制限（トークンバケット）の実装

`crates/backend/src/services/rate_limiter.rs` を新規作成する。

```rust
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration, Instant};

/// Nominatim 利用規約準拠のトークンバケット実装。
///
/// 仕様:
/// - レート: 1 req/sec（バースト許容なし: 連続リクエストでも必ず 1 秒待機）
/// - 429 Too Many Requests 応答時: 指数バックオフで再試行
///   - 初回: 30 秒待機
///   - 2回目: 60 秒待機
///   - 3回目以降: AppError::TooManyRequests を返す
/// - User-Agent ヘッダは必須（`GeoRouteStudio/1.0`）
pub struct TokenBucket {
    last_request: Arc<Mutex<Instant>>,
    interval: Duration,
}

impl TokenBucket {
    pub fn new_one_per_second() -> Self {
        Self {
            last_request: Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1))),
            interval: Duration::from_secs(1),
        }
    }

    /// トークンを消費。バースト許容なし：前回リクエストから必ず interval 経過を待機する。
    pub async fn acquire(&self) {
        let mut last = self.last_request.lock().await;
        let elapsed = last.elapsed();
        if elapsed < self.interval {
            sleep(self.interval - elapsed).await;
        }
        *last = Instant::now();
    }
}
```

`AppState` にシングルトンとして保持する。

```rust
pub struct AppState {
    pub db: Surreal<Db>,
    pub nominatim_limiter: Arc<TokenBucket>, // 追加
}
```

### Step 3: Nominatim クライアントの実装

`crates/backend/src/services/nominatim.rs` を新規作成する。

```rust
const NOMINATIM_BASE: &str = "https://nominatim.openstreetmap.org";
const USER_AGENT: &str = "GeoRouteStudio/1.0 (https://github.com/your-repo)";
/// Nominatim へのリクエストタイムアウト（秒）
const TIMEOUT_SECS: u64 = 10;
/// 429 応答時の初回バックオフ時間（秒）
const BACKOFF_INITIAL_SECS: u64 = 30;
/// 429 応答時の最大リトライ回数
const MAX_RETRY_ON_429: u32 = 2;

pub async fn reverse_geocode(
    client: &reqwest::Client,
    lat: f64,
    lon: f64,
) -> Result<GeocodedPlace, AppError> {
    let url = format!("{NOMINATIM_BASE}/reverse?lat={lat}&lon={lon}&format=jsonv2");
    let resp = client
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .timeout(std::time::Duration::from_secs(TIMEOUT_SECS))
        .send()
        .await
        .map_err(|e| AppError::BadGateway(e.to_string()))?;

    let body: NominatimResponse = resp.json().await
        .map_err(|e| AppError::BadGateway(e.to_string()))?;

    Ok(GeocodedPlace {
        display_name: body.display_name,
        city: body.address.as_ref().and_then(|a| a.city.clone()),
        country: body.address.as_ref().and_then(|a| a.country.clone()),
        country_code: body.address.as_ref().and_then(|a| a.country_code.clone()),
    })
}
```

### Step 4: キャッシュロジックの実装

`crates/backend/src/services/geocode_cache.rs` を新規作成する。

```rust
/// 座標ハッシュの生成（小数点4桁で正規化）
pub fn coord_hash(lat: f64, lon: f64) -> String {
    format!("{:.4}:{:.4}", lat, lon)
}

/// キャッシュ参照。TTL 切れはミスとして扱う。
pub async fn get_cached(db: &Surreal<Db>, lat: f64, lon: f64)
    -> Result<Option<GeocodedPlace>, AppError> { ... }

/// キャッシュ書き込み（TTL 30日）
pub async fn set_cached(db: &Surreal<Db>, lat: f64, lon: f64, place: &GeocodedPlace)
    -> Result<(), AppError> { ... }
```

### Step 5: ハンドラの実装

`crates/backend/src/handlers/geocode.rs` を新規作成する。

```rust
pub async fn reverse_geocode_handler(
    State(state): State<AppState>,
    Query(params): Query<ReverseGeocodeParams>,
) -> Result<impl IntoResponse, AppError> {
    // 1. パラメータバリデーション
    // 2. キャッシュ参照
    // 3. ミス時: レート制限待機 → Nominatim 呼び出し → キャッシュ保存
    // 4. GeocodedPlace を JSON で返す
}

pub async fn batch_geocode_handler(
    State(state): State<AppState>,
    Json(body): Json<BatchGeocodeRequest>,
) -> Result<impl IntoResponse, AppError> {
    // 1. 件数バリデーション（最大500）
    // 2. job_id 生成
    // 3. tokio::spawn でバックグラウンドタスク起動
    // 4. 202 Accepted + job_id 返却
}
```

### Step 6: ルーターへの登録

```rust
.route("/api/geocode/reverse",                  get(geocode::reverse_geocode_handler))
.route("/api/geocode/batch",                     post(geocode::batch_geocode_handler))
.route("/api/geocode/batch/{job_id}/status",     get(geocode::batch_status_handler))
```

### Step 7: フロントエンドの実装

- `lib/api.ts`: `fetchReverseGeocode`, `startBatchGeocode`, `fetchBatchStatus` を追加
- `lib/routeStore.svelte.ts`: `CoordinateEntry` に `place_name`, `geocoding_status` を追加
- `CoordinateList.svelte`: 地名カラム追加・ローディング状態表示
- `MapEditor.svelte`: マーカーツールチップに地名を追加
- `components/BatchGeocodeProgress.svelte`: バッチ進捗コンポーネント新規作成

---

## テスト計画

### ユニットテスト（cargo test）

| テストケース | 検証内容 |
|------------|---------|
| `test_coord_hash_precision` | 小数点4桁の正規化が正しく行われること |
| `test_token_bucket_rate` | 1秒に2回呼び出した際に適切に待機すること |
| `test_nominatim_response_parse` | Nominatim の JSON 応答パースが正しいこと |
| `test_cache_hit_no_nominatim_call` | キャッシュヒット時に Nominatim を呼ばないこと |
| `test_cache_ttl_expiry` | TTL 切れエントリをミスとして扱うこと |

### 統合テスト（モック使用）

| テストケース | 検証内容 |
|------------|---------|
| `test_reverse_geocode_endpoint_cached` | キャッシュヒット時の 200 応答 |
| `test_reverse_geocode_endpoint_miss` | Nominatim 呼び出し後のキャッシュ保存 |
| `test_reverse_geocode_invalid_lat` | `lat=91.0` で 400 返却 |
| `test_batch_geocode_accepted` | バッチ投入で 202 + job_id 返却 |
| `test_batch_status_polling` | ステータスポーリングで `completed` への遷移 |

### フロントエンドテスト（手動確認）

- マップクリック後 500ms デバウンスを経て地名が表示されること
- 連続クリック時に過剰なリクエストが発生しないこと
- 10点インポート後にバッチジオコーディングが進捗バー付きで完了すること
- ネットワーク遮断時に `geocoding_status === 'error'` となりクラッシュしないこと

---

## 技術的リスク

| リスク | 影響 | 対策 |
|--------|------|------|
| Nominatim の利用ポリシー違反（User-Agent 未設定）| サービスブロック | `reqwest` のデフォルト User-Agent を上書きし、アプリ識別子を必ず付与する |
| 1 req/sec 超過による IP ブロック | 全逆ジオコーディング機能停止 | バックエンドにシングルトンのレート制限器を置き、フロントエンドからの直接 Nominatim アクセスを禁止する |
| バッチ処理の長時間化（100点 = 100秒）| UX 劣化 | 逐次結果を 2 秒ポーリングで表示。中断ボタンも提供 |
| SurrealDB キャッシュ肥大化 | ディスク消費 | TTL 切れエントリを定期的にクリーンアップするバックグラウンドタスク（1日1回）を実装 |
| reqwest の HTTPS 証明書検証エラー（Windows 環境） | Nominatim 接続失敗 | `reqwest::ClientBuilder::use_native_tls()` を使用し OS のルート証明書を利用 |
| 海上・無人地帯の座標で `display_name` が空 | 表示上の問題 | `display_name` が空文字の場合は `"海上 / 未設定地域"` をフォールバック表示 |
