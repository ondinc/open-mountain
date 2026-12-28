use std::collections::HashSet;

use chrono::Utc;
use sqlx::{PgPool, Row};

use crate::oms::{
    QueryFilters, RawCellRow, SignalCellDelta, ROLLUP_ZOOMS, SIGNAL_GRID_SCALE,
};

use super::{merge_signal_deltas, seed_omb_issuers, SeedConfig, Store, StoreError};

pub(super) async fn init_postgres(pool: &PgPool, seeds: &SeedConfig) -> Result<(), StoreError> {
    // Query catalog metadata first so restarts on an already-initialized DB
    // acquire zero DDL locks (ALTER TABLE ... ADD COLUMN IF NOT EXISTS still
    // takes ACCESS EXCLUSIVE in PostgreSQL even when the column already exists).
    let existing_tables: HashSet<String> = sqlx::query_scalar(
        "SELECT tablename FROM pg_tables WHERE schemaname = 'public'",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect();

    let tables = [
        (
            "sources",
            r#"CREATE TABLE IF NOT EXISTS sources (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            website_url TEXT,
            api_key_hash TEXT,
            status TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL
        )"#,
        ),
        (
            "signal_cells",
            r#"CREATE TABLE IF NOT EXISTS signal_cells (
            source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
            lat_idx INTEGER NOT NULL,
            lon_idx INTEGER NOT NULL,
            carrier TEXT NOT NULL,
            period_month TEXT NOT NULL DEFAULT '',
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
            PRIMARY KEY (source_id, lat_idx, lon_idx, carrier, period_month)
        )"#,
        ),
        (
            "signal_tile_rollups",
            r#"CREATE TABLE IF NOT EXISTS signal_tile_rollups (
            zoom INTEGER NOT NULL,
            source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
            lat_idx INTEGER NOT NULL,
            lon_idx INTEGER NOT NULL,
            carrier TEXT NOT NULL,
            period_month TEXT NOT NULL DEFAULT '',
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
            PRIMARY KEY (zoom, source_id, lat_idx, lon_idx, carrier, period_month)
        )"#,
        ),
        (
            "partner_applications",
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
        ),
        (
            "federation_feeds",
            r#"CREATE TABLE IF NOT EXISTS federation_feeds (
            source_id TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
            feed_url TEXT NOT NULL,
            last_synced_at TEXT,
            last_status TEXT,
            last_cell_count BIGINT NOT NULL DEFAULT 0
        )"#,
        ),
        (
            "omb_issuers",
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
        ),
        (
            "omb_sightings",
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
        ),
    ];
    for (table_name, create_sql) in tables {
        if !existing_tables.contains(table_name) {
            sqlx::query(create_sql).execute(pool).await?;
        }
    }

    // Fetch columns after CREATE TABLE so brand-new tables don't trigger redundant ALTER/UPDATE.
    let existing_cols: HashSet<(String, String)> = sqlx::query(
        "SELECT table_name, column_name FROM information_schema.columns \
         WHERE table_schema = 'public' AND table_name IN ('signal_cells', 'signal_tile_rollups')",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| (r.get::<String, _>("table_name"), r.get::<String, _>("column_name")))
    .collect();

    if !existing_cols.contains(&("signal_cells".to_string(), "radio_ltem_count".to_string())) {
        sqlx::query("ALTER TABLE signal_cells ADD COLUMN IF NOT EXISTS radio_ltem_count BIGINT NOT NULL DEFAULT 0")
            .execute(pool)
            .await?;
    }
    if !existing_cols.contains(&("signal_tile_rollups".to_string(), "radio_ltem_count".to_string())) {
        sqlx::query("ALTER TABLE signal_tile_rollups ADD COLUMN IF NOT EXISTS radio_ltem_count BIGINT NOT NULL DEFAULT 0")
            .execute(pool)
            .await?;
    }

    let mut cells_added_period = false;
    if !existing_cols.contains(&("signal_cells".to_string(), "period_month".to_string())) {
        sqlx::query("ALTER TABLE signal_cells ADD COLUMN IF NOT EXISTS period_month TEXT NOT NULL DEFAULT ''")
            .execute(pool)
            .await?;
        cells_added_period = true;
    }
    let mut rollups_added_period = false;
    if !existing_cols.contains(&("signal_tile_rollups".to_string(), "period_month".to_string())) {
        sqlx::query("ALTER TABLE signal_tile_rollups ADD COLUMN IF NOT EXISTS period_month TEXT NOT NULL DEFAULT ''")
            .execute(pool)
            .await?;
        rollups_added_period = true;
    }

    let cells_pk_has_period: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM pg_index i
           JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = ANY(i.indkey)
           WHERE i.indrelid = 'signal_cells'::regclass AND i.indisprimary AND a.attname = 'period_month'"#,
    )
    .fetch_one(pool)
    .await?;
    if cells_added_period || cells_pk_has_period == 0 {
        sqlx::query("UPDATE signal_cells SET period_month = SUBSTRING(last_observed_date FROM 1 FOR 7) WHERE period_month = ''")
            .execute(pool)
            .await?;
    }
    if cells_pk_has_period == 0 {
        tracing::info!("Upgrading signal_cells primary key to include period_month");
        sqlx::query(
            "ALTER TABLE signal_cells DROP CONSTRAINT IF EXISTS signal_cells_pkey, ADD PRIMARY KEY (source_id, lat_idx, lon_idx, carrier, period_month)",
        )
        .execute(pool)
        .await?;
    }

    let rollups_pk_has_period: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM pg_index i
           JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = ANY(i.indkey)
           WHERE i.indrelid = 'signal_tile_rollups'::regclass AND i.indisprimary AND a.attname = 'period_month'"#,
    )
    .fetch_one(pool)
    .await?;
    if rollups_added_period || rollups_pk_has_period == 0 {
        sqlx::query("UPDATE signal_tile_rollups SET period_month = SUBSTRING(last_observed_date FROM 1 FOR 7) WHERE period_month = ''")
            .execute(pool)
            .await?;
    }
    if rollups_pk_has_period == 0 {
        tracing::info!("Upgrading signal_tile_rollups primary key to include period_month");
        sqlx::query(
            "ALTER TABLE signal_tile_rollups DROP CONSTRAINT IF EXISTS signal_tile_rollups_pkey, ADD PRIMARY KEY (zoom, source_id, lat_idx, lon_idx, carrier, period_month)",
        )
        .execute(pool)
        .await?;
    }

    let existing_indexes: HashSet<String> = sqlx::query_scalar(
        "SELECT indexname FROM pg_indexes WHERE schemaname = 'public'",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect();

    let indexes = [
        (
            "signal_cells_grid_idx",
            "CREATE INDEX IF NOT EXISTS signal_cells_grid_idx ON signal_cells (lat_idx, lon_idx)",
        ),
        (
            "signal_cells_carrier_idx",
            "CREATE INDEX IF NOT EXISTS signal_cells_carrier_idx ON signal_cells (carrier, sample_count)",
        ),
        (
            "signal_cells_source_idx",
            "CREATE INDEX IF NOT EXISTS signal_cells_source_idx ON signal_cells (source_id)",
        ),
        (
            "signal_cells_grid_period_idx",
            "CREATE INDEX IF NOT EXISTS signal_cells_grid_period_idx ON signal_cells (lat_idx, lon_idx, period_month)",
        ),
        (
            "signal_cells_period_idx",
            "CREATE INDEX IF NOT EXISTS signal_cells_period_idx ON signal_cells (period_month)",
        ),
        (
            "signal_tile_rollups_grid_idx",
            "CREATE INDEX IF NOT EXISTS signal_tile_rollups_grid_idx ON signal_tile_rollups (zoom, lat_idx, lon_idx)",
        ),
        (
            "signal_tile_rollups_source_idx",
            "CREATE INDEX IF NOT EXISTS signal_tile_rollups_source_idx ON signal_tile_rollups (source_id)",
        ),
        (
            "signal_tile_rollups_grid_period_idx",
            "CREATE INDEX IF NOT EXISTS signal_tile_rollups_grid_period_idx ON signal_tile_rollups (zoom, lat_idx, lon_idx, period_month)",
        ),
        (
            "signal_tile_rollups_period_idx",
            "CREATE INDEX IF NOT EXISTS signal_tile_rollups_period_idx ON signal_tile_rollups (period_month)",
        ),
        (
            "omb_sightings_issuer_seq_idx",
            "CREATE INDEX IF NOT EXISTS omb_sightings_issuer_seq_idx ON omb_sightings (issuer_id, seq)",
        ),
        (
            "omb_sightings_expires_idx",
            "CREATE INDEX IF NOT EXISTS omb_sightings_expires_idx ON omb_sightings (expires_at)",
        ),
    ];
    for (idx_name, idx_sql) in indexes {
        if !existing_indexes.contains(idx_name) {
            sqlx::query(idx_sql).execute(pool).await?;
        }
    }

    let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    sqlx::query(
        "INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) VALUES ('community-spot', 'Community Spot Reports', 'community', NULL, NULL, 'active', $1) ON CONFLICT (id) DO NOTHING",
    )
    .bind(&now_iso)
    .execute(pool)
    .await?;
    for src in &seeds.sources {
        let id = src.id.trim();
        let name = src.name.trim();
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let kind = if src.kind.trim().is_empty() { "app" } else { src.kind.trim() };
        let status = if src.status.trim().is_empty() { "active" } else { src.status.trim() };
        let website_url = src.website_url.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let api_key_hash = src.api_key_hash.as_deref().map(str::trim).filter(|s| !s.is_empty());
        sqlx::query(
            "INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (id) DO UPDATE SET \
               name = EXCLUDED.name, \
               kind = EXCLUDED.kind, \
               website_url = COALESCE(EXCLUDED.website_url, sources.website_url), \
               api_key_hash = COALESCE(EXCLUDED.api_key_hash, sources.api_key_hash), \
               status = EXCLUDED.status",
        )
        .bind(id)
        .bind(name)
        .bind(kind)
        .bind(website_url)
        .bind(api_key_hash)
        .bind(status)
        .bind(&now_iso)
        .execute(pool)
        .await?;
    }

    let store = Store::Postgres(pool.clone());
    seed_omb_issuers(&store, seeds).await
}


pub(super) async fn pg_upsert_cell_deltas(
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


pub(super) async fn pg_upsert_cell_deltas_tx(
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
        let mut period_month = Vec::with_capacity(chunk.len());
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
            period_month.push(d.period_month.as_str());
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
              source_id, lat_idx, lon_idx, carrier, period_month,
              sample_count, reachable_count, offline_count,
              level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
              radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
              last_observed_date, updated_at
            )
            SELECT
              $1, u.lat_idx, u.lon_idx, u.carrier, u.period_month,
              u.sample_count, u.reachable_count, u.offline_count,
              u.level_sum, u.level_count, u.dbm_sum, u.dbm_count, u.rtt_ms_sum, u.rtt_count,
              u.radio_5g_count, u.radio_lte_count, u.radio_ltem_count, u.radio_3g_count,
              u.last_observed_date, $20
            FROM UNNEST(
              $2::int4[], $3::int4[], $4::text[], $5::text[],
              $6::int8[], $7::int8[], $8::int8[],
              $9::int8[], $10::int8[], $11::int8[], $12::int8[], $13::int8[], $14::int8[],
              $15::int8[], $16::int8[], $17::int8[], $18::int8[],
              $19::text[]
            ) AS u(
              lat_idx, lon_idx, carrier, period_month,
              sample_count, reachable_count, offline_count,
              level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
              radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
              last_observed_date
            )
            ON CONFLICT(source_id, lat_idx, lon_idx, carrier, period_month) DO UPDATE SET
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
        .bind(&period_month)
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
            let mut period_month = Vec::with_capacity(chunk.len());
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
                period_month.push(d.period_month.as_str());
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
                  zoom, source_id, lat_idx, lon_idx, carrier, period_month,
                  sample_count, reachable_count, offline_count,
                  level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
                  radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
                  last_observed_date, updated_at
                )
                SELECT
                  $1, $2, u.lat_idx, u.lon_idx, u.carrier, u.period_month,
                  u.sample_count, u.reachable_count, u.offline_count,
                  u.level_sum, u.level_count, u.dbm_sum, u.dbm_count, u.rtt_ms_sum, u.rtt_count,
                  u.radio_5g_count, u.radio_lte_count, u.radio_ltem_count, u.radio_3g_count,
                  u.last_observed_date, $21
                FROM UNNEST(
                  $3::int4[], $4::int4[], $5::text[], $6::text[],
                  $7::int8[], $8::int8[], $9::int8[],
                  $10::int8[], $11::int8[], $12::int8[], $13::int8[], $14::int8[], $15::int8[],
                  $16::int8[], $17::int8[], $18::int8[], $19::int8[],
                  $20::text[]
                ) AS u(
                  lat_idx, lon_idx, carrier, period_month,
                  sample_count, reachable_count, offline_count,
                  level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
                  radio_5g_count, radio_lte_count, radio_ltem_count, radio_3g_count,
                  last_observed_date
                )
                ON CONFLICT(zoom, source_id, lat_idx, lon_idx, carrier, period_month) DO UPDATE SET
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
            .bind(&period_month)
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


pub(super) async fn pg_query_signal_cells(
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
    if filters.period_from.is_some() {
        conds.push(format!("c.period_month >= ${idx}"));
        idx += 1;
    }
    if filters.period_to.is_some() {
        conds.push(format!("c.period_month <= ${idx}"));
        idx += 1;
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

    let mut having_conds: Vec<&str> = Vec::new();
    if filters.network == "ltem" {
        having_conds.push("SUM(c.radio_ltem_count) > 0");
    } else if filters.network == "smartphone" {
        having_conds.push("SUM(c.radio_ltem_count) < SUM(c.sample_count)");
    }
    match filters.radio.as_str() {
        "5g" => having_conds.push("SUM(c.radio_5g_count) > 0"),
        "lte" => having_conds.push("SUM(c.radio_lte_count) > 0"),
        "ltem" => having_conds.push("SUM(c.radio_ltem_count) > 0"),
        "3g" => having_conds.push("SUM(c.radio_3g_count) > 0"),
        _ => {}
    }
    let having_clause = if having_conds.is_empty() {
        String::new()
    } else {
        format!("HAVING {}", having_conds.join(" AND "))
    };

    let order_clause = if ordered {
        "ORDER BY MAX(c.last_observed_date) DESC, SUM(c.sample_count) DESC"
    } else {
        ""
    };
    let sql = format!(
        r#"
        SELECT
          c.source_id, c.lat_idx, c.lon_idx, c.carrier,
          SUM(c.sample_count)::BIGINT AS sample_count,
          SUM(c.reachable_count)::BIGINT AS reachable_count,
          SUM(c.offline_count)::BIGINT AS offline_count,
          SUM(c.level_sum)::BIGINT AS level_sum,
          SUM(c.level_count)::BIGINT AS level_count,
          SUM(c.dbm_sum)::BIGINT AS dbm_sum,
          SUM(c.dbm_count)::BIGINT AS dbm_count,
          SUM(c.rtt_ms_sum)::BIGINT AS rtt_ms_sum,
          SUM(c.rtt_count)::BIGINT AS rtt_count,
          SUM(c.radio_5g_count)::BIGINT AS radio_5g_count,
          SUM(c.radio_lte_count)::BIGINT AS radio_lte_count,
          SUM(c.radio_ltem_count)::BIGINT AS radio_ltem_count,
          SUM(c.radio_3g_count)::BIGINT AS radio_3g_count,
          MAX(c.last_observed_date) AS last_observed_date
        FROM {table} c
        JOIN sources s ON s.id = c.source_id
        WHERE {}
        GROUP BY c.source_id, c.lat_idx, c.lon_idx, c.carrier
        {having_clause}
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
    if let Some(pf) = &filters.period_from {
        q = q.bind(pf);
    }
    if let Some(pt) = &filters.period_to {
        q = q.bind(pt);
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

