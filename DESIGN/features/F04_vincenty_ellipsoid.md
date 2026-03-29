# F04: Vincenty 楕円体モデル

> **カテゴリ**: 計算エンジン強化
> **優先度**: High
> **依存**: なし（geo_core 単体で完結）
> **推奨フェーズ**: Phase 5a

---

## 1. 概要

現行の `calculate_distance` / `calculate_destination` は **Haversine 公式**（球体近似）を使用している。球体近似の誤差は最大 **0.5%** に達し、極域や長距離ルートでは数十キロメートルの誤差が生じる。

**Vincenty 公式**は WGS84 楕円体（地球の真の形状）上で測地線を計算する反復アルゴリズムであり、誤差は **0.5mm 以内**とほぼ完全な精度を誇る。本機能では Vincenty の逆解法（2点間距離）および順解法（始点・方位角・距離から終点計算）を `geo_core` に追加し、ユーザーが計算方式を選択できる `DistanceMethod` enum を導入する。

### 主な成果物

| コンポーネント | 変更内容 |
|---|---|
| `geo_core/src/constants.rs` | WGS84 楕円体定数追加 |
| `geo_core/src/vincenty.rs` | Vincenty 逆解法・順解法実装（新規） |
| `geo_core/src/lib.rs` | `DistanceMethod` enum、vincenty モジュール公開 |
| `geo_core/src/path.rs` | `divide_path_with_method` 追加 |
| `crates/geo_wasm/src/lib.rs` | WASM バインディング追加 |
| `frontend/src/components/RouteForm.svelte` | 計算方式トグルスイッチ追加 |

---

## 2. 数学的背景

### 2.1 WGS84 楕円体パラメータ

WGS84（World Geodetic System 1984）は GPS が採用する地球楕円体モデルである。

| パラメータ | 記号 | 値 |
|---|---|---|
| 長半径（赤道半径） | $a$ | 6,378,137.0 m |
| 扁平率 | $f$ | 1 / 298.257223563 |
| 短半径（極半径） | $b$ | $a \cdot (1 - f)$ = 6,356,752.3142 m |
| 第一離心率の二乗 | $e^2$ | $1 - (b/a)^2$ |
| 第二離心率の二乗 | $e'^2$ | $(a/b)^2 - 1$ |

球体近似との差異：赤道半径と極半径の差は約 21.4 km（$a - b \approx 21385$ m）。

### 2.2 Vincenty 逆解法（Inverse Problem）

2点 $P_1(\varphi_1, L_1)$、$P_2(\varphi_2, L_2)$（$\varphi$: 緯度、$L$: 経度）の測地線距離 $s$ を求める。

#### ステップ 1: 補助緯度（Reduced Latitude）

$$U_i = \arctan\!\bigl((1-f)\tan\varphi_i\bigr)$$

補助緯度 $U$ は楕円体を球体に投影する際の変換であり、扁平率 $f$ を吸収する。

#### ステップ 2: 経度差の初期値

$$\lambda_0 = L_2 - L_1 \quad \text{（$\lambda$ は補助球上の経度差）}$$

#### ステップ 3: 反復計算（最大 200 回、収束閾値 $10^{-12}$）

$$\sin\sigma = \sqrt{(\cos U_2 \sin\lambda)^2 + (\cos U_1 \sin U_2 - \sin U_1 \cos U_2 \cos\lambda)^2}$$

$$\cos\sigma = \sin U_1 \sin U_2 + \cos U_1 \cos U_2 \cos\lambda$$

$$\sigma = \mathrm{atan2}(\sin\sigma,\; \cos\sigma)$$

$$\sin\alpha = \frac{\cos U_1 \cos U_2 \sin\lambda}{\sin\sigma}$$

$$\cos^2\alpha = 1 - \sin^2\alpha$$

$$\cos(2\sigma_m) = \cos\sigma - \frac{2\sin U_1 \sin U_2}{\cos^2\alpha}$$

$$C = \frac{f}{16}\cos^2\alpha\bigl[4 + f(4 - 3\cos^2\alpha)\bigr]$$

$$\lambda' = (L_2 - L_1) + (1-C)f\sin\alpha\Bigl[\sigma + C\sin\sigma\bigl(\cos(2\sigma_m) + C\cos\sigma(-1+2\cos^2(2\sigma_m))\bigr)\Bigr]$$

$|\lambda' - \lambda| < 10^{-12}$ になるまで $\lambda \leftarrow \lambda'$ として繰り返す。

#### ステップ 4: 距離の計算

$$u^2 = \cos^2\alpha \cdot \frac{a^2 - b^2}{b^2}$$

$$A = 1 + \frac{u^2}{16384}\Bigl[4096 + u^2(-768 + u^2(320 - 175u^2))\Bigr]$$

$$B = \frac{u^2}{1024}\Bigl[256 + u^2(-128 + u^2(74 - 47u^2))\Bigr]$$

$$\Delta\sigma = B\sin\sigma\Bigl[\cos(2\sigma_m) + \frac{B}{4}\bigl(\cos\sigma(-1+2\cos^2(2\sigma_m)) - \frac{B}{6}\cos(2\sigma_m)(-3+4\sin^2\sigma)(-3+4\cos^2(2\sigma_m))\bigr)\Bigr]$$

$$s = b \cdot A \cdot (\sigma - \Delta\sigma)$$

方位角（前方/後方）：

$$\alpha_1 = \mathrm{atan2}(\cos U_2 \sin\lambda,\; \cos U_1 \sin U_2 - \sin U_1 \cos U_2 \cos\lambda)$$

$$\alpha_2 = \mathrm{atan2}(\cos U_1 \sin\lambda,\; -\sin U_1 \cos U_2 + \cos U_1 \sin U_2 \cos\lambda)$$

#### 収束失敗（対蹠点問題）

ほぼ対蹠点（緯度符号逆・経度差 ≈ 180°）の場合、$\sin\sigma \approx 0$ となり反復が収束しない。200 回後も収束しなかった場合は `VincentyError::ConvergenceFailure` を返す。

### 2.3 Vincenty 順解法（Direct Problem）

始点 $P_1(\varphi_1, L_1)$、初期方位角 $\alpha_1$、距離 $s$ から終点 $P_2$ を求める。

#### ステップ 1

$$\tan U_1 = (1-f)\tan\varphi_1$$

$$\sigma_1 = \mathrm{atan2}(\tan U_1,\; \cos\alpha_1)$$

$$\sin\alpha = \cos U_1 \sin\alpha_1$$

$$\cos^2\alpha = 1 - \sin^2\alpha$$

$$u^2 = \cos^2\alpha \cdot \frac{a^2 - b^2}{b^2}$$

#### ステップ 2: $A$、$B$ を逆解法と同じ式で求める

#### ステップ 3: 反復で $\sigma$ を求める

$$\sigma_0 = \frac{s}{b \cdot A}$$

$$\sigma_m = 2\sigma_1 + \sigma$$

$$\sigma' = \sigma_0 + B\sin\sigma\Bigl[\cos(2\sigma_m) + \frac{B}{4}(\cdots)\Bigr]$$

$|\sigma' - \sigma| < 10^{-12}$ まで繰り返す。

#### ステップ 4: 終点座標

$$\varphi_2 = \mathrm{atan2}\!\Bigl(\sin U_1 \cos\sigma + \cos U_1 \sin\sigma\cos\alpha_1,\; (1-f)\sqrt{\sin^2\alpha + (\sin U_1 \sin\sigma - \cos U_1 \cos\sigma\cos\alpha_1)^2}\Bigr)$$

$$\lambda = \mathrm{atan2}(\sin\sigma\sin\alpha_1,\; \cos U_1\cos\sigma - \sin U_1\sin\sigma\cos\alpha_1)$$

$$C = \frac{f}{16}\cos^2\alpha(4 + f(4 - 3\cos^2\alpha))$$

$$L = \lambda - (1-C)f\sin\alpha(\sigma + C\sin\sigma(\cos(2\sigma_m) + C\cos\sigma(-1+2\cos^2(2\sigma_m))))$$

$$L_2 = L + L_1$$

$$\alpha_2 = \mathrm{atan2}(\sin\alpha,\; -\sin U_1\sin\sigma + \cos U_1\cos\sigma\cos\alpha_1)$$

---

## 3. アーキテクチャ

```
geo_core (no_std)
├── constants.rs   ← WGS84定数追加（a, f, b）
├── vincenty.rs    ← 逆解法・順解法・VincentyError（新規）
├── calculator.rs  ← 既存（変更なし）
├── path.rs        ← divide_path_with_method 追加
└── lib.rs         ← DistanceMethod enum, vincenty再エクスポート

geo_wasm
└── lib.rs         ← vincenty_distance, vincenty_destination,
                      vincenty_divide_path バインディング追加

frontend
└── components/
    └── RouteForm.svelte  ← トグルスイッチ追加
        lib/
        └── geo.ts        ← WASM関数の型付きラッパー追加
```

---

## 4. データモデル

### 4.1 `DistanceMethod` enum（geo_core）

```rust
/// 距離計算方式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum DistanceMethod {
    /// Haversine公式（球体近似、高速・精度0.5%）
    Haversine,
    /// Vincenty公式（WGS84楕円体、精度0.5mm以内）
    Vincenty,
}

impl Default for DistanceMethod {
    fn default() -> Self {
        Self::Haversine
    }
}
```

### 4.2 `VincentyError` enum（geo_core）

```rust
/// Vincenty計算エラー
#[derive(Debug, Clone, PartialEq)]
pub enum VincentyError {
    /// 対蹠点付近で反復が収束しなかった
    ConvergenceFailure,
    /// 入力座標が無効（NaN, Inf, 範囲外）
    InvalidCoordinate,
}
```

### 4.3 `VincentyResult` 構造体（geo_core）

```rust
/// Vincenty逆解法の結果
#[derive(Debug, Clone)]
pub struct VincentyInverseResult {
    /// 測地線距離（メートル）
    pub distance_m: f64,
    /// 初期方位角（度、真北=0、時計回り）
    pub azimuth1_deg: f64,
    /// 後方方位角（度）
    pub azimuth2_deg: f64,
}

/// Vincenty順解法の結果
#[derive(Debug, Clone)]
pub struct VincentyDirectResult {
    /// 終点座標
    pub destination: Coordinate,
    /// 後方方位角（度）
    pub final_bearing_deg: f64,
}
```

### 4.4 Frontend 型定義（TypeScript）

```typescript
export type DistanceMethod = 'Haversine' | 'Vincenty';

export interface VincentyComparisonResult {
  haversine_km: number;
  vincenty_km: number;
  difference_m: number;      // |vincenty - haversine| * 1000
  difference_percent: number; // (差分/vincenty) * 100
}
```

---

## 5. API 設計（backend REST）

バックエンドの既存エンドポイントにクエリパラメータ `method` を追加する。

### 5.1 距離計算

```
GET /api/distance?lat1={f64}&lon1={f64}&lat2={f64}&lon2={f64}&method={haversine|vincenty}
```

**レスポンス**（`method=vincenty` の場合）:

```json
{
  "method": "vincenty",
  "distance_km": 11143.794,
  "azimuth1_deg": 65.392,
  "azimuth2_deg": 96.021
}
```

**エラーレスポンス**（対蹠点等）:

```json
{
  "error": "convergence_failure",
  "message": "Vincenty反復が収束しませんでした（対蹠点付近）。Haversineをお試しください。",
  "fallback_haversine_km": 20015.1
}
```

### 5.2 ルート分割

```
POST /api/routes/{id}/divide
Content-Type: application/json

{
  "interval_km": 100.0,
  "method": "vincenty"
}
```

---

## 6. WASM API 設計（geo_wasm）

### 6.1 `vincenty_distance`

```typescript
/**
 * Vincenty逆解法による2点間の測地線距離を計算する
 * @param lat1 始点緯度（度）
 * @param lon1 始点経度（度）
 * @param lat2 終点緯度（度）
 * @param lon2 終点経度（度）
 * @returns VincentyInverseResult JSON、収束失敗時は null
 */
export function vincenty_distance(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): VincentyInverseResult | null;

interface VincentyInverseResult {
  distance_m: number;
  azimuth1_deg: number;
  azimuth2_deg: number;
}
```

Rust 側の実装シグネチャ（`geo_wasm/src/lib.rs`）:

```rust
#[wasm_bindgen]
pub fn vincenty_distance(
    lat1: f64, lon1: f64,
    lat2: f64, lon2: f64,
) -> JsValue {
    let p1 = Coordinate::new(lat1, lon1);
    let p2 = Coordinate::new(lat2, lon2);
    match geo_core::vincenty::inverse(&p1, &p2) {
        Ok(result) => serde_wasm_bindgen::to_value(&result).unwrap_or(JsValue::NULL),
        Err(_) => JsValue::NULL,
    }
}
```

### 6.2 `vincenty_destination`

```typescript
export function vincenty_destination(
  lat: number, lon: number,
  bearing_deg: number,
  distance_m: number
): VincentyDirectResult | null;

interface VincentyDirectResult {
  latitude: number;
  longitude: number;
  final_bearing_deg: number;
}
```

### 6.3 `vincenty_divide_path`

```typescript
/**
 * ルートをVincenty距離で等間隔に分割する
 * @param coords_json Coordinate配列のJSON文字列
 * @param interval_m 分割間隔（メートル）
 * @returns 中間点を含む Coordinate 配列のJSON
 */
export function vincenty_divide_path(
  coords_json: string,
  interval_m: number
): string;
```

### 6.4 `compare_distance_methods`

```typescript
/**
 * HaversineとVincentyの結果を同時に返す（精度比較用）
 */
export function compare_distance_methods(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): MethodComparisonResult;

interface MethodComparisonResult {
  haversine_km: number;
  vincenty_km: number | null; // 収束失敗時null
  difference_m: number | null;
  difference_percent: number | null;
}
```

---

## 7. フロントエンド設計

### 7.1 RouteForm.svelte の変更

`RouteForm.svelte` に計算方式セレクターを追加する。

```svelte
<script lang="ts">
  import type { DistanceMethod } from '$lib/geo';

  let method = $state<DistanceMethod>('Haversine');
  let comparisonResult = $state<MethodComparisonResult | null>(null);

  async function handleMethodChange(newMethod: DistanceMethod) {
    method = newMethod;
    // 2点以上選択済みの場合に精度比較を表示
    if (routeStore.points.length >= 2) {
      await updateComparison();
    }
  }

  async function updateComparison() {
    const p1 = routeStore.points[0];
    const p2 = routeStore.points[routeStore.points.length - 1];
    comparisonResult = await wasm.compare_distance_methods(
      p1.latitude, p1.longitude,
      p2.latitude, p2.longitude
    );
  }
</script>

<!-- 計算方式トグル -->
<div class="method-selector">
  <label class="method-label">計算方式</label>
  <div class="toggle-group" role="radiogroup">
    <button
      role="radio"
      aria-checked={method === 'Haversine'}
      onclick={() => handleMethodChange('Haversine')}
      class:active={method === 'Haversine'}
    >
      Haversine（高速）
    </button>
    <button
      role="radio"
      aria-checked={method === 'Vincenty'}
      onclick={() => handleMethodChange('Vincenty')}
      class:active={method === 'Vincenty'}
    >
      Vincenty（高精度）
    </button>
  </div>
</div>

<!-- 精度比較パネル（Vincenty選択時に表示） -->
{#if method === 'Vincenty' && comparisonResult}
  <div class="accuracy-comparison" role="status">
    <h4>精度比較</h4>
    <table>
      <tr>
        <td>Haversine</td>
        <td>{comparisonResult.haversine_km.toFixed(3)} km</td>
      </tr>
      <tr>
        <td>Vincenty</td>
        <td>
          {comparisonResult.vincenty_km != null
            ? comparisonResult.vincenty_km.toFixed(3) + ' km'
            : '（収束失敗）'}
        </td>
      </tr>
      {#if comparisonResult.difference_m != null}
        <tr class="difference-row">
          <td>差分</td>
          <td>{comparisonResult.difference_m.toFixed(1)} m
            （{comparisonResult.difference_percent?.toFixed(4)}%）
          </td>
        </tr>
      {/if}
    </table>
    {#if comparisonResult.vincenty_km === null}
      <p class="warning">
        対蹠点付近のためVincenty計算が収束しませんでした。
        Haversineに自動フォールバックします。
      </p>
    {/if}
  </div>
{/if}
```

### 7.2 routeStore.svelte.ts の変更

```typescript
// 計算方式をストアに保持
let distanceMethod = $state<DistanceMethod>('Haversine');

export const routeStore = {
  get distanceMethod() { return distanceMethod; },
  setDistanceMethod(m: DistanceMethod) { distanceMethod = m; },

  // 既存の calculateTotalDistance を method 対応に
  async calculateTotalDistance(): Promise<number> {
    if (distanceMethod === 'Vincenty') {
      return await calculateWithVincenty(points);
    }
    return calculateWithHaversine(points);
  }
};
```

### 7.3 収束失敗時の UX

- Vincenty が収束失敗した場合、`null` を返す
- フロントエンドは自動的に Haversine の値にフォールバック
- トースト通知で「Vincenty計算が収束しませんでした（対蹠点）。Haversineで代替しました」と表示
- エラーは console.warn にも記録

---

## 8. 実装ステップ

### Step 1: geo_core の定数追加（`constants.rs`）

```rust
// WGS84楕円体定数
/// WGS84 長半径（メートル）
pub const WGS84_A: f64 = 6_378_137.0;
/// WGS84 扁平率
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 短半径（メートル）
pub const WGS84_B: f64 = WGS84_A * (1.0 - WGS84_F);
```

注意: `WGS84_B` は `const` 文脈での `f64` 演算として計算可能（Rust 1.65+ で `const f64` 演算対応）。

### Step 2: `vincenty.rs` の新規作成

ファイル: `crates/geo_core/src/vincenty.rs`

```rust
//! Vincenty測地線公式（WGS84楕円体）
//!
//! 参考文献:
//! Vincenty, T. (1975). "Direct and Inverse Solutions of Geodesics on the
//! Ellipsoid with Application of Nested Equations". Survey Review. 23 (176): 88–93.

use libm::{atan2, cos, fabs, sin, sqrt, tan, asin};
use crate::constants::{WGS84_A, WGS84_B, WGS84_F};
use crate::coordinate::Coordinate;

pub use super::VincentyError;      // lib.rs で定義
pub use super::VincentyInverseResult;
pub use super::VincentyDirectResult;

/// 最大反復回数
const MAX_ITERATIONS: u32 = 200;
/// 収束閾値
const CONVERGENCE_THRESHOLD: f64 = 1e-12;

/// Vincenty逆解法: 2点間の測地線距離と方位角を求める
pub fn inverse(
    p1: &Coordinate,
    p2: &Coordinate,
) -> Result<VincentyInverseResult, VincentyError> {
    // 実装（Section 2.2 に従う）
    // ...
}

/// Vincenty順解法: 始点・方位角・距離から終点を求める
pub fn direct(
    start: &Coordinate,
    bearing_deg: f64,
    distance_m: f64,
) -> Result<VincentyDirectResult, VincentyError> {
    // 実装（Section 2.3 に従う）
    // ...
}
```

`libm` の `tan` は現状 `libm::tan` として使用する（`no_std` 制約による）。

### Step 3: `lib.rs` への統合

```rust
// lib.rs に追加
pub mod vincenty;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceMethod { Haversine, Vincenty }

pub use vincenty::{VincentyError, VincentyInverseResult, VincentyDirectResult};
```

### Step 4: `path.rs` の更新

```rust
/// DistanceMethod を指定してルートを分割する
pub fn divide_path_with_method(
    coords: &[Coordinate],
    interval_km: f64,
    method: DistanceMethod,
) -> Vec<Coordinate> {
    // method に応じて distance 関数を切り替え
}
```

### Step 5: geo_wasm バインディング追加

`crates/geo_wasm/src/lib.rs` に `vincenty_distance`、`vincenty_destination`、`vincenty_divide_path`、`compare_distance_methods` を追加。`serde_wasm_bindgen::to_value()` で返却。

### Step 6: フロントエンド実装

1. `frontend/src/lib/geo.ts` に WASM ラッパー関数追加
2. `RouteForm.svelte` にトグル UI 追加
3. `routeStore.svelte.ts` に `distanceMethod` 状態追加
4. 収束失敗フォールバック処理実装

---

## 9. テスト計画

### 9.1 geo_core 単体テスト（`vincenty.rs`）

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate::Coordinate;

    /// Vincenty (1975) 論文掲載の検証値
    /// BeeslyとRapp (1971) のデータセット
    #[test]
    fn test_vincenty_inverse_paper_reference() {
        // フリントシャー (英国) ↔ ベネズエラ
        let p1 = Coordinate::new(55.7227, -3.1746);
        let p2 = Coordinate::new(10.5000, -67.5000);
        let result = inverse(&p1, &p2).unwrap();
        // 論文値: s = 8287.072 km
        assert!((result.distance_m / 1000.0 - 8287.072).abs() < 0.001);
    }

    #[test]
    fn test_vincenty_inverse_equatorial() {
        // 赤道上の2点（長半径 = 6378.137km の円弧）
        let p1 = Coordinate::new(0.0, 0.0);
        let p2 = Coordinate::new(0.0, 1.0);
        let result = inverse(&p1, &p2).unwrap();
        // 赤道1度の距離 ≈ 111.319km
        assert!((result.distance_m / 1000.0 - 111.319).abs() < 0.001);
    }

    #[test]
    fn test_vincenty_vs_haversine_short_distance() {
        // 短距離では両者の差が小さい（< 0.01m）
        let p1 = Coordinate::new(35.6762, 139.6503); // 東京
        let p2 = Coordinate::new(35.6812, 139.7671); // 10km程度
        let v = inverse(&p1, &p2).unwrap();
        let h = crate::calculator::calculate_distance(&p1, &p2);
        assert!((v.distance_m / 1000.0 - h).abs() < 0.01);
    }

    #[test]
    fn test_vincenty_convergence_failure_near_antipodal() {
        // 対蹠点付近で ConvergenceFailure を返す
        let p1 = Coordinate::new(0.5, 0.0);
        let p2 = Coordinate::new(-0.5, 179.5);
        let result = inverse(&p1, &p2);
        assert!(matches!(result, Err(VincentyError::ConvergenceFailure)));
    }

    #[test]
    fn test_vincenty_direct_roundtrip() {
        // 順解法 → 逆解法 でラウンドトリップ確認
        let start = Coordinate::new(35.6762, 139.6503);
        let bearing = 45.0_f64;
        let dist_m = 100_000.0_f64;
        let dest = direct(&start, bearing, dist_m).unwrap();
        let back = inverse(&start, &dest.destination).unwrap();
        assert!((back.distance_m - dist_m).abs() < 0.001); // 1mm以内
    }

    #[test]
    fn test_vincenty_same_point() {
        // 同一点の距離は0
        let p = Coordinate::new(35.0, 139.0);
        let result = inverse(&p, &p).unwrap();
        assert!(result.distance_m.abs() < 1e-6);
    }
}
```

### 9.2 WASM テスト

```rust
// crates/geo_wasm/tests/vincenty_test.rs
#[wasm_bindgen_test]
fn test_vincenty_distance_wasm() {
    let result = vincenty_distance(35.6762, 139.6503, 34.6937, 135.5023);
    assert!(!result.is_null());
}

#[wasm_bindgen_test]
fn test_vincenty_antipodal_returns_null() {
    let result = vincenty_distance(0.5, 0.0, -0.5, 179.5);
    assert!(result.is_null());
}
```

### 9.3 精度ベンチマーク（手動確認）

| テストケース | Haversine | Vincenty | 差分 |
|---|---|---|---|
| 東京 ↔ ニューヨーク | 10,838 km | 10,838 km | ~30 m |
| 東京 ↔ ロンドン | 9,560 km | 9,560 km | ~20 m |
| 北極圏ルート | 8,000 km 程度 | 高精度 | ~100 m |
| 赤道横断 10,000km | 高速近似 | 高精度 | ~50 m |

---

## 10. 技術的リスク

### リスク 1: `no_std` での `f64::tan` 不在

**問題**: `no_std` 環境では `f64::tan()` は使用不可。
**対策**: `libm::tan()` を使用する（CLAUDE.md の制約に準拠）。`libm` クレートは `geo_core/Cargo.toml` に既存依存として追加済みであることを前提とするが、未追加の場合は `libm = { version = "0.2", default-features = false }` を追加する。

### リスク 2: 対蹠点の収束失敗

**問題**: 緯度が逆符号で経度差が 180° 付近の場合、200 回反復しても収束しない。
**対策**: `VincentyError::ConvergenceFailure` を返し、フロントエンドで Haversine に自動フォールバック。ユーザーへのトースト通知で明示する。

### リスク 3: `WGS84_B` の `const` 計算

**問題**: Rust の `const` 文脈での浮動小数点演算は制限がある。
**対策**: `WGS84_B` を `const fn` ではなく直接 `6_356_752.314_245_179_f64` とリテラル定義するか、`lazy_static` を使わず `static` で近似値を定義する。精度は WGS84 仕様書の値（6,356,752.3142 m）と照合する。

### リスク 4: WASM バイナリサイズ増加

**問題**: 反復計算ロジックの追加でバイナリが増大する。
**対策**: `wasm-opt` による最適化（wasm-pack の `--release` ビルドに含まれる）。概算で +5KB 程度の増加は許容範囲。

### リスク 5: 数値不安定性

**問題**: `sin(sigma) ≈ 0`（同一点や対蹠点）でゼロ除算が発生する可能性。
**対策**: `atan2` の代わりに `sin_sigma / cos_sigma` を直接使わず、`libm::atan2(sin_sigma, cos_sigma)` を使用する（`atan2(0,0)` は実装依存だが `libm` では 0 を返す）。入力座標の NaN/Inf チェックを `inverse` の冒頭で実施する。
