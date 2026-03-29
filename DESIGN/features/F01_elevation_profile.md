# F01: 標高プロファイル (Elevation Profile)

## 概要

ルート上の各ウェイポイントに標高データを付与し、断面図（標高プロファイルチャート）をフロントエンドで表示する機能。

外部データソースとして [Open-Meteo Elevation API](https://open-meteo.com/en/docs/elevation-api)（無料・認証不要）を使用する。CORS回避のため、バックエンドにプロキシエンドポイントを設ける。取得した標高データはウェイポイントレコードに永続化し、フロントエンドの `ElevationChart` コンポーネントでSVGレンダリングする。地図とチャートはインタラクティブに連動する。

---

## アーキテクチャ

影響するクレート・レイヤーの一覧を示す。

```
frontend/src/components/ElevationChart.svelte   ← 新規
frontend/src/lib/api.ts                          ← elevation エンドポイント呼び出し追加
frontend/src/lib/routeStore.svelte.ts            ← elevationData ステート追加
crates/backend/src/handlers/elevation.rs         ← 新規（プロキシハンドラ）
crates/backend/src/router.rs                     ← ルート追加
crates/backend/src/models/waypoint.rs            ← elevation_m フィールド追加
crates/backend/src/models/convert.rs             ← 座標変換への影響なし（確認のみ）
crates/geo_core/src/elevation.rs                 ← 新規（ElevationStats 計算）
crates/geo_core/src/lib.rs                       ← モジュール公開
```

Open-Meteo への HTTP 通信はバックエンドから行う（`reqwest` クレート使用）。フロントエンドは `/api/elevation` のみを叩く。

---

## データモデル

### geo_core — ElevationStats 構造体

```rust
// crates/geo_core/src/elevation.rs

/// ルート全体の標高統計。
#[derive(Debug, Clone, PartialEq)]
pub struct ElevationStats {
    /// 累積登り（m）
    pub total_ascent_m: f64,
    /// 累積下り（m、正値）
    pub total_descent_m: f64,
    /// 最小標高（m）
    pub min_elevation_m: f64,
    /// 最大標高（m）
    pub max_elevation_m: f64,
}

/// 標高値スライスから統計を計算する。
///
/// # Arguments
/// * `elevations` - 標高値（m）のスライス。順序はルート進行方向。
///
/// # Returns
/// スライスが空の場合は `None`。
pub fn calculate_elevation_stats(elevations: &[f64]) -> Option<ElevationStats>;
```

`libm` のみ使用（`std` 不使用）。`no_std` + `alloc` 環境で動作する。

### SurrealDB — waypoints テーブルへの追加フィールド

| フィールド名 | 型 | 説明 |
|---|---|---|
| `elevation_m` | `Option<f64>` | 標高（m）。未取得時は `null` |

既存の `waypoints` テーブルにフィールドを追加する。SurrealDB はスキーマレスなので既存レコードへの影響は最小限だが、マイグレーション手順を実装ステップに記載する。

### バックエンド — Rust 構造体変更

```rust
// crates/backend/src/models/waypoint.rs に追加
pub struct Waypoint {
    // ...既存フィールド...
    pub elevation_m: Option<f64>,
}
```

### フロントエンド — TypeScript 型変更

```typescript
// frontend/src/lib/types.ts に追加
interface Waypoint {
  // ...既存フィールド...
  elevation_m: number | null;
}

interface ElevationStats {
  total_ascent_m: number;
  total_descent_m: number;
  min_elevation_m: number;
  max_elevation_m: number;
}
```

---

## API設計

### 新規エンドポイント

#### `GET /api/elevation`

Open-Meteo Elevation API へのバックエンドプロキシ。CORS回避が目的。

**クエリパラメータ**

| パラメータ | 型 | 説明 |
|---|---|---|
| `locations` | `string` | `lat1,lon1\|lat2,lon2\|...` 形式。最大100点。 |

**レスポンス（200 OK）**

```json
{
  "elevations": [120.5, 135.2, 98.7]
}
```

**エラーレスポンス**

| HTTPステータス | 条件 |
|---|---|
| `400 Bad Request` | `locations` パラメータ形式不正、または点数が100超 |
| `502 Bad Gateway` | Open-Meteo API 呼び出し失敗 |

**Open-Meteo APIフォーマット変換**

バックエンドは受け取った `lat,lon|lat,lon` 形式を Open-Meteo の `latitude=...&longitude=...` 形式に変換してから転送する。変換ロジックは `handlers/elevation.rs` 内に閉じ込め、`convert.rs` は使用しない（座標変換ではなくフォーマット変換のため）。

---

## フロントエンド設計

### ElevationChart.svelte — 新規コンポーネント

- SVGを直接レンダリング（外部チャートライブラリなし）
- ビューポートに合わせて幅を可変にする（`ResizeObserver` 使用）
- 横軸: 累積距離（km）
- 縦軸: 標高（m）
- 塗り面: パスからベースラインへのグラデーション塗り

**Props**

```typescript
// ElevationChart.svelte
let {
  waypoints,       // Waypoint[] — 距離と標高を含む
  activeIndex,     // number | null — マップ側からのハイライト
  onHover,         // (index: number | null) => void
}: {
  waypoints: Waypoint[];
  activeIndex: number | null;
  onHover: (index: number | null) => void;
} = $props();
```

**インタラクション**

- チャート上のホバー: SVG `mousemove` でホバー位置に最も近いウェイポイントインデックスを計算し、`onHover` コールバックで親に通知 → 地図上のマーカーをハイライト
- 地図上でのクリック: 親コンポーネントから `activeIndex` プロパティ経由でチャートのハイライト位置を更新

**統計表示**

チャート下部に以下を表示する。

| 項目 | 表示形式 |
|---|---|
| 累積登り | `↑ 320 m` |
| 累積下り | `↓ 180 m` |
| 最小標高 | `最低: 45 m` |
| 最大標高 | `最高: 412 m` |

### routeStore.svelte.ts — 状態追加

```typescript
// 追加するステート
let elevationData = $state<number[] | null>(null);
let elevationStats = $state<ElevationStats | null>(null);
let elevationLoading = $state(false);
let elevationError = $state<string | null>(null);
```

**標高データ取得フロー**

1. ルートが確定（ウェイポイント保存完了）したタイミングで `fetchElevation()` を呼び出す
2. 100点超の場合はバッチ分割して複数回リクエストし、結果を結合する
3. 取得完了後、`elevationData` と `elevationStats` を更新する
4. 取得失敗時は `elevationError` にメッセージをセットし、チャートは非表示にする（ルート機能は継続利用可能）

### api.ts — 追加関数

```typescript
export async function fetchElevation(
  points: Array<{ lat: number; lon: number }>
): Promise<number[]>
```

100点超の場合、内部で100点ずつのバッチに分割して順次リクエストし、結合した配列を返す。

---

## 実装ステップ

実装はクレートの依存関係順（`geo_core` → `backend` → `frontend`）で行う。

### Step 1: geo_core — ElevationStats の実装

1. `crates/geo_core/src/elevation.rs` を新規作成
2. `ElevationStats` 構造体を定義
3. `calculate_elevation_stats(elevations: &[f64]) -> Option<ElevationStats>` を実装
   - `libm` は不要（加減算のみ）
   - 空スライスは `None` を返す
   - 単一要素スライスは ascent/descent が 0.0 の統計を返す
4. ユニットテストを同ファイル内に記述
5. `crates/geo_core/src/lib.rs` に `pub mod elevation;` を追加
6. `cargo test -p geo_core` で確認

### Step 2: backend — Waypoint モデル変更

1. `crates/backend/src/models/waypoint.rs` に `elevation_m: Option<f64>` フィールドを追加
2. SurrealDB への CRUD（`INSERT`/`SELECT`）を調整
3. `cargo check -p backend` で確認

### Step 3: backend — elevation ハンドラ実装

1. `reqwest` を `crates/backend/Cargo.toml` に追加（`features = ["json"]`）
2. `crates/backend/src/handlers/elevation.rs` を新規作成
   - クエリパラメータのパース（`lat,lon|lat,lon` → `Vec<(f64, f64)>`）
   - 100点超バリデーション
   - Open-Meteo URL 組み立て（`latitude=...&longitude=...` カンマ区切り）
   - `reqwest::get` で取得、レスポンスをパースして `{"elevations": [...]}` 形式で返す
   - エラーは `AppError` 経由
3. `crates/backend/src/router.rs` に `.route("/api/elevation", get(elevation::get_elevation))` を追加
4. `cargo check -p backend` で確認

### Step 4: frontend — api.ts 拡張

1. `fetchElevation` 関数を実装（バッチ分割ロジック含む）
2. `Waypoint` 型に `elevation_m: number | null` を追加
3. `npx svelte-check` で型チェック

### Step 5: frontend — routeStore 拡張

1. `elevationData`, `elevationStats`, `elevationLoading`, `elevationError` ステートを追加
2. `fetchElevation()` アクションを実装
3. ルート保存完了フックから `fetchElevation()` を呼び出す

### Step 6: frontend — ElevationChart.svelte 実装

1. SVG レンダリングロジックを実装（スケール計算、パス生成）
2. ホバーインタラクション（`mousemove` → 近傍インデックス計算）
3. `activeIndex` プロパティによるハイライト表示
4. 統計サマリー表示
5. `MapEditor.svelte` から `ElevationChart` を組み込み、地図マーカーとのインタラクション連携

### Step 7: 結合テスト

1. `cargo test --workspace`
2. `wasm-pack build` で WASM ビルド確認（`geo_core` 変更の影響確認）
3. ブラウザで実際にルートを作成し、標高チャートが表示されることを確認

---

## テスト計画

### geo_core ユニットテスト

| テストケース | 確認内容 |
|---|---|
| 空スライス | `None` が返る |
| 単一要素 | ascent=0, descent=0, min=max=その値 |
| 単調増加列 | ascent=合計差分, descent=0 |
| 単調減少列 | ascent=0, descent=合計差分（正値） |
| アップダウン混在 | ascent/descent がそれぞれ正しく累積される |
| 数値精度 | f64 の加算誤差が許容範囲内（1m未満） |

### backend ユニット／統合テスト

| テストケース | 確認内容 |
|---|---|
| `locations` パース正常系 | 正しい座標ベクタが生成される |
| `locations` 形式不正 | `400 Bad Request` が返る |
| 100点超 | `400 Bad Request` が返る |
| Open-Meteo モック応答 | `{"elevations": [...]}` 形式で返る |
| Open-Meteo タイムアウト | `502 Bad Gateway` が返る |

バックエンドテストでは `reqwest` をモックするため、`wiremock` クレートを使用する。

### フロントエンド テスト

| テストケース | 確認内容 |
|---|---|
| バッチ分割ロジック | 150点のリクエストが100点+50点の2回に分割される |
| チャートレンダリング | SVGパスが正しく生成される（Svelte testing library） |
| ホバーインタラクション | `onHover` コールバックが正しいインデックスで呼ばれる |

### E2Eシナリオ

1. ルートを作成してウェイポイントを5点以上追加する
2. 保存後に標高チャートが表示されることを確認
3. チャートホバーで地図マーカーがハイライトされることを確認
4. 地図マーカークリックでチャートがハイライトされることを確認
5. 統計値（累積登り・下り・min/max）が表示されることを確認

---

## 技術的リスク

### R1: Open-Meteo API の可用性・レート制限

**リスク**: Open-Meteo は無料で認証不要だが、リクエスト数や応答速度に非公式な制限がある可能性がある。

**軽減策**:
- バックエンドでレスポンスをキャッシュする（ウェイポイントの緯度経度をキーに、`HashMap` でメモリキャッシュ、またはSurrealDB レコードの `elevation_m` 保存で永続キャッシュ）
- 取得失敗時はエラーをユーザーに通知しつつルート機能は継続動作させる（グレースフルデグラデーション）
- 将来的に API キーが必要になった場合は環境変数 `ELEVATION_API_KEY` で対応できるよう、ハンドラを設計しておく

### R2: 100点超ルートのバッチ分割時の部分失敗

**リスク**: 複数バッチリクエストのうち途中のバッチが失敗した場合、標高データが部分的になる。

**軽減策**:
- フロントエンドの `fetchElevation` は all-or-nothing とし、1バッチでも失敗した場合は `elevationError` をセットして全データを破棄する
- リトライは最大3回（初回 + 2回）を自動実行する
  - 1回目失敗: 1秒後にリトライ
  - 2回目失敗: 3秒後にリトライ（指数バックオフ）
  - 3回目失敗: `elevationError` をセットしてユーザーに再取得ボタンを提供する
  - タイムアウト: Open-Meteo への各リクエストは 5 秒でタイムアウト

### R3: ElevationChart の SVG パフォーマンス（多数点）

**リスク**: ウェイポイントが数百点を超える場合、SVGパスの生成・再レンダリングが重くなる可能性がある。

**軽減策**:
- チャート描画用に元のウェイポイント列をダウンサンプリングする（表示幅ピクセル数を上限として点数を間引く）
- `$derived` ルーンで計算をメモ化し、不要な再計算を防ぐ
- 初回実装はダウンサンプリングなしで進め、実測後にボトルネックが確認されたら対処する

### R4: geo_core の no_std 制約と ElevationStats の互換性

**リスク**: `calculate_elevation_stats` で `f64::INFINITY` や `f64::NEG_INFINITY` を初期値として使いたい場面があるが、no_std 環境でも問題なく利用できるか確認が必要。

**軽減策**:
- `f64::INFINITY` は no_std でも `core::f64::INFINITY` として利用可能
- `libm` は不要（加減算・比較のみのため）
- 実装前に `cargo check -p geo_core` で確認する
