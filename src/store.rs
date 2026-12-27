use std::str::FromStr;
use std::time::Duration;

use chrono::Utc;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{PgPool, Row, SqlitePool};
use thiserror::Error;

use crate::omb::{
    is_valid_raw_x25519_key_b64, OmbIssuerRecord, OmbSightingRow, OmbStats, PublicOmbIssuer,
    ValidatedOmbSighting, OMB_DEFAULT_TTL_HOURS, OMB_ENC_SCHEME, OMB_SANDBOX_ISSUER_ID,
    OMB_SANDBOX_KEY_ID, OMB_SANDBOX_PUBLIC_KEY_B64, OMB_SPEC_VERSION,
};
use crate::oms::{
    rollup_bucket_index, select_rollup_for_zoom, tile_to_bbox,
    ContributorSummary, HubStats, QueryFilters, RawCellRow, SignalCellDelta, OMS_GRID_DEGREES,
    OMS_LICENSE, OMS_SPEC_VERSION, ROLLUP_ZOOMS, SIGNAL_GRID_SCALE,
};

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("configuration error: {0}")]
    Config(String),
}

#[derive(Debug, Clone)]
pub struct SeedConfig {
    pub ibuki_api_key_hash: Option<String>,
    pub ibuki_ltem_api_key_hash: Option<String>,
    pub ibuki_omb_public_key_b64: Option<String>,
    pub ibuki_omb_api_key_hash: Option<String>,
    pub ibuki_omb_key_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SourceAuthRecord {
    pub id: String,
    pub api_key_hash: String,
    pub status: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PartnerApplicationRow {
    pub id: i64,
    pub org_name: String,
    pub kind: String,
    pub contact_email: String,
    pub website_url: Option<String>,
    pub feed_url: Option<String>,
    pub message: Option<String>,
    pub status: String,
    pub created_at: String,
}

#[derive(Clone)]
pub enum Store {
    Postgres(PgPool),
    Sqlite(SqlitePool),
}

impl Store {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Postgres(_) => "postgres",
            Self::Sqlite(_) => "sqlite",
        }
    }

    pub async fn connect_postgres(
        database_url: &str,
        ca_pem: Option<&str>,
    ) -> Result<Self, StoreError> {
        let mut opts = PgConnectOptions::from_str(database_url)
            .map_err(|e| StoreError::Config(format!("invalid DATABASE_URL: {e}")))?;
        if let Some(pem) = ca_pem.map(str::trim).filter(|s| !s.is_empty()) {
            opts = opts
                .ssl_mode(PgSslMode::VerifyCa)
                .ssl_root_cert_from_pem(pem.as_bytes().to_vec());
        }
        let pool = PgPoolOptions::new()
            .max_connections(16)
            .min_connections(1)
            .acquire_timeout(Duration::from_secs(10))
            .connect_with(opts)
            .await?;
        Ok(Self::Postgres(pool))
    }

    pub async fn connect_sqlite(db_path: &str) -> Result<Self, StoreError> {
        if db_path == ":memory:" {
            let opts = SqliteConnectOptions::from_str("sqlite::memory:")?
                .journal_mode(SqliteJournalMode::Memory)
                .busy_timeout(Duration::from_secs(5))
                .foreign_keys(true);
            let pool = SqlitePoolOptions::new()
                .max_connections(1)
                .connect_with(opts)
                .await?;
            return Ok(Self::Sqlite(pool));
        }

        if let Some(parent) = std::path::Path::new(db_path).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let opts = SqliteConnectOptions::new()
            .filename(db_path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(5))
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .min_connections(1)
            .connect_with(opts)
            .await?;
        Ok(Self::Sqlite(pool))
    }

    pub async fn init(&self, seeds: &SeedConfig) -> Result<(), StoreError> {
        match self {
            Self::Postgres(pool) => init_postgres(pool, seeds).await,
            Self::Sqlite(pool) => init_sqlite(pool, seeds).await,
        }
    }

    pub async fn upsert_cell_deltas(
        &self,
        source_id: &str,
        deltas: &[SignalCellDelta],
    ) -> Result<usize, StoreError> {
        if deltas.is_empty() {
            return Ok(0);
        }
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        match self {
            Self::Postgres(pool) => pg_upsert_cell_deltas(pool, source_id, deltas, &now_iso).await,
            Self::Sqlite(pool) => sq_upsert_cell_deltas(pool, source_id, deltas, &now_iso).await,
        }
    }

    pub async fn replace_source_cells(
        &self,
        source_id: &str,
        deltas: &[SignalCellDelta],
    ) -> Result<usize, StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        match self {
            Self::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                sqlx::query("DELETE FROM signal_cells WHERE source_id = $1")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("DELETE FROM signal_tile_rollups WHERE source_id = $1")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                pg_upsert_cell_deltas_tx(&mut tx, source_id, deltas, &now_iso).await?;
                tx.commit().await?;
                Ok(deltas.len())
            }
            Self::Sqlite(pool) => {
                let mut tx = pool.begin().await?;
                sqlx::query("DELETE FROM signal_cells WHERE source_id = ?")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("DELETE FROM signal_tile_rollups WHERE source_id = ?")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                sq_upsert_cell_deltas_tx(&mut tx, source_id, deltas, &now_iso).await?;
                tx.commit().await?;
                Ok(deltas.len())
            }
        }
    }

    pub async fn query_signal_cells(
        &self,
        filters: &QueryFilters,
    ) -> Result<Vec<RawCellRow>, StoreError> {
        match self {
            Self::Postgres(pool) => pg_query_signal_cells(pool, filters, None, true).await,
            Self::Sqlite(pool) => sq_query_signal_cells(pool, filters, None, true).await,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn query_tile_cells(
        &self,
        z: u8,
        x: u32,
        y: u32,
        carrier: &str,
        network: &str,
        radio: &str,
        limit: i64,
        margin_deg: f64,
    ) -> Result<Option<(f64, Vec<RawCellRow>)>, StoreError> {
        let Some(raw_bbox) = tile_to_bbox(z, x, y) else {
            return Ok(None);
        };
        let bbox = if margin_deg > 0.0 {
            (
                (raw_bbox.0 - margin_deg).max(-180.0),
                (raw_bbox.1 - margin_deg).max(-85.051_128_78),
                (raw_bbox.2 + margin_deg).min(180.0),
                (raw_bbox.3 + margin_deg).min(85.051_128_78),
            )
        } else {
            raw_bbox
        };
        let filters = QueryFilters {
            carrier: carrier.to_string(),
            network: network.to_string(),
            radio: radio.to_string(),
            bbox: Some(bbox),
            min_samples: 1,
            source: None,
            limit: limit.clamp(1, 50_000),
        };
        let (rollup, grid_degrees) = match select_rollup_for_zoom(z) {
            Some((rz, deg)) => (Some(rz), deg),
            None => (None, OMS_GRID_DEGREES),
        };
        let rows = match self {
            Self::Postgres(pool) => pg_query_signal_cells(pool, &filters, rollup, false).await?,
            Self::Sqlite(pool) => sq_query_signal_cells(pool, &filters, rollup, false).await?,
        };
        Ok(Some((grid_degrees, rows)))
    }

    pub async fn list_contributors(&self) -> Result<Vec<ContributorSummary>, StoreError> {
        match self {
            Self::Postgres(pool) => {
                let rows = sqlx::query(
                    r#"
                    SELECT
                      s.id,
                      s.name,
                      s.kind,
                      s.website_url,
                      COALESCE(agg.cell_count, 0)::BIGINT AS cell_count,
                      COALESCE(agg.sample_count, 0)::BIGINT AS sample_count,
                      agg.last_observed_date
                    FROM sources s
                    LEFT JOIN (
                      SELECT
                        source_id,
                        COUNT(DISTINCT ((lat_idx::bigint << 32) | (lon_idx::bigint & 4294967295))) AS cell_count,
                        COALESCE(SUM(sample_count), 0)::BIGINT AS sample_count,
                        MAX(last_observed_date) AS last_observed_date
                      FROM signal_cells
                      GROUP BY source_id
                    ) agg ON agg.source_id = s.id
                    WHERE s.status = 'active'
                    ORDER BY sample_count DESC, s.created_at ASC
                    "#,
                )
                .fetch_all(pool)
                .await?;
                Ok(rows
                    .into_iter()
                    .map(|r| ContributorSummary {
                        id: r.get("id"),
                        name: r.get("name"),
                        kind: r.get("kind"),
                        website_url: r.get("website_url"),
                        cell_count: r.get::<i64, _>("cell_count"),
                        sample_count: r.get::<i64, _>("sample_count"),
                        last_observed_date: r.get("last_observed_date"),
                    })
                    .collect())
            }
            Self::Sqlite(pool) => {
                let rows = sqlx::query(
                    r#"
                    SELECT
                      s.id,
                      s.name,
                      s.kind,
                      s.website_url,
                      COALESCE(agg.cell_count, 0) AS cell_count,
                      COALESCE(agg.sample_count, 0) AS sample_count,
                      agg.last_observed_date
                    FROM sources s
                    LEFT JOIN (
                      SELECT
                        source_id,
                        COUNT(DISTINCT (lat_idx || ':' || lon_idx)) AS cell_count,
                        COALESCE(SUM(sample_count), 0) AS sample_count,
                        MAX(last_observed_date) AS last_observed_date
                      FROM signal_cells
                      GROUP BY source_id
                    ) agg ON agg.source_id = s.id
                    WHERE s.status = 'active'
                    ORDER BY sample_count DESC, s.created_at ASC
                    "#,
                )
                .fetch_all(pool)
                .await?;
                Ok(rows
                    .into_iter()
                    .map(|r| ContributorSummary {
                        id: r.get("id"),
                        name: r.get("name"),
                        kind: r.get("kind"),
                        website_url: r.get("website_url"),
                        cell_count: r.get::<i64, _>("cell_count"),
                        sample_count: r.get::<i64, _>("sample_count"),
                        last_observed_date: r.get("last_observed_date"),
                    })
                    .collect())
            }
        }
    }

    pub async fn get_hub_stats(&self) -> Result<HubStats, StoreError> {
        let (
            total_cells,
            total_samples,
            smartphone_cells,
            smartphone_samples,
            ltem_cells,
            ltem_samples,
            last_observed_date,
            by_carrier_rows,
            registered_sources,
            active_sources,
        ) = match self {
            Self::Postgres(pool) => {
                let agg = sqlx::query(
                    r#"
                    SELECT
                      COUNT(DISTINCT ((c.lat_idx::bigint << 32) | (c.lon_idx::bigint & 4294967295))) AS total_cells,
                      COALESCE(SUM(c.sample_count), 0)::BIGINT AS total_samples,
                      COUNT(DISTINCT CASE WHEN c.radio_ltem_count < c.sample_count THEN ((c.lat_idx::bigint << 32) | (c.lon_idx::bigint & 4294967295)) END) AS smartphone_cells,
                      COALESCE(SUM(GREATEST(c.sample_count - c.radio_ltem_count, 0)), 0)::BIGINT AS smartphone_samples,
                      COUNT(DISTINCT CASE WHEN c.radio_ltem_count > 0 THEN ((c.lat_idx::bigint << 32) | (c.lon_idx::bigint & 4294967295)) END) AS ltem_cells,
                      COALESCE(SUM(c.radio_ltem_count), 0)::BIGINT AS ltem_samples,
                      MAX(c.last_observed_date) AS last_observed_date,
                      COUNT(DISTINCT c.source_id) AS active_sources
                    FROM signal_cells c
                    JOIN sources s ON s.id = c.source_id
                    WHERE s.status = 'active'
                    "#,
                )
                .fetch_one(pool)
                .await?;
                let reg: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sources WHERE status = 'active'")
                    .fetch_one(pool)
                    .await?;
                let carrier_rows = sqlx::query(
                    r#"
                    SELECT c.carrier, COALESCE(SUM(c.sample_count), 0)::BIGINT AS cnt
                    FROM signal_cells c
                    JOIN sources s ON s.id = c.source_id
                    WHERE s.status = 'active'
                    GROUP BY c.carrier
                    ORDER BY cnt DESC, c.carrier ASC
                    "#,
                )
                .fetch_all(pool)
                .await?;
                let mut list = Vec::with_capacity(carrier_rows.len());
                for r in carrier_rows {
                    list.push((r.get::<String, _>("carrier"), r.get::<i64, _>("cnt")));
                }
                (
                    agg.get::<i64, _>("total_cells"),
                    agg.get::<i64, _>("total_samples"),
                    agg.get::<i64, _>("smartphone_cells"),
                    agg.get::<i64, _>("smartphone_samples"),
                    agg.get::<i64, _>("ltem_cells"),
                    agg.get::<i64, _>("ltem_samples"),
                    agg.get::<Option<String>, _>("last_observed_date"),
                    list,
                    reg,
                    agg.get::<i64, _>("active_sources"),
                )
            }
            Self::Sqlite(pool) => {
                let agg = sqlx::query(
                    r#"
                    SELECT
                      COUNT(DISTINCT (c.lat_idx || ':' || c.lon_idx)) AS total_cells,
                      COALESCE(SUM(c.sample_count), 0) AS total_samples,
                      COUNT(DISTINCT CASE WHEN c.radio_ltem_count < c.sample_count THEN (c.lat_idx || ':' || c.lon_idx) END) AS smartphone_cells,
                      COALESCE(SUM(CASE WHEN c.sample_count > c.radio_ltem_count THEN c.sample_count - c.radio_ltem_count ELSE 0 END), 0) AS smartphone_samples,
                      COUNT(DISTINCT CASE WHEN c.radio_ltem_count > 0 THEN (c.lat_idx || ':' || c.lon_idx) END) AS ltem_cells,
                      COALESCE(SUM(c.radio_ltem_count), 0) AS ltem_samples,
                      MAX(c.last_observed_date) AS last_observed_date,
                      COUNT(DISTINCT c.source_id) AS active_sources
                    FROM signal_cells c
                    JOIN sources s ON s.id = c.source_id
                    WHERE s.status = 'active'
                    "#,
                )
                .fetch_one(pool)
                .await?;
                let reg: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sources WHERE status = 'active'")
                    .fetch_one(pool)
                    .await?;
                let carrier_rows = sqlx::query(
                    r#"
                    SELECT c.carrier, COALESCE(SUM(c.sample_count), 0) AS cnt
                    FROM signal_cells c
                    JOIN sources s ON s.id = c.source_id
                    WHERE s.status = 'active'
                    GROUP BY c.carrier
                    ORDER BY cnt DESC, c.carrier ASC
                    "#,
                )
                .fetch_all(pool)
                .await?;
                let mut list = Vec::with_capacity(carrier_rows.len());
                for r in carrier_rows {
                    list.push((r.get::<String, _>("carrier"), r.get::<i64, _>("cnt")));
                }
                (
                    agg.get::<i64, _>("total_cells"),
                    agg.get::<i64, _>("total_samples"),
                    agg.get::<i64, _>("smartphone_cells"),
                    agg.get::<i64, _>("smartphone_samples"),
                    agg.get::<i64, _>("ltem_cells"),
                    agg.get::<i64, _>("ltem_samples"),
                    agg.get::<Option<String>, _>("last_observed_date"),
                    list,
                    reg,
                    agg.get::<i64, _>("active_sources"),
                )
            }
        };

        let mut by_carrier = serde_json::Map::new();
        for (k, v) in by_carrier_rows {
            by_carrier.insert(k, serde_json::Value::from(v));
        }

        Ok(HubStats {
            spec_version: OMS_SPEC_VERSION,
            license: OMS_LICENSE,
            grid_degrees: OMS_GRID_DEGREES,
            total_cells,
            total_samples,
            smartphone_cells,
            smartphone_samples,
            ltem_cells,
            ltem_samples,
            by_carrier,
            active_sources,
            registered_sources,
            last_observed_date,
        })
    }

    pub async fn list_auth_sources(&self) -> Result<Vec<SourceAuthRecord>, StoreError> {
        let sql = "SELECT id, api_key_hash, status FROM sources WHERE api_key_hash IS NOT NULL";
        let rows = match self {
            Self::Postgres(pool) => {
                let r = sqlx::query(sql).fetch_all(pool).await?;
                r.into_iter()
                    .map(|row| SourceAuthRecord {
                        id: row.get("id"),
                        api_key_hash: row.get("api_key_hash"),
                        status: row.get("status"),
                    })
                    .collect()
            }
            Self::Sqlite(pool) => {
                let r = sqlx::query(sql).fetch_all(pool).await?;
                r.into_iter()
                    .map(|row| SourceAuthRecord {
                        id: row.get("id"),
                        api_key_hash: row.get("api_key_hash"),
                        status: row.get("status"),
                    })
                    .collect()
            }
        };
        Ok(rows)
    }

    pub async fn source_exists(&self, id: &str) -> Result<bool, StoreError> {
        let cnt: i64 = match self {
            Self::Postgres(pool) => {
                sqlx::query_scalar("SELECT COUNT(*) FROM sources WHERE id = $1")
                    .bind(id)
                    .fetch_one(pool)
                    .await?
            }
            Self::Sqlite(pool) => {
                sqlx::query_scalar("SELECT COUNT(*) FROM sources WHERE id = ?")
                    .bind(id)
                    .fetch_one(pool)
                    .await?
            }
        };
        Ok(cnt > 0)
    }

    pub async fn upsert_source(
        &self,
        id: &str,
        name: &str,
        kind: &str,
        website_url: Option<&str>,
        api_key_hash: Option<&str>,
    ) -> Result<(), StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let exists = self.source_exists(id).await?;
        match self {
            Self::Postgres(pool) => {
                if exists {
                    if let Some(hash) = api_key_hash {
                        sqlx::query("UPDATE sources SET name = $1, kind = $2, website_url = $3, api_key_hash = $4 WHERE id = $5")
                            .bind(name).bind(kind).bind(website_url).bind(hash).bind(id)
                            .execute(pool).await?;
                    } else {
                        sqlx::query("UPDATE sources SET name = $1, kind = $2, website_url = $3 WHERE id = $4")
                            .bind(name).bind(kind).bind(website_url).bind(id)
                            .execute(pool).await?;
                    }
                } else {
                    sqlx::query("INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) VALUES ($1, $2, $3, $4, $5, 'active', $6)")
                        .bind(id).bind(name).bind(kind).bind(website_url).bind(api_key_hash).bind(&now_iso)
                        .execute(pool).await?;
                }
            }
            Self::Sqlite(pool) => {
                if exists {
                    if let Some(hash) = api_key_hash {
                        sqlx::query("UPDATE sources SET name = ?, kind = ?, website_url = ?, api_key_hash = ? WHERE id = ?")
                            .bind(name).bind(kind).bind(website_url).bind(hash).bind(id)
                            .execute(pool).await?;
                    } else {
                        sqlx::query("UPDATE sources SET name = ?, kind = ?, website_url = ? WHERE id = ?")
                            .bind(name).bind(kind).bind(website_url).bind(id)
                            .execute(pool).await?;
                    }
                } else {
                    sqlx::query("INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) VALUES (?, ?, ?, ?, ?, 'active', ?)")
                        .bind(id).bind(name).bind(kind).bind(website_url).bind(api_key_hash).bind(&now_iso)
                        .execute(pool).await?;
                }
            }
        }
        Ok(())
    }

    pub async fn set_source_status(&self, id: &str, status: &str) -> Result<bool, StoreError> {
        let affected = match self {
            Self::Postgres(pool) => {
                sqlx::query("UPDATE sources SET status = $1 WHERE id = $2")
                    .bind(status)
                    .bind(id)
                    .execute(pool)
                    .await?
                    .rows_affected()
            }
            Self::Sqlite(pool) => {
                sqlx::query("UPDATE sources SET status = ? WHERE id = ?")
                    .bind(status)
                    .bind(id)
                    .execute(pool)
                    .await?
                    .rows_affected()
            }
        };
        Ok(affected > 0)
    }

    pub async fn record_federation_sync(
        &self,
        source_id: &str,
        feed_url: &str,
        synced_cells: i64,
    ) -> Result<(), StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        match self {
            Self::Postgres(pool) => {
                sqlx::query(
                    r#"
                    INSERT INTO federation_feeds (source_id, feed_url, last_synced_at, last_status, last_cell_count)
                    VALUES ($1, $2, $3, 'ok', $4)
                    ON CONFLICT(source_id) DO UPDATE SET
                      feed_url = EXCLUDED.feed_url,
                      last_synced_at = EXCLUDED.last_synced_at,
                      last_status = 'ok',
                      last_cell_count = EXCLUDED.last_cell_count
                    "#,
                )
                .bind(source_id)
                .bind(feed_url)
                .bind(&now_iso)
                .bind(synced_cells)
                .execute(pool)
                .await?;
            }
            Self::Sqlite(pool) => {
                sqlx::query(
                    r#"
                    INSERT INTO federation_feeds (source_id, feed_url, last_synced_at, last_status, last_cell_count)
                    VALUES (?, ?, ?, 'ok', ?)
                    ON CONFLICT(source_id) DO UPDATE SET
                      feed_url = excluded.feed_url,
                      last_synced_at = excluded.last_synced_at,
                      last_status = 'ok',
                      last_cell_count = excluded.last_cell_count
                    "#,
                )
                .bind(source_id)
                .bind(feed_url)
                .bind(&now_iso)
                .bind(synced_cells)
                .execute(pool)
                .await?;
            }
        }
        Ok(())
    }

    pub async fn insert_partner_application(
        &self,
        org_name: &str,
        kind: &str,
        contact_email: &str,
        website_url: Option<&str>,
        feed_url: Option<&str>,
        message: Option<&str>,
    ) -> Result<i64, StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let id = match self {
            Self::Postgres(pool) => {
                sqlx::query_scalar::<_, i64>(
                    r#"
                    INSERT INTO partner_applications (org_name, kind, contact_email, website_url, feed_url, message, status, created_at)
                    VALUES ($1, $2, $3, $4, $5, $6, 'pending', $7)
                    RETURNING id
                    "#,
                )
                .bind(org_name)
                .bind(kind)
                .bind(contact_email)
                .bind(website_url)
                .bind(feed_url)
                .bind(message)
                .bind(&now_iso)
                .fetch_one(pool)
                .await?
            }
            Self::Sqlite(pool) => {
                sqlx::query(
                    r#"
                    INSERT INTO partner_applications (org_name, kind, contact_email, website_url, feed_url, message, status, created_at)
                    VALUES (?, ?, ?, ?, ?, ?, 'pending', ?)
                    "#,
                )
                .bind(org_name)
                .bind(kind)
                .bind(contact_email)
                .bind(website_url)
                .bind(feed_url)
                .bind(message)
                .bind(&now_iso)
                .execute(pool)
                .await?
                .last_insert_rowid()
            }
        };
        Ok(id)
    }

    pub async fn list_partner_applications(&self) -> Result<Vec<PartnerApplicationRow>, StoreError> {
        let sql = "SELECT id, org_name, kind, contact_email, website_url, feed_url, message, status, created_at FROM partner_applications ORDER BY id DESC LIMIT 200";
        match self {
            Self::Postgres(pool) => {
                let rows = sqlx::query(sql).fetch_all(pool).await?;
                Ok(rows
                    .into_iter()
                    .map(|r| PartnerApplicationRow {
                        id: r.get("id"),
                        org_name: r.get("org_name"),
                        kind: r.get("kind"),
                        contact_email: r.get("contact_email"),
                        website_url: r.get("website_url"),
                        feed_url: r.get("feed_url"),
                        message: r.get("message"),
                        status: r.get("status"),
                        created_at: r.get("created_at"),
                    })
                    .collect())
            }
            Self::Sqlite(pool) => {
                let rows = sqlx::query(sql).fetch_all(pool).await?;
                Ok(rows
                    .into_iter()
                    .map(|r| PartnerApplicationRow {
                        id: r.get("id"),
                        org_name: r.get("org_name"),
                        kind: r.get("kind"),
                        contact_email: r.get("contact_email"),
                        website_url: r.get("website_url"),
                        feed_url: r.get("feed_url"),
                        message: r.get("message"),
                        status: r.get("status"),
                        created_at: r.get("created_at"),
                    })
                    .collect())
            }
        }
    }

    // --- OMB ---

    pub async fn list_public_omb_issuers(&self) -> Result<Vec<PublicOmbIssuer>, StoreError> {
        let sql = "SELECT issuer_id, name, website_url, key_id, public_key_b64, enc_scheme, is_sandbox, status, updated_at FROM omb_issuers WHERE status = 'active' ORDER BY issuer_id ASC";
        match self {
            Self::Postgres(pool) => {
                let rows = sqlx::query(sql).fetch_all(pool).await?;
                Ok(rows
                    .into_iter()
                    .map(|r| PublicOmbIssuer {
                        issuer_id: r.get("issuer_id"),
                        name: r.get("name"),
                        website_url: r.get("website_url"),
                        key_id: r.get("key_id"),
                        public_key_b64: r.get("public_key_b64"),
                        enc_scheme: r.get("enc_scheme"),
                        is_sandbox: r.get::<i32, _>("is_sandbox") == 1,
                        status: r.get("status"),
                        updated_at: r.get("updated_at"),
                    })
                    .collect())
            }
            Self::Sqlite(pool) => {
                let rows = sqlx::query(sql).fetch_all(pool).await?;
                Ok(rows
                    .into_iter()
                    .map(|r| PublicOmbIssuer {
                        issuer_id: r.get("issuer_id"),
                        name: r.get("name"),
                        website_url: r.get("website_url"),
                        key_id: r.get("key_id"),
                        public_key_b64: r.get("public_key_b64"),
                        enc_scheme: r.get("enc_scheme"),
                        is_sandbox: r.get::<i64, _>("is_sandbox") == 1,
                        status: r.get("status"),
                        updated_at: r.get("updated_at"),
                    })
                    .collect())
            }
        }
    }

    pub async fn get_omb_issuer(
        &self,
        issuer_id: &str,
    ) -> Result<Option<OmbIssuerRecord>, StoreError> {
        match self {
            Self::Postgres(pool) => {
                let row = sqlx::query(
                    "SELECT issuer_id, name, key_id, public_key_b64, enc_scheme, api_key_hash, is_sandbox, status FROM omb_issuers WHERE issuer_id = $1",
                )
                .bind(issuer_id)
                .fetch_optional(pool)
                .await?;
                Ok(row.map(|r| OmbIssuerRecord {
                    issuer_id: r.get("issuer_id"),
                    name: r.get("name"),
                    key_id: r.get("key_id"),
                    public_key_b64: r.get("public_key_b64"),
                    enc_scheme: r.get("enc_scheme"),
                    api_key_hash: r.get("api_key_hash"),
                    is_sandbox: r.get::<i32, _>("is_sandbox") == 1,
                    status: r.get("status"),
                }))
            }
            Self::Sqlite(pool) => {
                let row = sqlx::query(
                    "SELECT issuer_id, name, key_id, public_key_b64, enc_scheme, api_key_hash, is_sandbox, status FROM omb_issuers WHERE issuer_id = ?",
                )
                .bind(issuer_id)
                .fetch_optional(pool)
                .await?;
                Ok(row.map(|r| OmbIssuerRecord {
                    issuer_id: r.get("issuer_id"),
                    name: r.get("name"),
                    key_id: r.get("key_id"),
                    public_key_b64: r.get("public_key_b64"),
                    enc_scheme: r.get("enc_scheme"),
                    api_key_hash: r.get("api_key_hash"),
                    is_sandbox: r.get::<i64, _>("is_sandbox") == 1,
                    status: r.get("status"),
                }))
            }
        }
    }

    pub async fn find_active_omb_issuer_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<String>, StoreError> {
        let res = match self {
            Self::Postgres(pool) => {
                sqlx::query_scalar::<_, String>(
                    "SELECT issuer_id FROM omb_issuers WHERE api_key_hash = $1 AND status = 'active'",
                )
                .bind(token_hash)
                .fetch_optional(pool)
                .await?
            }
            Self::Sqlite(pool) => {
                sqlx::query_scalar::<_, String>(
                    "SELECT issuer_id FROM omb_issuers WHERE api_key_hash = ? AND status = 'active'",
                )
                .bind(token_hash)
                .fetch_optional(pool)
                .await?
            }
        };
        Ok(res)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn register_omb_issuer(
        &self,
        issuer_id: &str,
        name: &str,
        website_url: Option<&str>,
        key_id: &str,
        public_key_b64: &str,
        enc_scheme: &str,
        api_key_hash: Option<&str>,
        is_sandbox: bool,
        status: &str,
    ) -> Result<PublicOmbIssuer, StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let sb_int: i32 = if is_sandbox { 1 } else { 0 };
        match self {
            Self::Postgres(pool) => {
                sqlx::query(
                    r#"
                    INSERT INTO omb_issuers (
                      issuer_id, name, website_url, key_id, public_key_b64, enc_scheme,
                      api_key_hash, is_sandbox, status, created_at, updated_at
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                    ON CONFLICT(issuer_id) DO UPDATE SET
                      name = EXCLUDED.name,
                      website_url = EXCLUDED.website_url,
                      key_id = EXCLUDED.key_id,
                      public_key_b64 = EXCLUDED.public_key_b64,
                      enc_scheme = EXCLUDED.enc_scheme,
                      api_key_hash = COALESCE(EXCLUDED.api_key_hash, omb_issuers.api_key_hash),
                      is_sandbox = EXCLUDED.is_sandbox,
                      status = EXCLUDED.status,
                      updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(issuer_id)
                .bind(name)
                .bind(website_url)
                .bind(key_id)
                .bind(public_key_b64)
                .bind(enc_scheme)
                .bind(api_key_hash)
                .bind(sb_int)
                .bind(status)
                .bind(&now_iso)
                .bind(&now_iso)
                .execute(pool)
                .await?;
            }
            Self::Sqlite(pool) => {
                sqlx::query(
                    r#"
                    INSERT INTO omb_issuers (
                      issuer_id, name, website_url, key_id, public_key_b64, enc_scheme,
                      api_key_hash, is_sandbox, status, created_at, updated_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    ON CONFLICT(issuer_id) DO UPDATE SET
                      name = excluded.name,
                      website_url = excluded.website_url,
                      key_id = excluded.key_id,
                      public_key_b64 = excluded.public_key_b64,
                      enc_scheme = excluded.enc_scheme,
                      api_key_hash = COALESCE(excluded.api_key_hash, omb_issuers.api_key_hash),
                      is_sandbox = excluded.is_sandbox,
                      status = excluded.status,
                      updated_at = excluded.updated_at
                    "#,
                )
                .bind(issuer_id)
                .bind(name)
                .bind(website_url)
                .bind(key_id)
                .bind(public_key_b64)
                .bind(enc_scheme)
                .bind(api_key_hash)
                .bind(sb_int as i64)
                .bind(status)
                .bind(&now_iso)
                .bind(&now_iso)
                .execute(pool)
                .await?;
            }
        }
        Ok(PublicOmbIssuer {
            issuer_id: issuer_id.to_string(),
            name: name.to_string(),
            website_url: website_url.map(|s| s.to_string()),
            key_id: key_id.to_string(),
            public_key_b64: public_key_b64.to_string(),
            enc_scheme: enc_scheme.to_string(),
            is_sandbox,
            status: status.to_string(),
            updated_at: now_iso,
        })
    }

    pub async fn insert_omb_sightings_batch(
        &self,
        items: &[ValidatedOmbSighting],
    ) -> Result<Vec<bool>, StoreError> {
        let mut results = Vec::with_capacity(items.len());
        if items.is_empty() {
            return Ok(results);
        }
        match self {
            Self::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                for item in items {
                    let res = sqlx::query(
                        r#"
                        INSERT INTO omb_sightings (
                          issuer_id, eid_hex, reporter_source_id, enc_scheme, key_id, sealed_b64,
                          observed_bucket, dedupe_hash, received_at, expires_at
                        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                        ON CONFLICT(dedupe_hash) DO NOTHING
                        "#,
                    )
                    .bind(&item.issuer_id)
                    .bind(&item.eid_hex)
                    .bind(&item.reporter_source_id)
                    .bind(&item.enc_scheme)
                    .bind(&item.key_id)
                    .bind(&item.sealed_b64)
                    .bind(&item.observed_bucket)
                    .bind(&item.dedupe_hash)
                    .bind(&item.received_at)
                    .bind(&item.expires_at)
                    .execute(&mut *tx)
                    .await?;
                    results.push(res.rows_affected() > 0);
                }
                tx.commit().await?;
            }
            Self::Sqlite(pool) => {
                let mut tx = pool.begin().await?;
                for item in items {
                    let res = sqlx::query(
                        r#"
                        INSERT OR IGNORE INTO omb_sightings (
                          issuer_id, eid_hex, reporter_source_id, enc_scheme, key_id, sealed_b64,
                          observed_bucket, dedupe_hash, received_at, expires_at
                        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                        "#,
                    )
                    .bind(&item.issuer_id)
                    .bind(&item.eid_hex)
                    .bind(&item.reporter_source_id)
                    .bind(&item.enc_scheme)
                    .bind(&item.key_id)
                    .bind(&item.sealed_b64)
                    .bind(&item.observed_bucket)
                    .bind(&item.dedupe_hash)
                    .bind(&item.received_at)
                    .bind(&item.expires_at)
                    .execute(&mut *tx)
                    .await?;
                    results.push(res.rows_affected() > 0);
                }
                tx.commit().await?;
            }
        }
        Ok(results)
    }

    pub async fn prune_expired_omb_sightings(&self) -> Result<u64, StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let deleted = match self {
            Self::Postgres(pool) => {
                sqlx::query("DELETE FROM omb_sightings WHERE expires_at <= $1")
                    .bind(&now_iso)
                    .execute(pool)
                    .await?
                    .rows_affected()
            }
            Self::Sqlite(pool) => {
                sqlx::query("DELETE FROM omb_sightings WHERE expires_at <= ?")
                    .bind(&now_iso)
                    .execute(pool)
                    .await?
                    .rows_affected()
            }
        };
        Ok(deleted)
    }

    pub async fn pull_omb_sightings(
        &self,
        issuer_id: &str,
        after_seq: i64,
        limit: i64,
    ) -> Result<(Vec<OmbSightingRow>, i64), StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let safe_after = after_seq.max(0);
        let safe_limit = limit.clamp(1, 500);
        let sightings: Vec<OmbSightingRow> = match self {
            Self::Postgres(pool) => {
                let rows = sqlx::query(
                    r#"
                    SELECT seq, issuer_id, eid_hex, reporter_source_id, enc_scheme, key_id,
                           sealed_b64, observed_bucket, received_at, expires_at
                    FROM omb_sightings
                    WHERE issuer_id = $1 AND seq > $2 AND expires_at > $3
                    ORDER BY seq ASC
                    LIMIT $4
                    "#,
                )
                .bind(issuer_id)
                .bind(safe_after)
                .bind(&now_iso)
                .bind(safe_limit)
                .fetch_all(pool)
                .await?;
                rows.into_iter()
                    .map(|r| OmbSightingRow {
                        seq: r.get("seq"),
                        issuer_id: r.get("issuer_id"),
                        eid_hex: r.get("eid_hex"),
                        reporter_source_id: r.get("reporter_source_id"),
                        enc_scheme: r.get("enc_scheme"),
                        key_id: r.get("key_id"),
                        sealed_b64: r.get("sealed_b64"),
                        observed_bucket: r.get("observed_bucket"),
                        received_at: r.get("received_at"),
                        expires_at: r.get("expires_at"),
                    })
                    .collect()
            }
            Self::Sqlite(pool) => {
                let rows = sqlx::query(
                    r#"
                    SELECT seq, issuer_id, eid_hex, reporter_source_id, enc_scheme, key_id,
                           sealed_b64, observed_bucket, received_at, expires_at
                    FROM omb_sightings
                    WHERE issuer_id = ? AND seq > ? AND expires_at > ?
                    ORDER BY seq ASC
                    LIMIT ?
                    "#,
                )
                .bind(issuer_id)
                .bind(safe_after)
                .bind(&now_iso)
                .bind(safe_limit)
                .fetch_all(pool)
                .await?;
                rows.into_iter()
                    .map(|r| OmbSightingRow {
                        seq: r.get("seq"),
                        issuer_id: r.get("issuer_id"),
                        eid_hex: r.get("eid_hex"),
                        reporter_source_id: r.get("reporter_source_id"),
                        enc_scheme: r.get("enc_scheme"),
                        key_id: r.get("key_id"),
                        sealed_b64: r.get("sealed_b64"),
                        observed_bucket: r.get("observed_bucket"),
                        received_at: r.get("received_at"),
                        expires_at: r.get("expires_at"),
                    })
                    .collect()
            }
        };
        let next_cursor = sightings.last().map(|s| s.seq).unwrap_or(safe_after);
        Ok((sightings, next_cursor))
    }

    pub async fn get_omb_stats(&self) -> Result<OmbStats, StoreError> {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let (active_issuers, sandbox_cnt, queued_sightings, last_received_at) = match self {
            Self::Postgres(pool) => {
                let a: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM omb_issuers WHERE status = 'active'")
                    .fetch_one(pool)
                    .await?;
                let sb: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM omb_issuers WHERE issuer_id = $1 AND status = 'active'")
                    .bind(OMB_SANDBOX_ISSUER_ID)
                    .fetch_one(pool)
                    .await?;
                let row = sqlx::query("SELECT COUNT(*) AS cnt, MAX(received_at) AS last_at FROM omb_sightings WHERE expires_at > $1")
                    .bind(&now_iso)
                    .fetch_one(pool)
                    .await?;
                (
                    a,
                    sb,
                    row.get::<i64, _>("cnt"),
                    row.get::<Option<String>, _>("last_at"),
                )
            }
            Self::Sqlite(pool) => {
                let a: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM omb_issuers WHERE status = 'active'")
                    .fetch_one(pool)
                    .await?;
                let sb: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM omb_issuers WHERE issuer_id = ? AND status = 'active'")
                    .bind(OMB_SANDBOX_ISSUER_ID)
                    .fetch_one(pool)
                    .await?;
                let row = sqlx::query("SELECT COUNT(*) AS cnt, MAX(received_at) AS last_at FROM omb_sightings WHERE expires_at > ?")
                    .bind(&now_iso)
                    .fetch_one(pool)
                    .await?;
                (
                    a,
                    sb,
                    row.get::<i64, _>("cnt"),
                    row.get::<Option<String>, _>("last_at"),
                )
            }
        };
        Ok(OmbStats {
            spec_version: OMB_SPEC_VERSION,
            enc_scheme: OMB_ENC_SCHEME,
            ttl_hours: OMB_DEFAULT_TTL_HOURS,
            active_issuers,
            sandbox_enabled: sandbox_cnt > 0,
            queued_sightings,
            last_received_at,
        })
    }
}

async fn init_postgres(pool: &PgPool, seeds: &SeedConfig) -> Result<(), StoreError> {
    let stmts = [
        r#"CREATE TABLE IF NOT EXISTS sources (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            website_url TEXT,
            api_key_hash TEXT,
            status TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS signal_cells (
            source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
            lat_idx INTEGER NOT NULL,
            lon_idx INTEGER NOT NULL,
            carrier TEXT NOT NULL,
            sample_count BIGINT NOT NULL DEFAULT 0,
            reachable_count BIGINT NOT NULL DEFAULT 0,
            offline_count BIGINT NOT NULL DEFAULT 0,
            level_sum BIGINT NOT NULL DEFAULT 0,
            level_count BIGINT NOT NULL DEFAULT 0,
            dbm_sum BIGINT NOT NULL DEFAULT 0,
            dbm_count BIGINT NOT NULL DEFAULT 0,
            rtt_ms_sum BIGINT NOT NULL DEFAULT 0,
            rtt_count BIGINT NOT NULL DEFAULT 0,
            radio_5g_count BIGINT NOT NULL DEFAULT 0,
            radio_lte_count BIGINT NOT NULL DEFAULT 0,
            radio_ltem_count BIGINT NOT NULL DEFAULT 0,
            radio_3g_count BIGINT NOT NULL DEFAULT 0,
            last_observed_date TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (source_id, lat_idx, lon_idx, carrier)
        )"#,
        "CREATE INDEX IF NOT EXISTS signal_cells_grid_idx ON signal_cells (lat_idx, lon_idx)",
        "CREATE INDEX IF NOT EXISTS signal_cells_carrier_idx ON signal_cells (carrier, sample_count)",
        "CREATE INDEX IF NOT EXISTS signal_cells_source_idx ON signal_cells (source_id)",
        r#"CREATE TABLE IF NOT EXISTS signal_tile_rollups (
            zoom INTEGER NOT NULL,
            source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
            lat_idx INTEGER NOT NULL,
            lon_idx INTEGER NOT NULL,
            carrier TEXT NOT NULL,
            sample_count BIGINT NOT NULL DEFAULT 0,
            reachable_count BIGINT NOT NULL DEFAULT 0,
            offline_count BIGINT NOT NULL DEFAULT 0,
            level_sum BIGINT NOT NULL DEFAULT 0,
            level_count BIGINT NOT NULL DEFAULT 0,
            dbm_sum BIGINT NOT NULL DEFAULT 0,
            dbm_count BIGINT NOT NULL DEFAULT 0,
            rtt_ms_sum BIGINT NOT NULL DEFAULT 0,
            rtt_count BIGINT NOT NULL DEFAULT 0,
            radio_5g_count BIGINT NOT NULL DEFAULT 0,
            radio_lte_count BIGINT NOT NULL DEFAULT 0,
            radio_ltem_count BIGINT NOT NULL DEFAULT 0,
            radio_3g_count BIGINT NOT NULL DEFAULT 0,
            last_observed_date TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (zoom, source_id, lat_idx, lon_idx, carrier)
        )"#,
        "CREATE INDEX IF NOT EXISTS signal_tile_rollups_grid_idx ON signal_tile_rollups (zoom, lat_idx, lon_idx)",
        "CREATE INDEX IF NOT EXISTS signal_tile_rollups_source_idx ON signal_tile_rollups (source_id)",
        r#"CREATE TABLE IF NOT EXISTS partner_applications (
            id BIGSERIAL PRIMARY KEY,
            org_name TEXT NOT NULL,
            kind TEXT NOT NULL,
            contact_email TEXT NOT NULL,
            website_url TEXT,
            feed_url TEXT,
            message TEXT,
            status TEXT NOT NULL DEFAULT 'pending',
            created_at TEXT NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS federation_feeds (
            source_id TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
            feed_url TEXT NOT NULL,
            last_synced_at TEXT,
            last_status TEXT,
            last_cell_count BIGINT NOT NULL DEFAULT 0
        )"#,
        r#"CREATE TABLE IF NOT EXISTS omb_issuers (
            issuer_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            website_url TEXT,
            key_id TEXT NOT NULL,
            public_key_b64 TEXT NOT NULL,
            enc_scheme TEXT NOT NULL DEFAULT 'omb-x25519-aes256gcm-v1',
            api_key_hash TEXT,
            is_sandbox INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS omb_sightings (
            seq BIGSERIAL PRIMARY KEY,
            issuer_id TEXT NOT NULL REFERENCES omb_issuers(issuer_id) ON DELETE CASCADE,
            eid_hex TEXT NOT NULL,
            reporter_source_id TEXT NOT NULL,
            enc_scheme TEXT NOT NULL DEFAULT 'omb-x25519-aes256gcm-v1',
            key_id TEXT NOT NULL,
            sealed_b64 TEXT NOT NULL,
            observed_bucket TEXT NOT NULL,
            dedupe_hash TEXT NOT NULL UNIQUE,
            received_at TEXT NOT NULL,
            expires_at TEXT NOT NULL
        )"#,
        "CREATE INDEX IF NOT EXISTS omb_sightings_issuer_seq_idx ON omb_sightings (issuer_id, seq)",
        "CREATE INDEX IF NOT EXISTS omb_sightings_expires_idx ON omb_sightings (expires_at)",
    ];
    for s in stmts {
        sqlx::query(s).execute(pool).await?;
    }
    sqlx::query("ALTER TABLE signal_cells ADD COLUMN IF NOT EXISTS radio_ltem_count BIGINT NOT NULL DEFAULT 0")
        .execute(pool)
        .await?;
    sqlx::query("ALTER TABLE signal_tile_rollups ADD COLUMN IF NOT EXISTS radio_ltem_count BIGINT NOT NULL DEFAULT 0")
        .execute(pool)
        .await?;
    sqlx::query("UPDATE signal_cells SET last_observed_date = to_char(CURRENT_DATE, 'YYYY-MM-DD') WHERE last_observed_date > to_char(CURRENT_DATE, 'YYYY-MM-DD')")
        .execute(pool)
        .await?;
    sqlx::query("UPDATE signal_tile_rollups SET last_observed_date = to_char(CURRENT_DATE, 'YYYY-MM-DD') WHERE last_observed_date > to_char(CURRENT_DATE, 'YYYY-MM-DD')")
        .execute(pool)
        .await?;

    let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    sqlx::query(
        "INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) VALUES ('community-spot', 'Community Spot Reports', 'community', NULL, NULL, 'active', $1) ON CONFLICT (id) DO NOTHING",
    )
    .bind(&now_iso)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) VALUES ('ibuki', 'IBUKI', 'app', 'https://app.ibuki.run', $1, 'active', $2) ON CONFLICT (id) DO NOTHING",
    )
    .bind(seeds.ibuki_api_key_hash.as_deref())
    .bind(&now_iso)
    .execute(pool)
    .await?;
    if let Some(hash) = seeds.ibuki_api_key_hash.as_deref().filter(|s| !s.is_empty()) {
        sqlx::query("UPDATE sources SET api_key_hash = $1 WHERE id = 'ibuki' AND (api_key_hash IS NULL OR api_key_hash = '')")
            .bind(hash)
            .execute(pool)
            .await?;
    }
    if let Some(hash) = seeds
        .ibuki_ltem_api_key_hash
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        sqlx::query(
            "INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) \
             VALUES ('ibuki-ltem', 'IBUKI GPS (LTE-M)', 'device', 'https://app.ibuki.run', $1, 'active', $2) \
             ON CONFLICT (id) DO UPDATE SET api_key_hash = EXCLUDED.api_key_hash",
        )
        .bind(hash)
        .bind(&now_iso)
        .execute(pool)
        .await?;
    }

    let store = Store::Postgres(pool.clone());
    seed_omb_issuers(&store, seeds).await
}

async fn init_sqlite(pool: &SqlitePool, seeds: &SeedConfig) -> Result<(), StoreError> {
    let stmts = [
        r#"CREATE TABLE IF NOT EXISTS sources (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            website_url TEXT,
            api_key_hash TEXT,
            status TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS signal_cells (
            source_id TEXT NOT NULL,
            lat_idx INTEGER NOT NULL,
            lon_idx INTEGER NOT NULL,
            carrier TEXT NOT NULL,
            sample_count INTEGER NOT NULL DEFAULT 0,
            reachable_count INTEGER NOT NULL DEFAULT 0,
            offline_count INTEGER NOT NULL DEFAULT 0,
            level_sum INTEGER NOT NULL DEFAULT 0,
            level_count INTEGER NOT NULL DEFAULT 0,
            dbm_sum INTEGER NOT NULL DEFAULT 0,
            dbm_count INTEGER NOT NULL DEFAULT 0,
            rtt_ms_sum INTEGER NOT NULL DEFAULT 0,
            rtt_count INTEGER NOT NULL DEFAULT 0,
            radio_5g_count INTEGER NOT NULL DEFAULT 0,
            radio_lte_count INTEGER NOT NULL DEFAULT 0,
            radio_ltem_count INTEGER NOT NULL DEFAULT 0,
            radio_3g_count INTEGER NOT NULL DEFAULT 0,
            last_observed_date TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (source_id, lat_idx, lon_idx, carrier),
            FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE
        )"#,
        "CREATE INDEX IF NOT EXISTS signal_cells_grid_idx ON signal_cells (lat_idx, lon_idx)",
        "CREATE INDEX IF NOT EXISTS signal_cells_carrier_idx ON signal_cells (carrier, sample_count)",
        "CREATE INDEX IF NOT EXISTS signal_cells_source_idx ON signal_cells (source_id)",
        r#"CREATE TABLE IF NOT EXISTS signal_tile_rollups (
            zoom INTEGER NOT NULL,
            source_id TEXT NOT NULL,
            lat_idx INTEGER NOT NULL,
            lon_idx INTEGER NOT NULL,
            carrier TEXT NOT NULL,
            sample_count INTEGER NOT NULL DEFAULT 0,
            reachable_count INTEGER NOT NULL DEFAULT 0,
            offline_count INTEGER NOT NULL DEFAULT 0,
            level_sum INTEGER NOT NULL DEFAULT 0,
            level_count INTEGER NOT NULL DEFAULT 0,
            dbm_sum INTEGER NOT NULL DEFAULT 0,
            dbm_count INTEGER NOT NULL DEFAULT 0,
            rtt_ms_sum INTEGER NOT NULL DEFAULT 0,
            rtt_count INTEGER NOT NULL DEFAULT 0,
            radio_5g_count INTEGER NOT NULL DEFAULT 0,
            radio_lte_count INTEGER NOT NULL DEFAULT 0,
            radio_ltem_count INTEGER NOT NULL DEFAULT 0,
            radio_3g_count INTEGER NOT NULL DEFAULT 0,
            last_observed_date TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (zoom, source_id, lat_idx, lon_idx, carrier),
            FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE
        )"#,
        "CREATE INDEX IF NOT EXISTS signal_tile_rollups_grid_idx ON signal_tile_rollups (zoom, lat_idx, lon_idx)",
        "CREATE INDEX IF NOT EXISTS signal_tile_rollups_source_idx ON signal_tile_rollups (source_id)",
        r#"CREATE TABLE IF NOT EXISTS partner_applications (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            org_name TEXT NOT NULL,
            kind TEXT NOT NULL,
            contact_email TEXT NOT NULL,
            website_url TEXT,
            feed_url TEXT,
            message TEXT,
            status TEXT NOT NULL DEFAULT 'pending',
            created_at TEXT NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS federation_feeds (
            source_id TEXT PRIMARY KEY,
            feed_url TEXT NOT NULL,
            last_synced_at TEXT,
            last_status TEXT,
            last_cell_count INTEGER NOT NULL DEFAULT 0,
            FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE
        )"#,
        r#"CREATE TABLE IF NOT EXISTS omb_issuers (
            issuer_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            website_url TEXT,
            key_id TEXT NOT NULL,
            public_key_b64 TEXT NOT NULL,
            enc_scheme TEXT NOT NULL DEFAULT 'omb-x25519-aes256gcm-v1',
            api_key_hash TEXT,
            is_sandbox INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS omb_sightings (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            issuer_id TEXT NOT NULL,
            eid_hex TEXT NOT NULL,
            reporter_source_id TEXT NOT NULL,
            enc_scheme TEXT NOT NULL DEFAULT 'omb-x25519-aes256gcm-v1',
            key_id TEXT NOT NULL,
            sealed_b64 TEXT NOT NULL,
            observed_bucket TEXT NOT NULL,
            dedupe_hash TEXT NOT NULL UNIQUE,
            received_at TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            FOREIGN KEY (issuer_id) REFERENCES omb_issuers(issuer_id) ON DELETE CASCADE
        )"#,
        "CREATE INDEX IF NOT EXISTS omb_sightings_issuer_seq_idx ON omb_sightings (issuer_id, seq)",
        "CREATE INDEX IF NOT EXISTS omb_sightings_expires_idx ON omb_sightings (expires_at)",
    ];
    for s in stmts {
        sqlx::query(s).execute(pool).await?;
    }
    for tbl in ["signal_cells", "signal_tile_rollups"] {
        let cols = sqlx::query(&format!("PRAGMA table_info({tbl})"))
            .fetch_all(pool)
            .await?;
        let has_col = cols
            .iter()
            .any(|r| r.get::<String, _>("name") == "radio_ltem_count");
        if !has_col {
            sqlx::query(&format!(
                "ALTER TABLE {tbl} ADD COLUMN radio_ltem_count INTEGER NOT NULL DEFAULT 0"
            ))
            .execute(pool)
            .await?;
        }
    }
    sqlx::query("UPDATE signal_cells SET last_observed_date = strftime('%Y-%m-%d', 'now') WHERE last_observed_date > strftime('%Y-%m-%d', 'now')")
        .execute(pool)
        .await?;
    sqlx::query("UPDATE signal_tile_rollups SET last_observed_date = strftime('%Y-%m-%d', 'now') WHERE last_observed_date > strftime('%Y-%m-%d', 'now')")
        .execute(pool)
        .await?;

    let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    sqlx::query(
        "INSERT OR IGNORE INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) VALUES ('community-spot', 'Community Spot Reports', 'community', NULL, NULL, 'active', ?)",
    )
    .bind(&now_iso)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) VALUES ('ibuki', 'IBUKI', 'app', 'https://app.ibuki.run', ?, 'active', ?)",
    )
    .bind(seeds.ibuki_api_key_hash.as_deref())
    .bind(&now_iso)
    .execute(pool)
    .await?;
    if let Some(hash) = seeds.ibuki_api_key_hash.as_deref().filter(|s| !s.is_empty()) {
        sqlx::query("UPDATE sources SET api_key_hash = ? WHERE id = 'ibuki' AND (api_key_hash IS NULL OR api_key_hash = '')")
            .bind(hash)
            .execute(pool)
            .await?;
    }
    if let Some(hash) = seeds
        .ibuki_ltem_api_key_hash
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        sqlx::query(
            "INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) \
             VALUES ('ibuki-ltem', 'IBUKI GPS (LTE-M)', 'device', 'https://app.ibuki.run', ?, 'active', ?) \
             ON CONFLICT(id) DO UPDATE SET api_key_hash = excluded.api_key_hash",
        )
        .bind(hash)
        .bind(&now_iso)
        .execute(pool)
        .await?;
    }

    let store = Store::Sqlite(pool.clone());
    seed_omb_issuers(&store, seeds).await
}

async fn seed_omb_issuers(store: &Store, seeds: &SeedConfig) -> Result<(), StoreError> {
    store
        .register_omb_issuer(
            OMB_SANDBOX_ISSUER_ID,
            "Open Mountain Sandbox",
            Some("https://openmountain.org/beacon/spec"),
            OMB_SANDBOX_KEY_ID,
            OMB_SANDBOX_PUBLIC_KEY_B64,
            OMB_ENC_SCHEME,
            None,
            true,
            "active",
        )
        .await?;

    let pub_opt = seeds
        .ibuki_omb_public_key_b64
        .as_deref()
        .map(str::trim)
        .filter(|s| is_valid_raw_x25519_key_b64(Some(s)));
    let hash_opt = seeds
        .ibuki_omb_api_key_hash
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let (Some(pub_b64), Some(key_hash)) = (pub_opt, hash_opt) {
        let key_id: String = seeds
            .ibuki_omb_key_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("ibuki-k1")
            .chars()
            .take(64)
            .collect();
        store
            .register_omb_issuer(
                "0100",
                "IBUKI (OND Inc.)",
                Some("https://app.ibuki.run"),
                &key_id,
                pub_b64,
                OMB_ENC_SCHEME,
                Some(key_hash),
                false,
                "active",
            )
            .await?;
    }
    Ok(())
}

async fn pg_upsert_cell_deltas(
    pool: &PgPool,
    source_id: &str,
    deltas: &[SignalCellDelta],
    now_iso: &str,
) -> Result<usize, StoreError> {
    let mut tx = pool.begin().await?;
    pg_upsert_cell_deltas_tx(&mut tx, source_id, deltas, now_iso).await?;
    tx.commit().await?;
    Ok(deltas.len())
}

fn merge_signal_deltas(deltas: &[SignalCellDelta], divisor: Option<i32>) -> Vec<SignalCellDelta> {
    let mut map: std::collections::HashMap<(i32, i32, String), SignalCellDelta> =
        std::collections::HashMap::with_capacity(deltas.len());
    for d in deltas {
        let (lat_idx, lon_idx) = match divisor {
            Some(div) => (
                rollup_bucket_index(d.lat_idx, div),
                rollup_bucket_index(d.lon_idx, div),
            ),
            None => (d.lat_idx, d.lon_idx),
        };
        let key = (lat_idx, lon_idx, d.carrier.clone());
        if let Some(existing) = map.get_mut(&key) {
            existing.merge_from(d);
        } else {
            let mut copy = d.clone();
            copy.lat_idx = lat_idx;
            copy.lon_idx = lon_idx;
            map.insert(key, copy);
        }
    }
    map.into_values().collect()
}

async fn pg_upsert_cell_deltas_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    source_id: &str,
    deltas: &[SignalCellDelta],
    now_iso: &str,
) -> Result<(), StoreError> {
    const CHUNK_SIZE: usize = 5_000;
    let merged = merge_signal_deltas(deltas, None);
    for chunk in merged.chunks(CHUNK_SIZE) {
        let mut lat_idx = Vec::with_capacity(chunk.len());
        let mut lon_idx = Vec::with_capacity(chunk.len());
        let mut carrier = Vec::with_capacity(chunk.len());
        let mut sample_count = Vec::with_capacity(chunk.len());
        let mut reachable_count = Vec::with_capacity(chunk.len());
        let mut offline_count = Vec::with_capacity(chunk.len());
        let mut level_sum = Vec::with_capacity(chunk.len());
        let mut level_count = Vec::with_capacity(chunk.len());
        let mut dbm_sum = Vec::with_capacity(chunk.len());
        let mut dbm_count = Vec::with_capacity(chunk.len());
        let mut rtt_ms_sum = Vec::with_capacity(chunk.len());
        let mut rtt_count = Vec::with_capacity(chunk.len());
        let mut radio_5g_count = Vec::with_capacity(chunk.len());
        let mut radio_lte_count = Vec::with_capacity(chunk.len());
        let mut radio_ltem_count = Vec::with_capacity(chunk.len());
        let mut radio_3g_count = Vec::with_capacity(chunk.len());
        let mut last_observed_date = Vec::with_capacity(chunk.len());
        for d in chunk {
            lat_idx.push(d.lat_idx);
            lon_idx.push(d.lon_idx);
            carrier.push(d.carrier.as_str());
            sample_count.push(d.sample_count);
            reachable_count.push(d.reachable_count);
            offline_count.push(d.offline_count);
            level_sum.push(d.level_sum);
            level_count.push(d.level_count);
            dbm_sum.push(d.dbm_sum);
            dbm_count.push(d.dbm_count);
            rtt_ms_sum.push(d.rtt_ms_sum);
            rtt_count.push(d.rtt_count);
            radio_5g_count.push(d.radio_5g_count);
            radio_lte_count.push(d.radio_lte_count);
            radio_ltem_count.push(d.radio_ltem_count);
            radio_3g_count.push(d.radio_3g_count);
            last_observed_date.push(d.last_observed_date.as_str());
        }
        sqlx::query(
            r#"
            INSERT INTO signal_cells (
              source_id, lat_idx, lon_idx, carrier,
              sample_count, reachable_count, offline_count,
              level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
              radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
              last_observed_date, updated_at
            )
            SELECT
              $1, u.lat_idx, u.lon_idx, u.carrier,
              u.sample_count, u.reachable_count, u.offline_count,
              u.level_sum, u.level_count, u.dbm_sum, u.dbm_count, u.rtt_ms_sum, u.rtt_count,
              u.radio_5g_count, u.radio_lte_count, u.radio_ltem_count, u.radio_3g_count,
              u.last_observed_date, $19
            FROM UNNEST(
              $2::int4[], $3::int4[], $4::text[],
              $5::int8[], $6::int8[], $7::int8[],
              $8::int8[], $9::int8[], $10::int8[], $11::int8[], $12::int8[], $13::int8[],
              $14::int8[], $15::int8[], $16::int8[], $17::int8[],
              $18::text[]
            ) AS u(
              lat_idx, lon_idx, carrier,
              sample_count, reachable_count, offline_count,
              level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
              radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
              last_observed_date
            )
            ON CONFLICT(source_id, lat_idx, lon_idx, carrier) DO UPDATE SET
              sample_count = signal_cells.sample_count + EXCLUDED.sample_count,
              reachable_count = signal_cells.reachable_count + EXCLUDED.reachable_count,
              offline_count = signal_cells.offline_count + EXCLUDED.offline_count,
              level_sum = signal_cells.level_sum + EXCLUDED.level_sum,
              level_count = signal_cells.level_count + EXCLUDED.level_count,
              dbm_sum = signal_cells.dbm_sum + EXCLUDED.dbm_sum,
              dbm_count = signal_cells.dbm_count + EXCLUDED.dbm_count,
              rtt_ms_sum = signal_cells.rtt_ms_sum + EXCLUDED.rtt_ms_sum,
              rtt_count = signal_cells.rtt_count + EXCLUDED.rtt_count,
              radio_5g_count = signal_cells.radio_5g_count + EXCLUDED.radio_5g_count,
              radio_lte_count = signal_cells.radio_lte_count + EXCLUDED.radio_lte_count,
              radio_ltem_count = signal_cells.radio_ltem_count + EXCLUDED.radio_ltem_count,
              radio_3g_count = signal_cells.radio_3g_count + EXCLUDED.radio_3g_count,
              last_observed_date = CASE
                WHEN EXCLUDED.last_observed_date > signal_cells.last_observed_date THEN EXCLUDED.last_observed_date
                ELSE signal_cells.last_observed_date
              END,
              updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(source_id)
        .bind(&lat_idx)
        .bind(&lon_idx)
        .bind(&carrier)
        .bind(&sample_count)
        .bind(&reachable_count)
        .bind(&offline_count)
        .bind(&level_sum)
        .bind(&level_count)
        .bind(&dbm_sum)
        .bind(&dbm_count)
        .bind(&rtt_ms_sum)
        .bind(&rtt_count)
        .bind(&radio_5g_count)
        .bind(&radio_lte_count)
        .bind(&radio_ltem_count)
        .bind(&radio_3g_count)
        .bind(&last_observed_date)
        .bind(now_iso)
        .execute(&mut **tx)
        .await?;
    }

    for &(zoom, divisor) in ROLLUP_ZOOMS {
        let r_merged = merge_signal_deltas(&merged, Some(divisor));
        for chunk in r_merged.chunks(CHUNK_SIZE) {
            let mut lat_idx = Vec::with_capacity(chunk.len());
            let mut lon_idx = Vec::with_capacity(chunk.len());
            let mut carrier = Vec::with_capacity(chunk.len());
            let mut sample_count = Vec::with_capacity(chunk.len());
            let mut reachable_count = Vec::with_capacity(chunk.len());
            let mut offline_count = Vec::with_capacity(chunk.len());
            let mut level_sum = Vec::with_capacity(chunk.len());
            let mut level_count = Vec::with_capacity(chunk.len());
            let mut dbm_sum = Vec::with_capacity(chunk.len());
            let mut dbm_count = Vec::with_capacity(chunk.len());
            let mut rtt_ms_sum = Vec::with_capacity(chunk.len());
            let mut rtt_count = Vec::with_capacity(chunk.len());
            let mut radio_5g_count = Vec::with_capacity(chunk.len());
            let mut radio_lte_count = Vec::with_capacity(chunk.len());
            let mut radio_ltem_count = Vec::with_capacity(chunk.len());
            let mut radio_3g_count = Vec::with_capacity(chunk.len());
            let mut last_observed_date = Vec::with_capacity(chunk.len());
            for d in chunk {
                lat_idx.push(d.lat_idx);
                lon_idx.push(d.lon_idx);
                carrier.push(d.carrier.as_str());
                sample_count.push(d.sample_count);
                reachable_count.push(d.reachable_count);
                offline_count.push(d.offline_count);
                level_sum.push(d.level_sum);
                level_count.push(d.level_count);
                dbm_sum.push(d.dbm_sum);
                dbm_count.push(d.dbm_count);
                rtt_ms_sum.push(d.rtt_ms_sum);
                rtt_count.push(d.rtt_count);
                radio_5g_count.push(d.radio_5g_count);
                radio_lte_count.push(d.radio_lte_count);
                radio_ltem_count.push(d.radio_ltem_count);
                radio_3g_count.push(d.radio_3g_count);
                last_observed_date.push(d.last_observed_date.as_str());
            }
            sqlx::query(
                r#"
                INSERT INTO signal_tile_rollups (
                  zoom, source_id, lat_idx, lon_idx, carrier,
                  sample_count, reachable_count, offline_count,
                  level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
                  radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
                  last_observed_date, updated_at
                )
                SELECT
                  $1, $2, u.lat_idx, u.lon_idx, u.carrier,
                  u.sample_count, u.reachable_count, u.offline_count,
                  u.level_sum, u.level_count, u.dbm_sum, u.dbm_count, u.rtt_ms_sum, u.rtt_count,
                  u.radio_5g_count, u.radio_lte_count, u.radio_ltem_count, u.radio_3g_count,
                  u.last_observed_date, $20
                FROM UNNEST(
                  $3::int4[], $4::int4[], $5::text[],
                  $6::int8[], $7::int8[], $8::int8[],
                  $9::int8[], $10::int8[], $11::int8[], $12::int8[], $13::int8[], $14::int8[],
                  $15::int8[], $16::int8[], $17::int8[], $18::int8[],
                  $19::text[]
                ) AS u(
                  lat_idx, lon_idx, carrier,
                  sample_count, reachable_count, offline_count,
                  level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
                  radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
                  last_observed_date
                )
                ON CONFLICT(zoom, source_id, lat_idx, lon_idx, carrier) DO UPDATE SET
                  sample_count = signal_tile_rollups.sample_count + EXCLUDED.sample_count,
                  reachable_count = signal_tile_rollups.reachable_count + EXCLUDED.reachable_count,
                  offline_count = signal_tile_rollups.offline_count + EXCLUDED.offline_count,
                  level_sum = signal_tile_rollups.level_sum + EXCLUDED.level_sum,
                  level_count = signal_tile_rollups.level_count + EXCLUDED.level_count,
                  dbm_sum = signal_tile_rollups.dbm_sum + EXCLUDED.dbm_sum,
                  dbm_count = signal_tile_rollups.dbm_count + EXCLUDED.dbm_count,
                  rtt_ms_sum = signal_tile_rollups.rtt_ms_sum + EXCLUDED.rtt_ms_sum,
                  rtt_count = signal_tile_rollups.rtt_count + EXCLUDED.rtt_count,
                  radio_5g_count = signal_tile_rollups.radio_5g_count + EXCLUDED.radio_5g_count,
                  radio_lte_count = signal_tile_rollups.radio_lte_count + EXCLUDED.radio_lte_count,
                  radio_ltem_count = signal_tile_rollups.radio_ltem_count + EXCLUDED.radio_ltem_count,
                  radio_3g_count = signal_tile_rollups.radio_3g_count + EXCLUDED.radio_3g_count,
                  last_observed_date = CASE
                    WHEN EXCLUDED.last_observed_date > signal_tile_rollups.last_observed_date THEN EXCLUDED.last_observed_date
                    ELSE signal_tile_rollups.last_observed_date
                  END,
                  updated_at = EXCLUDED.updated_at
                "#,
            )
            .bind(zoom)
            .bind(source_id)
            .bind(&lat_idx)
            .bind(&lon_idx)
            .bind(&carrier)
            .bind(&sample_count)
            .bind(&reachable_count)
            .bind(&offline_count)
            .bind(&level_sum)
            .bind(&level_count)
            .bind(&dbm_sum)
            .bind(&dbm_count)
            .bind(&rtt_ms_sum)
            .bind(&rtt_count)
            .bind(&radio_5g_count)
            .bind(&radio_lte_count)
            .bind(&radio_ltem_count)
            .bind(&radio_3g_count)
            .bind(&last_observed_date)
            .bind(now_iso)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

async fn sq_upsert_cell_deltas(
    pool: &SqlitePool,
    source_id: &str,
    deltas: &[SignalCellDelta],
    now_iso: &str,
) -> Result<usize, StoreError> {
    let mut tx = pool.begin().await?;
    sq_upsert_cell_deltas_tx(&mut tx, source_id, deltas, now_iso).await?;
    tx.commit().await?;
    Ok(deltas.len())
}

async fn sq_upsert_cell_deltas_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    source_id: &str,
    deltas: &[SignalCellDelta],
    now_iso: &str,
) -> Result<(), StoreError> {
    for d in deltas {
        sqlx::query(
            r#"
            INSERT INTO signal_cells (
              source_id, lat_idx, lon_idx, carrier,
              sample_count, reachable_count, offline_count,
              level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
              radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
              last_observed_date, updated_at
            ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(source_id, lat_idx, lon_idx, carrier) DO UPDATE SET
              sample_count = sample_count + excluded.sample_count,
              reachable_count = reachable_count + excluded.reachable_count,
              offline_count = offline_count + excluded.offline_count,
              level_sum = level_sum + excluded.level_sum,
              level_count = level_count + excluded.level_count,
              dbm_sum = dbm_sum + excluded.dbm_sum,
              dbm_count = dbm_count + excluded.dbm_count,
              rtt_ms_sum = rtt_ms_sum + excluded.rtt_ms_sum,
              rtt_count = rtt_count + excluded.rtt_count,
              radio_5g_count = radio_5g_count + excluded.radio_5g_count,
              radio_lte_count = radio_lte_count + excluded.radio_lte_count,
              radio_ltem_count = radio_ltem_count + excluded.radio_ltem_count,
              radio_3g_count = radio_3g_count + excluded.radio_3g_count,
              last_observed_date = CASE
                WHEN excluded.last_observed_date > last_observed_date THEN excluded.last_observed_date
                ELSE last_observed_date
              END,
              updated_at = excluded.updated_at
            "#,
        )
        .bind(source_id)
        .bind(d.lat_idx)
        .bind(d.lon_idx)
        .bind(&d.carrier)
        .bind(d.sample_count)
        .bind(d.reachable_count)
        .bind(d.offline_count)
        .bind(d.level_sum)
        .bind(d.level_count)
        .bind(d.dbm_sum)
        .bind(d.dbm_count)
        .bind(d.rtt_ms_sum)
        .bind(d.rtt_count)
        .bind(d.radio_5g_count)
        .bind(d.radio_lte_count)
        .bind(d.radio_ltem_count)
        .bind(d.radio_3g_count)
        .bind(&d.last_observed_date)
        .bind(now_iso)
        .execute(&mut **tx)
        .await?;

        for &(zoom, divisor) in ROLLUP_ZOOMS {
            let r_lat = rollup_bucket_index(d.lat_idx, divisor);
            let r_lon = rollup_bucket_index(d.lon_idx, divisor);
            sqlx::query(
                r#"
                INSERT INTO signal_tile_rollups (
                  zoom, source_id, lat_idx, lon_idx, carrier,
                  sample_count, reachable_count, offline_count,
                  level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
                  radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
                  last_observed_date, updated_at
                ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
                ON CONFLICT(zoom, source_id, lat_idx, lon_idx, carrier) DO UPDATE SET
                  sample_count = sample_count + excluded.sample_count,
                  reachable_count = reachable_count + excluded.reachable_count,
                  offline_count = offline_count + excluded.offline_count,
                  level_sum = level_sum + excluded.level_sum,
                  level_count = level_count + excluded.level_count,
                  dbm_sum = dbm_sum + excluded.dbm_sum,
                  dbm_count = dbm_count + excluded.dbm_count,
                  rtt_ms_sum = rtt_ms_sum + excluded.rtt_ms_sum,
                  rtt_count = rtt_count + excluded.rtt_count,
                  radio_5g_count = radio_5g_count + excluded.radio_5g_count,
                  radio_lte_count = radio_lte_count + excluded.radio_lte_count,
                  radio_ltem_count = radio_ltem_count + excluded.radio_ltem_count,
                  radio_3g_count = radio_3g_count + excluded.radio_3g_count,
                  last_observed_date = CASE
                    WHEN excluded.last_observed_date > last_observed_date THEN excluded.last_observed_date
                    ELSE last_observed_date
                  END,
                  updated_at = excluded.updated_at
                "#,
            )
            .bind(zoom)
            .bind(source_id)
            .bind(r_lat)
            .bind(r_lon)
            .bind(&d.carrier)
            .bind(d.sample_count)
            .bind(d.reachable_count)
            .bind(d.offline_count)
            .bind(d.level_sum)
            .bind(d.level_count)
            .bind(d.dbm_sum)
            .bind(d.dbm_count)
            .bind(d.rtt_ms_sum)
            .bind(d.rtt_count)
            .bind(d.radio_5g_count)
            .bind(d.radio_lte_count)
            .bind(d.radio_ltem_count)
            .bind(d.radio_3g_count)
            .bind(&d.last_observed_date)
            .bind(now_iso)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

async fn pg_query_signal_cells(
    pool: &PgPool,
    filters: &QueryFilters,
    rollup_zoom: Option<i32>,
    ordered: bool,
) -> Result<Vec<RawCellRow>, StoreError> {
    let table = if rollup_zoom.is_some() {
        "signal_tile_rollups"
    } else {
        "signal_cells"
    };
    let mut conds = vec!["s.status = 'active'".to_string()];
    let mut idx = 1usize;

    if rollup_zoom.is_some() {
        conds.push(format!("c.zoom = ${idx}"));
        idx += 1;
    }
    let has_carrier = filters.carrier != "all";
    if has_carrier {
        conds.push(format!("c.carrier = ${idx}"));
        idx += 1;
    }
    if filters.source.is_some() {
        conds.push(format!("c.source_id = ${idx}"));
        idx += 1;
    }
    if filters.network == "ltem" {
        conds.push("c.radio_ltem_count > 0".to_string());
    } else if filters.network == "smartphone" {
        conds.push("c.radio_ltem_count < c.sample_count".to_string());
    }
    match filters.radio.as_str() {
        "5g" => conds.push("c.radio_5g_count > 0".to_string()),
        "lte" => conds.push("c.radio_lte_count > 0".to_string()),
        "ltem" => conds.push("c.radio_ltem_count > 0".to_string()),
        "3g" => conds.push("c.radio_3g_count > 0".to_string()),
        _ => {}
    }
    if filters.bbox.is_some() {
        conds.push(format!(
            "c.lat_idx >= ${} AND c.lat_idx <= ${} AND c.lon_idx >= ${} AND c.lon_idx <= ${}",
            idx,
            idx + 1,
            idx + 2,
            idx + 3
        ));
        idx += 4;
    }

    let order_clause = if ordered {
        "ORDER BY c.last_observed_date DESC, c.sample_count DESC"
    } else {
        ""
    };
    let sql = format!(
        r#"
        SELECT
          c.source_id, c.lat_idx, c.lon_idx, c.carrier,
          c.sample_count, c.reachable_count, c.offline_count,
          c.level_sum, c.level_count, c.dbm_sum, c.dbm_count, c.rtt_ms_sum, c.rtt_count,
          c.radio_5g_count, c.radio_lte_count, c.radio_ltem_count, c.radio_3g_count,
          c.last_observed_date
        FROM {table} c
        JOIN sources s ON s.id = c.source_id
        WHERE {}
        {order_clause}
        LIMIT ${idx}
        "#,
        conds.join(" AND ")
    );

    let mut q = sqlx::query(&sql);
    if let Some(rz) = rollup_zoom {
        q = q.bind(rz);
    }
    if has_carrier {
        q = q.bind(&filters.carrier);
    }
    if let Some(src) = &filters.source {
        q = q.bind(src);
    }
    if let Some((min_lon, min_lat, max_lon, max_lat)) = filters.bbox {
        let scale = SIGNAL_GRID_SCALE as f64;
        q = q
            .bind((min_lat * scale).floor() as i32)
            .bind((max_lat * scale).ceil() as i32)
            .bind((min_lon * scale).floor() as i32)
            .bind((max_lon * scale).ceil() as i32);
    }
    q = q.bind(filters.limit.clamp(1, 50_000));

    let rows = q.fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|r| RawCellRow {
            source_id: r.get("source_id"),
            lat_idx: r.get("lat_idx"),
            lon_idx: r.get("lon_idx"),
            carrier: r.get("carrier"),
            sample_count: r.get("sample_count"),
            reachable_count: r.get("reachable_count"),
            offline_count: r.get("offline_count"),
            level_sum: r.get("level_sum"),
            level_count: r.get("level_count"),
            dbm_sum: r.get("dbm_sum"),
            dbm_count: r.get("dbm_count"),
            rtt_ms_sum: r.get("rtt_ms_sum"),
            rtt_count: r.get("rtt_count"),
            radio_5g_count: r.get("radio_5g_count"),
            radio_lte_count: r.get("radio_lte_count"),
            radio_ltem_count: r.get("radio_ltem_count"),
            radio_3g_count: r.get("radio_3g_count"),
            last_observed_date: r.get("last_observed_date"),
        })
        .collect())
}

async fn sq_query_signal_cells(
    pool: &SqlitePool,
    filters: &QueryFilters,
    rollup_zoom: Option<i32>,
    ordered: bool,
) -> Result<Vec<RawCellRow>, StoreError> {
    let table = if rollup_zoom.is_some() {
        "signal_tile_rollups"
    } else {
        "signal_cells"
    };
    let mut conds = vec!["s.status = 'active'".to_string()];

    if rollup_zoom.is_some() {
        conds.push("c.zoom = ?".to_string());
    }
    let has_carrier = filters.carrier != "all";
    if has_carrier {
        conds.push("c.carrier = ?".to_string());
    }
    if filters.source.is_some() {
        conds.push("c.source_id = ?".to_string());
    }
    if filters.network == "ltem" {
        conds.push("c.radio_ltem_count > 0".to_string());
    } else if filters.network == "smartphone" {
        conds.push("c.radio_ltem_count < c.sample_count".to_string());
    }
    match filters.radio.as_str() {
        "5g" => conds.push("c.radio_5g_count > 0".to_string()),
        "lte" => conds.push("c.radio_lte_count > 0".to_string()),
        "ltem" => conds.push("c.radio_ltem_count > 0".to_string()),
        "3g" => conds.push("c.radio_3g_count > 0".to_string()),
        _ => {}
    }
    if filters.bbox.is_some() {
        conds.push("c.lat_idx >= ? AND c.lat_idx <= ? AND c.lon_idx >= ? AND c.lon_idx <= ?".to_string());
    }

    let order_clause = if ordered {
        "ORDER BY c.last_observed_date DESC, c.sample_count DESC"
    } else {
        ""
    };
    let sql = format!(
        r#"
        SELECT
          c.source_id, c.lat_idx, c.lon_idx, c.carrier,
          c.sample_count, c.reachable_count, c.offline_count,
          c.level_sum, c.level_count, c.dbm_sum, c.dbm_count, c.rtt_ms_sum, c.rtt_count,
          c.radio_5g_count, c.radio_lte_count, c.radio_ltem_count, c.radio_3g_count,
          c.last_observed_date
        FROM {table} c
        JOIN sources s ON s.id = c.source_id
        WHERE {}
        {order_clause}
        LIMIT ?
        "#,
        conds.join(" AND ")
    );

    let mut q = sqlx::query(&sql);
    if let Some(rz) = rollup_zoom {
        q = q.bind(rz);
    }
    if has_carrier {
        q = q.bind(&filters.carrier);
    }
    if let Some(src) = &filters.source {
        q = q.bind(src);
    }
    if let Some((min_lon, min_lat, max_lon, max_lat)) = filters.bbox {
        let scale = SIGNAL_GRID_SCALE as f64;
        q = q
            .bind((min_lat * scale).floor() as i32)
            .bind((max_lat * scale).ceil() as i32)
            .bind((min_lon * scale).floor() as i32)
            .bind((max_lon * scale).ceil() as i32);
    }
    q = q.bind(filters.limit.clamp(1, 50_000));

    let rows = q.fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|r| RawCellRow {
            source_id: r.get("source_id"),
            lat_idx: r.get("lat_idx"),
            lon_idx: r.get("lon_idx"),
            carrier: r.get("carrier"),
            sample_count: r.get("sample_count"),
            reachable_count: r.get("reachable_count"),
            offline_count: r.get("offline_count"),
            level_sum: r.get("level_sum"),
            level_count: r.get("level_count"),
            dbm_sum: r.get("dbm_sum"),
            dbm_count: r.get("dbm_count"),
            rtt_ms_sum: r.get("rtt_ms_sum"),
            rtt_count: r.get("rtt_count"),
            radio_5g_count: r.get("radio_5g_count"),
            radio_lte_count: r.get("radio_lte_count"),
            radio_ltem_count: r.get("radio_ltem_count"),
            radio_3g_count: r.get("radio_3g_count"),
            last_observed_date: r.get("last_observed_date"),
        })
        .collect())
}
