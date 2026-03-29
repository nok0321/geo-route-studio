/// アプリケーション設定（環境変数から読み込む）
#[derive(Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    /// SurrealDB のパス（"mem://" でインメモリ、"surrealkv://path" でファイル永続化）
    pub db_path: String,
    pub static_dir: String,
    /// 許可する CORS オリジン一覧（カンマ区切り）。
    /// 本番環境では `CORS_ORIGINS=https://example.com` のように必ず設定すること。
    /// 未設定時は開発用として全許可（*）にフォールバックする。本番では使用禁止。
    pub cors_origins: Vec<String>,
    /// 車ルーティング用 OSRM サーバーのベース URL（/route/v1/... を付けない）。
    /// 本番は `OSRM_CAR_URL=http://localhost:5000` のように Docker セルフホストを指定。
    pub osrm_car_url: String,
    /// 徒歩ルーティング用 OSRM サーバーのベース URL。
    /// デフォルトは routing.openstreetmap.de の foot インスタンス。
    /// 本番は `OSRM_FOOT_URL=http://localhost:5001` のように指定。
    pub osrm_foot_url: String,
}

impl Config {
    /// 環境変数から設定を構築する
    pub fn from_env() -> Self {
        let cors_origins = std::env::var("CORS_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        Self {
            host: std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: std::env::var("PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(3000),
            db_path: std::env::var("DB_PATH").unwrap_or_else(|_| "./data/db".into()),
            static_dir: std::env::var("STATIC_DIR").unwrap_or_else(|_| "./dist".into()),
            cors_origins,
            osrm_car_url: std::env::var("OSRM_CAR_URL")
                .unwrap_or_else(|_| "https://router.project-osrm.org".into()),
            osrm_foot_url: std::env::var("OSRM_FOOT_URL")
                .unwrap_or_else(|_| "https://routing.openstreetmap.de/routed-foot".into()),
        }
    }
}
