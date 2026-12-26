import crypto from 'node:crypto';
import zlib from 'node:zlib';

export type CachedResponseEntry = {
  body: Buffer;
  gzip: Buffer;
  etag: string;
  contentType: string;
  createdAt: number;
};

export class SnapshotCache {
  private readonly maxEntries: number;
  private readonly ttlMs: number;
  private readonly map = new Map<string, CachedResponseEntry>();
  private version = 1;

  constructor(options: { maxEntries?: number; ttlMs?: number } = {}) {
    this.maxEntries = options.maxEntries ?? 128;
    this.ttlMs = options.ttlMs ?? 60_000;
  }

  getVersion(): number {
    return this.version;
  }

  invalidateAll(): void {
    this.version += 1;
    this.map.clear();
  }

  get(key: string): CachedResponseEntry | null {
    const fullKey = `v${this.version}:${key}`;
    const entry = this.map.get(fullKey);
    if (!entry) return null;
    if (Date.now() - entry.createdAt > this.ttlMs) {
      this.map.delete(fullKey);
      return null;
    }
    // Refresh insertion order for simple LRU behavior
    this.map.delete(fullKey);
    this.map.set(fullKey, entry);
    return entry;
  }

  set(key: string, bodyText: string, contentType: string): CachedResponseEntry {
    const fullKey = `v${this.version}:${key}`;
    const body = Buffer.from(bodyText, 'utf8');
    const gzip = zlib.gzipSync(body, { level: 6 });
    const etag = `"${crypto.createHash('sha1').update(body).digest('hex').slice(0, 16)}"`;
    const entry: CachedResponseEntry = {
      body,
      gzip,
      etag,
      contentType,
      createdAt: Date.now(),
    };
    this.map.set(fullKey, entry);
    while (this.map.size > this.maxEntries) {
      const oldestKey = this.map.keys().next().value;
      if (oldestKey === undefined) break;
      this.map.delete(oldestKey);
    }
    return entry;
  }
}

export function clientAcceptsGzip(headers: Headers): boolean {
  const enc = headers.get('accept-encoding') ?? '';
  return /\bgzip\b/i.test(enc);
}

export function etagMatches(headers: Headers, etag: string): boolean {
  const inm = headers.get('if-none-match');
  if (!inm) return false;
  if (inm.trim() === '*') return true;
  return inm
    .split(',')
    .map((part) => part.trim().replace(/^W\//, ''))
    .includes(etag);
}
