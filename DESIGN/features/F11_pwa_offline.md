# F11: オフライン対応 PWA (Progressive Web App)

## 概要

Svelte 5 SPA を完全な PWA に変換し、オフライン環境でもルート計算・閲覧・作成を可能にする機能。Service Worker によるキャッシュ戦略、IndexedDB によるローカルデータ永続化、オフライン操作のキュー管理と自動同期を実装する。

### 目的

- ネットワーク不安定・圏外環境でも Geo Route Studio の中核機能を利用可能にする
- 既存の WASM 演算（すでにローカル実行）の強みを最大活用する
- インストール可能なアプリとしてデスクトップ・モバイルに追加できるようにする

### スコープ

| 対象 | 内容 |
|------|------|
| Vite 設定 | `vite-plugin-pwa` 追加、Workbox 設定 |
| Web Manifest | `manifest.json` 生成、アイコン作成 |
| Service Worker | キャッシュ戦略 (WASM / Shell / Tiles / API) |
| IndexedDB | ルートキャッシュ + ペンディング操作キュー |
| UI | オンライン/オフラインバッジ、インストールバナー |
| テスト | Playwright オフラインテスト、Lighthouse PWA 監査 |

---

## アーキテクチャ

```
┌────────────────────────────────────────────────────────────────┐
│  ブラウザ                                                       │
│                                                                │
│  ┌───────────────────────────────────────────────────┐        │
│  │  Svelte 5 SPA                                     │        │
│  │   ├── routeStore.svelte.ts (ルート状態)            │        │
│  │   ├── offlineStore.svelte.ts (オフライン状態)       │        │
│  │   └── syncQueue.ts (ペンディング操作管理)           │        │
│  └───────────────────────────────────────────────────┘        │
│            ↕ idb-keyval / Dexie.js                            │
│  ┌───────────────────────────────────────────────────┐        │
│  │  IndexedDB                                        │        │
│  │   ├── routes (キャッシュ済みルート)                 │        │
│  │   └── pending_ops (オフライン操作キュー)            │        │
│  └───────────────────────────────────────────────────┘        │
│            ↕ fetch intercept                                  │
│  ┌───────────────────────────────────────────────────┐        │
│  │  Service Worker (Workbox)                         │        │
│  │   ├── CacheFirst: WASM ファイル                    │        │
│  │   ├── StaleWhileRevalidate: App Shell             │        │
│  │   ├── CacheFirst: Leaflet OSM タイル               │        │
│  │   └── NetworkFirst: /api/* (offline fallback)    │        │
│  └───────────────────────────────────────────────────┘        │
│            ↕ network (オンライン時のみ)                        │
└────────────────────────────────────────────────────────────────┘
                          ↓
              Axum backend (/api/*)
```

---

## 技術選定

### Service Worker 生成

| 選択肢 | 長所 | 短所 | 採用 |
|--------|------|------|------|
| `vite-plugin-pwa` (Workbox) | Vite と密結合、自動プリキャッシュ、型サポート | 設定が複雑 | 採用 |
| 手書き Service Worker | 完全制御 | ビルドハッシュ管理が困難 | 不採用 |
| `workbox-cli` 単体 | Workbox を直接利用 | Vite との統合が煩雑 | 不採用 |

**採用: `vite-plugin-pwa` + Workbox**

### IndexedDB ライブラリ

| 選択肢 | 長所 | 短所 | 採用 |
|--------|------|------|------|
| `idb-keyval` | 軽量 (~1KB)、シンプルな KV API | スキーマ管理なし、クエリ不可 | シンプルなキャッシュに採用 |
| `Dexie.js` | スキーマ定義、インデックス、TypeScript 対応 | idb-keyval より重い (~20KB) | ペンディングキューに採用 |
| `localforage` | 広い互換性 | 型定義が弱い | 不採用 |

**採用: `idb-keyval`（ルートキャッシュ）+ `Dexie.js`（操作キュー）の併用**

理由: ルートキャッシュは単純な read/write で済むが、操作キューはトランザクション・インデックスによる順序管理が必要。

---

## Web App Manifest 設計

### `public/manifest.json`

```json
{
  "name": "Geo Route Studio",
  "short_name": "GeoRoute",
  "description": "ルートを設計・保存・分析する地理計算アプリ",
  "start_url": "/",
  "display": "standalone",
  "orientation": "any",
  "theme_color": "#1a73e8",
  "background_color": "#ffffff",
  "lang": "ja",
  "icons": [
    {
      "src": "/icons/icon-192.png",
      "sizes": "192x192",
      "type": "image/png",
      "purpose": "any maskable"
    },
    {
      "src": "/icons/icon-512.png",
      "sizes": "512x512",
      "type": "image/png",
      "purpose": "any maskable"
    }
  ],
  "screenshots": [
    {
      "src": "/screenshots/desktop.png",
      "sizes": "1280x800",
      "type": "image/png",
      "form_factor": "wide"
    },
    {
      "src": "/screenshots/mobile.png",
      "sizes": "390x844",
      "type": "image/png",
      "form_factor": "narrow"
    }
  ],
  "categories": ["navigation", "utilities"],
  "shortcuts": [
    {
      "name": "新規ルート",
      "url": "/?new=1",
      "icons": [{ "src": "/icons/shortcut-new.png", "sizes": "96x96" }]
    }
  ]
}
```

### アイコン仕様

| ファイル | サイズ | 用途 |
|---------|------|------|
| `public/icons/icon-192.png` | 192×192 | Android ホーム画面 |
| `public/icons/icon-512.png` | 512×512 | スプラッシュ画面、マスカブル |
| `public/icons/shortcut-new.png` | 96×96 | ショートカットアイコン |
| `public/favicon.ico` | 32×32 | ブラウザタブ |

デザイン要件: 地図ピン + ルート線のシルエット、`#1a73e8` (Google Blue) ベース背景、`maskable` 対応（セーフゾーン: 80% 円内にコンテンツを収める）。

---

## Service Worker キャッシュ戦略

### vite.config.ts 設定

```typescript
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import wasm from 'vite-plugin-wasm';
import topLevelAwait from 'vite-plugin-top-level-await';
import { VitePWA } from 'vite-plugin-pwa';

export default defineConfig({
  plugins: [
    wasm(),
    topLevelAwait(),
    svelte(),
    VitePWA({
      registerType: 'autoUpdate',
      injectRegister: 'auto',
      workbox: {
        // App Shell: HTML / JS / CSS
        globPatterns: ['**/*.{js,css,html,ico,png,svg}'],

        // WASM ファイル: CacheFirst（変更頻度が低く大きい）
        // glob では .wasm を拾うため runtimeCaching で上書き
        runtimeCaching: [
          // WASM ファイル
          {
            urlPattern: /\.wasm$/,
            handler: 'CacheFirst',
            options: {
              cacheName: 'wasm-cache',
              expiration: {
                maxEntries: 20,
                maxAgeSeconds: 60 * 60 * 24 * 30, // 30日
              },
              cacheableResponse: { statuses: [0, 200] },
            },
          },
          // Leaflet OSM タイル
          {
            urlPattern: /^https:\/\/[abc]\.tile\.openstreetmap\.org\/.+\.png$/,
            handler: 'CacheFirst',
            options: {
              cacheName: 'tile-cache',
              expiration: {
                maxEntries: 500,
                maxAgeSeconds: 60 * 60 * 24 * 7, // 7日
              },
              cacheableResponse: { statuses: [0, 200] },
            },
          },
          // Mapzen 標高タイル (F10 連携)
          {
            urlPattern: /^https:\/\/s3\.amazonaws\.com\/elevation-tiles-prod\//,
            handler: 'CacheFirst',
            options: {
              cacheName: 'elevation-tile-cache',
              expiration: {
                maxEntries: 200,
                maxAgeSeconds: 60 * 60 * 24 * 90, // 90日（標高は変わらない）
              },
              cacheableResponse: { statuses: [0, 200] },
            },
          },
          // API エンドポイント: NetworkFirst + オフラインフォールバック
          {
            urlPattern: /^\/api\//,
            handler: 'NetworkFirst',
            options: {
              cacheName: 'api-cache',
              networkTimeoutSeconds: 5,
              expiration: {
                maxEntries: 100,
                maxAgeSeconds: 60 * 60 * 24, // 1日
              },
              cacheableResponse: { statuses: [200] },
            },
          },
        ],
        // App Shell HTML は StaleWhileRevalidate
        navigateFallback: '/index.html',
        navigateFallbackDenylist: [/^\/api\//],
      },
      manifest: false, // manifest.json は手動管理
      manifestFilename: 'manifest.json',
      includeAssets: ['favicon.ico', 'icons/*.png'],
      devOptions: {
        enabled: true, // 開発環境でも Service Worker を有効化
        type: 'module',
      },
    }),
  ],
});
```

### キャッシュ戦略まとめ

| リソース | 戦略 | キャッシュ名 | 有効期限 |
|---------|------|------------|--------|
| App Shell (HTML/JS/CSS) | StaleWhileRevalidate | workbox-precache | ビルドハッシュ管理 |
| WASM ファイル (.wasm) | CacheFirst | wasm-cache | 30日 |
| OSM タイル | CacheFirst | tile-cache | 7日・最大 500 枚 |
| 標高タイル | CacheFirst | elevation-tile-cache | 90日・最大 200 枚 |
| `/api/*` | NetworkFirst (5s timeout) | api-cache | 1日・最大 100 件 |

---

## オフラインデータストレージ設計

### IndexedDB スキーマ (`lib/db.ts`)

```typescript
import Dexie, { type Table } from 'dexie';

// ルートキャッシュの型（バックエンドの Route と対応）
export interface CachedRoute {
    id: string;
    name: string;
    waypoints: Array<{ latitude: number; longitude: number }>;
    total_distance_km: number;
    created_at: string;
    updated_at: string;
    synced_at: string; // IndexedDB に保存した時刻
}

// ペンディング操作の型
export type OperationType = 'create' | 'update' | 'delete';
export interface PendingOperation {
    id?: number;       // Dexie 自動採番
    type: OperationType;
    route_id: string;  // 対象ルートの ID（create の場合は仮 ID）
    payload: unknown;  // API リクエストボディ
    created_at: number; // タイムスタンプ (ms)
    retry_count: number;
}

export class GeoRouteDb extends Dexie {
    routes!: Table<CachedRoute, string>;
    pending_ops!: Table<PendingOperation, number>;

    constructor() {
        super('GeoRouteStudio');
        this.version(1).stores({
            routes: 'id, name, updated_at',
            pending_ops: '++id, type, route_id, created_at',
        });
    }
}

export const db = new GeoRouteDb();
```

### ルートキャッシュ操作 (`lib/routeCache.ts`)

```typescript
import { db, type CachedRoute } from './db';

/** バックエンドからルートを取得してキャッシュに保存する */
export async function fetchAndCacheRoutes(): Promise<CachedRoute[]> {
    const response = await fetch('/api/routes');
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const routes: CachedRoute[] = await response.json();
    await db.transaction('rw', db.routes, async () => {
        await db.routes.bulkPut(routes.map(r => ({
            ...r,
            synced_at: new Date().toISOString(),
        })));
    });
    return routes;
}

/** キャッシュからルートを取得する（オフラインフォールバック） */
export async function getCachedRoutes(): Promise<CachedRoute[]> {
    return db.routes.orderBy('updated_at').reverse().toArray();
}

/** キャッシュを更新する（オンライン操作成功後に呼ぶ） */
export async function upsertCachedRoute(route: CachedRoute): Promise<void> {
    await db.routes.put({ ...route, synced_at: new Date().toISOString() });
}

export async function deleteCachedRoute(id: string): Promise<void> {
    await db.routes.delete(id);
}
```

### ペンディング操作キュー (`lib/syncQueue.ts`)

```typescript
import { db, type PendingOperation, type OperationType } from './db';

/** オフライン操作をキューに追加する */
export async function enqueue(
    type: OperationType,
    route_id: string,
    payload: unknown
): Promise<void> {
    await db.pending_ops.add({
        type,
        route_id,
        payload,
        created_at: Date.now(),
        retry_count: 0,
    });
}

/** オンライン復帰時にキューを順番に処理する */
export async function flushQueue(
    onProgress?: (done: number, total: number) => void
): Promise<{ succeeded: number; failed: number }> {
    const ops = await db.pending_ops.orderBy('created_at').toArray();
    let succeeded = 0;
    let failed = 0;

    for (let i = 0; i < ops.length; i++) {
        const op = ops[i];
        onProgress?.(i, ops.length);
        try {
            await replayOperation(op);
            await db.pending_ops.delete(op.id!);
            succeeded++;
        } catch (e) {
            // リトライ回数を更新 (最大 3 回)
            await db.pending_ops.update(op.id!, {
                retry_count: (op.retry_count ?? 0) + 1,
            });
            // 3 回失敗したらキューから除去してエラーログ
            if ((op.retry_count ?? 0) >= 2) {
                console.error('操作のリプレイに失敗しました:', op, e);
                await db.pending_ops.delete(op.id!);
            }
            failed++;
        }
    }
    return { succeeded, failed };
}

async function replayOperation(op: PendingOperation): Promise<void> {
    switch (op.type) {
        case 'create':
            await fetch('/api/routes', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(op.payload),
            }).then(r => { if (!r.ok) throw new Error(`HTTP ${r.status}`); });
            break;
        case 'update':
            await fetch(`/api/routes/${op.route_id}`, {
                method: 'PUT',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(op.payload),
            }).then(r => { if (!r.ok) throw new Error(`HTTP ${r.status}`); });
            break;
        case 'delete':
            await fetch(`/api/routes/${op.route_id}`, {
                method: 'DELETE',
            }).then(r => { if (!r.ok) throw new Error(`HTTP ${r.status}`); });
            break;
    }
}
```

### コンフリクト解決戦略

**方針: last-write-wins (タイムスタンプ比較)**

```typescript
async function resolveConflict(
    localRoute: CachedRoute,
    serverRoute: CachedRoute
): Promise<CachedRoute> {
    const localTime = new Date(localRoute.updated_at).getTime();
    const serverTime = new Date(serverRoute.updated_at).getTime();
    // タイムスタンプが新しい方を採用する
    return localTime >= serverTime ? localRoute : serverRoute;
}
```

制約:
- 同一ルートをオフライン中に複数端末で編集した場合、後から同期した端末の変更が優先される
- 削除操作は常に優先（削除した後に編集操作があっても削除を適用）
- タイムスタンプはクライアント時刻に依存するため、極端な時刻ずれは手動解決を促すメッセージを表示

---

## オフライン状態管理

### `lib/offlineStore.svelte.ts`

```typescript
/** ネットワーク状態とオフライン操作の状態管理 */

let isOnline: boolean = $state(navigator.onLine);
let isSyncing: boolean = $state(false);
let pendingCount: number = $state(0);
let syncResult: { succeeded: number; failed: number } | null = $state(null);

// navigator.onLine + fetch プローブによる正確な検出
async function probeConnectivity(): Promise<boolean> {
    if (!navigator.onLine) return false;
    try {
        // 小さなエンドポイントに HEAD リクエスト（キャッシュバイパス）
        const controller = new AbortController();
        setTimeout(() => controller.abort(), 3000);
        const res = await fetch('/api/health', {
            method: 'HEAD',
            signal: controller.signal,
            cache: 'no-store',
        });
        return res.ok;
    } catch {
        return false;
    }
}

// オンライン復帰時の自動同期
window.addEventListener('online', async () => {
    const actuallyOnline = await probeConnectivity();
    if (!actuallyOnline) return;

    isOnline = true;
    isSyncing = true;
    pendingCount = await db.pending_ops.count();

    if (pendingCount > 0) {
        syncResult = await flushQueue((done, total) => {
            pendingCount = total - done;
        });
    }

    // サーバーから最新ルートを取得してキャッシュを更新
    await fetchAndCacheRoutes();
    isSyncing = false;
});

window.addEventListener('offline', () => {
    isOnline = false;
});

export { isOnline, isSyncing, pendingCount, syncResult };
```

---

## フロントエンド設計

### ファイル構成

```
frontend/src/
├── components/
│   ├── OnlineBadge.svelte        # オンライン/オフライン表示バッジ
│   ├── InstallBanner.svelte      # PWA インストールバナー
│   ├── SyncIndicator.svelte      # 同期中プログレスインジケーター
│   └── OfflineSaveButton.svelte  # オフライン保存ボタン（状態切り替え）
├── lib/
│   ├── db.ts                     # Dexie スキーマ定義
│   ├── routeCache.ts             # ルートキャッシュ CRUD
│   ├── syncQueue.ts              # ペンディング操作キュー
│   └── offlineStore.svelte.ts   # オフライン状態管理 (rune)
└── api.ts                        # REST クライアント（オフライン対応ラッパー）
```

### OnlineBadge.svelte

```svelte
<script lang="ts">
  import { isOnline, isSyncing, pendingCount } from '$lib/offlineStore.svelte';
</script>

<div class="online-badge" class:offline={!isOnline} class:syncing={isSyncing}>
  {#if isSyncing}
    <span class="icon spin">↻</span>
    <span>同期中 ({pendingCount}件残り)...</span>
  {:else if isOnline}
    <span class="icon">●</span>
    <span>オンライン</span>
    {#if pendingCount > 0}
      <span class="pending-badge">{pendingCount}</span>
    {/if}
  {:else}
    <span class="icon">○</span>
    <span>オフライン</span>
    {#if pendingCount > 0}
      <span class="pending-info">{pendingCount}件の変更が保留中</span>
    {/if}
  {/if}
</div>
```

### InstallBanner.svelte

```svelte
<script lang="ts">
  import { onMount } from 'svelte';

  let deferredPrompt: BeforeInstallPromptEvent | null = $state(null);
  let showBanner: boolean = $state(false);

  const DISMISSED_KEY = 'pwa_install_dismissed';

  onMount(() => {
    // 既に「表示しない」を選択している場合はスキップ
    if (localStorage.getItem(DISMISSED_KEY)) return;

    window.addEventListener('beforeinstallprompt', (e) => {
      e.preventDefault();
      deferredPrompt = e as BeforeInstallPromptEvent;
      showBanner = true;
    });
  });

  async function handleInstall() {
    if (!deferredPrompt) return;
    deferredPrompt.prompt();
    const { outcome } = await deferredPrompt.userChoice;
    deferredPrompt = null;
    showBanner = false;
    if (outcome === 'dismissed') {
      localStorage.setItem(DISMISSED_KEY, '1');
    }
  }

  function handleDismiss() {
    showBanner = false;
    localStorage.setItem(DISMISSED_KEY, '1');
  }
</script>

{#if showBanner}
  <div class="install-banner" role="banner">
    <div class="banner-content">
      <img src="/icons/icon-192.png" alt="Geo Route Studio" class="banner-icon" />
      <div class="banner-text">
        <strong>Geo Route Studio をインストール</strong>
        <p>オフラインでも使えるアプリとして追加できます</p>
      </div>
    </div>
    <div class="banner-actions">
      <button class="btn-secondary" onclick={handleDismiss}>後で</button>
      <button class="btn-primary" onclick={handleInstall}>インストール</button>
    </div>
  </div>
{/if}
```

### api.ts のオフライン対応ラッパー

```typescript
// 既存 api.ts を拡張し、オフライン時はキャッシュ/キューへフォールバック

import { isOnline } from './offlineStore.svelte';
import { getCachedRoutes, upsertCachedRoute, deleteCachedRoute } from './routeCache';
import { enqueue } from './syncQueue';

export async function getRoutes(): Promise<Route[]> {
    if (!isOnline) {
        // オフライン時はキャッシュから返す
        return getCachedRoutes();
    }
    // オンライン時はサーバーから取得し、キャッシュも更新
    const res = await fetch('/api/routes');
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const routes: Route[] = await res.json();
    for (const r of routes) await upsertCachedRoute(r);
    return routes;
}

export async function saveRoute(route: RouteInput): Promise<Route> {
    if (!isOnline) {
        // オフライン時: 仮 ID でキャッシュ保存 + キューに追加
        const tempId = `offline_${Date.now()}`;
        const tempRoute: Route = { ...route, id: tempId, created_at: new Date().toISOString(), updated_at: new Date().toISOString() };
        await upsertCachedRoute(tempRoute);
        await enqueue('create', tempId, route);
        return tempRoute;
    }
    // オンライン時
    const res = await fetch('/api/routes', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(route),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const saved: Route = await res.json();
    await upsertCachedRoute(saved);
    return saved;
}

export async function deleteRoute(id: string): Promise<void> {
    if (!isOnline) {
        await deleteCachedRoute(id);
        await enqueue('delete', id, null);
        return;
    }
    const res = await fetch(`/api/routes/${id}`, { method: 'DELETE' });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    await deleteCachedRoute(id);
}
```

---

## 実装ステップ

### Phase 1: Vite 設定 + Manifest (推定 0.5 日)

1. `npm install -D vite-plugin-pwa` を `frontend/` で実行
2. `vite.config.ts` に `VitePWA` プラグイン追加
3. `public/manifest.json` 作成
4. アイコンファイル生成（192×192, 512×512）
5. `index.html` に `<link rel="manifest">` と `<meta name="theme-color">` 追加
6. `npm run build` → `dist/` に `sw.js` と `manifest.json` が生成されることを確認

### Phase 2: Service Worker キャッシュ設定 (推定 1 日)

1. Workbox `runtimeCaching` 設定を `vite.config.ts` に追加
2. WASM キャッシュ確認（`.wasm` ファイルが `CacheFirst` で保存されること）
3. OSM タイルキャッシュ確認（Leaflet マップを表示後にオフラインでも表示されること）
4. API キャッシュ確認（`/api/routes` が `NetworkFirst` で動作すること）
5. Chrome DevTools Application → Cache Storage でキャッシュ内容を確認

### Phase 3: IndexedDB 設定 (推定 1 日)

1. `npm install dexie idb-keyval` を `frontend/` で実行
2. `lib/db.ts` でスキーマ定義
3. `lib/routeCache.ts` 実装
4. `lib/syncQueue.ts` 実装
5. 既存 `api.ts` に IndexedDB フォールバックを組み込む

### Phase 4: オフライン状態管理 (推定 0.5 日)

1. `lib/offlineStore.svelte.ts` 実装
2. `navigator.onLine` + fetch プローブの組み合わせ実装
3. `window.addEventListener('online', ...)` で自動同期トリガー

### Phase 5: UI コンポーネント (推定 1 日)

1. `OnlineBadge.svelte` 実装・ヘッダーに組み込み
2. `InstallBanner.svelte` 実装・`App.svelte` に組み込み
3. `SyncIndicator.svelte` 実装（同期中のプログレス表示）
4. `RouteForm.svelte` の保存ボタンを `OfflineSaveButton` に置き換え
5. オフライン時のルート一覧を IndexedDB から表示するよう `RouteHistory.svelte` を修正

### Phase 6: テスト + 最終確認 (推定 0.5 日)

1. Playwright オフラインテスト作成
2. Lighthouse PWA 監査実行（目標スコア: 100）
3. 手動オフラインテスト（機内モードで全機能確認）

---

## テスト計画

### 自動テスト: Playwright

```typescript
// tests/pwa_offline.spec.ts

import { test, expect } from '@playwright/test';

test.describe('PWA オフライン動作', () => {
    test('オフライン時にキャッシュ済みルートが表示される', async ({ page, context }) => {
        // オンラインでページを開き、ルートを読み込ませる
        await page.goto('/');
        await page.waitForSelector('[data-testid="route-list"]');

        // ネットワークをオフラインにする
        await context.setOffline(true);

        // ページリロード後もルートが表示されることを確認
        await page.reload();
        await expect(page.locator('[data-testid="route-list"]')).toBeVisible();
    });

    test('オフライン時にオフラインバッジが表示される', async ({ page, context }) => {
        await page.goto('/');
        await context.setOffline(true);

        // オフラインイベント発火を待つ
        await page.evaluate(() => window.dispatchEvent(new Event('offline')));
        await expect(page.locator('[data-testid="online-badge"]')).toHaveClass(/offline/);
        await expect(page.locator('[data-testid="online-badge"]')).toContainText('オフライン');
    });

    test('オフライン時にルートを保存するとキューに追加される', async ({ page, context }) => {
        await page.goto('/');
        await context.setOffline(true);
        await page.evaluate(() => window.dispatchEvent(new Event('offline')));

        // 新規ルート保存操作
        await page.click('[data-testid="add-waypoint"]');
        await page.click('[data-testid="save-route"]');

        // ペンディングカウントが増えることを確認
        await expect(page.locator('[data-testid="pending-count"]')).toBeVisible();
    });

    test('オンライン復帰時に自動同期が実行される', async ({ page, context }) => {
        // オフラインで保存操作を行う
        await page.goto('/');
        await context.setOffline(true);
        await page.evaluate(() => window.dispatchEvent(new Event('offline')));
        await page.click('[data-testid="save-route"]');

        // オンラインに戻す
        await context.setOffline(false);
        await page.evaluate(() => window.dispatchEvent(new Event('online')));

        // 同期インジケーターが表示される
        await expect(page.locator('[data-testid="sync-indicator"]')).toBeVisible();
        // 同期完了後に消える
        await expect(page.locator('[data-testid="sync-indicator"]')).not.toBeVisible({ timeout: 10000 });
    });

    test('WASM 計算がオフラインで動作する', async ({ page, context }) => {
        await page.goto('/');
        // WASM を確実にキャッシュさせる
        await page.waitForFunction(() => document.readyState === 'complete');

        await context.setOffline(true);
        await page.evaluate(() => window.dispatchEvent(new Event('offline')));
        await page.reload();

        // ウェイポイントを追加して距離計算を実行
        await page.click('[data-testid="add-waypoint"]'); // 複数ウェイポイント追加の操作
        // 距離が表示されることを確認（WASM 計算がオフラインで動作している証拠）
        await expect(page.locator('[data-testid="total-distance"]')).toBeVisible();
    });
});
```

### Lighthouse PWA 監査

```bash
# ビルド + ローカルサーバーで Lighthouse 実行
cd frontend
npm run build
npx lighthouse http://localhost:4173 \
    --only-categories=pwa \
    --output=html \
    --output-path=./lighthouse-pwa.html
```

目標スコア: **PWA 100点**

確認項目:
- Installable: manifest.json が有効、アイコンが存在する
- PWA Optimized: HTTPS (本番)、HTTPSリダイレクト、有効な apple-touch-icon
- Service Worker: 登録済み、オフラインフォールバック設定済み

### 手動テスト手順

1. Chrome で `http://localhost:5173` を開く
2. DevTools → Application → Service Workers で SW が `activated` になることを確認
3. DevTools → Application → Cache Storage でキャッシュが生成されることを確認
4. Leaflet マップを操作してタイルを複数枚キャッシュに入れる
5. DevTools → Network → Offline にチェック
6. ページをリロード → App Shell が表示されることを確認
7. キャッシュ済みタイルが表示されることを確認
8. 新規ルート保存 → ヘッダーのバッジに「オフライン」と「1件保留中」が表示されることを確認
9. Offline チェックを外す → 自動同期が実行されることを確認
10. DevTools → Application → Manifest → "Add to homescreen" をクリック → インストール確認

---

## ブラウザ互換性

| ブラウザ | バージョン | Service Worker | IndexedDB | Installable | 備考 |
|---------|-----------|---------------|-----------|------------|------|
| Chrome / Chromium | 67+ | ○ | ○ | ○ | 主要動作環境 |
| Edge | 79+ | ○ | ○ | ○ | Chromium ベース |
| Firefox | 44+ | ○ | ○ | ○ | インストールは Firefox 85+ |
| Safari / iOS Safari | 11.1+ | ○ | ○ | △ | iOS は制限あり（後述） |
| Chrome Android | 67+ | ○ | ○ | ○ | モバイル推奨環境 |
| Samsung Internet | 5+ | ○ | ○ | ○ | |

### Safari / iOS 特有の制限

| 制限事項 | 影響 | 対策 |
|---------|------|------|
| Service Worker のキャッシュ上限: ~50MB | タイルキャッシュが制限に達する可能性 | `maxEntries: 200` に制限し定期削除 |
| `beforeinstallprompt` 非対応 | カスタムインストールバナー非表示 | iOS 向けに「ホームに追加」手順を別途表示 |
| IndexedDB の Storage Policy | バックグラウンドでの IndexedDB アクセスが制限される場合がある | `navigator.storage.persist()` を呼び出してパーシスタントストレージを要求 |
| SW 更新の遅延 | SW が古いバージョンのまま残る場合がある | `skipWaiting()` と `clients.claim()` を SW に設定 |

```typescript
// iOS ユーザー向けインストール案内
// InstallBanner.svelte 内で検出
const isIos = /iphone|ipad|ipod/i.test(navigator.userAgent);
const isInStandaloneMode = ('standalone' in navigator) && (navigator as SafariNavigator).standalone;

if (isIos && !isInStandaloneMode) {
    // "Safari の共有 → ホーム画面に追加" の手順を案内するモーダルを表示
}
```

---

## 技術的リスク

### リスク 1: Service Worker の更新タイミング問題 (中)

**問題**: Service Worker は登録後に「古い SW を削除 → 新しい SW を有効化」する際、ユーザーがページを閉じて再開するまで旧バージョンが残る。新しいデプロイが即座に反映されない。

**対策**:
- `registerType: 'autoUpdate'` で自動更新を設定
- Service Worker 内で `skipWaiting()` + `clients.claim()` を設定（Workbox の `clientsClaim: true`）
- 更新検出時に「新しいバージョンが利用可能です。再読み込みしますか？」トーストを表示

```typescript
// main.ts
import { registerSW } from 'virtual:pwa-register';
registerSW({
    onNeedRefresh() {
        // トーストで通知 → ユーザーが承認したら updateSW() を呼ぶ
    },
    onOfflineReady() {
        console.log('オフライン利用可能になりました');
    },
});
```

### リスク 2: WASM ファイルのキャッシュ不整合 (中)

**問題**: WASM ファイルが更新されたのに Service Worker のキャッシュが古いファイルを返し続ける可能性がある。

**対策**:
- Vite のビルドハッシュ（`geo_wasm_bg-[hash].wasm` など）により、更新時に URL が変わるためキャッシュミスになる
- プリキャッシュリストに WASM を含めることで新規ビルド時に自動更新される

### リスク 3: オフライン仮 ID と本番 ID の不一致 (高)

**問題**: オフライン中に `offline_1234567890` のような仮 ID でルートを保存し、同期時にバックエンドが正規 ID を返すと、IndexedDB のキャッシュが古い仮 ID のまま残ることがある。

**対策**:

```typescript
// syncQueue.ts の create 操作処理後
const savedRoute: Route = await replayCreateOperation(op);
// 仮 ID でキャッシュされていたものを削除し、正規 ID で再保存
await deleteCachedRoute(op.route_id); // 仮 ID 削除
await upsertCachedRoute(savedRoute);   // 正規 ID で保存
```

### リスク 4: IndexedDB クォータ超過 (低)

**問題**: 多数のルートを長期間保存すると IndexedDB のストレージクォータを超える可能性がある。

**対策**:
- アプリ初期化時に `navigator.storage.estimate()` でクォータを確認
- 容量の 80% を超えた場合に古いルートの削除を促す通知を表示
- `navigator.storage.persist()` でパーシスタントストレージを要求（ブラウザによる自動削除を防ぐ）

### リスク 5: CORS とオフラインフォールバックの競合 (低)

**問題**: Mapzen タイルなどのサードパーティリソースは CORS ヘッダーが付いていないものがある。Service Worker の `CacheFirst` でキャッシュした後、CORS なしで取得したレスポンスが `opaque` になり、Service Worker 側での検査が不可能になる場合がある。

**対策**:
- `cacheableResponse: { statuses: [0, 200] }` で `status: 0`（opaque レスポンス）もキャッシュ対象にする（Workbox のデフォルト設定と同じ）
- 既に Mapzen タイルは `cors` モードで取得しているため問題は発生しない想定。変更時は確認する。

---

## フォールバック戦略

```
Service Worker 登録試行
    │
    ├── 成功
    │    ├── オンライン時: 通常動作 + バックグラウンドキャッシュ更新
    │    └── オフライン時: キャッシュから App Shell + タイル提供
    │         ├── /api/* はキャッシュから提供（最大1日前のデータ）
    │         └── IndexedDB からルート一覧を表示
    │
    └── 失敗 (ブラウザ非対応 or HTTPS 非対応)
         └── 通常の SPA として動作（オフライン機能なし）
              ※ OnlineBadge は常にオンライン表示
              ※ InstallBanner は非表示
```

Service Worker が未サポートの場合でも、アプリの全機能はオンライン環境で利用可能。PWA は「オフライン対応」という追加機能として設計し、非対応環境でも機能退行を起こさない。

---

## 今後の拡張候補

- **バックグラウンド同期 (Background Sync API)**: `SyncManager` を用いて、アプリが閉じている状態でも復帰時に自動同期する
- **プッシュ通知**: 他ユーザーにルートを共有された際の通知
- **Periodic Background Sync**: 定期的にサーバーからルートを取得してキャッシュを最新に保つ
- **ストレージ管理 UI**: IndexedDB の使用量とキャッシュ状況を設定画面で確認・削除できるようにする
