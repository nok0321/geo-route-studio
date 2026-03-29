# Geo Route Studio
Rust Workspace (geo_core no_std / geo_wasm wasm-bindgen / backend Axum 0.8 + SurrealDB 3) / Svelte 5 + Vite / wasm-pack

## Commands
```sh
# Workspace
cargo check --workspace        # Check
cargo build --workspace        # Build
cargo test --workspace         # Test (all)
cargo test -p geo_core         # Test (single crate)
cargo clippy --workspace -- -D warnings  # Lint
cargo fmt --all                # Format

# geo_wasm
wasm-pack build crates/geo_wasm --target bundler --dev --out-dir ../../frontend/src/lib/wasm   # Dev
wasm-pack build crates/geo_wasm --target bundler --out-dir ../../frontend/src/lib/wasm          # Prod
wasm-pack test crates/geo_wasm --headless --chrome

# backend
cargo run -p backend                           # Start
DB_PATH=./data/db PORT=3000 cargo run -p backend  # With env

# frontend (cd frontend)
npm run dev      # Dev (includes WASM build)
npm run build    # Prod
npx svelte-check # Type check
```

## Architecture
```
frontend/ (Svelte 5 + Leaflet.js + geo_wasm WASM)
    ↕ HTTP REST /api/
crates/backend/ (Axum 0.8 + geo_core + SurrealDB embedded)
    ↕ embedded
SurrealDB (kv-rocksdb)
```
- `crates/geo_core/` — Haversine/方位角/経路分割（no_std + alloc）
- `crates/geo_wasm/` — geo_core の wasm-bindgen ラッパー
- `crates/backend/`  — Axum REST API + SurrealDB CRUD
- `frontend/src/`    — components/ + lib/(geo.ts, api.ts, routeStore.svelte.ts)
- 詳細設計: `DESIGN/` 配下

## Critical Constraints (エージェントが間違えやすい箇所)

### 座標系 — 層ごとに順序が異なる
| 層 | 形式 | 例 |
|---|---|---|
| geo_core / API | `latitude`, `longitude`（別フィールド） | `{ lat: 35.68, lon: 139.76 }` |
| SurrealDB / GeoJSON | `[longitude, latitude]` | `[139.76, 35.68]` |
| Leaflet.js | `[latitude, longitude]` | `[35.68, 139.76]` |
- 変換は `models/convert.rs`（backend）と `utils/coords.ts`（frontend）で一元管理。他の場所で変換しない。

### geo_core は no_std
- `std::` の import 禁止。数学関数は `libm::sin`, `libm::cos` 等を使う
- `#![no_std]` + `extern crate alloc;` を維持（破ると WASM が動かない）

### geo_wasm
- 複雑な型は `serde-wasm-bindgen::to_value()` を使う（`JsValue::from_serde()` 禁止）
- `#![no_std]` を書かない（wasm-bindgen は std 必須）

### backend (Axum 0.8)
- パスパラメータ: `{id}` 記法（`:id` は旧記法）
- ハンドラ引数順: `State` → `Path`/`Query` → `Json`（`Json` は最後）
- エラーは `AppError` → `IntoResponse`。SurrealDB は embedded のみ

### frontend (Svelte 5)
- TypeScript strict / `any` 禁止 / `$state` rune（`svelte/store` 不使用）
- `onMount` 内で Leaflet / WASM 初期化（SSR 非対応のため）

## Rules
- `unwrap()`/`expect()` はテストのみ。本番は `?` か明示的エラー処理
- clippy 警告ゼロ維持（`-D warnings`）
- 新規 `pub` 関数にドキュメントコメント必須
- geo_core 修正時は geo_wasm + backend 両方でテスト確認
- geo_core 数値テスト: 実測値と5km以内の誤差許容
- wasm-pack ビルド後に `frontend/src/lib/wasm/` の生成物を確認

## NEVER
- `DB_PATH` や接続情報をコードに直書き（環境変数経由）
- `.env` ファイルをコミット
- `--no-verify` でコミット
- geo_core に `std::` を import
- 座標変換を convert.rs / coords.ts 以外で実施

## Agent Config
- サブエージェント: 最大4並列、sonnet モデル（メインのみ opus）
- クレート依存順: geo_core → geo_wasm / backend → frontend
- コンテキスト管理: 50%で`/compact`検討、70%で`/checkpoint save`→`/clear`
