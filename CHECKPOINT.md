# Checkpoint: F12 道路ルーティング実装完了
Updated: 2026-03-29T16:00:00+09:00
Session: current

## 目標
F12_road_routing.md の仕様に基づき、OSRM プロキシによる道路ルーティング機能を実装する。

---

## 完了済み

- [x] F12 Step 1: バックエンド実装
  - config.rs: `osrm_url` フィールド追加（OSRM_URL 環境変数、デフォルト: public demo）
  - config.rs: `#[derive(Clone)]` 追加
  - app.rs: `AppState` に `config: Config` フィールド追加
  - app.rs: `/api/routing` ルート登録
  - handlers/routing.rs: 新規作成（OSRM プロキシハンドラ）
  - handlers/mod.rs: `pub mod routing;` 追加
  - main.rs: AppState 初期化に config 追加
  - tests/routes_test.rs: setup() に osrm_url・config 追加

- [x] F12 Step 2: フロントエンド実装
  - routeStore.svelte.ts: `RoutingMode`, `RoadRoute` 型追加、`routingMode/roadRoute/routingLoading/routingError` フィールド追加
  - api.ts: `fetchRouting()` 関数追加
  - RouteForm.svelte: 経路モードトグル（直線/車/徒歩）追加、道路モード時は分割間隔・計算方式を非表示、道路距離・所要時間表示
  - MapEditor.svelte: 道路モード時は OSRM API 呼び出し + roadPolyline 描画（car=青, foot=緑）、デバウンス 300ms

- [x] ビルド確認: `cargo check --workspace` OK / `npx svelte-check` 0 errors 0 warnings

---

## 進行中
なし

---

## 未着手

- [ ] アニメーション走行（F02）との統合: routingMode が car/foot の場合、roadRoute.geometry を使う
- [ ] 標高プロファイル（F01）との統合確認
- [ ] 3D 地形ビュー（F10）との統合確認
- [ ] 公開デモサーバーでの E2E テスト

---

## 重要な決定事項

| 決定 | 理由 |
|---|---|
| AppState に config を持たせた | routing.rs から osrm_url にアクセスするため |
| $effect 内で routingMode を void 参照 | Svelte 5 の reactivity で routingMode 変更を追跡するため |
| デバウンス 300ms | 座標追加ごとにリクエストを送らないよう |

---

## 環境状態
- Git: git 管理なし
- Cargo workspace: 全チェック通過
- frontend: svelte-check 0 errors 0 warnings
- OSRM: 開発時は公開デモ (car のみ)。本番は OSRM_URL 環境変数でセルフホスト URL を設定

---

## 次のセッションへの申し送り

F12 実装は完了。次の候補:
1. F02 アニメーション走行との統合（roadRoute.geometry を AnimationPlayer に渡す）
2. E2E テスト（公開デモで car ルートの描画確認）
3. 他の設計書（DESIGN/features/ 配下）の機能実装

実装フェーズ: F12 完了
