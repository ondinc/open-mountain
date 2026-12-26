import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createApp } from '../src/app.js';
import { createDatabase } from '../src/db.js';
import {
  aggregateRawSamples,
  assertSafeFederationUrl,
  normalizeCarrier,
  sha256Hex,
} from '../src/oms.js';

function makeTestEnv() {
  const adminToken = 'test-admin-secret-token';
  const db = createDatabase({ dbPath: ':memory:' });
  const app = createApp({
    db,
    adminToken,
    publicBaseUrl: 'https://openmountain.example',
    spotRateLimitPerMin: 2,
    applyRateLimitPerMin: 2,
  });
  return { db, app, adminToken };
}

test('aggregateRawSamples trims 200m endpoints and caps 3 samples per cell', () => {
  const samples = [
    { lat: 35.0, lon: 135.0, reachable: true, carrier: '44010', dbm: -90 },
    // within 200m of start -> trimmed
    { lat: 35.0005, lon: 135.0, reachable: true, carrier: '44010', dbm: -92 },
    // middle cell repeated 5 times -> capped at 3
    { lat: 35.01, lon: 135.01, reachable: true, carrier: 'docomo', dbm: -95, radio: 'lte' },
    { lat: 35.01, lon: 135.01, reachable: true, carrier: 'docomo', dbm: -97, radio: 'lte' },
    { lat: 35.01, lon: 135.01, reachable: false, carrier: 'docomo', radio: 'none' },
    { lat: 35.01, lon: 135.01, reachable: true, carrier: 'docomo', dbm: -80, radio: '5g' },
    { lat: 35.01, lon: 135.01, reachable: true, carrier: 'docomo', dbm: -80, radio: '5g' },
    // end point -> trimmed
    { lat: 35.02, lon: 135.02, reachable: true, carrier: '44010', dbm: -88 },
  ];

  const { deltas, acceptedSamples, trimmedSamples } = aggregateRawSamples(samples);
  assert.equal(trimmedSamples, 3);
  assert.equal(acceptedSamples, 3);
  assert.equal(deltas.length, 1);
  assert.equal(deltas[0]?.carrier, 'docomo');
  assert.equal(deltas[0]?.sampleCount, 3);
  assert.equal(deltas[0]?.reachableCount, 2);
  assert.equal(deltas[0]?.offlineCount, 1);
  assert.equal(deltas[0]?.dbmSum, -192);
});

test('partner ingest, multi-source aggregation, and instant quarantine via pause', async () => {
  const { app, adminToken } = makeTestEnv();

  // Admin auth required
  const unauth = await app.request('/api/v1/admin/sources', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ id: 'app-a', name: 'App A', kind: 'app' }),
  });
  assert.equal(unauth.status, 401);

  // Issue keys for two independent sources
  const resA = await app.request('/api/v1/admin/sources', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${adminToken}` },
    body: JSON.stringify({ id: 'app-a', name: 'App A', kind: 'app' }),
  });
  assert.equal(resA.status, 201);
  const { apiKey: keyA } = (await resA.json()) as { apiKey: string };

  const resB = await app.request('/api/v1/admin/sources', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${adminToken}` },
    body: JSON.stringify({ id: 'hut-b', name: 'Hut B', kind: 'hut' }),
  });
  assert.equal(resB.status, 201);
  const { apiKey: keyB } = (await resB.json()) as { apiKey: string };

  // App A pushes pre-aggregated cells (no raw GPS needed)
  const ingestA = await app.request('/api/v1/signal/ingest', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${keyA}` },
    body: JSON.stringify({
      cells: [
        {
          latIdx: 350221,
          lonIdx: 1357964,
          carrier: 'docomo',
          sampleCount: 4,
          reachableCount: 4,
          dbmSum: -360,
          dbmCount: 4,
          lastObservedDate: '2026-12-26',
        },
      ],
    }),
  });
  assert.equal(ingestA.status, 200);

  // Hut B pushes same cell with au carrier
  const ingestB = await app.request('/api/v1/signal/ingest', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-OMS-Contributor-Key': keyB },
    body: JSON.stringify({
      cells: [
        {
          latIdx: 350221,
          lonIdx: 1357964,
          carrier: 'au',
          sampleCount: 2,
          reachableCount: 0,
          lastObservedDate: '2026-12-26',
        },
      ],
    }),
  });
  assert.equal(ingestB.status, 200);

  // Combined GeoJSON merges both sources
  const geoAll = await app.request('/api/v1/signal.geojson');
  assert.equal(geoAll.status, 200);
  assert.equal(geoAll.headers.get('access-control-allow-origin'), '*');
  assert.equal(geoAll.headers.get('x-oms-license'), 'CC0-1.0');
  const bodyAll = (await geoAll.json()) as {
    summary: { totalCells: number; totalSamples: number; activeSources: number };
    features: Array<{ properties: { id: string; sourceCount: number; carrierBreakdown: Array<{ carrier: string }> } }>;
  };
  assert.equal(bodyAll.summary.totalCells, 1);
  assert.equal(bodyAll.summary.totalSamples, 6);
  assert.equal(bodyAll.summary.activeSources, 2);
  assert.equal(bodyAll.features[0]?.properties.id, 'oms:350221:1357964');
  assert.equal(bodyAll.features[0]?.properties.sourceCount, 2);
  assert.equal(bodyAll.features[0]?.properties.carrierBreakdown.length, 2);

  // Pause Hut B -> its data immediately disappears without affecting App A
  const pauseRes = await app.request('/api/v1/admin/sources/hut-b', {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${adminToken}` },
    body: JSON.stringify({ status: 'paused' }),
  });
  assert.equal(pauseRes.status, 200);

  const geoAfter = (await app.request('/api/v1/signal.geojson')).json() as Promise<{
    summary: { totalSamples: number; activeSources: number };
  }>;
  assert.equal((await geoAfter).summary.totalSamples, 4);
  assert.equal((await geoAfter).summary.activeSources, 1);

  // Paused key cannot ingest
  const blocked = await app.request('/api/v1/signal/ingest', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${keyB}` },
    body: JSON.stringify({ cells: [{ latIdx: 350000, lonIdx: 1350000, carrier: 'au', sampleCount: 1, reachableCount: 1 }] }),
  });
  assert.equal(blocked.status, 403);

  // NDJSON works and filters by carrier & bbox
  const ndjson = await app.request('/api/v1/signal.ndjson?carrier=docomo&bbox=135.7,35.0,135.9,35.1');
  assert.equal(ndjson.status, 200);
  const lines = (await ndjson.text()).trim().split('\n');
  assert.equal(lines.length, 1);
  assert.match(lines[0] ?? '', /oms:350221:1357964/);
});

test('spot report rate limiting and partner application flow', async () => {
  const { app, adminToken } = makeTestEnv();

  const r1 = await app.request('/api/v1/signal/spot-report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'x-forwarded-for': '203.0.113.1' },
    body: JSON.stringify({ lat: 35.1234, lon: 135.5678, carrier: 'softbank', status: 'weak' }),
  });
  assert.equal(r1.status, 200);

  const r2 = await app.request('/api/v1/signal/spot-report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'x-forwarded-for': '203.0.113.1' },
    body: JSON.stringify({ lat: 35.1234, lon: 135.5678, carrier: 'softbank', status: 'good' }),
  });
  assert.equal(r2.status, 200);

  // 3rd request within 1 min hits limit
  const r3 = await app.request('/api/v1/signal/spot-report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'x-forwarded-for': '203.0.113.1' },
    body: JSON.stringify({ lat: 35.1234, lon: 135.5678, carrier: 'softbank', status: 'good' }),
  });
  assert.equal(r3.status, 429);

  // Partner application
  const apply = await app.request('/api/v1/contributors/apply', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'x-forwarded-for': '203.0.113.2' },
    body: JSON.stringify({
      orgName: 'Alpine Hut',
      kind: 'hut',
      contactEmail: 'info@alpine-hut.example',
      websiteUrl: 'https://alpine-hut.example',
    }),
  });
  assert.equal(apply.status, 201);

  const apps = await app.request('/api/v1/admin/applications', {
    headers: { Authorization: `Bearer ${adminToken}` },
  });
  assert.equal(apps.status, 200);
  const appsBody = (await apps.json()) as { applications: Array<{ org_name: string }> };
  assert.equal(appsBody.applications[0]?.org_name, 'Alpine Hut');
});

test('SSRF protection blocks private/non-https federation feeds and HTML pages render 200', async () => {
  await assert.rejects(() => assertSafeFederationUrl('http://example.com/feed.ndjson'));
  await assert.rejects(() => assertSafeFederationUrl('https://127.0.0.1/feed.ndjson'));
  await assert.rejects(() => assertSafeFederationUrl('https://169.254.169.254/latest/meta-data'));
  await assert.rejects(() => assertSafeFederationUrl('https://localhost/feed.ndjson'));

  const { app } = makeTestEnv();
  for (const route of [
    '/',
    '/signal',
    '/signal/spec',
    '/beacon',
    '/updates',
    '/?lang=en',
    '/signal?lang=en',
    '/signal/spec?lang=en',
    '/beacon?lang=en',
    '/updates?lang=en',
  ]) {
    const res = await app.request(route);
    assert.equal(res.status, 200, `Expected 200 for ${route}`);
  }

  // Verify snapshot cache, ETag 304, gzip, and invalidation on write
  const miss = await app.request('/api/v1/signal.geojson', {
    headers: { 'Accept-Encoding': 'gzip' },
  });
  assert.equal(miss.status, 200);
  assert.equal(miss.headers.get('x-oms-cache'), 'MISS');
  assert.equal(miss.headers.get('content-encoding'), 'gzip');
  const etag1 = miss.headers.get('etag');
  assert.ok(etag1);

  const hit = await app.request('/api/v1/signal.geojson', {
    headers: { 'Accept-Encoding': 'gzip' },
  });
  assert.equal(hit.status, 200);
  assert.equal(hit.headers.get('x-oms-cache'), 'HIT');

  const notMod = await app.request('/api/v1/signal.geojson', {
    headers: { 'If-None-Match': etag1! },
  });
  assert.equal(notMod.status, 304);

  // Writing a spot report invalidates cache and changes ETag
  await app.request('/api/v1/signal/spot-report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'x-forwarded-for': '203.0.113.9' },
    body: JSON.stringify({ lat: 35.0221, lon: 135.7964, carrier: 'docomo', status: 'good' }),
  });
  const afterWrite = await app.request('/api/v1/signal.geojson');
  assert.equal(afterWrite.headers.get('x-oms-cache'), 'MISS');
  assert.notEqual(afterWrite.headers.get('etag'), etag1);

  const rssRes = await app.request('/feed.xml');
  assert.equal(rssRes.status, 200);
  const rssText = await rssRes.text();
  assert.match(rssText, /<rss version="2\.0"/);

  const updatesApi = await app.request('/api/v1/updates');
  assert.equal(updatesApi.status, 200);
  const updatesBody = (await updatesApi.json()) as { updates: unknown[] };
  assert.ok(updatesBody.updates.length >= 4);

  // Seeded ibuki source key hash wiring sanity
  const db2 = createDatabase({ dbPath: ':memory:', ibukiApiKeyHash: sha256Hex('oms_ibuki_test') });
  const app2 = createApp({ db: db2 });
  const ing = await app2.request('/api/v1/signal/ingest', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: 'Bearer oms_ibuki_test' },
    body: JSON.stringify({
      cells: [{ latIdx: 350221, lonIdx: 1357964, carrier: 'rakuten', sampleCount: 1, reachableCount: 1 }],
    }),
  });
  assert.equal(ing.status, 200);
});

test('global carrier normalization and multi-region GeoJSON filtering', async () => {
  // Japan backward compatibility
  assert.equal(normalizeCarrier('44010'), 'docomo');
  assert.equal(normalizeCarrier('NTT docomo'), 'docomo');
  assert.equal(normalizeCarrier('44050'), 'au');
  assert.equal(normalizeCarrier('44020'), 'softbank');
  assert.equal(normalizeCarrier('44011'), 'rakuten');
  assert.equal(normalizeCarrier('au'), 'au');

  // Short alias safety ("Austria" must NOT match Japan "au")
  assert.equal(normalizeCarrier('Austria Telecom'), 'unknown');

  // Global multi-MNC and name normalization
  assert.equal(normalizeCarrier('311480'), 'us-verizon');
  assert.equal(normalizeCarrier('Verizon'), 'us-verizon');
  assert.equal(normalizeCarrier('22801'), 'ch-swisscom');
  assert.equal(normalizeCarrier('Swisscom'), 'ch-swisscom');
  assert.equal(normalizeCarrier('20801'), 'fr-orange');
  assert.equal(normalizeCarrier('42901'), 'np-ntc');
  assert.equal(normalizeCarrier('Nepal Telecom'), 'np-ntc');
  assert.equal(normalizeCarrier('50501'), 'au-telstra');
  assert.equal(normalizeCarrier('Telstra'), 'au-telstra');
  assert.equal(normalizeCarrier('302-720'), 'ca-rogers');

  // Universal ITU E.212 MCC/MNC fallback & custom regional slugs
  assert.equal(normalizeCarrier('73001'), 'mccmnc:73001');
  assert.equal(normalizeCarrier('730-01'), 'mccmnc:73001');
  assert.equal(normalizeCarrier('mccmnc:65501'), 'mccmnc:65501');
  assert.equal(normalizeCarrier('cl-entel'), 'cl-entel');

  // Integration: ingest Alps, Andes, and Japan cells and query by global carrier codes
  const { app, adminToken } = makeTestEnv();
  const srcRes = await app.request('/api/v1/admin/sources', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${adminToken}` },
    body: JSON.stringify({ id: 'global-app', name: 'Global App', kind: 'app' }),
  });
  const { apiKey } = (await srcRes.json()) as { apiKey: string };

  const ingest = await app.request('/api/v1/signal/ingest', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${apiKey}` },
    body: JSON.stringify({
      cells: [
        { latIdx: 459767, lonIdx: 76586, carrier: '22801', sampleCount: 3, reachableCount: 3 },
        { latIdx: -509423, lonIdx: -734068, carrier: '73001', sampleCount: 2, reachableCount: 1 },
        { latIdx: 350221, lonIdx: 1357964, carrier: '44010', sampleCount: 4, reachableCount: 4 },
      ],
    }),
  });
  assert.equal(ingest.status, 200);

  const allGeo = (await (await app.request('/api/v1/signal.geojson')).json()) as {
    summary: { totalCells: number; totalSamples: number; byCarrier: Record<string, number> };
  };
  assert.equal(allGeo.summary.totalCells, 3);
  assert.equal(allGeo.summary.totalSamples, 9);
  assert.equal(allGeo.summary.byCarrier['docomo'], 4);
  assert.equal(allGeo.summary.byCarrier['ch-swisscom'], 3);
  assert.equal(allGeo.summary.byCarrier['mccmnc:73001'], 2);

  const alpsGeo = (await (await app.request('/api/v1/signal.geojson?carrier=ch-swisscom')).json()) as {
    summary: { totalCells: number; totalSamples: number };
  };
  assert.equal(alpsGeo.summary.totalCells, 1);
  assert.equal(alpsGeo.summary.totalSamples, 3);

  const andesGeo = (await (await app.request('/api/v1/signal.geojson?carrier=mccmnc:73001')).json()) as {
    summary: { totalCells: number; totalSamples: number };
  };
  assert.equal(andesGeo.summary.totalCells, 1);
  assert.equal(andesGeo.summary.totalSamples, 2);

  // Verify /signal HTML serves MapLibre v5 + OpenFreeMap + Globe projection
  const signalHtml = await (await app.request('/signal')).text();
  assert.match(signalHtml, /maplibre-gl@5\.24\.2/);
  assert.match(signalHtml, /tiles\.openfreemap\.org/);
  assert.match(signalHtml, /GlobeControl/);
  assert.match(signalHtml, /setProjection/);
  assert.match(signalHtml, /ch-swisscom/);
});
