# 設計書 06: フロントエンド（Svelte 5 + Leaflet.js）

## 概要

Svelte 5 + Vite の SPA。Leaflet.js で地図を表示し、地図クリックまたはCSVインポートで
座標を入力、バックエンドAPIで経路を保存・管理する。
`geo_wasm` モジュールでリアルタイムプレビュー計算を行う（サーバー通信不要）。

---

## 技術選定

| 項目 | 選定 | 理由 |
|---|---|---|
| フレームワーク | **Plain Svelte 5 + Vite** | SPA用途にSvelteKitは過剰 |
| 地図ライブラリ | **Leaflet.js** | 軽量・成熟・日本語ドキュメント豊富 |
| WASM統合 | **vite-plugin-wasm** + **vite-plugin-top-level-await** | Viteとの安定統合 |
| 状態管理 | **$state runes**（Svelte 5標準） | ストア不要でシンプル |
| HTTP通信 | **fetch API**（ライブラリなし） | 標準APIで十分 |
| CSVパース | **PapaParse** | エッジケース対応・信頼性高い |
| スタイリング | **CSS（scoped）** | 外部UIライブラリは使用しない |

---

## プロジェクト構成

```
frontend/
├── index.html
├── package.json
├── vite.config.ts
├── tsconfig.json
└── src/
    ├── main.ts               # エントリポイント
    ├── App.svelte            # ルートコンポーネント
    ├── webgpu.d.ts           # WebGPU 型定義（F10）
    ├── shaders/              # WGSL シェーダー（F10）
    ├── lib/
    │   ├── geo.ts            # geo_wasm 初期化ラッパー（Vincenty/Rhumb/Voronoi含む）
    │   ├── api.ts            # REST API クライアント（GPX/KML/Export/Geocode/Elevation含む）
    │   ├── routeStore.svelte.ts  # グローバル状態（Feature拡張フィールド含む）
    │   ├── animation.ts      # 経路アニメーション補間ロジック（F02）
    │   ├── shareUrl.ts       # URL hash ベースの共有エンコード/デコード（F09）
    │   ├── db.ts             # Dexie(IndexedDB) オフラインキャッシュ定義（F11）
    │   ├── offlineStore.svelte.ts  # オンライン/オフライン状態管理（F11）
    │   ├── wasm/             # wasm-pack 出力（gitignore対象）
    │   │   ├── geo_wasm.js
    │   │   ├── geo_wasm_bg.wasm
    │   │   └── geo_wasm.d.ts
    │   ├── terrain/          # WebGPU 地形ビュー関連（F10）
    │   └── utils/
    │       └── coords.ts     # 座標変換ユーティリティ
    └── components/
        ├── MapEditor.svelte       # 地図＋描画（メインコンポーネント）
        ├── RouteForm.svelte       # 経路名・保存・設定フォーム
        ├── CoordinateList.svelte  # 座標リスト表示・編集
        ├── RouteHistory.svelte    # 保存済み経路一覧
        ├── FileUpload.svelte      # CSV/GPX/KMLインポートモーダル（F07対応）
        ├── ElevationChart.svelte  # 標高プロファイルチャート（F01）
        ├── AnimationPlayer.svelte # 経路アニメーション再生コントロール（F02）
        ├── ComparePanel.svelte    # ルート比較パネル（F03）
        ├── ShareModal.svelte      # 共有モーダル（F09）
        ├── TerrainView.svelte     # WebGPU 3D地形ビュー（F10）
        └── OnlineBadge.svelte     # オンライン/オフライン状態バッジ（F11）
```

---

## package.json（主要依存）

```json
{
  "scripts": {
    "build:wasm": "wasm-pack build ../crates/geo_wasm --target bundler --dev --out-dir src/lib/wasm",
    "dev": "npm run build:wasm && vite",
    "build": "wasm-pack build ../crates/geo_wasm --target bundler --out-dir src/lib/wasm && vite build",
    "preview": "vite preview"
  },
  "dependencies": {
    "leaflet": "^1.9.4",
    "papaparse": "^5.4.1",
    "pako": "^2.1.0",
    "dexie": "^4.4.1",
    "@types/pako": "^2.0.4"
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^5.0.0",
    "svelte": "^5.0.0",
    "typescript": "^5.0.0",
    "vite": "^6.0.0",
    "vite-plugin-wasm": "^3.3.0",
    "vite-plugin-top-level-await": "^1.4.0",
    "vite-plugin-pwa": "^1.2.0",
    "@types/leaflet": "^1.9.0",
    "@types/papaparse": "^5.3.0",
    "@webgpu/types": "^0.1.69"
  }
}
```

---

## vite.config.ts

```typescript
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import wasm from 'vite-plugin-wasm';
import topLevelAwait from 'vite-plugin-top-level-await';
import { VitePWA } from 'vite-plugin-pwa';

export default defineConfig({
  plugins: [
    svelte(),
    wasm(),
    topLevelAwait(),
    {
      name: 'wgsl-loader',
      transform(code: string, id: string) {
        if (id.endsWith('.wgsl')) {
          return { code: `export default ${JSON.stringify(code)};`, map: null };
        }
      },
    },
    VitePWA({
      registerType: 'autoUpdate',
      manifest: false,
      workbox: {
        globPatterns: ['**/*.{js,css,html,svg,wasm}'],
        runtimeCaching: [
          {
            urlPattern: /\.wasm$/,
            handler: 'CacheFirst',
            options: { cacheName: 'wasm-cache', expiration: { maxEntries: 20, maxAgeSeconds: 30 * 24 * 60 * 60 } },
          },
          {
            urlPattern: /^https:\/\/[abc]\.tile\.openstreetmap\.org\//,
            handler: 'CacheFirst',
            options: { cacheName: 'tile-cache', expiration: { maxEntries: 500, maxAgeSeconds: 7 * 24 * 60 * 60 } },
          },
          {
            urlPattern: /^\/api\//,
            handler: 'NetworkFirst',
            options: { cacheName: 'api-cache', networkTimeoutSeconds: 5, expiration: { maxEntries: 100, maxAgeSeconds: 24 * 60 * 60 } },
          },
        ],
      },
    }),
  ],
  optimizeDeps: {
    exclude: ['geo_wasm', 'geo_terrain'],
  },
  // バックエンドへのプロキシ（開発時）
  server: {
    proxy: {
      '/api': 'http://localhost:3000',
    },
  },
});
```

---

## lib/geo.ts（WASM初期化ラッパー）

```typescript
// bundler ターゲットでは WASM はモジュール読み込み時に自動初期化される
import * as geoWasm from './wasm/geo_wasm';

let initialized = false;

export async function initGeo(): Promise<void> {
  // bundler ターゲットの場合、インポート時点で初期化済み
  initialized = true;
}

export interface PointDetail {
  latitude: number;
  longitude: number;
  distance_from_prev: number;
  cumulative_distance: number;
}

export interface PathResult {
  total_distance: number;
  points: PointDetail[];
}

/** 距離計算方式 */
export type DistanceMethod = 'haversine' | 'vincenty';

/** 複数座標から経路計算（WASM、サーバー通信なし）*/
export function calculateRoute(
  coords: Array<{ latitude: number; longitude: number }>,
  divisionKm: number,
  method: DistanceMethod = 'haversine'
): PathResult | null {
  if (!initialized || coords.length < 2) return null;
  try {
    if (method === 'vincenty') {
      return geoWasm.calculate_route_with_method(
        JSON.stringify(coords), divisionKm, 'vincenty'
      ) as PathResult;
    }
    return geoWasm.calculate_route(JSON.stringify(coords), divisionKm) as PathResult;
  } catch (e) {
    console.error('WASM calculate_route error:', e);
    return null;
  }
}

// Feature 拡張関数（F03〜F06）:
// vincentyDistance(), vincentyDestination(), compareDistanceMethods(),
// rhumbDistanceBearing(), compareRoutes(), greatCirclePath(), rhumbLinePath(),
// computeVoronoi(), computeDelaunay(), corridorAnalysis()
// 詳細は geo.ts 実装を参照（各 Feature 設計書に対応）

/** 2点間の距離（km）*/
export function calcDistance(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): number {
  if (!initialized) return 0;
  return geoWasm.distance(lat1, lon1, lat2, lon2);
}
```

---

## lib/api.ts（REST APIクライアント）

```typescript
const BASE = '/api';

/** SurrealDB ID "route:xxxxx" → URLパス用 "xxxxx" に変換 */
function routeKey(id: string): string {
  const colon = id.indexOf(':');
  return colon >= 0 ? id.slice(colon + 1) : id;
}

async function req<T>(path: string, options?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, {
    headers: { 'Content-Type': 'application/json' },
    ...options,
  });
  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error(err.error ?? `HTTP ${res.status}`);
  }
  // 204 No Content
  if (res.status === 204) return undefined as T;
  return res.json().then((j) => j.data ?? j);
}

export interface RouteSummary {
  id: string;
  name: string;
  description?: string;
  total_distance_km: number;
  segment_count: number;
  division_km: number;
  waypoint_count: number;
  created_at: string;
}

export interface RouteDetail extends RouteSummary {
  input_coordinates: [number, number][];
  waypoints: Array<{
    seq: number;
    latitude: number;
    longitude: number;
    distance_from_prev: number;
    cumulative_distance: number;
  }>;
  updated_at: string;
}

export const api = {
  routes: {
    // req() が j.data を抽出するため T はアンラップ後の型を指定する
    list: (limit = 20, offset = 0) =>
      req<RouteSummary[]>(`/routes?limit=${limit}&offset=${offset}`),

    get: (id: string) => req<RouteDetail>(`/routes/${routeKey(id)}`),

    create: (body: {
      name: string;
      description?: string;
      division_km: number;
      coordinates: Array<{ latitude: number; longitude: number }>;
    }) => req<RouteSummary>('/routes', { method: 'POST', body: JSON.stringify(body) }),

    update: (id: string, body: { name?: string; description?: string }) =>
      req<{ id: string; name: string }>(`/routes/${routeKey(id)}`, {
        method: 'PATCH',
        body: JSON.stringify(body),
      }),

    delete: (id: string) => req<void>(`/routes/${routeKey(id)}`, { method: 'DELETE' }),

    calculate: (body: {
      division_km: number;
      coordinates: Array<{ latitude: number; longitude: number }>;
    }) => req<RouteDetail>('/calculate', { method: 'POST', body: JSON.stringify(body) }),
  },

  importCsv: (file: File, name: string, divisionKm: number, hasHeader: boolean) => {
    const form = new FormData();
    form.append('file', file);
    form.append('name', name);
    form.append('division_km', String(divisionKm));
    form.append('has_header', String(hasHeader));
    return fetch(`${BASE}/import/csv`, { method: 'POST', body: form })
      .then((r) => r.json())
      .then((j) => j.data as RouteSummary);
  },
};
```

---

## lib/routeStore.svelte.ts（グローバル状態）

```typescript
// Svelte 5 $state rune で管理（stores不要）
import type { PathResult, DistanceMethod } from './geo';
import type { RouteSummary } from './api';
import type { PlaybackSpeed, PlaybackStatus, AnimatedPosition } from './animation';

export interface ElevationStats {
  total_ascent_m: number;
  total_descent_m: number;
  min_elevation_m: number;
  max_elevation_m: number;
}

export interface Coord {
  latitude: number;
  longitude: number;
  place_name?: string;
}

export const editor = $state({
  /** 現在編集中の座標リスト */
  coordinates: [] as Coord[],
  /** 経路名 */
  name: '',
  /** 説明 */
  description: undefined as string | undefined,
  /** 分割間隔 km */
  divisionKm: 1.0,
  /** 距離計算方式 */
  distanceMethod: 'haversine' as DistanceMethod,
  /** 航路比較モード */
  showRouteComparison: false,
  /** ボロノイ図表示 */
  showVoronoi: false,
  /** ドロネー三角形分割表示 */
  showDelaunay: false,
  /** リアルタイム計算結果（WASM） */
  preview: null as PathResult | null,
  /** 保存済み経路一覧 */
  savedRoutes: [] as RouteSummary[],
  /** 選択中の保存済み経路ID */
  selectedId: null as string | null,
  /** 標高データ（メートル）F01 */
  elevationData: null as number[] | null,
  elevationStats: null as ElevationStats | null,
  elevationLoading: false,
  elevationError: null as string | null,
  elevationHoverIndex: null as number | null,
  /** アニメーション状態 F02 */
  animationStatus: 'stopped' as PlaybackStatus,
  animationSpeed: 1 as PlaybackSpeed,
  animationFollowCamera: false,
  animatedPosition: null as AnimatedPosition | null,
  animationProgress: 0,
  /** 比較モード F03 */
  compareMode: false,
  compareRouteAId: null as string | null,
  compareRouteBId: null as string | null,
  compareRouteAWaypoints: null as Array<{latitude: number; longitude: number}> | null,
  compareRouteBWaypoints: null as Array<{latitude: number; longitude: number}> | null,
  compareResult: null as { deviations: number[]; max_deviation_km: number; avg_deviation_km: number } | null,
  compareThreshold: 1.0,
});

export function addCoord(lat: number, lng: number) {
  editor.coordinates.push({ latitude: lat, longitude: lng });
}

export function removeCoord(index: number) {
  editor.coordinates.splice(index, 1);
}

export function clearEditor() {
  editor.coordinates = [];
  editor.name = '';
  editor.description = undefined;
  editor.preview = null;
  editor.selectedId = null;
}

export function setPreview(result: PathResult | null) {
  editor.preview = result;
}
```

---

## App.svelte（ルートコンポーネント）

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { initGeo } from '$lib/geo';
  import { editor, clearEditor } from '$lib/routeStore.svelte';
  import { api } from '$lib/api';
  import MapEditor from './components/MapEditor.svelte';
  import RouteForm from './components/RouteForm.svelte';
  import CoordinateList from './components/CoordinateList.svelte';
  import RouteHistory from './components/RouteHistory.svelte';
  import FileUpload from './components/FileUpload.svelte';

  let showFileUpload = $state(false);
  let error = $state('');

  onMount(async () => {
    await initGeo();
    await loadRoutes();
  });

  async function loadRoutes() {
    try {
      const routes = await api.routes.list();
      editor.savedRoutes = routes;
    } catch (e) {
      error = String(e);
    }
  }

  async function handleSave() {
    if (editor.coordinates.length < 2) {
      error = '2点以上の座標が必要です';
      return;
    }
    try {
      await api.routes.create({
        name: editor.name || '無題のルート',
        description: editor.description,
        division_km: editor.divisionKm,
        coordinates: editor.coordinates,
      });
      await loadRoutes();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="app">
  <header>
    <h1>Geo Route Studio</h1>
    {#if error}<p class="error">{error}</p>{/if}
  </header>

  <div class="layout">
    <main class="map-area">
      <MapEditor />
    </main>

    <aside class="sidebar">
      <RouteForm onSave={handleSave} />
      <button onclick={() => showFileUpload = true}>CSVインポート</button>
      <button onclick={clearEditor}>クリア</button>
      <CoordinateList />
      <RouteHistory onRefresh={loadRoutes} />
    </aside>
  </div>
</div>

{#if showFileUpload}
  <FileUpload
    onClose={() => showFileUpload = false}
    onImported={loadRoutes}
  />
{/if}

<style>
  .layout {
    display: grid;
    grid-template-columns: 1fr 320px;
    height: calc(100vh - 60px);
    gap: 0;
  }
  .sidebar {
    overflow-y: auto;
    padding: 1rem;
    border-left: 1px solid #ddd;
  }
</style>
```

---

## components/MapEditor.svelte

```svelte
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import L from 'leaflet';
  import 'leaflet/dist/leaflet.css';
  import { editor, addCoord, setPreview } from '$lib/routeStore.svelte';
  import { calculateRoute } from '$lib/geo';

  let mapEl: HTMLDivElement;
  let map: L.Map;
  let polyline: L.Polyline | null = null;
  let markers: L.Marker[] = [];

  onMount(() => {
    map = L.map(mapEl).setView([35.6762, 139.6503], 8);
    L.tileLayer('https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png', {
      attribution: '© OpenStreetMap contributors',
    }).addTo(map);

    map.on('click', (e: L.LeafletMouseEvent) => {
      addCoord(e.latlng.lat, e.latlng.lng);
    });

    return () => map.remove();
  });

  // 座標変更を監視してWASM計算 + 地図更新
  $effect(() => {
    const coords = editor.coordinates;
    updateMap(coords);

    if (coords.length >= 2) {
      const result = calculateRoute(coords, editor.divisionKm);
      setPreview(result);
    } else {
      setPreview(null);
    }
  });

  function updateMap(coords: typeof editor.coordinates) {
    // マーカー更新
    markers.forEach(m => map?.removeLayer(m));
    markers = coords.map(c => L.marker([c.latitude, c.longitude]).addTo(map));

    // ポリライン更新
    polyline?.remove();
    if (coords.length >= 2) {
      const latlngs: [number, number][] = coords.map(c => [c.latitude, c.longitude]);
      polyline = L.polyline(latlngs, { color: '#3388ff', weight: 3 }).addTo(map);
    }

    // 分割点（プレビュー）表示
    if (editor.preview && editor.preview.points.length > 0) {
      // 半透明の小さい円で分割点を表示
      editor.preview.points.forEach(p => {
        L.circleMarker([p.latitude, p.longitude], {
          radius: 3, color: '#ff7800', fillOpacity: 0.7,
        }).addTo(map);
      });
    }
  }
</script>

<div bind:this={mapEl} class="map"></div>

<style>
  .map { width: 100%; height: 100%; }
</style>
```

---

## components/RouteForm.svelte

```svelte
<script lang="ts">
  import { editor } from '$lib/routeStore.svelte';

  let { onSave }: { onSave: () => void } = $props();
</script>

<section>
  <h2>経路情報</h2>

  <label>
    名前
    <input bind:value={editor.name} placeholder="経路名を入力" />
  </label>

  <label>
    説明
    <input bind:value={editor.description} placeholder="任意" />
  </label>

  <label>
    分割間隔（km）
    <input
      type="range" min="0.1" max="50" step="0.1"
      bind:value={editor.divisionKm}
    />
    {editor.divisionKm.toFixed(1)} km
  </label>

  {#if editor.preview}
    <p class="info">
      総距離: <strong>{editor.preview.total_distance.toFixed(2)} km</strong> /
      分割点: <strong>{editor.preview.points.length} 点</strong>
    </p>
  {/if}

  <button onclick={onSave} disabled={editor.coordinates.length < 2}>
    保存
  </button>
</section>
```

---

## components/CoordinateList.svelte

```svelte
<script lang="ts">
  import { editor, removeCoord } from '$lib/routeStore.svelte';
</script>

<section>
  <h3>座標リスト（{editor.coordinates.length} 点）</h3>
  {#if editor.coordinates.length === 0}
    <p class="hint">地図をクリックして座標を追加</p>
  {:else}
    <table>
      <thead>
        <tr><th>#</th><th>緯度</th><th>経度</th><th></th></tr>
      </thead>
      <tbody>
        {#each editor.coordinates as coord, i}
          <tr>
            <td>{i + 1}</td>
            <td>{coord.latitude.toFixed(5)}</td>
            <td>{coord.longitude.toFixed(5)}</td>
            <td>
              <button onclick={() => removeCoord(i)}>×</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>
```

---

## components/RouteHistory.svelte

```svelte
<script lang="ts">
  import { editor } from '$lib/routeStore.svelte';
  import { api } from '$lib/api';

  let { onRefresh }: { onRefresh: () => Promise<void> } = $props();

  async function loadRoute(id: string) {
    const detail = await api.routes.get(id);
    editor.coordinates = detail.input_coordinates.map(([lon, lat]) => ({
      latitude: lat, longitude: lon,
    }));
    editor.name = detail.name;
    editor.description = detail.description;
    editor.divisionKm = detail.division_km;
    editor.selectedId = id;
  }

  async function deleteRoute(id: string) {
    if (!confirm('削除しますか？')) return;
    await api.routes.delete(id);
    await onRefresh();
    if (editor.selectedId === id) editor.selectedId = null;
  }
</script>

<section>
  <h3>保存済み経路</h3>
  {#each editor.savedRoutes as route}
    <div class="route-item" class:selected={route.id === editor.selectedId}>
      <button class="load-btn" onclick={() => loadRoute(route.id)}>
        <strong>{route.name}</strong>
        <small>{route.total_distance_km.toFixed(1)} km · {route.waypoint_count}点</small>
      </button>
      <button class="del-btn" onclick={() => deleteRoute(route.id)}>削除</button>
    </div>
  {:else}
    <p class="hint">保存済みの経路はありません</p>
  {/each}
</section>
```

---

## components/FileUpload.svelte（CSV/GPX/KMLインポートモーダル）

```svelte
<script lang="ts">
  import Papa from 'papaparse';
  import { api } from '$lib/api';

  let { onClose, onImported }: {
    onClose: () => void;
    onImported: () => Promise<void>;
  } = $props();

  let file = $state<File | null>(null);
  let name = $state('');
  let divisionKm = $state(1.0);
  let hasHeader = $state(true);
  let preview = $state<Array<{lat: number; lng: number}>>([]);
  let errorMsg = $state('');
  let loading = $state(false);
  let format = $state<'csv' | 'gpx' | 'kml'>('csv');

  function detectFormat(f: File): 'csv' | 'gpx' | 'kml' {
    const ext = f.name.split('.').pop()?.toLowerCase();
    if (ext === 'gpx') return 'gpx';
    if (ext === 'kml') return 'kml';
    return 'csv';
  }

  function handleFile(e: Event) {
    const input = e.target as HTMLInputElement;
    file = input.files?.[0] ?? null;
    if (!file) return;

    format = detectFormat(file);
    preview = [];
    errorMsg = '';

    if (format !== 'csv') return;

    Papa.parse(file, {
      header: hasHeader,
      dynamicTyping: true,
      skipEmptyLines: true,
      complete: (result) => {
        try {
          preview = (result.data as Record<string, unknown>[])
            .filter(r => r['latitude'] != null && r['longitude'] != null)
            .map(r => ({ lat: Number(r['latitude']), lng: Number(r['longitude']) }))
            .slice(0, 5);
          errorMsg = '';
        } catch (err) {
          errorMsg = 'CSVパースエラー';
        }
      },
      error: (err) => { errorMsg = err.message; },
    });
  }

  async function handleImport() {
    if (!file) return;
    loading = true;
    try {
      if (format === 'gpx') {
        await api.importGpx(file, name || undefined);
      } else if (format === 'kml') {
        await api.importKml(file, name || undefined);
      } else {
        await api.importCsv(file, name || 'インポートルート', divisionKm, hasHeader);
      }
      await onImported();
      onClose();
    } catch (e) {
      errorMsg = String(e);
    } finally {
      loading = false;
    }
  }
</script>

<div class="modal-overlay" onclick={onClose}>
  <div class="modal" onclick={(e) => e.stopPropagation()} role="dialog"
       tabindex="-1" aria-modal="true" aria-label="ファイルインポート">
    <h2>ファイルインポート</h2>

    <label>
      ファイル（CSV / GPX / KML）
      <input type="file" accept=".csv,.gpx,.kml" onchange={handleFile} />
    </label>
    <label>経路名<input bind:value={name} placeholder="インポートルート" /></label>

    {#if format === 'csv'}
      <label>
        分割間隔 (km)
        <input type="number" bind:value={divisionKm} min="0.1" max="100" step="0.1" />
      </label>
      <label>
        <input type="checkbox" bind:checked={hasHeader} /> ヘッダー行あり
      </label>
    {/if}

    {#if format === 'csv' && preview.length > 0}
      <p>プレビュー（最初の5行）:</p>
      <ul>{#each preview as p}<li>{p.lat}, {p.lng}</li>{/each}</ul>
    {/if}
    {#if errorMsg}<p class="error">{errorMsg}</p>{/if}

    <div class="actions">
      <button onclick={onClose}>キャンセル</button>
      <button onclick={handleImport} disabled={!file || loading}>
        {loading ? 'インポート中...' : 'インポート'}
      </button>
    </div>
  </div>
</div>
```

---

## データフロー

```
[地図クリック]
    │
    ▼
addCoord() → editor.coordinates 更新
    │
    ▼ ($effect で自動検知)
calculateRoute() [WASM] → editor.preview 更新
    │
    ▼
MapEditor が分割点を地図に描画（サーバー通信なし）

[保存ボタン]
    │
    ▼
api.routes.create() → POST /api/routes
    │
    ▼
サーバー側で geo_core 計算 + SurrealDB 保存
    │
    ▼
editor.savedRoutes 更新 → RouteHistory に反映
```

---

## 座標系の注意点（フロントエンド側）

| 場所 | 座標順 |
|---|---|
| Leaflet.js API | `[latitude, longitude]` |
| SurrealDB / GeoJSON | `[longitude, latitude]` |
| geo_core / WASM API | `latitude`, `longitude` 別々の引数または `{latitude, longitude}` |
| バックエンドAPIレスポンス `input_coordinates` | `[longitude, latitude]` ← 変換が必要 |

```typescript
// lib/utils/coords.ts

/** バックエンドの [lon, lat] → Leaflet の [lat, lng] */
export function toLatlng(pair: [number, number]): [number, number] {
  return [pair[1], pair[0]];
}

/** editor.coordinates（{lat,lng}） → バックエンドリクエスト形式 */
export function toApiCoord(c: { latitude: number; longitude: number }) {
  return { latitude: c.latitude, longitude: c.longitude };
}
```
