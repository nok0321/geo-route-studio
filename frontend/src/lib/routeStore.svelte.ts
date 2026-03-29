import type { PathResult, DistanceMethod } from './geo';
import type { RouteSummary, RoadRouteResult } from './api';
import { fetchRouting } from './api';
import { toLatlng } from './utils/coords';
import type { PlaybackSpeed, PlaybackStatus, AnimatedPosition } from './animation';

/** ルーティングモード */
export type RoutingMode = 'straight' | 'car' | 'foot';

/** 道路ルーティング結果 */
export interface RoadRoute {
  /** 最短ルートのジオメトリ（[lat, lon][] — Leaflet 用、coords.ts で変換済み） */
  geometry: [number, number][];
  /** 道路距離（m） */
  distance_m: number;
  /** 所要時間（秒） */
  duration_s: number;
  /** 区間情報 */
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
  /** 代替ルート（Leaflet [lat, lon][] 変換済み） */
  alternatives: Array<{
    geometry: [number, number][];
    distance_m: number;
    duration_s: number;
  }>;
}

export interface Coord {
  latitude: number;
  longitude: number;
  place_name?: string;
}


export const editor = $state({
  /** 現在編集中の座標リスト */
  coordinates: [] as Coord[],
  /** 経路名 */
  name: '',
  /** 説明 */
  description: undefined as string | undefined,
  /** 分割間隔 km */
  divisionKm: 1.0,
  /** 距離計算方式 */
  distanceMethod: 'haversine' as DistanceMethod,
  /** 航路比較モード（大圏 vs 等角を表示するか） */
  showRouteComparison: false,
  /** ボロノイ図を表示するか */
  showVoronoi: false,
  /** ドロネー三角形分割を表示するか */
  showDelaunay: false,
  /** リアルタイム計算結果（WASM） */
  preview: null as PathResult | null,
  /** 保存済み経路一覧 */
  savedRoutes: [] as RouteSummary[],
  /** 選択中の保存済み経路ID */
  selectedId: null as string | null,
  /** アニメーション再生状態 */
  animationStatus: 'stopped' as PlaybackStatus,
  /** 再生速度 */
  animationSpeed: 1 as PlaybackSpeed,
  /** カメラ追従モード */
  animationFollowCamera: false,
  /** アニメーション現在位置 */
  animatedPosition: null as AnimatedPosition | null,
  /** アニメーション進行度 (0-1) */
  animationProgress: 0,
  /** 比較モード */
  compareMode: false,
  /** 比較ルートA ID */
  compareRouteAId: null as string | null,
  /** 比較ルートB ID */
  compareRouteBId: null as string | null,
  /** 比較ルートA ウェイポイント */
  compareRouteAWaypoints: null as Array<{latitude: number; longitude: number}> | null,
  /** 比較ルートB ウェイポイント */
  compareRouteBWaypoints: null as Array<{latitude: number; longitude: number}> | null,
  /** 比較結果 */
  compareResult: null as { deviations: number[]; max_deviation_km: number; avg_deviation_km: number } | null,
  /** 偏差閾値 (km) */
  compareThreshold: 1.0,
  /** ルーティングモード */
  routingMode: 'straight' as RoutingMode,
  /** 道路ルーティング結果 */
  roadRoute: null as RoadRoute | null,
  /** ルーティングリクエスト中フラグ */
  routingLoading: false,
  /** ルーティングエラー */
  routingError: null as string | null,
});

export function addCoord(lat: number, lng: number) {
  editor.coordinates.push({ latitude: lat, longitude: lng });
}

export function removeCoord(index: number) {
  editor.coordinates.splice(index, 1);
}

export function clearEditor() {
  clearRouteCache();
  editor.coordinates = [];
  editor.name = '';
  editor.description = undefined;
  editor.distanceMethod = 'haversine';
  editor.showRouteComparison = false;
  editor.preview = null;
  editor.selectedId = null;
  editor.animationStatus = 'stopped';
  editor.animationSpeed = 1;
  editor.animationFollowCamera = false;
  editor.animatedPosition = null;
  editor.animationProgress = 0;
  editor.compareMode = false;
  editor.compareRouteAId = null;
  editor.compareRouteBId = null;
  editor.compareRouteAWaypoints = null;
  editor.compareRouteBWaypoints = null;
  editor.compareResult = null;
  editor.compareThreshold = 1.0;
  editor.routingMode = 'straight';
  editor.roadRoute = null;
  editor.routingLoading = false;
  editor.routingError = null;
}

export function setPreview(result: PathResult | null) {
  editor.preview = result;
}



// --------------- ルーティングキャッシュ ---------------

/** キャッシュされた道路ルート */
interface CachedRoute {
  coordsKey: string;
  route: RoadRoute;
}

/** プロファイルごとのキャッシュ */
const routeCache: Record<'car' | 'foot', CachedRoute | null> = { car: null, foot: null };

/** 進行中のプリフェッチを中断する AbortController */
let prefetchController: AbortController | null = null;

/** プリフェッチ中のプロファイル */
const prefetching = $state<Record<'car' | 'foot', boolean>>({ car: false, foot: false });

/** プリフェッチの進行状態を参照 */
export function isPrefetching(profile: 'car' | 'foot'): boolean {
  return prefetching[profile];
}

/** 座標配列からキャッシュキーを生成 */
function coordsKey(coords: Coord[]): string {
  return coords.map((c) => `${c.latitude.toFixed(6)},${c.longitude.toFixed(6)}`).join(';');
}

/** API 結果を Leaflet 座標系の RoadRoute に変換 */
function toRoadRoute(result: RoadRouteResult): RoadRoute {
  return {
    geometry: result.geometry.map(toLatlng) as [number, number][],
    distance_m: result.distance_m,
    duration_s: result.duration_s,
    legs: result.legs,
    alternatives: result.alternatives.map((alt) => ({
      geometry: alt.geometry.map(toLatlng) as [number, number][],
      distance_m: alt.distance_m,
      duration_s: alt.duration_s,
    })),
  };
}

/**
 * キャッシュからルートを取得。
 * ヒット時は editor.roadRoute にセットして true を返す。
 */
export function applyCachedRoute(profile: 'car' | 'foot'): boolean {
  const key = coordsKey(editor.coordinates);
  const cached = routeCache[profile];
  if (cached && cached.coordsKey === key) {
    editor.roadRoute = cached.route;
    editor.routingLoading = false;
    editor.routingError = null;
    return true;
  }
  return false;
}

/**
 * 区間ごとの代替ルートを結合して全体の代替ルートを構成する。
 * 各区間で最短と代替がある場合、代替を1つ選んで結合する。
 * 最大2件の代替ルートを生成。
 */
function buildSegmentAlternatives(
  segmentResults: Array<RoadRouteResult | null>,
  mainResult: RoadRouteResult
): RoadRoute['alternatives'] {
  // 各区間の { 最短geometry, 代替geometry[] } を収集
  const segments: Array<{
    main: [number, number][];
    alts: Array<{ geometry: [number, number][]; distance_m: number; duration_s: number }>;
  }> = [];

  for (let i = 0; i < segmentResults.length; i++) {
    const seg = segmentResults[i];
    if (!seg) {
      // 区間の取得に失敗 → メインルートの該当 leg geometry で代用
      const legGeom = mainResult.legs[i]
        ? extractLegGeometry(mainResult.geometry, mainResult.legs, i)
        : [];
      segments.push({ main: legGeom, alts: [] });
      continue;
    }
    segments.push({
      main: seg.geometry.map(toLatlng) as [number, number][],
      alts: seg.alternatives.map((a) => ({
        geometry: a.geometry.map(toLatlng) as [number, number][],
        distance_m: a.distance_m,
        duration_s: a.duration_s,
      })),
    });
  }

  // 代替ルートを持つ区間がなければ空
  if (segments.every((s) => s.alts.length === 0)) return [];

  // 代替ルートを1本構成: 各区間で代替があればそれを使い、なければ最短を使う
  const altGeometry: [number, number][] = [];
  let altDistance = 0;
  let altDuration = 0;

  for (let i = 0; i < segments.length; i++) {
    const seg = segments[i];
    const segResult = segmentResults[i];
    if (seg.alts.length > 0) {
      // 代替ルートの1本目を使用
      const alt = seg.alts[0];
      const pts = i === 0 ? alt.geometry : alt.geometry.slice(1); // 重複点を除去
      altGeometry.push(...pts);
      altDistance += alt.distance_m;
      altDuration += alt.duration_s;
    } else {
      // 代替なし → 最短を使用
      const pts = i === 0 ? seg.main : seg.main.slice(1);
      altGeometry.push(...pts);
      if (segResult) {
        altDistance += segResult.distance_m;
        altDuration += segResult.duration_s;
      }
    }
  }

  return altGeometry.length > 0
    ? [{ geometry: altGeometry, distance_m: altDistance, duration_s: altDuration }]
    : [];
}

/**
 * メインルートの geometry から特定 leg 部分を抽出する（フォールバック用）。
 * GeoJSON 座標を Leaflet 座標に変換済みで返す。
 */
function extractLegGeometry(
  fullGeometry: [number, number][],
  legs: RoadRouteResult['legs'],
  legIndex: number
): [number, number][] {
  // legs の distance 比率から geometry のおおよその範囲を推定
  const totalDist = legs.reduce((sum, l) => sum + l.distance_m, 0);
  if (totalDist === 0) return [];

  let startRatio = 0;
  for (let i = 0; i < legIndex; i++) {
    startRatio += legs[i].distance_m / totalDist;
  }
  const endRatio = startRatio + legs[legIndex].distance_m / totalDist;

  const totalPts = fullGeometry.length;
  const startIdx = Math.floor(startRatio * (totalPts - 1));
  const endIdx = Math.ceil(endRatio * (totalPts - 1));

  return fullGeometry.slice(startIdx, endIdx + 1).map(toLatlng) as [number, number][];
}

/**
 * 座標が2点以上のとき car/foot 両方をバックグラウンドで取得しキャッシュに格納。
 * 座標が変わるたびに呼び出す（前回のリクエストは自動キャンセル）。
 */
export function prefetchRoutes(coords: Coord[]): void {
  // 前回のプリフェッチをキャンセル
  prefetchController?.abort();

  if (coords.length < 2) {
    routeCache.car = null;
    routeCache.foot = null;
    return;
  }

  const controller = new AbortController();
  prefetchController = controller;
  const key = coordsKey(coords);
  const apiCoords: [number, number][] = coords.map((c) => [c.latitude, c.longitude]);

  // 3点以上の場合、OSRM は alternatives を返さないため
  // 各区間ごとに2点リクエストを送り、代替ルートを区間結合で構成する
  const needSegmentAlts = apiCoords.length > 2;

  const profiles: Array<'car' | 'foot'> = ['car', 'foot'];
  for (const profile of profiles) {
    // 既にキャッシュ済みならスキップ
    if (routeCache[profile]?.coordsKey === key) continue;

    prefetching[profile] = true;

    const mainPromise = fetchRouting(apiCoords, profile, controller.signal);

    // 各区間の代替ルートを並列取得
    const segmentPromises = needSegmentAlts
      ? apiCoords.slice(0, -1).map((_, i) =>
          fetchRouting([apiCoords[i], apiCoords[i + 1]], profile, controller.signal)
            .catch(() => null) // 区間ごとの失敗は無視
        )
      : [];

    Promise.all([mainPromise, Promise.all(segmentPromises)])
      .then(([mainResult, segmentResults]) => {
        if (controller.signal.aborted) return;
        const route = toRoadRoute(mainResult);

        // 代替ルートがない場合、区間ごとの代替を結合して全体の代替ルートを構成
        if (route.alternatives.length === 0 && segmentResults.length > 0) {
          route.alternatives = buildSegmentAlternatives(segmentResults, mainResult);
        }

        routeCache[profile] = { coordsKey: key, route };

        // 現在そのプロファイルを表示中なら即反映
        if (editor.routingMode === profile && coordsKey(editor.coordinates) === key) {
          editor.roadRoute = route;
          editor.routingLoading = false;
          editor.routingError = null;
        }
      })
      .catch((err) => {
        if (controller.signal.aborted) return;
        // 現在そのプロファイルを表示中ならエラーを反映
        if (editor.routingMode === profile && coordsKey(editor.coordinates) === key) {
          editor.routingError = err instanceof Error ? err.message : 'ルート取得に失敗しました';
          editor.routingLoading = false;
        }
      })
      .finally(() => {
        prefetching[profile] = false;
      });
  }
}

/** キャッシュをクリア */
export function clearRouteCache(): void {
  prefetchController?.abort();
  routeCache.car = null;
  routeCache.foot = null;
}
