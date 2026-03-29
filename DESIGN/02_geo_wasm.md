# 設計書 02: geo_wasm クレート

## 概要

`geo_core` クレートを `wasm-bindgen` でラップし、ブラウザのJavaScript/TypeScript
から呼び出せるWASMモジュールを生成する。

フロントエンドはこのモジュールを使ってサーバー通信なしにリアルタイム距離計算を行う。

---

## Cargo.toml

```toml
[package]
name = "geo_wasm"
version = "0.1.0"
edition = "2021"

[lib]
# cdylib: .wasmバイナリ生成に必須
# rlib:   wasm-pack test に必須
crate-type = ["cdylib", "rlib"]

[dependencies]
wasm-bindgen       = "0.2"
serde              = { version = "1.0", features = ["derive"] }
serde-wasm-bindgen = "0.6"   # 0.4 から更新（serde-wasm-bindgen 0.6 API）
serde_json         = "1.0"   # calculate_route / corridor_analysis の JSON パースに使用
geo_core           = { path = "../geo_core", features = ["serde"] }

[dev-dependencies]
wasm-bindgen-test = "0.3"

[profile.release]
opt-level    = "z"   # サイズ最適化
lto          = true
codegen-units = 1
```

> **注意**: `geo_core` は `no_std` だが、`geo_wasm` は wasm-bindgen の都合で
> `std` が必要。`#![no_std]` は書かない。

---

## モジュール構成

```
crates/geo_wasm/src/
├── lib.rs       # wasm_bindgen pub API のエントリポイント
├── types.rs     # JS向けの入出力型定義（Serialize/Deserialize）
└── bindings.rs  # wasm_bindgen ラッパー関数群
```

---

## types.rs

JS ↔ Rust 間でやり取りするデータ型。`serde-wasm-bindgen` でJsValueに変換する。

```rust
use serde::{Deserialize, Serialize};

/// JS から渡される座標
#[derive(Debug, Serialize, Deserialize)]
pub struct JsCoordinate {
    pub latitude: f64,
    pub longitude: f64,
}

/// JS へ返す分割点の詳細
#[derive(Debug, Serialize, Deserialize)]
pub struct JsPointDetail {
    pub latitude: f64,
    pub longitude: f64,
    pub distance_from_prev: f64,   // km
    pub cumulative_distance: f64,  // km
}

/// JS へ返す経路全体の計算結果
#[derive(Debug, Serialize, Deserialize)]
pub struct JsPathResult {
    pub points: Vec<JsPointDetail>,
    pub total_distance: f64,  // km
}

// --- Feature 拡張型（F03〜F06）---
// JsRhumbResult, JsRouteComparisonResult, JsVincentyInverseResult,
// JsVincentyDirectResult, JsMethodComparisonResult,
// JsVoronoiEdge, JsVoronoiCell, JsVoronoiResult, JsDelaunayResult
// （各 Feature バインディングで使用、詳細は types.rs 実装を参照）
```

---

## bindings.rs

```rust
use wasm_bindgen::prelude::*;
use geo_core::{
    calculate_bearing, calculate_distance, calculate_point_details, divide_path, Coordinate,
};
use crate::types::{JsCoordinate, JsPathResult, JsPointDetail};

/// 2点間の距離を計算（km）
///
/// # JS呼び出し例
/// ```js
/// const dist = geoWasm.distance(35.6762, 139.6503, 34.6937, 135.5023);
/// ```
#[wasm_bindgen]
pub fn distance(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    calculate_distance(&p1, &p2)
}

/// 2点間の方位角を計算（度、真北=0）
///
/// # JS呼び出し例
/// ```js
/// const bearing = geoWasm.bearing(35.6762, 139.6503, 34.6937, 135.5023);
/// ```
#[wasm_bindgen]
pub fn bearing(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let start = Coordinate::new(lat1, lon1);
    let end   = Coordinate::new(lat2, lon2);
    calculate_bearing(&start, &end)
}

/// 2点間を指定距離(km)で分割し、全点の詳細を返す
///
/// # 引数
/// * `start_lat`, `start_lon` - 始点
/// * `end_lat`, `end_lon`     - 終点
/// * `division_km`            - 分割間隔（km）
///
/// # 返り値
/// JsPathResult を JsValue にシリアライズして返す
///
/// # JS呼び出し例
/// ```js
/// const result = geoWasm.divide_and_calculate(
///   35.6762, 139.6503,
///   34.6937, 135.5023,
///   10.0
/// );
/// console.log(result.total_distance, result.points);
/// ```
#[wasm_bindgen]
pub fn divide_and_calculate(
    start_lat: f64,
    start_lon: f64,
    end_lat: f64,
    end_lon: f64,
    division_km: f64,
) -> Result<JsValue, JsValue> {
    if division_km <= 0.0 {
        return Err(JsValue::from_str("division_km must be greater than 0"));
    }

    let start = Coordinate::new(start_lat, start_lon);
    let end   = Coordinate::new(end_lat,   end_lon);

    let points = divide_path(&start, &end, division_km);
    let details = calculate_point_details(&points);

    let js_result = JsPathResult {
        total_distance: details.total_distance,
        points: details
            .points
            .iter()
            .map(|p| JsPointDetail {
                latitude:           p.coordinate.latitude,
                longitude:          p.coordinate.longitude,
                distance_from_prev: p.distance_from_prev,
                cumulative_distance: p.cumulative_distance,
            })
            .collect(),
    };

    serde_wasm_bindgen::to_value(&js_result)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// 複数座標リストから各点の詳細を計算
///
/// # 引数
/// * `coords_json` - `[{latitude, longitude}, ...]` の JSON 文字列
///   （JS Array を直接渡すより JSON文字列が信頼性高い）
///
/// # JS呼び出し例
/// ```js
/// const coords = [{latitude:35.6, longitude:139.6}, {latitude:34.6, longitude:135.5}];
/// const result = geoWasm.calculate_route(JSON.stringify(coords), 5.0);
/// ```
#[wasm_bindgen]
pub fn calculate_route(coords_json: &str, division_km: f64) -> Result<JsValue, JsValue> {
    // JSONデシリアライズ
    let js_coords: Vec<crate::types::JsCoordinate> =
        serde_json::from_str(coords_json)
            .map_err(|e| JsValue::from_str(&format!("invalid coords: {e}")))?;

    if js_coords.len() < 2 {
        return Err(JsValue::from_str("At least 2 coordinates required"));
    }

    if division_km <= 0.0 {
        return Err(JsValue::from_str("division_km must be greater than 0"));
    }

    let coords: Vec<Coordinate> = js_coords
        .iter()
        .map(|c| Coordinate::new(c.latitude, c.longitude))
        .collect();

    // 全区間の分割点を連結
    let mut all_points: Vec<Coordinate> = Vec::new();
    for window in coords.windows(2) {
        let mut seg = divide_path(&window[0], &window[1], division_km);
        if !all_points.is_empty() {
            seg.remove(0); // 接続点の重複を除去
        }
        all_points.extend(seg);
    }

    let details = calculate_point_details(&all_points);

    let js_result = JsPathResult {
        total_distance: details.total_distance,
        points: details
            .points
            .iter()
            .map(|p| JsPointDetail {
                latitude:           p.coordinate.latitude,
                longitude:          p.coordinate.longitude,
                distance_from_prev: p.distance_from_prev,
                cumulative_distance: p.cumulative_distance,
            })
            .collect(),
    };

    serde_wasm_bindgen::to_value(&js_result)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}
```

---

## lib.rs

```rust
pub mod bindings;
mod types;

// wasm_bindgen が pub 関数を自動エクスポートするため
// 明示的な re-export は不要
```

---

## ビルドコマンド

```bash
# Svelte + Vite (bundler) 向けビルド
wasm-pack build crates/geo_wasm --target bundler --out-dir ../../frontend/src/lib/wasm

# 開発時（高速ビルド）
wasm-pack build crates/geo_wasm --target bundler --dev --out-dir ../../frontend/src/lib/wasm
```

生成されるファイル:
```
frontend/src/lib/wasm/
├── geo_wasm.js          # JSグルーコード
├── geo_wasm_bg.wasm     # WASMバイナリ
├── geo_wasm.d.ts        # TypeScript型定義（自動生成）
└── package.json
```

---

## TypeScript 型定義（自動生成例）

wasm-bindgen が `geo_wasm.d.ts` を自動生成する:

```typescript
/* auto-generated by wasm-bindgen */

/**
 * 2点間の距離（km）
 */
export function distance(lat1: number, lon1: number, lat2: number, lon2: number): number;

/**
 * 2点間の方位角（度）
 */
export function bearing(lat1: number, lon1: number, lat2: number, lon2: number): number;

/**
 * 2点間を分割し全点の詳細を返す
 */
export function divide_and_calculate(
  start_lat: number, start_lon: number,
  end_lat: number, end_lon: number,
  division_km: number
): PathResult;

/**
 * 複数座標リストから経路計算
 */
export function calculate_route(coords_json: string, division_km: number): PathResult;

export interface PathResult {
  total_distance: number;
  points: PointDetail[];
}

export interface PointDetail {
  latitude: number;
  longitude: number;
  distance_from_prev: number;
  cumulative_distance: number;
}
```

---

## フロントエンドでの使い方

```typescript
// frontend/src/lib/geo.ts
// bundler ターゲットでは wasm-bindgen が自動初期化するため、
// default init() の明示的な呼び出しは不要。
import * as geoWasm from './wasm/geo_wasm';

export { geoWasm };
```

```svelte
<!-- MapEditor.svelte -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { initGeo, calcDistance } from '$lib/geo';

  onMount(async () => {
    await initGeo();
    // リアルタイム計算可能
    const dist = calcDistance(35.68, 139.69, 34.69, 135.50);
    console.log(`距離: ${dist.toFixed(2)} km`);
  });
</script>
```

---

## vite.config.ts 設定

```typescript
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import wasm from 'vite-plugin-wasm';
import topLevelAwait from 'vite-plugin-top-level-await';

export default defineConfig({
  plugins: [svelte(), wasm(), topLevelAwait()],
  optimizeDeps: {
    exclude: ['geo_wasm'],  // WASMパッケージを最適化対象から除外
  },
});
```

---

## Feature 拡張バインディング（実装済み）

base phase の4関数に加え、以下の Feature に対応するバインディングが実装済み。

| 関数 | Feature | 概要 |
|------|---------|------|
| `vincenty_distance(lat1,lon1,lat2,lon2)` | F04 | Vincenty 逆解法 |
| `vincenty_destination(lat,lon,bearing,dist_m)` | F04 | Vincenty 順解法 |
| `compare_distance_methods(lat1,lon1,lat2,lon2)` | F04 | Haversine vs Vincenty 比較 |
| `calculate_route_with_method(json, km, method)` | F04 | 距離方式指定ルート計算 |
| `rhumb_distance_bearing(lat1,lon1,lat2,lon2)` | F05 | 等角航路距離・方位角 |
| `compare_routes(lat1,lon1,lat2,lon2)` | F05 | 大圏 vs 等角 比較 |
| `great_circle_path(lat1,lon1,lat2,lon2,n)` | F05 | 大圏航路中間点列 |
| `rhumb_path(lat1,lon1,lat2,lon2,n)` | F05 | 等角航路中間点列 |
| `compute_voronoi(json)` | F06 | ボロノイ図計算 |
| `compute_delaunay(json)` | F06 | ドロネー三角形分割 |
| `corridor_analysis(route_a_json, route_b_json)` | F03 | コリドー偏差解析 |

JSON 入力形式は `[{"latitude":f64,"longitude":f64}, ...]`。

---

## テスト

```rust
// crates/geo_wasm/tests/web.rs
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn test_distance_wasm() {
    // 東京〜大阪 約 402 km
    let dist = geo_wasm::bindings::distance(35.6762, 139.6503, 34.6937, 135.5023);
    assert!((dist - 402.0).abs() < 5.0);
}
```

```bash
wasm-pack test crates/geo_wasm --headless --chrome
```
