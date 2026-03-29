<script lang="ts">
  import Papa from 'papaparse';
  import { api } from '../lib/api';

  let {
    onClose,
    onImported,
  }: {
    onClose: () => void;
    onImported: () => Promise<void>;
  } = $props();

  let file = $state<File | null>(null);
  let name = $state('');
  let divisionKm = $state(1.0);
  let hasHeader = $state(true);
  let preview = $state<Array<{ lat: number; lng: number }>>([]);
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
            .filter((r) => r['latitude'] != null && r['longitude'] != null)
            .map((r) => ({ lat: Number(r['latitude']), lng: Number(r['longitude']) }))
            .slice(0, 5);
          errorMsg = '';
        } catch {
          errorMsg = 'CSVパースエラー';
        }
      },
      error: (err) => {
        errorMsg = err.message;
      },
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

<div
  class="modal-overlay"
  onclick={onClose}
  role="button"
  tabindex="0"
  onkeydown={(e) => { if (e.key === 'Escape') onClose(); }}
>
  <div
    class="modal"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
    role="dialog"
    tabindex="-1"
    aria-modal="true"
    aria-label="ファイルインポート"
  >
    <h2>ファイルインポート</h2>

    <label>
      ファイル（CSV / GPX / KML）
      <input type="file" accept=".csv,.gpx,.kml" onchange={handleFile} />
    </label>

    <label>
      経路名
      <input bind:value={name} placeholder="インポートルート" />
    </label>

    {#if format === 'csv'}
      <label>
        分割間隔 (km)
        <input type="number" bind:value={divisionKm} min="0.1" max="100" step="0.1" />
      </label>

      <label class="checkbox-label">
        <input type="checkbox" bind:checked={hasHeader} />
        ヘッダー行あり
      </label>
    {/if}

    {#if format !== 'csv' && file}
      <p class="gpx-kml-notice">GPX/KMLファイルが選択されました</p>
    {/if}

    {#if format === 'csv' && preview.length > 0}
      <p class="preview-title">プレビュー（最初の5行）:</p>
      <ul class="preview-list">
        {#each preview as p}
          <li>{p.lat.toFixed(5)}, {p.lng.toFixed(5)}</li>
        {/each}
      </ul>
    {/if}

    {#if errorMsg}
      <p class="error">{errorMsg}</p>
    {/if}

    <div class="modal-actions">
      <button onclick={onClose}>キャンセル</button>
      <button onclick={handleImport} disabled={!file || loading} class="import-btn">
        {loading ? 'インポート中...' : 'インポート'}
      </button>
    </div>
  </div>
</div>

<style>
  .modal-overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
  }
  .modal {
    background: white;
    border-radius: 8px;
    padding: 1.5rem;
    width: 380px;
    max-width: 90vw;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  h2 {
    font-size: 1rem;
    color: #2c3e50;
  }
  label {
    display: block;
    font-size: 0.8rem;
    color: #555;
  }
  input[type='number'],
  input[type='file'],
  input:not([type='checkbox']) {
    width: 100%;
    padding: 0.3rem 0.5rem;
    border: 1px solid #ccc;
    border-radius: 4px;
    font-size: 0.85rem;
    margin-top: 2px;
  }
  .checkbox-label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .checkbox-label input {
    width: auto;
    margin: 0;
  }
  .gpx-kml-notice {
    font-size: 0.8rem;
    color: #2c7a3f;
    background: #eafaf1;
    border: 1px solid #a9dfbf;
    border-radius: 4px;
    padding: 0.3rem 0.5rem;
  }
  .preview-title {
    font-size: 0.8rem;
    color: #555;
  }
  .preview-list {
    font-size: 0.75rem;
    color: #666;
    padding-left: 1rem;
  }
  .error {
    font-size: 0.8rem;
    color: #e74c3c;
  }
  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 0.4rem;
  }
  .modal-actions button {
    padding: 0.4rem 0.8rem;
    border: 1px solid #ccc;
    border-radius: 4px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .import-btn {
    background: #2c3e50;
    color: white;
    border-color: #2c3e50 !important;
  }
  .import-btn:disabled {
    background: #aaa;
    border-color: #aaa !important;
    cursor: not-allowed;
  }
  .import-btn:hover:not(:disabled) {
    background: #34495e;
  }
</style>
