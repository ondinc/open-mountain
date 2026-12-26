import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import { test } from 'node:test';
import { createApp } from '../src/app.js';
import { createDatabase } from '../src/db.js';
import {
  OMB_SANDBOX_ISSUER_ID,
  OMB_SANDBOX_KEYPAIR,
  OMB_SANDBOX_KEY_ID,
  decryptOmbSighting,
  deriveKyoceraAppIBeacon,
  encryptOmbSighting,
  ingestOmbSightings,
  pullOmbSightings,
} from '../src/omb.js';
import { sha256Hex } from '../src/oms.js';

function genX25519RawPair() {
  const { publicKey, privateKey } = crypto.generateKeyPairSync('x25519');
  return {
    publicKeyB64: publicKey.export({ format: 'der', type: 'spki' }).subarray(-32).toString('base64'),
    privateKeyB64: privateKey.export({ format: 'der', type: 'pkcs8' }).subarray(-32).toString('base64'),
  };
}

test('OMB X25519 + AES-256-GCM roundtrip and AAD tamper rejection', () => {
  const kp = genX25519RawPair();
  const payload = {
    v: 1 as const,
    lat: 35.0262,
    lon: 135.7985,
    accuracyM: 11,
    observedAtMs: 1766740000000,
    rssi: -68,
    observerKind: 'app',
  };

  const sealed = encryptOmbSighting({
    issuerId: '0100',
    eidHex: '0123456789abcdef',
    recipientPublicKeyB64: kp.publicKeyB64,
    payload,
  });

  const dec = decryptOmbSighting({
    issuerId: '0100',
    eidHex: '0123456789abcdef',
    recipientPublicKeyB64: kp.publicKeyB64,
    recipientPrivateKeyB64: kp.privateKeyB64,
    sealedB64: sealed,
  });
  assert.deepEqual(dec, payload);

  // Tampering issuerId or eid must fail AES-GCM authentication
  assert.throws(() => {
    decryptOmbSighting({
      issuerId: '0101',
      eidHex: '0123456789abcdef',
      recipientPublicKeyB64: kp.publicKeyB64,
      recipientPrivateKeyB64: kp.privateKeyB64,
      sealedB64: sealed,
    });
  });
  assert.throws(() => {
    decryptOmbSighting({
      issuerId: '0100',
      eidHex: 'fedcba9876543210',
      recipientPublicKeyB64: kp.publicKeyB64,
      recipientPrivateKeyB64: kp.privateKeyB64,
      sealedB64: sealed,
    });
  });

  // Deterministic Kyocera app iBeacon mapping stays within 0xC000..0xFFFF
  const ib = deriveKyoceraAppIBeacon('0123456789abcdef');
  assert.ok(ib);
  assert.ok(ib.major >= 0xc000 && ib.major <= 0xffff);
  assert.equal(ib.major, 0xc000 | (0x01 << 8) | 0x23);
  assert.equal(ib.minor, (0x45 << 8) | 0x67);
});

test('OMB sandbox 0001 unauth roundtrip, issuer 0100 auth guard, TTL expiry, and HTML pages', async () => {
  const ibukiKp = genX25519RawPair();
  const ibukiApiKey = 'omb_test_ibuki_pull_key_1234567890';
  const db = createDatabase({
    dbPath: ':memory:',
    ibukiOmbPublicKeyB64: ibukiKp.publicKeyB64,
    ibukiOmbApiKeyHash: sha256Hex(ibukiApiKey),
  });
  const app = createApp({
    db,
    adminToken: 'admin-token-test',
    publicBaseUrl: 'https://openmountain.example',
    ombSandboxRateLimitPerMin: 20,
  });

  // Directory contains 0001 and 0100 without exposing api_key_hash
  const dirRes = await app.request('/api/v1/omb/issuers');
  assert.equal(dirRes.status, 200);
  const dirJson = (await dirRes.json()) as {
    issuers: Array<{ issuerId: string; publicKeyB64: string; apiKeyHash?: string }>;
  };
  assert.equal(dirJson.issuers.length, 2);
  assert.equal(dirJson.issuers[0]?.issuerId, '0001');
  assert.equal(dirJson.issuers[1]?.issuerId, '0100');
  assert.equal(dirJson.issuers[1]?.apiKeyHash, undefined);

  // Unauthenticated submit to 0100 must be rejected
  const ibukiPayload = {
    v: 1 as const,
    lat: 35.1111,
    lon: 135.2222,
    observedAtMs: Date.now(),
  };
  const ibukiSealed = encryptOmbSighting({
    issuerId: '0100',
    eidHex: 'aabbccddeeff0011',
    recipientPublicKeyB64: ibukiKp.publicKeyB64,
    payload: ibukiPayload,
  });
  const rejectUnauth = await app.request('/api/v1/omb/sightings', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      sightings: [
        {
          issuerId: '0100',
          eidHex: 'aabbccddeeff0011',
          keyId: 'ibuki-k1',
          sealedB64: ibukiSealed,
        },
      ],
    }),
  });
  assert.equal(rejectUnauth.status, 400);

  // Authenticated submit to 0100 succeeds
  const acceptAuth = await app.request('/api/v1/omb/sightings', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${ibukiApiKey}`,
    },
    body: JSON.stringify({
      sightings: [
        {
          issuerId: '0100',
          eidHex: 'aabbccddeeff0011',
          keyId: 'ibuki-k1',
          sealedB64: ibukiSealed,
        },
      ],
    }),
  });
  assert.equal(acceptAuth.status, 202);

  // Production issuer 0100 pull requires exact bearer token
  assert.equal((await app.request('/api/v1/omb/issuers/0100/sightings')).status, 401);
  assert.equal(
    (
      await app.request('/api/v1/omb/issuers/0100/sightings', {
        headers: { Authorization: 'Bearer wrong-token' },
      })
    ).status,
    403,
  );
  const pull0100 = await app.request('/api/v1/omb/issuers/0100/sightings?after=0', {
    headers: { Authorization: `Bearer ${ibukiApiKey}` },
  });
  assert.equal(pull0100.status, 200);
  const pull0100Text = await pull0100.text();
  assert.ok(!pull0100Text.includes('35.1111'), 'Plaintext lat must never appear in hub response');
  const pull0100Json = JSON.parse(pull0100Text) as {
    sightings: Array<{ sealedB64: string; eidHex: string }>;
  };
  assert.equal(pull0100Json.sightings.length, 1);
  const dec0100 = decryptOmbSighting({
    issuerId: '0100',
    eidHex: pull0100Json.sightings[0]!.eidHex,
    recipientPublicKeyB64: ibukiKp.publicKeyB64,
    recipientPrivateKeyB64: ibukiKp.privateKeyB64,
    sealedB64: pull0100Json.sightings[0]!.sealedB64,
  });
  assert.equal(dec0100.lat, 35.1111);

  // Unauthenticated sandbox 0001 roundtrip
  const sbPayload = {
    v: 1 as const,
    lat: 35.0262,
    lon: 135.7985,
    observedAtMs: Date.now(),
    observerKind: 'sandbox',
  };
  const sbSealed = encryptOmbSighting({
    issuerId: OMB_SANDBOX_ISSUER_ID,
    eidHex: '0123456789abcdef',
    recipientPublicKeyB64: OMB_SANDBOX_KEYPAIR.publicKeyB64,
    payload: sbPayload,
  });
  const sbPost = await app.request('/api/v1/omb/sightings', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      sightings: [
        {
          issuerId: OMB_SANDBOX_ISSUER_ID,
          eidHex: '0123456789abcdef',
          keyId: OMB_SANDBOX_KEY_ID,
          sealedB64: sbSealed,
        },
      ],
    }),
  });
  assert.equal(sbPost.status, 202);
  const sbPull = await app.request('/api/v1/omb/issuers/0001/sightings');
  assert.equal(sbPull.status, 200);
  const sbPullJson = (await sbPull.json()) as {
    sightings: Array<{ sealedB64: string; eidHex: string }>;
  };
  assert.equal(sbPullJson.sightings.length, 1);
  const sbDec = decryptOmbSighting({
    issuerId: OMB_SANDBOX_ISSUER_ID,
    eidHex: sbPullJson.sightings[0]!.eidHex,
    recipientPublicKeyB64: OMB_SANDBOX_KEYPAIR.publicKeyB64,
    recipientPrivateKeyB64: OMB_SANDBOX_KEYPAIR.privateKeyB64,
    sealedB64: sbPullJson.sightings[0]!.sealedB64,
  });
  assert.equal(sbDec.lon, 135.7985);

  // Expired sightings are automatically pruned
  const oldNow = Date.now() - 100 * 3600 * 1000;
  const expiredSealed = encryptOmbSighting({
    issuerId: OMB_SANDBOX_ISSUER_ID,
    eidHex: '1111222233334444',
    recipientPublicKeyB64: OMB_SANDBOX_KEYPAIR.publicKeyB64,
    payload: { v: 1, lat: 36, lon: 136, observedAtMs: oldNow },
  });
  ingestOmbSightings(
    db,
    'test',
    [
      {
        issuerId: OMB_SANDBOX_ISSUER_ID,
        eidHex: '1111222233334444',
        keyId: OMB_SANDBOX_KEY_ID,
        sealedB64: expiredSealed,
      },
    ],
    { nowMs: oldNow, ttlHours: 1 },
  );
  const afterPrune = pullOmbSightings(db, OMB_SANDBOX_ISSUER_ID, 0, 100);
  assert.equal(afterPrune.sightings.some((s) => s.eidHex === '1111222233334444'), false);

  // HTML pages render cleanly without exposing production private key or private repo names
  const beaconHtml = await (await app.request('/beacon')).text();
  const specHtml = await (await app.request('/beacon/spec')).text();
  assert.ok(beaconHtml.includes('OMB v0.1 DRAFT LIVE'));
  assert.ok(beaconHtml.includes('0x0100'));
  assert.ok(specHtml.includes('omb-x25519-aes256gcm-v1'));
  assert.ok(!beaconHtml.includes(ibukiKp.privateKeyB64));
  assert.ok(!specHtml.includes(ibukiKp.privateKeyB64));
  assert.ok(!/jkondo\/brain/i.test(beaconHtml + specHtml));
});
