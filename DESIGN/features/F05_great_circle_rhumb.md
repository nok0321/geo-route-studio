# F05: 大圏航路 vs 等角航路（Great Circle vs Rhumb Line）

> **カテゴリ**: 計算エンジン強化
> **優先度**: High
> **依存**: F04（Vincenty 楕円体モデル）
> **推奨フェーズ**: Phase 5a（F04 実装後）

---

## 1. 概要

地球上の2点間を結ぶルートには、主に2種類がある。

| 航法 | 定義 | 特徴 |
|---|---|---|
| **大圏航路（Great Circle）** | 球体（楕円体）表面上の最短距離 | 距離最短・方位が変化する |
| **等角航路（Rhumb Line / Loxodrome）** | 常に一定の方位を保つ経路 | 距離が長くなる・航法が単純 |

Mercator 図法の地図では等角航路は直線に見えるが、大圏航路は曲線（特に高緯度では大きく湾曲）として描かれる。長距離になるほど両者の差は劇的になり（東京 ↔ ニューヨーク間では 1,000km 以上の差）、この可視化はルート最適化の教育的価値が高い。

本機能は以下を実装する。

1. `geo_core` に等角航路計算（距離・方位角・中間点）を追加
2. `PathType` enum で大圏/等角を識別
3. 地図上に両ルートを同時描画（大圏: 青、等角: オレンジ）
4. 統計パネルで距離差・方位差・節約率を表示
5. 1,000km 超のルートで差異を視覚的に強調

---

## 2. 数学的背景

### 2.1 大圏航路（Great Circle）

大圏は球体（または楕円体）の中心を通る平面と球面の交線であり、2点間の最短経路を形成する。

**Haversine に基づく大圏距離**は F01（既存の `calculate_distance`）と同一。F04 の Vincenty を使用するとより精確な楕円体上の測地線距離を得られる。

**大圏の可視化**は直接描くと1本の弧だが、Mercator 図法の地図（Leaflet デフォルト）では曲線として表れる。このため大圏を多数の小セグメント（1°間隔 ≈ 111km）に分割して折れ線として描画する必要がある。

大圏の中間点（緯度 $\varphi_m$、経度 $\lambda_m$）を球面線形補間（slerp）で求める:

$$A = \sin\!\left(\frac{(1-t)\Delta\sigma}{\Delta\sigma}\right), \quad B = \sin\!\left(\frac{t \cdot \Delta\sigma}{\Delta\sigma}\right)$$

ただし実用上は既存の `divide_path` または F04 の `vincenty_divide_path` で十分な精度が得られる。

**初期方位角** $\theta_{gc}$（既存 `calculate_bearing` と同一）:

$$\theta_{gc} = \mathrm{atan2}\!\bigl(\sin(\lambda_2 - \lambda_1)\cos\varphi_2,\; \cos\varphi_1\sin\varphi_2 - \sin\varphi_1\cos\varphi_2\cos(\lambda_2-\lambda_1)\bigr)$$

**到達方位角** $\theta_{gc,2}$（終点での接線方向）:

$$\theta_{gc,2} = \mathrm{atan2}\!\bigl(\sin(\lambda_2 - \lambda_1)\cos\varphi_1,\; -\cos\varphi_2\sin\varphi_1 + \sin\varphi_2\cos\varphi_1\cos(\lambda_2-\lambda_1)\bigr)$$

$\theta_{gc,2}$ を 180° 加えた値が「後方方位角」となる。

### 2.2 等角航路（Rhumb Line / Loxodrome）

等角航路は地球表面上で常に一定の方位角（コンパス方向）を保つ経路である。Mercator 図法の平面地図では直線として描かれるため、伝統的な航法（コンパスのみで航行）に用いられた。

#### 等角航路方位角

メルカトル投影の等角特性から：

$$\psi_i = \ln\!\left(\tan\!\left(\frac{\pi}{4} + \frac{\varphi_i}{2}\right)\right)$$

これを **等長緯度（Isometric Latitude）** と呼ぶ。

$$\Delta\psi = \psi_2 - \psi_1$$

$$\Delta\lambda = \lambda_2 - \lambda_1 \quad \text{（経度差、$[-\pi, \pi]$ に正規化）}$$

等角航路の方位角（度）:

$$\theta_{rhumb} = \mathrm{atan2}(\Delta\lambda,\; \Delta\psi)$$

- $\Delta\psi \approx 0$（同一緯度の場合）: $\theta = 90°$（$\Delta\lambda > 0$）または $270°$（$\Delta\lambda < 0$）
- 同一経線（$\Delta\lambda = 0$）: $\theta = 0°$ または $180°$

#### 等角航路距離

$$d_{rhumb} = \begin{cases} R \cdot \dfrac{\Delta\varphi}{\cos\theta} & \text{if } \cos\theta \neq 0 \text{（等緯度線以外）} \\[10pt] R \cdot \cos\varphi \cdot |\Delta\lambda| & \text{if } \Delta\psi \approx 0 \text{（等緯度線）} \end{cases}$$

ただし $R$ は平均地球半径（`EARTH_RADIUS_KM = 6371.0` km）、$\Delta\varphi = \varphi_2 - \varphi_1$。

等緯度線の判定閾値: $|\Delta\psi| < 10^{-10}$

#### 等角航路の中間点

等角方位角は一定なので、距離 $d$ を比率 $t \in [0,1]$ で分割した点の緯度 $\varphi_m$ は:

$$\varphi_m = \varphi_1 + t \cdot \Delta\varphi$$

経度 $\lambda_m$:

$$\lambda_m = \begin{cases} \lambda_1 + \Delta\lambda \cdot t & \text{（等緯度線の場合）} \\[6pt] \lambda_1 + \Delta\lambda \cdot \dfrac{\ln(\tan(\pi/4 + \varphi_m/2)) - \psi_1}{\Delta\psi} & \text{（それ以外）} \end{cases}$$

#### 経度折り返し処理

$\Delta\lambda$ が $\pm\pi$ を超える場合（国際日付変更線をまたぐルート）、最短方向への折り返し処理が必要:

$$\Delta\lambda' = \begin{cases} \Delta\lambda + 2\pi & \text{if } \Delta\lambda < -\pi \\ \Delta\lambda - 2\pi & \text{if } \Delta\lambda > \pi \\ \Delta\lambda & \text{それ以外} \end{cases}$$

### 2.3 距離差の目安

長距離になるほど等角航路の距離超過率（overhead）が増大する。

| ルート | 大圏距離 | 等角距離 | 超過 |
|---|---|---|---|
| 東京 ↔ ロサンゼルス | 8,815 km | 9,153 km | +3.8% |
| 東京 ↔ ロンドン | 9,560 km | 11,888 km | +24.4% |
| ニューヨーク ↔ マドリード | 5,760 km | 6,224 km | +8.1% |

高緯度かつ東西方向のルートで差が最大化される。1,000km 未満のルートでは差は通常 1% 未満。

---

## 3. アーキテクチャ

```
geo_core (no_std)
├── constants.rs     ← 既存（変更なし）
├── vincenty.rs      ← F04 実装済み
├── calculator.rs    ← 既存（変更なし）
├── rhumb.rs         ← 等角航路計算（新規）
├── path.rs          ← great_circle_path, rhumb_path 追加
└── lib.rs           ← PathType enum, rhumb モジュール公開

geo_wasm
└── lib.rs           ← rhumb_distance, rhumb_bearing,
                        great_circle_path, rhumb_path バインディング追加

frontend
├── components/
│   ├── RouteTypeSelector.svelte  ← 新規
│   ├── RouteStatsPanel.svelte    ← 統計表示（新規 or 既存拡張）
│   └── MapEditor.svelte          ← 両ルート描画ロジック追加
└── lib/
    └── geo.ts                    ← WASM ラッパー追加
```

---

## 4. データモデル

### 4.1 `PathType` enum（geo_core）

```rust
/// 経路種別
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PathType {
    /// 大圏航路（最短距離・Haversine/Vincenty）
    GreatCircle,
    /// 等角航路（一定方位・Rhumb Line）
    RhumbLine,
}
```

### 4.2 `RhumbResult` 構造体（geo_core）

```rust
/// 等角航路計算結果
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RhumbResult {
    /// 等角方位角（度、真北=0、時計回り、0〜360）
    pub bearing_deg: f64,
    /// 等角距離（km）
    pub distance_km: f64,
}
```

### 4.3 `RouteComparisonResult` 構造体（geo_core / WASM 公開用）

```rust
/// 大圏 vs 等角 比較結果
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RouteComparisonResult {
    /// 大圏距離（km）
    pub great_circle_km: f64,
    /// 大圏初期方位角（度）
    pub gc_initial_bearing_deg: f64,
    /// 大圏到達方位角（度）
    pub gc_final_bearing_deg: f64,
    /// 等角距離（km）
    pub rhumb_km: f64,
    /// 等角方位角（度、全区間一定）
    pub rhumb_bearing_deg: f64,
    /// 大圏に対する等角の超過距離（km）
    pub distance_overhead_km: f64,
    /// 超過率（%）
    pub overhead_percent: f64,
}
```

### 4.4 TypeScript 型定義

```typescript
export type PathType = 'GreatCircle' | 'RhumbLine';
export type ViewMode = 'single' | 'compare';

export interface RouteComparisonResult {
  great_circle_km: number;
  gc_initial_bearing_deg: number;
  gc_final_bearing_deg: number;
  rhumb_km: number;
  rhumb_bearing_deg: number;
  distance_overhead_km: number;
  overhead_percent: number;
}

export interface Coordinate {
  latitude: number;
  longitude: number;
}
```

---

## 5. API 設計（backend REST）

### 5.1 等角航路情報取得

```
GET /api/rhumb?lat1={f64}&lon1={f64}&lat2={f64}&lon2={f64}
```

**レスポンス**:

```json
{
  "bearing_deg": 292.4,
  "distance_km": 9153.2
}
```

### 5.2 大圏 vs 等角 比較

```
GET /api/routes/compare?lat1={f64}&lon1={f64}&lat2={f64}&lon2={f64}&method={haversine|vincenty}
```

**レスポンス**:

```json
{
  "great_circle_km": 8815.1,
  "gc_initial_bearing_deg": 34.5,
  "gc_final_bearing_deg": 127.3,
  "rhumb_km": 9153.2,
  "rhumb_bearing_deg": 292.4,
  "distance_overhead_km": 338.1,
  "overhead_percent": 3.83
}
```

### 5.3 ルート保存時の PathType 対応

```
POST /api/routes
Content-Type: application/json

{
  "name": "東京→ロンドン比較",
  "coordinates": [...],
  "path_type": "GreatCircle",
  "metadata": {
    "comparison": { ... }
  }
}
```

---

## 6. WASM API 設計（geo_wasm）

### 6.1 `rhumb_distance`

```typescript
/**
 * 2点間の等角航路距離と方位角を計算する
 */
export function rhumb_distance(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): RhumbResult;

interface RhumbResult {
  bearing_deg: number;
  distance_km: number;
}
```

### 6.2 `rhumb_bearing`

```typescript
/**
 * 2点間の等角方位角を計算する（単独）
 */
export function rhumb_bearing(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): number;
```

### 6.3 `great_circle_path`

```typescript
/**
 * 大圏航路を可視化用の中間点列に分割する
 * @param lat1 始点緯度
 * @param lon1 始点経度
 * @param lat2 終点緯度
 * @param lon2 終点経度
 * @param num_segments セグメント数（デフォルト: ceil(距離km/111)、約1°間隔）
 * @returns Coordinate 配列のJSON文字列
 */
export function great_circle_path(
  lat1: number, lon1: number,
  lat2: number, lon2: number,
  num_segments: number
): string;
```

実装メモ: 既存の `divide_path` を利用し、`num_segments + 1` 点の座標配列を返す。Vincenty が利用可能な場合は `vincenty_divide_path` を使用する。

### 6.4 `rhumb_path`

```typescript
/**
 * 等角航路を可視化用の中間点列に分割する
 * 経度折り返しを正しく処理するため、均等分割で中間点を生成する
 * @param num_segments セグメント数（デフォルト: ceil(距離km/111)）
 * @returns Coordinate 配列のJSON文字列
 */
export function rhumb_path(
  lat1: number, lon1: number,
  lat2: number, lon2: number,
  num_segments: number
): string;
```

### 6.5 `compare_routes`

```typescript
/**
 * 大圏 vs 等角の包括的比較を返す
 */
export function compare_routes(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): RouteComparisonResult;
```

### WASM ビルド後の確認事項

- `frontend/src/lib/wasm/geo_wasm.d.ts` に上記関数が正しく出力されること
- `serde_wasm_bindgen::to_value()` で `RouteComparisonResult` が JS オブジェクトに変換されること

---

## 7. フロントエンド設計

### 7.1 `RouteTypeSelector.svelte`（新規コンポーネント）

```svelte
<script lang="ts">
  import type { PathType, ViewMode } from '$lib/geo';

  interface Props {
    viewMode: ViewMode;
    selectedPathType: PathType;
    onViewModeChange: (mode: ViewMode) => void;
    onPathTypeChange: (type: PathType) => void;
  }

  let { viewMode, selectedPathType, onViewModeChange, onPathTypeChange }: Props = $props();
</script>

<div class="route-type-selector" role="group" aria-label="経路種別選択">
  <fieldset>
    <legend>表示モード</legend>
    <label>
      <input
        type="radio"
        name="viewMode"
        value="single"
        checked={viewMode === 'single'}
        onchange={() => onViewModeChange('single')}
      />
      単一ルート
    </label>
    <label>
      <input
        type="radio"
        name="viewMode"
        value="compare"
        checked={viewMode === 'compare'}
        onchange={() => onViewModeChange('compare')}
      />
      大圏 vs 等角 比較
    </label>
  </fieldset>

  {#if viewMode === 'single'}
    <fieldset>
      <legend>経路種別</legend>
      <label>
        <input
          type="radio"
          name="pathType"
          value="GreatCircle"
          checked={selectedPathType === 'GreatCircle'}
          onchange={() => onPathTypeChange('GreatCircle')}
        />
        大圏航路（最短距離）
      </label>
      <label>
        <input
          type="radio"
          name="pathType"
          value="RhumbLine"
          checked={selectedPathType === 'RhumbLine'}
          onchange={() => onPathTypeChange('RhumbLine')}
        />
        等角航路（一定方位）
      </label>
    </fieldset>
  {/if}
</div>
```

### 7.2 `RouteStatsPanel.svelte`（比較統計パネル）

```svelte
<script lang="ts">
  import type { RouteComparisonResult } from '$lib/geo';

  interface Props {
    comparison: RouteComparisonResult | null;
  }

  let { comparison }: Props = $props();

  // 1000km超で視覚的強調
  const isSignificant = $derived(
    comparison != null && comparison.distance_overhead_km > 50
  );
</script>

{#if comparison}
  <div class="stats-panel" class:significant={isSignificant}>
    <h3>大圏 vs 等角 比較</h3>
    <table>
      <thead>
        <tr>
          <th>項目</th>
          <th class="gc-color">大圏航路</th>
          <th class="rhumb-color">等角航路</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <td>距離</td>
          <td>{comparison.great_circle_km.toFixed(1)} km</td>
          <td>{comparison.rhumb_km.toFixed(1)} km</td>
        </tr>
        <tr>
          <td>初期方位角</td>
          <td>{formatBearing(comparison.gc_initial_bearing_deg)}</td>
          <td>{formatBearing(comparison.rhumb_bearing_deg)}（一定）</td>
        </tr>
        <tr>
          <td>到達方位角</td>
          <td>{formatBearing(comparison.gc_final_bearing_deg)}</td>
          <td>同上</td>
        </tr>
      </tbody>
    </table>

    <div class="overhead" class:highlight={isSignificant}>
      <span>等角航路の超過</span>
      <strong>+{comparison.distance_overhead_km.toFixed(1)} km</strong>
      <span class="percent">（+{comparison.overhead_percent.toFixed(2)}%）</span>
    </div>

    {#if isSignificant}
      <p class="note">
        このルートでは大圏航路が等角航路より
        <strong>{comparison.distance_overhead_km.toFixed(0)} km</strong>
        短くなります。
      </p>
    {/if}
  </div>
{/if}
```

### 7.3 `MapEditor.svelte` の両ルート描画

```typescript
// MapEditor.svelte の <script lang="ts"> ブロック内

let gcPolyline: L.Polyline | null = null;
let rhumbPolyline: L.Polyline | null = null;

// 大圏: 青 (#2563EB)、等角: オレンジ (#EA580C)
const GC_COLOR = '#2563EB';
const RHUMB_COLOR = '#EA580C';

async function drawComparisonRoutes(
  p1: Coordinate,
  p2: Coordinate
): Promise<void> {
  // 既存の折れ線を除去
  gcPolyline?.remove();
  rhumbPolyline?.remove();

  const distKm = wasmModule.calculate_distance(p1.latitude, p1.longitude, p2.latitude, p2.longitude);
  const numSegments = Math.max(20, Math.ceil(distKm / 111));

  // 大圏パス
  const gcCoordsJson = wasmModule.great_circle_path(
    p1.latitude, p1.longitude,
    p2.latitude, p2.longitude,
    numSegments
  );
  const gcCoords: Coordinate[] = JSON.parse(gcCoordsJson);
  gcPolyline = L.polyline(
    gcCoords.map(c => [c.latitude, c.longitude]),
    { color: GC_COLOR, weight: 3, opacity: 0.9, dashArray: undefined }
  ).addTo(map);

  // 等角パス（経度折り返し対応済み）
  const rhumbCoordsJson = wasmModule.rhumb_path(
    p1.latitude, p1.longitude,
    p2.latitude, p2.longitude,
    numSegments
  );
  const rhumbCoords: Coordinate[] = JSON.parse(rhumbCoordsJson);
  rhumbPolyline = L.polyline(
    rhumbCoords.map(c => [c.latitude, c.longitude]),
    { color: RHUMB_COLOR, weight: 3, opacity: 0.9, dashArray: '8, 4' }
  ).addTo(map);

  // 凡例を表示
  showLegend({ gc: GC_COLOR, rhumb: RHUMB_COLOR });
}
```

凡例（CSS で地図の右下に固定配置）:

```html
<div class="map-legend">
  <div class="legend-item">
    <span class="line" style="border-color: #2563EB;"></span>
    大圏航路（最短）
  </div>
  <div class="legend-item">
    <span class="line dashed" style="border-color: #EA580C;"></span>
    等角航路（一定方位）
  </div>
</div>
```

### 7.4 1,000km 超での視覚的強調

`RouteStatsPanel` の `isSignificant` に加え、MapEditor でも差異が大きい場合にアニメーションを追加:

- 距離超過が 100km 超: 等角航路の線を点滅（CSS `animation: blink 1s`）
- ポップアップで「大圏選択で XX km 節約できます」と表示

### 7.5 状態管理（`routeStore.svelte.ts`）

```typescript
let viewMode = $state<ViewMode>('single');
let pathType = $state<PathType>('GreatCircle');
let comparisonResult = $state<RouteComparisonResult | null>(null);

export const routeStore = {
  get viewMode() { return viewMode; },
  get pathType() { return pathType; },
  get comparisonResult() { return comparisonResult; },
  setViewMode(m: ViewMode) { viewMode = m; },
  setPathType(t: PathType) { pathType = t; },
  async updateComparison(p1: Coordinate, p2: Coordinate) {
    comparisonResult = await wasm.compare_routes(
      p1.latitude, p1.longitude,
      p2.latitude, p2.longitude
    );
  }
};
```

---

## 8. 実装ステップ

### Step 1: `geo_core/src/rhumb.rs` の新規作成

```rust
//! 等角航路（Rhumb Line / Loxodrome）計算
//!
//! メルカトル等長緯度を使用して一定方位の経路を計算する。

use libm::{atan2, cos, fabs, log, sin, tan};
use core::f64::consts::PI;
use crate::constants::EARTH_RADIUS_KM;
use crate::coordinate::Coordinate;

/// 等長緯度（Isometric Latitude）を計算する
///
/// ψ = ln(tan(π/4 + φ/2))
#[inline]
fn isometric_lat(lat_rad: f64) -> f64 {
    log(tan(PI / 4.0 + lat_rad / 2.0))
}

/// 2点間の等角方位角を計算する（度、0〜360）
pub fn rhumb_bearing(start: &Coordinate, end: &Coordinate) -> f64 { ... }

/// 2点間の等角距離を計算する（km）
pub fn rhumb_distance(start: &Coordinate, end: &Coordinate) -> f64 { ... }

/// 始点から等角方位・距離で終点を計算する
pub fn rhumb_destination(
    start: &Coordinate,
    bearing_deg: f64,
    distance_km: f64,
) -> Coordinate { ... }

/// 等角航路上の中間点列を生成する
pub fn rhumb_path(
    start: &Coordinate,
    end: &Coordinate,
    num_segments: usize,
) -> alloc::vec::Vec<Coordinate> { ... }
```

`libm::log` は自然対数 `ln` に相当することを確認済み。

### Step 2: `PathType` と `RouteComparisonResult` を `lib.rs` に追加

### Step 3: `path.rs` に大圏パス生成関数を追加

既存の `divide_path` を `great_circle_path` として再エクスポートするか、セグメント数を引数にとる新バリアントを追加する。

### Step 4: geo_wasm バインディング

`crates/geo_wasm/src/lib.rs` に以下の #[wasm_bindgen] 関数を追加:
- `rhumb_distance(lat1, lon1, lat2, lon2) -> JsValue`
- `rhumb_bearing(lat1, lon1, lat2, lon2) -> f64`
- `great_circle_path(lat1, lon1, lat2, lon2, num_segments) -> String`
- `rhumb_path(lat1, lon1, lat2, lon2, num_segments) -> String`
- `compare_routes(lat1, lon1, lat2, lon2) -> JsValue`

### Step 5: フロントエンド実装

1. `RouteTypeSelector.svelte` 新規作成
2. `RouteStatsPanel.svelte` 新規作成（または既存 CoordinateList に統合）
3. `MapEditor.svelte` に両ルート描画ロジック追加
4. `routeStore.svelte.ts` に `viewMode`・`pathType`・`comparisonResult` 追加
5. 凡例 CSS の実装

---

## 9. テスト計画

### 9.1 geo_core 単体テスト（`rhumb.rs`）

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate::Coordinate;

    #[test]
    fn test_rhumb_bearing_due_east() {
        // 同一緯度・東向き = 90°
        let p1 = Coordinate::new(51.0, 0.0);
        let p2 = Coordinate::new(51.0, 10.0);
        let b = rhumb_bearing(&p1, &p2);
        assert!((b - 90.0).abs() < 0.001);
    }

    #[test]
    fn test_rhumb_bearing_due_north() {
        // 同一経度・北向き = 0°（または360°）
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(10.0, 0.0);
        let b = rhumb_bearing(&p1, &p2);
        assert!(b.abs() < 0.001 || (b - 360.0).abs() < 0.001);
    }

    #[test]
    fn test_rhumb_distance_equatorial() {
        // 赤道上1度 ≈ 111.195km（等角 = 大圏）
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(0.0, 1.0);
        let d = rhumb_distance(&p1, &p2);
        assert!((d - 111.195).abs() < 0.01);
    }

    #[test]
    fn test_rhumb_distance_longer_than_great_circle() {
        // 長距離では等角 > 大圏
        let tokyo = Coordinate::new(35.6762, 139.6503);
        let london = Coordinate::new(51.5074, -0.1278);
        let rhumb = rhumb_distance(&tokyo, &london);
        let gc = crate::calculator::calculate_distance(&tokyo, &london);
        assert!(rhumb > gc);
    }

    #[test]
    fn test_rhumb_destination_roundtrip() {
        // rhumb_destination → rhumb_distance でラウンドトリップ確認
        let start = Coordinate::new(35.0, 139.0);
        let dest = rhumb_destination(&start, 45.0, 500.0);
        let d = rhumb_distance(&start, &dest);
        assert!((d - 500.0).abs() < 0.01);
    }

    #[test]
    fn test_rhumb_path_num_points() {
        // rhumb_path が num_segments + 1 点を返す
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(10.0, 10.0);
        let path = rhumb_path(&p1, &p2, 10);
        assert_eq!(path.len(), 11);
    }

    #[test]
    fn test_rhumb_international_date_line() {
        // 国際日付変更線をまたぐルートの経度折り返し
        let p1 = Coordinate::new(35.0, 170.0);
        let p2 = Coordinate::new(35.0, -170.0);
        let path = rhumb_path(&p1, &p2, 4);
        // すべての経度が -180〜180 の範囲内
        for coord in &path {
            assert!(coord.longitude >= -180.0 && coord.longitude <= 180.0);
        }
    }
}
```

### 9.2 統合テスト：既知値との照合

| ルート | 期待等角距離 | 期待方位角 |
|---|---|---|
| 東京 ↔ ロサンゼルス | ~9,153 km | ~292° |
| 北極点方向（真北） | 任意緯度差 × 111.195 | 0° |
| 赤道東向き 10° | 1,111.95 km | 90° |

### 9.3 WASM テスト

```rust
#[wasm_bindgen_test]
fn test_compare_routes_returns_valid_object() {
    // 東京 ↔ ロンドン: 等角 > 大圏
    let result = compare_routes(35.6762, 139.6503, 51.5074, -0.1278);
    assert!(!result.is_null());
    // JS側でプロパティ確認
}
```

---

## 10. 技術的リスク

### リスク 1: `libm::log` の精度

**問題**: 等長緯度の計算 `log(tan(π/4 + φ/2))` は極点付近（$\varphi \to \pm 90°$）で発散する。
**対策**: 緯度を $[-89.9°, 89.9°]$ にクランプして計算する。極点自体をルートに含む用途は想定しない。

### リスク 2: Mercator 図法での大圏曲線の分割数

**問題**: 分割数が少なすぎると、地図上の大圏が折れ線として不自然に見える。
**対策**: 最低 20 セグメント、1°≈111km ごとに 1 セグメントとする `max(20, ceil(distance_km / 111))` の計算式を採用。10,000km のルートでは約 90 セグメントとなり視覚的に十分滑らか。

### リスク 3: 経度折り返し（国際日付変更線）

**問題**: Leaflet の `L.polyline` は $[-180, 180]$ の経度を仮定しており、折り返し処理をしないと直線が地図を横断してしまう。
**対策**: `rhumb_path` の実装で $\Delta\lambda$ を $[-\pi, \pi]$ に正規化する。Leaflet の `L.polyline` は `noWrap: false`（デフォルト）でタイル境界での折り返しを処理できるが、点列自体の経度が正しくない場合は Leaflet 側での対処が難しい。WASM 側で正規化を確実に行う。

### リスク 4: F04 未実装時の依存

**問題**: 本機能は F04（Vincenty）を依存として宣言しているが、F04 未実装のまま先に実装する場合がある。
**対策**: `compare_routes` および `great_circle_path` では、F04 が実装済みの場合は Vincenty を、未実装の場合は Haversine を使用する条件コンパイルフラグ（`#[cfg(feature = "vincenty")]`）を使う設計とする。ただし F04 を先に実装するのが推奨順序。

### リスク 5: 超長距離ルートでのパフォーマンス

**問題**: 分割数が多い場合（100 セグメント超）、WASM → JS への JSON 転送コストが増大する。
**対策**: JSON 文字列として返す際に `serde_json` の compact モードを使用（デフォルト）。100 点の Coordinate 配列は約 3KB 程度であり、許容範囲内。必要に応じて分割数の上限を設ける（例: 最大 200 セグメント）。
