<script lang="ts">
  import { editor } from '../lib/routeStore.svelte';
  import { api } from '../lib/api';
  import ShareModal from './ShareModal.svelte';
  const { exportRoute } = api;

  let { onRefresh }: { onRefresh: () => Promise<void> } = $props();

  let error = $state('');
  // confirm() の代わりにインライン確認。null = 確認なし、string = 確認待ちのID
  let pendingDeleteId = $state<string | null>(null);
  let shareRouteId = $state<string | null>(null);

  async function loadRoute(id: string) {
    console.log('[RouteHistory] loadRoute id:', id);
    try {
      const detail = await api.routes.get(id);
      console.log('[RouteHistory] loadRoute detail:', detail);
      // input_coordinates は [longitude, latitude] (GeoJSON) → latitude/longitude へ変換
      editor.coordinates = detail.input_coordinates.map(([lon, lat]) => ({
        latitude: lat,
        longitude: lon,
      }));
      editor.name = detail.name;
      editor.description = detail.description;
      editor.divisionKm = detail.division_km;
      editor.selectedId = id;
      error = '';
    } catch (e) {
      console.error('[RouteHistory] loadRoute error:', e);
      error = String(e);
    }
  }

  async function handleExport(id: string, fmt: 'gpx' | 'kml' | 'geojson') {
    try {
      const blob = await exportRoute(id, fmt);
      const ext = fmt === 'geojson' ? 'geojson' : fmt;
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `route.${ext}`;
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
    } catch (e) {
      error = e instanceof Error ? e.message : 'Export failed';
    }
  }

  async function confirmDelete() {
    console.log('[RouteHistory] confirmDelete pendingDeleteId:', pendingDeleteId);
    if (!pendingDeleteId) return;
    const id = pendingDeleteId;
    pendingDeleteId = null;
    try {
      await api.routes.delete(id);
      console.log('[RouteHistory] delete ok, refreshing...');
      await onRefresh();
      if (editor.selectedId === id) editor.selectedId = null;
      error = '';
    } catch (e) {
      console.error('[RouteHistory] confirmDelete error:', e);
      error = String(e);
    }
  }
</script>

<section class="route-history">
  <h3>保存済み経路</h3>
  {#if error}<p class="error">{error}</p>{/if}
  {#if editor.savedRoutes.length === 0}
    <p class="hint">保存済みの経路はありません</p>
  {:else}
    {#each editor.savedRoutes as route}
      <div class="route-item" class:selected={route.id === editor.selectedId}>
        <div class="route-row">
          <button class="load-btn" onclick={() => loadRoute(route.id)}>
            <span class="route-name">{route.name}</span>
            <span class="route-meta">
              {route.total_distance_km.toFixed(1)} km · {route.waypoint_count}点
            </span>
          </button>
          <button class="share-btn" onclick={() => (shareRouteId = route.id)}>共有</button>
          {#if pendingDeleteId === route.id}
            <div class="confirm-row">
              <span class="confirm-label">削除?</span>
              <button class="confirm-yes" onclick={confirmDelete}>はい</button>
              <button class="confirm-no" onclick={() => (pendingDeleteId = null)}>いいえ</button>
            </div>
          {:else}
            <button class="del-btn" onclick={() => (pendingDeleteId = route.id)}>削除</button>
          {/if}
        </div>
        <div class="export-group">
          <button class="compare-btn" onclick={() => { editor.compareMode = true; }}>比較</button>
          <button class="export-btn" onclick={() => handleExport(route.id, 'gpx')}>GPX</button>
          <button class="export-btn" onclick={() => handleExport(route.id, 'kml')}>KML</button>
          <button class="export-btn" onclick={() => handleExport(route.id, 'geojson')}>GeoJSON</button>
        </div>
      </div>
    {/each}
  {/if}
</section>

{#if shareRouteId}
  <ShareModal
    onClose={() => (shareRouteId = null)}
    mode="server"
    routeId={shareRouteId}
  />
{/if}

<style>
  .route-history {
    border: 1px solid #ddd;
    border-radius: 6px;
    padding: 0.75rem;
  }
  h3 {
    font-size: 0.85rem;
    margin-bottom: 0.4rem;
    color: #2c3e50;
  }
  .hint {
    font-size: 0.8rem;
    color: #999;
  }
  .error {
    font-size: 0.8rem;
    color: #e74c3c;
  }
  .route-item {
    border-radius: 4px;
    margin-bottom: 4px;
    border: 1px solid #eee;
    overflow: hidden;
  }
  .route-item.selected {
    border-color: #3388ff;
    background: #f0f7ff;
  }
  .route-row {
    display: flex;
    align-items: center;
  }
  .load-btn {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 0.4rem 0.5rem;
    background: none;
    border: none;
    cursor: pointer;
    text-align: left;
    min-width: 0;
  }
  .load-btn:hover {
    background: #f5f5f5;
  }
  .route-name {
    font-size: 0.85rem;
    font-weight: bold;
    color: #2c3e50;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }
  .route-meta {
    font-size: 0.75rem;
    color: #777;
  }
  .export-group {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0.2rem 0.5rem;
    border-top: 1px solid #f0f0f0;
  }
  .compare-btn {
    padding: 0.15rem 0.4rem;
    background: #eff6ff;
    border: 1px solid #2563EB;
    border-radius: 3px;
    cursor: pointer;
    font-size: 0.7rem;
    color: #2563EB;
  }
  .compare-btn:hover {
    background: #dbeafe;
    color: #1d4ed8;
  }
  .export-btn {
    padding: 0.15rem 0.4rem;
    background: #f8f9fa;
    border: 1px solid #ccc;
    border-radius: 3px;
    cursor: pointer;
    font-size: 0.7rem;
    color: #555;
  }
  .export-btn:hover {
    background: #e9ecef;
    color: #2c3e50;
  }
  .share-btn {
    padding: 0.4rem 0.5rem;
    background: none;
    border: none;
    border-left: 1px solid #eee;
    color: #2c3e50;
    cursor: pointer;
    font-size: 0.75rem;
    flex-shrink: 0;
  }
  .share-btn:hover {
    background: #f0f7ff;
    color: #1a6bc4;
  }
  .del-btn {
    padding: 0.4rem 0.5rem;
    background: none;
    border: none;
    border-left: 1px solid #eee;
    color: #e74c3c;
    cursor: pointer;
    font-size: 0.8rem;
    flex-shrink: 0;
  }
  .del-btn:hover {
    background: #fff0f0;
  }
  .confirm-row {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 4px;
    border-left: 1px solid #eee;
    flex-shrink: 0;
  }
  .confirm-label {
    font-size: 0.75rem;
    color: #e74c3c;
  }
  .confirm-yes {
    padding: 2px 6px;
    background: #e74c3c;
    color: white;
    border: none;
    border-radius: 3px;
    cursor: pointer;
    font-size: 0.75rem;
  }
  .confirm-yes:hover {
    background: #c0392b;
  }
  .confirm-no {
    padding: 2px 6px;
    background: #eee;
    color: #555;
    border: none;
    border-radius: 3px;
    cursor: pointer;
    font-size: 0.75rem;
  }
  .confirm-no:hover {
    background: #ddd;
  }
</style>
