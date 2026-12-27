use chrono::Utc;
use sqlx::{Row, SqlitePool};

use crate::oms::{
    rollup_bucket_index, QueryFilters, RawCellRow, SignalCellDelta, ROLLUP_ZOOMS,
    SIGNAL_GRID_SCALE,
};

use super::{seed_omb_issuers, SeedConfig, Store, StoreError};

pub(super) async fn init_sqlite(pool: &SqlitePool, seeds: &SeedConfig) -> Result<(), StoreError> {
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
             VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(id) DO UPDATE SET \
               name = excluded.name, \
               kind = excluded.kind, \
               website_url = COALESCE(excluded.website_url, sources.website_url), \
               api_key_hash = COALESCE(excluded.api_key_hash, sources.api_key_hash), \
               status = excluded.status",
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

    let store = Store::Sqlite(pool.clone());
    seed_omb_issuers(&store, seeds).await
}


pub(super) async fn sq_upsert_cell_deltas(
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


pub(super) async fn sq_upsert_cell_deltas_tx(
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


pub(super) async fn sq_query_signal_cells(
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
