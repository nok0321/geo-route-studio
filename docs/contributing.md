# Contributing Guide

## Development Workflow

1. Create a feature branch from `main`
2. Make changes following the conventions below
3. Run the full test suite
4. Submit a pull request

## Code Conventions

### Rust

- **No `unwrap()` / `expect()`** in production code — use `?` or explicit error handling (test code is exempt)
- **`clippy` warnings = errors** — run `cargo clippy --workspace -- -D warnings`
- **Document all `pub` items** with `///` doc comments
- **`geo_core` is `no_std`** — never use `std::` imports; use `libm` for math functions
- Format with `cargo fmt --all`

### TypeScript / Svelte

- **TypeScript strict mode** — no `any` types
- **Svelte 5 runes** (`$state`, `$derived`, `$effect`) — do not use `svelte/store`
- Initialize Leaflet and WASM inside `onMount` (not SSR-compatible)

### Coordinate Handling

Convert coordinates **only** in the designated files:

| Layer | Conversion File |
|---|---|
| Backend | `crates/backend/src/models/convert.rs` |
| Frontend | `frontend/src/lib/utils/coords.ts` |

### Error Handling

- Backend errors go through `AppError` → `IntoResponse`
- Frontend API errors are caught and displayed in the UI
- Never expose internal error details to the client

## Testing

```bash
# Run everything
cargo test --workspace
cd frontend && npm test

# Run a specific crate
cargo test -p geo_core

# WASM browser tests
wasm-pack test crates/geo_wasm --headless --chrome

# geo_core numeric tests allow up to 5km tolerance against real-world values
```

## Adding a Feature to `geo_core`

When modifying `geo_core`, you must verify both downstream consumers:

```bash
# 1. Core tests
cargo test -p geo_core

# 2. WASM binding still works
wasm-pack build crates/geo_wasm --target bundler --dev \
  --out-dir ../../frontend/src/lib/wasm

# 3. Backend still compiles and passes tests
cargo test -p backend
```

## Design Documents

Before implementing a new feature, check if a design spec exists in `DESIGN/features/`. If not, create one following the pattern of existing specs. The feature index is at [`DESIGN/features/00_feature_index.md`](../DESIGN/features/00_feature_index.md).

## Commit Messages

Use conventional-style messages:

```
feat: add rhumb line intermediate points
fix: correct coordinate order in GPX export
docs: update API endpoint documentation
refactor: extract path division into separate module
test: add Vincenty antipodal convergence test
```
