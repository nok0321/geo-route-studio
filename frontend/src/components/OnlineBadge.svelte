<script lang="ts">
  import { getIsOnline, getPendingCount } from '../lib/offlineStore.svelte';

  let online = $derived(getIsOnline());
  let pending = $derived(getPendingCount());
</script>

<div class="badge" class:offline={!online}>
  <span class="dot" class:online class:offline={!online}></span>
  {#if !online}
    <span class="label">オフライン</span>
  {:else if pending > 0}
    <span class="label">同期待ち: {pending}</span>
  {:else}
    <span class="label">オンライン</span>
  {/if}
</div>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.15rem 0.5rem;
    border-radius: 12px;
    font-size: 0.7rem;
    background: #e8f5e9;
    color: #2e7d32;
  }
  .badge.offline {
    background: #fbe9e7;
    color: #c62828;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .dot.online { background: #4caf50; }
  .dot.offline { background: #f44336; }
  .label { white-space: nowrap; }
</style>
