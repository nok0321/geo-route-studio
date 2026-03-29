<script lang="ts">
  import { editor, applyCachedRoute, isPrefetching } from '../lib/routeStore.svelte';
  import type { RoutingMode } from '../lib/routeStore.svelte';
  import { compareDistanceMethods } from '../lib/geo';
  import type { DistanceMethod, MethodComparisonResult } from '../lib/geo';
  import ShareModal from './ShareModal.svelte';

  let { onSave }: { onSave: () => void } = $props();
  let showShare = $state(false);
  /** 代替ルートの色パレット（MapEditorと同期） */
  const ALT_ROUTE_COLORS = ['#e67e22', '#8e44ad', '#16a085'];
  let comparisonResult = $state<MethodComparisonResult | null>(null);

  /** 所要時間（秒）を「X 時間 Y 分」形式にフォーマット */
  function formatDuration(seconds: number): string {
    const minutes = Math.round(seconds / 60);
    if (minutes < 60) return `約 ${minutes} 分`;
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    return m === 0 ? `約 ${h} 時間` : `約 ${h} 時間 ${m} 分`;
  }

  function handleRoutingModeChange(mode: RoutingMode) {
    editor.routingMode = mode;
    if (mode !== 'straight') {
      // キャッシュにヒットすれば即表示、なければ loading 状態で待つ
      const hit = applyCachedRoute(mode as 'car' | 'foot');
      if (!hit) {
        editor.roadRoute = null;
        editor.routingError = null;
        if (editor.coordinates.length >= 2) {
          editor.routingLoading = isPrefetching(mode as 'car' | 'foot');
        }
      }
    }
  }

  function handleMethodChange(method: DistanceMethod) {
    editor.distanceMethod = method;
    updateComparison();
  }

  function updateComparison() {
    if (editor.coordinates.length >= 2) {
      const first = editor.coordinates[0];
      const last = editor.coordinates[editor.coordinates.length - 1];
      comparisonResult = compareDistanceMethods(
        first.latitude, first.longitude,
        last.latitude, last.longitude
      );
    } else {
      comparisonResult = null;
    }
  }

  $effect(() => {
    // 座標変更時に比較結果も更新（coordinates.lengthを参照してreactivityを確保）
    if (editor.coordinates.length >= 0 && editor.distanceMethod === 'vincenty') {
      updateComparison();
    } else {
      comparisonResult = null;
    }
  });
</script>

<section class="route-form">
  <h2>経路情報</h2>

  <label>
    名前
    <input bind:value={editor.name} placeholder="経路名を入力" />
  </label>

  <label>
    説明
    <input bind:value={editor.description} placeholder="任意" />
  </label>

  <!-- 経路モード選択 -->
  <div class="method-selector">
    <span class="method-label">経路モード</span>
    <div class="toggle-group" role="radiogroup">
      <button
        role="radio"
        aria-checked={editor.routingMode === 'straight'}
        onclick={() => handleRoutingModeChange('straight')}
        class:active={editor.routingMode === 'straight'}
      >
        直線
      </button>
      <button
        role="radio"
        aria-checked={editor.routingMode === 'car'}
        onclick={() => handleRoutingModeChange('car')}
        class:active={editor.routingMode === 'car'}
      >
        車
      </button>
      <button
        role="radio"
        aria-checked={editor.routingMode === 'foot'}
        onclick={() => handleRoutingModeChange('foot')}
        class:active={editor.routingMode === 'foot'}
      >
        徒歩
      </button>
    </div>
  </div>

  <label>
    分割間隔（km）
    <div class="range-row">
      <input
        type="range"
        min="0.1"
        max="50"
        step="0.1"
        bind:value={editor.divisionKm}
      />
      <span class="range-val">{editor.divisionKm.toFixed(1)} km</span>
    </div>
  </label>

  {#if editor.routingMode === 'straight'}
  <div class="method-selector">
    <span class="method-label">計算方式</span>
    <div class="toggle-group" role="radiogroup">
      <button
        role="radio"
        aria-checked={editor.distanceMethod === 'haversine'}
        onclick={() => handleMethodChange('haversine')}
        class:active={editor.distanceMethod === 'haversine'}
      >
        Haversine
      </button>
      <button
        role="radio"
        aria-checked={editor.distanceMethod === 'vincenty'}
        onclick={() => handleMethodChange('vincenty')}
        class:active={editor.distanceMethod === 'vincenty'}
      >
        Vincenty
      </button>
    </div>
  </div>
  {/if}

  <div class="overlay-toggles">
    <label class="checkbox-row">
      <input type="checkbox" bind:checked={editor.showRouteComparison} />
      <span>大圏 vs 等角航路</span>
    </label>
    <label class="checkbox-row">
      <input type="checkbox" bind:checked={editor.showVoronoi} />
      <span>ボロノイ分割</span>
    </label>
    <label class="checkbox-row">
      <input type="checkbox" bind:checked={editor.showDelaunay} />
      <span>ドロネー三角形</span>
    </label>
  </div>

  {#if editor.routingMode === 'straight'}
    {#if editor.preview}
      <p class="info">
        総距離: <strong>{editor.preview.total_distance.toFixed(2)} km</strong> /
        分割点: <strong>{editor.preview.points.length} 点</strong>
      </p>
    {/if}
  {:else}
    {#if editor.routingLoading}
      <p class="info loading">ルート計算中...</p>
    {:else if editor.routingError}
      <p class="info error">{editor.routingError}</p>
    {:else if editor.roadRoute}
      <div class="road-info">
        <p class="info route-primary">
          最短ルート: <strong>{(editor.roadRoute.distance_m / 1000).toFixed(1)} km</strong>
          / <strong>{formatDuration(editor.roadRoute.duration_s)}</strong>
        </p>
        {#each editor.roadRoute.alternatives as alt, i}
          <p class="info route-alt" style="border-left-color: {ALT_ROUTE_COLORS[i % ALT_ROUTE_COLORS.length]}">
            代替 {i + 1}: <strong>{(alt.distance_m / 1000).toFixed(1)} km</strong>
            / <strong>{formatDuration(alt.duration_s)}</strong>
          </p>
        {/each}
        <p class="info muted" style="font-size:0.72rem">
          区間: {editor.roadRoute.legs.length}
        </p>
      </div>
    {:else if editor.coordinates.length >= 2}
      <p class="info muted">地図上にルートが表示されます</p>
    {/if}
  {/if}

  {#if editor.distanceMethod === 'vincenty' && comparisonResult}
    <div class="accuracy-panel">
      <h4>精度比較</h4>
      <table>
        <tbody>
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
            <tr class="diff-row">
              <td>差分</td>
              <td>{comparisonResult.difference_m.toFixed(1)} m
                （{comparisonResult.difference_percent?.toFixed(4)}%）
              </td>
            </tr>
          {/if}
        </tbody>
      </table>
      {#if comparisonResult.vincenty_km === null}
        <p class="warning">
          対蹠点付近のためVincenty計算が収束しませんでした。Haversineで代替します。
        </p>
      {/if}
    </div>
  {/if}

  <div class="btn-row">
    <button onclick={onSave} disabled={editor.coordinates.length < 2} class="save-btn">
      保存
    </button>
    <button
      onclick={() => (showShare = true)}
      disabled={editor.coordinates.length < 2}
      class="share-btn"
    >
      共有
    </button>
  </div>
</section>

{#if showShare}
  <ShareModal onClose={() => (showShare = false)} mode="hash" />
{/if}

<style>
  .route-form {
    border: 1px solid #ddd;
    border-radius: 6px;
    padding: 0.75rem;
  }
  h2 {
    font-size: 0.95rem;
    margin-bottom: 0.5rem;
    color: #2c3e50;
  }
  label {
    display: block;
    font-size: 0.8rem;
    color: #555;
    margin-bottom: 0.4rem;
  }
  input:not([type='range']):not([type='checkbox']) {
    width: 100%;
    padding: 0.3rem 0.5rem;
    border: 1px solid #ccc;
    border-radius: 4px;
    font-size: 0.85rem;
    margin-top: 2px;
  }
  .range-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-top: 2px;
  }
  input[type='range'] {
    flex: 1;
  }
  .range-val {
    font-size: 0.85rem;
    white-space: nowrap;
    width: 4rem;
    text-align: right;
  }
  .info {
    font-size: 0.8rem;
    color: #444;
    background: #f0f7ff;
    border-radius: 4px;
    padding: 0.3rem 0.5rem;
    margin-bottom: 0.4rem;
  }
  .info.loading {
    color: #666;
    background: #f5f5f5;
  }
  .info.error {
    color: #c0392b;
    background: #fdf0f0;
  }
  .info.muted {
    color: #888;
    background: #f8f8f8;
  }
  .road-info .info {
    margin-bottom: 0.2rem;
  }
  .route-primary {
    background: #e8f4fd;
    border-left: 3px solid #3388ff;
    padding-left: 0.5rem;
  }
  .route-alt {
    background: #fdf6ee;
    border-left: 3px solid #e67e22;
    padding-left: 0.5rem;
    color: #555;
  }
  .btn-row {
    display: flex;
    gap: 0.4rem;
  }
  .save-btn {
    flex: 1;
    padding: 0.4rem;
    background: #2c3e50;
    color: white;
    border: none;
    border-radius: 4px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .save-btn:disabled {
    background: #aaa;
    cursor: not-allowed;
  }
  .save-btn:hover:not(:disabled) {
    background: #34495e;
  }
  .share-btn {
    padding: 0.4rem 0.8rem;
    background: white;
    color: #2c3e50;
    border: 1px solid #2c3e50;
    border-radius: 4px;
    cursor: pointer;
    font-size: 0.85rem;
    white-space: nowrap;
  }
  .share-btn:disabled {
    color: #aaa;
    border-color: #aaa;
    cursor: not-allowed;
  }
  .share-btn:hover:not(:disabled) {
    background: #f0f3f5;
  }

  /* 計算方式セレクター */
  .method-selector {
    margin-bottom: 0.4rem;
  }
  .method-label {
    font-size: 0.8rem;
    color: #555;
    display: block;
    margin-bottom: 4px;
  }
  .toggle-group {
    display: flex;
    gap: 0;
    border: 1px solid #ccc;
    border-radius: 4px;
    overflow: hidden;
  }
  .toggle-group button {
    flex: 1;
    padding: 0.3rem 0.4rem;
    border: none;
    background: #f5f5f5;
    color: #555;
    font-size: 0.78rem;
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }
  .toggle-group button:not(:last-child) {
    border-right: 1px solid #ccc;
  }
  .toggle-group button.active {
    background: #2c3e50;
    color: white;
  }
  .toggle-group button:hover:not(.active) {
    background: #e0e0e0;
  }

  /* 精度比較パネル */
  .accuracy-panel {
    font-size: 0.78rem;
    background: #f8fdf0;
    border: 1px solid #d4e6b5;
    border-radius: 4px;
    padding: 0.4rem 0.5rem;
    margin-bottom: 0.4rem;
  }
  .accuracy-panel h4 {
    margin: 0 0 0.25rem 0;
    font-size: 0.8rem;
    color: #2c3e50;
  }
  .accuracy-panel table {
    width: 100%;
    font-size: 0.75rem;
  }
  .accuracy-panel td {
    padding: 0.1rem 0;
  }
  .accuracy-panel td:first-child {
    color: #666;
    width: 5rem;
  }
  .diff-row td {
    color: #c0392b;
    font-weight: 600;
  }
  .warning {
    color: #e67e22;
    font-size: 0.72rem;
    margin-top: 0.25rem;
  }

  /* オーバーレイトグル */
  .overlay-toggles {
    border: 1px solid #e0e0e0;
    border-radius: 4px;
    padding: 0.3rem 0.5rem;
    margin-bottom: 0.4rem;
    background: #fafafa;
  }
  .checkbox-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.8rem;
    color: #555;
    cursor: pointer;
    margin-bottom: 0.4rem;
  }
  .checkbox-row input[type='checkbox'] {
    width: auto;
    margin: 0;
  }
</style>
