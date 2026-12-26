/**
 * Open Mountain Network — Zero-dependency TypeScript client & OMB v0.1 crypto module.
 * Compatible with Node.js 22+ native type stripping and bundlers.
 * License: Apache-2.0
 */
import crypto from 'node:crypto';

export const OMB_SERVICE_UUID = '4f4d4201-4f4d-4e00-8000-000000000001';
export const OMB_CHAR_UUID = '4f4d4201-4f4d-4e00-8000-000000000002';
export const OMB_ENC_SCHEME = 'omb-x25519-aes256gcm-v1';
export const OMB_SANDBOX_ISSUER_ID = '0001';
export const OMB_SANDBOX_KEY_ID = 'sandbox-k1';
export const OMB_SANDBOX_PUBLIC_KEY_B64 = '2dFAcml9VP1lgY5FkP/HjhWTx7kFujXk3eGdP6pQO2I=';
export const OMB_SANDBOX_PRIVATE_KEY_B64 = '8C/sCzQSy9/+IfC8goUBglIq4vlYPFNYJsh2nuaj0XE=';

export const OMS_GRID_SCALE = 10_000;

const X25519_SPKI_PREFIX = Buffer.from('302a300506032b656e032100', 'hex');
const X25519_PKCS8_PREFIX = Buffer.from('302e020100300506032b656e04220420', 'hex');

export type OmbPlaintextPayload = {
  v: 1;
  lat: number;
  lon: number;
  accuracyM?: number;
  observedAtMs: number;
  rssi?: number;
  observerKind?: string;
};

export type OmbPacket = {
  version: number;
  flags: number;
  issuerIdHex: string;
  eidHex: string;
};

export type OmsCellDelta = {
  latIdx: number;
  lonIdx: number;
  carrier: string;
  sampleCount: number;
  reachableCount: number;
  offlineCount?: number;
  dbmSum?: number;
  dbmCount?: number;
  levelSum?: number;
  levelCount?: number;
  rttMsSum?: number;
  rttCount?: number;
  lastObservedDate?: string;
};

export function quantizeOmsGrid(lat: number, lon: number): { latIdx: number; lonIdx: number; id: string } {
  const latIdx = Math.round(lat * OMS_GRID_SCALE);
  const lonIdx = Math.round(lon * OMS_GRID_SCALE);
  return { latIdx, lonIdx, id: `oms:${latIdx}:${lonIdx}` };
}

export function buildOmbAad(issuerId: string, eidHex: string): Buffer {
  return Buffer.from(`omb-v0.1|${issuerId.toLowerCase()}|${eidHex.toLowerCase()}`, 'utf8');
}

export function encodeOmbBlePayload(packet: OmbPacket): Buffer {
  const issuer = packet.issuerIdHex.toLowerCase().replace(/^0x/, '');
  const eid = packet.eidHex.toLowerCase();
  if (!/^[0-9a-f]{4}$/.test(issuer) || !/^[0-9a-f]{16}$/.test(eid)) {
    throw new Error('Invalid OMB issuerId or eidHex');
  }
  const issuerInt = Number.parseInt(issuer, 16);
  const out = Buffer.alloc(12);
  out[0] = packet.version & 0xff;
  out[1] = packet.flags & 0xff;
  out[2] = (issuerInt >> 8) & 0xff;
  out[3] = issuerInt & 0xff;
  Buffer.from(eid, 'hex').copy(out, 4);
  return out;
}

export function decodeOmbBlePayload(buf: Uint8Array): OmbPacket {
  if (buf.length !== 12) throw new Error('Expected 12-byte OMB BLE payload');
  const issuerInt = (buf[2]! << 8) | buf[3]!;
  return {
    version: buf[0]!,
    flags: buf[1]!,
    issuerIdHex: issuerInt.toString(16).padStart(4, '0'),
    eidHex: Buffer.from(buf.subarray(4, 12)).toString('hex'),
  };
}

export function deriveKyoceraIBeacon(eidHex: string): { major: number; minor: number } | null {
  const clean = eidHex.trim().toLowerCase();
  if (!/^[0-9a-f]{16}$/.test(clean)) return null;
  const b0 = Number.parseInt(clean.slice(0, 2), 16);
  const b1 = Number.parseInt(clean.slice(2, 4), 16);
  const b2 = Number.parseInt(clean.slice(4, 6), 16);
  const b3 = Number.parseInt(clean.slice(6, 8), 16);
  return {
    major: 0xc000 | (((b0 & 0x3f) << 8) | b1),
    minor: (b2 << 8) | b3,
  };
}

/**
 * E2EE seal (`omb-x25519-aes256gcm-v1`):
 * `sealed = ephPub(32) || nonce(12) || tag(16) || ciphertext`
 */
export function encryptOmbSighting(params: {
  issuerId: string;
  eidHex: string;
  recipientPublicKeyB64: string;
  payload: OmbPlaintextPayload;
}): string {
  const recipientPubRaw = Buffer.from(params.recipientPublicKeyB64.trim(), 'base64');
  if (recipientPubRaw.length !== 32) throw new Error('recipientPublicKeyB64 must be 32 raw bytes');
  const recipientPub = crypto.createPublicKey({
    key: Buffer.concat([X25519_SPKI_PREFIX, recipientPubRaw]),
    format: 'der',
    type: 'spki',
  });
  const eph = crypto.generateKeyPairSync('x25519');
  const ephPubRaw = eph.publicKey.export({ format: 'der', type: 'spki' }).subarray(-32);
  const ss = crypto.diffieHellman({ privateKey: eph.privateKey, publicKey: recipientPub });
  const aad = buildOmbAad(params.issuerId, params.eidHex);
  const salt = Buffer.concat([ephPubRaw, recipientPubRaw]);
  const key = Buffer.from(crypto.hkdfSync('sha256', ss, salt, aad, 32));
  const nonce = crypto.randomBytes(12);
  const cipher = crypto.createCipheriv('aes-256-gcm', key, nonce);
  cipher.setAAD(aad);
  const ct = Buffer.concat([cipher.update(JSON.stringify(params.payload), 'utf8'), cipher.final()]);
  return Buffer.concat([ephPubRaw, nonce, cipher.getAuthTag(), ct]).toString('base64');
}

export function decryptOmbSighting(params: {
  issuerId: string;
  eidHex: string;
  recipientPrivateKeyB64: string;
  recipientPublicKeyB64: string;
  sealedB64: string;
}): OmbPlaintextPayload {
  const blob = Buffer.from(params.sealedB64.trim(), 'base64');
  if (blob.length < 60 || blob.length > 2048) throw new Error('Invalid sealed payload length');
  const ephPubRaw = blob.subarray(0, 32);
  const nonce = blob.subarray(32, 44);
  const tag = blob.subarray(44, 60);
  const ciphertext = blob.subarray(60);

  const recipientPubRaw = Buffer.from(params.recipientPublicKeyB64.trim(), 'base64');
  const recipientPrivRaw = Buffer.from(params.recipientPrivateKeyB64.trim(), 'base64');
  if (recipientPubRaw.length !== 32 || recipientPrivRaw.length !== 32) {
    throw new Error('X25519 keys must be 32 raw bytes');
  }
  const ephPub = crypto.createPublicKey({
    key: Buffer.concat([X25519_SPKI_PREFIX, ephPubRaw]),
    format: 'der',
    type: 'spki',
  });
  const recipientPriv = crypto.createPrivateKey({
    key: Buffer.concat([X25519_PKCS8_PREFIX, recipientPrivRaw]),
    format: 'der',
    type: 'pkcs8',
  });
  const ss = crypto.diffieHellman({ privateKey: recipientPriv, publicKey: ephPub });
  const aad = buildOmbAad(params.issuerId, params.eidHex);
  const salt = Buffer.concat([ephPubRaw, recipientPubRaw]);
  const key = Buffer.from(crypto.hkdfSync('sha256', ss, salt, aad, 32));
  const decipher = crypto.createDecipheriv('aes-256-gcm', key, nonce);
  decipher.setAAD(aad);
  decipher.setAuthTag(tag);
  const plaintext = Buffer.concat([decipher.update(ciphertext), decipher.final()]).toString('utf8');
  return JSON.parse(plaintext) as OmbPlaintextPayload;
}

export async function fetchOmsTile(
  z: number,
  x: number,
  y: number,
  options?: { baseUrl?: string; carrier?: string },
) {
  const base = (options?.baseUrl ?? 'https://openmountain.org').replace(/\/+$/, '');
  const carrier = encodeURIComponent(options?.carrier ?? 'all');
  const res = await fetch(`${base}/api/v1/oms/tiles/${z}/${x}/${y}.geojson?carrier=${carrier}`);
  if (!res.ok) throw new Error(`OMS tile HTTP ${res.status}`);
  return res.json();
}

export async function fetchOmbIssuers(baseUrl = 'https://openmountain.org') {
  const res = await fetch(`${baseUrl.replace(/\/+$/, '')}/api/v1/omb/issuers`);
  if (!res.ok) throw new Error(`OMB issuers HTTP ${res.status}`);
  return res.json();
}

export async function pushOmsCells(
  cells: OmsCellDelta[],
  bearerToken: string,
  baseUrl = 'https://openmountain.org',
) {
  const res = await fetch(`${baseUrl.replace(/\/+$/, '')}/api/v1/signal/ingest`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${bearerToken}` },
    body: JSON.stringify({ cells }),
  });
  if (!res.ok) throw new Error(`OMS ingest HTTP ${res.status}`);
  return res.json();
}

export async function submitOmbSightings(
  sightings: Array<{
    issuerId: string;
    eidHex: string;
    keyId?: string;
    sealedB64: string;
    observedBucket?: string;
  }>,
  options?: { bearerToken?: string; baseUrl?: string },
) {
  const base = (options?.baseUrl ?? 'https://openmountain.org').replace(/\/+$/, '');
  const headers: Record<string, string> = { 'Content-Type': 'application/json' };
  if (options?.bearerToken) headers.Authorization = `Bearer ${options.bearerToken}`;
  const res = await fetch(`${base}/api/v1/omb/sightings`, {
    method: 'POST',
    headers,
    body: JSON.stringify({ sightings }),
  });
  if (!res.ok) throw new Error(`OMB sightings HTTP ${res.status}`);
  return res.json();
}
