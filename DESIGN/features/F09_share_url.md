# F09: ルート共有 URL

## 概要

作成したルートを URL 1本で他者と共有できる機能を実装する。サーバーを経由しない軽量共有（URL ハッシュへの座標エンコード）と、サーバーサイドで発行するショートリンク共有の2モードを提供する。加えて QR コードを生成し、モバイルデバイスへの転送を容易にする。

| 項目 | 内容 |
|------|------|
| 機能ID | F09 |
| 優先度 | 中 |
| 依存機能 | F03（ルート保存）, F05（ルート履歴） |
| 関連クレート | `backend`（共有トークン管理）, `frontend`（ShareModal.svelte） |

---

## アーキテクチャ

### モード1: 軽量共有（URL ハッシュ）

```
[フロントエンド]
  RouteForm / RouteHistory → 「共有」ボタン
    │
    ▼
  座標配列 + division_km + name を JSON にシリアライズ
    │
    ▼
  pako（または Web の CompressionStream）で deflate 圧縮
    │
    ▼
  Base64URL エンコード
    │
    ▼
  URL ハッシュに書き込み
  例: https://host/#v=1&d=eJyrVkosLU4tyi...
    │
    ▼
  navigator.clipboard.writeText() でコピー
  ShareModal.svelte に URL + QR コード表示

[受信側フロントエンド]
  onMount で location.hash を解析
    │ #v=1&d=... を検出
    ▼
  Base64URL デコード → inflate → JSON パース → ルート復元
```

### モード2: フルサーバー共有（ショートリンク）

```
[フロントエンド]
  「共有リンク生成」ボタン（保存済みルートのみ）
    │
    ▼
  POST /api/share
    { route_id: "routes:abc123", expires_days: 30 }
    │
    ▼
[バックエンド: handlers/share.rs]
    │  8文字 Base62 トークン生成
    │  SurrealDB share テーブルに保存
    ▼
  { token: "aB3kR7xZ", share_url: "https://host/#/share/aB3kR7xZ" }
    │
    ▼
[フロントエンド]
  ShareModal.svelte に URL + QR コード表示

[受信側フロントエンド]
  onMount で #/share/aB3kR7xZ を検出
    │
    ▼
  GET /api/share/aB3kR7xZ → ルートデータ取得 → 地図に表示
```

---

## データモデル

### SurrealDB 共有トークンテーブル

```sql
DEFINE TABLE share SCHEMAFULL;

DEFINE FIELD token      ON share TYPE string;     -- 8文字 Base62
DEFINE FIELD route_id   ON share TYPE record<route>;  -- テーブル名は "route"（"routes" ではない）
DEFINE FIELD created_at ON share TYPE datetime;
DEFINE FIELD expires_at ON share TYPE datetime;
DEFINE FIELD accessed   ON share TYPE int DEFAULT 0;  -- アクセス回数

DEFINE INDEX idx_token ON share COLUMNS token UNIQUE;
```

### Rust 型定義

```rust
/// 共有トークン作成リクエスト
#[derive(Debug, Deserialize)]
pub struct CreateShareRequest {
    pub route_id: String,
    pub expires_days: Option<u32>,   // デフォルト30日
}

/// 共有トークン作成レスポンス
#[derive(Debug, Serialize)]
pub struct CreateShareResponse {
    pub token: String,
    pub share_url: String,
    pub expires_at: String,          // ISO8601
}

/// 共有ルートデータ（GET /api/share/{token} のレスポンス）
#[derive(Debug, Serialize)]
pub struct SharedRouteResponse {
    pub name: String,
    pub coordinates: Vec<LatLon>,
    pub division_km: Option<f64>,
    pub expires_at: String,
}

/// Base62 文字セット（0-9, a-z, A-Z）
const BASE62_CHARS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
```

### フロントエンド URL ハッシュフォーマット

バージョン管理のため `v=1` を先頭に付与する。

```
#v=1&d=<Base64URL(deflate(JSON))>
```

JSON ペイロードの構造:

```typescript
interface SharePayload {
  v: 1;                          // フォーマットバージョン
  n: string;                     // ルート名
  c: [number, number][];         // [latitude, longitude] の配列
  div?: number;                  // division_km
}
```

座標配列は小数点5桁に丸めてサイズを削減する。

---

## API 設計

### POST /api/share

| 項目 | 値 |
|------|----|
| メソッド | POST |
| パス | `/api/share` |
| Content-Type | `application/json` |

**リクエストボディ**

```json
{
  "route_id": "routes:abc123",
  "expires_days": 30
}
```

**成功レスポンス（201 Created）**

```json
{
  "token": "aB3kR7xZ",
  "share_url": "https://host/#/share/aB3kR7xZ",
  "expires_at": "2026-04-27T00:00:00Z"
}
```

**エラーレスポンス**

| ステータス | 原因 |
|-----------|------|
| 400 | `route_id` 欠損または形式不正 |
| 404 | 指定ルートが存在しない |
| 422 | `expires_days` が 0 以下または 365 超過 |

---

### GET /api/share/{token}

| 項目 | 値 |
|------|----|
| メソッド | GET |
| パス | `/api/share/{token}` |
| パスパラメータ | `token`: 8文字 Base62 |

**成功レスポンス（200 OK）**

```json
{
  "name": "Tokyo Loop",
  "coordinates": [
    { "latitude": 35.6812, "longitude": 139.7671 },
    { "latitude": 35.6895, "longitude": 139.6917 }
  ],
  "division_km": 5.0,
  "expires_at": "2026-04-27T00:00:00Z"
}
```

アクセス時に `accessed` カウンタをインクリメントする。

**エラーレスポンス**

| ステータス | 原因 |
|-----------|------|
| 404 | トークンが存在しないまたは期限切れ |

---

## フロントエンド設計

### ShareModal.svelte（新規作成）

```svelte
<script lang="ts">
  import { createShare } from '$lib/api';
  import { generateQrSvg } from '$lib/qr';

  let {
    mode,          // 'hash' | 'server'
    routeId,       // server モード時のみ使用
    coordinates,   // hash モード時のみ使用
    divisionKm,
    routeName,
    onClose,
  }: ShareModalProps = $props();

  let shareUrl = $state('');
  let qrSvg = $state('');
  let copied = $state(false);

  async function generateUrl() {
    if (mode === 'hash') {
      shareUrl = buildHashUrl(coordinates, divisionKm, routeName);
    } else {
      const res = await createShare(routeId);
      shareUrl = res.share_url;
    }
    qrSvg = generateQrSvg(shareUrl);
  }

  async function copyToClipboard() {
    await navigator.clipboard.writeText(shareUrl);
    copied = true;
    setTimeout(() => { copied = false; }, 2000);
  }

  $effect(() => { generateUrl(); });
</script>

<div class="modal-overlay" role="dialog" aria-modal="true">
  <div class="modal-content">
    <h2>ルートを共有</h2>

    <div class="url-box">
      <input type="text" readonly value={shareUrl} />
      <button onclick={copyToClipboard}>
        {copied ? 'コピー済み ✓' : 'URLをコピー'}
      </button>
    </div>

    <div class="qr-container">
      {@html qrSvg}
    </div>

    <button class="close-button" onclick={onClose}>閉じる</button>
  </div>
</div>
```

### URL ハッシュエンコード/デコードユーティリティ

`frontend/src/lib/shareUrl.ts` を新規作成する。

```typescript
import { deflate, inflate } from 'pako';

const COORD_PRECISION = 5; // 小数点5桁 ≈ 1.1m 精度

export function buildHashUrl(
  coords: { latitude: number; longitude: number }[],
  divisionKm: number | undefined,
  name: string
): string {
  const payload: SharePayload = {
    v: 1,
    n: name,
    c: coords.map(c => [
      parseFloat(c.latitude.toFixed(COORD_PRECISION)),
      parseFloat(c.longitude.toFixed(COORD_PRECISION)),
    ]),
    div: divisionKm,
  };
  const json = JSON.stringify(payload);
  const compressed = deflate(json);
  const b64 = btoa(String.fromCharCode(...compressed))
    .replace(/\+/g, '-').replace(/\//g, '_').replace(/=/g, '');
  return `${window.location.origin}/#v=1&d=${b64}`;
}

export function parseHashUrl(hash: string): SharePayload | null {
  const params = new URLSearchParams(hash.replace(/^#/, ''));
  if (params.get('v') !== '1') return null;
  const d = params.get('d');
  if (!d) return null;
  try {
    const padded = d.replace(/-/g, '+').replace(/_/g, '/');
    const binary = atob(padded);
    const bytes = Uint8Array.from(binary, c => c.charCodeAt(0));
    const json = inflate(bytes, { to: 'string' });
    const raw = JSON.parse(json) as SharePayload;

    // XSS 防止: JSON パース後にスキーマバリデーションを実施する。
    // 悪意ある URL から HTML タグや不正な値が混入するのを防ぐ。
    return validateSharePayload(raw);
  } catch {
    return null;
  }
}

/**
 * SharePayload のバリデーション（XSS 防止・型安全）。
 * - name: HTMLエスケープ（<, >, &, ", ' を実体参照に変換）
 * - c: 各要素が [number, number] かつ緯度(-90〜90)・経度(-180〜180)の範囲内
 * - 座標数上限: 500点
 */
function validateSharePayload(raw: unknown): SharePayload | null {
  if (typeof raw !== 'object' || raw === null) return null;
  const p = raw as Record<string, unknown>;
  if (p['v'] !== 1) return null;
  if (typeof p['n'] !== 'string') return null;
  if (!Array.isArray(p['c'])) return null;
  if (p['c'].length > 500) return null;

  for (const coord of p['c'] as unknown[]) {
    if (!Array.isArray(coord) || coord.length !== 2) return null;
    const [lat, lon] = coord as [unknown, unknown];
    if (typeof lat !== 'number' || typeof lon !== 'number') return null;
    if (!isFinite(lat) || lat < -90 || lat > 90) return null;
    if (!isFinite(lon) || lon < -180 || lon > 180) return null;
  }

  return {
    v: 1,
    n: escapeHtml(p['n'] as string),
    c: p['c'] as [number, number][],
    div: typeof p['div'] === 'number' ? p['div'] : undefined,
  };
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}
```

### QR コード生成

軽量な QR コード生成のため `qrcode-svg` ライブラリを使用する（または SVG を直接生成する最小実装）。バックエンドへの依存はなくフロントエンドのみで完結する。

```typescript
// frontend/src/lib/qr.ts
import QRCode from 'qrcode-svg'; // npm: qrcode-svg (~15KB gzip)

export function generateQrSvg(url: string): string {
  const qr = new QRCode({
    content: url,
    width: 200,
    height: 200,
    color: '#000000',
    background: '#ffffff',
    ecl: 'M',
  });
  return qr.svg();
}
```

### RouteForm.svelte の拡張

エディタ上の現在の状態を共有するボタンを追加する。

```svelte
<button
  onclick={() => showShareModal = true}
  disabled={coordinateEntries.length < 2}
  title={coordinateEntries.length < 2 ? '座標を2点以上入力してください' : ''}
>
  共有
</button>

{#if showShareModal}
  <ShareModal
    mode="hash"
    {coordinates}
    {divisionKm}
    routeName={currentName}
    onClose={() => showShareModal = false}
  />
{/if}
```

### RouteHistory.svelte の拡張

保存済みルートの各カードに共有ボタンを追加する。サーバーモードを使用する。

```svelte
<button onclick={() => openShareModal(route.id)}>
  共有リンク
</button>

{#if shareModalRouteId}
  <ShareModal
    mode="server"
    routeId={shareModalRouteId}
    onClose={() => shareModalRouteId = null}
  />
{/if}
```

### onMount での URL ハッシュ自動解析

`App.svelte` または最上位コンポーネントの `onMount` に追加する。

```typescript
import { onMount } from 'svelte';
import { parseHashUrl } from '$lib/shareUrl';
import { loadSharedRoute } from '$lib/api';

onMount(async () => {
  const hash = window.location.hash;

  // モード1: URL ハッシュ直接エンコード
  if (hash.startsWith('#v=1&d=')) {
    const payload = parseHashUrl(hash);
    if (payload) {
      restoreRouteFromPayload(payload);
      return;
    }
  }

  // モード2: サーバー発行ショートリンク
  const serverShareMatch = hash.match(/^#\/share\/([0-9a-zA-Z]{8})$/);
  if (serverShareMatch) {
    const token = serverShareMatch[1];
    try {
      const data = await loadSharedRoute(token);
      restoreRouteFromServerData(data);
    } catch {
      showErrorToast('共有リンクが無効または期限切れです');
    }
  }
});
```

---

## 実装ステップ

### Step 1: バックエンド — トークン生成ユーティリティ

`crates/backend/src/utils/token.rs` を新規作成する。

```rust
use rand::Rng;

/// 8文字の Base62 トークンを生成する
pub fn generate_base62_token() -> String {
    const CHARS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut rng = rand::thread_rng();
    (0..8)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}
```

`crates/backend/Cargo.toml` に追加:

```toml
[dependencies]
rand = "0.8"
```

### Step 2: バックエンド — 共有ハンドラの実装

`crates/backend/src/handlers/share.rs` を新規作成する。

```rust
pub async fn create_share(
    State(state): State<AppState>,
    Json(body): Json<CreateShareRequest>,
) -> Result<impl IntoResponse, AppError> {
    // 1. route_id のルート存在確認
    // 2. expires_days バリデーション（デフォルト30, 最大365）
    // 3. トークン生成 + SurrealDB 保存
    // 4. share_url = format!("{}/#/share/{}", base_url, token)
    // 5. 201 Created + CreateShareResponse
}

pub async fn get_share(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    // 1. トークンで share テーブル検索
    // 2. expires_at チェック（期限切れ → 404）
    // 3. route_id からルート + ウェイポイント取得
    // 4. accessed カウンタインクリメント
    // 5. SharedRouteResponse を返す
}
```

### Step 3: ルーターへの登録

```rust
.route("/api/share",         post(share::create_share))
.route("/api/share/{token}", get(share::get_share))
```

### Step 4: フロントエンド依存関係の追加

`frontend/package.json` に追加:

```json
{
  "dependencies": {
    "pako": "^2.1.0",
    "qrcode-svg": "^1.1.0"
  },
  "devDependencies": {
    "@types/pako": "^2.0.3"
  }
}
```

### Step 5: フロントエンド — ライブラリ実装

以下のファイルを新規作成する:

- `frontend/src/lib/shareUrl.ts`: URL エンコード/デコードユーティリティ
- `frontend/src/lib/qr.ts`: QR コード SVG 生成
- `frontend/src/lib/api.ts` への追加: `createShare`, `loadSharedRoute`

### Step 6: フロントエンド — UI コンポーネント実装

以下を実装する:

- `frontend/src/components/ShareModal.svelte`: 新規作成
- `frontend/src/components/RouteForm.svelte`: 共有ボタン追加
- `frontend/src/components/RouteHistory.svelte`: 共有リンクボタン追加
- `frontend/src/App.svelte`（または最上位）: `onMount` での URL ハッシュ解析追加

### Step 7: 期限切れトークンのクリーンアップ

バックエンド起動時に TTL 切れ共有トークンを削除するタスクを仕込む（1日1回）。

```rust
// startup.rs または main.rs
tokio::spawn(async move {
    let mut interval = tokio::time::interval(Duration::from_secs(86_400));
    loop {
        interval.tick().await;
        let _ = db.query("DELETE share WHERE expires_at < time::now()").await;
    }
});
```

---

## テスト計画

### ユニットテスト（cargo test）

| テストケース | 検証内容 |
|------------|---------|
| `test_generate_base62_token_length` | 生成トークンが8文字であること |
| `test_generate_base62_token_charset` | 文字セットが `[0-9a-zA-Z]` のみであること |
| `test_token_uniqueness` | 1000回生成して衝突がないこと |

### 統合テスト（axum::test）

| テストケース | 検証内容 |
|------------|---------|
| `test_create_share_valid` | 存在するルートで 201 + トークン返却 |
| `test_create_share_route_not_found` | 存在しない route_id で 404 |
| `test_create_share_invalid_expires` | `expires_days: 0` で 422 |
| `test_get_share_valid` | 有効トークンで 200 + ルートデータ |
| `test_get_share_expired` | 期限切れトークンで 404 |
| `test_get_share_not_found` | 存在しないトークンで 404 |
| `test_get_share_increments_accessed` | アクセス後にカウンタが +1 されること |

### フロントエンドテスト（手動確認）

- URL ハッシュモードで 5 点のルートをエンコード → 別タブで URL を開いてルートが復元されること
- URL ハッシュモードで 100 点のルートが Base64URL 圧縮により 2048 文字以内に収まること（またはサーバーモードへの自動フォールバック推奨ダイアログが表示されること）
- 「URLをコピー」ボタン押下でトースト通知が表示されること
- QR コードが生成・表示されること
- サーバーモードのショートリンクを別タブで開いてルートが地図表示されること
- 期限切れリンクでエラーメッセージが表示されること（クラッシュしないこと）

---

## 技術的リスク

| リスク | 影響 | 対策 |
|--------|------|------|
| URL 長制限（ブラウザ・サーバー）| ハッシュモードで多数の座標共有不可 | deflate 圧縮で削減。それでも 2000 文字超になる場合は共有ダイアログでサーバーモードへの切り替えを推奨するアラートを表示 |
| トークン衝突 | 別ルートへのリンクが上書きされる | 8文字 Base62 = 62^8 ≈ 2180億通り。実用上衝突しないが、INSERT 時に UNIQUE 制約エラーをキャッチしてリトライ（最大3回）する |
| 共有リンクの無期限拡散 | 削除済みルートへのアクセス増加 | TTL 設定と `accessed` カウンタでモニタリング。ルート削除時に関連 share レコードも削除する（CASCADE） |
| `pako` ライブラリのバンドルサイズ | フロントエンドバンドル増大 | pako は約 50KB（gzip 後 ~15KB）。`qrcode-svg` も ~15KB。合計 30KB 増は許容範囲内 |
| ブラウザの `CompressionStream` API 未対応 | 一部環境で圧縮不可 | `pako` を polyfill 的に使用しブラウザ API に依存しない |
| `navigator.clipboard` API のブラウザサポート | HTTP 環境でコピー失敗 | `clipboard` API が利用不可の場合は `document.execCommand('copy')` にフォールバック（廃止済みだが HTTPS 以外の環境向け保険） |
| 悪意ある URL ハッシュインジェクション | XSS / 不正ルート表示 | `parseHashUrl` で JSON パース後にスキーマバリデーション（座標数上限・型チェック）を実施する |
