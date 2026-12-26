import {
  OMS_DISCLAIMER_EN,
  OMS_DISCLAIMER_JA,
  OMS_LICENSE,
  OMS_SPEC_VERSION,
  type ContributorSummary,
} from './oms.js';

export type Locale = 'ja' | 'en';

export type HubStatsView = {
  totalCells: number;
  totalSamples: number;
  byCarrier: Record<'docomo' | 'au' | 'softbank' | 'rakuten' | 'unknown', number>;
  activeSources: number;
  registeredSources: number;
  lastObservedDate: string | null;
};

function esc(value: string | number | null | undefined): string {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function tx(locale: Locale, ja: string, en: string): string {
  return locale === 'en' ? en : ja;
}

const SHARED_CSS = `
:root {
  --bg: #f6f6f2;
  --surface: #ffffff;
  --surface-subtle: #f0f1ec;
  --border: #dfe2d8;
  --text: #1c221d;
  --muted: #58635a;
  --accent: #1d7a42;
  --accent-bg: #e7f4ec;
  --warn-bg: #fff8e6;
  --warn-border: #ead28d;
  --warn-text: #735107;
  --offline: #dc2626;
  --weak: #d97706;
  --good: #16a34a;
  --shadow: 0 1px 3px rgba(15, 25, 18, 0.06);
}
html[data-theme="dark"] {
  --bg: #111412;
  --surface: #181c19;
  --surface-subtle: #202521;
  --border: #2c332d;
  --text: #edf1ee;
  --muted: #9aa69c;
  --accent: #4ade80;
  --accent-bg: rgba(74, 222, 128, 0.14);
  --warn-bg: rgba(245, 179, 35, 0.12);
  --warn-border: rgba(245, 179, 35, 0.34);
  --warn-text: #fcd34d;
  --shadow: none;
}
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body {
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Hiragino Sans", "Noto Sans JP", sans-serif;
  background: var(--bg);
  color: var(--text);
  line-height: 1.6;
  -webkit-font-smoothing: antialiased;
}
a { color: var(--accent); text-decoration: none; }
a:hover { text-decoration: underline; }
.wrap { max-width: 1080px; margin: 0 auto; padding: 0 20px; }
header {
  position: sticky;
  top: 0;
  z-index: 40;
  background: var(--surface);
  border-bottom: 1px solid var(--border);
}
.nav {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-height: 60px;
  flex-wrap: wrap;
  padding: 8px 0;
}
.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--text);
  font-weight: 800;
  font-size: 16px;
  letter-spacing: -0.02em;
  text-decoration: none;
}
.brand:hover { text-decoration: none; }
.nav-links {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.nav-links a, .nav-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 12px;
  border-radius: 999px;
  font-size: 13px;
  font-weight: 600;
  color: var(--muted);
  border: 1px solid transparent;
  background: transparent;
  cursor: pointer;
  text-decoration: none;
}
.nav-links a:hover, .nav-btn:hover { background: var(--surface-subtle); color: var(--text); text-decoration: none; }
.nav-links a.active { background: var(--accent-bg); color: var(--accent); }
.nav-btn { border-color: var(--border); color: var(--text); }
main { padding: 28px 0 64px; }
.hero {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 18px;
  padding: 32px 28px;
  box-shadow: var(--shadow);
}
.eyebrow {
  display: inline-block;
  padding: 4px 10px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 700;
  background: var(--accent-bg);
  color: var(--accent);
  margin-bottom: 12px;
}
h1 { margin: 0 0 10px; font-size: clamp(26px, 4vw, 38px); line-height: 1.2; letter-spacing: -0.02em; }
h2 { margin: 0 0 10px; font-size: 20px; letter-spacing: -0.015em; }
h3 { margin: 0 0 8px; font-size: 15px; }
p { margin: 0 0 12px; }
.lead { font-size: 16px; color: var(--muted); max-width: 720px; }
.actions { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 20px; }
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 9px 16px;
  border-radius: 10px;
  font-size: 14px;
  font-weight: 700;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
  cursor: pointer;
  text-decoration: none;
}
.btn:hover { background: var(--surface-subtle); text-decoration: none; }
.btn-primary { background: var(--accent); border-color: var(--accent); color: #ffffff; }
html[data-theme="dark"] .btn-primary { color: #071b0e; }
.btn-primary:hover { opacity: 0.92; background: var(--accent); }
.grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 14px; margin-top: 18px; }
.grid-2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; margin-top: 18px; }
.stats-row { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; margin-top: 18px; }
@media (max-width: 800px) {
  .grid-3, .grid-2, .stats-row { grid-template-columns: 1fr; }
  .hero { padding: 22px 18px; }
}
.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 16px;
  padding: 20px;
  box-shadow: var(--shadow);
}
.stat-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 14px;
  padding: 16px;
}
.stat-label { font-size: 12px; color: var(--muted); font-weight: 600; }
.stat-val { font-size: 26px; font-weight: 800; margin-top: 4px; letter-spacing: -0.02em; }
.badge {
  display: inline-block;
  font-size: 11px;
  font-weight: 700;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--surface-subtle);
  color: var(--muted);
}
.badge-ok { background: var(--accent-bg); color: var(--accent); }
.badge-warn { background: var(--warn-bg); color: var(--warn-text); border: 1px solid var(--warn-border); }
.notice {
  background: var(--warn-bg);
  border: 1px solid var(--warn-border);
  color: var(--warn-text);
  border-radius: 14px;
  padding: 14px 16px;
  font-size: 13.5px;
  margin-top: 16px;
}
.section { margin-top: 22px; }
.table-wrap { overflow-x: auto; }
table { width: 100%; border-collapse: collapse; font-size: 13.5px; }
th, td { text-align: left; padding: 10px 8px; border-bottom: 1px solid var(--border); }
th { font-size: 12px; color: var(--muted); font-weight: 700; }
.num { text-align: right; font-variant-numeric: tabular-nums; }
pre {
  background: #141916;
  color: #e4ede6;
  border-radius: 12px;
  padding: 14px 16px;
  overflow-x: auto;
  font-size: 12.5px;
  line-height: 1.5;
  margin: 10px 0 0;
}
code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 0.92em;
}
.chips { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 10px; }
.chip {
  padding: 5px 11px;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
}
.chip.active { background: var(--accent); border-color: var(--accent); color: #ffffff; }
html[data-theme="dark"] .chip.active { color: #071b0e; }
#oms-map {
  width: 100%;
  height: 440px;
  border-radius: 14px;
  border: 1px solid var(--border);
  overflow: hidden;
  background: var(--surface-subtle);
}
.form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
@media (max-width: 640px) { .form-grid { grid-template-columns: 1fr; } }
label { display: block; font-size: 12px; font-weight: 700; color: var(--muted); margin-bottom: 4px; }
input, select, textarea {
  width: 100%;
  padding: 9px 11px;
  border-radius: 9px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text);
  font-size: 14px;
  font-family: inherit;
}
textarea { min-height: 76px; resize: vertical; }
.msg { font-size: 13px; margin-top: 8px; min-height: 18px; }
.msg-ok { color: var(--accent); font-weight: 600; }
.msg-err { color: var(--offline); font-weight: 600; }
.muted { color: var(--muted); }
.small { font-size: 12.5px; }
.legend { display: flex; flex-wrap: wrap; gap: 12px; font-size: 12px; color: var(--muted); margin-top: 8px; align-items: center; }
.dot { display: inline-block; width: 10px; height: 10px; border-radius: 999px; margin-right: 4px; vertical-align: middle; }
footer {
  border-top: 1px solid var(--border);
  padding: 24px 0 36px;
  font-size: 12.5px;
  color: var(--muted);
}
.footer-row { display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.maplibregl-popup-content {
  background: #ffffff;
  color: #1c221d;
  border-radius: 10px;
  padding: 10px 12px;
  font-size: 12px;
}
html[data-theme="dark"] .maplibregl-popup-content {
  background: #181c19;
  color: #edf1ee;
  border: 1px solid #2c332d;
}
`;

const THEME_INIT_SCRIPT = `(function(){try{var t=localStorage.getItem('omn-theme');if(t==='dark'||t==='light'){document.documentElement.dataset.theme=t;}else{document.documentElement.dataset.theme='light';}}catch(e){document.documentElement.dataset.theme='light';}})();`;

const THEME_TOGGLE_SCRIPT = `
document.getElementById('theme-toggle')?.addEventListener('click',function(){
  var r=document.documentElement;
  var next=r.dataset.theme==='dark'?'light':'dark';
  r.dataset.theme=next;
  try{localStorage.setItem('omn-theme',next);}catch(e){}
});
`;

function logoSvg(): string {
  return `<svg width="26" height="26" viewBox="0 0 28 28" fill="none" aria-hidden="true">
    <rect width="28" height="28" rx="8" fill="#1d7a42"/>
    <path d="M5 20L11.5 9L15.5 15.5L18.5 11.5L23 20H5Z" fill="#ffffff"/>
    <circle cx="19.5" cy="7.5" r="2" fill="#86efac"/>
  </svg>`;
}

function layoutShell(params: {
  locale: Locale;
  title: string;
  active: 'home' | 'signal' | 'beacon';
  githubRepoUrl: string;
  extraHead?: string;
  extraScript?: string;
  body: string;
}): string {
  const { locale, title, active, githubRepoUrl } = params;
  const altLang = locale === 'ja' ? 'en' : 'ja';
  const altLabel = locale === 'ja' ? 'EN' : '日本語';
  const q = locale === 'en' ? '?lang=en' : '';
  const path = active === 'home' ? '/' : active === 'signal' ? '/signal' : '/beacon';

  return `<!DOCTYPE html>
<html lang="${locale}" data-theme="light">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>${esc(title)}</title>
  <meta name="description" content="${esc(
    tx(
      locale,
      'Open Mountain Network — 携帯電波オープンデータ (OMS) と圏外安全ビーコン構想 (OMB) の中立ハブ。',
      'Open Mountain Network — Neutral hub for Open Mountain Signal (OMS) cellular data and Open Mountain Beacon (OMB) working group draft.',
    ),
  )}" />
  <script>${THEME_INIT_SCRIPT}</script>
  ${params.extraHead ?? ''}
  <style>${SHARED_CSS}</style>
</head>
<body>
  <header>
    <div class="wrap nav">
      <a class="brand" href="/${q}">
        ${logoSvg()}
        <span>Open Mountain Network</span>
      </a>
      <nav class="nav-links" aria-label="Main">
        <a href="/${q}" class="${active === 'home' ? 'active' : ''}">${tx(locale, '概要', 'Overview')}</a>
        <a href="/signal${q}" class="${active === 'signal' ? 'active' : ''}">${tx(locale, '電波ハブ (OMS)', 'Signal Hub (OMS)')}</a>
        <a href="/beacon${q}" class="${active === 'beacon' ? 'active' : ''}">${tx(locale, 'ビーコン (OMB)', 'Beacon (OMB)')}</a>
        <a href="${esc(githubRepoUrl)}" target="_blank" rel="noopener noreferrer">GitHub ↗</a>
        <a href="${path}?lang=${altLang}" class="nav-btn">${altLabel}</a>
        <button id="theme-toggle" type="button" class="nav-btn" aria-label="Toggle theme">◐</button>
      </nav>
    </div>
  </header>
  <main class="wrap">
    ${params.body}
  </main>
  <footer>
    <div class="wrap footer-row">
      <div>
        <strong>Open Mountain Network</strong> · ${tx(locale, 'コード', 'Code')}: Apache-2.0 · ${tx(locale, 'OMSデータ', 'OMS Data')}: ${OMS_LICENSE}
      </div>
      <div>
        ${tx(
          locale,
          '暫定事務局・インフラ提供: 株式会社OND（中立運営委員会へ移管可能な構成）',
          'Initial Maintainer: OND Inc. (structured for transfer to a neutral steering committee)',
        )}
      </div>
    </div>
  </footer>
  <script>${THEME_TOGGLE_SCRIPT}${params.extraScript ?? ''}</script>
</body>
</html>`;
}

export function renderHomePage(params: {
  locale: Locale;
  baseUrl: string;
  githubRepoUrl: string;
  stats: HubStatsView;
}): string {
  const { locale, stats, githubRepoUrl } = params;
  const q = locale === 'en' ? '?lang=en' : '';

  const body = `
    <section class="hero">
      <span class="eyebrow">Open Mountain Network</span>
      <h1>${tx(
        locale,
        '山の「生きている安全レイヤー」を、みんなで開く。',
        'Open, neutral safety layers for the mountains.',
      )}</h1>
      <p class="lead">${tx(
        locale,
        '静的な登山道は OpenStreetMap (OSM) に任せ、既存地図には載らない「実測の携帯電波分布 (OMS)」と「圏外すれ違い・固定局見守り規格 (OMB・構想)」を、1社に囲い込まず複数アプリ・山小屋・大会・自治体で共有するための中立オープンハブです。',
        'Static trails belong in OpenStreetMap (OSM). Open Mountain Network hosts the missing live mountain safety layers — real-world cellular signal coverage (OMS) and the draft offline proximity beacon protocol (OMB) — openly shared across apps, huts, races, and local authorities.',
      )}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/signal${q}">${tx(locale, '電波マップ・ハブを開く (OMS)', 'Open Signal Hub (OMS)')}</a>
        <a class="btn" href="/beacon${q}">${tx(locale, 'ビーコン構想を読む (OMB Draft)', 'Read Beacon Draft (OMB)')}</a>
        <a class="btn" href="${esc(githubRepoUrl)}" target="_blank" rel="noopener noreferrer">${tx(locale, 'OSS リポジトリ', 'OSS Repository')} ↗</a>
      </div>
    </section>

    <section class="stats-row" aria-label="OMS Hub Stats">
      <div class="stat-card">
        <div class="stat-label">${tx(locale, '集約メッシュ数 (約11m四方)', 'Aggregated Cells (~11m)')}</div>
        <div class="stat-val">${stats.totalCells.toLocaleString()}</div>
      </div>
      <div class="stat-card">
        <div class="stat-label">${tx(locale, '総サンプル数', 'Total Samples')}</div>
        <div class="stat-val">${stats.totalSamples.toLocaleString()}</div>
      </div>
      <div class="stat-card">
        <div class="stat-label">${tx(locale, '参加ソース数', 'Active Sources')}</div>
        <div class="stat-val">${stats.registeredSources.toLocaleString()}</div>
      </div>
      <div class="stat-card">
        <div class="stat-label">${tx(locale, '最終観測日', 'Last Observed')}</div>
        <div class="stat-val" style="font-size:20px; padding-top:6px;">${esc(stats.lastObservedDate ?? '—')}</div>
      </div>
    </section>

    <section class="grid-3">
      <div class="card">
        <span class="badge">${tx(locale, '既存標準', 'Existing Standard')}</span>
        <h3 style="margin-top:8px;">OpenStreetMap (OSM)</h3>
        <p class="muted small">${tx(
          locale,
          '登山道・林道・地物などの静的ジオメトリ。自前で重複DBを作らず、OSMを利用・還元します。',
          'Static trail geometry and terrain features. We reuse and contribute back to OSM instead of duplicating it.',
        )}</p>
        <p class="small"><a href="https://www.openstreetmap.org/" target="_blank" rel="noopener noreferrer">openstreetmap.org ↗</a></p>
      </div>
      <div class="card">
        <span class="badge badge-ok">${tx(locale, '稼働中 · CC0-1.0', 'Live · CC0-1.0')}</span>
        <h3 style="margin-top:8px;">Open Mountain Signal (OMS)</h3>
        <p class="muted small">${tx(
          locale,
          '登山者・ランナー・山小屋の実測から集約する携帯電波メッシュ。双方向 API（取得・Push投入・Pull連携）で誰でも参加できます。',
          'Real-world cellular reception mesh aggregated from hikers, runners, huts, and partner apps via open read, push ingest, and pull federation APIs.',
        )}</p>
        <p class="small"><a href="/signal${q}">${tx(locale, 'マップと参加方法 →', 'Explore map & participate →')}</a></p>
      </div>
      <div class="card">
        <span class="badge badge-warn">${tx(locale, '準備会ドラフト', 'WG Draft')}</span>
        <h3 style="margin-top:8px;">Open Mountain Beacon (OMB)</h3>
        <p class="muted small">${tx(
          locale,
          '雪崩ビーコン457kHzの現代版を目指す、圏外すれ違い・固定局見守り規格の構想。知財・安全レビュー完了まで議論段階に限定します。',
          'Working group draft for an interoperable offline safety beacon ("digital 457 kHz"). Remains discussion-only pending formal patent FTO and safety reviews.',
        )}</p>
        <p class="small"><a href="/beacon${q}">${tx(locale, '理念と境界を読む →', 'Read charter & scope →')}</a></p>
      </div>
    </section>

    <section class="section card">
      <h2>${tx(locale, 'なぜ「中立ハブ × CC0-1.0」なのか', 'Why a Neutral Hub with CC0-1.0?')}</h2>
      <div class="grid-2" style="margin-top:10px;">
        <div>
          <h3>${tx(locale, '1. 囲い込みなし・ロックインなし', '1. No Lock-In')}</h3>
          <p class="muted small">${tx(
            locale,
            'ハブ本体は Apache-2.0 のオープンソース、OMS データは CC0-1.0 で全量ダウンロード可能。立ち上げ期は株式会社OND（IBUKI）が暫定事務局を担いますが、IBUKI も参加ソースの1つ（source_id: ibuki）として並列に扱います。',
            'The hub server is Apache-2.0 open source and OMS data is CC0-1.0 with full bulk export. OND Inc. (IBUKI) serves as the initial maintainer, while IBUKI participates as just one source (source_id: ibuki).',
          )}</p>
        </div>
        <div>
          <h3>${tx(locale, '2. 集めるほど価値が増える双方向構造', '2. Two-Way Network Effect')}</h3>
          <p class="muted small">${tx(
            locale,
            '一方的に出すだけでなく、他アプリからの匿名セル差分 Push、山小屋・ガイドの手動スポット報告、公開フィードの Pull 連携を受け付けて合算し、全参加者に返します。',
            'Rather than one-way publishing, the hub accepts anonymous cell deltas via Push API, manual spot reports from huts and guides, and HTTPS federation feeds — merging everything for everyone.',
          )}</p>
        </div>
      </div>
    </section>
  `;

  return layoutShell({
    locale,
    title: 'Open Mountain Network — OMS & OMB Open Hub',
    active: 'home',
    githubRepoUrl,
    body,
  });
}

export function renderSignalHubPage(params: {
  locale: Locale;
  baseUrl: string;
  githubRepoUrl: string;
  stats: HubStatsView;
  contributors: ContributorSummary[];
}): string {
  const { locale, baseUrl, githubRepoUrl, stats, contributors } = params;
  const geojsonUrl = `${baseUrl}/api/v1/signal.geojson`;
  const ndjsonUrl = `${baseUrl}/api/v1/signal.ndjson`;
  const ingestUrl = `${baseUrl}/api/v1/signal/ingest`;

  const contributorRows = contributors
    .map(
      (c) => `<tr>
        <td>${c.websiteUrl ? `<a href="${esc(c.websiteUrl)}" target="_blank" rel="noopener noreferrer">${esc(c.name)}</a>` : esc(c.name)} <span class="muted small">(${esc(c.id)})</span></td>
        <td><span class="badge">${esc(c.kind)}</span></td>
        <td class="num">${c.cellCount.toLocaleString()}</td>
        <td class="num">${c.sampleCount.toLocaleString()}</td>
        <td>${esc(c.lastObservedDate ?? '—')}</td>
      </tr>`,
    )
    .join('');

  const body = `
    <section class="hero">
      <span class="eyebrow">OMS v${OMS_SPEC_VERSION} · ${OMS_LICENSE}</span>
      <h1>${tx(locale, 'Open Mountain Signal (OMS) 電波ハブ', 'Open Mountain Signal (OMS) Hub')}</h1>
      <p class="lead">${tx(
        locale,
        '登山道・稜線・谷での実測携帯電波メッシュ（0.0001° ≒ 約11m × 9m）を集約・公開する双方向ハブです。未測定地点は補間せず空白のままにし、誤認を防ぎます。',
        'Two-way hub aggregating real-world mountain cellular signal measurements at 0.0001° (~11m × 9m) resolution. Unmeasured terrain stays blank to avoid false confidence.',
      )}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/api/v1/signal.geojson?download=1">GeoJSON ${tx(locale, 'ダウンロード', 'Download')}</a>
        <a class="btn" href="/api/v1/signal.ndjson?download=1">NDJSON ${tx(locale, 'ダウンロード', 'Download')}</a>
        <a class="btn" href="${esc(githubRepoUrl)}/blob/main/docs/oms-spec-v0.1.md" target="_blank" rel="noopener noreferrer">${tx(locale, '技術仕様', 'Spec')} ↗</a>
        <a class="btn" href="${esc(githubRepoUrl)}/tree/main/packages/oms-expo-signal" target="_blank" rel="noopener noreferrer">${tx(locale, '計測 SDK (Expo)', 'Expo Signal SDK')} ↗</a>
      </div>
    </section>

    <section class="section card">
      <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:8px; margin-bottom:10px;">
        <h2 style="margin:0;">${tx(locale, '統合電波マップ', 'Combined Signal Map')}</h2>
        <span class="muted small">${tx(locale, 'セル数', 'Cells')}: <strong id="map-cell-count">${stats.totalCells.toLocaleString()}</strong> · ${tx(locale, 'サンプル数', 'Samples')}: <strong id="map-sample-count">${stats.totalSamples.toLocaleString()}</strong></span>
      </div>
      <div class="chips" role="group" aria-label="Carrier filter">
        <button class="chip active" data-carrier="all">${tx(locale, 'すべて', 'All')}</button>
        <button class="chip" data-carrier="docomo">docomo</button>
        <button class="chip" data-carrier="au">au</button>
        <button class="chip" data-carrier="softbank">SoftBank</button>
        <button class="chip" data-carrier="rakuten">Rakuten</button>
      </div>
      <div id="oms-map" aria-label="Open Mountain Signal Map"></div>
      <div class="legend">
        <span><span class="dot" style="background:#16a34a;"></span>${tx(locale, '良好 (good)', 'Good')}</span>
        <span><span class="dot" style="background:#d97706;"></span>${tx(locale, '不安定 (weak)', 'Weak')}</span>
        <span><span class="dot" style="background:#dc2626;"></span>${tx(locale, '圏外 (offline)', 'Offline')}</span>
        <span>${tx(locale, '※ 地図をクリックすると下のスポット報告に座標が入ります', 'Tip: Click the map to prefill coordinates in the Spot Report form below')}</span>
      </div>
    </section>

    <section class="section card">
      <h2>${tx(locale, '参加ソース・コントリビューター', 'Contributors & Active Sources')}</h2>
      <p class="muted small">${tx(
        locale,
        '提供元 (source_id) ごとに分離保存し、公開 API で合算配信しています。スパムや計測異常時は該当ソースのみ即時に隔離できます。',
        'Data is stored per source_id and merged on read. If a source experiences faulty readings or abuse, it can be paused instantly without affecting others.',
      )}</p>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>${tx(locale, '提供元', 'Source')}</th>
              <th>${tx(locale, '種別', 'Kind')}</th>
              <th class="num">${tx(locale, 'セル数', 'Cells')}</th>
              <th class="num">${tx(locale, 'サンプル数', 'Samples')}</th>
              <th>${tx(locale, '最終観測日', 'Last Observed')}</th>
            </tr>
          </thead>
          <tbody id="contributors-tbody">
            ${contributorRows}
          </tbody>
        </table>
      </div>
    </section>

    <section class="section grid-2">
      <div class="card">
        <h2>${tx(locale, 'スポット報告（開発不要）', 'Quick Spot Report')}</h2>
        <p class="muted small">${tx(
          locale,
          '山小屋前・分岐・山頂などでの実測を1点から匿名投稿できます（個人情報は保存しません）。',
          'Submit a single anonymous field observation (hut, ridge, junction). No personal data is stored.',
        )}</p>
        <form id="spot-form">
          <div class="form-grid">
            <div>
              <label for="spot-lat">${tx(locale, '緯度 (Latitude)', 'Latitude')}</label>
              <input id="spot-lat" name="lat" type="number" step="0.0001" required placeholder="35.0221" />
            </div>
            <div>
              <label for="spot-lon">${tx(locale, '経度 (Longitude)', 'Longitude')}</label>
              <input id="spot-lon" name="lon" type="number" step="0.0001" required placeholder="135.7964" />
            </div>
            <div>
              <label for="spot-carrier">${tx(locale, 'キャリア', 'Carrier')}</label>
              <select id="spot-carrier" name="carrier">
                <option value="docomo">docomo</option>
                <option value="au">au</option>
                <option value="softbank">SoftBank</option>
                <option value="rakuten">Rakuten</option>
                <option value="unknown">${tx(locale, '不明', 'Unknown')}</option>
              </select>
            </div>
            <div>
              <label for="spot-status">${tx(locale, 'つながりやすさ', 'Status')}</label>
              <select id="spot-status" name="status">
                <option value="good">${tx(locale, '良好 (good)', 'Good')}</option>
                <option value="weak">${tx(locale, '不安定 (weak)', 'Weak')}</option>
                <option value="offline">${tx(locale, '圏外 (offline)', 'Offline')}</option>
              </select>
            </div>
          </div>
          <div style="margin-top:12px;">
            <button type="submit" class="btn btn-primary">${tx(locale, '匿名で送信', 'Submit Report')}</button>
          </div>
          <div id="spot-msg" class="msg" role="status"></div>
        </form>
      </div>

      <div class="card">
        <h2>${tx(locale, 'データ提供パートナー参加申請', 'Join as a Data Partner')}</h2>
        <p class="muted small">${tx(
          locale,
          '登山アプリ、山小屋、大会運営、自治体、研究機関の参加をお待ちしています。Push API キー発行または HTTPS フェデレーション登録に対応します。',
          'Apps, mountain huts, race organizers, municipalities, and researchers can push anonymous deltas via API key or register an HTTPS CC0 federation feed.',
        )}</p>
        <form id="apply-form">
          <div class="form-grid">
            <div>
              <label for="app-org">${tx(locale, '団体・アプリ名', 'Organization / App')}</label>
              <input id="app-org" name="orgName" type="text" required placeholder="Example Trail App" />
            </div>
            <div>
              <label for="app-kind">${tx(locale, '種別', 'Kind')}</label>
              <select id="app-kind" name="kind">
                <option value="app">${tx(locale, 'アプリ / サービス', 'App / Service')}</option>
                <option value="hut">${tx(locale, '山小屋 / ガイド', 'Mountain Hut / Guide')}</option>
                <option value="race">${tx(locale, '大会運営', 'Race Organizer')}</option>
                <option value="municipality">${tx(locale, '自治体 / 団体', 'Municipality / Org')}</option>
                <option value="federation">${tx(locale, 'Pull フェデレーション', 'Federation Feed')}</option>
              </select>
            </div>
            <div>
              <label for="app-email">${tx(locale, '連絡先メール', 'Contact Email')}</label>
              <input id="app-email" name="contactEmail" type="email" required placeholder="team@example.org" />
            </div>
            <div>
              <label for="app-url">${tx(locale, 'Webサイト (任意)', 'Website (optional)')}</label>
              <input id="app-url" name="websiteUrl" type="url" placeholder="https://example.org" />
            </div>
          </div>
          <div style="margin-top:10px;">
            <label for="app-feed">${tx(locale, '公開 OMS フィード URL (Pull 連携の場合)', 'OMS Federation Feed URL (optional, https://)')}</label>
            <input id="app-feed" name="feedUrl" type="url" placeholder="https://example.org/api/signal.ndjson" />
          </div>
          <div style="margin-top:10px;">
            <label for="app-note">${tx(locale, '想定エリア・メモ', 'Notes / Region')}</label>
            <textarea id="app-note" name="message" placeholder="${tx(locale, '対象山域、Push API 利用希望、その他ご質問など', 'Target region, API push interest, or questions')}"></textarea>
          </div>
          <div style="margin-top:12px;">
            <button type="submit" class="btn btn-primary">${tx(locale, '参加を申請', 'Apply')}</button>
          </div>
          <div id="apply-msg" class="msg" role="status"></div>
        </form>
      </div>
    </section>

    <section class="section card">
      <h2>${tx(locale, 'API クイックスタート', 'API Quickstart')}</h2>
      <p class="small muted">${tx(locale, '取得（認証不要・CORS許可・CC0-1.0）', 'Read (no auth, CORS *, CC0-1.0)')}</p>
      <pre><code>curl "${esc(geojsonUrl)}?carrier=docomo&amp;minSamples=1"
curl "${esc(ndjsonUrl)}?bbox=135.7,34.9,135.9,35.1"</code></pre>
      <p class="small muted" style="margin-top:14px;">${tx(
        locale,
        '投入（パートナー API キー制・生サンプルまたは事前集計匿名セル差分に対応）',
        'Push Ingest (contributor API key — accepts raw samples or pre-aggregated anonymous cell deltas)',
      )}</p>
      <pre><code>curl -X POST "${esc(ingestUrl)}" \\
  -H "Authorization: Bearer $OMS_CONTRIBUTOR_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{"cells":[{"latIdx":350221,"lonIdx":1357964,"carrier":"docomo","sampleCount":3,"reachableCount":3,"dbmSum":-276,"dbmCount":3}]}'</code></pre>
      <div class="notice">${esc(locale === 'en' ? OMS_DISCLAIMER_EN : OMS_DISCLAIMER_JA)}</div>
    </section>
  `;

  const extraHead = `
    <link rel="stylesheet" href="https://unpkg.com/maplibre-gl@4.7.1/dist/maplibre-gl.css" />
    <script src="https://unpkg.com/maplibre-gl@4.7.1/dist/maplibre-gl.js"></script>
  `;

  const extraScript = `
(function(){
  var mapEl = document.getElementById('oms-map');
  if (!mapEl || typeof maplibregl === 'undefined') return;
  var currentCarrier = 'all';
  var map = new maplibregl.Map({
    container: 'oms-map',
    style: {
      version: 8,
      sources: {
        gsi: {
          type: 'raster',
          tiles: ['https://cyberjapandata.gsi.go.jp/xyz/pale/{z}/{x}/{y}.png'],
          tileSize: 256,
          attribution: '<a href="https://maps.gsi.go.jp/development/ichiran.html" target="_blank" rel="noopener">GSI Japan</a>'
        }
      },
      layers: [{ id: 'gsi', type: 'raster', source: 'gsi' }]
    },
    center: [137.0, 35.6],
    zoom: 6
  });
  map.addControl(new maplibregl.NavigationControl(), 'top-right');

  var fittedOnce = false;
  async function loadSignal() {
    try {
      var res = await fetch('/api/v1/signal.geojson?carrier=' + encodeURIComponent(currentCarrier));
      if (!res.ok) return;
      var data = await res.json();
      var cc = document.getElementById('map-cell-count');
      var sc = document.getElementById('map-sample-count');
      if (cc && data.summary) cc.textContent = Number(data.summary.totalCells || 0).toLocaleString();
      if (sc && data.summary) sc.textContent = Number(data.summary.totalSamples || 0).toLocaleString();

      var src = map.getSource('oms-cells');
      if (src) {
        src.setData(data);
      } else {
        map.addSource('oms-cells', { type: 'geojson', data: data });
        map.addLayer({
          id: 'oms-circles',
          type: 'circle',
          source: 'oms-cells',
          paint: {
            'circle-radius': ['interpolate', ['linear'], ['zoom'], 6, 4, 12, 6, 16, 10],
            'circle-color': [
              'match', ['get', 'status'],
              'good', '#16a34a',
              'weak', '#d97706',
              'offline', '#dc2626',
              '#64748b'
            ],
            'circle-opacity': 0.85,
            'circle-stroke-color': '#ffffff',
            'circle-stroke-width': 1
          }
        });
        map.on('click', 'oms-circles', function(e){
          var f = e.features && e.features[0];
          if (!f) return;
          var p = f.properties || {};
          var rate = Math.round(Number(p.reachableRate || 0) * 100);
          var html = '<strong>' + (p.id || '') + '</strong><br/>'
            + 'Status: <b>' + (p.status || '') + '</b> (' + rate + '%)<br/>'
            + 'Samples: ' + (p.sampleCount || 0) + ' (' + (p.confidence || 'low') + ')<br/>'
            + (p.avgDbm != null ? 'Avg dBm: ' + p.avgDbm + '<br/>' : '')
            + 'Sources: ' + (p.sourceCount || 1) + ' · ' + (p.lastObservedDate || '');
          new maplibregl.Popup().setLngLat(e.lngLat).setHTML(html).addTo(map);
        });
        map.on('mouseenter', 'oms-circles', function(){ map.getCanvas().style.cursor = 'pointer'; });
        map.on('mouseleave', 'oms-circles', function(){ map.getCanvas().style.cursor = ''; });
      }
      if (!fittedOnce && data.features && data.features.length > 0) {
        fittedOnce = true;
        var bounds = new maplibregl.LngLatBounds();
        data.features.slice(0, 500).forEach(function(f){ bounds.extend(f.geometry.coordinates); });
        map.fitBounds(bounds, { padding: 48, maxZoom: 13 });
      }
    } catch (e) {}
  }

  map.on('load', loadSignal);
  map.on('click', function(e){
    var latInput = document.getElementById('spot-lat');
    var lonInput = document.getElementById('spot-lon');
    if (latInput && lonInput) {
      latInput.value = e.lngLat.lat.toFixed(4);
      lonInput.value = e.lngLat.lng.toFixed(4);
    }
  });

  document.querySelectorAll('.chip[data-carrier]').forEach(function(btn){
    btn.addEventListener('click', function(){
      document.querySelectorAll('.chip[data-carrier]').forEach(function(b){ b.classList.remove('active'); });
      btn.classList.add('active');
      currentCarrier = btn.getAttribute('data-carrier') || 'all';
      loadSignal();
    });
  });

  async function refreshContributors() {
    try {
      var res = await fetch('/api/v1/contributors');
      if (!res.ok) return;
      var data = await res.json();
      var tbody = document.getElementById('contributors-tbody');
      if (!tbody || !Array.isArray(data.contributors)) return;
      tbody.innerHTML = data.contributors.map(function(c){
        var name = c.websiteUrl ? '<a href="' + encodeURI(c.websiteUrl) + '" target="_blank" rel="noopener">' + escapeHtml(c.name) + '</a>' : escapeHtml(c.name);
        return '<tr><td>' + name + ' <span class="muted small">(' + escapeHtml(c.id) + ')</span></td>'
          + '<td><span class="badge">' + escapeHtml(c.kind) + '</span></td>'
          + '<td class="num">' + Number(c.cellCount || 0).toLocaleString() + '</td>'
          + '<td class="num">' + Number(c.sampleCount || 0).toLocaleString() + '</td>'
          + '<td>' + escapeHtml(c.lastObservedDate || '—') + '</td></tr>';
      }).join('');
    } catch (e) {}
  }

  function escapeHtml(s) {
    return String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;');
  }

  var spotForm = document.getElementById('spot-form');
  spotForm?.addEventListener('submit', async function(ev){
    ev.preventDefault();
    var msg = document.getElementById('spot-msg');
    if (msg) { msg.className = 'msg'; msg.textContent = '...'; }
    var payload = {
      lat: Number(document.getElementById('spot-lat').value),
      lon: Number(document.getElementById('spot-lon').value),
      carrier: document.getElementById('spot-carrier').value,
      status: document.getElementById('spot-status').value
    };
    try {
      var res = await fetch('/api/v1/signal/spot-report', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });
      var out = await res.json();
      if (!res.ok) throw new Error(out.error || 'Error');
      if (msg) { msg.className = 'msg msg-ok'; msg.textContent = 'Recorded: ' + (out.cellId || 'ok'); }
      loadSignal();
      refreshContributors();
    } catch (err) {
      if (msg) { msg.className = 'msg msg-err'; msg.textContent = err.message || 'Failed'; }
    }
  });

  var applyForm = document.getElementById('apply-form');
  applyForm?.addEventListener('submit', async function(ev){
    ev.preventDefault();
    var msg = document.getElementById('apply-msg');
    if (msg) { msg.className = 'msg'; msg.textContent = '...'; }
    var payload = {
      orgName: document.getElementById('app-org').value,
      kind: document.getElementById('app-kind').value,
      contactEmail: document.getElementById('app-email').value,
      websiteUrl: document.getElementById('app-url').value || undefined,
      feedUrl: document.getElementById('app-feed').value || undefined,
      message: document.getElementById('app-note').value || undefined
    };
    try {
      var res = await fetch('/api/v1/contributors/apply', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });
      var out = await res.json();
      if (!res.ok) throw new Error(out.error || 'Error');
      if (msg) { msg.className = 'msg msg-ok'; msg.textContent = 'Application received (#' + out.id + ').'; }
      applyForm.reset();
    } catch (err) {
      if (msg) { msg.className = 'msg msg-err'; msg.textContent = err.message || 'Failed'; }
    }
  });
})();
`;

  return layoutShell({
    locale,
    title: 'Open Mountain Signal (OMS) — Open Mountain Network',
    active: 'signal',
    githubRepoUrl,
    extraHead,
    extraScript,
    body,
  });
}

export function renderBeaconPage(params: {
  locale: Locale;
  baseUrl: string;
  githubRepoUrl: string;
}): string {
  const { locale, githubRepoUrl } = params;
  const q = locale === 'en' ? '?lang=en' : '';

  const body = `
    <section class="hero">
      <span class="badge badge-warn">${tx(locale, 'Draft / Working Group — 議論段階', 'Draft / Working Group — Discussion Only')}</span>
      <h1 style="margin-top:12px;">Open Mountain Beacon (OMB)</h1>
      <p class="lead">${tx(
        locale,
        '雪崩ビーコンの 457 kHz 世界標準化にならい、異なるアプリ・機器・固定局のあいだで圏外通過検知を相互に助け合うためのオープン安全規格構想です。',
        'A working group concept for an interoperable, multi-vendor offline proximity and fixed-station safety beacon protocol — a "digital 457 kHz" for mountain safety.',
      )}</p>
      <div class="notice">
        <strong>${tx(locale, '重要ステータス', 'Status Notice')}:</strong>
        ${tx(
          locale,
          'OMB は現在、準備会によるドラフト議論段階です。正式な知財（FTO）調査、プライバシー・追跡悪用防止レビュー、および安全評価が完了するまで、本番向けの見守り・中継コードや相互接続ソフトウェアは公開・配布していません。',
          'OMB is strictly a working group draft. No live safety tracking or relay software is deployed or distributed pending formal patent FTO, privacy/anti-stalking, and safety reviews.',
        )}
      </div>
      <div class="actions">
        <a class="btn btn-primary" href="${esc(githubRepoUrl)}/blob/main/docs/omb-charter-draft.md" target="_blank" rel="noopener noreferrer">${tx(locale, '設立趣意ドラフトを読む', 'Read Charter Draft')} ↗</a>
        <a class="btn" href="${esc(githubRepoUrl)}/discussions" target="_blank" rel="noopener noreferrer">${tx(locale, '意見交換 (GitHub)', 'Discussions')} ↗</a>
        <a class="btn" href="/signal${q}">${tx(locale, '先に稼働中の電波ハブ (OMS) →', 'Explore Live Signal Hub (OMS) →')}</a>
      </div>
    </section>

    <section class="grid-2 section">
      <div class="card">
        <h2>${tx(locale, '目指す共通ルール（最小限）', 'Core Principles')}</h2>
        <ul class="muted small" style="padding-left:18px; margin:8px 0 0;">
          <li>${tx(locale, '観測時刻・到着時刻・観測方法・精度を区別し、「未確認」を安否確認済みと誤認させない表示意味の統一。', 'Consistent semantics separating observed time, arrival time, method, and accuracy — never conflating silence with distress or safety.')}</li>
          <li>${tx(locale, '発信・検知協力・共有先選択はすべて Opt-in（初期停止）。同意撤回・期限切れで失効。', 'Opt-in by default for broadcasting, assisting, and recipient selection, with explicit expiration and revocation.')}</li>
          <li>${tx(locale, '全登山者の軌跡を1か所に集める集中台帳は持たない。', 'No centralized registry tracking all hikers.')}</li>
          <li>${tx(locale, '発起人に常任議長や拒否権を与えない中立な運営委員会ガバナンス。', 'Neutral steering committee governance with no founder veto or vendor lock-in.')}</li>
        </ul>
      </div>
      <div class="card">
        <h2>${tx(locale, '段階的アプローチ', 'Phased Approach')}</h2>
        <p class="muted small">${tx(
          locale,
          'まずは低リスクで即時価値のある Open Mountain Signal (OMS) 電波ハブを本番運用し、複数団体での協業実績を作りながら、OMB については専門家レビュー・室内検証・中立準備会の形成を慎重に進めます。',
          'We start by operating the low-risk, immediately useful Open Mountain Signal (OMS) hub in production, while advancing OMB carefully through specialist legal/safety review, controlled lab validation, and multi-organization governance.',
        )}</p>
        <p class="muted small" style="margin-top:8px;">${tx(
          locale,
          '参加希望・コメントは GitHub Discussions または OMS ページの申請フォームからお知らせください。',
          'To join the working group discussion, please reach out via GitHub Discussions or the partner application form on the OMS page.',
        )}</p>
      </div>
    </section>
  `;

  return layoutShell({
    locale,
    title: 'Open Mountain Beacon (OMB) Draft — Open Mountain Network',
    active: 'beacon',
    githubRepoUrl,
    body,
  });
}
