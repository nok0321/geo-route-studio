# Geo Route Studio

A full-stack geographic route planning and analysis tool built with **Rust**, **WebAssembly**, **Svelte 5**, and **SurrealDB**.

Plot waypoints on an interactive map, calculate distances using multiple geodesic models (Haversine, Vincenty, Rhumb line), route via roads with OSRM, and visualize results — all powered by a shared `no_std` Rust core that runs both server-side and in the browser via WASM.

## Screenshots

| Main Screen | Route Planning (Straight Line) | Road Routing (Car) |
|---|---|---|
| ![Main](docs/images/screenshot-main.png) | ![Route](docs/images/screenshot-route.png) | ![Road](docs/images/screenshot-road-routing.png) |

## Features

### Core Calculations (`geo_core` — `no_std`)
- **Haversine** spherical distance, bearing, and path division
- **Vincenty** ellipsoidal (WGS-84) distance — inverse and direct problems
- **Great circle vs Rhumb line** comparison with intermediate point generation
- **Voronoi / Delaunay** triangulation from geographic coordinates
- **Elevation statistics** (gain, loss, min, max)

### Route Planning
- Click-to-place waypoints on a Leaflet map
- Straight-line, car, and foot routing modes (OSRM integration)
- Alternative route display
- Path division at configurable intervals
- Route comparison overlay

### Data I/O
- CSV / GPX / KML import and export
- Reverse geocoding via Nominatim
- Shareable compressed route URLs
- Full CRUD with SurrealDB persistence

### Visualization & UX
- Route animation playback
- WebGPU 3D terrain rendering
- PWA with offline support (Service Worker + IndexedDB)
- Online/offline status indicator

## Architecture

```
Frontend (Svelte 5 + Leaflet.js + geo_wasm WASM)
    |  HTTP REST /api/
Backend (Axum 0.8 + geo_core + SurrealDB embedded)
    |  embedded
SurrealDB (surrealkv / in-memory)
```

| Crate | Role |
|---|---|
| `crates/geo_core` | Core algorithms — `no_std` + `alloc`, portable to WASM and server |
| `crates/geo_wasm` | `wasm-bindgen` wrapper for browser-side calculations |
| `crates/backend` | Axum REST API, SurrealDB CRUD, OSRM proxy, file parsers |
| `crates/geo_terrain` | WebGPU terrain mesh generation (WASM) |
| `frontend/` | Svelte 5 SPA with Leaflet, state management via `$state` runes |

## Prerequisites

- **Rust** 1.75+ (2021 edition)
- **wasm-pack** 0.12+
- **Node.js** 20+
- **npm** 10+

## Quick Start

```bash
# 1. Clone
git clone https://github.com/<your-username>/geo-route-studio.git
cd geo-route-studio

# 2. Install frontend dependencies
cd frontend && npm install && cd ..

# 3. Start the backend (SurrealDB embedded, no separate DB needed)
cargo run -p backend
# Backend listens on http://localhost:3000

# 4. Start the frontend dev server (builds WASM automatically)
cd frontend && npm run dev
# Open http://localhost:5173
```

## Build & Test

```bash
# Rust workspace
cargo check --workspace
cargo test --workspace
cargo clippy --workspace -- -D warnings
cargo fmt --all

# WASM (dev)
wasm-pack build crates/geo_wasm --target bundler --dev \
  --out-dir ../../frontend/src/lib/wasm

# Frontend
cd frontend
npm run build          # Production build (includes WASM)
npx svelte-check       # Type check
npm test               # Vitest
```

## Environment Variables

| Variable | Default | Description |
|---|---|---|
| `PORT` | `3000` | Backend listen port |
| `HOST` | `127.0.0.1` | Backend bind address |
| `DB_PATH` | `./data/db` | SurrealDB storage path (`mem://` for in-memory) |
| `STATIC_DIR` | `./dist` | Path to built frontend assets |
| `CORS_ORIGINS` | `*` (dev only) | Comma-separated allowed origins |
| `OSRM_CAR_URL` | `https://router.project-osrm.org` | OSRM car routing server |
| `OSRM_FOOT_URL` | `https://routing.openstreetmap.de/routed-foot` | OSRM foot routing server |

## API Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/api/routes` | List all saved routes |
| `POST` | `/api/routes` | Create a new route |
| `GET` | `/api/routes/{id}` | Get route details |
| `PATCH` | `/api/routes/{id}` | Update route metadata |
| `DELETE` | `/api/routes/{id}` | Delete a route |
| `POST` | `/api/routes/{id}/waypoints` | Recalculate waypoints |
| `POST` | `/api/calculate` | Calculate without saving |
| `POST` | `/api/import/csv` | Import from CSV |
| `POST` | `/api/import/gpx` | Import from GPX |
| `POST` | `/api/import/kml` | Import from KML |
| `GET` | `/api/routes/{id}/export` | Export route |
| `GET` | `/api/geocode/reverse` | Reverse geocoding (Nominatim proxy) |
| `POST` | `/api/routing` | Road routing (OSRM proxy) |
| `POST` | `/api/share` | Create share token |
| `GET` | `/api/share/{token}` | Retrieve shared route |

Full API specification: [`DESIGN/04_api.md`](DESIGN/04_api.md)

## Project Structure

```
geo-route-studio/
├── crates/
│   ├── geo_core/          # Core algorithms (no_std + alloc)
│   │   └── src/
│   │       ├── calculator.rs   # Haversine distance/bearing
│   │       ├── vincenty.rs     # Vincenty ellipsoid model
│   │       ├── rhumb.rs        # Rhumb line / great circle
│   │       ├── voronoi.rs      # Voronoi / Delaunay
│   │       ├── path.rs         # Path division
│   │       ├── elevation.rs    # Elevation statistics
│   │       └── comparison.rs   # Route comparison
│   ├── geo_wasm/          # wasm-bindgen wrapper
│   ├── backend/           # Axum REST API + SurrealDB
│   │   └── src/
│   │       ├── handlers/       # Route, calculate, import, export, etc.
│   │       ├── db/             # SurrealDB operations
│   │       ├── models/         # Request/response types + coordinate conversion
│   │       └── parsers/        # GPX/KML parsers
│   └── geo_terrain/       # WebGPU terrain rendering (WASM)
├── frontend/
│   └── src/
│       ├── components/         # Svelte 5 components
│       │   ├── MapEditor.svelte
│       │   ├── RouteForm.svelte
│       │   ├── CoordinateList.svelte
│       │   ├── AnimationPlayer.svelte
│       │   ├── ComparePanel.svelte
│       │   └── ...
│       ├── lib/                # API client, stores, utilities
│       └── shaders/            # WebGPU WGSL shaders
├── DESIGN/                # Architecture and feature design docs
│   ├── 00_overview.md
│   ├── 01_geo_core.md ... 06_frontend.md
│   └── features/          # F01–F12 feature specs
└── data/                  # Sample CSV + SurrealDB data dir
```

## Design Documents

Detailed design specifications are in [`DESIGN/`](DESIGN/):

- [Architecture Overview](DESIGN/00_overview.md)
- [geo_core Design](DESIGN/01_geo_core.md) — Algorithms, `no_std` constraints
- [geo_wasm Design](DESIGN/02_geo_wasm.md) — WASM bindings, TypeScript types
- [Database Schema](DESIGN/03_database.md) — SurrealDB tables, coordinate ordering
- [API Specification](DESIGN/04_api.md) — All endpoints with request/response schemas
- [Backend Design](DESIGN/05_backend.md) — Axum handlers, error handling
- [Frontend Design](DESIGN/06_frontend.md) — Svelte 5 components, state management

Feature design docs: [Feature Index](DESIGN/features/00_feature_index.md)

## Tech Stack

| Layer | Technology |
|---|---|
| Core library | Rust (`no_std` + `alloc` + `libm`) |
| WASM binding | `wasm-pack` + `wasm-bindgen` + `serde-wasm-bindgen` |
| Backend | Axum 0.8, Tokio, SurrealDB 3.x (embedded) |
| Frontend | Svelte 5 (runes), Vite 6, TypeScript (strict) |
| Map | Leaflet.js |
| 3D Terrain | WebGPU + custom WGSL shaders |
| Offline | Service Worker (Workbox), IndexedDB (Dexie) |
| Routing | OSRM (car/foot profiles) |
| Geocoding | Nominatim |

## License

MIT
