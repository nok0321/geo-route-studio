# F03: ルート比較 (Route Comparison)

## 概要

保存済みルートを2本選択して比較する機能。地図上に両ルートを異なる色で重ねて描画し、統計比較テーブルを表示する。さらにルートAとルートBの逸脱距離をコリドー解析（corridor analysis）として計算し、逸脱が大きい区間を地図上で赤くハイライトする。

新規バックエンドエンドポイントは不要。既存の `GET /api/routes/{id}` を2回呼び出すことでデータを取得する。`geo_core` に `nearest_point_distance` 関数を追加してコリドー解析を実装する。フロントエンドに `ComparePanel.svelte` コンポーネントを追加し、比較モード時にサイドバーの内容を置き換える。

---

## アーキテクチャ

影響するクレート・レイヤーの一覧を示す。

```
frontend/src/components/ComparePanel.svelte      ← 新規
frontend/src/lib/routeStore.svelte.ts            ← compareState ステート追加
frontend/src/components/MapEditor.svelte         ← 比較ルート描画レイヤー追加
frontend/src/lib/api.ts                          ← 変更なし（既存関数を再利用）
crates/geo_core/src/comparison.rs                ← 新規（コリドー解析関数）
crates/geo_core/src/lib.rs                       ← モジュール公開
crates/geo_wasm/src/lib.rs                       ← wasm-bindgen ラッパー追加
```

バックエンドの変更はない。

---

## データモデル

### geo_core — nearest_point_distance 関数

```rust
// crates/geo_core/src/comparison.rs

use crate::haversine;  // 既存のHaversine距離計算関数を利用

/// パス（ウェイポイント列）上でpointに最も近い点との距離（km）を返す。
///
/// アルゴリズム: パスの各線分について、pointからの垂線足を求め、
/// 垂線足が線分内にある場合はその距離、外にある場合は端点への距離を
/// 候補として収集し、最小値を返す。
///
/// # Arguments
/// * `point` - 基準点（`&Coordinate`）
/// * `path`  - パスを構成するウェイポイント列（`&[Coordinate]`）
///
/// # Returns
/// * `Some(f64)` - 最近傍点までの距離（km）
/// * `None`      - `path` が空の場合
///
/// # Notes
/// * `no_std` 対応。`libm::sqrt` などを使用。
/// * 計算は近似（球面上の垂線足を平面近似で求める）。
///   短距離（数十km未満）では誤差は無視できる。
/// * geo_core 全体の型規約（`Coordinate` 使用）に準拠し、
///   `(f64, f64)` タプルは使用しない（latitude/longitude の順序を明示するため）。
pub fn nearest_point_distance(
    point: &Coordinate,
    path: &[Coordinate],
) -> Option<f64>;

/// ルートAの各点についてルートBとの逸脱距離（km）を計算し、スライスで返す。
///
/// 返却ベクタの長さは `route_a` の長さと等しい。
///
/// # Arguments
/// * `route_a` - ルートA（基準ルート）のウェイポイント列
/// * `route_b` - ルートB（比較ルート）のウェイポイント列
pub fn compute_corridor_deviations(
    route_a: &[Coordinate],
    route_b: &[Coordinate],
) -> alloc::vec::Vec<f64>;

/// コリドー解析の集計統計。
#[derive(Debug, Clone, PartialEq)]
pub struct CorridorStats {
    /// 最大逸脱距離（km）
    pub max_deviation_km: f64,
    /// 平均逸脱距離（km）
    pub avg_deviation_km: f64,
}

/// `compute_corridor_deviations` の結果から統計を計算する。
pub fn compute_corridor_stats(deviations: &[f64]) -> Option<CorridorStats>;
```

**垂線足の計算アルゴリズム（平面近似）**

球面上の計算をそのまま行うのは複雑なため、局所的な平面近似を使用する。

1. 線分 P1→P2 の方向ベクトル `d` を緯度経度差で求める
2. 点 Q から P1 への方向ベクトル `v` を求める
3. `t = dot(v, d) / dot(d, d)` で射影パラメータを計算
4. `t` を `[0, 1]` にクランプして垂線足 `F = P1 + t * d` を得る
5. `haversine(Q, F)` で距離を返す

短距離（100km未満）では誤差は実用上無視できる（誤差 < 0.1%）。

### フロントエンド — TypeScript 型定義

```typescript
// frontend/src/lib/types.ts に追加

interface CompareState {
  /** 比較モードが有効かどうか */
  active: boolean;
  /** 比較対象ルートAのID（null = 未選択） */
  routeAId: string | null;
  /** 比較対象ルートBのID（null = 未選択） */
  routeBId: string | null;
  /** ロード済みルートAのウェイポイント */
  routeAWaypoints: Waypoint[] | null;
  /** ロード済みルートBのウェイポイント */
  routeBWaypoints: Waypoint[] | null;
  /** 逸脱距離配列（routeA の各点に対応） */
  deviations: number[] | null;
  /** コリドー解析統計 */
  corridorStats: CorridorStats | null;
  /** 逸脱ハイライトの閾値（km） */
  deviationThresholdKm: number;
  /** ロード中フラグ */
  loading: boolean;
  /** エラーメッセージ */
  error: string | null;
}

interface CorridorStats {
  max_deviation_km: number;
  avg_deviation_km: number;
}

/**
 * ルート統計サマリー（F03 ルート比較で使用）。
 * F05 の RouteComparisonResult（大圏 vs 等角 比較結果）とは別の型。
 */
interface RouteStatsSummary {
  totalDistanceKm: number;
  waypointCount: number;
  bearingRangeMin: number;
  bearingRangeMax: number;
  /** F01 実装済みの場合のみ利用可能 */
  elevationStats: ElevationStats | null;
}
```

---

## API設計

新規エンドポイントなし。既存の以下2エンドポイントのみを使用する。

- `GET /api/routes` — ルート一覧取得（ComparePanel のルート選択プルダウン用）
- `GET /api/routes/{id}` — 個別ルート取得（ルートA・ルートBそれぞれ）

2ルートの取得は並列（`Promise.all`）で行い、ロード時間を最小化する。

---

## フロントエンド設計

### ComparePanel.svelte — 新規コンポーネント

比較モード時にサイドバー（または右側パネル）の内容を置き換えるコンポーネント。

**セクション構成**

```
┌─────────────────────────────────────────────────────────────┐
│ ルート比較モード                           [✕ 比較を終了]   │
├─────────────────────────────────────────────────────────────┤
│ ルートA: [プルダウン: ルート名一覧        ▼]                │
│ ルートB: [プルダウン: ルート名一覧        ▼]                │
│                                   [▶ 比較開始]              │
├─────────────────────────────────────────────────────────────┤
│ 統計比較                                                    │
│ ─────────────────────────────────────────────────────────── │
│                  ルートA        ルートB       差分           │
│ 総距離           12.34 km       14.56 km      +2.22 km       │
│ ウェイポイント   24 点          31 点         +7 点          │
│ 方位範囲         15° - 312°    22° - 298°    ─              │
│ ※ F01実装時: 累積登り・下りも表示                           │
├─────────────────────────────────────────────────────────────┤
│ コリドー解析                                                │
│ 逸脱閾値: [─────○──────────] 0.5 km                        │
│ 最大逸脱: 1.23 km   平均逸脱: 0.34 km                      │
│ ハイライト色: 赤（閾値超え区間）                            │
└─────────────────────────────────────────────────────────────┘
```

**Props**

```typescript
// ComparePanel.svelte
let {
  compareState,
  routeList,
  onRouteASelect,
  onRouteBSelect,
  onCompare,
  onExit,
  onThresholdChange,
}: {
  compareState: CompareState;
  routeList: RouteListItem[];
  onRouteASelect: (id: string) => void;
  onRouteBSelect: (id: string) => void;
  onCompare: () => void;
  onExit: () => void;
  onThresholdChange: (thresholdKm: number) => void;
} = $props();
```

**統計比較テーブルの実装**

- F01（標高プロファイル）が実装されている場合は標高統計行も表示する
- 各行の「差分」セルは正値を緑、負値を赤でハイライトする

### MapEditor.svelte — 変更点

**比較ルート描画レイヤーの追加**

```typescript
// compareState の変化を監視
$effect(() => {
  // 既存の比較レイヤーをクリア
  compareLayerA?.remove();
  compareLayerB?.remove();
  divergenceLayer?.remove();

  if (!compareState.active) return;

  // ルートAを青色で描画
  if (compareState.routeAWaypoints) {
    const latlngsA = compareState.routeAWaypoints.map(w => [w.latitude, w.longitude]);
    compareLayerA = L.polyline(latlngsA, {
      color: ROUTE_A_COLOR,  // '#3B82F6' (青)
      weight: 3,
      opacity: 0.8,
    }).addTo(map);
  }

  // ルートBをオレンジ色で描画
  if (compareState.routeBWaypoints) {
    const latlngsB = compareState.routeBWaypoints.map(w => [w.latitude, w.longitude]);
    compareLayerB = L.polyline(latlngsB, {
      color: ROUTE_B_COLOR,  // '#F97316' (オレンジ)
      weight: 3,
      opacity: 0.8,
    }).addTo(map);
  }

  // 逸脱ハイライト（閾値超え区間を赤色で重ね描き）
  if (compareState.routeAWaypoints && compareState.deviations) {
    renderDivergenceHighlight(
      compareState.routeAWaypoints,
      compareState.deviations,
      compareState.deviationThresholdKm
    );
  }
});
```

**逸脱ハイライトの描画**

閾値を超えた逸脱距離を持つウェイポイント間の区間を赤色の `L.polyline` で重ねて描画する。連続する超過区間はひとつの `polyline` にまとめる（Leaflet オブジェクト数削減）。

**凡例（Legend）の追加**

比較モード時に地図上の右上に凡例を表示する（Leaflet の `L.control` カスタムコントロール）。

```
■ ルートA  ■ ルートB  ■ 逸脱区間（>X km）
```

### routeStore.svelte.ts — ステートとアクション追加

```typescript
// ステート
let compareState = $state<CompareState>({
  active: false,
  routeAId: null,
  routeBId: null,
  routeAWaypoints: null,
  routeBWaypoints: null,
  deviations: null,
  corridorStats: null,
  deviationThresholdKm: 0.5,
  loading: false,
  error: null,
});

// アクション
async function enterCompareMode(): Promise<void>;
function exitCompareMode(): void;
function selectRouteA(id: string): void;
function selectRouteB(id: string): void;
async function runComparison(): Promise<void>;
function setDeviationThreshold(km: number): void;
```

**runComparison の処理フロー**

1. `compareState.loading = true`
2. `Promise.all` でルートA・ルートBのウェイポイントを並列取得
3. 取得完了後、geo_wasm の `compute_corridor_deviations` を呼び出す（WASM ラッパー経由）
4. 返却された逸脱距離配列から `corridorStats` を計算
5. `compareState` を更新して描画をトリガー
6. エラー発生時は `compareState.error` にメッセージをセット

**閾値変更の即時反映**

`deviationThresholdKm` の変更は `$effect` でMapEditorの再描画をトリガーする（再計算は不要、既存の `deviations` 配列を閾値でフィルタリングするだけ）。

### geo_wasm — wasm-bindgen ラッパー追加

```rust
// crates/geo_wasm/src/lib.rs に追加

/// ルートAの各ウェイポイントについてルートBとの逸脱距離を計算する。
///
/// # Arguments
/// * `route_a_json` - `[{"latitude":f64,"longitude":f64}, ...]` 形式の JSON 文字列
/// * `route_b_json` - `[{"latitude":f64,"longitude":f64}, ...]` 形式の JSON 文字列
///
/// latitude/longitude を明示的なフィールド名で渡すことで順序ミスを防ぐ。
///
/// # Returns
/// `[f64]` の JsValue（逸脱距離配列、km）
#[wasm_bindgen]
pub fn compute_corridor_deviations(
    route_a_json: &str,
    route_b_json: &str,
) -> Result<JsValue, JsValue> {
    // serde_json でパース
    // geo_core::comparison::compute_corridor_deviations を呼び出し
    // serde_wasm_bindgen::to_value() で返却
}
```

JSON 経由でデータを渡す理由: wasm-bindgen では `&[(f64, f64)]` のようなスライスをそのまま JS から渡すことができないため。`JsValue::from_serde()` ではなく `serde_wasm_bindgen::to_value()` を使用する（CLAUDE.md の規約遵守）。

---

## 実装ステップ

### Step 1: geo_core — comparison.rs の実装

1. `crates/geo_core/src/comparison.rs` を新規作成
2. `nearest_point_distance(point, path) -> Option<f64>` を実装
   - 垂線足計算の平面近似アルゴリズム
   - `libm::sqrt` を使用（no_std 対応）
3. `compute_corridor_deviations(route_a, route_b) -> Vec<f64>` を実装
4. `CorridorStats` 構造体と `compute_corridor_stats` を実装
5. ユニットテストを同ファイルに記述
6. `crates/geo_core/src/lib.rs` に `pub mod comparison;` を追加
7. `cargo test -p geo_core` で確認

### Step 2: geo_wasm — ラッパー追加

1. `crates/geo_wasm/Cargo.toml` に `serde_json` 依存を確認（未追加であれば追加）
2. `crates/geo_wasm/src/lib.rs` に `compute_corridor_deviations` ラッパーを追加
3. `cargo check -p geo_wasm` で確認
4. `wasm-pack build crates/geo_wasm --target bundler --dev --out-dir ../../frontend/src/lib/wasm` で WASM ビルド確認

### Step 3: frontend — 型定義追加

1. `frontend/src/lib/types.ts` に `CompareState`, `CorridorStats`, `RouteComparisonStats` を追加
2. `npx svelte-check` で型チェック

### Step 4: frontend — routeStore 拡張

1. `compareState` ステートと全アクションを実装
2. `runComparison` の WASM 呼び出しを実装
3. `setDeviationThreshold` の即時再描画ロジックを実装

### Step 5: frontend — ComparePanel.svelte 実装

1. ルート選択プルダウンを実装
2. 統計比較テーブルを実装（差分の色付き表示含む）
3. コリドー解析セクション（スライダー + 統計）を実装
4. 「比較を終了」ボタンのクリーンアップ動作を実装

### Step 6: frontend — MapEditor.svelte 変更

1. 比較ルート描画用の Leaflet レイヤー（`compareLayerA`, `compareLayerB`, `divergenceLayer`）を追加
2. `$effect` で `compareState` 変化を監視して再描画
3. 逸脱ハイライトの連続区間マージロジックを実装
4. 凡例コントロールを実装

### Step 7: レイアウト統合

1. 比較モード入口UI（「比較」ボタン）を `RouteHistory.svelte` またはツールバーに追加
2. 比較モード時に `ComparePanel` がサイドバーを置き換えるレイアウトを実装
3. 比較モード終了時に元のサイドバー表示に戻すことを確認

### Step 8: 結合テスト

1. `cargo test --workspace` で全テスト通過確認
2. `wasm-pack test crates/geo_wasm --headless --chrome` で WASM テスト確認
3. ブラウザでE2Eシナリオを手動検証

---

## テスト計画

### geo_core ユニットテスト

| テストケース | 確認内容 |
|---|---|
| `nearest_point_distance` — 点がパス上 | 距離 ≈ 0 km |
| `nearest_point_distance` — 垂線足が線分内 | 垂線距離が返る |
| `nearest_point_distance` — 垂線足が線分外（端点側） | 端点への距離が返る |
| `nearest_point_distance` — 空パス | `None` が返る |
| `nearest_point_distance` — 1点のパス | 点への距離が返る |
| `compute_corridor_deviations` — 同一ルート | 全要素が ≈ 0.0 km |
| `compute_corridor_deviations` — 並行ルート（一定距離ずれ） | 全要素が期待値（±5%以内） |
| `compute_corridor_stats` — 空スライス | `None` が返る |
| `compute_corridor_stats` — 正常系 | max/avg が正しい |

数値精度: 既知の座標ペアでの距離を検証し、5% 以内の誤差を許容する。

### geo_wasm テスト

| テストケース | 確認内容 |
|---|---|
| `compute_corridor_deviations` — 正常系 | geo_core の結果と一致する |
| 不正 JSON 入力 | `Err(JsValue)` が返る |

`wasm-pack test --headless --chrome` で実行。

### フロントエンド テスト（vitest）

| テストケース | 確認内容 |
|---|---|
| `runComparison` — 並列取得 | `Promise.all` が両ルートを取得する |
| `setDeviationThreshold` — 閾値変更 | 逸脱ハイライトが即時更新される |
| 統計比較テーブル | 差分の符号が正しく計算される |

### E2Eシナリオ

1. 2本以上のルートを保存する
2. 比較モードを開始し、ルートA・ルートBを選択する
3. 「比較開始」ボタンを押す
4. 地図上に2本のルートが異なる色で表示されることを確認
5. 凡例が表示されることを確認
6. 統計比較テーブルに正しい値が表示されることを確認
7. 逸脱閾値スライダーを操作し、ハイライト区間が変化することを確認
8. 「比較を終了」ボタンで比較レイヤーが消え、元のUIに戻ることを確認
9. F01（標高プロファイル）が実装済みの場合: 標高統計行が表示されることを確認

---

## 技術的リスク

### R1: 平面近似による垂線足計算の精度

**リスク**: 長距離ルート（数百km）では平面近似が球面形状の歪みにより誤差が大きくなる。

**軽減策**:
- 本機能の対象ユースケース（市街地・登山ルート、概ね100km未満）では誤差は実用上無視できる
- ドキュメントコメントに「長距離ルートでは精度が低下する」旨を明記する
- 将来的に精度が必要になった場合は、各区間を短くサブ分割してから計算するアップグレードパスを検討する

### R2: WASM での大量データ処理の性能

**リスク**: ウェイポイントが数百点の2ルートを比較する場合、`compute_corridor_deviations` のO(n×m)計算がUIスレッドをブロックする可能性がある（WASM はシングルスレッド）。

**軽減策**:
- 初回実装では同期呼び出しで進め、実測でボトルネックが確認された場合のみ対処する
- ボトルネックが確認された場合は `Web Worker` + `wasm-bindgen` の組み合わせでバックグラウンド実行に移行する
- ウェイポイント数が上限（例: 各ルート最大200点）を超える場合は警告を表示する

### R3: Leaflet の多数の polyline オブジェクトによるパフォーマンス

**リスク**: 逸脱ハイライトを区間ごとに個別の `L.polyline` オブジェクトとして生成すると、数十個の Leaflet オブジェクトが作成されてパン・ズームが遅くなる可能性がある。

**軽減策**:
- 連続する超過区間はひとつの `L.polyline` に統合する実装を最初から行う
- 全区間をひとつの `L.geoJSON` レイヤー（Feature Collection）として描画する方法も検討する
- 閾値変更時はレイヤーを再生成するのではなく、可能であれば既存レイヤーの `setStyle` で色を切り替える

### R4: 比較モード中の通常ルート機能との状態競合

**リスク**: 比較モードを開始したまま通常のルート編集操作（ウェイポイント追加・削除）を行った場合、地図レイヤーと比較データの整合性が崩れる可能性がある。

**軽減策**:
- 比較モード中は通常のルート編集UIを無効化（ボタングレーアウト）する
- 比較モード終了時に `compareState` を完全にリセットし、比較レイヤーをすべて除去する
- ルート一覧が変更された場合（ルート削除など）は比較モードを自動終了させる
