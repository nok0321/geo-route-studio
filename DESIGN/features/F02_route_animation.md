# F02: アニメーション走行 (Route Animation)

## 概要

保存済みルートのウェイポイントに沿ってマーカーをアニメーション移動させる機能。`requestAnimationFrame` ベースの純粋フロントエンド実装であり、バックエンド・DBの変更は不要。

再生コントロール（再生/一時停止、速度変更、進行スライダー、リセット）を備えた `AnimationPlayer.svelte` コンポーネントを地図の下部に配置する。カメラフォローモード（地図がアニメーションマーカーを中心に追従）、リアルタイム統計表示（移動距離・仮想経過時間・現在方位）も提供する。ウェイポイント間の補間（線形補間）によりマーカーの動きを滑らかにする。

---

## アーキテクチャ

本機能は純粋なフロントエンド機能であり、変更対象は以下のみ。

```
frontend/src/components/AnimationPlayer.svelte  ← 新規
frontend/src/lib/routeStore.svelte.ts            ← animationState ステート追加
frontend/src/components/MapEditor.svelte         ← アニメーションマーカー描画・panTo 連携
frontend/src/lib/animation.ts                    ← 新規（アニメーションロジック）
```

バックエンド・Rustクレートへの変更はない。

---

## データモデル

### アニメーション状態（フロントエンド）

```typescript
// frontend/src/lib/routeStore.svelte.ts に追加

type PlaybackStatus = 'stopped' | 'playing' | 'paused';
type PlaybackSpeed = 1 | 2 | 5 | 10;

interface AnimationState {
  status: PlaybackStatus;
  /** 現在位置として表示しているウェイポイントのインデックス（補間前の区間始端） */
  currentSegmentIndex: number;
  /** 区間内の進行率 [0.0, 1.0) */
  segmentProgress: number;
  /** 再生速度倍率 */
  speed: PlaybackSpeed;
  /** カメラフォローモードの有効/無効 */
  followCamera: boolean;
  /** 仮想走行速度（km/h）。仮想経過時間の計算に使用 */
  virtualSpeedKmh: number;
}
```

**初期値**

```typescript
const initialAnimationState: AnimationState = {
  status: 'stopped',
  currentSegmentIndex: 0,
  segmentProgress: 0,
  speed: 1,
  followCamera: true,
  virtualSpeedKmh: 20,
};
```

### アニメーション位置の補間値

各フレームで以下を計算してマーカーに渡す。

```typescript
interface AnimatedPosition {
  lat: number;
  lon: number;
  /** 出発点からの累積移動距離（km） */
  distanceTraveledKm: number;
  /** 仮想経過時間（秒）。distanceTraveledKm / virtualSpeedKmh * 3600 */
  virtualElapsedSeconds: number;
  /** 現在の方位角（度、0-360、北=0） */
  bearingDegrees: number;
}
```

---

## API設計

本機能はバックエンドAPIの変更なし。既存の `GET /api/routes/{id}` でウェイポイントを取得し、フロントエンドのみで処理する。

---

## フロントエンド設計

### animation.ts — アニメーションロジック

```typescript
// frontend/src/lib/animation.ts

/**
 * 2ウェイポイント間の線形補間位置を返す。
 * @param from 区間始端ウェイポイント
 * @param to   区間終端ウェイポイント
 * @param t    区間内進行率 [0.0, 1.0]
 */
export function interpolatePosition(
  from: Waypoint,
  to: Waypoint,
  t: number
): { lat: number; lon: number };

/**
 * ウェイポイント列から各区間の距離（km）配列を計算する。
 * 距離計算には既存の geo_wasm の haversine_distance を使用する。
 */
export function computeSegmentDistances(waypoints: Waypoint[]): number[];

/**
 * アニメーションループの1フレーム進行量を計算する。
 * @param deltaMs      前フレームからの経過時間（ms）
 * @param speed        再生速度倍率
 * @param segmentDistKm 現在区間の距離（km）
 * @param virtualSpeedKmh 仮想走行速度
 * @returns 区間内の進行量（segmentProgress への加算値）
 */
export function computeFrameDelta(
  deltaMs: number,
  speed: PlaybackSpeed,
  segmentDistKm: number,
  virtualSpeedKmh: number
): number;
```

**補間の設計方針**

- 緯度・経度ともに単純な線形補間（lerp）を使用する
- ウェイポイント間距離が短い場合（数十m程度）、球面補間（slerp）との差異は無視できる
- 将来的に必要であれば slerp に差し替え可能な設計にしておく

**仮想経過時間の計算**

```
virtualElapsedSeconds = (累積移動距離km / virtualSpeedKmh) * 3600
```

表示形式: `HH:MM:SS`（例: `01:23:45`）

### AnimationPlayer.svelte — 新規コンポーネント

地図コンポーネント（`MapEditor.svelte`）の直下に配置する。

**UI レイアウト**

```
┌─────────────────────────────────────────────────────────────────┐
│  [◀◀ リセット]  [▶ 再生 / ⏸ 一時停止]  速度: [1x][2x][5x][10x]  │
│  ──────────────────────────────────────────────────────────────  │
│  [=============================○──────────────] 1.23 km / 4.56 km│
│  距離: 1.23 km   経過: 00:03:42   方位: 045° NE   [📷 フォロー ON] │
└─────────────────────────────────────────────────────────────────┘
```

**Props（ストアから注入）**

- `animationState: AnimationState`
- `animatedPosition: AnimatedPosition | null`
- `totalDistanceKm: number`
- イベントハンドラ: `onPlay`, `onPause`, `onReset`, `onSpeedChange`, `onSliderChange`, `onToggleFollow`

**スライダーの仕様**

- HTML `<input type="range">` を使用
- 値域: `0` ~ `totalSegments * 100`（精度を上げるため区間を100分割）
- ドラッグ中はアニメーションを一時停止し、ドラッグ完了後に `segmentIndex` と `segmentProgress` を更新
- キーボード（矢印キー）操作にも対応

### MapEditor.svelte — 変更点

**アニメーションマーカーの追加**

```typescript
// onMount 内で Leaflet マーカーを別レイヤーに作成
let animMarker: L.Marker | null = null;

// animatedPosition の変化を監視
$effect(() => {
  if (animatedPosition) {
    if (!animMarker) {
      animMarker = L.marker([animatedPosition.lat, animatedPosition.lon], {
        icon: animationMarkerIcon,  // カスタムアイコン（矢印付き）
        zIndexOffset: 1000,
      }).addTo(map);
    } else {
      animMarker.setLatLng([animatedPosition.lat, animatedPosition.lon]);
    }
    // カメラフォロー
    if (animationState.followCamera && animationState.status === 'playing') {
      map.panTo([animatedPosition.lat, animatedPosition.lon], { animate: true, duration: 0.3 });
    }
  } else {
    animMarker?.remove();
    animMarker = null;
  }
});
```

**マーカーアイコンの方位表示**

方位角（`bearingDegrees`）に基づき CSS `transform: rotate(Xdeg)` でアイコンを回転させ、進行方向を視覚的に示す。

### routeStore.svelte.ts — ステートとアクション追加

```typescript
// ステート
let animationState = $state<AnimationState>(initialAnimationState);
let animatedPosition = $state<AnimatedPosition | null>(null);

// requestAnimationFrame ループ管理
let rafId: number | null = null;
let lastFrameTime: number | null = null;

// アクション
function playAnimation(): void;
function pauseAnimation(): void;
function resetAnimation(): void;
function setSpeed(speed: PlaybackSpeed): void;
function seekTo(segmentIndex: number, segmentProgress: number): void;
function toggleFollowCamera(): void;

// 内部関数（ループ）
function animationLoop(timestamp: number): void;
```

**アニメーションループの設計**

```
animationLoop(timestamp):
  1. deltaMs = timestamp - lastFrameTime
  2. delta = computeFrameDelta(deltaMs, speed, currentSegmentDist, virtualSpeedKmh)
  3. segmentProgress += delta
  4. while segmentProgress >= 1.0:
       segmentProgress -= 1.0
       currentSegmentIndex++
       if currentSegmentIndex >= waypoints.length - 1:
         → アニメーション完了: status = 'stopped', break
  5. animatedPosition = interpolate(waypoints[i], waypoints[i+1], segmentProgress)
  6. lastFrameTime = timestamp
  7. rafId = requestAnimationFrame(animationLoop)
```

**クリーンアップ**

コンポーネントのアンマウント時（`onDestroy`）およびルート変更時に `cancelAnimationFrame(rafId)` を実行する。

---

## 実装ステップ

### Step 1: animation.ts の実装

1. `frontend/src/lib/animation.ts` を新規作成
2. `interpolatePosition` を実装（線形補間）
3. `computeSegmentDistances` を実装（geo_wasm の `haversine_distance` 呼び出し）
4. `computeFrameDelta` を実装
5. TypeScript 型定義（`PlaybackStatus`, `PlaybackSpeed`, `AnimationState`, `AnimatedPosition`）を `frontend/src/lib/types.ts` に追加
6. `npx svelte-check` で型チェック

### Step 2: routeStore.svelte.ts — アニメーションステート追加

1. `animationState`, `animatedPosition` ステートを追加
2. `playAnimation`, `pauseAnimation`, `resetAnimation`, `setSpeed`, `seekTo`, `toggleFollowCamera` を実装
3. `animationLoop` の `requestAnimationFrame` ループを実装
4. コンポーネントライフサイクルに合わせたクリーンアップロジックを実装
5. ルート切り替え時に自動リセットするリアクティブ処理を追加

### Step 3: AnimationPlayer.svelte の実装

1. UIレイアウトを実装（再生ボタン群、速度選択、スライダー、統計表示）
2. 各ボタンクリックイベントをストアのアクションに接続
3. スライダーの値をアニメーション状態と双方向同期
4. 方位角を `N/NE/E/SE/S/SW/W/NW` テキストに変換するヘルパーを実装
5. アニメーション完了時のUI状態（再生ボタンをリセット状態に変更）を実装
6. CSS アニメーション（再生ボタンのアイコン切り替えトランジション）を追加

### Step 4: MapEditor.svelte — アニメーションマーカー統合

1. アニメーションマーカー用 Leaflet アイコンを定義（SVG または CSS）
2. `$effect` でアニメーション位置変化を監視しマーカー更新
3. カメラフォロー `panTo` の実装（`animate: true`）
4. マーカーの方位角回転を CSS `transform` で実装

### Step 5: レイアウト統合

1. `App.svelte` または `+page.svelte` に `AnimationPlayer` を `MapEditor` 下部に配置
2. ウェイポイントが2点未満の場合は `AnimationPlayer` を非表示にする

### Step 6: テストと調整

1. ブラウザで再生・一時停止・速度変更・スライダー操作を手動検証
2. カメラフォローの滑らかさを調整（`panTo` の `duration` パラメータ）
3. フレームレート確認（60fps で滑らかな動作）
4. `npx svelte-check` で型エラーがないことを確認

---

## テスト計画

### ユニットテスト（animation.ts）

TypeScript の単体テストを `vitest` で実装する。

| テストケース | 確認内容 |
|---|---|
| `interpolatePosition` t=0 | 始端座標と一致する |
| `interpolatePosition` t=1 | 終端座標と一致する |
| `interpolatePosition` t=0.5 | 中間座標が正しい（数値精度確認） |
| `computeSegmentDistances` 2点 | haversine距離が返る |
| `computeSegmentDistances` 1点以下 | 空配列が返る |
| `computeFrameDelta` 速度1x | 移動量が妥当な範囲に収まる |
| `computeFrameDelta` 速度10x | 1x の10倍の移動量になる |

### 統合テスト（Svelte コンポーネント）

| テストケース | 確認内容 |
|---|---|
| 再生ボタン押下 | `playAnimation` アクションが呼ばれる |
| 一時停止ボタン押下 | `pauseAnimation` アクションが呼ばれる |
| 速度ボタン切り替え | `animationState.speed` が更新される |
| アニメーション完了 | ステータスが `stopped` になり、ボタンがリセット状態になる |
| スライダーシーク | 指定位置にジャンプする |

### 手動E2Eシナリオ

1. 5点以上のウェイポイントを持つルートを開く
2. 再生ボタンを押し、マーカーがウェイポイントに沿って移動することを確認
3. 一時停止・再開が正常に動作することを確認
4. 速度変更（1x→10x）でアニメーション速度が変化することを確認
5. スライダーを中間位置にドラッグし、マーカーが対応する位置に移動することを確認
6. カメラフォローONで再生し、地図がマーカーを追従することを確認
7. カメラフォローOFFで再生し、地図が固定のままであることを確認
8. アニメーション完了後にスタート地点に戻ることを確認
9. ルートを切り替えた際にアニメーションが自動リセットされることを確認

---

## 技術的リスク

### R1: requestAnimationFrame とタブ非アクティブ時の動作

**リスク**: ブラウザはタブが非アクティブになると `requestAnimationFrame` の呼び出し頻度を下げる（最大1fps程度）。再アクティブ時に `deltaMs` が非常に大きくなり、マーカーが大きくジャンプする可能性がある。

**軽減策**:
- `computeFrameDelta` 内で `deltaMs` の上限を設ける（例: `Math.min(deltaMs, 100)`）
- タブ非アクティブ時は `document.visibilitychange` イベントを監視し、非アクティブになったらアニメーションを自動一時停止するオプションを提供する

### R2: Leaflet の panTo アニメーションとの競合

**リスク**: 高速な `panTo` 呼び出し（毎フレーム）がLeafletの内部アニメーションとデッドロック・カクつきを引き起こす可能性がある。

**軽減策**:
- `panTo` の呼び出し頻度を抑制する（例: 100ms に1回、またはマーカー移動距離が一定以上の場合のみ）
- Leaflet の `setView` よりも軽量な `panTo` を使用し、`duration` を短く設定する
- 問題が解決しない場合は `Marker.setLatLng` のみで位置更新し、カメラフォローを `panTo` から `setCenter` に変更する

### R3: geo_wasm 初期化前のアニメーション開始

**リスク**: WASM モジュールが初期化完了前にアニメーションが開始されると、`haversine_distance` 呼び出しが失敗する。

**軽減策**:
- `computeSegmentDistances` は WASM 初期化後に一度だけ事前計算し、その結果をストア内にキャッシュする
- WASM 初期化中は再生ボタンを無効化する（`geo.ts` の初期化完了フラグで制御）

### R4: メモリリーク（cancelAnimationFrame の漏れ）

**リスク**: コンポーネントのアンマウントや SPA 内のルート変更時に `cancelAnimationFrame` が呼ばれない場合、ループが継続してメモリリークが発生する。

**軽減策**:
- `onDestroy` ライフサイクルフックで必ず `cancelAnimationFrame` を呼び出す
- ストアの `reset` 関数でも `cancelAnimationFrame` を呼ぶ二重安全機構を設ける
- 開発時は Chrome の Performance タブでメモリ使用量を監視する
