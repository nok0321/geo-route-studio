# 設計書インデックス: Geo Route Studio

## ドキュメント一覧

| ファイル | 対象コンポーネント | 主な内容 |
|---|---|---|
| [01_geo_core.md](./01_geo_core.md) | `crates/geo_core` | C++→Rust移植、Haversine/方位角/分割、no_std設計 |
| [02_geo_wasm.md](./02_geo_wasm.md) | `crates/geo_wasm` | wasm-bindgen API、ビルド手順、TypeScript型定義 |
| [03_database.md](./03_database.md) | SurrealDB | スキーマ定義、CRUDクエリ、座標系の注意点 |
| [04_api.md](./04_api.md) | REST API | 全エンドポイント仕様、リクエスト/レスポンス形式 |
| [05_backend.md](./05_backend.md) | `crates/backend` | Axum構成、ハンドラ、エラー処理、テスト |
| [06_frontend.md](./06_frontend.md) | `frontend/` | Svelte 5コンポーネント、状態管理、WASM統合 |

---

## Cargo Workspace 構成

```toml
# geo_route_studio/Cargo.toml
[workspace]
members = [
    "crates/geo_core",
    "crates/geo_wasm",
    "crates/backend",
    "crates/geo_terrain",  # F10 WebGPU地形
]
resolver = "2"

[workspace.dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
tokio = { version = "1", features = ["full"] }
```

---

## 全体アーキテクチャ（再掲）

```
┌────────────────────────────────────────────────┐
│  Frontend (Svelte 5 + Leaflet.js)              │
│  ├── MapEditor     地図・クリック入力           │
│  ├── RouteForm     保存・設定                   │
│  ├── CoordinateList 座標一覧                    │
│  ├── RouteHistory  保存済み経路                 │
│  └── FileUpload    CSVインポート                │
│                                                │
│  geo_wasm (WASM)  ← geo_core をWASM化          │
│  リアルタイム計算（サーバー通信不要）            │
└───────────────┬────────────────────────────────┘
                │ HTTP REST (/api/...)
┌───────────────▼────────────────────────────────┐
│  Backend (Axum 0.8 + geo_core)                 │
│  ├── handlers/routes.rs   Route CRUD           │
│  ├── handlers/calculate.rs 計算のみ            │
│  ├── handlers/import.rs   CSVインポート         │
│  └── db/                  SurrealDB操作        │
└───────────────┬────────────────────────────────┘
                │ embedded
┌───────────────▼────────────────────────────────┐
│  SurrealDB 3.x (RocksDB, embedded)             │
│  ├── route    テーブル（経路メタ・LineString）  │
│  └── waypoint テーブル（分割点・距離情報）      │
└────────────────────────────────────────────────┘
```

---

## 重要な設計上の決定事項

### 1. geo_core は no_std
WASM とバックエンドで共有するため `no_std` + `alloc` 対応。
数学関数は `libm` クレートで提供（`std::f64` の代替）。

### 2. SurrealDB は embedded モード
別サーバー不要。開発時は `kv-mem`、本番は `kv-surrealkv`（純 Rust 実装、LLVM 不要）を切り替える。

### 3. 座標系の変換ルール（重要）
| 層 | 緯度・経度の順序 |
|---|---|
| geo_core / WASM | latitude, longitude（別フィールド） |
| SurrealDB / GeoJSON | `[longitude, latitude]`（GeoJSON標準） |
| Leaflet.js | `[latitude, longitude]` |
| API リクエスト | `{latitude, longitude}`（明示的フィールド名） |

→ 変換は `models/convert.rs`（backend）と `utils/coords.ts`（frontend）で一元管理。

### 4. WASM はリアルタイムプレビュー専用
地図クリック時の即時フィードバックに使用。
**保存** 時はバックエンドAPIが正式な計算を実行（信頼できる単一ソース）。

### 5. Plain Svelte（SvelteKit不使用）
バックエンドAPIが別サーバーの単純SPA構成のため、SvelteKitは過剰。

---

## 実装順序（推奨）

```
Phase 1: geo_core
  → C++コードをRustに移植、ユニットテストで動作保証

Phase 2: backend
  → Axum + SurrealDB でAPIを実装
  → axum-test で統合テスト

Phase 3: geo_wasm
  → geo_core をWASM化
  → wasm-bindgen-test でブラウザテスト

Phase 4: frontend
  → Svelte + Leaflet で地図UI
  → WASM統合、API接続

Phase 5: 拡張機能（詳細は features/ 配下）
  → 5a: 計算エンジン強化（F04 Vincenty → F05 大圏/等角 → F06 ボロノイ）
  → 5b: データ入出力（F07 GPX/KML → F01 標高プロファイル）
  → 5c: UX強化（F08 逆ジオコーディング → F02 アニメーション → F03 比較 → F09 共有URL）
  → 5d: 先進技術（F11 PWA → F10 WebGPU地形）
```

> 拡張機能の設計書一覧: [features/00_feature_index.md](./features/00_feature_index.md)
