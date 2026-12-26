export type UpdateTag = 'HUB' | 'OMS' | 'OMB' | 'SDK';

export type UpdateItem = {
  id: string;
  date: string;
  tag: UpdateTag;
  titleJa: string;
  titleEn: string;
  summaryJa: string;
  summaryEn: string;
  href?: string;
};

export const UPDATES: UpdateItem[] = [
  {
    id: '2026-12-26-omb-v01-live-hub',
    date: '2026-12-26',
    tag: 'OMB',
    titleJa: 'OMB v0.1 技術仕様・E2EE 盲目郵便局ハブ・公開サンドボックス (0001) を公開',
    titleEn: 'Launched OMB v0.1 spec, E2EE Blind Post Office hub, and public sandbox (0001)',
    summaryJa:
      '事業者プレフィックス（2B issuer_id）＋ X25519 / AES-256-GCM の「盲目の郵便局」設計による OMB v0.1 仕様 (/beacon/spec) と稼働ハブ API (/api/v1/omb/*) を公開しました。ハブは位置情報を復号できず 72 時間で自動削除され、IBUKI (0100) が第 1 号参加者として接続します。',
    summaryEn:
      'Published the OMB v0.1 draft specification (/beacon/spec) and live Blind Post Office relay APIs (/api/v1/omb/*) with 2-byte issuer prefixes, X25519/AES-256-GCM E2EE, 72h automatic TTL, and unauthenticated public sandbox 0001. IBUKI (0100) connects as the first live issuer.',
    href: '/beacon/spec',
  },
  {
    id: '2026-12-26-global-globe-and-carriers',
    date: '2026-12-26',
    tag: 'OMS',
    titleJa: '統合電波マップを OpenStreetMap 3D 地球儀化し、世界中のキャリア正規化に対応',
    titleEn: 'Upgraded signal map to a global OpenStreetMap 3D globe with worldwide carrier normalization',
    summaryJa:
      '背景地図を国土地理院タイルから世界対応の OpenStreetMap ベクトルタイル（OpenFreeMap / MapLibre GL JS v5 球体投影・ライト/ダーク連動・地域ジャンプ）へ刷新し、キャリアコードも日本の後方互換を維持しつつ主要山岳地域の <iso2>-<operator> および汎用 ITU mccmnc:<5〜6桁> に対応しました。',
    summaryEn:
      'Switched the combined signal map to global OpenStreetMap vector tiles (OpenFreeMap) on a MapLibre GL JS v5 3D globe with light/dark sync and region jumps, and expanded carrier normalization to support global <iso2>-<operator> slugs and universal ITU mccmnc:<5-6 digits> codes.',
    href: '/signal',
  },
  {
    id: '2026-12-26-spec-and-cache',
    date: '2026-12-26',
    tag: 'OMS',
    titleJa: '技術仕様 (/signal/spec) を統合し、ETag・gzip スナップショットキャッシュを導入',
    titleEn: 'Consolidated authoritative /signal/spec and added ETag/gzip snapshot caching',
    summaryJa:
      'プライバシー 4 重ガード・OS 計測方式・先行事例比較・全フィールド表を /signal/spec に一本化し、読み取り API へインメモリ LRU キャッシュ・ETag (304)・gzip 圧縮および SQLite 読み取りチューニングを追加しました。',
    summaryEn:
      'Consolidated the 4-layer privacy safeguards, OS measurement notes, related projects, and full field reference into /signal/spec, and added LRU response caching, ETag (304), gzip compression, and SQLite read tuning.',
    href: '/signal/spec',
  },
  {
    id: '2026-12-26-omb-draft',
    date: '2026-12-26',
    tag: 'OMB',
    titleJa: 'Open Mountain Beacon (OMB) 準備会ドラフト趣意書を公開',
    titleEn: 'Published Open Mountain Beacon (OMB) Working Group Charter Draft',
    summaryJa:
      '圏外すれ違い・固定局見守り規格の理念と範囲境界をドラフトとして公開しました。正式な知財（FTO）・安全レビュー完了まで議論段階に限定して進めます。',
    summaryEn:
      'Published the draft charter and scope boundaries for the offline safety beacon working group. Discussion-only pending formal FTO and safety reviews.',
    href: '/beacon',
  },
  {
    id: '2026-12-26-expo-sdk',
    date: '2026-12-26',
    tag: 'SDK',
    titleJa: '中立 Expo 計測モジュール packages/oms-expo-signal を公開',
    titleEn: 'Released brand-neutral Expo module packages/oms-expo-signal',
    summaryJa:
      'Android（READ_PHONE_STATE 不要の TelephonyManager）および iOS（公開 NWPathMonitor のみ）で匿名 OMS サンプルを取得できる Apache-2.0 モジュールを公開しました。',
    summaryEn:
      'Released an Apache-2.0 Expo native module capturing anonymous OMS cellular samples on Android (no READ_PHONE_STATE) and iOS (public NWPathMonitor only).',
    href: 'https://github.com/ondinc/open-mountain/tree/main/packages/oms-expo-signal',
  },
  {
    id: '2026-12-26-oms-v01-api',
    date: '2026-12-26',
    tag: 'OMS',
    titleJa: 'OMS v0.1 双方向 API と 0.0001°（約11m × 9m）メッシュ仕様を公開',
    titleEn: 'Launched OMS v0.1 two-way APIs and 0.0001° (~11m × 9m) grid spec',
    summaryJa:
      'CC0-1.0 の GeoJSON / NDJSON 公開 API に加え、ソース分離保存・Push Ingest API・HTTPS Pull フェデレーション（SSRF 対策付き）・開発不要のスポット報告を追加しました。',
    summaryEn:
      'Added source-isolated storage, Push Ingest API, SSRF-safe HTTPS pull federation, and rate-limited manual spot reports alongside CC0-1.0 GeoJSON/NDJSON exports.',
    href: '/signal',
  },
  {
    id: '2026-12-26-hub-launch',
    date: '2026-12-26',
    tag: 'HUB',
    titleJa: 'Open Mountain Network 中立ハブと OSS リポジトリを開設',
    titleEn: 'Opened Open Mountain Network neutral hub & Apache-2.0 repository',
    summaryJa:
      '1社に囲い込まず複数アプリ・山小屋・大会・自治体で共有するための中立ハブを公開し、全ソースコードを Apache-2.0（github.com/ondinc/open-mountain）で公開しました。',
    summaryEn:
      'Launched the neutral hub to share mountain safety layers across apps, huts, races, and authorities, with full source code under Apache-2.0.',
    href: 'https://github.com/ondinc/open-mountain',
  },
];

function escXml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

export function renderUpdatesRss(baseUrl: string): string {
  const cleanBase = baseUrl.replace(/\/+$/, '');
  const itemsXml = UPDATES.map((item) => {
    const link = item.href
      ? item.href.startsWith('http')
        ? item.href
        : `${cleanBase}${item.href}`
      : `${cleanBase}/updates#${item.id}`;
    const pubDate = new Date(`${item.date}T00:00:00Z`).toUTCString();
    return `    <item>
      <title>${escXml(`[${item.tag}] ${item.titleJa}`)}</title>
      <link>${escXml(link)}</link>
      <guid isPermaLink="false">${escXml(item.id)}</guid>
      <pubDate>${escXml(pubDate)}</pubDate>
      <description>${escXml(item.summaryJa)}</description>
    </item>`;
  }).join('\n');

  return `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
  <channel>
    <title>Open Mountain Network Updates</title>
    <link>${escXml(cleanBase)}/updates</link>
    <description>Changelog and announcements for Open Mountain Network (OMS &amp; OMB).</description>
    <language>ja</language>
    <atom:link href="${escXml(cleanBase)}/feed.xml" rel="self" type="application/rss+xml" />
${itemsXml}
  </channel>
</rss>
`;
}
