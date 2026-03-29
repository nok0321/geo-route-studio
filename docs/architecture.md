# Architecture Overview

## System Diagram

```
┌──────────────────────────────────────────────────────┐
│  Browser                                             │
│                                                      │
│  ┌─────────────────────────────────────────────────┐ │
│  │  Frontend (Svelte 5 + Vite)                     │ │
│  │                                                 │ │
│  │  MapEditor ── RouteForm ── CoordinateList       │ │
│  │  AnimationPlayer ── ComparePanel ── ShareModal  │ │
│  │                                                 │ │
│  │  ┌──────────┐  ┌─────────────┐                  │ │
│  │  │ geo_wasm │  │ geo_terrain │  ← WASM modules  │ │
│  │  │ (calc)   │  │ (WebGPU 3D)│                   │ │
│  │  └──────────┘  └─────────────┘                  │ │
│  │                                                 │ │
│  │  Leaflet.js (map) ── Dexie (IndexedDB offline)  │ │
│  │  Service Worker (PWA cache)                     │ │
│  └────────────────────┬────────────────────────────┘ │
│                       │ /api/*                       │
└───────────────────────┼──────────────────────────────┘
                        │ HTTP
┌───────────────────────▼──────────────────────────────┐
│  Backend (Axum 0.8)                                  │
│                                                      │
│  handlers/                                           │
│  ├── routes.rs      Route CRUD                       │
│  ├── calculate.rs   Calculation-only endpoint        │
│  ├── import.rs      CSV / GPX / KML import           │
│  ├── export.rs      Route export                     │
│  ├── geocode.rs     Reverse geocoding (→ Nominatim)  │
│  ├── routing.rs     Road routing (→ OSRM)            │
│  └── share.rs       Share token create/retrieve      │
│                                                      │
│  geo_core (linked as library)                        │
│  ├── Haversine / Vincenty / Rhumb / Great Circle     │
│  ├── Voronoi / Delaunay triangulation                │
│  └── Path division / Elevation stats                 │
│                                                      │
│  db/ ── SurrealDB client (embedded)                  │
│  parsers/ ── GPX / KML file parsers                  │
└───────────────────────┬──────────────────────────────┘
                        │ embedded
┌───────────────────────▼──────────────────────────────┐
│  SurrealDB 3.x                                       │
│  ├── route table     (metadata + GeoJSON LineString)  │
│  └── waypoint table  (per-point distance details)     │
│                                                      │
│  Storage: surrealkv (file) or mem:// (in-memory)     │
└──────────────────────────────────────────────────────┘
```

## Crate Dependency Graph

```
geo_core (no_std + alloc)
  ├── geo_wasm (wasm-bindgen → browser)
  ├── backend (Axum server)
  └── geo_terrain (WebGPU mesh → browser)
```

`geo_core` is the foundation — it compiles to both native (server) and WASM (browser) targets. This means the same distance calculations run server-side for persistence and client-side for real-time feedback, with zero code duplication.

## Key Design Decisions

### 1. `no_std` Core Library

`geo_core` uses `#![no_std]` with `extern crate alloc` so it can be compiled to WASM without pulling in the Rust standard library. Math functions come from `libm` instead of `std::f64`. This constraint keeps the WASM binary small and the library portable.

### 2. Embedded SurrealDB

SurrealDB runs in-process — no separate database server to manage. In development it can use in-memory storage (`mem://`), and in production it uses `surrealkv` (a pure-Rust key-value store) for file-based persistence. This simplifies deployment to a single binary.

### 3. Coordinate Ordering Convention

Different layers use different coordinate orders (see [Setup Guide](setup.md#coordinate-ordering-convention)). All conversions are centralized in two files to prevent bugs:
- `crates/backend/src/models/convert.rs`
- `frontend/src/lib/utils/coords.ts`

### 4. OSRM Proxy

Road routing requests go through the backend as a proxy to OSRM servers. This keeps API keys/URLs server-side, enables caching, and avoids CORS issues in the browser. The backend supports both car and foot routing profiles.

### 5. PWA / Offline Support

The frontend uses Workbox (via `vite-plugin-pwa`) for Service Worker generation and Dexie for IndexedDB storage. Map tiles, WASM files, and API responses are cached with different strategies:
- WASM/tiles: CacheFirst (long-lived)
- API responses: NetworkFirst with 5s timeout fallback

## Distance Calculation Methods

| Method | Model | Accuracy | Use Case |
|---|---|---|---|
| Haversine | Sphere (R=6371km) | ~0.3% error | Fast approximation, short distances |
| Vincenty | WGS-84 ellipsoid | ~0.5mm | Precise surveying, long distances |
| Rhumb line | Sphere | Exact for constant bearing | Marine navigation |
| Great circle | Sphere | Shortest path | Aviation, optimal routing |

## Data Flow: Creating a Route

```
1. User clicks on map
   → MapEditor.svelte captures [lat, lng]
   → Added to coordinate list (Svelte $state)

2. geo_wasm calculates distances in real-time
   → Haversine/Vincenty/Rhumb based on selected method
   → Results shown immediately (no server round-trip)

3. User clicks "Save"
   → POST /api/routes with coordinates
   → Backend recalculates with geo_core
   → Stores in SurrealDB (GeoJSON format: [lng, lat])
   → Returns saved route with ID

4. Route displayed on map
   → Polyline from coordinates
   → If road mode: OSRM route overlaid
```
