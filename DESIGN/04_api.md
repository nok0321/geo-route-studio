# 設計書 04: REST API 仕様

## ベースURL

```
http://localhost:3000/api
```

---

## エンドポイント一覧

### コアエンドポイント（Phase 1-4）

| Method | Path | 説明 |
|--------|------|------|
| GET    | `/health` | ヘルスチェック |
| GET    | `/routes` | 経路一覧取得 |
| POST   | `/routes` | 経路作成（計算＋保存） |
| GET    | `/routes/{id}` | 経路詳細取得（Waypoint込み） |
| PATCH  | `/routes/{id}` | 経路メタ情報更新（名前・説明） |
| DELETE | `/routes/{id}` | 経路削除 |
| POST   | `/routes/{id}/waypoints` | Waypoint再計算・更新 |
| POST   | `/calculate` | 保存せず計算のみ |
| POST   | `/import/csv` | CSVから経路計算＋保存 |

### Feature エンドポイント（Phase 5 拡張）

| Method | Path | 説明 | Feature |
|--------|------|------|---------|
| GET    | `/elevation` | 標高データ取得（Open-Meteo プロキシ） | F01 |
| GET    | `/distance` | 2点間距離計算（Vincenty対応） | F04 | **未実装** |
| POST   | `/routes/{id}/divide` | 既存ルートを指定距離で再分割 | F04 | **未実装** |
| GET    | `/rhumb` | 等角航路計算 | F05 | **未実装** |
| GET    | `/routes/compare` | 大圏 vs 等角 比較 | F05 | **未実装** |
| POST   | `/import/gpx` | GPXファイルから経路インポート | F07 |
| POST   | `/import/kml` | KMLファイルから経路インポート | F07 |
| GET    | `/routes/{id}/export` | ルートを GPX/KML/GeoJSON でエクスポート | F07 |
| GET    | `/geocode/reverse` | 逆ジオコーディング（Nominatim プロキシ） | F08 |
| POST   | `/geocode/batch` | バッチ逆ジオコーディング投入 | F08 | **未実装** |
| GET    | `/geocode/batch/{job_id}/status` | バッチジョブ進捗確認 | F08 | **未実装** |
| POST   | `/share` | ルート共有トークン発行 | F09 |
| GET    | `/share/{token}` | 共有ルートデータ取得 | F09 |

---

## 共通レスポンス形式

### 成功

```json
{
  "data": { ... }
}
```

または配列の場合:

```json
{
  "data": [ ... ],
  "total": 42
}
```

### エラー

```json
{
  "error": "エラーメッセージ",
  "code": 404
}
```

---

## エンドポイント詳細

---

### GET /health

サービスの稼働状態を返す。Service Worker（F11 PWA）のオフライン接続性チェックでも使用する。

**レスポンス 200**

```json
{ "status": "ok" }
```

---

### GET /routes

経路一覧を作成日時の降順で返す（詳細・Waypointは含まない）。

> **注意**: `waypoint_count` は一覧取得時は常に `0` を返す（Waypoint テーブルへの追加クエリを避けるため）。
> 正確な Waypoint 数が必要な場合は `GET /routes/{id}` で詳細を取得すること。

**クエリパラメータ**

| パラメータ | 型 | デフォルト | 説明 |
|---|---|---|---|
| `limit` | int | 20 | 取得件数上限（最大100） |
| `offset` | int | 0 | オフセット |

**レスポンス 200**

```json
{
  "data": [
    {
      "id": "route:01HXXXXX",
      "name": "東京〜大阪",
      "description": "テストルート",
      "total_distance_km": 402.3,
      "segment_count": 1,
      "division_km": 10.0,
      "waypoint_count": 0,
      "created_at": "2026-03-22T10:00:00Z"
    }
  ],
  "total": 1
}
```

---

### POST /routes

入力座標から分割点を計算し、RouteとWaypointをDBに保存する。

**リクエストボディ**

```json
{
  "name": "東京〜大阪",
  "description": "テストルート",
  "division_km": 10.0,
  "coordinates": [
    { "latitude": 35.6762, "longitude": 139.6503 },
    { "latitude": 34.6937, "longitude": 135.5023 }
  ]
}
```

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `name` | string | ✓ | 経路名（1〜200文字） |
| `description` | string | - | 説明（任意） |
| `division_km` | float | - | 分割距離km（デフォルト1.0、0.1〜100.0） |
| `coordinates` | array | ✓ | 2点以上の座標リスト |

**レスポンス 201**

```json
{
  "data": {
    "id": "route:01HXXXXX",
    "name": "東京〜大阪",
    "description": "テストルート",
    "total_distance_km": 402.3,
    "segment_count": 1,
    "division_km": 10.0,
    "waypoint_count": 42,
    "created_at": "2026-03-22T10:00:00Z"
  }
}
```

**エラーケース**

| コード | 条件 |
|---|---|
| 400 | coordinates が2点未満 / division_km が範囲外 / name が空 |
| 422 | 座標値が範囲外（lat: -90〜90, lon: -180〜180） |

---

### GET /routes/{id}

経路の詳細情報と全Waypointを返す。

> **注意**: `input_coordinates` は GeoJSON 標準に準拠し `[longitude, latitude]` 順のタプル配列で返す。
> フロントエンド（Leaflet: `[latitude, longitude]`）への変換は `utils/coords.ts` で一元管理する。

**レスポンス 200**

```json
{
  "data": {
    "id": "route:01HXXXXX",
    "name": "東京〜大阪",
    "description": null,
    "total_distance_km": 402.3,
    "division_km": 10.0,
    "segment_count": 1,
    "input_coordinates": [
      [139.6503, 35.6762],
      [135.5023, 34.6937]
    ],
    "path": {
      "type": "LineString",
      "coordinates": [[139.6503, 35.6762], [135.5023, 34.6937]]
    },
    "waypoints": [
      {
        "seq": 0,
        "latitude": 35.6762,
        "longitude": 139.6503,
        "distance_from_prev": 0.0,
        "cumulative_distance": 0.0
      },
      {
        "seq": 1,
        "latitude": 35.5843,
        "longitude": 138.7235,
        "distance_from_prev": 10.0,
        "cumulative_distance": 10.0
      }
    ],
    "created_at": "2026-03-22T10:00:00Z",
    "updated_at": "2026-03-22T10:00:00Z"
  }
}
```

**エラーケース**

| コード | 条件 |
|---|---|
| 404 | 指定IDの経路が存在しない |

---

### PATCH /routes/{id}

名前・説明のみ更新（計算結果は変更しない）。

**リクエストボディ**

```json
{
  "name": "更新後の名前",
  "description": "更新後の説明"
}
```

**レスポンス 200**

```json
{
  "data": {
    "id": "route:01HXXXXX",
    "name": "更新後の名前",
    "description": "更新後の説明",
    "updated_at": "2026-03-22T11:00:00Z"
  }
}
```

---

### DELETE /routes/{id}

経路と紐づくWaypointを全削除。

**レスポンス 204**（ボディなし）

---

### POST /routes/{id}/waypoints

既存ルートのWaypointを新しい `division_km` で再計算・置き換える。

**リクエストボディ**

```json
{
  "division_km": 5.0
}
```

**レスポンス 200**

```json
{
  "data": {
    "waypoint_count": 82,
    "total_distance_km": 402.3,
    "division_km": 5.0
  }
}
```

---

### POST /calculate

DBに保存せず、計算結果のみ返す（プレビュー用）。

**リクエストボディ**（POST /routes と同様だが name 不要）

```json
{
  "division_km": 10.0,
  "coordinates": [
    { "latitude": 35.6762, "longitude": 139.6503 },
    { "latitude": 34.6937, "longitude": 135.5023 }
  ]
}
```

**レスポンス 200**

```json
{
  "data": {
    "total_distance_km": 402.3,
    "segment_count": 1,
    "waypoints": [
      {
        "seq": 0,
        "latitude": 35.6762,
        "longitude": 139.6503,
        "distance_from_prev": 0.0,
        "cumulative_distance": 0.0
      }
    ]
  }
}
```

---

### POST /import/csv

CSVファイルをアップロードし、座標を読み取って経路として保存する。

**リクエスト** (multipart/form-data)

| フィールド | 型 | 必須 | 説明 |
|---|---|---|---|
| `file` | file | ✓ | CSVファイル（.csv） |
| `name` | string | ✓ | 経路名 |
| `description` | string | - | 説明 |
| `division_km` | float | - | 分割距離km（デフォルト1.0） |
| `has_header` | bool | - | ヘッダー行の有無（デフォルトtrue） |

**CSV フォーマット**

```
latitude,longitude[,name]
35.6762,139.6503,東京
34.6937,135.5023,大阪
```

ヘッダーなし（`has_header=false`）の場合:

```
35.6762,139.6503
34.6937,135.5023
```

**レスポンス 201**（POST /routes と同じ形式）

**エラーケース**

| コード | 条件 |
|---|---|
| 400 | CSV形式が不正 / 有効座標が2点未満 |
| 415 | CSVファイル以外 |

---

## エラーレスポンス一覧

```json
// 400 Bad Request
{ "error": "coordinates must contain at least 2 points", "code": 400 }

// 404 Not Found
{ "error": "route not found: route:xxxx", "code": 404 }

// 415 Unsupported Media Type
{ "error": "only CSV files are accepted", "code": 415 }

// 422 Unprocessable Entity
{ "error": "latitude must be between -90 and 90", "code": 422 }

// 500 Internal Server Error
{ "error": "internal server error", "code": 500 }
```

---

## バリデーション仕様

| 項目 | ルール |
|---|---|
| `name` | 1〜200文字、空文字不可 |
| `division_km` | 0.1〜100.0（デフォルト: 1.0） |
| `coordinates` 件数 | 2〜500点 |
| `latitude` | -90.0 〜 90.0（NaN・Infinity 不可） |
| `longitude` | -180.0 〜 180.0（NaN・Infinity 不可） |
| `limit` クエリ | 1〜100（デフォルト: 20） |
| CSVファイルサイズ | 最大 10MB |
