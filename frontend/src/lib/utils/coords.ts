/** バックエンドの [lon, lat] → Leaflet の [lat, lng] */
export function toLatlng(pair: [number, number]): [number, number] {
  return [pair[1], pair[0]];
}

/** editor.coordinates（{latitude, longitude}） → バックエンドリクエスト形式 */
export function toApiCoord(c: { latitude: number; longitude: number }) {
  return { latitude: c.latitude, longitude: c.longitude };
}

/** ハバーサイン距離 (km) — Leaflet [lat, lon] ペア間 */
function haversineKm(a: [number, number], b: [number, number]): number {
  const R = 6371;
  const dLat = ((b[0] - a[0]) * Math.PI) / 180;
  const dLon = ((b[1] - a[1]) * Math.PI) / 180;
  const lat1 = (a[0] * Math.PI) / 180;
  const lat2 = (b[0] * Math.PI) / 180;
  const aa =
    Math.sin(dLat / 2) ** 2 +
    Math.cos(lat1) * Math.cos(lat2) * Math.sin(dLon / 2) ** 2;
  return R * 2 * Math.atan2(Math.sqrt(aa), Math.sqrt(1 - aa));
}

/**
 * ポリライン（Leaflet [lat, lon][] 順）を指定距離間隔で等分割した点列を返す。
 * 始点・終点は含まない（分割マーカー用）。
 */
export function dividePolylineByDistance(
  coords: [number, number][],
  intervalKm: number
): [number, number][] {
  if (coords.length < 2 || intervalKm <= 0) return [];
  const result: [number, number][] = [];
  let accumulated = 0;
  let nextThreshold = intervalKm;

  for (let i = 1; i < coords.length; i++) {
    const segDist = haversineKm(coords[i - 1], coords[i]);
    if (segDist === 0) continue;
    const prevAccum = accumulated;
    accumulated += segDist;

    while (nextThreshold <= accumulated) {
      const t = (nextThreshold - prevAccum) / segDist;
      const lat = coords[i - 1][0] + t * (coords[i][0] - coords[i - 1][0]);
      const lon = coords[i - 1][1] + t * (coords[i][1] - coords[i - 1][1]);
      result.push([lat, lon]);
      nextThreshold += intervalKm;
    }
  }
  return result;
}
