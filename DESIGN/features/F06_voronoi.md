# F06: ボロノイ分割（Voronoi Diagram）

> **カテゴリ**: 計算エンジン強化
> **優先度**: Low
> **依存**: なし（geo_core 単体で完結）
> **推奨フェーズ**: Phase 5a

---

## 1. 概要

**ボロノイ図**は平面（または球面）上の点集合（母点; site）に対して、「各点に最も近い母点の領域」を分割した図である。地理的用途として、最寄り施設の担当エリア算定・天候観測点の影響圏可視化・地域メッシュ生成などに広く活用される。

本機能では以下を実装する。

1. `geo_core` に Fortune's sweep line アルゴリズムによるボロノイ図計算を実装（`no_std` 対応）
2. ドロネー三角形分割（ボロノイ図の双対グラフ）も同時生成
3. 広域（100km 超）の場合は正距円筒図法で投影してから計算し、逆投影で戻す
4. `geo_wasm` 経由で JS に公開
5. Leaflet SVG overlay を使用した `VoronoiOverlay.svelte` でポリゴン描画

---

## 2. 数学的背景

### 2.1 ボロノイ図の定義

母点の集合 $P = \{p_1, p_2, \ldots, p_n\}$ に対し、点 $x$ のボロノイ領域（Voronoi cell）$V(p_i)$ は:

$$V(p_i) = \{x \in \mathbb{R}^2 \mid d(x, p_i) \leq d(x, p_j) \text{ for all } j \neq i\}$$

任意の2母点 $p_i$, $p_j$ の垂直二等分線がボロノイ辺を形成し、3母点以上の垂直二等分線の交点がボロノイ頂点（**circumcenter**; 外心）となる。

### 2.2 Fortune's Sweep Line アルゴリズム

Fortune (1987) のアルゴリズムは $O(n \log n)$ の時間計算量・$O(n)$ の空間計算量でボロノイ図を生成する。

#### 基本概念

- **走査線（sweep line）**: $y$ 軸方向に上から下（または下から上）へ移動する水平線
- **放物線（parabola）**: 走査線と母点から等距離の点の軌跡（ビーチライン構成要素）
- **ビーチライン（beach line）**: 走査線より上の母点から生成される放物線の下包絡線
- **サイト イベント**: 走査線が新たな母点に到達したとき
- **サークル イベント**: 3つの放物線弧が同時に消滅するとき（ボロノイ頂点の生成）

#### アルゴリズムの流れ

```
1. イベントキューを優先度付きキューで初期化
   - 全母点をサイトイベントとして追加（y座標降順）

2. ビーチラインを平衡二分探索木（BST）で管理

3. イベントキューが空になるまで繰り返す:
   a. サイトイベント処理:
      - ビーチラインに新しい放物線弧を挿入
      - 隣接する弧の交点（BreakPoint）を更新
      - サークルイベントの検出と追加

   b. サークルイベント処理:
      - 3弧の交点（ボロノイ頂点）を記録
      - 中間の弧をビーチラインから削除
      - 新しいサークルイベントを検出

4. ビーチライン上の残余BreakPointからハーフエッジを完結させる

5. バウンディングボックスでセルをクリップ
```

#### データ構造

```
イベントキュー: BinaryHeap（y座標でソート）
ビーチライン:   平衡BST（弧の x 座標区間で管理）
ハーフエッジ:   DCEL（Doubly Connected Edge List）
```

### 2.3 ドロネー三角形分割（Delaunay Triangulation）

ドロネー三角形分割はボロノイ図の**双対グラフ**であり、母点を頂点として各ボロノイ辺に対応する辺で接続した三角形メッシュである。

**特性（ドロネー条件）**: 任意の三角形の外接円内に他の母点が含まれない。

ボロノイ頂点（外心）を求める際に外接円を計算しているため、ドロネー三角形分割はボロノイ生成と同時に得られる。

#### 外心（Circumcenter）の計算

3点 $A$、$B$、$C$ の外心 $O = (O_x, O_y)$:

$$D = 2\bigl[A_x(B_y - C_y) + B_x(C_y - A_y) + C_x(A_y - B_y)\bigr]$$

$$O_x = \frac{(A_x^2 + A_y^2)(B_y - C_y) + (B_x^2 + B_y^2)(C_y - A_y) + (C_x^2 + C_y^2)(A_y - B_y)}{D}$$

$$O_y = \frac{(A_x^2 + A_y^2)(C_x - B_x) + (B_x^2 + B_y^2)(A_x - C_x) + (C_x^2 + C_y^2)(B_x - A_x)}{D}$$

$D = 0$ の場合、3点は同一直線上にあり外接円が存在しない（縮退）。

### 2.4 地理座標への適用

ボロノイ図は本来ユークリッド空間（平面）の概念である。地理座標（緯度・経度）はユークリッド空間ではないため、以下の近似戦略を採用する。

#### 小領域（<100km）: 平面直接近似

緯度経度を（x, y）としてそのままユークリッド距離で計算する。赤道付近では誤差が小さいが、高緯度では経度方向の縮小（$\cos\varphi$ 係数）が無視される。

**適用条件**: バウンディングボックスの最大辺が 100km 未満かつ緯度 60° 以下。

#### 大領域（≥100km）: 正距円筒図法（Equirectangular）投影

$$x = R \cos\varphi_0 \cdot \lambda, \quad y = R \cdot \varphi$$

- $\varphi_0$: バウンディングボックスの中央緯度（標準緯線）
- $R$: 地球半径（`EARTH_RADIUS_KM`）

投影後にボロノイ計算を実施し、頂点座標を逆投影（$\lambda = x / (R\cos\varphi_0)$、$\varphi = y / R$）で戻す。

#### 球面ボロノイの正確な実装（参考）

球面ボロノイ図を正確に求めるには Fortune's アルゴリズムの球面版（Renka 1997 等）が必要だが、実装が大幅に複雑化するため本機能では採用しない。誤差については「技術的リスク」セクションで詳述する。

### 2.5 ボロノイセルの面積計算

多角形のセル面積はシューレース公式（Shoelace Formula）で計算する:

$$A = \frac{1}{2}\left|\sum_{i=0}^{n-1}(x_i y_{i+1} - x_{i+1} y_i)\right|$$

地理座標の単純多角形として計算し、$\text{km}^2$ に変換する（投影座標系を使用した場合はそのまま）。

---

## 3. アーキテクチャ

```
geo_core (no_std)
├── constants.rs        ← 既存（変更なし）
├── voronoi/
│   ├── mod.rs          ← VoronoiDiagram, VoronoiCell, VoronoiEdge（新規）
│   ├── fortune.rs      ← Fortune's アルゴリズム実装（新規）
│   ├── delaunay.rs     ← ドロネー三角形分割（新規）
│   └── projection.rs   ← 地理座標投影変換（新規）
└── lib.rs              ← voronoi モジュール公開

geo_wasm
└── lib.rs              ← compute_voronoi バインディング追加

frontend
├── components/
│   ├── VoronoiOverlay.svelte  ← Leaflet SVG overlay（新規）
│   └── MapEditor.svelte       ← VoronoiOverlay 統合
└── lib/
    └── geo.ts                 ← WASM ラッパー追加
```

---

## 4. データモデル

### 4.1 `VoronoiDiagram`（geo_core）

```rust
/// ボロノイ図の計算結果
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VoronoiDiagram {
    /// ボロノイセルのリスト（母点ごとに1つ）
    pub cells: alloc::vec::Vec<VoronoiCell>,
    /// ボロノイ辺のリスト
    pub edges: alloc::vec::Vec<VoronoiEdge>,
    /// ドロネー三角形分割
    pub delaunay: DelaunayTriangulation,
    /// 使用した投影方式
    pub projection: ProjectionType,
}

/// ボロノイセル（1つの母点の支配領域）
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VoronoiCell {
    /// セルのインデックス（入力 Coordinate の添字と対応）
    pub site_index: usize,
    /// 母点座標（地理座標）
    pub site: crate::coordinate::Coordinate,
    /// セルの頂点列（地理座標、時計回りまたは反時計回り順）
    pub vertices: alloc::vec::Vec<crate::coordinate::Coordinate>,
    /// セル面積（km²、近似値）
    pub area_km2: f64,
    /// バウンディングボックスでクリップ済みか
    pub is_clipped: bool,
}

/// ボロノイ辺
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VoronoiEdge {
    /// 辺の始点（地理座標）
    pub start: crate::coordinate::Coordinate,
    /// 辺の終点（地理座標）
    pub end: crate::coordinate::Coordinate,
    /// 左側セルのインデックス
    pub left_cell: usize,
    /// 右側セルのインデックス
    pub right_cell: usize,
}
```

### 4.2 `DelaunayTriangulation`（geo_core）

```rust
/// ドロネー三角形分割
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DelaunayTriangulation {
    /// 三角形のリスト（頂点インデックスの3つ組）
    pub triangles: alloc::vec::Vec<[usize; 3]>,
}
```

### 4.3 `BoundingBox`（入力）

```rust
/// ボロノイ図の計算範囲
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BoundingBox {
    pub min_lat: f64,
    pub min_lon: f64,
    pub max_lat: f64,
    pub max_lon: f64,
}
```

### 4.4 `ProjectionType`

```rust
/// 投影方式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ProjectionType {
    /// 平面直接近似（<100km領域）
    FlatEarth,
    /// 正距円筒図法（≥100km領域）
    Equirectangular,
}
```

### 4.5 TypeScript 型定義

```typescript
export interface VoronoiResult {
  cells: VoronoiCell[];
  edges: VoronoiEdge[];
  delaunay: DelaunayTriangulation;
  projection: 'FlatEarth' | 'Equirectangular';
}

export interface VoronoiCell {
  site_index: number;
  site: Coordinate;
  vertices: Coordinate[];
  area_km2: number;
  is_clipped: boolean;
}

export interface VoronoiEdge {
  start: Coordinate;
  end: Coordinate;
  left_cell: number;
  right_cell: number;
}

export interface DelaunayTriangulation {
  triangles: [number, number, number][];
}

export interface BoundingBox {
  min_lat: number;
  min_lon: number;
  max_lat: number;
  max_lon: number;
}
```

---

## 5. API 設計（backend REST）

ボロノイ計算は計算量が大きいため、REST API としては「ルートの母点からボロノイを生成して保存」する用途を主とする。

### 5.1 ボロノイ計算（リアルタイム）

```
POST /api/voronoi/compute
Content-Type: application/json

{
  "coordinates": [
    { "latitude": 35.6762, "longitude": 139.6503 },
    { "latitude": 34.6937, "longitude": 135.5023 },
    ...
  ],
  "bounds": {
    "min_lat": 30.0, "min_lon": 130.0,
    "max_lat": 45.0, "max_lon": 145.0
  }
}
```

**レスポンス**: `VoronoiResult` JSON

### 5.2 バリデーション

- 母点数の下限: 3点以上（3点未満はボロノイ図が定義されない）
- 母点数の上限: 500点（計算時間の観点から、それ以上は 413 エラー）
- バウンディングボックスが地理的有効範囲内（$-90 \leq \varphi \leq 90$、$-180 \leq \lambda \leq 180$）

---

## 6. WASM API 設計（geo_wasm）

### 6.1 `compute_voronoi`

```typescript
/**
 * 与えられた座標群のボロノイ図を計算する
 * @param coords_json Coordinate配列のJSON文字列
 * @param bounds_json BoundingBox のJSON文字列
 * @returns VoronoiResult のJSON文字列、エラー時は null
 */
export function compute_voronoi(
  coords_json: string,
  bounds_json: string
): string | null;
```

Rust 実装シグネチャ:

```rust
#[wasm_bindgen]
pub fn compute_voronoi(coords_json: &str, bounds_json: &str) -> JsValue {
    let coords: Vec<Coordinate> = match serde_json::from_str(coords_json) {
        Ok(c) => c,
        Err(_) => return JsValue::NULL,
    };
    let bounds: BoundingBox = match serde_json::from_str(bounds_json) {
        Ok(b) => b,
        Err(_) => return JsValue::NULL,
    };
    if coords.len() < 3 {
        return JsValue::NULL;
    }
    match geo_core::voronoi::compute(&coords, &bounds) {
        Ok(diagram) => serde_wasm_bindgen::to_value(&diagram)
                           .unwrap_or(JsValue::NULL),
        Err(_) => JsValue::NULL,
    }
}
```

### 6.2 `compute_delaunay`

```typescript
/**
 * ドロネー三角形分割のみを計算する（ボロノイ辺不要の場合に使用）
 */
export function compute_delaunay(coords_json: string): string | null;
```

### 6.3 `voronoi_cell_area`

```typescript
/**
 * 単一セルの面積を計算する（ポリゴン頂点列から）
 * @param vertices_json Coordinate配列のJSON文字列
 * @returns 面積 (km²)
 */
export function voronoi_cell_area(vertices_json: string): number;
```

---

## 7. フロントエンド設計

### 7.1 `VoronoiOverlay.svelte`（新規コンポーネント）

Leaflet の SVG Overlay を使用してボロノイポリゴンを描画する。

```svelte
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import type L from 'leaflet';
  import type { VoronoiResult, VoronoiCell } from '$lib/geo';

  interface Props {
    map: L.Map;
    voronoiData: VoronoiResult | null;
    showDelaunay: boolean;
    onCellHover: (cell: VoronoiCell | null) => void;
  }

  let { map, voronoiData, showDelaunay, onCellHover }: Props = $props();

  // セルごとのカラーパレット（20色）
  const CELL_COLORS = [
    '#3B82F6', '#10B981', '#F59E0B', '#EF4444', '#8B5CF6',
    '#06B6D4', '#84CC16', '#F97316', '#EC4899', '#6366F1',
    '#14B8A6', '#A3E635', '#FB923C', '#E879F9', '#38BDF8',
    '#4ADE80', '#FBBF24', '#F87171', '#A78BFA', '#34D399',
  ];

  let svgLayer: L.SVGOverlay | null = null;
  let delaunayLayer: L.LayerGroup | null = null;
  let cellLayers: L.Polygon[] = [];
  let popupLayer: L.Popup | null = null;

  $effect(() => {
    if (voronoiData) {
      drawVoronoi(voronoiData);
    } else {
      clearLayers();
    }
  });

  $effect(() => {
    if (delaunayLayer) {
      if (showDelaunay) {
        delaunayLayer.addTo(map);
      } else {
        delaunayLayer.remove();
      }
    }
  });

  function drawVoronoi(data: VoronoiResult): void {
    clearLayers();
    delaunayLayer = L.layerGroup();

    // ボロノイポリゴン描画
    data.cells.forEach((cell, i) => {
      const latlngs = cell.vertices.map(v => [v.latitude, v.longitude] as L.LatLngTuple);
      if (latlngs.length < 3) return;

      const polygon = L.polygon(latlngs, {
        color: CELL_COLORS[i % CELL_COLORS.length],
        fillColor: CELL_COLORS[i % CELL_COLORS.length],
        fillOpacity: 0.25,
        weight: 1.5,
        opacity: 0.8,
      });

      // ホバーで不透明度増加 + ポップアップ
      polygon.on('mouseover', (e: L.LeafletMouseEvent) => {
        polygon.setStyle({ fillOpacity: 0.5 });
        onCellHover(cell);
        popupLayer = L.popup()
          .setLatLng(e.latlng)
          .setContent(buildCellPopup(cell))
          .openOn(map);
      });
      polygon.on('mouseout', () => {
        polygon.setStyle({ fillOpacity: 0.25 });
        onCellHover(null);
        popupLayer?.remove();
      });

      polygon.addTo(map);
      cellLayers.push(polygon);
    });

    // ドロネー三角形分割（破線）
    data.delaunay.triangles.forEach(([i0, i1, i2]) => {
      const c0 = data.cells[i0]?.site;
      const c1 = data.cells[i1]?.site;
      const c2 = data.cells[i2]?.site;
      if (!c0 || !c1 || !c2) return;

      L.polyline(
        [[c0.latitude, c0.longitude], [c1.latitude, c1.longitude],
         [c2.latitude, c2.longitude], [c0.latitude, c0.longitude]],
        { color: '#374151', weight: 1, opacity: 0.4, dashArray: '4, 4' }
      ).addTo(delaunayLayer!);
    });

    if (showDelaunay) {
      delaunayLayer.addTo(map);
    }
  }

  function buildCellPopup(cell: VoronoiCell): string {
    return `
      <div class="voronoi-popup">
        <strong>セル #${cell.site_index + 1}</strong><br>
        母点: ${cell.site.latitude.toFixed(4)}°, ${cell.site.longitude.toFixed(4)}°<br>
        面積: ${cell.area_km2.toFixed(2)} km²
        ${cell.is_clipped ? '<br><em>（境界クリップ済み）</em>' : ''}
      </div>
    `;
  }

  function clearLayers(): void {
    cellLayers.forEach(l => l.remove());
    cellLayers = [];
    delaunayLayer?.remove();
    delaunayLayer = null;
    popupLayer?.remove();
  }

  onDestroy(clearLayers);
</script>
```

### 7.2 MapEditor.svelte への統合

```svelte
<script lang="ts">
  import VoronoiOverlay from './VoronoiOverlay.svelte';
  import { wasmModule } from '$lib/geo';

  let showVoronoi = $state(false);
  let showDelaunay = $state(false);
  let voronoiData = $state<VoronoiResult | null>(null);
  let hoveredCell = $state<VoronoiCell | null>(null);
  let isComputing = $state(false);

  async function computeVoronoi(): Promise<void> {
    if (routeStore.points.length < 3) {
      alert('ボロノイ分割には3点以上の母点が必要です。');
      return;
    }
    isComputing = true;
    try {
      const bounds = computeBounds(routeStore.points);
      const coordsJson = JSON.stringify(routeStore.points);
      const boundsJson = JSON.stringify(bounds);
      const result = wasmModule.compute_voronoi(coordsJson, boundsJson);
      voronoiData = result ? JSON.parse(result) : null;
    } finally {
      isComputing = false;
    }
  }

  function computeBounds(points: Coordinate[]): BoundingBox {
    const lats = points.map(p => p.latitude);
    const lons = points.map(p => p.longitude);
    const pad = 0.5; // 0.5度のパディング
    return {
      min_lat: Math.min(...lats) - pad,
      max_lat: Math.max(...lats) + pad,
      min_lon: Math.min(...lons) - pad,
      max_lon: Math.max(...lons) + pad,
    };
  }
</script>

<!-- ボロノイ切り替えボタン -->
<div class="voronoi-controls">
  <button
    onclick={() => { showVoronoi = !showVoronoi; if (showVoronoi) computeVoronoi(); }}
    class:active={showVoronoi}
    disabled={isComputing}
  >
    {isComputing ? '計算中...' : 'ボロノイ分割'}
  </button>

  {#if showVoronoi}
    <label>
      <input type="checkbox" bind:checked={showDelaunay} />
      ドロネー三角形
    </label>
  {/if}
</div>

<!-- ホバー中のセル情報 -->
{#if hoveredCell}
  <div class="cell-info-tooltip">
    面積: {hoveredCell.area_km2.toFixed(2)} km²
  </div>
{/if}

<!-- VoronoiOverlay コンポーネント -->
{#if map && showVoronoi}
  <VoronoiOverlay
    {map}
    voronoiData={voronoiData}
    {showDelaunay}
    onCellHover={(cell) => { hoveredCell = cell; }}
  />
{/if}
```

### 7.3 カラーパレットとスタイル

各セルに割り当てるカラーパレット（20色）は、隣接セルが同色にならないよう **4色定理**に基づく貪欲法で割り当てる（実用的には単純なインデックスの剰余でも視覚上問題ない）。

```css
/* VoronoiOverlay.svelte の <style> */
.voronoi-popup {
  font-size: 12px;
  line-height: 1.5;
}

/* MapEditor の切り替えボタン */
.voronoi-controls {
  position: absolute;
  top: 80px;
  right: 10px;
  z-index: 1000;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.voronoi-controls button.active {
  background-color: #3B82F6;
  color: white;
}
```

---

## 8. 実装ステップ

### Step 1: `geo_core/src/voronoi/` ディレクトリ構成の作成

```
crates/geo_core/src/voronoi/
├── mod.rs          — 公開 API と型定義
├── fortune.rs      — Fortune's アルゴリズム（平面）
├── delaunay.rs     — ドロネー三角形分割
└── projection.rs   — 投影変換ユーティリティ
```

### Step 2: `projection.rs` の実装（最も単純）

```rust
//! 地理座標 ↔ 平面座標の投影変換

use crate::coordinate::Coordinate;

/// 正距円筒図法で地理座標を平面座標に変換する
pub fn to_equirectangular(coord: &Coordinate, center_lat_rad: f64, r_km: f64) -> (f64, f64) {
    let lat_rad = Coordinate::to_radians(coord.latitude);
    let lon_rad = Coordinate::to_radians(coord.longitude);
    let x = r_km * libm::cos(center_lat_rad) * lon_rad;
    let y = r_km * lat_rad;
    (x, y)
}

/// 正距円筒図法の平面座標を地理座標に逆変換する
pub fn from_equirectangular(x: f64, y: f64, center_lat_rad: f64, r_km: f64) -> Coordinate {
    let lat = Coordinate::to_degrees(y / r_km);
    let lon = Coordinate::to_degrees(x / (r_km * libm::cos(center_lat_rad)));
    Coordinate::new(lat, lon)
}

/// バウンディングボックスの対角線距離（km）を計算して投影方式を決定する
pub fn choose_projection(bounds: &crate::voronoi::BoundingBox) -> super::ProjectionType {
    use crate::constants::EARTH_RADIUS_KM;
    let lat_diff = (bounds.max_lat - bounds.min_lat).abs();
    let lon_diff = (bounds.max_lon - bounds.min_lon).abs();
    let approx_km = libm::sqrt(
        (lat_diff * 111.0) * (lat_diff * 111.0)
        + (lon_diff * 111.0 * libm::cos(Coordinate::to_radians(
            (bounds.min_lat + bounds.max_lat) / 2.0
          ))) * (lon_diff * 111.0 * libm::cos(Coordinate::to_radians(
            (bounds.min_lat + bounds.max_lat) / 2.0
          )))
    );
    if approx_km < 100.0 {
        super::ProjectionType::FlatEarth
    } else {
        super::ProjectionType::Equirectangular
    }
}
```

### Step 3: `fortune.rs` の実装

Fortune's アルゴリズムは約 400〜500 行の実装となる。`no_std` 環境での実装には以下の `alloc` 型を使用する:

- `alloc::vec::Vec` — 座標・辺・セルの格納
- `alloc::collections::BinaryHeap` — イベントキュー（`core::cmp::Reverse` で最小ヒープ化）
- `alloc::collections::BTreeMap` — ビーチライン（キー: x座標、値: 弧のインデックス）

`std::collections::HashMap` は `no_std` 非対応のため `BTreeMap` を代替として使用する（計算量は $O(\log n)$ だが実用的に問題なし）。

**主要な内部型:**

```rust
/// ビーチライン上の弧
struct Arc {
    site_idx: usize,
    left_breakpoint: Option<usize>,  // 左の BreakPoint インデックス
    right_breakpoint: Option<usize>,
    circle_event: Option<usize>,     // 対応する CircleEvent インデックス
}

/// イベント
enum Event {
    Site { y: f64, site_idx: usize },
    Circle { y: f64, x: f64, arc_idx: usize, center: (f64, f64) },
}
```

### Step 4: `delaunay.rs` の実装

ボロノイ図生成の副産物としてドロネー三角形分割を得る。各サークルイベント処理時に外接三角形の3頂点インデックスを `triangles` に追加する。

### Step 5: `voronoi/mod.rs` で公開 API をまとめる

```rust
pub mod fortune;
pub mod delaunay;
pub mod projection;

pub use self::{
    fortune::compute_flat,
    projection::{choose_projection, to_equirectangular, from_equirectangular},
};

/// メインエントリポイント: 地理座標群からボロノイ図を生成する
pub fn compute(
    coords: &[crate::coordinate::Coordinate],
    bounds: &BoundingBox,
) -> Result<VoronoiDiagram, VoronoiError> {
    if coords.len() < 3 {
        return Err(VoronoiError::InsufficientPoints);
    }
    let proj = projection::choose_projection(bounds);
    // 投影 → 平面ボロノイ計算 → 逆投影
    // ...
}
```

### Step 6: `lib.rs` への統合

```rust
// geo_core/src/lib.rs に追加
pub mod voronoi;
pub use voronoi::{VoronoiDiagram, VoronoiCell, VoronoiEdge, BoundingBox, VoronoiError};
```

### Step 7: geo_wasm バインディング

`crates/geo_wasm/src/lib.rs` に `compute_voronoi`、`compute_delaunay`、`voronoi_cell_area` を追加。

### Step 8: フロントエンド実装

1. `geo.ts` に WASM ラッパー型と関数追加
2. `VoronoiOverlay.svelte` 新規作成
3. `MapEditor.svelte` にトグルボタンと VoronoiOverlay 統合
4. Leaflet SVG overlay の動作確認

---

## 9. テスト計画

### 9.1 geo_core 単体テスト

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate::Coordinate;

    fn make_coords(pairs: &[(f64, f64)]) -> Vec<Coordinate> {
        pairs.iter().map(|&(lat, lon)| Coordinate::new(lat, lon)).collect()
    }

    #[test]
    fn test_voronoi_three_points() {
        // 最小構成: 3点
        let coords = make_coords(&[(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)]);
        let bounds = BoundingBox { min_lat: -1.0, min_lon: -1.0, max_lat: 2.0, max_lon: 2.0 };
        let result = compute(&coords, &bounds);
        assert!(result.is_ok());
        let diagram = result.unwrap();
        assert_eq!(diagram.cells.len(), 3);
    }

    #[test]
    fn test_voronoi_cell_count_equals_input() {
        // セル数 = 入力座標数
        let coords = make_coords(&[
            (35.0, 139.0), (34.0, 135.0), (33.0, 130.0),
            (36.0, 140.0), (37.0, 138.0),
        ]);
        let bounds = BoundingBox { min_lat: 32.0, min_lon: 129.0, max_lat: 38.0, max_lon: 141.0 };
        let diagram = compute(&coords, &bounds).unwrap();
        assert_eq!(diagram.cells.len(), 5);
    }

    #[test]
    fn test_delaunay_triangle_count() {
        // n点のドロネー三角形数は最大 2n-5（境界条件）
        let coords = make_coords(&[
            (0.0, 0.0), (1.0, 0.0), (0.5, 1.0), (1.5, 1.0), (2.0, 0.0),
        ]);
        let bounds = BoundingBox { min_lat: -0.5, min_lon: -0.5, max_lat: 2.0, max_lon: 2.5 };
        let diagram = compute(&coords, &bounds).unwrap();
        assert!(diagram.delaunay.triangles.len() <= 2 * coords.len() - 2);
        assert!(!diagram.delaunay.triangles.is_empty());
    }

    #[test]
    fn test_voronoi_insufficient_points() {
        let coords = make_coords(&[(0.0, 0.0), (1.0, 1.0)]);
        let bounds = BoundingBox { min_lat: -1.0, min_lon: -1.0, max_lat: 2.0, max_lon: 2.0 };
        assert!(matches!(compute(&coords, &bounds), Err(VoronoiError::InsufficientPoints)));
    }

    #[test]
    fn test_cell_area_positive() {
        // 全セルの面積が正
        let coords = make_coords(&[(35.0, 139.0), (34.0, 135.0), (36.0, 138.0)]);
        let bounds = BoundingBox { min_lat: 33.0, min_lon: 134.0, max_lat: 37.0, max_lon: 140.0 };
        let diagram = compute(&coords, &bounds).unwrap();
        for cell in &diagram.cells {
            assert!(cell.area_km2 >= 0.0);
        }
    }

    #[test]
    fn test_circumcenter_equilateral_triangle() {
        // 正三角形の外心は重心と一致（各辺から等距離）
        use super::delaunay::circumcenter;
        let a = (0.0_f64, 0.0_f64);
        let b = (1.0_f64, 0.0_f64);
        let c = (0.5_f64, 0.866_f64);
        let (ox, oy) = circumcenter(a, b, c).unwrap();
        assert!((ox - 0.5).abs() < 1e-6);
        assert!((oy - 0.2887).abs() < 0.001);
    }

    #[test]
    fn test_projection_choice_small_area() {
        let bounds = BoundingBox { min_lat: 35.0, min_lon: 139.0, max_lat: 35.5, max_lon: 139.5 };
        assert_eq!(choose_projection(&bounds), ProjectionType::FlatEarth);
    }

    #[test]
    fn test_projection_choice_large_area() {
        let bounds = BoundingBox { min_lat: 30.0, min_lon: 130.0, max_lat: 45.0, max_lon: 145.0 };
        assert_eq!(choose_projection(&bounds), ProjectionType::Equirectangular);
    }
}
```

### 9.2 WASM テスト

```rust
#[wasm_bindgen_test]
fn test_compute_voronoi_wasm() {
    let coords_json = r#"[
        {"latitude": 35.0, "longitude": 139.0},
        {"latitude": 34.0, "longitude": 135.0},
        {"latitude": 36.0, "longitude": 138.0}
    ]"#;
    let bounds_json = r#"{"min_lat": 33.0, "min_lon": 134.0, "max_lat": 37.0, "max_lon": 140.0}"#;
    let result = compute_voronoi(coords_json, bounds_json);
    assert!(!result.is_null());
}

#[wasm_bindgen_test]
fn test_compute_voronoi_insufficient_points_returns_null() {
    let coords_json = r#"[{"latitude": 35.0, "longitude": 139.0}]"#;
    let bounds_json = r#"{"min_lat": 34.0, "min_lon": 138.0, "max_lat": 36.0, "max_lon": 140.0}"#;
    let result = compute_voronoi(coords_json, bounds_json);
    assert!(result.is_null());
}
```

### 9.3 フロントエンドの視覚的テスト

| テストケース | 確認事項 |
|---|---|
| 5点ランダム配置 | 5つのポリゴンが正しく描画される |
| 国内主要都市（東京・大阪・名古屋・福岡・札幌） | ポリゴンの境界が視覚的に自然 |
| 100点超の母点 | レンダリングが3秒以内に完了 |
| ドロネー表示トグル | 破線三角形の表示・非表示が切り替わる |
| セルホバー | ポップアップが正しい面積を表示 |
| バウンディングボックス境界のクリップ | `is_clipped: true` のセルが地図境界でカットされる |

---

## 10. 技術的リスク

### リスク 1: Fortune's アルゴリズムの実装複雑性（最大リスク）

**問題**: Fortune's アルゴリズムは ~500 行の複雑な実装であり、数値的縮退（コリニアな点、同一 y 座標の点、重複点）への対応が必要。バグが入りやすく、特に `no_std` + `alloc` 環境でのデバッグは困難。

**対策（優先順）**:

1. **段階的実装**: まず `std` 環境でテスト・デバッグし、`no_std` へ移植する
2. **代替アルゴリズム**: Bowyer-Watson アルゴリズム（インクリメンタル法、$O(n^2)$）は実装が約 100 行と格段にシンプル。母点数が 500 以下であれば実用速度（~10ms）で動作する。Fortune's が困難な場合の **fallback として採用を強く推奨**。
3. **縮退処理**: 同一 y 座標の点を微小 $\epsilon$ だけずらす（perturbation）
4. **重複点の事前除去**: `HashSet` は `no_std` 非対応のため、ソート後の隣接比較で重複を検出

**推奨**: 実装 1 回目は **Bowyer-Watson アルゴリズム** を採用し、将来的に Fortune's へ最適化する。設計書では Fortune's を主とするが、実装はBowyer-Watson から始める。

### リスク 2: `no_std` での `BinaryHeap` の挙動

**問題**: `alloc::collections::BinaryHeap` は `no_std` で使用可能だが、`f64` は `Ord` を実装しないため直接使用できない。
**対策**: `ordered_float` クレートを使用するか、整数化（e.g., `(y * 1e9) as i64`）してソートキーとする。または `core::cmp::Ordering` を手実装したラッパー型を定義する。

### リスク 3: 球面座標の近似誤差

**問題**: 正距円筒図法を使用しても、高緯度や広域では投影誤差が顕著になる。例えば、日本全土（lat: 24°〜46°、lon: 123°〜148°）ではセル境界に ~5km の誤差が生じうる。

**対策**: `VoronoiCell.is_clipped` フラグと `VoronoiDiagram.projection` フィールドで使用した投影方式をユーザーに通知する。UI では「この計算は平面近似を使用しています。高精度な球面ボロノイには対応していません。」と注記を表示する。

### リスク 4: Leaflet SVG のパフォーマンス

**問題**: 母点数が多い（100点超）場合、SVG ポリゴンの DOM が肥大化し、ズーム・パン時のパフォーマンスが低下する。

**対策**: 母点数が 50 を超える場合は Canvas レンダラー（`L.canvas()`）への切り替えを行う。また、ポリゴンの頂点数を `simplify_geometry` で削減する（Douglas-Peucker アルゴリズム）。

### リスク 5: バウンディングボックスのクリップ精度

**問題**: バウンディングボックス外に伸びる無限辺（unbounded edges）のクリップ処理が Fortune's アルゴリズムの難所の1つ。クリップ漏れで座標が地図外に飛び出す場合がある。

**対策**: クリップ後の頂点座標を `BoundingBox` の範囲内にクランプする後処理を追加する。Leaflet は範囲外の座標を許容するため視覚的崩壊は起きないが、面積計算が不正確になる点に注意。

### リスク 6: WASM バイナリサイズ

**問題**: Fortune's アルゴリズム全体を含めるとバイナリが ~30KB 増大する可能性がある。
**対策**: `wasm-opt -O3` による最適化（wasm-pack の `--release` ビルドに含まれる）。Bowyer-Watson の場合は実装がコンパクトなため影響は小さい。
