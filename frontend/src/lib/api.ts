const BASE = '/api';

/**
 * SurrealDB の ID は "route:xxxxx" 形式で返ってくるが、
 * バックエンドの URL パスには "xxxxx"（テーブルプレフィックス除去後）を使う
 */
function routeKey(id: string): string {
  const colon = id.indexOf(':');
  return colon >= 0 ? id.slice(colon + 1) : id;
}

async function req<T>(path: string, options?: RequestInit): Promise<T> {
  const method = options?.method ?? 'GET';
  const url = `${BASE}${path}`;
  console.log(`[api] ${method} ${url}`);
  const res = await fetch(url, {
    headers: { 'Content-Type': 'application/json' },
    ...options,
  });
  console.log(`[api] ${method} ${url} → ${res.status}`);
  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: res.statusText }));
    const msg = (err as { error?: string }).error ?? `HTTP ${res.status}`;
    console.error(`[api] error: ${msg}`, err);
    throw new Error(msg);
  }
  // 204 No Content
  if (res.status === 204) return undefined as T;
  return res.json().then((j: { data?: T } | T) => {
    const extracted = (j as { data?: T }).data ?? (j as T);
    console.log(`[api] ${method} ${url} response:`, extracted);
    return extracted;
  });
}

export interface RouteSummary {
  id: string;
  name: string;
  description?: string;
  total_distance_km: number;
  segment_count: number;
  division_km: number;
  waypoint_count: number;
  created_at: string;
}

export interface RouteDetail extends RouteSummary {
  input_coordinates: [number, number][];
  waypoints: Array<{
    seq: number;
    latitude: number;
    longitude: number;
    distance_from_prev: number;
    cumulative_distance: number;
  }>;
  updated_at: string;
}

export const api = {
  routes: {
    // req() が j.data を抽出するため T はアンラップ後の型を指定する
    // backend は { data: RouteSummary[], total: N } を返すが req が data を取り出す
    list: (limit = 20, offset = 0) =>
      req<RouteSummary[]>(`/routes?limit=${limit}&offset=${offset}`),

    get: (id: string) => req<RouteDetail>(`/routes/${routeKey(id)}`),

    create: (body: {
      name: string;
      description?: string;
      division_km: number;
      coordinates: Array<{ latitude: number; longitude: number }>;
    }) => req<RouteSummary>('/routes', { method: 'POST', body: JSON.stringify(body) }),

    update: (id: string, body: { name?: string; description?: string }) =>
      req<{ id: string; name: string }>(`/routes/${routeKey(id)}`, {
        method: 'PATCH',
        body: JSON.stringify(body),
      }),

    delete: (id: string) => req<void>(`/routes/${routeKey(id)}`, { method: 'DELETE' }),

    calculate: (body: {
      division_km: number;
      coordinates: Array<{ latitude: number; longitude: number }>;
    }) => req<RouteDetail>('/calculate', { method: 'POST', body: JSON.stringify(body) }),
  },

  importCsv: (file: File, name: string, divisionKm: number, hasHeader: boolean) => {
    const form = new FormData();
    form.append('file', file);
    form.append('name', name);
    form.append('division_km', String(divisionKm));
    form.append('has_header', String(hasHeader));
    return fetch(`${BASE}/import/csv`, { method: 'POST', body: form })
      .then((r) => r.json())
      .then((j: { data?: RouteSummary }) => j.data as RouteSummary);
  },

  /** GPXファイルをインポート */
  importGpx: async (file: File, name?: string): Promise<RouteSummary> => {
    const form = new FormData();
    form.append('file', file);
    if (name) form.append('name', name);

    const res = await fetch(`${BASE}/import/gpx`, { method: 'POST', body: form });
    if (!res.ok) {
      const err = await res.json().catch(() => ({ error: res.statusText }));
      throw new Error((err as { error?: string }).error ?? 'GPX import failed');
    }
    const json = (await res.json()) as { data?: RouteSummary };
    return json.data as RouteSummary;
  },

  /** KMLファイルをインポート */
  importKml: async (file: File, name?: string): Promise<RouteSummary> => {
    const form = new FormData();
    form.append('file', file);
    if (name) form.append('name', name);

    const res = await fetch(`${BASE}/import/kml`, { method: 'POST', body: form });
    if (!res.ok) {
      const err = await res.json().catch(() => ({ error: res.statusText }));
      throw new Error((err as { error?: string }).error ?? 'KML import failed');
    }
    const json = (await res.json()) as { data?: RouteSummary };
    return json.data as RouteSummary;
  },

  /** ルートをエクスポート（Blob返却） */
  exportRoute: async (id: string, format: 'gpx' | 'kml' | 'geojson'): Promise<Blob> => {
    const key = routeKey(id);
    const res = await fetch(`${BASE}/routes/${key}/export?format=${format}`);
    if (!res.ok) {
      const err = await res.json().catch(() => ({ error: res.statusText }));
      throw new Error((err as { error?: string }).error ?? 'Export failed');
    }
    return res.blob();
  },
};

/** 逆ジオコーディング（座標→地名） */
export async function reverseGeocode(lat: number, lon: number): Promise<{ display_name: string; city: string | null; country: string | null }> {
  const res = await fetch(`${BASE}/geocode/reverse?lat=${lat}&lon=${lon}`);
  if (!res.ok) {
    const err: { error?: string } = await res.json();
    throw new Error(err.error || 'Geocode failed');
  }
  return res.json();
}

/** 道路ルーティング結果型 */
export interface RoadRouteResult {
  /** 最短ルートのジオメトリ ([longitude, latitude][] GeoJSON 順) */
  geometry: [number, number][];
  distance_m: number;
  duration_s: number;
  legs: Array<{
    distance_m: number;
    duration_s: number;
    steps: Array<{
      name: string;
      distance_m: number;
      duration_s: number;
      maneuver_type: string;
    }>;
  }>;
  /** 代替ルート（最大2件） */
  alternatives: Array<{
    geometry: [number, number][];
    distance_m: number;
    duration_s: number;
  }>;
}

/**
 * 道路ルーティング（OSRM プロキシ）
 * @param coordinates [latitude, longitude][] の配列
 * @param profile 移動手段
 * @returns geometry は [longitude, latitude][] (GeoJSON 順) で返る
 */
export async function fetchRouting(
  coordinates: Array<[number, number]>,
  profile: 'car' | 'foot',
  signal?: AbortSignal
): Promise<RoadRouteResult> {
  return req<RoadRouteResult>('/routing', {
    method: 'POST',
    body: JSON.stringify({ coordinates, profile }),
    signal,
  });
}

