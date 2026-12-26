import crypto from 'node:crypto';
import dns from 'node:dns/promises';
import net from 'node:net';
import type { DatabaseSync } from 'node:sqlite';

export const OMS_SPEC_VERSION = '0.1';
export const OMS_LICENSE = 'CC0-1.0';
export const SIGNAL_GRID_SCALE = 10000; // 0.0001° (~11m lat x ~9m lon around 35°N)
export const OMS_GRID_DEGREES = 1 / SIGNAL_GRID_SCALE;
export const DEFAULT_TRIM_RADIUS_M = 200;
export const DEFAULT_MAX_PER_CELL = 3;
export const MAX_SAMPLES_PER_REQUEST = 5000;
export const MAX_CELLS_PER_REQUEST = 10000;

export const OMS_DISCLAIMER_JA =
  '本データは実測値に基づく参考情報であり、特定地点・特定時刻での通信可否や安全を保証するものではありません。天候・植生・端末性能・基地局障害等により実際の通信状況は大きく変動します。登山・救助判断は公式情報および現場の安全確認を優先してください。';
export const OMS_DISCLAIMER_EN =
  'This dataset is aggregated from real-world measurements for reference only and does not guarantee connectivity or safety at any location or time. Actual cellular reception varies significantly with weather, foliage, device hardware, and carrier outages.';

export const KNOWN_CARRIERS = ['docomo', 'au', 'softbank', 'rakuten', 'unknown'] as const;
export type SignalCarrier = (typeof KNOWN_CARRIERS)[number];
export type SignalCarrierFilter = 'all' | SignalCarrier;
export type SignalRadioType = '5g' | 'lte' | '3g' | 'none' | 'unknown';
export type SignalQualityStatus = 'good' | 'weak' | 'offline';
export type SignalConfidence = 'low' | 'medium' | 'high';

export type SignalSampleInput = {
  lat: number;
  lon: number;
  timestampMs?: number | null;
  observedDate?: string | null;
  carrier?: string | null;
  reachable: boolean;
  radio?: string | null;
  dbm?: number | null;
  level?: number | null;
  rttMs?: number | null;
};

export type SignalCellDeltaInput = {
  latIdx: number;
  lonIdx: number;
  carrier: string;
  sampleCount: number;
  reachableCount: number;
  offlineCount?: number;
  levelSum?: number;
  levelCount?: number;
  dbmSum?: number;
  dbmCount?: number;
  rttMsSum?: number;
  rttCount?: number;
  radio5gCount?: number;
  radioLteCount?: number;
  radio3gCount?: number;
  lastObservedDate?: string | null;
  lastObservedAt?: string | null;
};

export type SignalCellDelta = {
  latIdx: number;
  lonIdx: number;
  carrier: SignalCarrier;
  sampleCount: number;
  reachableCount: number;
  offlineCount: number;
  levelSum: number;
  levelCount: number;
  dbmSum: number;
  dbmCount: number;
  rttMsSum: number;
  rttCount: number;
  radio5gCount: number;
  radioLteCount: number;
  radio3gCount: number;
  lastObservedDate: string;
};

export type CarrierBreakdownItem = {
  carrier: SignalCarrier;
  status: SignalQualityStatus;
  sampleCount: number;
  reachableRate: number;
  avgDbm: number | null;
  avgLevel: number | null;
  avgRttMs: number | null;
  dominantRadio: SignalRadioType;
};

export type OmsFeatureProperties = {
  id: string;
  latIdx: number;
  lonIdx: number;
  carrier: SignalCarrierFilter;
  status: SignalQualityStatus;
  confidence: SignalConfidence;
  sampleCount: number;
  reachableRate: number;
  avgDbm: number | null;
  avgLevel: number | null;
  avgRttMs: number | null;
  dominantRadio: SignalRadioType;
  lastObservedDate: string;
  sourceCount: number;
  carrierBreakdown: CarrierBreakdownItem[];
};

export type OmsGeoJson = {
  type: 'FeatureCollection';
  specVersion: string;
  license: string;
  generatedAt: string;
  disclaimer: string;
  gridDegrees: number;
  minSamples: number;
  summary: {
    totalCells: number;
    totalSamples: number;
    byCarrier: Record<SignalCarrier, number>;
    activeSources: number;
    lastObservedDate: string | null;
  };
  features: Array<{
    type: 'Feature';
    geometry: {
      type: 'Point';
      coordinates: [number, number];
    };
    properties: OmsFeatureProperties;
  }>;
};

export type QueryFilters = {
  carrier?: string | null;
  bbox?: string | null;
  minSamples?: number | null;
  source?: string | null;
  limit?: number | null;
};

export type ContributorSummary = {
  id: string;
  name: string;
  kind: string;
  websiteUrl: string | null;
  cellCount: number;
  sampleCount: number;
  lastObservedDate: string | null;
};

export function sha256Hex(value: string): string {
  return crypto.createHash('sha256').update(value, 'utf8').digest('hex');
}

export function timingSafeEqualHex(a: string, b: string): boolean {
  if (!a || !b || a.length !== b.length) return false;
  const bufA = Buffer.from(a, 'utf8');
  const bufB = Buffer.from(b, 'utf8');
  if (bufA.length !== bufB.length) return false;
  return crypto.timingSafeEqual(bufA, bufB);
}

export function generateApiKey(prefix = 'oms_'): string {
  return `${prefix}${crypto.randomBytes(24).toString('base64url')}`;
}

export function haversineMeters(lat1: number, lon1: number, lat2: number, lon2: number): number {
  const R = 6371000;
  const toRad = (deg: number) => (deg * Math.PI) / 180;
  const dLat = toRad(lat2 - lat1);
  const dLon = toRad(lon2 - lon1);
  const a =
    Math.sin(dLat / 2) ** 2 +
    Math.cos(toRad(lat1)) * Math.cos(toRad(lat2)) * Math.sin(dLon / 2) ** 2;
  return 2 * R * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
}

export function normalizeCarrier(raw: unknown): SignalCarrier {
  if (typeof raw !== 'string') return 'unknown';
  const s = raw.trim().toLowerCase().replace(/[\s_-]+/g, '');
  if (!s) return 'unknown';
  if (s === '44010') return 'docomo';
  if (s === '44011') return 'rakuten';
  if (s === '44020' || s === '44021') return 'softbank';
  if (s === '44050' || s === '44051' || s === '44052' || s === '44053' || s === '44054') {
    return 'au';
  }
  if (
    s.includes('docomo') ||
    s.includes('ntt') ||
    s.includes('ahamo') ||
    s.includes('iijmio') ||
    s.includes('ocn') ||
    s.includes('ドコモ')
  ) {
    return 'docomo';
  }
  if (s === 'au' || s.includes('kddi') || s.includes('povo') || s.includes('uq')) {
    return 'au';
  }
  if (
    s.includes('softbank') ||
    s.includes('ymobile') ||
    s.includes('y!mobile') ||
    s.includes('linemo') ||
    s.includes('ソフトバンク') ||
    s.includes('ワイモバイル')
  ) {
    return 'softbank';
  }
  if (s.includes('rakuten') || s.includes('楽天')) {
    return 'rakuten';
  }
  return 'unknown';
}

export function normalizeCarrierFilter(raw: unknown): SignalCarrierFilter {
  if (typeof raw !== 'string') return 'all';
  const s = raw.trim().toLowerCase();
  if (!s || s === 'all') return 'all';
  return normalizeCarrier(s);
}

export function normalizeRadio(raw: unknown): SignalRadioType {
  if (typeof raw !== 'string') return 'unknown';
  const s = raw.trim().toLowerCase();
  if (s === '5g' || s === 'nr') return '5g';
  if (s === 'lte' || s === '4g') return 'lte';
  if (s === '3g' || s === 'wcdma' || s === 'umts' || s === 'hspa') return '3g';
  if (s === 'none' || s === 'offline') return 'none';
  return 'unknown';
}

export function normalizeSourceId(raw: unknown): string | null {
  if (typeof raw !== 'string') return null;
  const s = raw.trim().toLowerCase();
  if (!/^[a-z0-9][a-z0-9-]{1,47}$/.test(s)) return null;
  return s;
}

export function coerceUtcDate(rawDate?: string | null, timestampMs?: number | null): string {
  if (typeof rawDate === 'string' && /^\d{4}-\d{2}-\d{2}/.test(rawDate.trim())) {
    return rawDate.trim().slice(0, 10);
  }
  if (typeof timestampMs === 'number' && Number.isFinite(timestampMs) && timestampMs > 0) {
    return new Date(timestampMs).toISOString().slice(0, 10);
  }
  return new Date().toISOString().slice(0, 10);
}

export function quantizeGrid(lat: number, lon: number): { latIdx: number; lonIdx: number } {
  return {
    latIdx: Math.round(lat * SIGNAL_GRID_SCALE),
    lonIdx: Math.round(lon * SIGNAL_GRID_SCALE),
  };
}

export function gridCellCenter(latIdx: number, lonIdx: number): [number, number] {
  return [
    Math.round((lonIdx / SIGNAL_GRID_SCALE) * 1e6) / 1e6,
    Math.round((latIdx / SIGNAL_GRID_SCALE) * 1e6) / 1e6,
  ];
}

export function classifyStatus(params: {
  reachableRate: number;
  avgDbm: number | null;
  avgLevel: number | null;
  avgRttMs: number | null;
}): SignalQualityStatus {
  if (params.reachableRate < 0.35) return 'offline';
  if (params.reachableRate < 0.75) return 'weak';
  if (params.avgDbm !== null && params.avgDbm < -108) return 'weak';
  if (params.avgLevel !== null && params.avgLevel < 1.5) return 'weak';
  if (params.avgRttMs !== null && params.avgRttMs > 1800) return 'weak';
  return 'good';
}

export function classifyConfidence(sampleCount: number): SignalConfidence {
  if (sampleCount >= 10) return 'high';
  if (sampleCount >= 3) return 'medium';
  return 'low';
}

function pickDominantRadio(counts: {
  r5g: number;
  rlte: number;
  r3g: number;
  offline: number;
  total: number;
}): SignalRadioType {
  if (counts.total > 0 && counts.offline / counts.total > 0.65) return 'none';
  if (counts.r5g === 0 && counts.rlte === 0 && counts.r3g === 0) return 'unknown';
  if (counts.r5g >= counts.rlte && counts.r5g >= counts.r3g) return '5g';
  if (counts.rlte >= counts.r3g) return 'lte';
  return '3g';
}

function isValidCoord(lat: number, lon: number): boolean {
  return (
    Number.isFinite(lat) &&
    Number.isFinite(lon) &&
    lat >= -90 &&
    lat <= 90 &&
    lon >= -180 &&
    lon <= 180
  );
}

function toSafeInt(value: unknown, min: number, max: number): number | null {
  if (typeof value !== 'number' || !Number.isFinite(value)) return null;
  const rounded = Math.round(value);
  if (rounded < min || rounded > max) return null;
  return rounded;
}

export function aggregateRawSamples(
  rawSamples: SignalSampleInput[],
  options: { trimRadiusM?: number; maxPerCell?: number } = {},
): { deltas: SignalCellDelta[]; acceptedSamples: number; trimmedSamples: number } {
  const trimRadiusM = options.trimRadiusM ?? DEFAULT_TRIM_RADIUS_M;
  const maxPerCell = options.maxPerCell ?? DEFAULT_MAX_PER_CELL;
  const valid = rawSamples
    .slice(0, MAX_SAMPLES_PER_REQUEST)
    .filter((s) => s && isValidCoord(s.lat, s.lon) && typeof s.reachable === 'boolean');

  if (valid.length === 0) {
    return { deltas: [], acceptedSamples: 0, trimmedSamples: 0 };
  }

  const start = trimRadiusM > 0 && valid.length >= 2 ? valid[0] : null;
  const end = trimRadiusM > 0 && valid.length >= 2 ? valid[valid.length - 1] : null;

  const map = new Map<string, SignalCellDelta>();
  let acceptedSamples = 0;
  let trimmedSamples = 0;

  for (const s of valid) {
    if (start && haversineMeters(start.lat, start.lon, s.lat, s.lon) < trimRadiusM) {
      trimmedSamples += 1;
      continue;
    }
    if (end && haversineMeters(end.lat, end.lon, s.lat, s.lon) < trimRadiusM) {
      trimmedSamples += 1;
      continue;
    }

    const { latIdx, lonIdx } = quantizeGrid(s.lat, s.lon);
    const carrier = normalizeCarrier(s.carrier);
    const key = `${latIdx}:${lonIdx}:${carrier}`;
    const existing = map.get(key);
    if (existing && existing.sampleCount >= maxPerCell) {
      continue;
    }

    const dateStr = coerceUtcDate(s.observedDate, s.timestampMs);
    const delta: SignalCellDelta = existing ?? {
      latIdx,
      lonIdx,
      carrier,
      sampleCount: 0,
      reachableCount: 0,
      offlineCount: 0,
      levelSum: 0,
      levelCount: 0,
      dbmSum: 0,
      dbmCount: 0,
      rttMsSum: 0,
      rttCount: 0,
      radio5gCount: 0,
      radioLteCount: 0,
      radio3gCount: 0,
      lastObservedDate: dateStr,
    };

    delta.sampleCount += 1;
    if (s.reachable) {
      delta.reachableCount += 1;
    } else {
      delta.offlineCount += 1;
    }
    const dbm = toSafeInt(s.dbm, -140, -44);
    if (dbm !== null) {
      delta.dbmSum += dbm;
      delta.dbmCount += 1;
    }
    const level = toSafeInt(s.level, 0, 4);
    if (level !== null) {
      delta.levelSum += level;
      delta.levelCount += 1;
    }
    const rtt = toSafeInt(s.rttMs, 0, 60000);
    if (rtt !== null) {
      delta.rttMsSum += rtt;
      delta.rttCount += 1;
    }
    const radio = normalizeRadio(s.radio);
    if (radio === '5g') delta.radio5gCount += 1;
    else if (radio === 'lte') delta.radioLteCount += 1;
    else if (radio === '3g') delta.radio3gCount += 1;

    if (dateStr > delta.lastObservedDate) {
      delta.lastObservedDate = dateStr;
    }

    map.set(key, delta);
    acceptedSamples += 1;
  }

  return { deltas: Array.from(map.values()), acceptedSamples, trimmedSamples };
}

export function validateCellDeltas(rawCells: unknown[]): SignalCellDelta[] {
  const out: SignalCellDelta[] = [];
  for (const item of rawCells.slice(0, MAX_CELLS_PER_REQUEST)) {
    if (!item || typeof item !== 'object') continue;
    const c = item as SignalCellDeltaInput;
    const latIdx = toSafeInt(c.latIdx, -90 * SIGNAL_GRID_SCALE, 90 * SIGNAL_GRID_SCALE);
    const lonIdx = toSafeInt(c.lonIdx, -180 * SIGNAL_GRID_SCALE, 180 * SIGNAL_GRID_SCALE);
    const sampleCount = toSafeInt(c.sampleCount, 1, 1000000);
    if (latIdx === null || lonIdx === null || sampleCount === null) continue;

    const reachableCount = toSafeInt(c.reachableCount, 0, sampleCount) ?? 0;
    const offlineCount =
      typeof c.offlineCount === 'number'
        ? toSafeInt(c.offlineCount, 0, sampleCount) ?? Math.max(0, sampleCount - reachableCount)
        : Math.max(0, sampleCount - reachableCount);

    const levelCount = toSafeInt(c.levelCount ?? 0, 0, sampleCount) ?? 0;
    const levelSum = levelCount > 0 ? toSafeInt(c.levelSum ?? 0, 0, levelCount * 4) ?? 0 : 0;
    const dbmCount = toSafeInt(c.dbmCount ?? 0, 0, sampleCount) ?? 0;
    const dbmSum =
      dbmCount > 0 ? toSafeInt(c.dbmSum ?? 0, dbmCount * -140, dbmCount * -44) ?? 0 : 0;
    const rttCount = toSafeInt(c.rttCount ?? 0, 0, sampleCount) ?? 0;
    const rttMsSum = rttCount > 0 ? toSafeInt(c.rttMsSum ?? 0, 0, rttCount * 60000) ?? 0 : 0;

    out.push({
      latIdx,
      lonIdx,
      carrier: normalizeCarrier(c.carrier),
      sampleCount,
      reachableCount,
      offlineCount,
      levelSum,
      levelCount,
      dbmSum,
      dbmCount,
      rttMsSum,
      rttCount,
      radio5gCount: toSafeInt(c.radio5gCount ?? 0, 0, sampleCount) ?? 0,
      radioLteCount: toSafeInt(c.radioLteCount ?? 0, 0, sampleCount) ?? 0,
      radio3gCount: toSafeInt(c.radio3gCount ?? 0, 0, sampleCount) ?? 0,
      lastObservedDate: coerceUtcDate(c.lastObservedDate ?? c.lastObservedAt ?? null),
    });
  }
  return out;
}

export function upsertCellDeltas(
  db: DatabaseSync,
  sourceId: string,
  deltas: SignalCellDelta[],
): number {
  if (deltas.length === 0) return 0;
  const nowIso = new Date().toISOString();
  const stmt = db.prepare(`
    INSERT INTO signal_cells (
      source_id, lat_idx, lon_idx, carrier,
      sample_count, reachable_count, offline_count,
      level_sum, level_count, dbm_sum, dbm_count, rtt_ms_sum, rtt_count,
      radio_5g_count, radio_lte_count, radio_3g_count,
      last_observed_date, updated_at
    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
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
      radio_3g_count = radio_3g_count + excluded.radio_3g_count,
      last_observed_date = CASE
        WHEN excluded.last_observed_date > last_observed_date THEN excluded.last_observed_date
        ELSE last_observed_date
      END,
      updated_at = excluded.updated_at
  `);

  db.exec('BEGIN');
  try {
    for (const d of deltas) {
      stmt.run(
        sourceId,
        d.latIdx,
        d.lonIdx,
        d.carrier,
        d.sampleCount,
        d.reachableCount,
        d.offlineCount,
        d.levelSum,
        d.levelCount,
        d.dbmSum,
        d.dbmCount,
        d.rttMsSum,
        d.rttCount,
        d.radio5gCount,
        d.radioLteCount,
        d.radio3gCount,
        d.lastObservedDate,
        nowIso,
      );
    }
    db.exec('COMMIT');
  } catch (err) {
    db.exec('ROLLBACK');
    throw err;
  }
  return deltas.length;
}

export function replaceSourceCells(
  db: DatabaseSync,
  sourceId: string,
  deltas: SignalCellDelta[],
): number {
  db.exec('BEGIN');
  try {
    db.prepare('DELETE FROM signal_cells WHERE source_id = ?').run(sourceId);
    db.exec('COMMIT');
  } catch (err) {
    db.exec('ROLLBACK');
    throw err;
  }
  return upsertCellDeltas(db, sourceId, deltas);
}

type RawCellRow = {
  source_id: string;
  lat_idx: number;
  lon_idx: number;
  carrier: string;
  sample_count: number;
  reachable_count: number;
  offline_count: number;
  level_sum: number;
  level_count: number;
  dbm_sum: number;
  dbm_count: number;
  rtt_ms_sum: number;
  rtt_count: number;
  radio_5g_count: number;
  radio_lte_count: number;
  radio_3g_count: number;
  last_observed_date: string;
};

type AccBucket = {
  sampleCount: number;
  reachableCount: number;
  offlineCount: number;
  levelSum: number;
  levelCount: number;
  dbmSum: number;
  dbmCount: number;
  rttMsSum: number;
  rttCount: number;
  r5g: number;
  rlte: number;
  r3g: number;
  lastObservedDate: string;
  sources: Set<string>;
};

function makeEmptyBucket(dateStr: string): AccBucket {
  return {
    sampleCount: 0,
    reachableCount: 0,
    offlineCount: 0,
    levelSum: 0,
    levelCount: 0,
    dbmSum: 0,
    dbmCount: 0,
    rttMsSum: 0,
    rttCount: 0,
    r5g: 0,
    rlte: 0,
    r3g: 0,
    lastObservedDate: dateStr,
    sources: new Set(),
  };
}

function addRowToBucket(b: AccBucket, r: RawCellRow): void {
  b.sampleCount += r.sample_count;
  b.reachableCount += r.reachable_count;
  b.offlineCount += r.offline_count;
  b.levelSum += r.level_sum;
  b.levelCount += r.level_count;
  b.dbmSum += r.dbm_sum;
  b.dbmCount += r.dbm_count;
  b.rttMsSum += r.rtt_ms_sum;
  b.rttCount += r.rtt_count;
  b.r5g += r.radio_5g_count;
  b.rlte += r.radio_lte_count;
  b.r3g += r.radio_3g_count;
  if (r.last_observed_date > b.lastObservedDate) {
    b.lastObservedDate = r.last_observed_date;
  }
  b.sources.add(r.source_id);
}

function finalizeBucket(b: AccBucket) {
  const reachableRate =
    b.sampleCount > 0 ? Math.round((b.reachableCount / b.sampleCount) * 100) / 100 : 0;
  const avgDbm = b.dbmCount > 0 ? Math.round(b.dbmSum / b.dbmCount) : null;
  const avgLevel = b.levelCount > 0 ? Math.round((b.levelSum / b.levelCount) * 10) / 10 : null;
  const avgRttMs = b.rttCount > 0 ? Math.round(b.rttMsSum / b.rttCount) : null;
  const status = classifyStatus({ reachableRate, avgDbm, avgLevel, avgRttMs });
  const dominantRadio = pickDominantRadio({
    r5g: b.r5g,
    rlte: b.rlte,
    r3g: b.r3g,
    offline: b.offlineCount,
    total: b.sampleCount,
  });
  return { reachableRate, avgDbm, avgLevel, avgRttMs, status, dominantRadio };
}

function parseBbox(raw?: string | null): [number, number, number, number] | null {
  if (!raw) return null;
  const parts = raw.split(',').map((s) => Number(s.trim()));
  if (parts.length !== 4 || parts.some((n) => !Number.isFinite(n))) return null;
  const [minLon, minLat, maxLon, maxLat] = parts as [number, number, number, number];
  if (minLat < -90 || maxLat > 90 || minLon < -180 || maxLon > 180) return null;
  if (minLat > maxLat || minLon > maxLon) return null;
  return [minLon, minLat, maxLon, maxLat];
}

export function queryAggregatedGeoJson(db: DatabaseSync, filters: QueryFilters = {}): OmsGeoJson {
  const carrierFilter = normalizeCarrierFilter(filters.carrier);
  const minSamples = Math.max(1, Math.min(1000, Math.round(filters.minSamples ?? 1) || 1));
  const limit = Math.max(1, Math.min(50000, Math.round(filters.limit ?? 10000) || 10000));
  const bbox = parseBbox(filters.bbox);
  const sourceFilter = normalizeSourceId(filters.source);

  const conditions: string[] = ["s.status = 'active'"];
  const args: (string | number)[] = [];

  if (carrierFilter !== 'all') {
    conditions.push('c.carrier = ?');
    args.push(carrierFilter);
  }
  if (sourceFilter) {
    conditions.push('c.source_id = ?');
    args.push(sourceFilter);
  }
  if (bbox) {
    const [minLon, minLat, maxLon, maxLat] = bbox;
    conditions.push('c.lat_idx >= ? AND c.lat_idx <= ? AND c.lon_idx >= ? AND c.lon_idx <= ?');
    args.push(
      Math.floor(minLat * SIGNAL_GRID_SCALE),
      Math.ceil(maxLat * SIGNAL_GRID_SCALE),
      Math.floor(minLon * SIGNAL_GRID_SCALE),
      Math.ceil(maxLon * SIGNAL_GRID_SCALE),
    );
  }

  const sql = `
    SELECT
      c.source_id, c.lat_idx, c.lon_idx, c.carrier,
      c.sample_count, c.reachable_count, c.offline_count,
      c.level_sum, c.level_count, c.dbm_sum, c.dbm_count, c.rtt_ms_sum, c.rtt_count,
      c.radio_5g_count, c.radio_lte_count, c.radio_3g_count,
      c.last_observed_date
    FROM signal_cells c
    JOIN sources s ON s.id = c.source_id
    WHERE ${conditions.join(' AND ')}
    ORDER BY c.last_observed_date DESC, c.sample_count DESC
    LIMIT ?
  `;
  args.push(limit);

  const rows = db.prepare(sql).all(...args) as unknown as RawCellRow[];

  const cellMap = new Map<
    string,
    { latIdx: number; lonIdx: number; total: AccBucket; byCarrier: Map<SignalCarrier, AccBucket> }
  >();

  for (const r of rows) {
    const key = `${r.lat_idx}:${r.lon_idx}`;
    const carrier = normalizeCarrier(r.carrier);
    let entry = cellMap.get(key);
    if (!entry) {
      entry = {
        latIdx: r.lat_idx,
        lonIdx: r.lon_idx,
        total: makeEmptyBucket(r.last_observed_date),
        byCarrier: new Map(),
      };
      cellMap.set(key, entry);
    }
    addRowToBucket(entry.total, r);
    let cb = entry.byCarrier.get(carrier);
    if (!cb) {
      cb = makeEmptyBucket(r.last_observed_date);
      entry.byCarrier.set(carrier, cb);
    }
    addRowToBucket(cb, r);
  }

  const byCarrierSummary: Record<SignalCarrier, number> = {
    docomo: 0,
    au: 0,
    softbank: 0,
    rakuten: 0,
    unknown: 0,
  };
  let totalSamples = 0;
  let lastObservedDate: string | null = null;
  const activeSourceSet = new Set<string>();
  const features: OmsGeoJson['features'] = [];

  for (const entry of cellMap.values()) {
    if (entry.total.sampleCount < minSamples) continue;

    const metrics = finalizeBucket(entry.total);
    const carrierBreakdown: CarrierBreakdownItem[] = [];
    for (const [carrier, cb] of entry.byCarrier.entries()) {
      const m = finalizeBucket(cb);
      byCarrierSummary[carrier] += cb.sampleCount;
      carrierBreakdown.push({
        carrier,
        status: m.status,
        sampleCount: cb.sampleCount,
        reachableRate: m.reachableRate,
        avgDbm: m.avgDbm,
        avgLevel: m.avgLevel,
        avgRttMs: m.avgRttMs,
        dominantRadio: m.dominantRadio,
      });
    }
    carrierBreakdown.sort((a, b) => b.sampleCount - a.sampleCount);

    for (const srcId of entry.total.sources) activeSourceSet.add(srcId);
    totalSamples += entry.total.sampleCount;
    if (!lastObservedDate || entry.total.lastObservedDate > lastObservedDate) {
      lastObservedDate = entry.total.lastObservedDate;
    }

    features.push({
      type: 'Feature',
      geometry: {
        type: 'Point',
        coordinates: gridCellCenter(entry.latIdx, entry.lonIdx),
      },
      properties: {
        id: `oms:${entry.latIdx}:${entry.lonIdx}`,
        latIdx: entry.latIdx,
        lonIdx: entry.lonIdx,
        carrier: carrierFilter,
        status: metrics.status,
        confidence: classifyConfidence(entry.total.sampleCount),
        sampleCount: entry.total.sampleCount,
        reachableRate: metrics.reachableRate,
        avgDbm: metrics.avgDbm,
        avgLevel: metrics.avgLevel,
        avgRttMs: metrics.avgRttMs,
        dominantRadio: metrics.dominantRadio,
        lastObservedDate: entry.total.lastObservedDate,
        sourceCount: entry.total.sources.size,
        carrierBreakdown,
      },
    });
  }

  return {
    type: 'FeatureCollection',
    specVersion: OMS_SPEC_VERSION,
    license: OMS_LICENSE,
    generatedAt: new Date().toISOString(),
    disclaimer: OMS_DISCLAIMER_JA,
    gridDegrees: OMS_GRID_DEGREES,
    minSamples,
    summary: {
      totalCells: features.length,
      totalSamples,
      byCarrier: byCarrierSummary,
      activeSources: activeSourceSet.size,
      lastObservedDate,
    },
    features,
  };
}

export function queryAggregatedNdjson(db: DatabaseSync, filters: QueryFilters = {}): string {
  const geojson = queryAggregatedGeoJson(db, filters);
  if (geojson.features.length === 0) return '';
  return geojson.features
    .map((f) =>
      JSON.stringify({
        lon: f.geometry.coordinates[0],
        lat: f.geometry.coordinates[1],
        ...f.properties,
      }),
    )
    .join('\n');
}

export function listContributors(db: DatabaseSync): ContributorSummary[] {
  const rows = db
    .prepare(`
      SELECT
        s.id,
        s.name,
        s.kind,
        s.website_url,
        COUNT(DISTINCT (c.lat_idx || ':' || c.lon_idx)) AS cell_count,
        COALESCE(SUM(c.sample_count), 0) AS sample_count,
        MAX(c.last_observed_date) AS last_observed_date
      FROM sources s
      LEFT JOIN signal_cells c ON c.source_id = s.id
      WHERE s.status = 'active'
      GROUP BY s.id
      ORDER BY sample_count DESC, s.created_at ASC
    `)
    .all() as unknown as Array<{
    id: string;
    name: string;
    kind: string;
    website_url: string | null;
    cell_count: number;
    sample_count: number;
    last_observed_date: string | null;
  }>;

  return rows.map((r) => ({
    id: r.id,
    name: r.name,
    kind: r.kind,
    websiteUrl: r.website_url,
    cellCount: Number(r.cell_count ?? 0),
    sampleCount: Number(r.sample_count ?? 0),
    lastObservedDate: r.last_observed_date,
  }));
}

export function getHubStats(db: DatabaseSync) {
  const geo = queryAggregatedGeoJson(db, { limit: 50000 });
  const contributors = listContributors(db);
  return {
    specVersion: OMS_SPEC_VERSION,
    license: OMS_LICENSE,
    gridDegrees: OMS_GRID_DEGREES,
    totalCells: geo.summary.totalCells,
    totalSamples: geo.summary.totalSamples,
    byCarrier: geo.summary.byCarrier,
    activeSources: contributors.filter((c) => c.sampleCount > 0).length,
    registeredSources: contributors.length,
    lastObservedDate: geo.summary.lastObservedDate,
  };
}

function isPrivateOrDisallowedIp(ip: string): boolean {
  if (net.isIPv4(ip)) {
    const parts = ip.split('.').map(Number);
    const [a = 0, b = 0] = parts;
    if (a === 10 || a === 127 || a === 0) return true;
    if (a === 169 && b === 254) return true;
    if (a === 172 && b >= 16 && b <= 31) return true;
    if (a === 192 && b === 168) return true;
    if (a === 100 && b >= 64 && b <= 127) return true;
    if (a >= 224) return true;
    return false;
  }
  if (net.isIPv6(ip)) {
    const low = ip.toLowerCase();
    if (low === '::1' || low === '::') return true;
    if (low.startsWith('fc') || low.startsWith('fd') || low.startsWith('fe80:')) return true;
    if (low.startsWith('::ffff:')) {
      return isPrivateOrDisallowedIp(low.slice(7));
    }
    return false;
  }
  return true;
}

export async function assertSafeFederationUrl(rawUrl: string): Promise<URL> {
  let parsed: URL;
  try {
    parsed = new URL(rawUrl);
  } catch {
    throw new Error('Invalid federation feed URL');
  }
  if (parsed.protocol !== 'https:') {
    throw new Error('Federation feed URL must use https://');
  }
  const host = parsed.hostname.toLowerCase();
  if (!host || host === 'localhost' || host.endsWith('.local') || host.endsWith('.internal')) {
    throw new Error('Federation feed host is not allowed');
  }
  if (net.isIP(host)) {
    if (isPrivateOrDisallowedIp(host)) {
      throw new Error('Federation feed IP is not allowed');
    }
    return parsed;
  }
  const resolved = await dns.lookup(host, { all: true });
  if (resolved.length === 0) {
    throw new Error('Could not resolve federation feed host');
  }
  for (const addr of resolved) {
    if (isPrivateOrDisallowedIp(addr.address)) {
      throw new Error('Federation feed resolves to a disallowed private IP');
    }
  }
  return parsed;
}

function featurePropsToDeltas(props: Record<string, unknown>, coords?: [number, number]): SignalCellDelta[] {
  const latIdx =
    typeof props.latIdx === 'number'
      ? Math.round(props.latIdx)
      : coords
        ? Math.round(coords[1] * SIGNAL_GRID_SCALE)
        : null;
  const lonIdx =
    typeof props.lonIdx === 'number'
      ? Math.round(props.lonIdx)
      : coords
        ? Math.round(coords[0] * SIGNAL_GRID_SCALE)
        : null;
  if (latIdx === null || lonIdx === null) return [];

  const dateStr = coerceUtcDate(
    typeof props.lastObservedDate === 'string'
      ? props.lastObservedDate
      : typeof props.lastObservedAt === 'string'
        ? props.lastObservedAt
        : null,
  );

  const breakdown = Array.isArray(props.carrierBreakdown) ? props.carrierBreakdown : null;
  if (breakdown && breakdown.length > 0) {
    const out: SignalCellDelta[] = [];
    for (const rawItem of breakdown) {
      if (!rawItem || typeof rawItem !== 'object') continue;
      const b = rawItem as Record<string, unknown>;
      const count = toSafeInt(b.sampleCount, 1, 1000000);
      if (!count) continue;
      const rate = typeof b.reachableRate === 'number' ? Math.max(0, Math.min(1, b.reachableRate)) : 0;
      const reachableCount = Math.round(count * rate);
      const avgDbm = toSafeInt(b.avgDbm, -140, -44);
      const avgLevel = typeof b.avgLevel === 'number' && Number.isFinite(b.avgLevel) && b.avgLevel >= 0 && b.avgLevel <= 4
        ? b.avgLevel
        : null;
      const avgRtt = toSafeInt(b.avgRttMs, 0, 60000);
      const domRadio = normalizeRadio(b.dominantRadio);
      out.push({
        latIdx,
        lonIdx,
        carrier: normalizeCarrier(b.carrier),
        sampleCount: count,
        reachableCount,
        offlineCount: Math.max(0, count - reachableCount),
        levelSum: avgLevel !== null ? Math.round(avgLevel * count) : 0,
        levelCount: avgLevel !== null ? count : 0,
        dbmSum: avgDbm !== null ? avgDbm * count : 0,
        dbmCount: avgDbm !== null ? count : 0,
        rttMsSum: avgRtt !== null ? avgRtt * count : 0,
        rttCount: avgRtt !== null ? count : 0,
        radio5gCount: domRadio === '5g' ? count : 0,
        radioLteCount: domRadio === 'lte' ? count : 0,
        radio3gCount: domRadio === '3g' ? count : 0,
        lastObservedDate: dateStr,
      });
    }
    if (out.length > 0) return out;
  }

  const count = toSafeInt(props.sampleCount, 1, 1000000);
  if (!count) return [];
  const rate = typeof props.reachableRate === 'number' ? Math.max(0, Math.min(1, props.reachableRate)) : 0;
  const reachableCount = Math.round(count * rate);
  const avgDbm = toSafeInt(props.avgDbm, -140, -44);
  const avgLevel = typeof props.avgLevel === 'number' && Number.isFinite(props.avgLevel) && props.avgLevel >= 0 && props.avgLevel <= 4
    ? props.avgLevel
    : null;
  const avgRtt = toSafeInt(props.avgRttMs, 0, 60000);
  const domRadio = normalizeRadio(props.dominantRadio);
  return [
    {
      latIdx,
      lonIdx,
      carrier: normalizeCarrier(props.carrier),
      sampleCount: count,
      reachableCount,
      offlineCount: Math.max(0, count - reachableCount),
      levelSum: avgLevel !== null ? Math.round(avgLevel * count) : 0,
      levelCount: avgLevel !== null ? count : 0,
      dbmSum: avgDbm !== null ? avgDbm * count : 0,
      dbmCount: avgDbm !== null ? count : 0,
      rttMsSum: avgRtt !== null ? avgRtt * count : 0,
      rttCount: avgRtt !== null ? count : 0,
      radio5gCount: domRadio === '5g' ? count : 0,
      radioLteCount: domRadio === 'lte' ? count : 0,
      radio3gCount: domRadio === '3g' ? count : 0,
      lastObservedDate: dateStr,
    },
  ];
}

export async function syncFederationFeed(
  db: DatabaseSync,
  sourceId: string,
  feedUrl: string,
  fetchImpl: typeof fetch = fetch,
): Promise<{ syncedCells: number; status: string }> {
  const safeUrl = await assertSafeFederationUrl(feedUrl);
  const res = await fetchImpl(safeUrl.toString(), {
    method: 'GET',
    headers: { Accept: 'application/geo+json, application/json, application/x-ndjson, text/plain' },
    signal: AbortSignal.timeout(15000),
    redirect: 'error',
  });
  if (!res.ok) {
    throw new Error(`Feed returned HTTP ${res.status}`);
  }
  const text = await res.text();
  const deltas: SignalCellDelta[] = [];

  if (text.trimStart().startsWith('{')) {
    const json = JSON.parse(text) as { type?: string; features?: Array<{ geometry?: { coordinates?: [number, number] }; properties?: Record<string, unknown> }> };
    if (json.type === 'FeatureCollection' && Array.isArray(json.features)) {
      for (const f of json.features.slice(0, MAX_CELLS_PER_REQUEST)) {
        if (f?.properties) {
          deltas.push(...featurePropsToDeltas(f.properties, f.geometry?.coordinates));
        }
      }
    }
  } else {
    for (const line of text.split(/\r?\n/).slice(0, MAX_CELLS_PER_REQUEST)) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      const obj = JSON.parse(trimmed) as Record<string, unknown>;
      const coords =
        typeof obj.lon === 'number' && typeof obj.lat === 'number'
          ? ([obj.lon, obj.lat] as [number, number])
          : undefined;
      deltas.push(...featurePropsToDeltas(obj, coords));
    }
  }

  const syncedCells = replaceSourceCells(db, sourceId, deltas);
  const nowIso = new Date().toISOString();
  db.prepare(`
    INSERT INTO federation_feeds (source_id, feed_url, last_synced_at, last_status, last_cell_count)
    VALUES (?, ?, ?, 'ok', ?)
    ON CONFLICT(source_id) DO UPDATE SET
      feed_url = excluded.feed_url,
      last_synced_at = excluded.last_synced_at,
      last_status = 'ok',
      last_cell_count = excluded.last_cell_count
  `).run(sourceId, safeUrl.toString(), nowIso, syncedCells);

  return { syncedCells, status: 'ok' };
}
