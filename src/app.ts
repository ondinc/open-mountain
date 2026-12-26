import type { DatabaseSync } from 'node:sqlite';
import { Hono } from 'hono';
import { SnapshotCache, clientAcceptsGzip, etagMatches } from './cache.js';
import {
  OMS_LICENSE,
  OMS_SPEC_VERSION,
  aggregateRawSamples,
  assertSafeFederationUrl,
  generateApiKey,
  getHubStats,
  listContributors,
  normalizeCarrier,
  normalizeRadio,
  normalizeSourceId,
  queryAggregatedGeoJson,
  queryAggregatedNdjson,
  sha256Hex,
  syncFederationFeed,
  timingSafeEqualHex,
  upsertCellDeltas,
  validateCellDeltas,
  type SignalSampleInput,
} from './oms.js';
import {
  OMB_DEFAULT_TTL_HOURS,
  OMB_ENC_SCHEME,
  OMB_SANDBOX_ISSUER_ID,
  OMB_SPEC_VERSION,
  getOmbIssuerRecord,
  getOmbStats,
  ingestOmbSightings,
  listPublicIssuers,
  normalizeIssuerId,
  pullOmbSightings,
  registerOmbIssuer,
  type OmbSightingInput,
} from './omb.js';
import { UPDATES, renderUpdatesRss } from './updates.js';
import {
  renderBeaconPage,
  renderBeaconSpecPage,
  renderHomePage,
  renderSignalHubPage,
  renderSignalSpecPage,
  renderUpdatesPage,
  type Locale,
} from './views.js';

export type AppConfig = {
  db: DatabaseSync;
  adminToken?: string | null;
  publicBaseUrl?: string | null;
  githubRepoUrl?: string | null;
  spotRateLimitPerMin?: number;
  applyRateLimitPerMin?: number;
  ombSandboxRateLimitPerMin?: number;
  fetchImpl?: typeof fetch;
};

type RateBucket = { count: number; resetAt: number };

function createMemoryRateLimiter(limit: number, windowMs: number) {
  const buckets = new Map<string, RateBucket>();
  return (key: string): boolean => {
    const now = Date.now();
    // Periodically prune expired entries so memory stays bounded
    if (buckets.size > 5000) {
      for (const [k, v] of buckets.entries()) {
        if (v.resetAt <= now) buckets.delete(k);
      }
    }
    const existing = buckets.get(key);
    if (!existing || existing.resetAt <= now) {
      buckets.set(key, { count: 1, resetAt: now + windowMs });
      return true;
    }
    if (existing.count >= limit) return false;
    existing.count += 1;
    return true;
  };
}

function extractClientKey(headers: Headers): string {
  const forwarded = headers.get('x-forwarded-for');
  if (forwarded) return forwarded.split(',')[0]?.trim() || 'unknown';
  return headers.get('cf-connecting-ip')?.trim() || headers.get('x-real-ip')?.trim() || 'local';
}

function extractBearer(headers: Headers): string | null {
  const auth = headers.get('authorization');
  if (auth && auth.toLowerCase().startsWith('bearer ')) {
    const token = auth.slice(7).trim();
    if (token) return token;
  }
  const alt = headers.get('x-oms-contributor-key')?.trim();
  return alt || null;
}

function resolveLocale(langParam: string | undefined): Locale {
  return langParam?.toLowerCase() === 'en' ? 'en' : 'ja';
}

function resolveBaseUrl(reqUrl: string, headers: Headers, configured?: string | null): string {
  if (configured?.trim()) return configured.trim().replace(/\/+$/, '');
  const fwdHost = headers.get('x-forwarded-host')?.split(',')[0]?.trim();
  const host = fwdHost || headers.get('host')?.trim();
  if (host) {
    const proto = headers.get('x-forwarded-proto')?.split(',')[0]?.trim() || 'https';
    return `${proto}://${host}`.replace(/\/+$/, '');
  }
  return new URL(reqUrl).origin.replace(/\/+$/, '');
}

const VALID_KINDS = new Set(['app', 'hut', 'race', 'municipality', 'community', 'federation']);

function applyOpenDataHeaders(c: { header: (k: string, v: string) => void }): void {
  c.header('Access-Control-Allow-Origin', '*');
  c.header('Access-Control-Allow-Methods', 'GET, OPTIONS');
  c.header('Access-Control-Allow-Headers', 'Content-Type');
  c.header('X-OMS-Spec-Version', OMS_SPEC_VERSION);
  c.header('X-OMS-License', OMS_LICENSE);
}

export function createApp(config: AppConfig): Hono {
  const { db } = config;
  const adminToken = config.adminToken ?? process.env.OMS_ADMIN_TOKEN ?? null;
  const githubRepoUrl =
    config.githubRepoUrl?.trim() ||
    process.env.GITHUB_REPO_URL?.trim() ||
    'https://github.com/ondinc/open-mountain';

  const checkSpotLimit = createMemoryRateLimiter(config.spotRateLimitPerMin ?? 10, 60_000);
  const checkApplyLimit = createMemoryRateLimiter(config.applyRateLimitPerMin ?? 5, 60_000);
  const checkOmbSandboxLimit = createMemoryRateLimiter(
    config.ombSandboxRateLimitPerMin ?? 20,
    60_000,
  );
  const responseCache = new SnapshotCache({ maxEntries: 128, ttlMs: 60_000 });

  function sendCached(
    reqHeaders: Headers,
    cacheKey: string,
    contentType: string,
    buildBody: () => string,
    options?: { cacheControl?: string; contentDisposition?: string },
  ): Response {
    const cacheControl =
      options?.cacheControl ?? 'public, max-age=60, s-maxage=300, stale-while-revalidate=600';
    let entry = responseCache.get(cacheKey);
    const hit = entry !== null;
    if (!entry) {
      entry = responseCache.set(cacheKey, buildBody(), contentType);
    }

    const baseHeaders: Record<string, string> = {
      'Access-Control-Allow-Origin': '*',
      'Access-Control-Allow-Methods': 'GET, OPTIONS',
      'Access-Control-Allow-Headers': 'Content-Type, If-None-Match',
      'Access-Control-Expose-Headers': 'ETag, X-OMS-Spec-Version, X-OMS-License, X-OMS-Cache',
      'X-OMS-Spec-Version': OMS_SPEC_VERSION,
      'X-OMS-License': OMS_LICENSE,
      'X-OMS-Cache': hit ? 'HIT' : 'MISS',
      'Cache-Control': cacheControl,
      ETag: entry.etag,
      Vary: 'Accept-Encoding',
    };
    if (options?.contentDisposition) {
      baseHeaders['Content-Disposition'] = options.contentDisposition;
    }

    if (etagMatches(reqHeaders, entry.etag)) {
      return new Response(null, { status: 304, headers: baseHeaders });
    }

    if (clientAcceptsGzip(reqHeaders)) {
      baseHeaders['Content-Type'] = entry.contentType;
      baseHeaders['Content-Encoding'] = 'gzip';
      return new Response(new Uint8Array(entry.gzip), { status: 200, headers: baseHeaders });
    }

    baseHeaders['Content-Type'] = entry.contentType;
    return new Response(new Uint8Array(entry.body), { status: 200, headers: baseHeaders });
  }

  const app = new Hono();

  app.use('/api/v1/*', async (c, next) => {
    await next();
    c.header('X-OMS-Spec-Version', OMS_SPEC_VERSION);
    c.header('X-OMS-License', OMS_LICENSE);
  });

  app.get('/healthz', (c) =>
    c.json({ ok: true, service: 'open-mountain-hub', specVersion: OMS_SPEC_VERSION }),
  );

  // --- Public HTML Portal ---
  app.get('/', (c) => {
    const locale = resolveLocale(c.req.query('lang'));
    const baseUrl = resolveBaseUrl(c.req.url, c.req.raw.headers, config.publicBaseUrl);
    const stats = getHubStats(db);
    return c.html(renderHomePage({ locale, baseUrl, githubRepoUrl, stats }));
  });

  app.get('/signal', (c) => {
    const locale = resolveLocale(c.req.query('lang'));
    const baseUrl = resolveBaseUrl(c.req.url, c.req.raw.headers, config.publicBaseUrl);
    const stats = getHubStats(db);
    const contributors = listContributors(db);
    return c.html(renderSignalHubPage({ locale, baseUrl, githubRepoUrl, stats, contributors }));
  });

  app.get('/signal/spec', (c) => {
    const locale = resolveLocale(c.req.query('lang'));
    const baseUrl = resolveBaseUrl(c.req.url, c.req.raw.headers, config.publicBaseUrl);
    return c.html(renderSignalSpecPage({ locale, baseUrl, githubRepoUrl }));
  });

  app.get('/beacon', (c) => {
    const locale = resolveLocale(c.req.query('lang'));
    const baseUrl = resolveBaseUrl(c.req.url, c.req.raw.headers, config.publicBaseUrl);
    const ombStats = getOmbStats(db);
    const ombIssuers = listPublicIssuers(db);
    return c.html(renderBeaconPage({ locale, baseUrl, githubRepoUrl, ombStats, ombIssuers }));
  });

  app.get('/beacon/spec', (c) => {
    const locale = resolveLocale(c.req.query('lang'));
    const baseUrl = resolveBaseUrl(c.req.url, c.req.raw.headers, config.publicBaseUrl);
    return c.html(renderBeaconSpecPage({ locale, baseUrl, githubRepoUrl }));
  });

  app.get('/updates', (c) => {
    const locale = resolveLocale(c.req.query('lang'));
    const baseUrl = resolveBaseUrl(c.req.url, c.req.raw.headers, config.publicBaseUrl);
    return c.html(renderUpdatesPage({ locale, baseUrl, githubRepoUrl }));
  });

  app.get('/feed.xml', (c) => {
    const baseUrl = resolveBaseUrl(c.req.url, c.req.raw.headers, config.publicBaseUrl);
    c.header('Content-Type', 'application/rss+xml; charset=utf-8');
    c.header('Cache-Control', 'public, max-age=300, s-maxage=900');
    return c.body(renderUpdatesRss(baseUrl));
  });

  // --- Public Open Data APIs (CC0-1.0, CORS *) ---
  app.options('/api/v1/signal.geojson', (c) => {
    applyOpenDataHeaders(c);
    return c.body(null, 204);
  });
  app.options('/api/v1/signal.ndjson', (c) => {
    applyOpenDataHeaders(c);
    return c.body(null, 204);
  });
  app.options('/api/v1/stats', (c) => {
    applyOpenDataHeaders(c);
    return c.body(null, 204);
  });
  app.options('/api/v1/contributors', (c) => {
    applyOpenDataHeaders(c);
    return c.body(null, 204);
  });

  app.get('/api/v1/signal.geojson', (c) => {
    const carrier = c.req.query('carrier') ?? 'all';
    const bbox = c.req.query('bbox') ?? '';
    const minSamples = Number(c.req.query('minSamples') ?? 1);
    const source = c.req.query('source') ?? '';
    const limit = Number(c.req.query('limit') ?? 10000);
    const key = `geojson:${carrier}:${bbox}:${minSamples}:${source}:${limit}`;
    return sendCached(
      c.req.raw.headers,
      key,
      'application/geo+json; charset=utf-8',
      () => JSON.stringify(queryAggregatedGeoJson(db, { carrier, bbox, minSamples, source, limit })),
      {
        contentDisposition:
          c.req.query('download') === '1'
            ? 'attachment; filename="open-mountain-signal.geojson"'
            : undefined,
      },
    );
  });

  app.get('/api/v1/signal.ndjson', (c) => {
    const carrier = c.req.query('carrier') ?? 'all';
    const bbox = c.req.query('bbox') ?? '';
    const minSamples = Number(c.req.query('minSamples') ?? 1);
    const source = c.req.query('source') ?? '';
    const limit = Number(c.req.query('limit') ?? 10000);
    const key = `ndjson:${carrier}:${bbox}:${minSamples}:${source}:${limit}`;
    return sendCached(
      c.req.raw.headers,
      key,
      'application/x-ndjson; charset=utf-8',
      () => {
        const body = queryAggregatedNdjson(db, { carrier, bbox, minSamples, source, limit });
        return body ? `${body}\n` : '';
      },
      {
        contentDisposition:
          c.req.query('download') === '1'
            ? 'attachment; filename="open-mountain-signal.ndjson"'
            : undefined,
      },
    );
  });

  app.get('/api/v1/stats', (c) =>
    sendCached(c.req.raw.headers, 'stats', 'application/json; charset=utf-8', () => JSON.stringify(getHubStats(db)), {
      cacheControl: 'public, max-age=30, s-maxage=120, stale-while-revalidate=300',
    }),
  );

  app.get('/api/v1/contributors', (c) =>
    sendCached(
      c.req.raw.headers,
      'contributors',
      'application/json; charset=utf-8',
      () =>
        JSON.stringify({
          specVersion: OMS_SPEC_VERSION,
          license: OMS_LICENSE,
          contributors: listContributors(db),
        }),
      { cacheControl: 'public, max-age=30, s-maxage=120, stale-while-revalidate=300' },
    ),
  );

  app.options('/api/v1/updates', (c) => {
    applyOpenDataHeaders(c);
    return c.body(null, 204);
  });

  app.get('/api/v1/updates', (c) => {
    applyOpenDataHeaders(c);
    c.header('Cache-Control', 'public, max-age=300, s-maxage=900');
    return c.json({
      specVersion: OMS_SPEC_VERSION,
      license: OMS_LICENSE,
      updates: UPDATES,
    });
  });

  // --- Contributor Push Ingest API ---
  app.post('/api/v1/signal/ingest', async (c) => {
    const key = extractBearer(c.req.raw.headers);
    if (!key) {
      return c.json({ error: 'Missing contributor API key' }, 401);
    }
    const presentedHash = sha256Hex(key);
    const activeSources = db
      .prepare('SELECT id, api_key_hash, status FROM sources WHERE api_key_hash IS NOT NULL')
      .all() as unknown as Array<{ id: string; api_key_hash: string; status: string }>;

    const matched = activeSources.find((s) => timingSafeEqualHex(s.api_key_hash, presentedHash));
    if (!matched) {
      return c.json({ error: 'Invalid contributor API key' }, 401);
    }
    if (matched.status !== 'active') {
      return c.json({ error: 'Contributor source is currently paused' }, 403);
    }

    let body: { samples?: unknown; cells?: unknown };
    try {
      body = (await c.req.json()) as { samples?: unknown; cells?: unknown };
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }

    let acceptedSamples = 0;
    let trimmedSamples = 0;
    let updatedCells = 0;

    if (Array.isArray(body.samples) && body.samples.length > 0) {
      const agg = aggregateRawSamples(body.samples as SignalSampleInput[]);
      acceptedSamples += agg.acceptedSamples;
      trimmedSamples += agg.trimmedSamples;
      updatedCells += upsertCellDeltas(db, matched.id, agg.deltas);
    }

    if (Array.isArray(body.cells) && body.cells.length > 0) {
      const deltas = validateCellDeltas(body.cells);
      acceptedSamples += deltas.reduce((sum, d) => sum + d.sampleCount, 0);
      updatedCells += upsertCellDeltas(db, matched.id, deltas);
    }

    if (updatedCells === 0 && acceptedSamples === 0) {
      return c.json({ error: 'No valid samples or cells provided' }, 400);
    }

    responseCache.invalidateAll();

    return c.json({
      ok: true,
      sourceId: matched.id,
      acceptedSamples,
      trimmedSamples,
      updatedCells,
    });
  });

  // --- Public Rate-Limited Spot Report ---
  app.post('/api/v1/signal/spot-report', async (c) => {
    const clientKey = extractClientKey(c.req.raw.headers);
    if (!checkSpotLimit(clientKey)) {
      return c.json({ error: 'Too many spot reports. Please wait a minute.' }, 429);
    }

    let body: {
      lat?: number;
      lon?: number;
      carrier?: string;
      status?: string;
      radio?: string;
    };
    try {
      body = (await c.req.json()) as typeof body;
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }

    const lat = Number(body.lat);
    const lon = Number(body.lon);
    if (!Number.isFinite(lat) || !Number.isFinite(lon) || lat < -90 || lat > 90 || lon < -180 || lon > 180) {
      return c.json({ error: 'Valid latitude and longitude are required' }, 400);
    }
    const status = typeof body.status === 'string' ? body.status.toLowerCase() : '';
    if (status !== 'good' && status !== 'weak' && status !== 'offline') {
      return c.json({ error: 'Status must be good, weak, or offline' }, 400);
    }

    const carrier = normalizeCarrier(body.carrier);
    const reachable = status !== 'offline';
    const level = status === 'good' ? 4 : status === 'weak' ? 1 : 0;
    const radio = status === 'offline' ? 'none' : normalizeRadio(body.radio);

    const { deltas } = aggregateRawSamples(
      [{ lat, lon, carrier, reachable, level, radio }],
      { trimRadiusM: 0, maxPerCell: 1 },
    );
    const updatedCells = upsertCellDeltas(db, 'community-spot', deltas);
    responseCache.invalidateAll();

    return c.json({
      ok: true,
      sourceId: 'community-spot',
      updatedCells,
      cellId: deltas[0] ? `oms:${deltas[0].latIdx}:${deltas[0].lonIdx}` : null,
    });
  });

  // --- Partner / Federation Application ---
  app.post('/api/v1/contributors/apply', async (c) => {
    const clientKey = extractClientKey(c.req.raw.headers);
    if (!checkApplyLimit(clientKey)) {
      return c.json({ error: 'Too many submissions. Please try again later.' }, 429);
    }

    let body: {
      orgName?: string;
      kind?: string;
      contactEmail?: string;
      websiteUrl?: string;
      feedUrl?: string;
      message?: string;
    };
    try {
      body = (await c.req.json()) as typeof body;
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }

    const orgName = (body.orgName ?? '').trim().slice(0, 120);
    const contactEmail = (body.contactEmail ?? '').trim().slice(0, 160);
    const kind = VALID_KINDS.has((body.kind ?? '').trim().toLowerCase())
      ? (body.kind ?? '').trim().toLowerCase()
      : 'app';
    const websiteUrl = (body.websiteUrl ?? '').trim().slice(0, 240) || null;
    const feedUrl = (body.feedUrl ?? '').trim().slice(0, 300) || null;
    const message = (body.message ?? '').trim().slice(0, 1500) || null;

    if (!orgName || !contactEmail || !contactEmail.includes('@')) {
      return c.json({ error: 'Organization name and valid contact email are required' }, 400);
    }
    if (websiteUrl && !/^https?:\/\//i.test(websiteUrl)) {
      return c.json({ error: 'Website URL must start with http:// or https://' }, 400);
    }
    if (feedUrl && !/^https:\/\//i.test(feedUrl)) {
      return c.json({ error: 'Federation feed URL must start with https://' }, 400);
    }

    const result = db
      .prepare(`
        INSERT INTO partner_applications (org_name, kind, contact_email, website_url, feed_url, message, status, created_at)
        VALUES (?, ?, ?, ?, ?, ?, 'pending', ?)
      `)
      .run(orgName, kind, contactEmail, websiteUrl, feedUrl, message, new Date().toISOString());

    return c.json({ ok: true, id: Number(result.lastInsertRowid) }, 201);
  });

  // --- Open Mountain Beacon (OMB) v0.1 Blind Post Office APIs ---
  app.options('/api/v1/omb/issuers', (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('Access-Control-Allow-Methods', 'GET, OPTIONS');
    c.header('Access-Control-Allow-Headers', 'Content-Type, If-None-Match');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    return c.body(null, 204);
  });
  app.options('/api/v1/omb/stats', (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('Access-Control-Allow-Methods', 'GET, OPTIONS');
    c.header('Access-Control-Allow-Headers', 'Content-Type');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    return c.body(null, 204);
  });
  app.options('/api/v1/omb/sightings', (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('Access-Control-Allow-Methods', 'POST, OPTIONS');
    c.header('Access-Control-Allow-Headers', 'Content-Type, Authorization');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    return c.body(null, 204);
  });
  app.options('/api/v1/omb/issuers/:issuerId/sightings', (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('Access-Control-Allow-Methods', 'GET, OPTIONS');
    c.header('Access-Control-Allow-Headers', 'Content-Type, Authorization');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    return c.body(null, 204);
  });

  app.get('/api/v1/omb/issuers', (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('Cache-Control', 'public, max-age=300, s-maxage=600');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    return c.json({
      specVersion: OMB_SPEC_VERSION,
      encScheme: OMB_ENC_SCHEME,
      ttlHours: OMB_DEFAULT_TTL_HOURS,
      issuers: listPublicIssuers(db),
    });
  });

  app.get('/api/v1/omb/stats', (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('Cache-Control', 'public, max-age=30, s-maxage=60');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    return c.json(getOmbStats(db));
  });

  app.post('/api/v1/omb/sightings', async (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    const token = extractBearer(c.req.raw.headers);

    let reporterSourceId = 'sandbox-anon';
    let allowOnlySandbox = true;

    if (token) {
      const tokenHash = sha256Hex(token);
      const srcRow = db
        .prepare("SELECT id, status FROM sources WHERE api_key_hash = ? AND status = 'active'")
        .get(tokenHash) as { id: string; status: string } | undefined;
      if (srcRow) {
        reporterSourceId = srcRow.id;
        allowOnlySandbox = false;
      } else {
        const issuerRow = db
          .prepare("SELECT issuer_id, status FROM omb_issuers WHERE api_key_hash = ? AND status = 'active'")
          .get(tokenHash) as { issuer_id: string; status: string } | undefined;
        if (issuerRow) {
          reporterSourceId = `issuer:${issuerRow.issuer_id}`;
          allowOnlySandbox = false;
        } else {
          return c.json({ error: 'Invalid contributor or issuer bearer token' }, 401);
        }
      }
    } else {
      const clientKey = extractClientKey(c.req.raw.headers);
      if (!checkOmbSandboxLimit(`post:${clientKey}`)) {
        return c.json({ error: 'Rate limit exceeded for sandbox submission' }, 429);
      }
    }

    let body: { sightings?: OmbSightingInput[] };
    try {
      body = (await c.req.json()) as { sightings?: OmbSightingInput[] };
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }

    if (!Array.isArray(body.sightings) || body.sightings.length === 0) {
      return c.json({ error: 'sightings array is required' }, 400);
    }

    const result = ingestOmbSightings(db, reporterSourceId, body.sightings, {
      allowOnlySandbox,
    });
    return c.json(
      {
        ok: true,
        specVersion: OMB_SPEC_VERSION,
        reporterSourceId,
        ...result,
      },
      result.accepted > 0 || result.deduped > 0 ? 202 : 400,
    );
  });

  app.get('/api/v1/omb/issuers/:issuerId/sightings', (c) => {
    c.header('Access-Control-Allow-Origin', '*');
    c.header('Cache-Control', 'no-store');
    c.header('X-OMB-Spec-Version', OMB_SPEC_VERSION);
    const issuerId = normalizeIssuerId(c.req.param('issuerId'));
    if (!issuerId) {
      return c.json({ error: 'Invalid issuerId (expected 4 hex digits 0001..feff)' }, 400);
    }
    const issuer = getOmbIssuerRecord(db, issuerId);
    if (!issuer || issuer.status !== 'active') {
      return c.json({ error: 'Issuer not found or inactive' }, 404);
    }

    if (issuer.is_sandbox === 1 && issuerId === OMB_SANDBOX_ISSUER_ID) {
      const clientKey = extractClientKey(c.req.raw.headers);
      if (!checkOmbSandboxLimit(`pull:${clientKey}`)) {
        return c.json({ error: 'Rate limit exceeded for sandbox pull' }, 429);
      }
    } else {
      const token = extractBearer(c.req.raw.headers);
      if (!token) {
        return c.json({ error: 'Bearer token required for issuer inbox pull' }, 401);
      }
      if (!issuer.api_key_hash || !timingSafeEqualHex(sha256Hex(token), issuer.api_key_hash)) {
        return c.json({ error: 'Forbidden' }, 403);
      }
    }

    const after = Number(c.req.query('after') ?? '0');
    const limit = Number(c.req.query('limit') ?? '200');
    const result = pullOmbSightings(db, issuerId, after, limit);
    return c.json({
      ok: true,
      specVersion: OMB_SPEC_VERSION,
      issuerId,
      ...result,
    });
  });

  app.post('/api/v1/omb/admin/issuers', async (c) => {
    const configured = adminToken?.trim();
    if (!configured) {
      return c.json({ error: 'Admin API disabled (OMS_ADMIN_TOKEN not configured)' }, 503);
    }
    const token = extractBearer(c.req.raw.headers);
    if (!token || !timingSafeEqualHex(sha256Hex(token), sha256Hex(configured))) {
      return c.json({ error: 'Unauthorized' }, 401);
    }

    let body: {
      issuerId?: string;
      name?: string;
      websiteUrl?: string;
      keyId?: string;
      publicKeyB64?: string;
      rotateKey?: boolean;
      status?: 'active' | 'paused';
    };
    try {
      body = (await c.req.json()) as typeof body;
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }

    try {
      const issuerId = normalizeIssuerId(body.issuerId);
      if (!issuerId || issuerId === OMB_SANDBOX_ISSUER_ID) {
        return c.json({ error: 'issuerId must be 0002..feff' }, 400);
      }
      const existing = getOmbIssuerRecord(db, issuerId);
      let apiKey: string | undefined;
      let apiKeyHash: string | null = null;
      if (!existing || body.rotateKey !== false) {
        apiKey = generateApiKey('omb_');
        apiKeyHash = sha256Hex(apiKey);
      }
      const issuer = registerOmbIssuer(db, {
        issuerId,
        name: body.name ?? '',
        websiteUrl: body.websiteUrl ?? null,
        keyId: body.keyId ?? `${issuerId}-k1`,
        publicKeyB64: body.publicKeyB64 ?? '',
        apiKeyHash,
        status: body.status === 'paused' ? 'paused' : 'active',
      });
      return c.json(
        {
          ok: true,
          issuer,
          ...(apiKey ? { apiKey, keyRotated: true } : { keyRotated: false }),
        },
        201,
      );
    } catch (err) {
      return c.json({ error: err instanceof Error ? err.message : 'Invalid issuer input' }, 400);
    }
  });

  // --- Admin Endpoints (protected by OMS_ADMIN_TOKEN) ---
  app.use('/api/v1/admin/*', async (c, next) => {
    const configured = adminToken?.trim();
    if (!configured) {
      return c.json({ error: 'Admin API disabled (OMS_ADMIN_TOKEN not configured)' }, 503);
    }
    const token = extractBearer(c.req.raw.headers);
    if (!token || !timingSafeEqualHex(sha256Hex(token), sha256Hex(configured))) {
      return c.json({ error: 'Unauthorized' }, 401);
    }
    await next();
  });

  app.post('/api/v1/admin/sources', async (c) => {
    let body: {
      id?: string;
      name?: string;
      kind?: string;
      websiteUrl?: string;
      rotateKey?: boolean;
    };
    try {
      body = (await c.req.json()) as typeof body;
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }

    const id = normalizeSourceId(body.id);
    if (!id) {
      return c.json({ error: 'id must be lowercase alphanumeric/hyphen (2-48 chars)' }, 400);
    }
    const name = (body.name ?? '').trim().slice(0, 100);
    if (!name) {
      return c.json({ error: 'name is required' }, 400);
    }
    const kind = VALID_KINDS.has((body.kind ?? '').trim().toLowerCase())
      ? (body.kind ?? '').trim().toLowerCase()
      : 'app';
    const websiteUrl = (body.websiteUrl ?? '').trim().slice(0, 240) || null;
    const apiKey = generateApiKey('oms_');
    const apiKeyHash = sha256Hex(apiKey);
    const nowIso = new Date().toISOString();

    const existing = db.prepare('SELECT id FROM sources WHERE id = ?').get(id) as { id: string } | undefined;
    if (existing) {
      if (body.rotateKey === false) {
        db.prepare('UPDATE sources SET name = ?, kind = ?, website_url = ? WHERE id = ?').run(
          name,
          kind,
          websiteUrl,
          id,
        );
        return c.json({ ok: true, id, name, kind, websiteUrl, keyRotated: false });
      }
      db.prepare(
        'UPDATE sources SET name = ?, kind = ?, website_url = ?, api_key_hash = ? WHERE id = ?',
      ).run(name, kind, websiteUrl, apiKeyHash, id);
    } else {
      db.prepare(`
        INSERT INTO sources (id, name, kind, website_url, api_key_hash, status, created_at)
        VALUES (?, ?, ?, ?, ?, 'active', ?)
      `).run(id, name, kind, websiteUrl, apiKeyHash, nowIso);
    }

    return c.json({ ok: true, id, name, kind, websiteUrl, apiKey, keyRotated: true }, 201);
  });

  app.patch('/api/v1/admin/sources/:id', async (c) => {
    const id = normalizeSourceId(c.req.param('id'));
    if (!id) return c.json({ error: 'Invalid source id' }, 400);
    let body: { status?: string };
    try {
      body = (await c.req.json()) as { status?: string };
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }
    if (body.status !== 'active' && body.status !== 'paused') {
      return c.json({ error: 'status must be active or paused' }, 400);
    }
    const res = db.prepare('UPDATE sources SET status = ? WHERE id = ?').run(body.status, id);
    if (Number(res.changes) === 0) return c.json({ error: 'Source not found' }, 404);
    responseCache.invalidateAll();
    return c.json({ ok: true, id, status: body.status });
  });

  app.post('/api/v1/admin/federation/sync', async (c) => {
    let body: { sourceId?: string; feedUrl?: string };
    try {
      body = (await c.req.json()) as { sourceId?: string; feedUrl?: string };
    } catch {
      return c.json({ error: 'Invalid JSON body' }, 400);
    }
    const sourceId = normalizeSourceId(body.sourceId);
    if (!sourceId || !body.feedUrl) {
      return c.json({ error: 'sourceId and feedUrl are required' }, 400);
    }
    const exists = db.prepare('SELECT id FROM sources WHERE id = ?').get(sourceId);
    if (!exists) return c.json({ error: 'Source not found' }, 404);

    try {
      await assertSafeFederationUrl(body.feedUrl);
      const result = await syncFederationFeed(db, sourceId, body.feedUrl, config.fetchImpl);
      responseCache.invalidateAll();
      return c.json({ ok: true, sourceId, ...result });
    } catch (err) {
      return c.json(
        { error: err instanceof Error ? err.message : 'Federation sync failed' },
        400,
      );
    }
  });

  app.get('/api/v1/admin/applications', (c) => {
    const rows = db
      .prepare('SELECT id, org_name, kind, contact_email, website_url, feed_url, message, status, created_at FROM partner_applications ORDER BY id DESC LIMIT 200')
      .all();
    return c.json({ ok: true, applications: rows });
  });

  return app;
}
