export interface AnimatedPosition {
  latitude: number;
  longitude: number;
  bearing: number;
  distanceTraveled: number;
  currentSegmentIndex: number;
}

export type PlaybackSpeed = 1 | 2 | 5 | 10;
export type PlaybackStatus = 'stopped' | 'playing' | 'paused';

/** 2点間を t (0-1) で線形補間 */
export function interpolatePosition(
  lat1: number, lon1: number,
  lat2: number, lon2: number,
  t: number
): { latitude: number; longitude: number } {
  return {
    latitude: lat1 + (lat2 - lat1) * t,
    longitude: lon1 + (lon2 - lon1) * t,
  };
}

/** 2点間の簡易方位角 (度) */
export function simpleBearing(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): number {
  const dLon = lon2 - lon1;
  const dLat = lat2 - lat1;
  let angle = Math.atan2(dLon, dLat) * 180 / Math.PI;
  if (angle < 0) angle += 360;
  return angle;
}

/** セグメント累積距離配列を構築 */
export function computeSegmentDistances(
  points: Array<{ cumulative_distance: number }>
): number[] {
  return points.map(p => p.cumulative_distance);
}

/** 現在のフレームデルタを計算 (秒, 上限0.1s) */
export function computeFrameDelta(
  lastTimestamp: number,
  currentTimestamp: number
): number {
  const deltaMs = currentTimestamp - lastTimestamp;
  return Math.min(deltaMs, 100) / 1000; // cap at 100ms
}
