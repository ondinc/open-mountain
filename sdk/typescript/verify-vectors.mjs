import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  buildOmbAad,
  decodeOmbBlePayload,
  decryptOmbSighting,
  deriveLegacyIBeacon,
  encodeOmbBlePayload,
  encryptOmbSighting,
  quantizeOmsGrid,
} from './open-mountain.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const vecPath = path.resolve(here, '../../docs/test-vectors/omb-v0.1.json');
const vec = JSON.parse(fs.readFileSync(vecPath, 'utf8'));

// 1. E2EE shared vector decryption
assert.equal(buildOmbAad(vec.ombE2ee.issuerId, vec.ombE2ee.eidHex).toString('utf8'), vec.ombE2ee.aad);
const dec = decryptOmbSighting({
  issuerId: vec.ombE2ee.issuerId,
  eidHex: vec.ombE2ee.eidHex,
  recipientPrivateKeyB64: vec.ombSandbox.privateKeyB64,
  recipientPublicKeyB64: vec.ombSandbox.publicKeyB64,
  sealedB64: vec.ombE2ee.sealedB64,
});
assert.deepEqual(dec, vec.ombE2ee.expectedPlaintext);

// 2. Roundtrip + AAD tamper rejection
const sample = { v: 1, lat: 35.3606, lon: 138.7274, accuracyM: 8.5, observedAtMs: 1766750000000, rssi: -71, observerKind: 'app' };
const sealed = encryptOmbSighting({
  issuerId: '0001',
  eidHex: 'aabbccddeeff0011',
  recipientPublicKeyB64: vec.ombSandbox.publicKeyB64,
  payload: sample,
});
assert.deepEqual(
  decryptOmbSighting({
    issuerId: '0001',
    eidHex: 'aabbccddeeff0011',
    recipientPrivateKeyB64: vec.ombSandbox.privateKeyB64,
    recipientPublicKeyB64: vec.ombSandbox.publicKeyB64,
    sealedB64: sealed,
  }),
  sample,
);
assert.throws(() =>
  decryptOmbSighting({
    issuerId: '0100',
    eidHex: 'aabbccddeeff0011',
    recipientPrivateKeyB64: vec.ombSandbox.privateKeyB64,
    recipientPublicKeyB64: vec.ombSandbox.publicKeyB64,
    sealedB64: sealed,
  }),
);

// 3. BLE 12-byte packet & legacy iBeacon mapping
for (const item of vec.ombBlePackets) {
  const raw = encodeOmbBlePayload({
    version: item.version,
    flags: item.flags,
    issuerIdHex: item.issuerId,
    eidHex: item.eidHex,
  });
  assert.equal(raw.toString('hex'), item.payloadHex);
  const back = decodeOmbBlePayload(raw);
  assert.equal(back.issuerIdHex, item.issuerId);
  assert.equal(back.eidHex, item.eidHex);
  const ib = deriveLegacyIBeacon(item.eidHex);
  assert.deepEqual(ib, { major: item.legacyIbeaconMajor, minor: item.legacyIbeaconMinor });
}

// 4. OMS grid quantization
for (const q of vec.omsGrid.quantize) {
  const got = quantizeOmsGrid(q.lat, q.lon);
  assert.equal(got.latIdx, q.latIdx);
  assert.equal(got.lonIdx, q.lonIdx);
  assert.equal(got.id, q.id);
}

console.log('TS_VECTORS_OK');
