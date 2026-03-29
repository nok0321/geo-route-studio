<script lang="ts">
  import { onDestroy } from 'svelte';
  import { editor } from '../lib/routeStore.svelte';
  import {
    interpolatePosition,
    simpleBearing,
    computeFrameDelta,
    type PlaybackSpeed,
    type AnimatedPosition,
  } from '../lib/animation';

  let rafId: number | null = null;
  let lastTimestamp: number = 0;
  // Current distance traveled in km
  let currentDistance = $state(0);

  const speedOptions: PlaybackSpeed[] = [1, 2, 5, 10];
  // Base speed: 100 km/h
  const BASE_SPEED_KMH = 100;

  function getPoints() {
    return editor.preview?.points ?? [];
  }

  function getTotalDistance() {
    return editor.preview?.total_distance ?? 0;
  }

  function play() {
    if (!editor.preview || editor.preview.points.length < 2) return;
    if (editor.animationStatus === 'stopped') {
      currentDistance = 0;
      editor.animationProgress = 0;
    }
    editor.animationStatus = 'playing';
    lastTimestamp = performance.now();
    rafId = requestAnimationFrame(animationLoop);
  }

  function pause() {
    editor.animationStatus = 'paused';
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
  }

  function stop() {
    editor.animationStatus = 'stopped';
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    currentDistance = 0;
    editor.animationProgress = 0;
    editor.animatedPosition = null;
  }

  function setSpeed(speed: PlaybackSpeed) {
    editor.animationSpeed = speed;
  }

  function toggleFollow() {
    editor.animationFollowCamera = !editor.animationFollowCamera;
  }

  function seekTo(progress: number) {
    const total = getTotalDistance();
    currentDistance = progress * total;
    editor.animationProgress = progress;
    updatePosition();
  }

  function animationLoop(timestamp: number) {
    if (editor.animationStatus !== 'playing') return;

    const deltaSec = computeFrameDelta(lastTimestamp, timestamp);
    lastTimestamp = timestamp;

    const speedKmh = BASE_SPEED_KMH * editor.animationSpeed;
    const distDelta = (speedKmh / 3600) * deltaSec; // km per frame
    currentDistance += distDelta;

    const total = getTotalDistance();
    if (total <= 0) { stop(); return; }

    if (currentDistance >= total) {
      currentDistance = total;
      editor.animationProgress = 1;
      updatePosition();
      stop();
      return;
    }

    editor.animationProgress = currentDistance / total;
    updatePosition();
    rafId = requestAnimationFrame(animationLoop);
  }

  function updatePosition() {
    const points = getPoints();
    if (points.length < 2) return;

    // Find current segment
    let segIdx = 0;
    for (let i = 1; i < points.length; i++) {
      if (points[i].cumulative_distance >= currentDistance) {
        segIdx = i - 1;
        break;
      }
      segIdx = i - 1;
    }

    // If past last point
    if (segIdx >= points.length - 1) {
      const last = points[points.length - 1];
      editor.animatedPosition = {
        latitude: last.latitude,
        longitude: last.longitude,
        bearing: 0,
        distanceTraveled: currentDistance,
        currentSegmentIndex: points.length - 1,
      };
      return;
    }

    const p1 = points[segIdx];
    const p2 = points[segIdx + 1];
    const segStart = p1.cumulative_distance;
    const segEnd = p2.cumulative_distance;
    const segLen = segEnd - segStart;
    const t = segLen > 0 ? (currentDistance - segStart) / segLen : 0;

    const pos = interpolatePosition(
      p1.latitude, p1.longitude,
      p2.latitude, p2.longitude,
      Math.max(0, Math.min(1, t))
    );

    const bearing = simpleBearing(
      p1.latitude, p1.longitude,
      p2.latitude, p2.longitude
    );

    const animPos: AnimatedPosition = {
      ...pos,
      bearing,
      distanceTraveled: currentDistance,
      currentSegmentIndex: segIdx,
    };

    editor.animatedPosition = animPos;
  }

  onDestroy(() => {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
    }
  });

  // Format time from distance and speed
  function formatTime(distKm: number, speedMultiplier: number): string {
    const hours = distKm / (BASE_SPEED_KMH * speedMultiplier);
    const mins = Math.floor(hours * 60);
    const secs = Math.floor((hours * 3600) % 60);
    return `${mins}:${secs.toString().padStart(2, '0')}`;
  }
</script>

<div class="animation-player">
  <div class="controls">
    {#if editor.animationStatus === 'playing'}
      <button class="ctrl-btn" onclick={pause} title="一時停止">&#9646;&#9646;</button>
    {:else}
      <button class="ctrl-btn" onclick={play} title="再生" disabled={!editor.preview || (editor.preview?.points.length ?? 0) < 2}>&#9654;</button>
    {/if}
    <button class="ctrl-btn" onclick={stop} title="停止" disabled={editor.animationStatus === 'stopped'}>&#9646;</button>

    <input
      type="range"
      min="0"
      max="1"
      step="0.001"
      value={editor.animationProgress}
      oninput={(e) => seekTo(parseFloat((e.target as HTMLInputElement).value))}
      class="seek-bar"
    />

    <div class="speed-group">
      {#each speedOptions as speed}
        <button
          class="speed-btn"
          class:active={editor.animationSpeed === speed}
          onclick={() => setSpeed(speed)}
        >
          {speed}x
        </button>
      {/each}
    </div>

    <button
      class="ctrl-btn follow-btn"
      class:active={editor.animationFollowCamera}
      onclick={toggleFollow}
      title="カメラ追従"
    >
      [F]
    </button>
  </div>

  {#if editor.animatedPosition}
    <div class="stats-row">
      <span>{currentDistance.toFixed(1)} / {getTotalDistance().toFixed(1)} km</span>
      <span>{formatTime(currentDistance, editor.animationSpeed)}</span>
      <span>{editor.animatedPosition.bearing.toFixed(0)} deg</span>
    </div>
  {/if}
</div>

<style>
  .animation-player {
    background: #1a1a2e;
    border-radius: 6px;
    padding: 0.4rem 0.6rem;
    color: white;
    font-size: 0.78rem;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .ctrl-btn {
    background: rgba(255,255,255,0.1);
    border: none;
    color: white;
    padding: 0.25rem 0.5rem;
    border-radius: 4px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .ctrl-btn:hover:not(:disabled) { background: rgba(255,255,255,0.2); }
  .ctrl-btn:disabled { opacity: 0.3; cursor: not-allowed; }
  .seek-bar {
    flex: 1;
    height: 4px;
    accent-color: #3498db;
  }
  .speed-group {
    display: flex;
    gap: 2px;
  }
  .speed-btn {
    background: rgba(255,255,255,0.1);
    border: none;
    color: #aaa;
    padding: 0.15rem 0.35rem;
    border-radius: 3px;
    cursor: pointer;
    font-size: 0.7rem;
  }
  .speed-btn.active { background: #3498db; color: white; }
  .follow-btn.active { background: #e74c3c; }
  .stats-row {
    display: flex;
    gap: 1rem;
    margin-top: 0.3rem;
    font-size: 0.72rem;
    color: #aaa;
  }
</style>
