<script lang="ts">
  import { buildHashUrl, isHashUrlTooLong } from '../lib/shareUrl';
  import { editor } from '../lib/routeStore.svelte';

  let {
    onClose,
    mode = 'hash',
    routeId = null,
  }: {
    onClose: () => void;
    mode: 'hash' | 'server';
    routeId?: string | null;
  } = $props();

  let shareUrl = $state('');
  let copied = $state(false);
  let loading = $state(false);
  let error = $state('');
  let tooLong = $state(false);

  // Generate URL on mount
  $effect(() => {
    if (mode === 'hash') {
      const hash = buildHashUrl(editor.coordinates, editor.name, editor.divisionKm);
      tooLong = isHashUrlTooLong(hash);
      shareUrl = window.location.origin + window.location.pathname + hash;
    }
  });

  async function generateServerLink() {
    if (!routeId) return;
    loading = true;
    error = '';
    try {
      const res = await fetch('/api/share', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ route_id: routeId }),
      });
      if (!res.ok) {
        const err = await res.json() as { error?: string };
        throw new Error(err.error ?? 'Failed');
      }
      const data = await res.json() as { token: string };
      shareUrl = window.location.origin + window.location.pathname + data.token;
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed';
    } finally {
      loading = false;
    }
  }

  // Auto-generate server link
  $effect(() => {
    if (mode === 'server' && routeId) {
      generateServerLink();
    }
  });

  async function copyToClipboard() {
    try {
      await navigator.clipboard.writeText(shareUrl);
      copied = true;
      setTimeout(() => { copied = false; }, 2000);
    } catch {
      // Fallback
      const input = document.createElement('input');
      input.value = shareUrl;
      document.body.appendChild(input);
      input.select();
      document.execCommand('copy');
      document.body.removeChild(input);
      copied = true;
      setTimeout(() => { copied = false; }, 2000);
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
    class="modal-content"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
    role="dialog"
    tabindex="-1"
    aria-modal="true"
    aria-label="ルートを共有"
  >
    <div class="modal-header">
      <h3>ルートを共有</h3>
      <button class="close-btn" onclick={onClose}>&times;</button>
    </div>

    {#if loading}
      <p class="loading">共有リンクを生成中...</p>
    {:else if error}
      <p class="error">{error}</p>
    {:else if shareUrl}
      <div class="url-row">
        <input type="text" value={shareUrl} readonly class="url-input" />
        <button class="copy-btn" onclick={copyToClipboard}>
          {copied ? 'Copied!' : 'Copy'}
        </button>
      </div>
      {#if tooLong && mode === 'hash'}
        <p class="warning">URLが長くなっています。保存してサーバーリンクを利用することをお勧めします。</p>
      {/if}
    {/if}
  </div>
</div>

<style>
  .modal-overlay {
    position: fixed; inset: 0;
    background: rgba(0,0,0,0.5);
    display: flex; align-items: center; justify-content: center;
    z-index: 10000;
  }
  .modal-content {
    background: white; border-radius: 8px; padding: 1.2rem;
    width: min(420px, 90vw);
    box-shadow: 0 4px 20px rgba(0,0,0,0.15);
  }
  .modal-header {
    display: flex; justify-content: space-between; align-items: center;
    margin-bottom: 0.8rem;
  }
  .modal-header h3 { margin: 0; font-size: 1rem; }
  .close-btn { background: none; border: none; font-size: 1.5rem; cursor: pointer; color: #666; }
  .url-row { display: flex; gap: 0.4rem; }
  .url-input {
    flex: 1; padding: 0.4rem; border: 1px solid #ccc; border-radius: 4px;
    font-size: 0.8rem; font-family: monospace;
  }
  .copy-btn {
    padding: 0.4rem 0.8rem; background: #2c3e50; color: white;
    border: none; border-radius: 4px; cursor: pointer; font-size: 0.8rem;
    white-space: nowrap;
  }
  .copy-btn:hover { background: #34495e; }
  .loading { color: #666; font-size: 0.85rem; }
  .error { color: #e74c3c; font-size: 0.85rem; }
  .warning { color: #e67e22; font-size: 0.78rem; margin-top: 0.5rem; }
</style>
