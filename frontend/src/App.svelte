<script lang="ts">
  import { onMount } from 'svelte';
  import { initGeo } from './lib/geo';
  import { editor, clearEditor } from './lib/routeStore.svelte';
  import { api } from './lib/api';
  import { parseHashUrl } from './lib/shareUrl';
  import MapEditor from './components/MapEditor.svelte';
  import RouteForm from './components/RouteForm.svelte';
  import CoordinateList from './components/CoordinateList.svelte';
  import RouteHistory from './components/RouteHistory.svelte';
  import FileUpload from './components/FileUpload.svelte';

  import AnimationPlayer from './components/AnimationPlayer.svelte';
  import ComparePanel from './components/ComparePanel.svelte';
  import OnlineBadge from './components/OnlineBadge.svelte';
  import { initOnlineListener } from './lib/offlineStore.svelte';

  let showFileUpload = $state(false);
  let error = $state('');


  onMount(async () => {
    initOnlineListener();

    // ストレージ永続化リクエスト
    if (navigator.storage && navigator.storage.persist) {
      navigator.storage.persist();
    }

    await initGeo();
    await loadRoutes();

    // Check for shared route in URL hash
    const hash = window.location.hash;
    if (hash.startsWith('#v=1&d=')) {
      const payload = parseHashUrl(hash);
      if (payload) {
        editor.coordinates = payload.coords.map(c => ({ latitude: c.lat, longitude: c.lon }));
        if (payload.name) editor.name = payload.name;
        if (payload.divisionKm) editor.divisionKm = payload.divisionKm;
        // Clear hash
        history.replaceState(null, '', window.location.pathname + window.location.search);
      }
    }
  });

  async function loadRoutes() {
    console.log('[App] loadRoutes called');
    try {
      const routes = await api.routes.list(100);
      console.log('[App] loadRoutes result:', routes);
      editor.savedRoutes = routes;
    } catch (e) {
      console.error('[App] loadRoutes error:', e);
      error = String(e);
    }
  }

  async function handleSave() {
    console.log('[App] handleSave called, coords:', editor.coordinates.length);
    if (editor.coordinates.length < 2) {
      error = '2点以上の座標が必要です';
      return;
    }
    error = '';
    try {
      const result = await api.routes.create({
        name: editor.name || '無題のルート',
        description: editor.description,
        division_km: editor.divisionKm,
        coordinates: editor.coordinates,
      });
      console.log('[App] handleSave result:', result);
      await loadRoutes();
    } catch (e) {
      console.error('[App] handleSave error:', e);
      error = String(e);
    }
  }
</script>

<div class="app">
  <header>
    <h1>Geo Route Studio</h1>
    <OnlineBadge />
    {#if error}<p class="error">{error}</p>{/if}
  </header>

  <div class="layout">
    <main class="map-area">
      <MapEditor />
      {#if editor.preview && editor.preview.points.length >= 2}
        <div class="animation-panel">
          <AnimationPlayer />
        </div>
      {/if}
    </main>

    <aside class="sidebar">
      {#if editor.compareMode}
        <ComparePanel />
      {:else}
        <RouteForm onSave={handleSave} />
        <div class="actions">
          <button onclick={() => (showFileUpload = true)}>CSVインポート</button>
          <button onclick={clearEditor}>クリア</button>
        </div>
        <CoordinateList />
        <RouteHistory onRefresh={loadRoutes} />
      {/if}
    </aside>
  </div>
</div>

{#if showFileUpload}
  <FileUpload onClose={() => (showFileUpload = false)} onImported={loadRoutes} />
{/if}

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  header {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.5rem 1rem;
    background: #2c3e50;
    color: white;
    height: 48px;
    flex-shrink: 0;
  }
  header h1 {
    font-size: 1.1rem;
  }
  .error {
    color: #ff6b6b;
    font-size: 0.85rem;
  }
  .layout {
    display: grid;
    grid-template-columns: 1fr var(--sidebar-width, 380px);
    grid-template-rows: 1fr;
    height: calc(100vh - 48px);
    overflow: hidden;
  }
  @media (min-width: 1600px) {
    .layout { --sidebar-width: 420px; }
  }
  @media (max-width: 1199px) {
    .layout { --sidebar-width: 340px; }
  }
  @media (max-width: 767px) {
    .layout {
      grid-template-columns: 1fr;
      grid-template-rows: 1fr 40vh;
    }
  }
  .map-area {
    overflow: hidden;
    min-height: 0;
    display: flex;
    flex-direction: column;
    position: relative;
  }
  .map-area :global(.map) {
    flex: 1;
    min-height: 0;
  }
  .animation-panel {
    flex-shrink: 0;
    padding: 0.3rem 0.5rem;
    background: #1a1a2e;
    border-top: 1px solid #333;
  }
  .sidebar {
    overflow-y: auto;
    padding: 0.75rem;
    border-left: 1px solid #ddd;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
  }
  .actions button {
    flex: 1;
    padding: 0.4rem;
    border: 1px solid #ccc;
    border-radius: 4px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .actions button:hover {
    background: #f0f0f0;
  }
</style>
