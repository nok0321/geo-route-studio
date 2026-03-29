# F10: WebGPU 地形レンダリング

## 概要

ルートエリアの地形を WebGPU を用いて 3D レンダリングする機能。標高グリッドデータを WASM で処理してメッシュを生成し、WebGPU パイプラインでリアルタイム描画する。2D Leaflet マップとのシームレスな切り替えを提供する。

### 目的

- ルートの高低差を直感的に把握できる 3D 可視化を提供する
- WASM による高速なメッシュ生成処理をブラウザ上で実現する
- WebGPU の GPU 並列演算を活用したスムーズなカメラ操作を実現する

### スコープ

| 対象 | 内容 |
|------|------|
| 新規クレート | `crates/geo_terrain` (WASM 専用、no_std 不適用) |
| 新規コンポーネント | `TerrainView.svelte` |
| データソース | Mapzen Terrain Tiles または Open-Meteo 標高グリッド API |
| レンダリング API | WebGPU (wgpu または raw web-sys) |

---

## アーキテクチャ

```
┌─────────────────────────────────────────────────────────────┐
│  frontend (Svelte 5)                                        │
│                                                             │
│  MapEditor.svelte                                           │
│    ├── [2D モード] LeafletMap                               │
│    └── [3D モード] TerrainView.svelte                       │
│                       ├── WebGPU Canvas (overlay)          │
│                       ├── CameraController (orbit)         │
│                       └── RouteOverlay (extrusion)         │
│                                                             │
│  lib/terrain.ts  ← WASM (geo_terrain)  ← 標高API           │
└─────────────────────────────────────────────────────────────┘

データフロー:
  1. 現在の Leaflet bounds → 標高 API リクエスト（256×256 グリッド）
  2. 標高グリッド → geo_terrain WASM → 頂点バッファ / インデックスバッファ
  3. バッファ → WebGPU GPU バッファ → シェーダー描画
  4. ルート座標 → 地形面に投影 → ラインジオメトリ
```

---

## 技術選定

### 標高データソース

| 選択肢 | 長所 | 短所 | 採用 |
|--------|------|------|------|
| Mapzen Terrain Tiles (terrarium PNG) | タイル形式で取得しやすい、高精度 | 別途デコード処理が必要 | 第一候補 |
| Open-Meteo Elevation API | 任意グリッドで取得可能、REST API | リクエスト数制限あり | フォールバック |
| SRTM 直接ダウンロード | 高精度、オフライン可 | ファイルサイズ大、前処理必要 | 対象外 |

**採用: Mapzen Terrain Tiles (terrarium エンコーディング)**

タイル URL: `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png`

標高デコード式: `elevation = (R * 256 + G + B / 256) - 32768`

### WebGPU 実装方針

| 選択肢 | 長所 | 短所 | 採用 |
|--------|------|------|------|
| wgpu (Rust → WASM) | 型安全、Rust エコシステム統一 | WASM バイナリ増大 (~2MB+)、nightly 依存リスク | 条件付き |
| raw WebGPU (web-sys) | 軽量、ブラウザ API 直接使用 | 低レベル記述量大 | - |
| WebGPU JS API (TypeScript) | 最も直接的、デバッグしやすい | Rust/WASM との橋渡し必要 | 採用 |

**採用: TypeScript から WebGPU API を直接使用。geo_terrain WASM はメッシュ生成に専念し、GPU バッファへの転送と描画は TypeScript 側で管理する。**

理由:
- WASM バイナリサイズの肥大化を避ける（wgpu は +2MB 以上）
- WebGPU API の TypeScript 型定義（`@webgpu/types`）が成熟している
- デバッグ・シェーダー開発が TypeScript 側で完結する

---

## 実装設計

### 新規クレート: `crates/geo_terrain`

#### Cargo.toml

```toml
[package]
name = "geo_terrain"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
wasm-bindgen = "0.2"
serde = { version = "1", features = ["derive"] }
serde-wasm-bindgen = "0.6"
js-sys = "0.3"
web-sys = { version = "0.3", features = ["console"] }
geo_core = { path = "../geo_core" }

[dev-dependencies]
wasm-bindgen-test = "0.3"
```

`no_std` は使用しない（`wasm-bindgen` が `std` を必要とするため）。

#### 公開 API

```rust
use wasm_bindgen::prelude::*;

/// 標高グリッドから地形メッシュを生成する
///
/// # 引数
/// - `heights`: フラット化された標高値配列（row-major、単位: メートル）
/// - `grid_width`: グリッドの列数
/// - `grid_height`: グリッドの行数
/// - `bounds`: `[min_lon, min_lat, max_lon, max_lat]`
/// - `vertical_scale`: 垂直方向の誇張係数（デフォルト 1.5）
///
/// # 戻り値
/// `TerrainMesh` オブジェクト（positions, normals, uvs, indices, colors を含む）
#[wasm_bindgen]
pub fn generate_terrain_mesh(
    heights: &[f64],
    grid_width: u32,
    grid_height: u32,
    bounds: &[f64],
    vertical_scale: f64,
) -> Result<JsValue, JsValue>;

/// ルート座標を地形面に投影する
///
/// # 引数
/// - `route_latlngs`: フラット化された `[lat, lon, lat, lon, ...]` 配列
/// - `heights`: 同じグリッドの標高値
/// - `grid_width`, `grid_height`: グリッドサイズ
/// - `bounds`: `[min_lon, min_lat, max_lon, max_lat]`
/// - `elevation_offset`: 地形面からの浮き上がり量（メートル、デフォルト 50）
///
/// # 戻り値
/// `RouteGeometry` オブジェクト（3D 頂点配列、ラインインデックス）
#[wasm_bindgen]
pub fn project_route_on_terrain(
    route_latlngs: &[f64],
    heights: &[f64],
    grid_width: u32,
    grid_height: u32,
    bounds: &[f64],
    elevation_offset: f64,
) -> Result<JsValue, JsValue>;

/// 標高値から RGBA カラーバッファを生成する（緑→茶→白のグラデーション）
///
/// # 引数
/// - `heights`: 標高値配列
/// - `min_elevation`: 最小標高（グラデーション下限）
/// - `max_elevation`: 最大標高（グラデーション上限）
///
/// # 戻り値
/// `Uint8Array` (R, G, B, A の順、各頂点 4 バイト)
#[wasm_bindgen]
pub fn compute_elevation_colors(
    heights: &[f64],
    min_elevation: f64,
    max_elevation: f64,
) -> js_sys::Uint8Array;
```

#### 内部設計: メッシュ生成アルゴリズム

```rust
// グリッドを三角形ストリップ（実装は三角形リスト）に変換する
//
// グリッド座標 (x, y) → 3D 空間座標 (X, Y, Z)
//   X = (x / (grid_width  - 1)) * 2.0 - 1.0  // [-1, 1] 正規化
//   Z = (y / (grid_height - 1)) * 2.0 - 1.0  // [-1, 1] 正規化
//   Y = heights[y * grid_width + x] * vertical_scale / max_elev
//
// 各クワッドを 2 三角形に分割:
//   (x,y) → (x+1,y) → (x,y+1)
//   (x+1,y) → (x+1,y+1) → (x,y+1)
//
// 法線は隣接頂点のクロス積で計算 (有限差分法)

fn compute_normals(positions: &[f32], indices: &[u32], grid_w: usize, grid_h: usize) -> Vec<f32> {
    // 各頂点の法線 = 周囲三角形法線の平均（正規化済み）
    // ...
}
```

#### 標高カラーマッピング

```rust
fn elevation_to_color(normalized: f32) -> [u8; 4] {
    // 0.00 - 0.20: 深緑  (#2d6a2d) → 緑    (#4a9e4a)  低地
    // 0.20 - 0.50: 緑    (#4a9e4a) → 黄緑  (#a5c65a)  丘陵
    // 0.50 - 0.75: 黄緑  (#a5c65a) → 茶    (#8b6523)  山岳
    // 0.75 - 0.90: 茶    (#8b6523) → 灰    (#9e9e9e)  高山
    // 0.90 - 1.00: 灰    (#9e9e9e) → 白    (#ffffff)  積雪域
    // ...
}
```

---

## WebGPU レンダリングパイプライン設計

### シェーダー定義 (WGSL)

#### 頂点シェーダー

```wgsl
struct Uniforms {
    mvp: mat4x4<f32>,
    model: mat4x4<f32>,
    light_dir: vec3<f32>,
    time: f32,
}

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal:   vec3<f32>,
    @location(2) uv:       vec2<f32>,
    @location(3) color:    vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv:           vec2<f32>,
    @location(2) color:        vec4<f32>,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = uniforms.mvp * vec4<f32>(in.position, 1.0);
    out.world_normal = normalize((uniforms.model * vec4<f32>(in.normal, 0.0)).xyz);
    out.uv = in.uv;
    out.color = in.color;
    return out;
}
```

#### フラグメントシェーダー

```wgsl
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Phong ライティング
    let ambient  = 0.3;
    let diffuse  = max(dot(in.world_normal, uniforms.light_dir), 0.0) * 0.7;
    let lighting = ambient + diffuse;

    // 標高カラーにライティングを乗算
    let terrain_color = in.color.rgb * lighting;

    return vec4<f32>(terrain_color, 1.0);
}
```

#### ルートラインシェーダー

```wgsl
// ルートラインは別パスで描画（深度オフセット付き）
@fragment
fn fs_route(in: VertexOutput) -> @location(0) vec4<f32> {
    // 発光効果: ルートカラー + bloom 近似
    let route_color = vec3<f32>(0.0, 0.8, 1.0);  // シアン
    let glow = 1.2;
    return vec4<f32>(route_color * glow, 0.9);
}
```

### GPU バッファ構成

```
GPUBuffer (vertex)
  ├── positions: Float32Array  [x, y, z, x, y, z, ...]    stride=12
  ├── normals:   Float32Array  [nx,ny,nz, nx,ny,nz, ...] stride=12
  ├── uvs:       Float32Array  [u, v, u, v, ...]           stride=8
  └── colors:    Float32Array  [r, g, b, a, ...]           stride=16

GPUBuffer (index)
  └── Uint32Array  [0,1,2, 1,3,2, ...]  (三角形リスト)

GPUBuffer (uniform)
  └── MVP行列 (mat4x4 = 64bytes) + ライト情報 (16bytes) = 80bytes
```

### カメラ制御 (Orbit Controls)

```typescript
class OrbitCamera {
    // 球面座標系でカメラ位置を管理
    private theta: number = 0;     // 水平回転角 (rad)
    private phi: number = 0.8;     // 垂直仰角 (rad, 0=水平, π/2=真上)
    private radius: number = 3.0;  // ターゲットからの距離
    private target: [number, number, number] = [0, 0, 0];

    // マウスイベント
    // - 左ドラッグ: theta/phi 変更 → 回転
    // - ホイール: radius 変更 → ズーム
    // - 右ドラッグ (または2本指): target 変更 → パン
}
```

---

## フロントエンド設計

### ファイル構成

```
frontend/src/
├── components/
│   ├── TerrainView.svelte       # WebGPU キャンバス + カメラ制御
│   ├── TerrainToggle.svelte     # 2D/3D 切り替えボタン
│   └── WebGpuUnsupported.svelte # 非対応ブラウザ向けバナー
├── lib/
│   ├── terrain/
│   │   ├── elevationFetcher.ts  # Mapzen タイル取得・デコード
│   │   ├── gpuPipeline.ts       # WebGPU パイプライン初期化
│   │   ├── orbitCamera.ts       # カメラ制御
│   │   └── wasmBridge.ts        # geo_terrain WASM ラッパー
│   └── wasm/                    # geo_wasm + geo_terrain 生成物
└── shaders/
    ├── terrain.wgsl
    └── route.wgsl
```

### TerrainView.svelte (主要実装)

```svelte
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { initTerrainWasm } from '$lib/terrain/wasmBridge';
  import { ElevationFetcher } from '$lib/terrain/elevationFetcher';
  import { GpuPipeline } from '$lib/terrain/gpuPipeline';
  import { routeStore } from '$lib/routeStore.svelte';

  let canvas: HTMLCanvasElement;
  let pipeline: GpuPipeline | null = $state(null);
  let isLoading: boolean = $state(true);
  let error: string | null = $state(null);

  // props
  let { bounds, route, visible } = $props<{
    bounds: LatLngBounds;
    route: LatLng[];
    visible: boolean;
  }>();

  onMount(async () => {
    // WebGPU サポート確認
    if (!navigator.gpu) {
      error = 'WebGPU非対応ブラウザです';
      return;
    }

    try {
      // WASM 初期化
      await initTerrainWasm();

      // GPU デバイス取得
      const adapter = await navigator.gpu.requestAdapter();
      if (!adapter) throw new Error('GPU アダプターが取得できません');
      const device = await adapter.requestDevice();

      // パイプライン初期化
      pipeline = new GpuPipeline(canvas, device);
      await pipeline.init();

      // 標高データ取得
      const fetcher = new ElevationFetcher();
      const { heights, width, height } = await fetcher.fetchGrid(bounds, 256);

      // WASM でメッシュ生成
      await pipeline.loadTerrain(heights, width, height, bounds);

      // ルートを地形に投影
      if (route.length > 0) {
        await pipeline.loadRoute(route, heights, width, height, bounds);
      }

      isLoading = false;
      pipeline.startRenderLoop();
    } catch (e) {
      error = e instanceof Error ? e.message : '初期化に失敗しました';
    }
  });

  onDestroy(() => {
    pipeline?.destroy();
  });

  // bounds 変更時に地形再読み込み
  $effect(() => {
    if (pipeline && bounds) {
      pipeline.reloadTerrain(bounds);
    }
  });
</script>

<div class="terrain-container" class:hidden={!visible}>
  {#if error}
    <WebGpuUnsupported message={error} />
  {:else}
    {#if isLoading}
      <div class="loading-overlay">
        <span class="spinner"></span>
        <p>地形データ読み込み中...</p>
      </div>
    {/if}
    <canvas bind:this={canvas} class="terrain-canvas"></canvas>
  {/if}
</div>
```

### MapEditor への統合

```svelte
<!-- MapEditor.svelte に追加 -->
<script lang="ts">
  let viewMode: '2d' | '3d' = $state('2d');

  function handleToggle() {
    viewMode = viewMode === '2d' ? '3d' : '2d';
  }
</script>

<div class="map-container">
  <TerrainToggle mode={viewMode} onToggle={handleToggle} />

  <!-- 2D マップ: 非表示にするが DOM は保持（Leaflet の状態維持） -->
  <div class="leaflet-wrapper" style:display={viewMode === '2d' ? 'block' : 'none'}>
    <!-- 既存の Leaflet マップ -->
  </div>

  <!-- 3D テレイン -->
  {#if viewMode === '3d'}
    <TerrainView
      bounds={leafletMap?.getBounds()}
      route={routeStore.waypoints}
      visible={viewMode === '3d'}
    />
  {/if}
</div>
```

---

## 実装ステップ

### Phase 1: WASM クレート基盤構築 (推定 2 日)

1. `crates/geo_terrain/` ディレクトリ作成、`Cargo.toml` 設定
2. ワークスペース `Cargo.toml` に `members` 追加
3. 標高グリッド → 頂点バッファ変換ロジック実装
4. 法線計算実装
5. 標高カラーマッピング実装
6. `cargo test -p geo_terrain` でユニットテスト通過
7. `wasm-pack build crates/geo_terrain --target bundler` ビルド確認

### Phase 2: 標高データ取得 (推定 1 日)

1. `elevationFetcher.ts` 実装
   - Mapzen タイル URL 生成
   - PNG デコード（Canvas API 使用）
   - terrarium エンコーディングデコード
   - 256×256 グリッドへのリサンプリング
2. ブラウザコンソールでデータ取得テスト
3. Open-Meteo フォールバック実装

### Phase 3: WebGPU パイプライン (推定 3 日)

1. `gpuPipeline.ts` — デバイス初期化
2. WGSL シェーダーファイル作成
3. 地形メッシュ用レンダーパイプライン構築
4. GPU バッファ転送ロジック
5. ルートライン用パイプライン（深度オフセット付き）
6. ユニフォームバッファ更新ループ

### Phase 4: カメラ制御 (推定 1 日)

1. `orbitCamera.ts` 実装
2. PointerEvent ベースのドラッグ処理
3. ホイールズーム
4. 慣性スクロール（オプション）

### Phase 5: Svelte コンポーネント統合 (推定 1 日)

1. `TerrainView.svelte` 実装
2. `TerrainToggle.svelte` 実装
3. `WebGpuUnsupported.svelte` 実装
4. `MapEditor.svelte` への組み込み
5. 2D/3D 切り替え時の Leaflet bounds 同期

### Phase 6: パフォーマンス最適化 (推定 1 日)

1. LOD 実装: カメラ距離に応じてグリッド解像度を切り替え（256×256 / 128×128 / 64×64）
2. フラスタムカリング: カメラ視野外のタイルを描画スキップ
3. 標高タイルキャッシュ（`Map<string, Float32Array>` で同じ bounds の再取得回避）

---

## テスト計画

### ユニットテスト (`cargo test -p geo_terrain`)

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mesh_vertex_count() {
        // 4x4 グリッド → (4-1)*(4-1)*2 = 18 三角形 = 54 インデックス
        let heights = vec![0.0f64; 16];
        let mesh = build_terrain_mesh(&heights, 4, 4, &[-1.0, -1.0, 1.0, 1.0], 1.0);
        assert_eq!(mesh.indices.len(), 18 * 3);
    }

    #[test]
    fn test_elevation_color_low() {
        // 標高 0 → 深緑
        let color = elevation_to_color(0.0);
        assert!(color[1] > color[0]); // G > R (緑系)
    }

    #[test]
    fn test_elevation_color_high() {
        // 標高 1.0 (最大) → 白
        let color = elevation_to_color(1.0);
        assert!(color[0] > 200 && color[1] > 200 && color[2] > 200);
    }

    #[test]
    fn test_normal_computation_flat() {
        // 平坦な地形 → 全ての法線が (0, 1, 0) に近い
        let heights = vec![100.0f64; 25]; // 5x5 均一
        let mesh = build_terrain_mesh(&heights, 5, 5, &[0.0, 0.0, 1.0, 1.0], 1.0);
        // Y 成分が最大であることを確認
        for i in (1..mesh.normals.len()).step_by(3) {
            assert!(mesh.normals[i] > 0.9);
        }
    }
}
```

### WASM テスト (`wasm-pack test crates/geo_terrain --headless --chrome`)

```rust
#[wasm_bindgen_test]
fn test_generate_terrain_mesh_wasm() {
    let heights: Vec<f64> = (0..256*256).map(|i| (i as f64) * 0.1).collect();
    let bounds = vec![-180.0, -90.0, 180.0, 90.0];
    let result = generate_terrain_mesh(&heights, 256, 256, &bounds, 1.5);
    assert!(result.is_ok());
}
```

### 手動テスト手順

1. Chrome 113+ で `/` を開く
2. ルートを設定し「3D テレイン」ボタンをクリック
3. 確認項目:
   - 地形が正しい方向で表示される
   - ルートラインが地形面上に表示される
   - ドラッグで回転、ホイールでズームが動作する
   - 「2D マップ」ボタンで Leaflet に戻れる
4. Firefox (WebGPU フラグ有効) でも同様に確認
5. Safari 18+ で確認

### Lighthouse / DevTools

- Performance タブで FPS 確認（目標: 60fps at 256×256 グリッド）
- Memory タブで GPU バッファリークがないことを確認（長時間利用後）

---

## ブラウザ互換性

| ブラウザ | バージョン | WebGPU サポート | 備考 |
|---------|-----------|----------------|------|
| Chrome / Chromium | 113+ | デフォルト有効 | 主要動作環境 |
| Edge | 113+ | デフォルト有効 | Chromium ベース |
| Firefox | 121+ | `dom.webgpu.enabled` フラグ | 正式サポートは 2024 年以降段階的 |
| Safari | 18+ | デフォルト有効 | Metal バックエンド |
| Chrome Android | 121+ | デフォルト有効 | モバイル対応 |
| Firefox Android | 未定 | フラグ | 動作不安定 |

### 非対応ブラウザへの対応

```typescript
// lib/terrain/wasmBridge.ts
export async function checkWebGpuSupport(): Promise<{ supported: boolean; reason?: string }> {
    if (!('gpu' in navigator)) {
        return { supported: false, reason: 'WebGPU API が存在しません' };
    }
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) {
        return { supported: false, reason: 'GPU アダプターが利用できません (統合 GPU の可能性)' };
    }
    return { supported: true };
}
```

非対応時は `WebGpuUnsupported.svelte` を表示:

```
┌────────────────────────────────────────────────┐
│  ⚠ WebGPU 非対応                               │
│                                                │
│  お使いのブラウザは 3D 地形表示に対応していません。  │
│  Chrome 113+ または Safari 18+ をお使いください。  │
│                                                │
│  [2D マップで続ける]                            │
└────────────────────────────────────────────────┘
```

---

## 技術的リスク

### リスク 1: WebGPU の実験的ステータス (高)

**問題**: Firefox は正式サポートが限定的。Safari 18 は対応しているが GPU ドライバーの差異で動作が不安定になる可能性がある。

**対策**:
- 非対応ブラウザでは 2D Leaflet にフォールバック（機能損失はなし）
- `try/catch` で WebGPU 初期化を包み、エラー時は自動フォールバック
- `adapter.features` と `adapter.limits` を確認して最小要件を満たすか検証

### リスク 2: 標高 API のレート制限 (中)

**問題**: Mapzen Terrain Tiles は S3 ホスト。無料だが大量リクエストで制限される可能性がある。

**対策**:
- フロントエンドでタイルキャッシュ（`Map<tileKey, Float32Array>`）
- ServiceWorker の CacheFirst で同一タイルをキャッシュ（F11 PWA 連携）
- Open-Meteo を自動フォールバックとして実装

### リスク 3: WASM バイナリサイズ増大 (低)

**問題**: `geo_terrain` を追加すると WASM バイナリが増加し、初期ロード時間が伸びる。

**対策**:
- `wasm-pack build --release` で最適化（`wasm-opt` が自動実行される）
- Vite のコード分割: `geo_terrain` の WASM を遅延インポート（3D ボタン押下時のみロード）
- 目標: `geo_terrain.wasm` は 500KB 未満

### リスク 4: GPU メモリリーク (中)

**問題**: `GPUBuffer` の明示的な破棄を忘れるとメモリリークが発生する。

**対策**:
- `GpuPipeline.destroy()` メソッドで全バッファを `destroy()` する
- Svelte の `onDestroy` フックで確実に呼び出す
- Chrome DevTools の Memory パネルで定期的にリーク検査

### リスク 5: 地形タイルと Leaflet ビューの座標不一致 (中)

**問題**: Leaflet の bounds と WebGPU の正規化座標系の変換が誤ると地形が歪む。

**対策**:
- `backend/models/convert.rs` の座標変換パターンに倣い、`lib/terrain/coordTransform.ts` で一元管理
- テストケース: 既知の山（富士山: 35.3606°N, 138.7274°E, 3776m）の標高が正しく取得・表示されることを確認

---

## フォールバック戦略

```
WebGPU 初期化試行
    │
    ├── 成功 → 3D 地形レンダリング
    │
    └── 失敗 (navigator.gpu なし / アダプター取得失敗 / デバイス作成失敗)
            │
            ├── エラーメッセージ表示 (WebGpuUnsupported.svelte)
            └── 2D モード強制 (viewMode を '2d' に戻す)
```

フォールバックは機能退行ではなく「3D は追加オプション」として設計する。2D Leaflet マップは常に利用可能であり、3D 非対応環境でも全機能（ルート計算・保存・CSV エクスポート等）が損なわれない。

---

## 今後の拡張候補

- **アニメーション**: ルート上を移動するカメラアニメーション（フライスルーモード）
- **複数ルート比較**: 異なるルートを色分けして同一テレイン上に描画
- **標高プロファイル連動**: 3D ビューのカメラ位置と 2D 標高グラフのハイライト位置を同期
- **影の描画**: ライト方向を時刻に応じて変化させて現実的な影を表現
