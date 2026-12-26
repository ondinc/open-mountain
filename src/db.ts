import fs from 'node:fs';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';

export type SourceKind = 'app' | 'hut' | 'race' | 'municipality' | 'community' | 'federation';
export type SourceStatus = 'active' | 'paused';

export type DbOptions = {
  dbPath?: string;
  ibukiApiKeyHash?: string | null;
};

export function createDatabase(options: DbOptions = {}): DatabaseSync {
  const dbPath = options.dbPath ?? process.env.OMS_DB_PATH ?? '/data/oms.db';
  if (dbPath !== ':memory:') {
    fs.mkdirSync(path.dirname(dbPath), { recursive: true });
  }

  const db = new DatabaseSync(dbPath);
  if (dbPath !== ':memory:') {
    db.exec('PRAGMA journal_mode = WAL;');
    db.exec('PRAGMA synchronous = NORMAL;');
    db.exec('PRAGMA mmap_size = 67108864;');
  }
  db.exec('PRAGMA busy_timeout = 5000;');
  db.exec('PRAGMA temp_store = MEMORY;');
  db.exec('PRAGMA cache_size = -16000;');
  db.exec('PRAGMA foreign_keys = ON;');

  db.exec(`
    CREATE TABLE IF NOT EXISTS sources (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      kind TEXT NOT NULL,
      website_url TEXT,
      api_key_hash TEXT,
      status TEXT NOT NULL DEFAULT 'active',
      created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS signal_cells (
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
      radio_3g_count INTEGER NOT NULL DEFAULT 0,
      last_observed_date TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      PRIMARY KEY (source_id, lat_idx, lon_idx, carrier),
      FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE
    );

    CREATE INDEX IF NOT EXISTS signal_cells_grid_idx
      ON signal_cells (lat_idx, lon_idx);

    CREATE INDEX IF NOT EXISTS signal_cells_carrier_idx
      ON signal_cells (carrier, sample_count);

    CREATE INDEX IF NOT EXISTS signal_cells_source_idx
      ON signal_cells (source_id);

    CREATE TABLE IF NOT EXISTS partner_applications (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      org_name TEXT NOT NULL,
      kind TEXT NOT NULL,
      contact_email TEXT NOT NULL,
      website_url TEXT,
      feed_url TEXT,
      message TEXT,
      status TEXT NOT NULL DEFAULT 'pending',
      created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS federation_feeds (
      source_id TEXT PRIMARY KEY,
      feed_url TEXT NOT NULL,
      last_synced_at TEXT,
      last_status TEXT,
      last_cell_count INTEGER NOT NULL DEFAULT 0,
      FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE
    );
  `);

  const nowIso = new Date().toISOString();
  const seedSource = db.prepare(`
    INSERT OR IGNORE INTO sources (id, name, kind, website_url, api_key_hash, status, created_at)
    VALUES (?, ?, ?, ?, ?, 'active', ?)
  `);

  seedSource.run('community-spot', 'Community Spot Reports', 'community', null, null, nowIso);
  const ibukiHash = options.ibukiApiKeyHash ?? (process.env.OMS_IBUKI_API_KEY_HASH?.trim() || null);
  seedSource.run('ibuki', 'IBUKI', 'app', 'https://app.ibuki.run', ibukiHash, nowIso);

  if (ibukiHash) {
    db.prepare(`
      UPDATE sources SET api_key_hash = ? WHERE id = 'ibuki' AND (api_key_hash IS NULL OR api_key_hash = '')
    `).run(ibukiHash);
  }

  return db;
}
