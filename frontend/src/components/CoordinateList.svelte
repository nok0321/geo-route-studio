<script lang="ts">
  import { editor, removeCoord } from '../lib/routeStore.svelte';
  import { reverseGeocode } from '../lib/api';

  async function fetchPlaceName(index: number) {
    const coord = editor.coordinates[index];
    try {
      const result = await reverseGeocode(coord.latitude, coord.longitude);
      editor.coordinates[index] = { ...coord, place_name: result.display_name };
    } catch (e) {
      console.warn('Geocode failed:', e);
    }
  }
</script>

<section class="coord-list">
  <h3>座標リスト（{editor.coordinates.length} 点）</h3>
  {#if editor.coordinates.length === 0}
    <p class="hint">地図をクリックして座標を追加</p>
  {:else}
    <div class="table-wrapper">
      <table>
        <thead>
          <tr>
            <th>#</th>
            <th>緯度</th>
            <th>経度</th>
            <th>地名</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each editor.coordinates as coord, i}
            <tr>
              <td>{i + 1}</td>
              <td>{coord.latitude.toFixed(5)}</td>
              <td>{coord.longitude.toFixed(5)}</td>
              <td class="place-cell">
                {#if coord.place_name}
                  <span title={coord.place_name}>{coord.place_name.slice(0, 30)}{coord.place_name.length > 30 ? '…' : ''}</span>
                {:else}
                  <button onclick={() => fetchPlaceName(i)} class="geo-btn" title="地名を取得">📍</button>
                {/if}
              </td>
              <td>
                <button onclick={() => removeCoord(i)} class="del">×</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

<style>
  .coord-list {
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
  .table-wrapper {
    max-height: 200px;
    overflow-y: auto;
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.75rem;
  }
  th {
    text-align: left;
    padding: 2px 4px;
    border-bottom: 1px solid #ddd;
    color: #777;
  }
  td {
    padding: 2px 4px;
  }
  tr:hover td {
    background: #f9f9f9;
  }
  .place-cell {
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: #555;
    font-size: 0.7rem;
  }
  @media (min-width: 1200px) {
    .place-cell { max-width: 180px; }
  }
  .geo-btn {
    border: none;
    background: none;
    cursor: pointer;
    font-size: 0.85rem;
    padding: 0 2px;
    opacity: 0.7;
  }
  .geo-btn:hover {
    opacity: 1;
  }
  .del {
    border: none;
    background: none;
    cursor: pointer;
    color: #e74c3c;
    font-size: 0.9rem;
    padding: 0 4px;
  }
  .del:hover {
    color: #c0392b;
  }
</style>
