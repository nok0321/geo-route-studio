import * as geoWasm from './wasm/geo_wasm';

// bundler ターゲットでは WASM はモジュール読み込み時に自動初期化される
let initialized = false;

export async function initGeo(): Promise<void> {
  // bundler ターゲットの場合、インポート時点で初期化済み
  initialized = true;
}

export interface PointDetail {
  latitude: number;
  longitude: number;
  distance_from_prev: number;
  cumulative_distance: number;
}

export interface PathResult {
  total_distance: number;
  points: PointDetail[];
}

/** 距離計算方式 */
export type DistanceMethod = 'haversine' | 'vincenty';

/** Vincenty 逆解法結果 */
export interface VincentyInverseResult {
  distance_m: number;
  azimuth1_deg: number;
  azimuth2_deg: number;
}

/** Vincenty 順解法結果 */
export interface VincentyDirectResult {
  latitude: number;
  longitude: number;
  final_bearing_deg: number;
}

/** Haversine/Vincenty 比較結果 */
export interface MethodComparisonResult {
  haversine_km: number;
  vincenty_km: number | null;
  difference_m: number | null;
  difference_percent: number | null;
}

/** 複数座標から経路計算（WASM、サーバー通信なし）*/
export function calculateRoute(
  coords: Array<{ latitude: number; longitude: number }>,
  divisionKm: number,
  method: DistanceMethod = 'haversine'
): PathResult | null {
  if (!initialized || coords.length < 2) return null;
  try {
    if (method === 'vincenty') {
      return geoWasm.calculate_route_with_method(
        JSON.stringify(coords), divisionKm, 'vincenty'
      ) as PathResult;
    }
    return geoWasm.calculate_route(JSON.stringify(coords), divisionKm) as PathResult;
  } catch (e) {
    console.error('WASM calculate_route error:', e);
    return null;
  }
}

/** 2点間の距離（km）*/
export function calcDistance(
  lat1: number,
  lon1: number,
  lat2: number,
  lon2: number
): number {
  if (!initialized) return 0;
  return geoWasm.distance(lat1, lon1, lat2, lon2);
}

/** Vincenty 逆解法: 2点間の測地線距離と方位角 */
export function vincentyDistance(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): VincentyInverseResult | null {
  if (!initialized) return null;
  try {
    const result = geoWasm.vincenty_distance(lat1, lon1, lat2, lon2);
    if (result === null || result === undefined) return null;
    return result as VincentyInverseResult;
  } catch (e) {
    console.warn('Vincenty distance error:', e);
    return null;
  }
}

/** Vincenty 順解法: 始点・方位角・距離から終点 */
export function vincentyDestination(
  lat: number, lon: number,
  bearingDeg: number, distanceM: number
): VincentyDirectResult | null {
  if (!initialized) return null;
  try {
    const result = geoWasm.vincenty_destination(lat, lon, bearingDeg, distanceM);
    if (result === null || result === undefined) return null;
    return result as VincentyDirectResult;
  } catch (e) {
    console.warn('Vincenty destination error:', e);
    return null;
  }
}

// --- Rhumb Line / Great Circle ---

/** 経路種別 */
export type PathType = 'GreatCircle' | 'RhumbLine';

/** 等角航路の結果 */
export interface RhumbResult {
  bearing_deg: number;
  distance_km: number;
}

/** 大圏 vs 等角航路の比較結果 */
export interface RouteComparisonResult {
  great_circle_km: number;
  gc_initial_bearing_deg: number;
  rhumb_km: number;
  rhumb_bearing_deg: number;
  distance_overhead_km: number;
  overhead_percent: number;
}

/** 等角航路の距離と方位角を計算 */
export function rhumbDistanceBearing(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): RhumbResult | null {
  if (!initialized) return null;
  try {
    return geoWasm.rhumb_distance_bearing(lat1, lon1, lat2, lon2) as RhumbResult;
  } catch (e) {
    console.warn('Rhumb distance error:', e);
    return null;
  }
}

/** 大圏 vs 等角航路を比較 */
export function compareRoutes(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): RouteComparisonResult | null {
  if (!initialized) return null;
  try {
    return geoWasm.compare_routes(lat1, lon1, lat2, lon2) as RouteComparisonResult;
  } catch (e) {
    console.warn('Compare routes error:', e);
    return null;
  }
}

/** 大圏航路の中間点列を生成（地図描画用） */
export function greatCirclePath(
  lat1: number, lon1: number,
  lat2: number, lon2: number,
  numSegments: number = 100
): Array<{ latitude: number; longitude: number }> | null {
  if (!initialized) return null;
  try {
    return geoWasm.great_circle_path(lat1, lon1, lat2, lon2, numSegments) as Array<{ latitude: number; longitude: number }>;
  } catch (e) {
    console.warn('Great circle path error:', e);
    return null;
  }
}

/** 等角航路の中間点列を生成（地図描画用） */
export function rhumbLinePath(
  lat1: number, lon1: number,
  lat2: number, lon2: number,
  numSegments: number = 100
): Array<{ latitude: number; longitude: number }> | null {
  if (!initialized) return null;
  try {
    return geoWasm.rhumb_path(lat1, lon1, lat2, lon2, numSegments) as Array<{ latitude: number; longitude: number }>;
  } catch (e) {
    console.warn('Rhumb path error:', e);
    return null;
  }
}

// --- Voronoi ---

/** ボロノイ辺 */
export interface VoronoiEdge {
  start_x: number; // longitude
  start_y: number; // latitude
  end_x: number;
  end_y: number;
}

/** ボロノイセル */
export interface VoronoiCell {
  site_index: number;
  vertices: Array<{ latitude: number; longitude: number }>;
}

/** ボロノイ図の結果 */
export interface VoronoiResult {
  edges: VoronoiEdge[];
  cells: VoronoiCell[];
}

/** ドロネー三角形分割の結果 */
export interface DelaunayResult {
  triangles: Array<[number, number, number]>;
}

/** 地理座標からボロノイ図を計算 */
export function computeVoronoi(
  coords: Array<{ latitude: number; longitude: number }>
): VoronoiResult | null {
  if (!initialized || coords.length < 3) return null;
  try {
    return geoWasm.compute_voronoi(JSON.stringify(coords)) as VoronoiResult;
  } catch (e) {
    console.warn('Voronoi computation error:', e);
    return null;
  }
}

/** ドロネー三角形分割を計算 */
export function computeDelaunay(
  coords: Array<{ latitude: number; longitude: number }>
): DelaunayResult | null {
  if (!initialized || coords.length < 3) return null;
  try {
    return geoWasm.compute_delaunay(JSON.stringify(coords)) as DelaunayResult;
  } catch (e) {
    console.warn('Delaunay computation error:', e);
    return null;
  }
}

/** コリドー偏差解析結果 */
export interface CorridorAnalysis {
  deviations: number[];
  max_deviation_km: number;
  avg_deviation_km: number;
}

/** 2ルート間のコリドー偏差解析 */
export function corridorAnalysis(
  routeA: Array<{ latitude: number; longitude: number }>,
  routeB: Array<{ latitude: number; longitude: number }>
): CorridorAnalysis | null {
  if (!initialized || routeA.length < 2 || routeB.length < 2) return null;
  try {
    return geoWasm.corridor_analysis(
      JSON.stringify(routeA),
      JSON.stringify(routeB)
    ) as CorridorAnalysis;
  } catch (e) {
    console.warn('Corridor analysis error:', e);
    return null;
  }
}

/** Haversine と Vincenty の精度比較 */
export function compareDistanceMethods(
  lat1: number, lon1: number,
  lat2: number, lon2: number
): MethodComparisonResult | null {
  if (!initialized) return null;
  try {
    return geoWasm.compare_distance_methods(lat1, lon1, lat2, lon2) as MethodComparisonResult;
  } catch (e) {
    console.warn('Compare distance methods error:', e);
    return null;
  }
}
