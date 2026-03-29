pub mod models;
pub mod route;
pub mod waypoint;

use surrealdb::{engine::any, Surreal};

/// 統一 DB 接続型（本番: RocksDB / テスト: Mem、どちらも同じ型で扱う）
pub type DbConn = Surreal<any::Any>;

/// SurrealKV 永続化接続（本番用、純 Rust 実装で LLVM 不要）
pub async fn connect(db_path: &str) -> anyhow::Result<DbConn> {
    let url = format!("surrealkv://{db_path}");
    let db = any::connect(url).await?;
    db.use_ns("geo_route_studio").use_db("main").await?;
    Ok(db)
}

/// インメモリ接続（テスト・開発用）
pub async fn connect_mem() -> anyhow::Result<DbConn> {
    let db = any::connect("mem://").await?;
    db.use_ns("geo_route_studio").use_db("main").await?;
    Ok(db)
}

/// SurrealQL スキーマのマイグレーション
///
/// SCHEMALESS テーブルにインデックスのみ定義する（geometry 型の構文差異を回避）。
/// フィールドバリデーションはアプリ層（models/request.rs）で実施する。
pub async fn migrate(db: &DbConn) -> anyhow::Result<()> {
    db.query(
        "
        DEFINE TABLE IF NOT EXISTS route;
        DEFINE TABLE IF NOT EXISTS waypoint;
        DEFINE TABLE IF NOT EXISTS share;

        DEFINE INDEX IF NOT EXISTS idx_route_created_at
            ON TABLE route FIELDS created_at;

        DEFINE INDEX IF NOT EXISTS idx_waypoint_route_seq
            ON TABLE waypoint FIELDS route, seq;

        DEFINE INDEX IF NOT EXISTS idx_share_token
            ON TABLE share FIELDS token UNIQUE;
        ",
    )
    .await?;
    Ok(())
}
