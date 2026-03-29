# 拡張機能設計インデックス

> Phase 5 以降の追加機能群。各機能は独立して実装可能だが、依存関係がある場合は明記。

## 機能一覧

| ID | 機能名 | カテゴリ | 設計書 | 優先度 | 依存 |
|----|--------|----------|--------|--------|------|
| F01 | 標高プロファイル | 可視化 | [F01_elevation_profile.md](./F01_elevation_profile.md) | High | - |
| F02 | アニメーション走行 | 可視化 | [F02_route_animation.md](./F02_route_animation.md) | Medium | - |
| F03 | ルート比較 | 可視化 | [F03_route_comparison.md](./F03_route_comparison.md) | Medium | - |
| F04 | Vincenty楕円体モデル | 計算エンジン | [F04_vincenty_ellipsoid.md](./F04_vincenty_ellipsoid.md) | High | - |
| F05 | 大圏航路 vs 等角航路 | 計算エンジン | [F05_great_circle_rhumb.md](./F05_great_circle_rhumb.md) | High | F04 |
| F06 | ボロノイ分割 | 計算エンジン | [F06_voronoi.md](./F06_voronoi.md) | Low | - |
| F07 | GPX/KML入出力 | 実用性 | [F07_gpx_kml.md](./F07_gpx_kml.md) | High | - |
| F08 | 逆ジオコーディング | 実用性 | [F08_reverse_geocoding.md](./F08_reverse_geocoding.md) | Medium | - |
| F09 | ルート共有URL | 実用性 | [F09_share_url.md](./F09_share_url.md) | Medium | - |
| F10 | WebGPU地形レンダリング | 技術 | [F10_webgpu_terrain.md](./F10_webgpu_terrain.md) | Low | F01 |
| F11 | オフライン対応（PWA） | 技術 | [F11_pwa_offline.md](./F11_pwa_offline.md) | Medium | - |
| F12 | 道路ルーティング | 実用性 | [F12_road_routing.md](./F12_road_routing.md) | High | - |

## 推奨実装順序

```
Phase 5a（計算エンジン強化）
  F04 Vincenty → F05 大圏/等角 → F06 ボロノイ
  ※ geo_core に閉じた変更。他への影響小。

Phase 5b（データ入出力）
  F07 GPX/KML → F01 標高プロファイル
  ※ GPXは標高データを含むため、先に実装すると F01 で活用可能。

Phase 5c（UX強化）
  F08 逆ジオコーディング → F02 アニメーション → F03 ルート比較 → F09 共有URL

Phase 5d（先進技術）
  F11 PWA → F10 WebGPU
  ※ PWA はオフライン基盤。WebGPU は実験的機能。
```

## アーキテクチャ影響マップ

```
geo_core (no_std)     ← F04, F05, F06 で大幅拡張
geo_wasm              ← F04, F05, F06 の WASM バインディング追加
backend               ← F01, F07, F08 で新ハンドラ追加
frontend              ← 全機能で UI 変更
外部API依存            ← F01 (Open-Meteo), F08 (Nominatim), F12 (OSRM)
ブラウザAPI依存        ← F10 (WebGPU), F11 (Service Worker)
```
