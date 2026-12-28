use std::str::FromStr;
use std::time::Duration;

use chrono::Utc;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{PgPool, Row, SqlitePool};
use thiserror::Error;

mod postgres;
mod sqlite;

use postgres::{init_postgres, pg_query_signal_cells, pg_upsert_cell_deltas, pg_upsert_cell_deltas_tx};
use sqlite::{init_sqlite, sq_query_signal_cells, sq_upsert_cell_deltas, sq_upsert_cell_deltas_tx};

use crate::omb::{
    is_valid_raw_x25519_key_b64, OmbIssuerRecord, OmbSightingRow, OmbStats, PublicOmbIssuer,
    ValidatedOmbSighting, OMB_DEFAULT_TTL_HOURS, OMB_ENC_SCHEME, OMB_SANDBOX_ISSUER_ID,
    OMB_SANDBOX_KEY_ID, OMB_SANDBOX_PUBLIC_KEY_B64, OMB_SPEC_VERSION,
};
use crate::live::RecentLiveCellRow;
use crate::oms::{
    grid_cell_center, rollup_bucket_index, select_rollup_for_zoom, tile_to_bbox,
    ContributorSummary, HubStats, QueryFilters, RawCellRow, SignalCellDelta, OMS_GRID_DEGREES,
    OMS_LICENSE, OMS_SPEC_VERSION, ROLLUP_ZOOMS,
};

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("configuration error: {0}")]
    Config(String),
}

fn default_source_kind() -> String {
    "app".to_string()
}

fn default_active_status() -> String {
    "active".to_string()
}

fn default_omb_enc_scheme() -> String {
    OMB_ENC_SCHEME.to_string()
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedSource {
    pub id: String,
    pub name: String,
    #[serde(default = "default_source_kind")]
    pub kind: String,
    #[serde(default)]
    pub website_url: Option<String>,
    #[serde(default)]
    pub api_key_hash: Option<String>,
    #[serde(default = "default_active_status")]
    pub status: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedIssuer {
    pub issuer_id: String,
    pub name: String,
    #[serde(default)]
    pub website_url: Option<String>,
    pub key_id: String,
    pub public_key_b64: String,
    #[serde(default = "default_omb_enc_scheme")]
    pub enc_scheme: String,
    #[serde(default)]
    pub api_key_hash: Option<String>,
    #[serde(default)]
    pub is_public_sandbox: bool,
    #[serde(default = "default_active_status")]
    pub status: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IsolatedPruneReport {
    pub dry_run: bool,
    pub matched_cells: i64,
    pub deleted_cells: i64,
    pub updated_rollups: i64,
    pub deleted_rollups: i64,
    pub sample_matches: Vec<serde_json::Value>,
}

#[derive(Debug, Clone)]
struct PruneCandidateRow {
    source_id: String,
    lat_idx: i32,
    lon_idx: i32,
    carrier: String,
    period_month: String,
    sample_count: i64,
    reachable_count: i64,
    offline_count: i64,
    level_sum: i64,
    level_count: i64,
    dbm_sum: i64,
    dbm_count: i64,
    rtt_ms_sum: i64,
    rtt_count: i64,
    radio_5g_count: i64,
    radio_lte_count: i64,
    radio_ltem_count: i64,
    radio_3g_count: i64,
    last_observed_date: String,
}

#[derive(Default)]
struct RollupDecrement {
    sample_count: i64,
    reachable_count: i64,
    offline_count: i64,
    level_sum: i64,
    level_count: i64,
    dbm_sum: i64,
    dbm_count: i64,
    rtt_ms_sum: i64,
    rtt_count: i64,
    radio_5g_count: i64,
    radio_lte_count: i64,
    radio_ltem_count: i64,
    radio_3g_count: i64,
}

type RollupPruneKey = (i32, String, i32, i32, String, String);

fn build_rollup_decrements(
    candidates: &[PruneCandidateRow],
) -> std::collections::HashMap<RollupPruneKey, RollupDecrement> {
    let mut map: std::collections::HashMap<RollupPruneKey, RollupDecrement> =
        std::collections::HashMap::new();
    for c in candidates {
        for &(zoom, divisor) in ROLLUP_ZOOMS {
            let key = (
                zoom,
                c.source_id.clone(),
                rollup_bucket_index(c.lat_idx, divisor),
                rollup_bucket_index(c.lon_idx, divisor),
                c.carrier.clone(),
                c.period_month.clone(),
            );
            let entry = map.entry(key).or_default();
            entry.sample_count += c.sample_count;
            entry.reachable_count += c.reachable_count;
            entry.offline_count += c.offline_count;
            entry.level_sum += c.level_sum;
            entry.level_count += c.level_count;
            entry.dbm_sum += c.dbm_sum;
            entry.dbm_count += c.dbm_count;
            entry.rtt_ms_sum += c.rtt_ms_sum;
            entry.rtt_count += c.rtt_count;
            entry.radio_5g_count += c.radio_5g_count;
            entry.radio_lte_count += c.radio_lte_count;
            entry.radio_ltem_count += c.radio_ltem_count;
            entry.radio_3g_count += c.radio_3g_count;
        }
    }
    map
}

#[derive(Debug, Clone, Default)]
pub struct SeedConfig {
    pub sources: Vec<SeedSource>,
    pub omb_issuers: Vec<SeedIssuer>,
}

#[derive(Debug, Clone)]
pub struct SourceAuthRecord {
    pub id: String,
    pub kind: String,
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

    pub async fn clear_source_cells(&self, source_id: &str) -> Result<u64, StoreError> {
        let deleted = match self {
            Self::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                let res = sqlx::query("DELETE FROM signal_cells WHERE source_id = $1")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("DELETE FROM signal_tile_rollups WHERE source_id = $1")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                res.rows_affected()
            }
            Self::Sqlite(pool) => {
                let mut tx = pool.begin().await?;
                let res = sqlx::query("DELETE FROM signal_cells WHERE source_id = ?")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("DELETE FROM signal_tile_rollups WHERE source_id = ?")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                res.rows_affected()
            }
        };
        Ok(deleted)
    }

    pub async fn prune_isolated_offline_cells(
        &self,
        source_id: &str,
        max_samples: i64,
        radius_idx: i32,
        dry_run: bool,
    ) -> Result<IsolatedPruneReport, StoreError> {
        let max_samples = max_samples.clamp(1, 5);
        let radius_idx = radius_idx.clamp(100, 5_000);
        let candidates = match self {
            Self::Postgres(pool) => {
                // Fast pre-filter using zoom=5 (0.1° ≈ 11km) rollup buckets so we only inspect
                // genuinely sparse regions instead of scanning millions of dense mountain rows.
                let sparse_boxes: Vec<(i32, i32)> = sqlx::query(
                    r#"
                    SELECT lat_idx, lon_idx
                    FROM signal_tile_rollups
                    WHERE zoom = 5
                    GROUP BY lat_idx, lon_idx
                    HAVING SUM(reachable_count) = 0 AND SUM(sample_count) <= $1
                    "#,
                )
                .bind(max_samples)
                .fetch_all(pool)
                .await?
                .into_iter()
                .map(|r| (r.get::<i32, _>("lat_idx"), r.get::<i32, _>("lon_idx")))
                .collect();

                let mut box_candidates = Vec::new();
                for (r_lat, r_lon) in sparse_boxes {
                    let min_lat = r_lat - 500;
                    let max_lat = r_lat + 499;
                    let min_lon = r_lon - 500;
                    let max_lon = r_lon + 499;
                    let rows = sqlx::query(
                        r#"
                        SELECT
                          c.source_id, c.lat_idx, c.lon_idx, c.carrier, c.period_month,
                          c.sample_count, c.reachable_count, c.offline_count,
                          c.level_sum, c.level_count, c.dbm_sum, c.dbm_count,
                          c.rtt_ms_sum, c.rtt_count,
                          c.radio_5g_count, c.radio_lte_count, c.radio_ltem_count, c.radio_3g_count,
                          c.last_observed_date
                        FROM signal_cells c
                        WHERE c.source_id = $1
                          AND c.lat_idx BETWEEN $2 AND $3
                          AND c.lon_idx BETWEEN $4 AND $5
                          AND c.reachable_count = 0
                          AND c.sample_count <= $6
                          AND NOT EXISTS (
                            SELECT 1 FROM signal_cells n
                            WHERE n.lat_idx BETWEEN c.lat_idx - $7 AND c.lat_idx + $7
                              AND n.lon_idx BETWEEN c.lon_idx - $7 AND c.lon_idx + $7
                              AND NOT (
                                n.source_id = c.source_id
                                AND n.lat_idx = c.lat_idx
                                AND n.lon_idx = c.lon_idx
                                AND n.carrier = c.carrier
                                AND n.period_month = c.period_month
                              )
                          )
                        "#,
                    )
                    .bind(source_id)
                    .bind(min_lat)
                    .bind(max_lat)
                    .bind(min_lon)
                    .bind(max_lon)
                    .bind(max_samples)
                    .bind(radius_idx)
                    .fetch_all(pool)
                    .await?;
                    for r in rows {
                        box_candidates.push(PruneCandidateRow {
                            source_id: r.get("source_id"),
                            lat_idx: r.get("lat_idx"),
                            lon_idx: r.get("lon_idx"),
                            carrier: r.get("carrier"),
                            period_month: r.get("period_month"),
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
                        });
                    }
                }
                box_candidates.sort_by(|a, b| {
                    b.last_observed_date
                        .cmp(&a.last_observed_date)
                        .then_with(|| a.lat_idx.cmp(&b.lat_idx))
                        .then_with(|| a.lon_idx.cmp(&b.lon_idx))
                });
                box_candidates
            }
            Self::Sqlite(pool) => {
                let rows = sqlx::query(
                    r#"
                    SELECT
                      c.source_id, c.lat_idx, c.lon_idx, c.carrier, c.period_month,
                      c.sample_count, c.reachable_count, c.offline_count,
                      c.level_sum, c.level_count, c.dbm_sum, c.dbm_count,
                      c.rtt_ms_sum, c.rtt_count,
                      c.radio_5g_count, c.radio_lte_count, c.radio_ltem_count, c.radio_3g_count,
                      c.last_observed_date
                    FROM signal_cells c
                    WHERE c.source_id = ?
                      AND c.reachable_count = 0
                      AND c.sample_count <= ?
                      AND NOT EXISTS (
                        SELECT 1 FROM signal_cells n
                        WHERE n.lat_idx BETWEEN c.lat_idx - ? AND c.lat_idx + ?
                          AND n.lon_idx BETWEEN c.lon_idx - ? AND c.lon_idx + ?
                          AND NOT (
                            n.source_id = c.source_id
                            AND n.lat_idx = c.lat_idx
                            AND n.lon_idx = c.lon_idx
                            AND n.carrier = c.carrier
                            AND n.period_month = c.period_month
                          )
                      )
                    ORDER BY c.last_observed_date DESC, c.lat_idx ASC, c.lon_idx ASC
                    "#,
                )
                .bind(source_id)
                .bind(max_samples)
                .bind(radius_idx)
                .bind(radius_idx)
                .bind(radius_idx)
                .bind(radius_idx)
                .fetch_all(pool)
                .await?;
                rows.into_iter()
                    .map(|r| PruneCandidateRow {
                        source_id: r.get("source_id"),
                        lat_idx: r.get("lat_idx"),
                        lon_idx: r.get("lon_idx"),
                        carrier: r.get("carrier"),
                        period_month: r.get("period_month"),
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
                    .collect::<Vec<_>>()
            }
        };

        let sample_matches: Vec<serde_json::Value> = candidates
            .iter()
            .take(30)
            .map(|c| {
                let [lon, lat] = grid_cell_center(c.lat_idx, c.lon_idx);
                serde_json::json!({
                    "lat": lat,
                    "lon": lon,
                    "sampleCount": c.sample_count,
                    "periodMonth": c.period_month,
                    "lastObservedDate": c.last_observed_date,
                })
            })
            .collect();

        let matched_cells = candidates.len() as i64;
        if dry_run || candidates.is_empty() {
            return Ok(IsolatedPruneReport {
                dry_run,
                matched_cells,
                deleted_cells: 0,
                updated_rollups: 0,
                deleted_rollups: 0,
                sample_matches,
            });
        }

        let decrements = build_rollup_decrements(&candidates);
        let mut deleted_cells = 0i64;
        let mut updated_rollups = 0i64;
        let mut deleted_rollups = 0i64;

        match self {
            Self::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                for c in &candidates {
                    let res = sqlx::query(
                        "DELETE FROM signal_cells WHERE source_id = $1 AND lat_idx = $2 AND lon_idx = $3 AND carrier = $4 AND period_month = $5",
                    )
                    .bind(&c.source_id)
                    .bind(c.lat_idx)
                    .bind(c.lon_idx)
                    .bind(&c.carrier)
                    .bind(&c.period_month)
                    .execute(&mut *tx)
                    .await?;
                    deleted_cells += res.rows_affected() as i64;
                }
                for ((zoom, src_id, r_lat, r_lon, carrier, pm), dec) in decrements {
                    let res = sqlx::query(
                        r#"
                        UPDATE signal_tile_rollups SET
                          sample_count = sample_count - $7,
                          reachable_count = GREATEST(reachable_count - $8, 0),
                          offline_count = GREATEST(offline_count - $9, 0),
                          level_sum = GREATEST(level_sum - $10, 0),
                          level_count = GREATEST(level_count - $11, 0),
                          dbm_sum = dbm_sum - $12,
                          dbm_count = GREATEST(dbm_count - $13, 0),
                          rtt_ms_sum = GREATEST(rtt_ms_sum - $14, 0),
                          rtt_count = GREATEST(rtt_count - $15, 0),
                          radio_5g_count = GREATEST(radio_5g_count - $16, 0),
                          radio_lte_count = GREATEST(radio_lte_count - $17, 0),
                          radio_ltem_count = GREATEST(radio_ltem_count - $18, 0),
                          radio_3g_count = GREATEST(radio_3g_count - $19, 0)
                        WHERE zoom = $1 AND source_id = $2 AND lat_idx = $3 AND lon_idx = $4 AND carrier = $5 AND period_month = $6
                        "#,
                    )
                    .bind(zoom)
                    .bind(&src_id)
                    .bind(r_lat)
                    .bind(r_lon)
                    .bind(&carrier)
                    .bind(&pm)
                    .bind(dec.sample_count)
                    .bind(dec.reachable_count)
                    .bind(dec.offline_count)
                    .bind(dec.level_sum)
                    .bind(dec.level_count)
                    .bind(dec.dbm_sum)
                    .bind(dec.dbm_count)
                    .bind(dec.rtt_ms_sum)
                    .bind(dec.rtt_count)
                    .bind(dec.radio_5g_count)
                    .bind(dec.radio_lte_count)
                    .bind(dec.radio_ltem_count)
                    .bind(dec.radio_3g_count)
                    .execute(&mut *tx)
                    .await?;
                    updated_rollups += res.rows_affected() as i64;
                }
                let del_r = sqlx::query("DELETE FROM signal_tile_rollups WHERE source_id = $1 AND sample_count <= 0")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                deleted_rollups += del_r.rows_affected() as i64;
                tx.commit().await?;
            }
            Self::Sqlite(pool) => {
                let mut tx = pool.begin().await?;
                for c in &candidates {
                    let res = sqlx::query(
                        "DELETE FROM signal_cells WHERE source_id = ? AND lat_idx = ? AND lon_idx = ? AND carrier = ? AND period_month = ?",
                    )
                    .bind(&c.source_id)
                    .bind(c.lat_idx)
                    .bind(c.lon_idx)
                    .bind(&c.carrier)
                    .bind(&c.period_month)
                    .execute(&mut *tx)
                    .await?;
                    deleted_cells += res.rows_affected() as i64;
                }
                for ((zoom, src_id, r_lat, r_lon, carrier, pm), dec) in decrements {
                    let res = sqlx::query(
                        r#"
                        UPDATE signal_tile_rollups SET
                          sample_count = sample_count - ?,
                          reachable_count = MAX(reachable_count - ?, 0),
                          offline_count = MAX(offline_count - ?, 0),
                          level_sum = MAX(level_sum - ?, 0),
                          level_count = MAX(level_count - ?, 0),
                          dbm_sum = dbm_sum - ?,
                          dbm_count = MAX(dbm_count - ?, 0),
                          rtt_ms_sum = MAX(rtt_ms_sum - ?, 0),
                          rtt_count = MAX(rtt_count - ?, 0),
                          radio_5g_count = MAX(radio_5g_count - ?, 0),
                          radio_lte_count = MAX(radio_lte_count - ?, 0),
                          radio_ltem_count = MAX(radio_ltem_count - ?, 0),
                          radio_3g_count = MAX(radio_3g_count - ?, 0)
                        WHERE zoom = ? AND source_id = ? AND lat_idx = ? AND lon_idx = ? AND carrier = ? AND period_month = ?
                        "#,
                    )
                    .bind(dec.sample_count)
                    .bind(dec.reachable_count)
                    .bind(dec.offline_count)
                    .bind(dec.level_sum)
                    .bind(dec.level_count)
                    .bind(dec.dbm_sum)
                    .bind(dec.dbm_count)
                    .bind(dec.rtt_ms_sum)
                    .bind(dec.rtt_count)
                    .bind(dec.radio_5g_count)
                    .bind(dec.radio_lte_count)
                    .bind(dec.radio_ltem_count)
                    .bind(dec.radio_3g_count)
                    .bind(zoom)
                    .bind(&src_id)
                    .bind(r_lat)
                    .bind(r_lon)
                    .bind(&carrier)
                    .bind(&pm)
                    .execute(&mut *tx)
                    .await?;
                    updated_rollups += res.rows_affected() as i64;
                }
                let del_r = sqlx::query("DELETE FROM signal_tile_rollups WHERE source_id = ? AND sample_count <= 0")
                    .bind(source_id)
                    .execute(&mut *tx)
                    .await?;
                deleted_rollups += del_r.rows_affected() as i64;
                tx.commit().await?;
            }
        }

        Ok(IsolatedPruneReport {
            dry_run,
            matched_cells,
            deleted_cells,
            updated_rollups,
            deleted_rollups,
            sample_matches,
        })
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
        period_from: Option<String>,
        period_to: Option<String>,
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
            period_from,
            period_to,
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
                      agg.last_observed_date,
                      agg.last_updated_at
                    FROM sources s
                    LEFT JOIN (
                      SELECT
                        source_id,
                        COUNT(*)::BIGINT AS cell_count,
                        COALESCE(SUM(cell_samples), 0)::BIGINT AS sample_count,
                        MAX(last_observed_date) AS last_observed_date,
                        MAX(last_updated_at) AS last_updated_at
                      FROM (
                        SELECT
                          source_id,
                          lat_idx,
                          lon_idx,
                          SUM(sample_count)::BIGINT AS cell_samples,
                          MAX(last_observed_date) AS last_observed_date,
                          MAX(updated_at) AS last_updated_at
                        FROM signal_cells
                        GROUP BY source_id, lat_idx, lon_idx
                      ) per_source_cell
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
                        last_updated_at: r.get("last_updated_at"),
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
                      agg.last_observed_date,
                      agg.last_updated_at
                    FROM sources s
                    LEFT JOIN (
                      SELECT
                        source_id,
                        COUNT(*) AS cell_count,
                        COALESCE(SUM(cell_samples), 0) AS sample_count,
                        MAX(last_observed_date) AS last_observed_date,
                        MAX(last_updated_at) AS last_updated_at
                      FROM (
                        SELECT
                          source_id,
                          lat_idx,
                          lon_idx,
                          SUM(sample_count) AS cell_samples,
                          MAX(last_observed_date) AS last_observed_date,
                          MAX(updated_at) AS last_updated_at
                        FROM signal_cells
                        GROUP BY source_id, lat_idx, lon_idx
                      ) per_source_cell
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
                        last_updated_at: r.get("last_updated_at"),
                    })
                    .collect())
            }
        }
    }

    pub async fn get_hub_stats(&self) -> Result<HubStats, StoreError> {
        self.get_hub_stats_for_period(None, None).await
    }

    pub async fn get_hub_stats_for_period(
        &self,
        period_from: Option<&str>,
        period_to: Option<&str>,
    ) -> Result<HubStats, StoreError> {
        let (
            total_cells,
            total_samples,
            smartphone_cells,
            smartphone_samples,
            ltem_cells,
            ltem_samples,
            last_observed_date,
            last_updated_at,
            by_carrier_rows,
            registered_sources,
            active_sources,
        ) = match self {
            Self::Postgres(pool) => {
                let mut cell_conds = vec!["c.source_id IN (SELECT id FROM sources WHERE status = 'active')".to_string()];
                let mut exists_conds = vec!["c.source_id = s.id".to_string()];
                let mut rollup_conds = vec!["c.zoom = 5".to_string(), "s.status = 'active'".to_string()];
                let mut idx = 1usize;
                if period_from.is_some() {
                    cell_conds.push(format!("c.period_month >= ${idx}"));
                    exists_conds.push(format!("c.period_month >= ${idx}"));
                    rollup_conds.push(format!("c.period_month >= ${idx}"));
                    idx += 1;
                }
                if period_to.is_some() {
                    cell_conds.push(format!("c.period_month <= ${idx}"));
                    exists_conds.push(format!("c.period_month <= ${idx}"));
                    rollup_conds.push(format!("c.period_month <= ${idx}"));
                }
                let cell_where_sql = cell_conds.join(" AND ");
                let exists_where_sql = exists_conds.join(" AND ");
                let rollup_where_sql = rollup_conds.join(" AND ");
                let agg_sql = format!(
                    r#"
                    WITH per_cell AS (
                      SELECT
                        c.lat_idx,
                        c.lon_idx,
                        COALESCE(SUM(c.sample_count), 0)::BIGINT AS cell_samples,
                        COALESCE(SUM(GREATEST(c.sample_count - c.radio_ltem_count, 0)), 0)::BIGINT AS cell_phone_samples,
                        COALESCE(SUM(c.radio_ltem_count), 0)::BIGINT AS cell_ltem_samples,
                        MAX(c.last_observed_date) AS last_observed_date,
                        MAX(c.updated_at) AS last_updated_at
                      FROM signal_cells c
                      WHERE {cell_where_sql}
                      GROUP BY c.lat_idx, c.lon_idx
                    )
                    SELECT
                      COUNT(*)::BIGINT AS total_cells,
                      COALESCE(SUM(cell_samples), 0)::BIGINT AS total_samples,
                      COUNT(*) FILTER (WHERE cell_phone_samples > 0)::BIGINT AS smartphone_cells,
                      COALESCE(SUM(cell_phone_samples), 0)::BIGINT AS smartphone_samples,
                      COUNT(*) FILTER (WHERE cell_ltem_samples > 0)::BIGINT AS ltem_cells,
                      COALESCE(SUM(cell_ltem_samples), 0)::BIGINT AS ltem_samples,
                      MAX(last_observed_date) AS last_observed_date,
                      MAX(last_updated_at) AS last_updated_at
                    FROM per_cell
                    "#
                );
                let mut q_agg = sqlx::query(&agg_sql);
                if let Some(f) = period_from {
                    q_agg = q_agg.bind(f);
                }
                if let Some(t) = period_to {
                    q_agg = q_agg.bind(t);
                }
                let agg = q_agg.fetch_one(pool).await?;
                let reg: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sources WHERE status = 'active'")
                    .fetch_one(pool)
                    .await?;
                let active_sql = format!(
                    r#"
                    SELECT COUNT(*)::BIGINT
                    FROM sources s
                    WHERE s.status = 'active'
                      AND EXISTS (SELECT 1 FROM signal_cells c WHERE {exists_where_sql})
                    "#
                );
                let mut q_active = sqlx::query_scalar::<_, i64>(&active_sql);
                if let Some(f) = period_from {
                    q_active = q_active.bind(f);
                }
                if let Some(t) = period_to {
                    q_active = q_active.bind(t);
                }
                let active_sources: i64 = q_active.fetch_one(pool).await?;
                let carrier_sql = format!(
                    r#"
                    SELECT c.carrier, COALESCE(SUM(c.sample_count), 0)::BIGINT AS cnt
                    FROM signal_tile_rollups c
                    JOIN sources s ON s.id = c.source_id
                    WHERE {rollup_where_sql}
                    GROUP BY c.carrier
                    ORDER BY cnt DESC, c.carrier ASC
                    "#
                );
                let mut q_car = sqlx::query(&carrier_sql);
                if let Some(f) = period_from {
                    q_car = q_car.bind(f);
                }
                if let Some(t) = period_to {
                    q_car = q_car.bind(t);
                }
                let carrier_rows = q_car.fetch_all(pool).await?;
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
                    agg.get::<Option<String>, _>("last_updated_at"),
                    list,
                    reg,
                    active_sources,
                )
            }
            Self::Sqlite(pool) => {
                let mut cell_conds = vec!["c.source_id IN (SELECT id FROM sources WHERE status = 'active')".to_string()];
                let mut exists_conds = vec!["c.source_id = s.id".to_string()];
                let mut rollup_conds = vec!["c.zoom = 5".to_string(), "s.status = 'active'".to_string()];
                if period_from.is_some() {
                    cell_conds.push("c.period_month >= ?".to_string());
                    exists_conds.push("c.period_month >= ?".to_string());
                    rollup_conds.push("c.period_month >= ?".to_string());
                }
                if period_to.is_some() {
                    cell_conds.push("c.period_month <= ?".to_string());
                    exists_conds.push("c.period_month <= ?".to_string());
                    rollup_conds.push("c.period_month <= ?".to_string());
                }
                let cell_where_sql = cell_conds.join(" AND ");
                let exists_where_sql = exists_conds.join(" AND ");
                let rollup_where_sql = rollup_conds.join(" AND ");
                let agg_sql = format!(
                    r#"
                    WITH per_cell AS (
                      SELECT
                        c.lat_idx,
                        c.lon_idx,
                        COALESCE(SUM(c.sample_count), 0) AS cell_samples,
                        COALESCE(SUM(CASE WHEN c.sample_count > c.radio_ltem_count THEN c.sample_count - c.radio_ltem_count ELSE 0 END), 0) AS cell_phone_samples,
                        COALESCE(SUM(c.radio_ltem_count), 0) AS cell_ltem_samples,
                        MAX(c.last_observed_date) AS last_observed_date,
                        MAX(c.updated_at) AS last_updated_at
                      FROM signal_cells c
                      WHERE {cell_where_sql}
                      GROUP BY c.lat_idx, c.lon_idx
                    )
                    SELECT
                      COUNT(*) AS total_cells,
                      COALESCE(SUM(cell_samples), 0) AS total_samples,
                      COALESCE(SUM(CASE WHEN cell_phone_samples > 0 THEN 1 ELSE 0 END), 0) AS smartphone_cells,
                      COALESCE(SUM(cell_phone_samples), 0) AS smartphone_samples,
                      COALESCE(SUM(CASE WHEN cell_ltem_samples > 0 THEN 1 ELSE 0 END), 0) AS ltem_cells,
                      COALESCE(SUM(cell_ltem_samples), 0) AS ltem_samples,
                      MAX(last_observed_date) AS last_observed_date,
                      MAX(last_updated_at) AS last_updated_at
                    FROM per_cell
                    "#
                );
                let mut q_agg = sqlx::query(&agg_sql);
                if let Some(f) = period_from {
                    q_agg = q_agg.bind(f);
                }
                if let Some(t) = period_to {
                    q_agg = q_agg.bind(t);
                }
                let agg = q_agg.fetch_one(pool).await?;
                let reg: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sources WHERE status = 'active'")
                    .fetch_one(pool)
                    .await?;
                let active_sql = format!(
                    r#"
                    SELECT COUNT(*)
                    FROM sources s
                    WHERE s.status = 'active'
                      AND EXISTS (SELECT 1 FROM signal_cells c WHERE {exists_where_sql})
                    "#
                );
                let mut q_active = sqlx::query_scalar::<_, i64>(&active_sql);
                if let Some(f) = period_from {
                    q_active = q_active.bind(f);
                }
                if let Some(t) = period_to {
                    q_active = q_active.bind(t);
                }
                let active_sources: i64 = q_active.fetch_one(pool).await?;
                let carrier_sql = format!(
                    r#"
                    SELECT c.carrier, COALESCE(SUM(c.sample_count), 0) AS cnt
                    FROM signal_tile_rollups c
                    JOIN sources s ON s.id = c.source_id
                    WHERE {rollup_where_sql}
                    GROUP BY c.carrier
                    ORDER BY cnt DESC, c.carrier ASC
                    "#
                );
                let mut q_car = sqlx::query(&carrier_sql);
                if let Some(f) = period_from {
                    q_car = q_car.bind(f);
                }
                if let Some(t) = period_to {
                    q_car = q_car.bind(t);
                }
                let carrier_rows = q_car.fetch_all(pool).await?;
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
                    agg.get::<Option<String>, _>("last_updated_at"),
                    list,
                    reg,
                    active_sources,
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
            last_updated_at,
        })
    }

    pub async fn list_auth_sources(&self) -> Result<Vec<SourceAuthRecord>, StoreError> {
        let sql = "SELECT id, kind, api_key_hash, status FROM sources WHERE api_key_hash IS NOT NULL";
        let rows = match self {
            Self::Postgres(pool) => {
                let r = sqlx::query(sql).fetch_all(pool).await?;
                r.into_iter()
                    .map(|row| SourceAuthRecord {
                        id: row.get("id"),
                        kind: row.get("kind"),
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
                        kind: row.get("kind"),
                        api_key_hash: row.get("api_key_hash"),
                        status: row.get("status"),
                    })
                    .collect()
            }
        };
        Ok(rows)
    }

    pub async fn recent_live_cells(
        &self,
        current_ym: &str,
        since_iso: &str,
        limit: i64,
    ) -> Result<Vec<RecentLiveCellRow>, StoreError> {
        let limit = limit.clamp(1, 10_000);
        match self {
            Self::Postgres(pool) => {
                let rows = sqlx::query(
                    r#"
                    SELECT
                      c.lat_idx, c.lon_idx,
                      c.sample_count, c.reachable_count, c.offline_count,
                      c.level_sum, c.level_count,
                      c.radio_5g_count, c.radio_lte_count, c.radio_ltem_count, c.radio_3g_count,
                      s.kind, c.updated_at
                    FROM signal_cells c
                    JOIN sources s ON s.id = c.source_id
                    WHERE s.status = 'active'
                      AND c.period_month = $1
                      AND c.updated_at >= $2
                    ORDER BY c.updated_at DESC
                    LIMIT $3
                    "#,
                )
                .bind(current_ym)
                .bind(since_iso)
                .bind(limit)
                .fetch_all(pool)
                .await?;
                Ok(rows
                    .into_iter()
                    .map(|r| RecentLiveCellRow {
                        lat_idx: r.get("lat_idx"),
                        lon_idx: r.get("lon_idx"),
                        sample_count: r.get("sample_count"),
                        reachable_count: r.get("reachable_count"),
                        offline_count: r.get("offline_count"),
                        level_sum: r.get("level_sum"),
                        level_count: r.get("level_count"),
                        radio_5g_count: r.get("radio_5g_count"),
                        radio_lte_count: r.get("radio_lte_count"),
                        radio_ltem_count: r.get("radio_ltem_count"),
                        radio_3g_count: r.get("radio_3g_count"),
                        source_kind: r.get("kind"),
                        updated_at: r.get("updated_at"),
                    })
                    .collect())
            }
            Self::Sqlite(pool) => {
                let rows = sqlx::query(
                    r#"
                    SELECT
                      c.lat_idx, c.lon_idx,
                      c.sample_count, c.reachable_count, c.offline_count,
                      c.level_sum, c.level_count,
                      c.radio_5g_count, c.radio_lte_count, c.radio_ltem_count, c.radio_3g_count,
                      s.kind, c.updated_at
                    FROM signal_cells c
                    JOIN sources s ON s.id = c.source_id
                    WHERE s.status = 'active'
                      AND c.period_month = ?
                      AND c.updated_at >= ?
                    ORDER BY c.updated_at DESC
                    LIMIT ?
                    "#,
                )
                .bind(current_ym)
                .bind(since_iso)
                .bind(limit)
                .fetch_all(pool)
                .await?;
                Ok(rows
                    .into_iter()
                    .map(|r| RecentLiveCellRow {
                        lat_idx: r.get("lat_idx"),
                        lon_idx: r.get("lon_idx"),
                        sample_count: r.get("sample_count"),
                        reachable_count: r.get("reachable_count"),
                        offline_count: r.get("offline_count"),
                        level_sum: r.get("level_sum"),
                        level_count: r.get("level_count"),
                        radio_5g_count: r.get("radio_5g_count"),
                        radio_lte_count: r.get("radio_lte_count"),
                        radio_ltem_count: r.get("radio_ltem_count"),
                        radio_3g_count: r.get("radio_3g_count"),
                        source_kind: r.get("kind"),
                        updated_at: r.get("updated_at"),
                    })
                    .collect())
            }
        }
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


pub(super) async fn seed_omb_issuers(store: &Store, seeds: &SeedConfig) -> Result<(), StoreError> {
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

    for issuer in &seeds.omb_issuers {
        let issuer_id = issuer.issuer_id.trim();
        let name = issuer.name.trim();
        let key_id: String = issuer.key_id.trim().chars().take(64).collect();
        let pub_b64 = issuer.public_key_b64.trim();
        if issuer_id.is_empty()
            || name.is_empty()
            || key_id.is_empty()
            || !is_valid_raw_x25519_key_b64(Some(pub_b64))
        {
            tracing::warn!(issuer_id, "skipping invalid OMB seed issuer entry");
            continue;
        }
        let enc_scheme = if issuer.enc_scheme.trim().is_empty() {
            OMB_ENC_SCHEME
        } else {
            issuer.enc_scheme.trim()
        };
        let status = if issuer.status.trim().is_empty() {
            "active"
        } else {
            issuer.status.trim()
        };
        let website_url = issuer
            .website_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let api_key_hash = issuer
            .api_key_hash
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        store
            .register_omb_issuer(
                issuer_id,
                name,
                website_url,
                &key_id,
                pub_b64,
                enc_scheme,
                api_key_hash,
                issuer.is_public_sandbox,
                status,
            )
            .await?;
    }
    Ok(())
}

pub(super) fn merge_signal_deltas(deltas: &[SignalCellDelta], divisor: Option<i32>) -> Vec<SignalCellDelta> {
    let mut map: std::collections::HashMap<(i32, i32, String, String), SignalCellDelta> =
        std::collections::HashMap::with_capacity(deltas.len());
    for d in deltas {
        let (lat_idx, lon_idx) = match divisor {
            Some(div) => (
                rollup_bucket_index(d.lat_idx, div),
                rollup_bucket_index(d.lon_idx, div),
            ),
            None => (d.lat_idx, d.lon_idx),
        };
        let key = (lat_idx, lon_idx, d.carrier.clone(), d.period_month.clone());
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

