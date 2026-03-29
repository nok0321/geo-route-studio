# Development Setup Guide

## Prerequisites

| Tool | Minimum Version | Install |
|---|---|---|
| Rust | 1.75+ | [rustup.rs](https://rustup.rs/) |
| wasm-pack | 0.12+ | `cargo install wasm-pack` |
| Node.js | 20+ | [nodejs.org](https://nodejs.org/) |
| npm | 10+ | Included with Node.js |

### Optional

| Tool | Purpose |
|---|---|
| Chrome/Chromium | `wasm-pack test --headless --chrome` |
| Docker | Self-hosted OSRM routing server |

## Initial Setup

```bash
# Clone the repository
git clone https://github.com/<your-username>/geo-route-studio.git
cd geo-route-studio

# Verify Rust toolchain
rustup show
cargo --version
wasm-pack --version

# Install frontend dependencies
cd frontend
npm install
cd ..
```

## Running in Development

You need **two terminals** — one for the backend, one for the frontend.

### Terminal 1: Backend

```bash
cargo run -p backend
```

The backend starts on `http://localhost:3000` with SurrealDB embedded (no separate DB process needed). Data is stored at `./data/db/` by default.

For in-memory mode (data lost on restart):

```bash
DB_PATH=mem:// cargo run -p backend
```

### Terminal 2: Frontend

```bash
cd frontend
npm run dev
```

This automatically runs `wasm-pack build` before starting Vite. The frontend is served at `http://localhost:5173` and proxies `/api/*` to the backend.

## Building for Production

```bash
# Build WASM (release mode)
wasm-pack build crates/geo_wasm --target bundler \
  --out-dir ../../frontend/src/lib/wasm

# Build frontend
cd frontend && npm run build && cd ..

# Build backend (release)
cargo build -p backend --release

# Run (serves frontend from ./dist)
STATIC_DIR=./frontend/dist ./target/release/backend
```

## Running Tests

```bash
# All Rust tests
cargo test --workspace

# Individual crates
cargo test -p geo_core
cargo test -p backend

# WASM tests (requires Chrome)
wasm-pack test crates/geo_wasm --headless --chrome

# Frontend tests
cd frontend && npm test

# Linting
cargo clippy --workspace -- -D warnings
cargo fmt --all -- --check
cd frontend && npx svelte-check
```

## Environment Variables

All configuration is via environment variables (no `.env` file committed):

| Variable | Default | Description |
|---|---|---|
| `PORT` | `3000` | Backend listen port |
| `HOST` | `127.0.0.1` | Backend bind address |
| `DB_PATH` | `./data/db` | SurrealDB storage path (`mem://` for in-memory) |
| `STATIC_DIR` | `./dist` | Built frontend assets for production serving |
| `CORS_ORIGINS` | `*` (dev) | Comma-separated allowed origins. **Set in production.** |
| `OSRM_CAR_URL` | `https://router.project-osrm.org` | OSRM car routing endpoint |
| `OSRM_FOOT_URL` | `https://routing.openstreetmap.de/routed-foot` | OSRM foot routing endpoint |

For local `.env` files, copy the example:

```bash
cp .env.example .env
```

## Self-Hosting OSRM (Optional)

The default config uses public OSRM servers which have rate limits. For production or heavy development, run OSRM locally:

```bash
# Download OSM data (e.g., Japan)
wget https://download.geofabrik.de/asia/japan-latest.osm.pbf

# Process for car routing
docker run -t -v $(pwd):/data ghcr.io/project-osrm/osrm-backend \
  osrm-extract -p /opt/car.lua /data/japan-latest.osm.pbf
docker run -t -v $(pwd):/data ghcr.io/project-osrm/osrm-backend \
  osrm-partition /data/japan-latest.osrm
docker run -t -v $(pwd):/data ghcr.io/project-osrm/osrm-backend \
  osrm-customize /data/japan-latest.osrm

# Run
docker run -t -p 5000:5000 -v $(pwd):/data ghcr.io/project-osrm/osrm-backend \
  osrm-routed --algorithm mld /data/japan-latest.osrm

# Point the app to your local instance
OSRM_CAR_URL=http://localhost:5000 cargo run -p backend
```

## Coordinate Ordering Convention

This project uses **different coordinate orders** across layers. This is the most common source of bugs:

| Layer | Order | Example |
|---|---|---|
| geo_core / REST API | `latitude, longitude` (separate fields) | `{ lat: 35.68, lon: 139.76 }` |
| SurrealDB / GeoJSON | `[longitude, latitude]` | `[139.76, 35.68]` |
| Leaflet.js | `[latitude, longitude]` | `[35.68, 139.76]` |

Conversions are centralized in:
- Backend: `crates/backend/src/models/convert.rs`
- Frontend: `frontend/src/lib/utils/coords.ts`

**Never convert coordinates outside these files.**

## Troubleshooting

### WASM build fails
```bash
# Ensure wasm-pack is up to date
cargo install wasm-pack --force

# Clean and rebuild
rm -rf frontend/src/lib/wasm
wasm-pack build crates/geo_wasm --target bundler --dev \
  --out-dir ../../frontend/src/lib/wasm
```

### SurrealDB lock error
```bash
# Another backend instance may be running
# Kill it, or use in-memory mode
DB_PATH=mem:// cargo run -p backend
```

### Frontend proxy 502
Make sure the backend is running on port 3000 before starting the frontend dev server.
