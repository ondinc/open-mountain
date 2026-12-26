import crypto from 'node:crypto';
import type { DatabaseSync } from 'node:sqlite';

export const OMB_SPEC_VERSION = '0.1';
export const OMB_SERVICE_UUID = '4f4d4201-4f4d-4e00-8000-000000000001';
export const OMB_CHAR_UUID = '4f4d4201-4f4d-4e00-8000-000000000002';
export const OMB_LEGACY_IBUKI_IBEACON_UUID = '1571080f-fb18-4dd1-99c0-082cb6cb3d44';
export const OMB_ENC_SCHEME = 'omb-x25519-aes256gcm-v1';
export const OMB_DEFAULT_TTL_HOURS = 72;
export const OMB_MAX_SIGHTINGS_PER_REQUEST = 200;
export const OMB_MAX_SEALED_BYTES = 2048;
export const OMB_MIN_SEALED_BYTES = 60; // ephPub(32) + nonce(12) + tag(16)

export const OMB_SANDBOX_ISSUER_ID = '0001';
export const OMB_SANDBOX_KEY_ID = 'sandbox-k1';
/**
 * Intentionally public test-only X25519 keypair for issuer 0001 (Open Mountain Sandbox).
 * NEVER use this keypair for real hiker locations.
 */
export const OMB_SANDBOX_KEYPAIR = {
  publicKeyB64: '2dFAcml9VP1lgY5FkP/HjhWTx7kFujXk3eGdP6pQO2I=',
  privateKeyB64: '8C/sCzQSy9/+IfC8goUBglIq4vlYPFNYJsh2nuaj0XE=',
} as const;

// DER prefixes for raw 32-byte X25519 keys (RFC 8410)
const X25519_SPKI_PREFIX = Buffer.from('302a300506032b656e032100', 'hex');
const X25519_PKCS8_PREFIX = Buffer.from('302e020100300506032b656e04220420', 'hex');

export type OmbPlaintextPayload = {
  v: 1;
  lat: number;
  lon: number;
  accuracyM?: number | null;
  observedAtMs: number;
  rssi?: number | null;
  observerKind?: 'app' | 'fixed_station' | 'gateway' | 'sandbox' | string;
};

export type PublicOmbIssuer = {
  issuerId: string;
  name: string;
  websiteUrl: string | null;
  keyId: string;
  publicKeyB64: string;
  encScheme: string;
  isSandbox: boolean;
  status: string;
  updatedAt: string;
};

export type OmbSightingInput = {
  issuerId: string;
  eidHex: string;
  keyId?: string | null;
  encScheme?: string | null;
  sealedB64: string;
  observedBucket?: string | null;
};

export type OmbSightingRow = {
  seq: number;
  issuerId: string;
  eidHex: string;
  reporterSourceId: string;
  encScheme: string;
  keyId: string;
  sealedB64: string;
  observedBucket: string;
  receivedAt: string;
  expiresAt: string;
};

export type OmbStats = {
  specVersion: string;
  encScheme: string;
  ttlHours: number;
  activeIssuers: number;
  sandboxEnabled: boolean;
  queuedSightings: number;
  lastReceivedAt: string | null;
};

/**
 * Validate a 4-hex-digit issuer prefix eligible for the public hub (0001..feff).
 * 0000 is reserved; ff00..ffff are local-only experimental prefixes and must not be relayed.
 */
export function normalizeIssuerId(raw: string | null | undefined): string | null {
  if (typeof raw !== 'string') return null;
  const cleaned = raw.trim().toLowerCase().replace(/^0x/, '');
  if (!/^[0-9a-f]{4}$/.test(cleaned)) return null;
  const num = Number.parseInt(cleaned, 16);
  if (num < 0x0001 || num > 0xfeff) return null;
  return cleaned;
}

/**
 * Validate an ephemeral sighting identifier:
 * - 16 lowercase hex chars (64-bit rotating EID)
 * - or legacy iBeacon token `ib:<major4hex>:<minor4hex>`
 */
export function normalizeEidHex(raw: string | null | undefined): string | null {
  if (typeof raw !== 'string') return null;
  const cleaned = raw.trim().toLowerCase();
  if (/^[0-9a-f]{16}$/.test(cleaned)) return cleaned;
  if (/^ib:[0-9a-f]{4}:[0-9a-f]{4}$/.test(cleaned)) return cleaned;
  return null;
}

export function isValidRawX25519KeyB64(b64: string | null | undefined): boolean {
  if (typeof b64 !== 'string') return false;
  try {
    const buf = Buffer.from(b64.trim(), 'base64');
    return buf.length === 32;
  } catch {
    return false;
  }
}

export function importX25519PublicKey(publicKeyB64: string): crypto.KeyObject {
  const raw = Buffer.from(publicKeyB64.trim(), 'base64');
  if (raw.length !== 32) {
    throw new Error('X25519 public key must be 32 raw bytes (base64)');
  }
  return crypto.createPublicKey({
    key: Buffer.concat([X25519_SPKI_PREFIX, raw]),
    format: 'der',
    type: 'spki',
  });
}

export function importX25519PrivateKey(privateKeyB64: string): crypto.KeyObject {
  const raw = Buffer.from(privateKeyB64.trim(), 'base64');
  if (raw.length !== 32) {
    throw new Error('X25519 private key must be 32 raw bytes (base64)');
  }
  return crypto.createPrivateKey({
    key: Buffer.concat([X25519_PKCS8_PREFIX, raw]),
    format: 'der',
    type: 'pkcs8',
  });
}

export function buildOmbAad(issuerIdHex: string, eidHex: string): Buffer {
  return Buffer.from(`omb-v0.1|${issuerIdHex.toLowerCase()}|${eidHex.toLowerCase()}`, 'utf8');
}

/**
 * Deterministic 30-bit iBeacon mapping from a 64-bit rotating EID for legacy fixed gateways.
 * Major range: 0xC000..0xFFFF (49152..65535), Minor range: 0x0000..0xFFFF (0..65535).
 */
export function deriveKyoceraAppIBeacon(eidHex: string): {
  major: number;
  minor: number;
  majorHex: string;
  minorHex: string;
} | null {
  const cleaned = eidHex.trim().toLowerCase();
  if (!/^[0-9a-f]{16}$/.test(cleaned)) return null;
  const b0 = Number.parseInt(cleaned.slice(0, 2), 16);
  const b1 = Number.parseInt(cleaned.slice(2, 4), 16);
  const b2 = Number.parseInt(cleaned.slice(4, 6), 16);
  const b3 = Number.parseInt(cleaned.slice(6, 8), 16);
  const major = 0xc000 | (((b0 & 0x3f) << 8) | b1);
  const minor = (b2 << 8) | b3;
  return {
    major,
    minor,
    majorHex: major.toString(16).toUpperCase().padStart(4, '0'),
    minorHex: minor.toString(16).toUpperCase().padStart(4, '0'),
  };
}

/**
 * E2EE seal (`omb-x25519-aes256gcm-v1`):
 * sealed = ephPub(32) || nonce(12) || tag(16) || ciphertext
 */
export function encryptOmbSighting(params: {
  issuerId: string;
  eidHex: string;
  recipientPublicKeyB64: string;
  payload: OmbPlaintextPayload;
}): string {
  const issuerId = normalizeIssuerId(params.issuerId);
  const eidHex = normalizeEidHex(params.eidHex);
  if (!issuerId || !eidHex) {
    throw new Error('Invalid issuerId or eidHex');
  }
  const recipientPubRaw = Buffer.from(params.recipientPublicKeyB64.trim(), 'base64');
  if (recipientPubRaw.length !== 32) {
    throw new Error('recipientPublicKeyB64 must decode to 32 bytes');
  }
  const recipientPub = importX25519PublicKey(params.recipientPublicKeyB64);
  const { publicKey: ephPub, privateKey: ephPriv } = crypto.generateKeyPairSync('x25519');
  const ephPubRaw = ephPub.export({ format: 'der', type: 'spki' }).subarray(-32);

  const ss = crypto.diffieHellman({ privateKey: ephPriv, publicKey: recipientPub });
  const aad = buildOmbAad(issuerId, eidHex);
  const salt = Buffer.concat([ephPubRaw, recipientPubRaw]);
  const key = Buffer.from(crypto.hkdfSync('sha256', ss, salt, aad, 32));
  const nonce = crypto.randomBytes(12);

  const cipher = crypto.createCipheriv('aes-256-gcm', key, nonce);
  cipher.setAAD(aad);
  const plaintext = Buffer.from(JSON.stringify(params.payload), 'utf8');
  const ciphertext = Buffer.concat([cipher.update(plaintext), cipher.final()]);
  const tag = cipher.getAuthTag();

  return Buffer.concat([ephPubRaw, nonce, tag, ciphertext]).toString('base64');
}

export function decryptOmbSighting(params: {
  issuerId: string;
  eidHex: string;
  recipientPrivateKeyB64: string;
  recipientPublicKeyB64: string;
  sealedB64: string;
}): OmbPlaintextPayload {
  const issuerId = normalizeIssuerId(params.issuerId);
  const eidHex = normalizeEidHex(params.eidHex);
  if (!issuerId || !eidHex) {
    throw new Error('Invalid issuerId or eidHex');
  }
  const blob = Buffer.from(params.sealedB64.trim(), 'base64');
  if (blob.length < OMB_MIN_SEALED_BYTES || blob.length > OMB_MAX_SEALED_BYTES) {
    throw new Error('Invalid sealed payload length');
  }
  const ephPubRaw = blob.subarray(0, 32);
  const nonce = blob.subarray(32, 44);
  const tag = blob.subarray(44, 60);
  const ciphertext = blob.subarray(60);

  const recipientPubRaw = Buffer.from(params.recipientPublicKeyB64.trim(), 'base64');
  if (recipientPubRaw.length !== 32) {
    throw new Error('recipientPublicKeyB64 must decode to 32 bytes');
  }
  const ephPub = crypto.createPublicKey({
    key: Buffer.concat([X25519_SPKI_PREFIX, ephPubRaw]),
    format: 'der',
    type: 'spki',
  });
  const recipientPriv = importX25519PrivateKey(params.recipientPrivateKeyB64);

  const ss = crypto.diffieHellman({ privateKey: recipientPriv, publicKey: ephPub });
  const aad = buildOmbAad(issuerId, eidHex);
  const salt = Buffer.concat([ephPubRaw, recipientPubRaw]);
  const key = Buffer.from(crypto.hkdfSync('sha256', ss, salt, aad, 32));

  const decipher = crypto.createDecipheriv('aes-256-gcm', key, nonce);
  decipher.setAAD(aad);
  decipher.setAuthTag(tag);
  const plaintext = Buffer.concat([decipher.update(ciphertext), decipher.final()]).toString('utf8');
  return JSON.parse(plaintext) as OmbPlaintextPayload;
}

export function roundTo15MinIso(input?: string | Date | number | null): string {
  const ms =
    input instanceof Date
      ? input.getTime()
      : typeof input === 'number' && Number.isFinite(input)
        ? input
        : typeof input === 'string' && !Number.isNaN(Date.parse(input))
          ? Date.parse(input)
          : Date.now();
  const bucketMs = Math.floor(ms / 900_000) * 900_000;
  return new Date(bucketMs).toISOString();
}

export function pruneExpiredOmbSightings(db: DatabaseSync, nowIso = new Date().toISOString()): number {
  const res = db.prepare('DELETE FROM omb_sightings WHERE expires_at <= ?').run(nowIso);
  return Number(res.changes);
}

export function listPublicIssuers(db: DatabaseSync): PublicOmbIssuer[] {
  const rows = db
    .prepare(`
      SELECT issuer_id, name, website_url, key_id, public_key_b64, enc_scheme, is_sandbox, status, updated_at
      FROM omb_issuers
      WHERE status = 'active'
      ORDER BY issuer_id ASC
    `)
    .all() as Array<{
    issuer_id: string;
    name: string;
    website_url: string | null;
    key_id: string;
    public_key_b64: string;
    enc_scheme: string;
    is_sandbox: number;
    status: string;
    updated_at: string;
  }>;

  return rows.map((r) => ({
    issuerId: r.issuer_id,
    name: r.name,
    websiteUrl: r.website_url,
    keyId: r.key_id,
    publicKeyB64: r.public_key_b64,
    encScheme: r.enc_scheme,
    isSandbox: r.is_sandbox === 1,
    status: r.status,
    updatedAt: r.updated_at,
  }));
}

export function getOmbIssuerRecord(
  db: DatabaseSync,
  issuerId: string,
): {
  issuer_id: string;
  name: string;
  key_id: string;
  public_key_b64: string;
  enc_scheme: string;
  api_key_hash: string | null;
  is_sandbox: number;
  status: string;
} | null {
  const row = db
    .prepare(`
      SELECT issuer_id, name, key_id, public_key_b64, enc_scheme, api_key_hash, is_sandbox, status
      FROM omb_issuers
      WHERE issuer_id = ?
    `)
    .get(issuerId) as
    | {
        issuer_id: string;
        name: string;
        key_id: string;
        public_key_b64: string;
        enc_scheme: string;
        api_key_hash: string | null;
        is_sandbox: number;
        status: string;
      }
    | undefined;
  return row ?? null;
}

export function registerOmbIssuer(
  db: DatabaseSync,
  input: {
    issuerId: string;
    name: string;
    websiteUrl?: string | null;
    keyId: string;
    publicKeyB64: string;
    encScheme?: string;
    apiKeyHash?: string | null;
    isSandbox?: boolean;
    status?: 'active' | 'paused';
  },
): PublicOmbIssuer {
  const issuerId = normalizeIssuerId(input.issuerId);
  if (!issuerId) {
    throw new Error('issuerId must be a 4-hex-digit string between 0001 and feff');
  }
  const name = input.name.trim().slice(0, 100);
  if (!name) throw new Error('name is required');
  const keyId = input.keyId.trim().slice(0, 64);
  if (!keyId) throw new Error('keyId is required');
  if (!isValidRawX25519KeyB64(input.publicKeyB64)) {
    throw new Error('publicKeyB64 must be a base64-encoded 32-byte raw X25519 public key');
  }
  const websiteUrl = input.websiteUrl?.trim().slice(0, 240) || null;
  if (websiteUrl && !/^https?:\/\//i.test(websiteUrl)) {
    throw new Error('websiteUrl must start with http:// or https://');
  }
  const encScheme = (input.encScheme?.trim() || OMB_ENC_SCHEME).slice(0, 64);
  const status = input.status === 'paused' ? 'paused' : 'active';
  const isSandbox = input.isSandbox ? 1 : 0;
  const nowIso = new Date().toISOString();

  db.prepare(`
    INSERT INTO omb_issuers (
      issuer_id, name, website_url, key_id, public_key_b64, enc_scheme, api_key_hash, is_sandbox, status, created_at, updated_at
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
  `).run(
    issuerId,
    name,
    websiteUrl,
    keyId,
    input.publicKeyB64.trim(),
    encScheme,
    input.apiKeyHash ?? null,
    isSandbox,
    status,
    nowIso,
    nowIso,
  );

  return {
    issuerId,
    name,
    websiteUrl,
    keyId,
    publicKeyB64: input.publicKeyB64.trim(),
    encScheme,
    isSandbox: isSandbox === 1,
    status,
    updatedAt: nowIso,
  };
}

export function ingestOmbSightings(
  db: DatabaseSync,
  reporterSourceId: string,
  items: OmbSightingInput[],
  options?: { allowOnlySandbox?: boolean; ttlHours?: number; nowMs?: number },
): { accepted: number; deduped: number; rejected: number; reasons: string[] } {
  const nowMs = options?.nowMs ?? Date.now();
  const nowIso = new Date(nowMs).toISOString();
  const ttlHours = Math.max(1, Math.min(168, options?.ttlHours ?? OMB_DEFAULT_TTL_HOURS));
  const expiresIso = new Date(nowMs + ttlHours * 3600 * 1000).toISOString();

  pruneExpiredOmbSightings(db, nowIso);

  const insertStmt = db.prepare(`
    INSERT OR IGNORE INTO omb_sightings (
      issuer_id, eid_hex, reporter_source_id, enc_scheme, key_id, sealed_b64,
      observed_bucket, dedupe_hash, received_at, expires_at
    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
  `);

  let accepted = 0;
  let deduped = 0;
  let rejected = 0;
  const reasons = new Set<string>();

  for (const item of items.slice(0, OMB_MAX_SIGHTINGS_PER_REQUEST)) {
    const issuerId = normalizeIssuerId(item.issuerId);
    const eidHex = normalizeEidHex(item.eidHex);
    if (!issuerId || !eidHex) {
      rejected += 1;
      reasons.add('invalid_issuer_or_eid');
      continue;
    }
    if (options?.allowOnlySandbox && issuerId !== OMB_SANDBOX_ISSUER_ID) {
      rejected += 1;
      reasons.add('sandbox_only_without_auth');
      continue;
    }
    const issuer = getOmbIssuerRecord(db, issuerId);
    if (!issuer || issuer.status !== 'active') {
      rejected += 1;
      reasons.add('unknown_or_inactive_issuer');
      continue;
    }
    const encScheme = (item.encScheme?.trim() || OMB_ENC_SCHEME);
    if (encScheme !== issuer.enc_scheme) {
      rejected += 1;
      reasons.add('enc_scheme_mismatch');
      continue;
    }
    const keyId = item.keyId?.trim() || issuer.key_id;
    if (keyId !== issuer.key_id) {
      rejected += 1;
      reasons.add('key_id_mismatch');
      continue;
    }
    if (typeof item.sealedB64 !== 'string') {
      rejected += 1;
      reasons.add('missing_sealed_payload');
      continue;
    }
    const sealedClean = item.sealedB64.trim();
    let decodedLen = 0;
    try {
      decodedLen = Buffer.from(sealedClean, 'base64').length;
    } catch {
      rejected += 1;
      reasons.add('invalid_base64');
      continue;
    }
    if (decodedLen < OMB_MIN_SEALED_BYTES || decodedLen > OMB_MAX_SEALED_BYTES) {
      rejected += 1;
      reasons.add('invalid_sealed_length');
      continue;
    }

    const observedBucket = roundTo15MinIso(item.observedBucket);
    const dedupeHash = crypto
      .createHash('sha256')
      .update(`${issuerId}|${eidHex}|${sealedClean}`)
      .digest('hex');

    const res = insertStmt.run(
      issuerId,
      eidHex,
      reporterSourceId.slice(0, 64),
      encScheme,
      keyId,
      sealedClean,
      observedBucket,
      dedupeHash,
      nowIso,
      expiresIso,
    );
    if (Number(res.changes) > 0) {
      accepted += 1;
    } else {
      deduped += 1;
    }
  }

  return { accepted, deduped, rejected, reasons: [...reasons] };
}

export function pullOmbSightings(
  db: DatabaseSync,
  issuerId: string,
  afterSeq = 0,
  limit = 200,
): { sightings: OmbSightingRow[]; nextCursor: number } {
  const nowIso = new Date().toISOString();
  pruneExpiredOmbSightings(db, nowIso);

  const safeAfter = Math.max(0, Math.floor(Number.isFinite(afterSeq) ? afterSeq : 0));
  const safeLimit = Math.max(1, Math.min(500, Math.floor(Number.isFinite(limit) ? limit : 200)));

  const rows = db
    .prepare(`
      SELECT seq, issuer_id, eid_hex, reporter_source_id, enc_scheme, key_id,
             sealed_b64, observed_bucket, received_at, expires_at
      FROM omb_sightings
      WHERE issuer_id = ? AND seq > ? AND expires_at > ?
      ORDER BY seq ASC
      LIMIT ?
    `)
    .all(issuerId, safeAfter, nowIso, safeLimit) as Array<{
    seq: number;
    issuer_id: string;
    eid_hex: string;
    reporter_source_id: string;
    enc_scheme: string;
    key_id: string;
    sealed_b64: string;
    observed_bucket: string;
    received_at: string;
    expires_at: string;
  }>;

  const sightings: OmbSightingRow[] = rows.map((r) => ({
    seq: r.seq,
    issuerId: r.issuer_id,
    eidHex: r.eid_hex,
    reporterSourceId: r.reporter_source_id,
    encScheme: r.enc_scheme,
    keyId: r.key_id,
    sealedB64: r.sealed_b64,
    observedBucket: r.observed_bucket,
    receivedAt: r.received_at,
    expiresAt: r.expires_at,
  }));

  const nextCursor = sightings.length > 0 ? sightings[sightings.length - 1]!.seq : safeAfter;
  return { sightings, nextCursor };
}

export function getOmbStats(db: DatabaseSync): OmbStats {
  const nowIso = new Date().toISOString();
  pruneExpiredOmbSightings(db, nowIso);

  const issuersRow = db
    .prepare(`SELECT COUNT(*) AS cnt FROM omb_issuers WHERE status = 'active'`)
    .get() as { cnt: number };
  const sandboxRow = db
    .prepare(`SELECT COUNT(*) AS cnt FROM omb_issuers WHERE issuer_id = ? AND status = 'active'`)
    .get(OMB_SANDBOX_ISSUER_ID) as { cnt: number };
  const sightingsRow = db
    .prepare(`SELECT COUNT(*) AS cnt, MAX(received_at) AS last_at FROM omb_sightings WHERE expires_at > ?`)
    .get(nowIso) as { cnt: number; last_at: string | null };

  return {
    specVersion: OMB_SPEC_VERSION,
    encScheme: OMB_ENC_SCHEME,
    ttlHours: OMB_DEFAULT_TTL_HOURS,
    activeIssuers: Number(issuersRow.cnt ?? 0),
    sandboxEnabled: Number(sandboxRow.cnt ?? 0) > 0,
    queuedSightings: Number(sightingsRow.cnt ?? 0),
    lastReceivedAt: sightingsRow.last_at ?? null,
  };
}
