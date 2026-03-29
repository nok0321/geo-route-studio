<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import L from 'leaflet';
  import 'leaflet/dist/leaflet.css';
  import { editor, addCoord, setPreview, prefetchRoutes, applyCachedRoute } from '../lib/routeStore.svelte';
  import { calculateRoute, greatCirclePath, rhumbLinePath, compareRoutes, computeVoronoi, computeDelaunay } from '../lib/geo';
  import { dividePolylineByDistance } from '../lib/utils/coords';
  let mapEl: HTMLDivElement;
  // $state にすることで $effect が map 初期化後も正しく追跡できる
  let map = $state<L.Map | null>(null);
  let polyline: L.Polyline | null = null;
  let markers: L.Marker[] = [];
  let divisionMarkers: L.CircleMarker[] = [];
  let gcPolyline: L.Polyline | null = null;
  let rhumbPolyline: L.Polyline | null = null;
  let routeComparisonLegend: L.Control | null = null;
  let voronoiLayers: L.Layer[] = [];
  let delaunayLayers: L.Polyline[] = [];
  let animMarker: L.Marker | null = null;
  let roadPolyline: L.Polyline | null = null;
  let altPolylines: L.Polyline[] = [];
  /** 代替ルートの色パレット */
  const ALT_ROUTE_COLORS = ['#e67e22', '#8e44ad', '#16a085'];
  /** デバウンス用タイマー ID */
  let routingDebounceTimer: ReturnType<typeof setTimeout> | null = null;
  let compareLayerA: L.Polyline | null = null;
  let compareLayerB: L.Polyline | null = null;
  let divergenceMarkers: L.CircleMarker[] = [];

  onMount(() => {
    const m = L.map(mapEl).setView([35.6762, 139.6503], 8);
    L.tileLayer('https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png', {
      attribution: '© <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors',
      maxZoom: 19,
    }).addTo(m);

    m.on('click', (e: L.LeafletMouseEvent) => {
      console.log('[MapEditor] map click:', e.latlng.lat, e.latlng.lng);
      addCoord(e.latlng.lat, e.latlng.lng);
    });

    console.log('[MapEditor] map initialized, size:', m.getSize());
    map = m;
  });

  onDestroy(() => {
    if (routingDebounceTimer !== null) clearTimeout(routingDebounceTimer);
    map?.remove();
  });

  // 座標変更を監視してルーティングをバックグラウンドでプリフェッチ
  // routingMode に関係なく常に car/foot 両方を取得しておく
  $effect(() => {
    const coords = editor.coordinates;
    if (coords.length < 2) return;

    // デバウンス 300ms で座標が安定してからプリフェッチ
    if (routingDebounceTimer !== null) clearTimeout(routingDebounceTimer);
    routingDebounceTimer = setTimeout(() => {
      prefetchRoutes(coords);
    }, 300);
  });

  // 座標・ルーティングモード・分割間隔変更を監視して地図更新
  $effect(() => {
    const coords = editor.coordinates;
    const routingMode = editor.routingMode; // reactivity のため参照
    const divisionKm = editor.divisionKm;   // reactivity のため参照
    void routingMode;
    void divisionKm;
    if (!map) return;

    const m = map; // null チェック後の確定参照

    // マーカー更新
    markers.forEach((mk) => m.removeLayer(mk));
    markers = coords.map((c, i) => {
      const marker = L.marker([c.latitude, c.longitude]);
      const tooltipText = c.place_name
        ? `${i + 1}: ${c.place_name.slice(0, 20)}`
        : `${i + 1}`;
      marker.bindTooltip(tooltipText, { permanent: true, direction: 'top', className: 'coord-label' });
      return marker.addTo(m);
    });

    // 直線モードに切替時のみ道路ルートをクリア
    if (editor.routingMode === 'straight') {
      roadPolyline?.remove();
      roadPolyline = null;
      altPolylines.forEach((p) => p.remove());
      altPolylines = [];
    }

    // ポリライン更新
    polyline?.remove();
    polyline = null;
    if (coords.length >= 2) {
      if (editor.routingMode === 'straight') {
        const latlngs: [number, number][] = coords.map((c) => [c.latitude, c.longitude]);
        polyline = L.polyline(latlngs, { color: '#3388ff', weight: 3 }).addTo(m);
        m.fitBounds(polyline.getBounds(), { padding: [40, 40] });
      }
    } else if (coords.length === 1) {
      m.setView([coords[0].latitude, coords[0].longitude], m.getZoom());
    }

    // WASM計算（直線モードのみ）
    if (editor.routingMode === 'straight') {
      if (coords.length >= 2) {
        const result = calculateRoute(coords, editor.divisionKm, editor.distanceMethod);
        console.log('[MapEditor] WASM calculateRoute result:', result);
        setPreview(result);

        // 分割点表示
        divisionMarkers.forEach((dm) => m.removeLayer(dm));
        divisionMarkers = [];
        if (result) {
          divisionMarkers = result.points.map((p) =>
            L.circleMarker([p.latitude, p.longitude], {
              radius: 3,
              color: '#ff7800',
              fillOpacity: 0.7,
              weight: 1,
            }).addTo(m)
          );
        }
      } else {
        setPreview(null);
        divisionMarkers.forEach((dm) => m.removeLayer(dm));
        divisionMarkers = [];
      }
    } else {
      // 道路モード: WASM計算・分割点は非表示
      setPreview(null);
      divisionMarkers.forEach((dm) => m.removeLayer(dm));
      divisionMarkers = [];

      if (coords.length >= 2) {
        // キャッシュヒットなら即表示
        const profile = editor.routingMode as 'car' | 'foot';
        if (!applyCachedRoute(profile)) {
          // まだプリフェッチ中 — loading 表示
          editor.routingLoading = true;
          editor.routingError = null;
        }
      } else {
        roadPolyline?.remove();
        roadPolyline = null;
        altPolylines.forEach((p) => p.remove());
        altPolylines = [];
        editor.roadRoute = null;
        editor.routingError = null;
      }
    }

    // 航路比較描画（大圏 vs 等角）
    gcPolyline?.remove();
    gcPolyline = null;
    rhumbPolyline?.remove();
    rhumbPolyline = null;
    if (routeComparisonLegend) {
      routeComparisonLegend.remove();
      routeComparisonLegend = null;
    }

    if (editor.showRouteComparison && coords.length >= 2) {
      const first = coords[0];
      const last = coords[coords.length - 1];

      // 大圏航路（青）
      const gcPoints = greatCirclePath(
        first.latitude, first.longitude,
        last.latitude, last.longitude,
        100
      );
      if (gcPoints) {
        const gcLatLngs: [number, number][] = gcPoints.map(
          (p) => [p.latitude, p.longitude] as [number, number]
        );
        gcPolyline = L.polyline(gcLatLngs, {
          color: '#2563EB',
          weight: 3,
          opacity: 0.8,
          dashArray: undefined,
        }).addTo(m);
      }

      // 等角航路（オレンジ破線）
      const rhumbPoints = rhumbLinePath(
        first.latitude, first.longitude,
        last.latitude, last.longitude,
        100
      );
      if (rhumbPoints) {
        const rhLatLngs: [number, number][] = rhumbPoints.map(
          (p) => [p.latitude, p.longitude] as [number, number]
        );
        rhumbPolyline = L.polyline(rhLatLngs, {
          color: '#EA580C',
          weight: 3,
          opacity: 0.8,
          dashArray: '8, 6',
        }).addTo(m);
      }

      // 凡例
      const legend = new L.Control({ position: 'bottomright' });
      legend.onAdd = () => {
        const div = L.DomUtil.create('div', 'route-legend');
        const cmp = compareRoutes(
          first.latitude, first.longitude,
          last.latitude, last.longitude
        );
        let html = '<div style="background:white;padding:6px 10px;border-radius:4px;font-size:12px;box-shadow:0 1px 4px rgba(0,0,0,0.3)">';
        html += '<div style="margin-bottom:4px"><span style="color:#2563EB;font-weight:bold">━━</span> 大圏航路';
        if (cmp) html += ` (${cmp.great_circle_km.toFixed(1)} km)`;
        html += '</div>';
        html += '<div><span style="color:#EA580C;font-weight:bold">╌╌</span> 等角航路';
        if (cmp) html += ` (${cmp.rhumb_km.toFixed(1)} km)`;
        html += '</div>';
        if (cmp && cmp.overhead_percent > 0.01) {
          html += `<div style="margin-top:4px;color:#666;font-size:11px">差: +${cmp.distance_overhead_km.toFixed(1)} km (${cmp.overhead_percent.toFixed(2)}%)</div>`;
        }
        html += '</div>';
        div.innerHTML = html;
        return div;
      };
      legend.addTo(m);
      routeComparisonLegend = legend;
    }

    // ボロノイ/ドロネー描画
    voronoiLayers.forEach((l) => m.removeLayer(l));
    voronoiLayers = [];
    delaunayLayers.forEach((l) => m.removeLayer(l));
    delaunayLayers = [];

    if (coords.length >= 3) {
      const colors = ['#e74c3c', '#3498db', '#2ecc71', '#f39c12', '#9b59b6', '#1abc9c', '#e67e22', '#34495e'];

      if (editor.showVoronoi) {
        const voronoi = computeVoronoi(coords);
        if (voronoi) {
          voronoi.cells.forEach((cell, idx) => {
            if (cell.vertices.length >= 3) {
              const latlngs: [number, number][] = cell.vertices.map(
                (v) => [v.latitude, v.longitude] as [number, number]
              );
              const polygon = L.polygon(latlngs, {
                color: colors[idx % colors.length],
                fillColor: colors[idx % colors.length],
                fillOpacity: 0.15,
                weight: 2,
              }).addTo(m);
              voronoiLayers.push(polygon);
            }
          });
        }
      }

      if (editor.showDelaunay) {
        const delaunay = computeDelaunay(coords);
        if (delaunay) {
          delaunay.triangles.forEach((tri) => {
            const latlngs: [number, number][] = [
              [coords[tri[0]].latitude, coords[tri[0]].longitude],
              [coords[tri[1]].latitude, coords[tri[1]].longitude],
              [coords[tri[2]].latitude, coords[tri[2]].longitude],
              [coords[tri[0]].latitude, coords[tri[0]].longitude],
            ];
            const line = L.polyline(latlngs, {
              color: '#e74c3c',
              weight: 2,
              opacity: 0.8,
            }).addTo(m);
            delaunayLayers.push(line);
          });
        }
      }
    }
  });

  // 道路ルート描画: editor.roadRoute の変更を監視して地図に描画
  $effect(() => {
    const route = editor.roadRoute;
    const mode = editor.routingMode;
    const divisionKm = editor.divisionKm;
    if (!map || mode === 'straight') return;
    const m = map;

    // 前のルートをクリア
    altPolylines.forEach((p) => p.remove());
    roadPolyline?.remove();
    divisionMarkers.forEach((dm) => m.removeLayer(dm));
    divisionMarkers = [];

    if (!route) {
      roadPolyline = null;
      altPolylines = [];
      return;
    }

    // 代替ルートを先に描画（最短ルートが上に重なるよう）
    altPolylines = route.alternatives.map((alt, i) =>
      L.polyline(alt.geometry, {
        color: ALT_ROUTE_COLORS[i % ALT_ROUTE_COLORS.length],
        weight: 4,
        opacity: 0.75,
        dashArray: '8, 6',
      }).addTo(m)
    );

    // 最短ルートポリライン描画
    const color = mode === 'car' ? '#3388ff' : '#27ae60';
    roadPolyline = L.polyline(route.geometry, { color, weight: 5, opacity: 0.9 }).addTo(m);
    m.fitBounds(roadPolyline.getBounds(), { padding: [40, 40] });

    // 道路ルート上の分割マーカー描画
    const splitPoints = dividePolylineByDistance(route.geometry, divisionKm);
    divisionMarkers = splitPoints.map((p) =>
      L.circleMarker(p, {
        radius: 3,
        color: '#ff7800',
        fillOpacity: 0.7,
        weight: 1,
      }).addTo(m)
    );
  });

  // アニメーション位置マーカーを更新
  $effect(() => {
    const pos = editor.animatedPosition;
    if (!map) return;
    const m = map;

    if (pos) {
      const latlng = L.latLng(pos.latitude, pos.longitude);
      if (animMarker) {
        animMarker.setLatLng(latlng);
      } else {
        animMarker = L.marker(latlng, {
          icon: L.divIcon({
            className: 'anim-marker',
            html: '<div class="anim-dot"></div>',
            iconSize: [16, 16],
            iconAnchor: [8, 8],
          }),
          zIndexOffset: 1000,
        }).addTo(m);
      }

      // Camera follow
      if (editor.animationFollowCamera) {
        m.panTo(latlng, { animate: true, duration: 0.3 });
      }
    } else {
      if (animMarker) {
        m.removeLayer(animMarker);
        animMarker = null;
      }
    }
  });

  // 比較モードのルート描画
  $effect(() => {
    if (!map) return;
    const m = map;

    // Clean up comparison layers
    compareLayerA?.remove();
    compareLayerA = null;
    compareLayerB?.remove();
    compareLayerB = null;
    divergenceMarkers.forEach(dm => m.removeLayer(dm));
    divergenceMarkers = [];

    if (!editor.compareMode) return;

    // Draw route A (blue)
    if (editor.compareRouteAWaypoints) {
      const latlngs: [number, number][] = editor.compareRouteAWaypoints.map(
        w => [w.latitude, w.longitude] as [number, number]
      );
      compareLayerA = L.polyline(latlngs, { color: '#2563EB', weight: 3 }).addTo(m);
    }

    // Draw route B (orange)
    if (editor.compareRouteBWaypoints) {
      const latlngs: [number, number][] = editor.compareRouteBWaypoints.map(
        w => [w.latitude, w.longitude] as [number, number]
      );
      compareLayerB = L.polyline(latlngs, { color: '#EA580C', weight: 3, dashArray: '6,4' }).addTo(m);
    }

    // Highlight divergence zones (red dots where deviation > threshold)
    if (editor.compareResult && editor.compareRouteAWaypoints) {
      const threshold = editor.compareThreshold;
      editor.compareResult.deviations.forEach((dev, i) => {
        if (dev > threshold && i < editor.compareRouteAWaypoints!.length) {
          const p = editor.compareRouteAWaypoints![i];
          const marker = L.circleMarker([p.latitude, p.longitude], {
            radius: 4,
            color: '#e74c3c',
            fillColor: '#e74c3c',
            fillOpacity: 0.7,
            weight: 1,
          }).addTo(m);
          divergenceMarkers.push(marker);
        }
      });
    }

    // Fit bounds to show both routes
    const allBounds: L.LatLng[] = [];
    if (compareLayerA) allBounds.push(...compareLayerA.getLatLngs() as L.LatLng[]);
    if (compareLayerB) allBounds.push(...compareLayerB.getLatLngs() as L.LatLng[]);
    if (allBounds.length > 0) {
      m.fitBounds(L.latLngBounds(allBounds), { padding: [40, 40] });
    }
  });

</script>

<div class="view-container">
  <div bind:this={mapEl} class="map"></div>
</div>

<style>
  .map {
    width: 100%;
    height: 100%;
  }
  .view-container {
    position: relative;
    width: 100%;
    height: 100%;
  }
  :global(.coord-label) {
    background: none;
    border: none;
    font-size: 0.7rem;
    font-weight: bold;
    color: #333;
  }
  :global(.anim-marker) {
    background: none !important;
    border: none !important;
  }
  :global(.anim-dot) {
    width: 16px;
    height: 16px;
    background: #e74c3c;
    border: 2px solid white;
    border-radius: 50%;
    box-shadow: 0 0 8px rgba(231, 76, 60, 0.6);
  }
</style>
