<script lang="ts">
  import { editor } from '../lib/routeStore.svelte';
  import { api } from '../lib/api';
  import { corridorAnalysis } from '../lib/geo';

  let loading = $state(false);
  let error = $state('');

  function exitCompare() {
    editor.compareMode = false;
    editor.compareRouteAId = null;
    editor.compareRouteBId = null;
    editor.compareRouteAWaypoints = null;
    editor.compareRouteBWaypoints = null;
    editor.compareResult = null;
  }

  async function selectRoute(slot: 'A' | 'B', id: string) {
    if (slot === 'A') editor.compareRouteAId = id;
    else editor.compareRouteBId = id;

    // Fetch waypoints
    try {
      const route = await api.routes.get(id);
      const waypoints = (route.waypoints || []).map((w: {latitude: number; longitude: number}) => ({
        latitude: w.latitude,
        longitude: w.longitude,
      }));
      if (slot === 'A') editor.compareRouteAWaypoints = waypoints;
      else editor.compareRouteBWaypoints = waypoints;
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to load route';
    }
  }

  async function runComparison() {
    if (!editor.compareRouteAWaypoints || !editor.compareRouteBWaypoints) return;
    loading = true;
    error = '';
    try {
      const result = corridorAnalysis(
        editor.compareRouteAWaypoints,
        editor.compareRouteBWaypoints
      );
      editor.compareResult = result;
    } catch (e) {
      error = e instanceof Error ? e.message : 'Analysis failed';
    } finally {
      loading = false;
    }
  }

  // Auto-run when both routes selected
  $effect(() => {
    if (editor.compareRouteAWaypoints && editor.compareRouteBWaypoints) {
      runComparison();
    }
  });
</script>

<section class="compare-panel">
  <div class="panel-header">
    <h2>ルート比較</h2>
    <button class="exit-btn" onclick={exitCompare}>閉じる</button>
  </div>

  <div class="route-selectors">
    <div class="route-slot">
      <span class="slot-label" style="color: #2563EB">ルートA</span>
      <select onchange={(e) => selectRoute('A', (e.target as HTMLSelectElement).value)}>
        <option value="">選択...</option>
        {#each editor.savedRoutes as route}
          <option value={route.id} selected={editor.compareRouteAId === route.id}>
            {route.name}
          </option>
        {/each}
      </select>
    </div>
    <div class="route-slot">
      <span class="slot-label" style="color: #EA580C">ルートB</span>
      <select onchange={(e) => selectRoute('B', (e.target as HTMLSelectElement).value)}>
        <option value="">選択...</option>
        {#each editor.savedRoutes as route}
          <option value={route.id} selected={editor.compareRouteBId === route.id}>
            {route.name}
          </option>
        {/each}
      </select>
    </div>
  </div>

  {#if loading}
    <p class="status">解析中...</p>
  {:else if error}
    <p class="error">{error}</p>
  {:else if editor.compareResult}
    <div class="results">
      <h3>偏差解析</h3>
      <table>
        <tbody>
          <tr><td>最大偏差</td><td>{editor.compareResult.max_deviation_km.toFixed(2)} km</td></tr>
          <tr><td>平均偏差</td><td>{editor.compareResult.avg_deviation_km.toFixed(2)} km</td></tr>
          <tr><td>解析点数</td><td>{editor.compareResult.deviations.length} 点</td></tr>
        </tbody>
      </table>

      <label class="threshold-row">
        乖離閾値
        <div class="range-row">
          <input type="range" min="0.1" max="10" step="0.1" bind:value={editor.compareThreshold} />
          <span>{editor.compareThreshold.toFixed(1)} km</span>
        </div>
      </label>
    </div>
  {/if}
</section>

<style>
  .compare-panel {
    padding: 0.75rem;
  }
  .panel-header {
    display: flex; justify-content: space-between; align-items: center;
    margin-bottom: 0.5rem;
  }
  .panel-header h2 { font-size: 0.95rem; margin: 0; color: #2c3e50; }
  .exit-btn {
    background: #e74c3c; color: white; border: none; border-radius: 4px;
    padding: 0.2rem 0.5rem; font-size: 0.78rem; cursor: pointer;
  }
  .route-selectors { display: flex; flex-direction: column; gap: 0.4rem; margin-bottom: 0.5rem; }
  .route-slot { display: flex; align-items: center; gap: 0.4rem; }
  .slot-label { font-size: 0.78rem; font-weight: 600; width: 3.5rem; }
  select {
    flex: 1; padding: 0.3rem; border: 1px solid #ccc; border-radius: 4px; font-size: 0.8rem;
  }
  .results { font-size: 0.8rem; }
  .results h3 { font-size: 0.85rem; margin: 0.5rem 0 0.3rem; color: #2c3e50; }
  table { width: 100%; }
  td { padding: 0.2rem 0; }
  td:first-child { color: #666; }
  td:last-child { text-align: right; font-weight: 500; }
  .threshold-row { display: block; margin-top: 0.5rem; font-size: 0.78rem; color: #555; }
  .range-row { display: flex; align-items: center; gap: 0.5rem; }
  .range-row input { flex: 1; }
  .range-row span { width: 3rem; text-align: right; font-size: 0.8rem; }
  .status { color: #666; font-size: 0.8rem; }
  .error { color: #e74c3c; font-size: 0.8rem; }
</style>
