import {
  OMB_CHAR_UUID,
  OMB_DEFAULT_TTL_HOURS,
  OMB_ENC_SCHEME,
  OMB_LEGACY_IBUKI_IBEACON_UUID,
  OMB_SANDBOX_ISSUER_ID,
  OMB_SANDBOX_KEYPAIR,
  OMB_SANDBOX_KEY_ID,
  OMB_SERVICE_UUID,
  OMB_SPEC_VERSION,
  type OmbStats,
  type PublicOmbIssuer,
} from './omb.js';
import {
  CARRIER_GROUPS,
  GLOBAL_CARRIERS,
  OMS_DISCLAIMER_EN,
  OMS_DISCLAIMER_JA,
  OMS_LICENSE,
  OMS_SPEC_VERSION,
  formatCarrierLabel,
  type ContributorSummary,
} from './oms.js';
import { UPDATES, type UpdateItem } from './updates.js';

export type Locale = 'ja' | 'en';

export type HubStatsView = {
  totalCells: number;
  totalSamples: number;
  byCarrier: Record<string, number>;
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
  --bg: #ffffff;
  --surface: #fafafa;
  --border: #e5e5e5;
  --border-strong: #c8c8c8;
  --text: #111111;
  --text-secondary: #525252;
  --muted: #737373;
  --btn-bg: #111111;
  --btn-fg: #ffffff;
  --code-bg: #f6f6f6;
  --code-fg: #171717;
  --dot-live: #16a34a;
  --dot-warn: #d97706;
  --dot-off: #dc2626;
}
html[data-theme="dark"] {
  --bg: #0c0c0c;
  --surface: #141414;
  --border: #242424;
  --border-strong: #3a3a3a;
  --text: #f2f2f2;
  --text-secondary: #a3a3a3;
  --muted: #737373;
  --btn-bg: #f2f2f2;
  --btn-fg: #0c0c0c;
  --code-bg: #141414;
  --code-fg: #e5e5e5;
  --dot-live: #22c55e;
  --dot-warn: #f59e0b;
  --dot-off: #ef4444;
}
*, *::before, *::after { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body {
  font-family: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", "Hiragino Kaku Gothic ProN", "Hiragino Sans", "Noto Sans JP", sans-serif;
  background: var(--bg);
  color: var(--text);
  font-size: 15px;
  line-height: 1.65;
  -webkit-font-smoothing: antialiased;
  text-rendering: optimizeLegibility;
}
a {
  color: var(--text);
  text-decoration: underline;
  text-decoration-color: var(--border-strong);
  text-underline-offset: 3px;
}
a:hover { text-decoration-color: var(--text); }
.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}
.wrap {
  max-width: 1040px;
  margin: 0 auto;
  padding: 0 24px;
}
@media (max-width: 640px) {
  .wrap { padding: 0 18px; }
}

/* Header */
header {
  border-bottom: 1px solid var(--border);
  background: var(--bg);
}
.nav {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  min-height: 60px;
  flex-wrap: wrap;
}
.brand {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  color: var(--text);
  font-weight: 700;
  font-size: 14px;
  letter-spacing: -0.01em;
  text-decoration: none;
  white-space: nowrap;
}
.brand:hover { text-decoration: none; }
.nav-links {
  display: flex;
  align-items: center;
  gap: 22px;
  flex-wrap: wrap;
}
.nav-links a {
  display: inline-flex;
  align-items: center;
  height: 60px;
  font-size: 13.5px;
  font-weight: 500;
  color: var(--muted);
  text-decoration: none;
  border-bottom: 2px solid transparent;
  margin-bottom: -1px;
  white-space: nowrap;
  transition: color 120ms ease;
}
.nav-links a:hover { color: var(--text); }
.nav-links a.active {
  color: var(--text);
  font-weight: 600;
  border-bottom-color: var(--text);
}
.nav-utils {
  display: flex;
  align-items: center;
  gap: 12px;
}
.nav-util {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11.5px;
  letter-spacing: 0.04em;
  color: var(--muted);
  background: transparent;
  border: 0;
  padding: 4px 0;
  cursor: pointer;
  text-decoration: none;
  height: auto !important;
  margin: 0 !important;
  border-bottom: 0 !important;
}
.nav-util:hover { color: var(--text); }
@media (max-width: 720px) {
  .nav { padding: 12px 0; gap: 10px; min-height: auto; }
  .nav-links { gap: 16px; width: 100%; border-top: 1px solid var(--border); padding-top: 8px; }
  .nav-links a { height: 34px; margin-bottom: 0; }
}

/* Main & Editorial Rhythm */
main.wrap { padding: 72px 24px 104px; }
@media (max-width: 640px) { main.wrap { padding: 48px 18px 72px; } }

.meta-line {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11.5px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--muted);
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  margin-bottom: 18px;
}
.status-dot {
  display: inline-block;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  vertical-align: middle;
  margin-right: 6px;
  flex-shrink: 0;
}
.status-dot.live { background: var(--dot-live); }
.status-dot.warn { background: var(--dot-warn); }
.status-dot.off { background: var(--dot-off); }
.status-dot.neutral { background: var(--muted); }

h1 {
  margin: 0 0 18px;
  font-size: clamp(28px, 3.8vw, 40px);
  line-height: 1.2;
  letter-spacing: -0.03em;
  font-weight: 700;
  max-width: 100%;
}
h2 {
  margin: 0 0 14px;
  font-size: 19px;
  line-height: 1.3;
  letter-spacing: -0.02em;
  font-weight: 650;
}
h3 {
  margin: 0 0 8px;
  font-size: 15.5px;
  line-height: 1.35;
  font-weight: 650;
  letter-spacing: -0.01em;
}
p { margin: 0 0 12px; color: var(--text-secondary); }
p:last-child { margin-bottom: 0; }
.lead {
  font-size: 16.5px;
  line-height: 1.72;
  color: var(--text-secondary);
  max-width: 680px;
  margin: 0;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  margin-top: 28px;
}
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 9px 16px;
  border-radius: 3px;
  font-size: 13.5px;
  font-weight: 600;
  border: 1px solid var(--border-strong);
  background: transparent;
  color: var(--text);
  cursor: pointer;
  text-decoration: none;
  transition: background-color 120ms ease, border-color 120ms ease;
}
.btn:hover { background: var(--surface); border-color: var(--text); text-decoration: none; }
.btn-primary {
  background: var(--btn-bg);
  border-color: var(--btn-bg);
  color: var(--btn-fg);
}
.btn-primary:hover { opacity: 0.86; background: var(--btn-bg); border-color: var(--btn-bg); }
.text-link {
  font-size: 13.5px;
  font-weight: 500;
  color: var(--text);
  text-decoration: none;
  padding: 8px 4px;
}
.text-link:hover { text-decoration: underline; }

/* Hairline Sections */
.band {
  margin-top: 56px;
  padding-top: 40px;
  border-top: 1px solid var(--border);
}
.band-tight {
  margin-top: 40px;
  padding-top: 28px;
  border-top: 1px solid var(--border);
}

/* Ledger Stats */
.ledger {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  border-top: 1px solid var(--border);
  border-bottom: 1px solid var(--border);
  margin-top: 48px;
}
.ledger-item {
  padding: 20px 20px 20px 0;
}
.ledger-item + .ledger-item {
  padding-left: 24px;
  border-left: 1px solid var(--border);
}
.ledger-label {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--muted);
}
.ledger-val {
  font-size: 28px;
  font-weight: 600;
  letter-spacing: -0.025em;
  font-variant-numeric: tabular-nums;
  color: var(--text);
  margin-top: 6px;
  line-height: 1.1;
}
@media (max-width: 720px) {
  .ledger { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .ledger-item { padding: 16px 12px 16px 0; }
  .ledger-item + .ledger-item { padding-left: 0; border-left: 0; }
  .ledger-item:nth-child(even) { padding-left: 16px; border-left: 1px solid var(--border); }
  .ledger-item:nth-child(n+3) { border-top: 1px solid var(--border); }
}

/* Columns (flat, hairline-separated — NO boxes) */
.cols-3 {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0;
}
.col-item {
  padding: 0 28px 0 0;
}
.col-item + .col-item {
  padding-left: 28px;
  border-left: 1px solid var(--border);
}
.col-index {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  letter-spacing: 0.05em;
  color: var(--muted);
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 14px;
}
.col-status {
  display: inline-flex;
  align-items: center;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 10.5px;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--text-secondary);
}
.col-foot { margin-top: 16px; font-size: 13.5px; }

.cols-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 48px;
}
@media (max-width: 800px) {
  .cols-3 { grid-template-columns: 1fr; gap: 28px; }
  .col-item { padding: 0; }
  .col-item + .col-item { padding: 28px 0 0; border-left: 0; border-top: 1px solid var(--border); }
  .cols-2 { grid-template-columns: 1fr; gap: 32px; }
}

/* Understated Callout */
.note-line {
  border-left: 2px solid var(--border-strong);
  padding: 4px 0 4px 16px;
  font-size: 13.5px;
  color: var(--text-secondary);
  margin-top: 24px;
  max-width: 780px;
}
.note-line.warn {
  border-left-color: var(--dot-warn);
  color: var(--text);
}

/* Map Toolbar & Frame */
.map-head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 12px;
  margin-bottom: 12px;
}
.map-meta {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.map-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px 20px;
  border-bottom: 1px solid var(--border);
  margin-bottom: 14px;
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 16px;
}
.chip {
  padding: 8px 0;
  border: 0;
  border-bottom: 2px solid transparent;
  margin-bottom: -1px;
  background: transparent;
  color: var(--muted);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  white-space: nowrap;
  transition: color 120ms ease;
}
.chip:hover { color: var(--text); }
.chip.active {
  color: var(--text);
  font-weight: 600;
  border-bottom-color: var(--text);
}
.map-filter {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 0 8px;
}
.map-filter-label {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--muted);
  margin: 0;
  white-space: nowrap;
}
.map-select {
  width: auto;
  min-width: 176px;
  max-width: 240px;
  padding: 5px 10px;
  font-size: 13px;
}
#oms-map {
  width: 100%;
  height: 540px;
  border: 1px solid var(--border);
  border-radius: 2px;
  overflow: hidden;
  background: #eef2f6;
}
html[data-theme="dark"] #oms-map {
  background: #090b10;
}
@media (max-width: 640px) {
  #oms-map { height: 400px; }
  .map-filter { width: 100%; justify-content: space-between; }
  .map-select { flex: 1; max-width: none; }
}
.legend {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
  color: var(--muted);
  margin-top: 10px;
}
.legend-group { display: flex; flex-wrap: wrap; gap: 16px; align-items: center; }

/* Tables */
.table-wrap { overflow-x: auto; margin-top: 12px; }
table { width: 100%; border-collapse: collapse; font-size: 13.5px; }
th, td {
  text-align: left;
  padding: 12px 12px 12px 0;
  border-bottom: 1px solid var(--border);
}
th:last-child, td:last-child { padding-right: 0; }
th {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--muted);
  font-weight: 500;
  border-bottom-color: var(--border-strong);
}
.num { text-align: right; font-variant-numeric: tabular-nums; }
.kind-tag {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11.5px;
  color: var(--text-secondary);
}

/* Forms */
.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  margin-top: 16px;
}
@media (max-width: 640px) { .form-grid { grid-template-columns: 1fr; } }
.field { margin-top: 12px; }
label {
  display: block;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--muted);
  margin-bottom: 5px;
}
input, select, textarea {
  width: 100%;
  padding: 9px 11px;
  border-radius: 3px;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
  font-size: 14px;
  font-family: inherit;
  transition: border-color 120ms ease;
}
input:focus, select:focus, textarea:focus {
  outline: none;
  border-color: var(--text);
}
textarea { min-height: 78px; resize: vertical; }
.msg { font-size: 13px; margin-top: 10px; min-height: 18px; }
.msg-ok { color: var(--dot-live); font-weight: 600; }
.msg-err { color: var(--dot-off); font-weight: 600; }

/* Code Blocks */
.code-label {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--muted);
  margin: 20px 0 6px;
}
pre {
  background: var(--code-bg);
  color: var(--code-fg);
  border: 1px solid var(--border);
  border-radius: 3px;
  padding: 14px 16px;
  overflow-x: auto;
  font-size: 12.5px;
  line-height: 1.55;
  margin: 0;
}
code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 0.92em;
}
.small { font-size: 13px; }
.muted { color: var(--muted); }
ul.plain-list {
  list-style: none;
  padding: 0;
  margin: 12px 0 0;
}
ul.plain-list li {
  padding: 10px 0;
  border-bottom: 1px solid var(--border);
  color: var(--text-secondary);
  font-size: 14px;
}
ul.plain-list li:last-child { border-bottom: 0; }

/* Updates Changelog List */
.updates-head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 12px;
  margin-bottom: 14px;
}
.updates-links {
  display: flex;
  align-items: center;
  gap: 14px;
  font-size: 13px;
}
.update-list {
  border-top: 1px solid var(--border);
}
.update-row {
  display: grid;
  grid-template-columns: 168px minmax(0, 1fr);
  gap: 12px 28px;
  padding: 18px 0;
  border-bottom: 1px solid var(--border);
}
.update-meta {
  display: flex;
  align-items: center;
  gap: 10px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11.5px;
  color: var(--muted);
  padding-top: 2px;
  white-space: nowrap;
}
.update-tag {
  font-size: 10.5px;
  letter-spacing: 0.06em;
  color: var(--text-secondary);
  border: 1px solid var(--border-strong);
  border-radius: 2px;
  padding: 1px 6px;
}
.update-title {
  font-size: 14.5px;
  font-weight: 600;
  color: var(--text);
  margin: 0 0 4px;
  line-height: 1.4;
}
.update-title a {
  text-decoration: none;
  color: var(--text);
}
.update-title a:hover {
  text-decoration: underline;
  text-decoration-color: var(--text);
}
.update-summary {
  font-size: 13.5px;
  color: var(--text-secondary);
  margin: 0;
  line-height: 1.6;
}
@media (max-width: 720px) {
  .update-row { grid-template-columns: 1fr; gap: 6px; padding: 16px 0; }
}

/* Footer */
footer {
  border-top: 1px solid var(--border);
  padding: 36px 0 56px;
  font-size: 12.5px;
  color: var(--muted);
}
.footer-row {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}
.footer-strong { color: var(--text); font-weight: 600; }

/* MapLibre neutral dark overrides */
.maplibregl-popup-content {
  background: #ffffff;
  color: #111111;
  border: 1px solid #e5e5e5;
  border-radius: 3px;
  padding: 10px 12px;
  font-size: 12px;
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.08);
}
html[data-theme="dark"] .maplibregl-popup-content {
  background: #141414;
  color: #f2f2f2;
  border-color: #2c2c2c;
}
html[data-theme="dark"] .maplibregl-popup-tip { border-top-color: #141414 !important; }
html[data-theme="dark"] .maplibregl-ctrl-group {
  background: rgba(20, 20, 20, 0.94) !important;
  border: 1px solid #2e2e2e !important;
}
html[data-theme="dark"] .maplibregl-ctrl-group button + button {
  border-top-color: #2a2a2a !important;
}
html[data-theme="dark"] .maplibregl-ctrl-icon { filter: invert(1) brightness(1.1); }
html[data-theme="dark"] .maplibregl-ctrl-attrib {
  background: rgba(16, 16, 16, 0.84) !important;
  color: #b3b3b3 !important;
}
html[data-theme="dark"] .maplibregl-ctrl-attrib a { color: #d4d4d4 !important; }
`;

const THEME_INIT_SCRIPT = `(function(){try{var t=localStorage.getItem('omn-theme');if(t==='dark'||t==='light'){document.documentElement.dataset.theme=t;}else{document.documentElement.dataset.theme='light';}}catch(e){document.documentElement.dataset.theme='light';}})();`;

const THEME_TOGGLE_SCRIPT = `
document.getElementById('theme-toggle')?.addEventListener('click',function(){
  var r=document.documentElement;
  var next=r.dataset.theme==='dark'?'light':'dark';
  r.dataset.theme=next;
  this.textContent=next==='dark'?'LIGHT':'DARK';
  try{localStorage.setItem('omn-theme',next);}catch(e){}
  window.dispatchEvent(new CustomEvent('omn-theme-change',{detail:{theme:next}}));
});
(function(){
  var b=document.getElementById('theme-toggle');
  if(b){b.textContent=document.documentElement.dataset.theme==='dark'?'LIGHT':'DARK';}
})();
`;

function logoSvg(): string {
  return `<svg width="20" height="16" viewBox="0 0 24 18" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="miter" aria-hidden="true">
    <path d="M1.5 16.5L9 3.5L13.5 11L16.5 6.5L22.5 16.5H1.5Z"/>
  </svg>`;
}

function layoutShell(params: {
  locale: Locale;
  title: string;
  active: 'home' | 'signal' | 'beacon' | 'updates';
  githubRepoUrl: string;
  extraHead?: string;
  extraScript?: string;
  body: string;
}): string {
  const { locale, title, active, githubRepoUrl } = params;
  const altLang = locale === 'ja' ? 'en' : 'ja';
  const altLabel = locale === 'ja' ? 'EN' : 'JA';
  const q = locale === 'en' ? '?lang=en' : '';
  const path =
    active === 'home'
      ? '/'
      : active === 'signal'
        ? '/signal'
        : active === 'beacon'
          ? '/beacon'
          : '/updates';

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
  <link rel="alternate" type="application/rss+xml" title="Open Mountain Network Updates" href="/feed.xml" />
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
        <a href="/signal${q}" class="${active === 'signal' ? 'active' : ''}">${tx(locale, '電波ハブ', 'Signal')}</a>
        <a href="/beacon${q}" class="${active === 'beacon' ? 'active' : ''}">${tx(locale, 'ビーコン', 'Beacon')}</a>
        <a href="/updates${q}" class="${active === 'updates' ? 'active' : ''}">${tx(locale, '更新情報', 'Updates')}</a>
        <a href="${esc(githubRepoUrl)}" target="_blank" rel="noopener noreferrer">GitHub ↗</a>
        <div class="nav-utils">
          <a href="${path}?lang=${altLang}" class="nav-util">${altLabel}</a>
          <span style="color:var(--border-strong);font-size:11px;">/</span>
          <button id="theme-toggle" type="button" class="nav-util" aria-label="Toggle theme">DARK</button>
        </div>
      </nav>
    </div>
  </header>
  <main class="wrap">
    ${params.body}
  </main>
  <footer>
    <div class="wrap footer-row">
      <div>
        <span class="footer-strong">Open Mountain Network</span> &nbsp;·&nbsp; ${tx(locale, 'コード', 'Code')}: Apache-2.0 &nbsp;·&nbsp; ${tx(locale, 'OMS データ', 'OMS Data')}: ${OMS_LICENSE}
      </div>
      <div>
        ${tx(
          locale,
          '暫定事務局・インフラ提供: 株式会社OND（中立運営委員会へ移管可能な構成）',
          'Initial maintainer: OND Inc. (transferable to a neutral steering committee)',
        )}
      </div>
    </div>
  </footer>
  <script>${THEME_TOGGLE_SCRIPT}${params.extraScript ?? ''}</script>
</body>
</html>`;
}

function renderUpdateRows(items: UpdateItem[], locale: Locale): string {
  const q = locale === 'en' ? '?lang=en' : '';
  return items
    .map((item) => {
      const title = tx(locale, item.titleJa, item.titleEn);
      const summary = tx(locale, item.summaryJa, item.summaryEn);
      const isExternal = Boolean(item.href?.startsWith('http'));
      const href = item.href
        ? isExternal
          ? item.href
          : `${item.href}${q}`
        : null;
      const titleHtml = href
        ? `<a href="${esc(href)}"${isExternal ? ' target="_blank" rel="noopener noreferrer"' : ''}>${esc(title)}${isExternal ? ' ↗' : ''}</a>`
        : esc(title);
      return `<article class="update-row" id="${esc(item.id)}">
        <div class="update-meta">
          <time datetime="${esc(item.date)}">${esc(item.date)}</time>
          <span class="update-tag">${esc(item.tag)}</span>
        </div>
        <div>
          <h3 class="update-title">${titleHtml}</h3>
          <p class="update-summary">${esc(summary)}</p>
        </div>
      </article>`;
    })
    .join('');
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
    <section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>OMS v${OMS_SPEC_VERSION} LIVE</span>
        <span>·</span>
        <span>DATA ${OMS_LICENSE}</span>
        <span>·</span>
        <span>CODE APACHE-2.0</span>
      </div>
      <h1>${tx(
        locale,
        '山の「生きている安全レイヤー」を、開く。',
        'Open, neutral safety layers for the mountains.',
      )}</h1>
      <p class="lead">${tx(
        locale,
        '静的な登山道は OpenStreetMap (OSM) に任せ、既存地図に載らない「実測の携帯電波分布 (OMS)」と「圏外すれ違い・固定局見守り規格 (OMB・構想)」を、1社に囲い込まず複数アプリ・山小屋・大会・自治体で共有する中立ハブです。',
        'Static trails belong in OpenStreetMap (OSM). Open Mountain Network hosts the missing live mountain safety layers — real-world cellular signal coverage (OMS) and the draft offline proximity beacon protocol (OMB) — openly shared across apps, huts, races, and authorities.',
      )}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/signal${q}">${tx(locale, '電波マップ・ハブを開く', 'Open Signal Hub')}</a>
        <a class="btn" href="/beacon${q}">${tx(locale, 'ビーコン構想 (Draft)', 'Beacon Draft')}</a>
        <a class="text-link" href="${esc(githubRepoUrl)}" target="_blank" rel="noopener noreferrer">${tx(locale, 'ソースコード', 'Source code')} ↗</a>
      </div>
    </section>

    <section class="ledger" aria-label="OMS Hub Stats">
      <div class="ledger-item">
        <div class="ledger-label">${tx(locale, 'Cells (~11m)', 'Cells (~11m)')}</div>
        <div class="ledger-val">${stats.totalCells.toLocaleString()}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">${tx(locale, 'Samples', 'Samples')}</div>
        <div class="ledger-val">${stats.totalSamples.toLocaleString()}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">${tx(locale, 'Sources', 'Sources')}</div>
        <div class="ledger-val">${stats.registeredSources.toLocaleString()}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">${tx(locale, 'Last Observed', 'Last Observed')}</div>
        <div class="ledger-val" style="font-size:21px; padding-top:5px;">${esc(stats.lastObservedDate ?? '—')}</div>
      </div>
    </section>

    <section class="band" style="border-top:0; margin-top:44px; padding-top:0;">
      <div class="cols-3">
        <div class="col-item">
          <div class="col-index">
            <span>01</span>
            <span class="col-status"><span class="status-dot neutral"></span>EXTERNAL</span>
          </div>
          <h3>OpenStreetMap (OSM)</h3>
          <p class="small">${tx(
            locale,
            '登山道・林道・地物などの静的ジオメトリ。重複する地図DBは作らず、既存の世界標準を利用し還元します。',
            'Static trail geometry and terrain features. We reuse and contribute back to OSM instead of duplicating it.',
          )}</p>
          <div class="col-foot"><a href="https://www.openstreetmap.org/" target="_blank" rel="noopener noreferrer">openstreetmap.org ↗</a></div>
        </div>
        <div class="col-item">
          <div class="col-index">
            <span>02</span>
            <span class="col-status"><span class="status-dot live"></span>LIVE · CC0-1.0</span>
          </div>
          <h3>Open Mountain Signal (OMS)</h3>
          <p class="small">${tx(
            locale,
            '登山者・ランナー・山小屋の実測から集約する約11m四方の携帯電波メッシュ。取得・Push投入・Pull連携に対応します。',
            'Real-world cellular reception mesh at ~11m resolution aggregated via open read, push ingest, and pull federation APIs.',
          )}</p>
          <div class="col-foot"><a href="/signal${q}">${tx(locale, 'マップと参加方法 →', 'Explore map & participate →')}</a></div>
        </div>
        <div class="col-item">
          <div class="col-index">
            <span>03</span>
            <span class="col-status"><span class="status-dot warn"></span>WG DRAFT</span>
          </div>
          <h3>Open Mountain Beacon (OMB)</h3>
          <p class="small">${tx(
            locale,
            '雪崩ビーコン 457 kHz の現代版を目指す、圏外すれ違い・固定局見守り規格。知財・安全レビュー完了まで議論段階に限定します。',
            'Working group draft for an interoperable offline safety beacon ("digital 457 kHz"). Discussion-only pending FTO and safety reviews.',
          )}</p>
          <div class="col-foot"><a href="/beacon${q}">${tx(locale, '理念と境界を読む →', 'Read charter & scope →')}</a></div>
        </div>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>${tx(locale, '中立性と出口の保証', 'Neutrality & Open Exit')}</h2>
          <p class="small">${tx(
            locale,
            'ハブ本体は Apache-2.0 のオープンソース、集約データは CC0-1.0 で全量エクスポート可能です。立ち上げ期は株式会社OND（IBUKI）が暫定事務局を担いますが、IBUKI も参加ソースの1つ（source_id: ibuki）として並列に扱います。',
            'The hub server is Apache-2.0 open source and aggregated OMS data is CC0-1.0 with full bulk export. OND Inc. (IBUKI) serves as the initial maintainer, while IBUKI participates as one regular source (source_id: ibuki).',
          )}</p>
        </div>
        <div>
          <h2>${tx(locale, '双方向ネットワーク効果', 'Two-Way Aggregation')}</h2>
          <p class="small">${tx(
            locale,
            '一方的な公開ではなく、他アプリからの匿名セル差分 Push、山小屋・ガイドの手動スポット報告、HTTPS 公開フィードの Pull 連携を受け付けて合算し、全参加者へ還元します。',
            'Rather than one-way publishing, the hub accepts anonymous cell deltas via Push API, manual spot reports from huts and guides, and HTTPS federation feeds — merging everything for everyone.',
          )}</p>
        </div>
      </div>
    </section>

    <section class="band">
      <div class="updates-head">
        <h2 style="margin:0;">${tx(locale, '更新情報', 'Updates')}</h2>
        <div class="updates-links">
          <a href="/feed.xml" class="mono muted" style="font-size:11.5px; text-decoration:none;">RSS ↗</a>
          <a href="/updates${q}">${tx(locale, 'すべて見る →', 'All updates →')}</a>
        </div>
      </div>
      <div class="update-list">
        ${renderUpdateRows(UPDATES.slice(0, 4), locale)}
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
  const q = locale === 'en' ? '?lang=en' : '';
  const geojsonUrl = `${baseUrl}/api/v1/signal.geojson`;
  const ndjsonUrl = `${baseUrl}/api/v1/signal.ndjson`;
  const ingestUrl = `${baseUrl}/api/v1/signal/ingest`;

  const contributorRows = contributors
    .map(
      (c) => `<tr>
        <td>${c.websiteUrl ? `<a href="${esc(c.websiteUrl)}" target="_blank" rel="noopener noreferrer">${esc(c.name)}</a>` : esc(c.name)} <span class="mono muted" style="font-size:12px;">${esc(c.id)}</span></td>
        <td><span class="kind-tag">${esc(c.kind)}</span></td>
        <td class="num mono">${c.cellCount.toLocaleString()}</td>
        <td class="num mono">${c.sampleCount.toLocaleString()}</td>
        <td class="mono muted">${esc(c.lastObservedDate ?? '—')}</td>
      </tr>`,
    )
    .join('');

  const catalogCodes = new Set(GLOBAL_CARRIERS.map((c) => c.code));
  const observedEntries = Object.entries(stats.byCarrier ?? {})
    .filter(([, count]) => count > 0)
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  const extraObservedCodes = observedEntries
    .map(([code]) => code)
    .filter((code) => code !== 'unknown' && !catalogCodes.has(code));

  const renderCarrierOptGroups = (includeUnknown: boolean) => {
    const groups = CARRIER_GROUPS.map(
      (g) =>
        `<optgroup label="${esc(tx(locale, g.labelJa, g.labelEn))}">${g.carriers
          .map((c) => `<option value="${esc(c.code)}">${esc(c.label)}</option>`)
          .join('')}</optgroup>`,
    ).join('');
    const customObserved =
      extraObservedCodes.length > 0
        ? `<optgroup label="${esc(tx(locale, 'その他（観測済み）', 'Other (observed)'))}">${extraObservedCodes
            .map((code) => `<option value="${esc(code)}">${esc(formatCarrierLabel(code))}</option>`)
            .join('')}</optgroup>`
        : '';
    const unknownOpt = includeUnknown
      ? `<option value="unknown">${esc(tx(locale, '不明 / 未選択', 'Unknown / Unset'))}</option>`
      : '';
    return `${groups}${customObserved}${unknownOpt}`;
  };

  const observedFilterGroup =
    observedEntries.length > 0
      ? `<optgroup label="${esc(tx(locale, 'ハブで観測済み', 'Observed in hub'))}">${observedEntries
          .map(
            ([code, count]) =>
              `<option value="${esc(code)}">${esc(formatCarrierLabel(code))} (${count.toLocaleString()})</option>`,
          )
          .join('')}</optgroup>`
      : '';

  const carrierLabelsMap = Object.fromEntries(
    GLOBAL_CARRIERS.map((c) => [c.code, c.label]),
  );

  const initialCenter: [number, number] = locale === 'ja' ? [136, 30] : [12, 26];

  const body = `
    <section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>OMS v${OMS_SPEC_VERSION}</span>
        <span>·</span>
        <span>GLOBAL OSM 3D GLOBE</span>
        <span>·</span>
        <span>GRID 0.0001° (~11m × 9m)</span>
        <span>·</span>
        <span>LICENSE ${OMS_LICENSE}</span>
      </div>
      <h1>${tx(locale, 'Open Mountain Signal', 'Open Mountain Signal')}</h1>
      <p class="lead">${tx(
        locale,
        '世界中の山域・トレイルでの実測携帯電波メッシュを OpenStreetMap 3D 地球儀上に集約・公開する双方向ハブです。未測定地点は補間せず空白のままにし、誤認を防ぎます。',
        'Worldwide two-way hub aggregating real-world mountain cellular reception measurements onto a global OpenStreetMap 3D globe at 0.0001° (~11m × 9m) resolution. Unmeasured terrain stays blank to avoid false confidence.',
      )}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/api/v1/signal.geojson?download=1">GeoJSON</a>
        <a class="btn" href="/api/v1/signal.ndjson?download=1">NDJSON</a>
        <a class="text-link" href="/signal/spec${q}">${tx(locale, '技術仕様', 'Technical Specification')} →</a>
        <a class="text-link" href="${esc(githubRepoUrl)}/tree/main/packages/oms-expo-signal" target="_blank" rel="noopener noreferrer">${tx(locale, '計測 SDK (Expo)', 'Expo SDK')} ↗</a>
      </div>
    </section>

    <section class="band-tight">
      <div class="map-head">
        <h2 style="margin:0;">${tx(locale, '統合電波マップ（世界・3D地球儀）', 'Combined Signal Map (Global 3D Globe)')}</h2>
        <span class="map-meta">${tx(locale, 'CELLS', 'CELLS')} <strong id="map-cell-count" style="color:var(--text);">${stats.totalCells.toLocaleString()}</strong> &nbsp;/&nbsp; ${tx(locale, 'SAMPLES', 'SAMPLES')} <strong id="map-sample-count" style="color:var(--text);">${stats.totalSamples.toLocaleString()}</strong></span>
      </div>
      <div class="map-toolbar">
        <div class="chips" role="group" aria-label="Region quick jump">
          <button type="button" class="chip active" data-region="global">${tx(locale, '地球全体', 'Global')}</button>
          <button type="button" class="chip" data-region="japan">${tx(locale, '日本', 'Japan')}</button>
          <button type="button" class="chip" data-region="alps">${tx(locale, 'アルプス', 'Alps')}</button>
          <button type="button" class="chip" data-region="north-america">${tx(locale, '北米', 'N. America')}</button>
          <button type="button" class="chip" data-region="himalaya">${tx(locale, 'ヒマラヤ', 'Himalaya')}</button>
          <button type="button" class="chip" data-region="oceania">${tx(locale, 'オセアニア', 'Oceania')}</button>
        </div>
        <div class="map-filter">
          <label for="carrier-filter" class="map-filter-label">${tx(locale, 'Carrier', 'Carrier')}</label>
          <select id="carrier-filter" class="map-select" aria-label="Filter by carrier">
            <option value="all">${tx(locale, 'すべてのキャリア', 'All carriers')}</option>
            ${observedFilterGroup}
            ${renderCarrierOptGroups(true)}
          </select>
        </div>
      </div>
      <div id="oms-map" aria-label="Open Mountain Signal Global 3D Globe Map"></div>
      <div class="legend">
        <div class="legend-group">
          <span><span class="status-dot live"></span>${tx(locale, '良好 good', 'good')}</span>
          <span><span class="status-dot warn"></span>${tx(locale, '不安定 weak', 'weak')}</span>
          <span><span class="status-dot off"></span>${tx(locale, '圏外 offline', 'offline')}</span>
        </div>
        <span>${tx(locale, '地球儀上のクリックで下のスポット報告に座標を自動入力 · 右上で球体/平面切替', 'Click anywhere on the globe to fill coordinates · Toggle Globe/Flat top-right')}</span>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '参加ソース', 'Contributors')}</h2>
      <p class="small">${tx(
        locale,
        '提供元 (source_id) ごとに分離保存し、公開 API で合算配信しています。異常時は該当ソースのみ即時に隔離できます。',
        'Stored per source_id and merged on read. Faulty or abusive sources can be paused independently.',
      )}</p>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>${tx(locale, 'Source', 'Source')}</th>
              <th>${tx(locale, 'Kind', 'Kind')}</th>
              <th class="num">${tx(locale, 'Cells', 'Cells')}</th>
              <th class="num">${tx(locale, 'Samples', 'Samples')}</th>
              <th>${tx(locale, 'Last Observed', 'Last Observed')}</th>
            </tr>
          </thead>
          <tbody id="contributors-tbody">
            ${contributorRows}
          </tbody>
        </table>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>${tx(locale, 'スポット報告', 'Quick Spot Report')}</h2>
          <p class="small">${tx(
            locale,
            '山小屋前・分岐・山頂などでの実測を1点から匿名投稿できます。個人情報は保存しません。',
            'Submit a single anonymous field observation. No personal data is stored.',
          )}</p>
          <form id="spot-form">
            <div class="form-grid">
              <div>
                <label for="spot-lat">Latitude</label>
                <input id="spot-lat" name="lat" type="number" step="0.0001" required placeholder="35.0221" />
              </div>
              <div>
                <label for="spot-lon">Longitude</label>
                <input id="spot-lon" name="lon" type="number" step="0.0001" required placeholder="135.7964" />
              </div>
              <div>
                <label for="spot-carrier">${tx(locale, 'Carrier', 'Carrier')}</label>
                <select id="spot-carrier" name="carrier">
                  ${renderCarrierOptGroups(false)}
                  <option value="__custom__">${tx(locale, 'その他（MCC/MNC または cc-slug を入力）', 'Other (MCC/MNC or cc-slug)')}</option>
                  <option value="unknown">${tx(locale, '不明 / 未選択', 'Unknown / Unset')}</option>
                </select>
              </div>
              <div>
                <label for="spot-status">${tx(locale, 'Status', 'Status')}</label>
                <select id="spot-status" name="status">
                  <option value="good">${tx(locale, '良好 (good)', 'Good')}</option>
                  <option value="weak">${tx(locale, '不安定 (weak)', 'Weak')}</option>
                  <option value="offline">${tx(locale, '圏外 (offline)', 'Offline')}</option>
                </select>
              </div>
            </div>
            <div class="field" id="spot-carrier-custom-wrap" style="display:none;">
              <label for="spot-carrier-custom">${tx(locale, 'Custom Carrier (MCC/MNC or cc-slug)', 'Custom Carrier (MCC/MNC or cc-slug)')}</label>
              <input id="spot-carrier-custom" type="text" placeholder="mccmnc:73001 or cl-entel" />
            </div>
            <div style="margin-top:16px;">
              <button type="submit" class="btn btn-primary">${tx(locale, '匿名で送信', 'Submit Report')}</button>
            </div>
            <div id="spot-msg" class="msg" role="status"></div>
          </form>
        </div>

        <div>
          <h2>${tx(locale, 'パートナー参加申請', 'Join as a Data Partner')}</h2>
          <p class="small">${tx(
            locale,
            '登山アプリ、山小屋、大会運営、自治体、研究機関の参加を受け付けています。Push API または HTTPS Pull 連携に対応します。',
            'Open to apps, mountain huts, race organizers, authorities, and researchers via Push API or HTTPS federation feeds.',
          )}</p>
          <form id="apply-form">
            <div class="form-grid">
              <div>
                <label for="app-org">${tx(locale, 'Organization / App', 'Organization / App')}</label>
                <input id="app-org" name="orgName" type="text" required placeholder="Example Trail App" />
              </div>
              <div>
                <label for="app-kind">${tx(locale, 'Kind', 'Kind')}</label>
                <select id="app-kind" name="kind">
                  <option value="app">${tx(locale, 'アプリ / サービス', 'App / Service')}</option>
                  <option value="hut">${tx(locale, '山小屋 / ガイド', 'Mountain Hut / Guide')}</option>
                  <option value="race">${tx(locale, '大会運営', 'Race Organizer')}</option>
                  <option value="municipality">${tx(locale, '自治体 / 団体', 'Municipality / Org')}</option>
                  <option value="federation">${tx(locale, 'Pull フェデレーション', 'Federation Feed')}</option>
                </select>
              </div>
              <div>
                <label for="app-email">${tx(locale, 'Contact Email', 'Contact Email')}</label>
                <input id="app-email" name="contactEmail" type="email" required placeholder="team@example.org" />
              </div>
              <div>
                <label for="app-url">${tx(locale, 'Website (optional)', 'Website (optional)')}</label>
                <input id="app-url" name="websiteUrl" type="url" placeholder="https://example.org" />
              </div>
            </div>
            <div class="field">
              <label for="app-feed">${tx(locale, 'HTTPS OMS Feed URL (optional)', 'HTTPS OMS Feed URL (optional)')}</label>
              <input id="app-feed" name="feedUrl" type="url" placeholder="https://example.org/api/signal.ndjson" />
            </div>
            <div class="field">
              <label for="app-note">${tx(locale, 'Notes / Region', 'Notes / Region')}</label>
              <textarea id="app-note" name="message" placeholder="${tx(locale, '対象山域、Push API 利用希望など', 'Target region, Push API interest, or questions')}"></textarea>
            </div>
            <div style="margin-top:16px;">
              <button type="submit" class="btn btn-primary">${tx(locale, '申請を送信', 'Submit Application')}</button>
            </div>
            <div id="apply-msg" class="msg" role="status"></div>
          </form>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, 'API クイックスタート', 'API Quickstart')}</h2>
      <div class="code-label">${tx(locale, 'Read · 認証不要 / CORS * / CC0-1.0', 'Read · No auth / CORS * / CC0-1.0')}</div>
      <pre><code>curl "${esc(geojsonUrl)}?carrier=ch-swisscom&amp;minSamples=1"
curl "${esc(geojsonUrl)}?carrier=docomo&amp;minSamples=1"
curl "${esc(ndjsonUrl)}?bbox=7.5,45.9,8.1,46.2"</code></pre>
      <div class="code-label">${tx(locale, 'Push Ingest · API キー制 / 生サンプルまたは匿名セル差分', 'Push Ingest · API key / Raw samples or pre-aggregated cell deltas')}</div>
      <pre><code>curl -X POST "${esc(ingestUrl)}" \\
  -H "Authorization: Bearer $OMS_CONTRIBUTOR_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{"cells":[{"latIdx":459767,"lonIdx":76586,"carrier":"mccmnc:22801","sampleCount":3,"reachableCount":3,"dbmSum":-276,"dbmCount":3}]}'</code></pre>
      <p class="small" style="margin-top:16px;"><a href="/signal/spec${q}">${tx(locale, '完全な技術仕様・プライバシー設計・キャリアコード・先行事例比較を見る →', 'Read the full technical specification, privacy model, carrier codes, and related projects →')}</a></p>
      <div class="note-line">${esc(locale === 'en' ? OMS_DISCLAIMER_EN : OMS_DISCLAIMER_JA)}</div>
    </section>
  `;

  const extraHead = `
    <link rel="stylesheet" href="https://unpkg.com/maplibre-gl@5.24.2/dist/maplibre-gl.css" />
    <script src="https://unpkg.com/maplibre-gl@5.24.2/dist/maplibre-gl.js"></script>
  `;

  const extraScript = `
(function(){
  var CARRIER_LABELS = ${JSON.stringify(carrierLabelsMap)};
  function carrierLabel(code) {
    if (!code || code === 'unknown') return 'unknown';
    if (CARRIER_LABELS[code]) return CARRIER_LABELS[code];
    if (String(code).indexOf('mccmnc:') === 0) return 'MCC/MNC ' + String(code).slice(7);
    return String(code);
  }
  function escapeHtml(s) {
    return String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;');
  }

  var mapEl = document.getElementById('oms-map');
  if (!mapEl || typeof maplibregl === 'undefined') return;

  var LIGHT_STYLE = 'https://tiles.openfreemap.org/styles/liberty';
  var DARK_STYLE = 'https://tiles.openfreemap.org/styles/dark';
  var REGIONS = {
    global: { center: ${JSON.stringify(initialCenter)}, zoom: 1.65 },
    japan: { center: [137.8, 36.2], zoom: 5.1 },
    alps: { center: [8.4, 46.5], zoom: 6.2 },
    'north-america': { center: [-110.5, 43.2], zoom: 4.1 },
    himalaya: { center: [84.5, 28.2], zoom: 5.7 },
    oceania: { center: [152.0, -33.0], zoom: 3.4 }
  };

  var currentCarrier = 'all';
  var activeProjection = 'globe';
  var lastGeoJson = { type: 'FeatureCollection', features: [] };

  function isDark() {
    return document.documentElement.dataset.theme === 'dark';
  }

  var map = new maplibregl.Map({
    container: 'oms-map',
    style: isDark() ? DARK_STYLE : LIGHT_STYLE,
    center: REGIONS.global.center,
    zoom: REGIONS.global.zoom,
    attributionControl: true
  });
  map.addControl(new maplibregl.NavigationControl(), 'top-right');
  if (typeof maplibregl.GlobeControl === 'function') {
    map.addControl(new maplibregl.GlobeControl(), 'top-right');
  }
  if (typeof maplibregl.GeolocateControl === 'function') {
    map.addControl(
      new maplibregl.GeolocateControl({
        positionOptions: { enableHighAccuracy: true },
        trackUserLocation: false
      }),
      'top-right'
    );
  }

  function applySkyAndProjection() {
    if (typeof map.setProjection === 'function') {
      try { map.setProjection({ type: activeProjection }); } catch (e) {}
    }
    if (typeof map.setSky === 'function') {
      try {
        map.setSky({
          'atmosphere-blend': ['interpolate', ['linear'], ['zoom'], 0, isDark() ? 0.65 : 0.72, 4, 0]
        });
      } catch (e) {}
    }
  }

  function ensureOmsLayers() {
    var src = map.getSource('oms-cells');
    if (src) {
      src.setData(lastGeoJson);
      return;
    }
    map.addSource('oms-cells', { type: 'geojson', data: lastGeoJson });
    map.addLayer({
      id: 'oms-halo',
      type: 'circle',
      source: 'oms-cells',
      maxzoom: 8,
      paint: {
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 0, 8, 4, 14, 8, 18],
        'circle-color': [
          'match', ['get', 'status'],
          'good', '#16a34a',
          'weak', '#d97706',
          'offline', '#dc2626',
          '#737373'
        ],
        'circle-opacity': ['interpolate', ['linear'], ['zoom'], 0, 0.28, 7, 0.12],
        'circle-blur': 0.8
      }
    });
    map.addLayer({
      id: 'oms-circles',
      type: 'circle',
      source: 'oms-cells',
      paint: {
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 1, 3.5, 5, 5, 10, 6.5, 14, 9, 17, 13],
        'circle-color': [
          'match', ['get', 'status'],
          'good', '#16a34a',
          'weak', '#d97706',
          'offline', '#dc2626',
          '#737373'
        ],
        'circle-opacity': 0.9,
        'circle-stroke-color': isDark() ? '#0c0c0c' : '#ffffff',
        'circle-stroke-width': 1
      }
    });
  }

  async function loadSignal() {
    try {
      var res = await fetch('/api/v1/signal.geojson?carrier=' + encodeURIComponent(currentCarrier));
      if (!res.ok) return;
      var data = await res.json();
      lastGeoJson = data;
      var cc = document.getElementById('map-cell-count');
      var sc = document.getElementById('map-sample-count');
      if (cc && data.summary) cc.textContent = Number(data.summary.totalCells || 0).toLocaleString();
      if (sc && data.summary) sc.textContent = Number(data.summary.totalSamples || 0).toLocaleString();
      var src = map.getSource('oms-cells');
      if (src) {
        src.setData(data);
      } else if (map.isStyleLoaded()) {
        ensureOmsLayers();
      }
    } catch (e) {}
  }

  map.on('style.load', function(){
    applySkyAndProjection();
    ensureOmsLayers();
  });

  map.on('load', loadSignal);

  // Attach interactive listeners once outside style.load so theme switches never duplicate handlers.
  map.on('click', 'oms-circles', function(e){
    var f = e.features && e.features[0];
    if (!f) return;
    var p = f.properties || {};
    var rate = Math.round(Number(p.reachableRate || 0) * 100);
    var breakdown = [];
    if (Array.isArray(p.carrierBreakdown)) {
      breakdown = p.carrierBreakdown;
    } else if (typeof p.carrierBreakdown === 'string') {
      try { breakdown = JSON.parse(p.carrierBreakdown); } catch (err) { breakdown = []; }
    }
    var carrierLines = breakdown.slice(0, 3).map(function(b){
      return escapeHtml(carrierLabel(b.carrier)) + ': ' + Math.round(Number(b.reachableRate || 0) * 100) + '% (' + Number(b.sampleCount || 0) + ')';
    }).join('<br/>');
    var html = '<strong>' + escapeHtml(p.id || '') + '</strong><br/>'
      + 'Status: <b>' + escapeHtml(p.status || '') + '</b> (' + rate + '%)<br/>'
      + 'Samples: ' + Number(p.sampleCount || 0) + ' (' + escapeHtml(p.confidence || 'low') + ')<br/>'
      + (p.avgDbm != null ? 'Avg dBm: ' + escapeHtml(p.avgDbm) + '<br/>' : '')
      + (carrierLines ? carrierLines + '<br/>' : '')
      + 'Sources: ' + Number(p.sourceCount || 1) + ' · ' + escapeHtml(p.lastObservedDate || '');
    new maplibregl.Popup().setLngLat(e.lngLat).setHTML(html).addTo(map);
  });
  map.on('mouseenter', 'oms-circles', function(){ map.getCanvas().style.cursor = 'pointer'; });
  map.on('mouseleave', 'oms-circles', function(){ map.getCanvas().style.cursor = ''; });

  map.on('click', function(e){
    var latInput = document.getElementById('spot-lat');
    var lonInput = document.getElementById('spot-lon');
    if (latInput && lonInput) {
      latInput.value = e.lngLat.lat.toFixed(4);
      lonInput.value = e.lngLat.lng.toFixed(4);
    }
  });

  window.addEventListener('omn-theme-change', function(ev){
    try {
      var proj = typeof map.getProjection === 'function' ? map.getProjection() : null;
      if (proj && proj.type) activeProjection = proj.type;
    } catch (e) {}
    var nextDark = ev && ev.detail ? ev.detail.theme === 'dark' : isDark();
    map.setStyle(nextDark ? DARK_STYLE : LIGHT_STYLE);
  });

  document.querySelectorAll('.chip[data-region]').forEach(function(btn){
    btn.addEventListener('click', function(){
      document.querySelectorAll('.chip[data-region]').forEach(function(b){ b.classList.remove('active'); });
      btn.classList.add('active');
      var key = btn.getAttribute('data-region') || 'global';
      var r = REGIONS[key] || REGIONS.global;
      map.flyTo({ center: r.center, zoom: r.zoom, essential: true });
    });
  });

  document.getElementById('carrier-filter')?.addEventListener('change', function(){
    currentCarrier = this.value || 'all';
    loadSignal();
  });

  var spotCarrierSel = document.getElementById('spot-carrier');
  var spotCarrierCustomWrap = document.getElementById('spot-carrier-custom-wrap');
  spotCarrierSel?.addEventListener('change', function(){
    if (spotCarrierCustomWrap) {
      spotCarrierCustomWrap.style.display = this.value === '__custom__' ? 'block' : 'none';
    }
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
        return '<tr><td>' + name + ' <span class="mono muted" style="font-size:12px;">' + escapeHtml(c.id) + '</span></td>'
          + '<td><span class="kind-tag">' + escapeHtml(c.kind) + '</span></td>'
          + '<td class="num mono">' + Number(c.cellCount || 0).toLocaleString() + '</td>'
          + '<td class="num mono">' + Number(c.sampleCount || 0).toLocaleString() + '</td>'
          + '<td class="mono muted">' + escapeHtml(c.lastObservedDate || '—') + '</td></tr>';
      }).join('');
    } catch (e) {}
  }

  var spotForm = document.getElementById('spot-form');
  spotForm?.addEventListener('submit', async function(ev){
    ev.preventDefault();
    var msg = document.getElementById('spot-msg');
    if (msg) { msg.className = 'msg'; msg.textContent = '...'; }
    var selectedCarrier = document.getElementById('spot-carrier').value;
    var carrierVal = selectedCarrier === '__custom__'
      ? (document.getElementById('spot-carrier-custom').value || '').trim() || 'unknown'
      : selectedCarrier;
    var payload = {
      lat: Number(document.getElementById('spot-lat').value),
      lon: Number(document.getElementById('spot-lon').value),
      carrier: carrierVal,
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
  ombStats: OmbStats;
  ombIssuers: PublicOmbIssuer[];
}): string {
  const { locale, githubRepoUrl, ombStats, ombIssuers } = params;
  const q = locale === 'en' ? '?lang=en' : '';

  const issuerRows = ombIssuers
    .map((issuer) => {
      const pubShort =
        issuer.publicKeyB64.length > 22
          ? `${issuer.publicKeyB64.slice(0, 12)}…${issuer.publicKeyB64.slice(-8)}`
          : issuer.publicKeyB64;
      const roleLabel = issuer.isSandbox
        ? tx(locale, '公開テスト', 'Sandbox')
        : tx(locale, '参加事業者', 'Issuer');
      const nameHtml = issuer.websiteUrl
        ? `<a class="text-link" href="${esc(issuer.websiteUrl)}" target="_blank" rel="noopener noreferrer">${esc(issuer.name)}</a>`
        : esc(issuer.name);
      return `<tr>
        <td><code>0x${esc(issuer.issuerId)}</code></td>
        <td>${nameHtml}</td>
        <td>${esc(roleLabel)}</td>
        <td><code>${esc(issuer.keyId)}</code></td>
        <td><code>${esc(pubShort)}</code></td>
      </tr>`;
    })
    .join('');

  const body = `
    <section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>OMB v${OMB_SPEC_VERSION} DRAFT LIVE</span>
        <span>·</span>
        <span>E2EE BLIND POST OFFICE</span>
        <span>·</span>
        <span>${OMB_DEFAULT_TTL_HOURS}H TTL</span>
      </div>
      <h1>Open Mountain Beacon (OMB)</h1>
      <p class="lead">${tx(
        locale,
        '雪崩ビーコンの 457 kHz 世界標準化にならい、異なるアプリ・機器・固定局のあいだで圏外すれ違い検知を相互に助け合うためのオープン安全規格です。ハブは中身の位置情報を一切復号できない「盲目の郵便局」として稼働しています。',
        'An interoperable offline proximity and fixed-station safety beacon protocol — a "digital 457 kHz". The hub operates as a blind post office that cannot decrypt hiker locations.',
      )}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/beacon/spec${q}">${tx(locale, 'OMB v0.1 技術仕様・サンドボックス', 'OMB v0.1 Spec & Sandbox')}</a>
        <a class="btn" href="${esc(githubRepoUrl)}/blob/main/docs/omb-spec-v0.1.md" target="_blank" rel="noopener noreferrer">Markdown ↗</a>
        <a class="text-link" href="${esc(githubRepoUrl)}/blob/main/docs/omb-charter-draft.md" target="_blank" rel="noopener noreferrer">${tx(locale, '設立趣意ドラフト ↗', 'Charter Draft ↗')}</a>
      </div>
    </section>

    <section class="stats-strip">
      <div class="stat">
        <span class="stat-label">${tx(locale, '登録 ISSUER', 'ACTIVE ISSUERS')}</span>
        <span class="stat-value">${ombStats.activeIssuers}</span>
      </div>
      <div class="stat">
        <span class="stat-label">${tx(locale, '保管中暗号文', 'QUEUED CIPHERTEXTS')}</span>
        <span class="stat-value">${ombStats.queuedSightings}</span>
      </div>
      <div class="stat">
        <span class="stat-label">${tx(locale, '自動削除 TTL', 'AUTO TTL')}</span>
        <span class="stat-value">${ombStats.ttlHours}h</span>
      </div>
      <div class="stat">
        <span class="stat-label">${tx(locale, 'サンドボックス', 'SANDBOX 0001')}</span>
        <span class="stat-value">${ombStats.sandboxEnabled ? 'LIVE' : 'OFF'}</span>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '仕組み（盲目の郵便局 / E2EE）', 'How It Works (Blind Post Office)')}</h2>
      <div class="cols-2" style="margin-top:18px;">
        <div>
          <ul class="plain-list">
            <li><strong>1. ${tx(locale, '発信（位置なし）', 'Broadcast (No Location)')}:</strong> ${tx(locale, '端末は [ver | flags | issuer_id(2B) | 15分回転EID(8B)] の 12 バイトのみ発信。GPS 座標や軌跡は無線に出しません。', 'Devices broadcast only 12 bytes: [ver | flags | issuer_id(2B) | 15-min rotating EID(8B)]. Never GPS coordinates or trails.')}</li>
            <li><strong>2. ${tx(locale, '受信・暗号化', 'Observe & Encrypt')}:</strong> ${tx(locale, 'すれ違ったアプリや固定局が issuer_id に対応する公開鍵で単一点目撃 {lat, lon, accuracy, observedAt} を X25519 + AES-256-GCM で暗号化。', 'Passing apps or fixed stations seal single-point sightings directly to the target issuer X25519 public key.')}</li>
            <li><strong>3. ${tx(locale, 'ハブ一時保管', 'Blind Hub Relay')}:</strong> ${tx(locale, 'openmountain.org は暗号文のみ保管（復号不可）。72 時間後に自動消滅し、全登山者の名簿や軌跡は作りません。', 'openmountain.org stores only opaque ciphertexts and deletes them automatically after 72 hours.')}</li>
            <li><strong>4. ${tx(locale, '各社 Pull・復号', 'Issuer Pull & Decrypt')}:</strong> ${tx(locale, '各事業者が自社プレフィックス宛てのみ取得して復号し、観測時刻と受信時刻を分けて本人・家族へ表示します。', 'Each issuer pulls only its own prefix, decrypts with its private key, and separates observed time from received time.')}</li>
          </ul>
        </div>
        <div>
          <div class="note-line warn" style="margin-top:0;">
            <strong>${tx(locale, 'ドラフト運用と境界', 'Draft Notice & Boundaries')}:</strong>
            ${tx(
              locale,
              'OMB v0.1 は相互運用検証・参加準備のための Draft 稼働版です。観測データは過去の近接事実に限られ、現在地・安否・救助を保証しません。正式な運営委員会移管および v1.0 採択に向けて継続的に議論・検証を進めます。',
              'OMB v0.1 is a live draft for interoperability evaluation. Sightings represent past proximity only and do not guarantee current location, safety, or rescue. Governance transfer and v1.0 stabilization remain open to participating organizations.',
            )}
          </div>
          <p class="small" style="margin-top:14px;">
            ${tx(
              locale,
              '自社の issuer_id（2B）と X25519 公開鍵の登録、または意見交換は GitHub Discussions または電波ハブの参加申請フォームからご連絡ください。',
              'To register your issuer_id prefix and X25519 public key, reach out via GitHub Discussions or the partner application form on the Signal Hub page.',
            )}
          </p>
          <div class="actions" style="margin-top:16px;">
            <a class="text-link" href="/signal${q}#apply">${tx(locale, '参加申請・お問い合わせ →', 'Apply to Participate →')}</a>
          </div>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '公開鍵ディレクトリ（/api/v1/omb/issuers）', 'Public Issuer Directory')}</h2>
      <p class="small">${tx(
        locale,
        '受信アプリ・固定局はこの JSON を取得してオフラインキャッシュし、圏外の山中でも即座に E2EE 暗号化できます。',
        'Observer apps and fixed stations can cache this JSON offline to seal sightings even without cellular coverage.',
      )}</p>
      <div class="table-wrap" style="margin-top:16px;">
        <table>
          <thead>
            <tr>
              <th>issuer_id</th>
              <th>${tx(locale, '組織 / サービス', 'Organization')}</th>
              <th>${tx(locale, '種別', 'Kind')}</th>
              <th>key_id</th>
              <th>X25519 publicKey</th>
            </tr>
          </thead>
          <tbody>
            ${issuerRows || `<tr><td colspan="5" class="muted">No active issuers</td></tr>`}
          </tbody>
        </table>
      </div>
    </section>
  `;

  return layoutShell({
    locale,
    title: 'Open Mountain Beacon (OMB) — Open Mountain Network',
    active: 'beacon',
    githubRepoUrl,
    body,
  });
}

export function renderBeaconSpecPage(params: {
  locale: Locale;
  baseUrl: string;
  githubRepoUrl: string;
}): string {
  const { locale, baseUrl, githubRepoUrl } = params;
  const q = locale === 'en' ? '?lang=en' : '';

  const nodeExample = `import crypto from 'node:crypto';

const HUB = '${baseUrl}';
const ISSUER_ID = '${OMB_SANDBOX_ISSUER_ID}';
const KEY_ID = '${OMB_SANDBOX_KEY_ID}';
const PUB_B64 = '${OMB_SANDBOX_KEYPAIR.publicKeyB64}';
const PRIV_B64 = '${OMB_SANDBOX_KEYPAIR.privateKeyB64}'; // public sandbox only!
const EID = '0123456789abcdef';

const SPKI = Buffer.from('302a300506032b656e032100', 'hex');
const PKCS8 = Buffer.from('302e020100300506032b656e04220420', 'hex');

// 1. Encrypt single-point sighting to issuer public key
const recipientPubRaw = Buffer.from(PUB_B64, 'base64');
const recipientPub = crypto.createPublicKey({ key: Buffer.concat([SPKI, recipientPubRaw]), format: 'der', type: 'spki' });
const eph = crypto.generateKeyPairSync('x25519');
const ephPubRaw = eph.publicKey.export({ format: 'der', type: 'spki' }).subarray(-32);
const ss = crypto.diffieHellman({ privateKey: eph.privateKey, publicKey: recipientPub });
const aad = Buffer.from(\`omb-v0.1|\${ISSUER_ID}|\${EID}\`, 'utf8');
const key = Buffer.from(crypto.hkdfSync('sha256', ss, Buffer.concat([ephPubRaw, recipientPubRaw]), aad, 32));
const nonce = crypto.randomBytes(12);
const cipher = crypto.createCipheriv('aes-256-gcm', key, nonce);
cipher.setAAD(aad);
const pt = JSON.stringify({ v: 1, lat: 35.0262, lon: 135.7985, accuracyM: 12, observedAtMs: Date.now(), rssi: -70, observerKind: 'sandbox' });
const ct = Buffer.concat([cipher.update(pt, 'utf8'), cipher.final()]);
const sealedB64 = Buffer.concat([ephPubRaw, nonce, cipher.getAuthTag(), ct]).toString('base64');

// 2. Submit to blind hub (no auth needed for 0001 sandbox)
await fetch(\`\${HUB}/api/v1/omb/sightings\`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ sightings: [{ issuerId: ISSUER_ID, eidHex: EID, keyId: KEY_ID, sealedB64 }] }),
});

// 3. Pull & decrypt with sandbox private key
const pulled = await fetch(\`\${HUB}/api/v1/omb/issuers/\${ISSUER_ID}/sightings?after=0&limit=10\`).then(r => r.json());
console.log('pulled count:', pulled.sightings.length);`;

  const body = `
    <section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>SPECIFICATION v${OMB_SPEC_VERSION} DRAFT</span>
        <span>·</span>
        <span>${OMB_ENC_SCHEME}</span>
        <span>·</span>
        <span>APACHE-2.0</span>
      </div>
      <h1>${tx(locale, 'OMB v0.1 技術仕様', 'OMB v0.1 Technical Specification')}</h1>
      <p class="lead">${tx(
        locale,
        'Open Mountain Beacon (OMB) の BLE パケット形式、事業者プレフィックス（issuer_id）、X25519 / AES-256-GCM 盲目リレー暗号、API リファレンス、公開サンドボックス (0001) の検証手順です。',
        'Wire format, 2-byte issuer prefixes, X25519/AES-256-GCM blind relay encryption, hub HTTP APIs, and public sandbox (0001) quickstart for Open Mountain Beacon v0.1.',
      )}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/beacon${q}">${tx(locale, 'OMB ハブ状況へ', 'Open OMB Hub')}</a>
        <a class="btn" href="${esc(githubRepoUrl)}/blob/main/docs/omb-spec-v0.1.md" target="_blank" rel="noopener noreferrer">Markdown (GitHub) ↗</a>
        <a class="text-link" href="/api/v1/omb/issuers">/api/v1/omb/issuers ↗</a>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>${tx(locale, '1. BLE 識別子・パケット形式', '1. BLE Identifiers & Packet')}</h2>
          <div class="table-wrap" style="margin-top:12px;">
            <table>
              <tbody>
                <tr><th>Service UUID</th><td><code>${OMB_SERVICE_UUID}</code></td></tr>
                <tr><th>GATT Char UUID</th><td><code>${OMB_CHAR_UUID}</code></td></tr>
                <tr><th>Payload (12B)</th><td><code>[0x01, flags, issuer_hi, issuer_lo, eid(8B)]</code></td></tr>
                <tr><th>LocalName</th><td><code>OMB:&lt;issuer4hex&gt;:&lt;eid16hex&gt;</code></td></tr>
                <tr><th>Legacy iBeacon</th><td><code>${OMB_LEGACY_IBUKI_IBEACON_UUID}</code></td></tr>
              </tbody>
            </table>
          </div>
          <p class="small" style="margin-top:12px;">${tx(
            locale,
            '固定ゲートウェイ等の旧型 iBeacon 受信機では、EID 先頭 4 バイト (b0..b3) を専用 Major 範囲 0xC000..0xFFFF に決定論的マッピングして互換発信できます。',
            'Legacy iBeacon-only gateways can map the first 4 bytes of EID deterministically into Major 0xC000..0xFFFF.',
          )}</p>
          <pre><code>major = 0xC000 | (((b0 &amp; 0x3F) &lt;&lt; 8) | b1)
minor = (b2 &lt;&lt; 8) | b3</code></pre>
        </div>
        <div>
          <h2>${tx(locale, '2. issuer_id プレフィックス割当', '2. Issuer Prefix Allocation')}</h2>
          <div class="table-wrap" style="margin-top:12px;">
            <table>
              <thead>
                <tr><th>Range</th><th>${tx(locale, '用途', 'Purpose')}</th></tr>
              </thead>
              <tbody>
                <tr><td><code>0x0000</code></td><td>${tx(locale, '予約（無効）', 'Reserved (invalid)')}</td></tr>
                <tr><td><code>0x0001</code></td><td>${tx(locale, '公開サンドボックス（無認証テスト可）', 'Public Sandbox (unauthenticated)')}</td></tr>
                <tr><td><code>0x0002–0x00ff</code></td><td>${tx(locale, '準備会・共同試験用予約', 'Working group reserved')}</td></tr>
                <tr><td><code>0x0100</code></td><td>IBUKI (OND Inc.)</td></tr>
                <tr><td><code>0x0101–0xfeff</code></td><td>${tx(locale, '参加アプリ・山小屋・大会・機器', 'Participating issuers')}</td></tr>
                <tr><td><code>0xff00–0xffff</code></td><td>${tx(locale, 'ローカル実験専用（ハブ非転送）', 'Local-only (never relayed)')}</td></tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '3. E2EE 暗号方式（omb-x25519-aes256gcm-v1）', '3. E2EE Sealing (omb-x25519-aes256gcm-v1)')}</h2>
      <p class="small">${tx(
        locale,
        '外部暗号ライブラリ不要で、Node.js 22+ 標準 node:crypto / Swift CryptoKit / Kotlin で実装可能です。ハブ側は issuer_id と 15 分丸め時刻バケットしか見られず、緯度経度・精度・RSSI・観測者の身元は暗号文内に閉じ込められます。',
        'Uses standard primitives available in Node.js 22+, Swift CryptoKit, and Kotlin. The hub only sees the issuer prefix and 15-minute rounded bucket; coordinates and metadata stay sealed.',
      )}</p>
      <pre><code>1. (ephPriv, ephPub[32]) = X25519.generateKeyPair()
2. ss  = X25519(ephPriv, issuerPub[32])
3. aad = UTF8("omb-v0.1|" + issuerIdLowerHex4 + "|" + eidLowerHex16)
4. key = HKDF-SHA256(ikm=ss, salt=ephPub || issuerPub, info=aad, len=32)
5. ct, tag[16] = AES-256-GCM(key, nonce[12], aad, JSON_PLAINTEXT)
6. sealedB64 = base64(ephPub[32] || nonce[12] || tag[16] || ct)</code></pre>
    </section>

    <section class="band">
      <h2>${tx(locale, '4. HTTP API リファレンス', '4. HTTP API Reference')}</h2>
      <div class="table-wrap" style="margin-top:12px;">
        <table>
          <thead>
            <tr><th>Method</th><th>Path</th><th>Auth</th><th>${tx(locale, '内容', 'Description')}</th></tr>
          </thead>
          <tbody>
            <tr><td><code>GET</code></td><td><code>/api/v1/omb/issuers</code></td><td>Public</td><td>${tx(locale, '公開鍵ディレクトリ JSON', 'Active issuer public key directory')}</td></tr>
            <tr><td><code>GET</code></td><td><code>/api/v1/omb/stats</code></td><td>Public</td><td>${tx(locale, '匿名稼働統計 JSON', 'Anonymous operational stats')}</td></tr>
            <tr><td><code>POST</code></td><td><code>/api/v1/omb/sightings</code></td><td>Bearer / 0001 Public</td><td>${tx(locale, 'E2EE 暗号文の投入（最大 200 件）', 'Submit E2EE-sealed sightings (max 200)')}</td></tr>
            <tr><td><code>GET</code></td><td><code>/api/v1/omb/issuers/:id/sightings</code></td><td>Issuer Bearer / 0001 Public</td><td>${tx(locale, 'カーソル取得 (?after=0&limit=200)', 'Cursor pull (?after=0&limit=200)')}</td></tr>
          </tbody>
        </table>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '5. 公開サンドボックス (0x0001) クイックテスト', '5. Public Sandbox (0x0001) Quickstart')}</h2>
      <p class="small">${tx(
        locale,
        '登録不要で以下の公開テスト鍵ペアを使って、今すぐ暗号化 POST → Pull 取得 → 復号の往復テストを試せます（実利用者の位置情報は絶対に送らないでください）。',
        'Test end-to-end encrypt → POST → Pull → decrypt immediately with this intentionally public test keypair (never send real hiker locations to 0001).',
      )}</p>
      <pre><code>${esc(nodeExample)}</code></pre>
    </section>
  `;

  return layoutShell({
    locale,
    title: 'OMB v0.1 Technical Specification — Open Mountain Network',
    active: 'beacon',
    githubRepoUrl,
    body,
  });
}

export function renderUpdatesPage(params: {
  locale: Locale;
  baseUrl: string;
  githubRepoUrl: string;
}): string {
  const { locale, githubRepoUrl } = params;

  const body = `
    <section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>CHANGELOG</span>
        <span>·</span>
        <span>${UPDATES.length} ENTRIES</span>
      </div>
      <h1>${tx(locale, '更新情報', 'Updates & Changelog')}</h1>
      <p class="lead">${tx(
        locale,
        'Open Mountain Network ハブ、OMS 仕様・API、計測 SDK、OMB 準備会ドラフトの更新履歴です。',
        'Release notes and announcements for the Open Mountain Network hub, OMS specifications, Expo SDK, and OMB working group drafts.',
      )}</p>
      <div class="actions">
        <a class="btn" href="/feed.xml">RSS Feed</a>
        <a class="btn" href="/api/v1/updates">JSON API</a>
        <a class="text-link" href="${esc(githubRepoUrl)}/commits/main" target="_blank" rel="noopener noreferrer">${tx(locale, 'GitHub コミット履歴', 'Commit history')} ↗</a>
      </div>
    </section>

    <section class="band" style="border-top:0; margin-top:40px; padding-top:0;">
      <div class="update-list">
        ${renderUpdateRows(UPDATES, locale)}
      </div>
    </section>
  `;

  return layoutShell({
    locale,
    title: 'Updates — Open Mountain Network',
    active: 'updates',
    githubRepoUrl,
    body,
  });
}

export function renderSignalSpecPage(params: {
  locale: Locale;
  baseUrl: string;
  githubRepoUrl: string;
}): string {
  const { locale, baseUrl, githubRepoUrl } = params;
  const q = locale === 'en' ? '?lang=en' : '';
  const sampleJson = `{
  "type": "FeatureCollection",
  "specVersion": "${OMS_SPEC_VERSION}",
  "license": "${OMS_LICENSE}",
  "generatedAt": "2026-12-26T05:00:00Z",
  "gridDegrees": 0.0001,
  "minSamples": 1,
  "summary": {
    "totalCells": 1,
    "totalSamples": 12,
    "byCarrier": { "docomo": 6, "au": 4, "softbank": 2, "rakuten": 0, "unknown": 0 },
    "activeSources": 2,
    "lastObservedDate": "2026-12-26"
  },
  "features": [
    {
      "type": "Feature",
      "geometry": { "type": "Point", "coordinates": [135.7964, 35.0221] },
      "properties": {
        "id": "oms:350221:1357964",
        "latIdx": 350221,
        "lonIdx": 1357964,
        "carrier": "all",
        "status": "good",
        "confidence": "high",
        "sampleCount": 12,
        "reachableRate": 0.92,
        "avgDbm": -96,
        "avgLevel": 3,
        "avgRttMs": 84,
        "dominantRadio": "lte",
        "lastObservedDate": "2026-12-26",
        "sourceCount": 2,
        "carrierBreakdown": [
          { "carrier": "docomo", "status": "good", "sampleCount": 6, "reachableRate": 1.0, "avgDbm": -91, "avgLevel": 3, "avgRttMs": 72, "dominantRadio": "lte" }
        ]
      }
    }
  ]
}`;

  const body = `
    <section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>SPECIFICATION v${OMS_SPEC_VERSION}</span>
        <span>·</span>
        <span>DATA ${OMS_LICENSE}</span>
        <span>·</span>
        <span>REFERENCE</span>
      </div>
      <h1>${tx(locale, 'OMS v0.1 技術仕様', 'OMS v0.1 Technical Specification')}</h1>
      <p class="lead">${tx(
        locale,
        'Open Mountain Signal (OMS) のデータモデル、0.0001° メッシュ計算、端末計測方式、プライバシー 4 重ガード、キャリア正規化、API・高負荷配信設計、先行事例との補完関係をまとめた技術リファレンスです。',
        'Technical reference covering the OMS data model, 0.0001° grid math, mobile measurement architecture, 4-layer privacy safeguards, carrier codes, APIs, caching, and related projects.',
      )}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/signal${q}">${tx(locale, '電波マップ・ハブへ', 'Open Signal Hub')}</a>
        <a class="btn" href="${esc(githubRepoUrl)}/blob/main/docs/oms-spec-v0.1.md" target="_blank" rel="noopener noreferrer">Markdown (GitHub) ↗</a>
        <a class="text-link" href="${esc(githubRepoUrl)}/tree/main/packages/oms-expo-signal" target="_blank" rel="noopener noreferrer">Expo SDK ↗</a>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>${tx(locale, '1. 理念と役割分担', '1. Philosophy & Scope')}</h2>
          <p class="small">${tx(
            locale,
            'キャリア公式エリア図はシミュレーションベースであり、深い谷・湿った樹林帯・稜線の陰などの山岳実態を反映しきれないことがあります。一方で、1社や1アプリだけで全国の山を測り切ることは不可能です。',
            'Carrier coverage maps are simulation-based and often miss deep valleys, wet canopy, and ridge shadows — yet no single app can survey every mountain trail alone.',
          )}</p>
          <p class="small">${tx(
            locale,
            '静的な登山道の「線」は世界標準の OpenStreetMap (OSM) に委ね、OMS は「実際にどの尾根・谷で電波が届いたか（確認済み圏外を含む）」という生きている安全レイヤーを CC0-1.0 で開きます。',
            'Static trail geometry stays in OpenStreetMap (OSM). OMS dedicates real-world cellular reachability — including confirmed offline zones — to the public domain under CC0-1.0.',
          )}</p>
        </div>
        <div>
          <h2>${tx(locale, '2. メッシュ定義（0.0001°）', '2. Grid Definition (0.0001°)')}</h2>
          <p class="small">${tx(
            locale,
            'WGS84 座標を 0.0001°（緯度 35° 付近で緯度約 11m × 経度約 9m）で量子化します。南アルプス等で見られる「数 m だけ電波が入る」ピンポイントな地点を保持するためです。',
            'WGS84 coordinates are quantized to 0.0001° (~11m lat × ~9m lon around 35°N) so narrow ridge reception spots are preserved rather than smoothed away.',
          )}</p>
          <pre><code>latIdx = Math.round(lat * 10000)
lonIdx = Math.round(lon * 10000)
id     = "oms:" + latIdx + ":" + lonIdx
// Roll up to ~111m when zooming out:
coarse = Math.round(latIdx / 10)</code></pre>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '3. 端末計測の仕組み（OS 制約への対応）', '3. Mobile Measurement Architecture')}</h2>
      <div class="cols-2">
        <div>
          <h3>Android</h3>
          <p class="small">${tx(
            locale,
            'TelephonyManager / CellInfo + ConnectivityManager を使用し、READ_PHONE_STATE 権限なしでキャリア MCC/MNC、通信種別（5G / LTE / 3G / none）、アンテナレベル（0〜4）、受信強度 dBm（-140〜-44）、実測 RTT を取得します。',
            'Uses TelephonyManager / CellInfo + ConnectivityManager (no READ_PHONE_STATE required) to record carrier MCC/MNC, radio (5g/lte/3g/none), bar level (0–4), dBm (-140 to -44), and measured RTT.',
          )}</p>
        </div>
        <div>
          <h3>iOS</h3>
          <p class="small">${tx(
            locale,
            'Apple の公開 API（Network.NWPathMonitor）のみで到達可否・セルラー接続有無・RTT を計測します。OS 制約上キャリア自動取得と dBm 取得は不可のため、キャリアは任意のユーザー選択を使用します。10 秒間隔＋圏外⇔圏内切替時は 3 秒デバウンスで即記録します。',
            'Uses Apple public Network.NWPathMonitor only for reachability, cellular interface state, and RTT. Because iOS restricts carrier/dBm APIs, carrier selection is optional and user-provided. Sampling runs every 10s plus immediate capture on connectivity transitions (3s debounce).',
          )}</p>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '4. プライバシー 4 重ガード', '4. Four-Layer Privacy Safeguards')}</h2>
      <div class="cols-2" style="gap:24px 48px;">
        <div>
          <div class="mono muted" style="font-size:11px; margin-bottom:4px;">01</div>
          <h3>${tx(locale, '識別子を一切保存しない', 'Zero Identifiers Stored')}</h3>
          <p class="small">${tx(locale, '集約テーブル（signal_cells）は構造上、ユーザー ID・端末 ID・山行 ID を保持しません。', 'The aggregation schema holds no user ID, device ID, or activity ID.')}</p>
        </div>
        <div>
          <div class="mono muted" style="font-size:11px; margin-bottom:4px;">02</div>
          <h3>${tx(locale, '発着 200m の強制除外', '200m Endpoint Trim')}</h3>
          <p class="small">${tx(locale, '自宅や駐車場付近の混入を防ぐため、生サンプルバッチの開始・終了地点から 200m 以内を自動破棄します。', 'Raw sample batches automatically discard points within 200m of start and end locations.')}</p>
        </div>
        <div>
          <div class="mono muted" style="font-size:11px; margin-bottom:4px;">03</div>
          <h3>${tx(locale, '滞留バイアス防止（最大 3 件）', 'Dwell Bias Cap (Max 3)')}</h3>
          <p class="small">${tx(locale, '1 回の送信バッチで同一セルにカウントするのは最大 3 サンプルまでに制限します。', 'At most 3 samples per cell per uploaded batch are counted to prevent dwell bias.')}</p>
        </div>
        <div>
          <div class="mono muted" style="font-size:11px; margin-bottom:4px;">04</div>
          <h3>${tx(locale, '日付丸め＆信頼度表示', 'Date Coarsening & Confidence')}</h3>
          <p class="small">${tx(locale, '公開 API は観測日時を UTC の YYYY-MM-DD に丸め、サンプル数に応じた confidence（low / medium / high）を明示します。', 'Exports round observation times to UTC YYYY-MM-DD and include explicit confidence tiers (low/medium/high).')}</p>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '5. 世界対応キャリア正規化コード（3 層形式）', '5. Global Carrier Normalization Codes (3-Tier Format)')}</h2>
      <p class="small">${tx(
        locale,
        '世界中の携帯キャリアを扱えるよう、汎用 ITU E.212 形式（mccmnc:<5〜6桁>）、主要山岳地域の正規スラッグ（<iso2>-<operator>、日本のみ後方互換の短縮名維持）、および unknown の 3 層で正規化します。複数 MNC を持つキャリアも自動集約され、Android 自動取得と iOS 手動選択が同一コードで合算されます。',
        'To cover networks worldwide, OMS normalizes carriers in three tiers: universal ITU E.212 codes (mccmnc:<5–6 digits>), canonical <iso2>-<operator> slugs for major mountain regions (plus backward-compatible Japan slugs), and unknown. Multi-MNC carriers collapse cleanly so Android MCC/MNC and iOS manual entries merge.',
      )}</p>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>${tx(locale, 'Tier / Region', 'Tier / Region')}</th>
              <th>Code</th>
              <th>MCC/MNC</th>
              <th>${tx(locale, '対象ネットワーク', 'Networks / Rule')}</th>
            </tr>
          </thead>
          <tbody>
            <tr><td>Japan (legacy compat)</td><td class="mono">docomo / au / softbank / rakuten</td><td class="mono">44010 / 44050–54 / 44020–21 / 44011</td><td>NTT docomo / KDDI au / SoftBank / Rakuten Mobile</td></tr>
            <tr><td>North America</td><td class="mono">us-verizon / us-att / us-tmobile</td><td class="mono">311480 / 310410 / 310260 …</td><td>Verizon / AT&amp;T / T-Mobile (CA: ca-telus / ca-bell / ca-rogers)</td></tr>
            <tr><td>Switzerland / Alps</td><td class="mono">ch-swisscom / ch-sunrise / ch-salt</td><td class="mono">22801 / 22802 / 22803</td><td>Swisscom / Sunrise / Salt</td></tr>
            <tr><td>France / Italy / Austria</td><td class="mono">fr-orange / it-tim / at-a1 …</td><td class="mono">20801 / 22201 / 23201 …</td><td>Orange / TIM / WINDTRE / A1 / Magenta / Drei / Telekom / O2</td></tr>
            <tr><td>UK / Spain / Norway</td><td class="mono">gb-ee / es-movistar / no-telenor …</td><td class="mono">23430 / 21407 / 24201 …</td><td>EE / Vodafone / Three / Movistar / Telenor / Telia</td></tr>
            <tr><td>Oceania</td><td class="mono">au-telstra / nz-spark …</td><td class="mono">50501 / 53005 …</td><td>Telstra / Optus / Spark / One NZ / 2degrees</td></tr>
            <tr><td>Asia (KR / TW / NP)</td><td class="mono">kr-skt / tw-cht / np-ntc …</td><td class="mono">45005 / 46692 / 42901 …</td><td>SKT / KT / LG U+ / Chunghwa / Nepal Telecom / Ncell</td></tr>
            <tr><td>${tx(locale, '全世界フォールバック', 'Global Fallback')}</td><td class="mono">mccmnc:&lt;5–6 digits&gt;</td><td class="mono">e.g. 73001</td><td>${tx(locale, '未登録キャリアはそのまま ITU E.212 形式で保存（例: mccmnc:73001）', 'Unlisted carriers anywhere on Earth stored as ITU E.212 (e.g. mccmnc:73001)')}</td></tr>
            <tr><td>${tx(locale, '任意地域スラッグ', 'Custom Regional Slug')}</td><td class="mono">&lt;iso2&gt;-&lt;slug&gt;</td><td class="mono">—</td><td>${tx(locale, '例: cl-entel / ar-personal / pe-claro', 'e.g. cl-entel / ar-personal / pe-claro')}</td></tr>
            <tr><td>${tx(locale, '未設定', 'Unset')}</td><td class="mono">unknown</td><td class="mono">—</td><td>${tx(locale, '未選択・判定不能（iOS 等）', 'Unset / unavailable (e.g. iOS)')}</td></tr>
          </tbody>
        </table>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '6. 出力フィールド一覧 & GeoJSON 例', '6. Field Reference & Sample GeoJSON')}</h2>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Field</th>
              <th>Type</th>
              <th>${tx(locale, '説明', 'Description')}</th>
            </tr>
          </thead>
          <tbody>
            <tr><td class="mono">id</td><td class="mono">string</td><td>oms:&lt;latIdx&gt;:&lt;lonIdx&gt;</td></tr>
            <tr><td class="mono">latIdx / lonIdx</td><td class="mono">integer</td><td>round(lat * 10000) / round(lon * 10000)</td></tr>
            <tr><td class="mono">carrier</td><td class="mono">string</td><td>${tx(locale, 'all または正規化キャリアコード', 'all or normalized carrier code')}</td></tr>
            <tr><td class="mono">status</td><td class="mono">enum</td><td>good / weak / offline</td></tr>
            <tr><td class="mono">confidence</td><td class="mono">enum</td><td>low (1–2) / medium (3–9) / high (10+)</td></tr>
            <tr><td class="mono">sampleCount</td><td class="mono">integer</td><td>${tx(locale, 'セル内の集計サンプル数', 'Aggregated samples in cell')}</td></tr>
            <tr><td class="mono">reachableRate</td><td class="mono">number</td><td>${tx(locale, '到達率 (0.0–1.0)', 'Reachability ratio (0.0–1.0)')}</td></tr>
            <tr><td class="mono">avgDbm</td><td class="mono">number | null</td><td>${tx(locale, '平均受信強度 dBm（主に Android）', 'Mean received power in dBm (mainly Android)')}</td></tr>
            <tr><td class="mono">avgLevel</td><td class="mono">number | null</td><td>${tx(locale, '平均アンテナレベル (0–4)', 'Mean signal bar level (0–4)')}</td></tr>
            <tr><td class="mono">avgRttMs</td><td class="mono">number | null</td><td>${tx(locale, '平均 RTT 応答時間 (ms)', 'Mean round-trip latency (ms)')}</td></tr>
            <tr><td class="mono">dominantRadio</td><td class="mono">enum</td><td>5g / lte / 3g / none / unknown</td></tr>
            <tr><td class="mono">lastObservedDate</td><td class="mono">string</td><td>${tx(locale, '最終観測日 (YYYY-MM-DD UTC)', 'Last observed date (YYYY-MM-DD UTC)')}</td></tr>
            <tr><td class="mono">sourceCount</td><td class="mono">integer</td><td>${tx(locale, '合算された有効提供元数', 'Number of active contributing sources')}</td></tr>
            <tr><td class="mono">carrierBreakdown</td><td class="mono">array</td><td>${tx(locale, 'キャリア別内訳配列', 'Per-carrier breakdown array')}</td></tr>
          </tbody>
        </table>
      </div>
      <div class="code-label">Sample Response · GET ${esc(baseUrl)}/api/v1/signal.geojson</div>
      <pre><code>${esc(sampleJson)}</code></pre>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>${tx(locale, '7. 高負荷配信・キャッシュ設計', '7. Caching & High-Traffic Design')}</h2>
          <p class="small">${tx(
            locale,
            '公開 API（GeoJSON / NDJSON / stats / contributors）はインメモリ LRU スナップショットキャッシュ、ETag（If-None-Match 時は 304 Not Modified）、gzip 事前圧縮、および Cache-Control（max-age=60, s-maxage=300, stale-while-revalidate=600）で配信しています。',
            'Public read APIs serve from a bounded in-memory LRU snapshot cache with pre-compressed gzip buffers, ETag (304 Not Modified), and Cache-Control (max-age=60, s-maxage=300, stale-while-revalidate=600).',
          )}</p>
          <p class="small">${tx(
            locale,
            '書き込み時（Push / スポット報告 / ソース停止 / Pull 同期）にキャッシュ世代を即時更新し、整合性と高速応答を両立します。',
            'Any write path (ingest, spot report, pause, or federation sync) immediately bumps the cache generation for fresh responses without overloading SQLite.',
          )}</p>
        </div>
        <div>
          <h2>${tx(locale, '8. 3 つの参加経路とソース分離', '8. Contribution Paths & Isolation')}</h2>
          <ul class="plain-list" style="margin-top:0;">
            <li><strong>Push Ingest</strong> — ${tx(locale, 'API キー制。生サンプルまたは事前集計匿名セル差分。', 'API key auth. Raw samples or pre-aggregated cell deltas.')}</li>
            <li><strong>Spot Report</strong> — ${tx(locale, '開発不要の単発手動報告（レート制限・IP 非保存）。', 'No-code single-point field report (rate limited, no IP stored).')}</li>
            <li><strong>Pull Federation</strong> — ${tx(locale, 'HTTPS 公開フィードを定期取得（SSRF 対策付き）。', 'Pull-sync external HTTPS CC0 feeds (SSRF-guarded).')}</li>
          </ul>
          <p class="small muted" style="margin-top:10px;">${tx(
            locale,
            '全データは source_id ごとに分離保存されるため、異常値やスパムが混入しても該当ソースのみ即座に停止できます。',
            'Stored keyed by source_id so faulty or abusive feeds can be paused instantly without affecting others.',
          )}</p>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>${tx(locale, '9. 先行事例との位置づけ・補完関係', '9. Related Projects & Complementarity')}</h2>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Project</th>
              <th>${tx(locale, '対象', 'Focus')}</th>
              <th>License</th>
              <th>${tx(locale, 'OMS との関係', 'Relation to OMS')}</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>OpenStreetMap (OSM)</td>
              <td>${tx(locale, '静的な登山道・地形', 'Static trails & maps')}</td>
              <td class="mono">ODbL</td>
              <td>${tx(locale, '道は OSM に任せ、OMS は電波レイヤーのみ重ねます。', 'Trails stay in OSM; OMS overlays signal only.')}</td>
            </tr>
            <tr>
              <td>OpenCelliD / beaconDB</td>
              <td>${tx(locale, '基地局・Wi-Fi 測位位置', 'Tower/Wi-Fi geolocation')}</td>
              <td class="mono">CC BY-SA / PD</td>
              <td>${tx(locale, '測位用基地局DB。OMS は登山道の到達率・圏外地点を扱います。', 'Maps tower locations; OMS tracks trail reachability & offline zones.')}</td>
            </tr>
            <tr>
              <td>CellMapper / Opensignal / nPerf</td>
              <td>${tx(locale, '電波強度・速度マップ', 'Signal & speed maps')}</td>
              <td class="mono">Proprietary</td>
              <td>${tx(locale, '商用・非公開基盤。OMS は Apache-2.0 + CC0-1.0 で完全開放。', 'Closed raw datasets; OMS is fully open.')}</td>
            </tr>
            <tr>
              <td>Ookla Open Data</td>
              <td>${tx(locale, '四半期速度タイル', 'Speed-test tiles')}</td>
              <td class="mono">CC BY-NC-SA</td>
              <td>${tx(locale, '非商用限定かつ測定成功地点のみ。OMS は商用可・圏外含む。', 'Non-commercial and excludes offline dead zones.')}</td>
            </tr>
            <tr>
              <td>${tx(locale, '山の電波地図 (chizroid.info)', 'Yama no Denpa Chizu (JP)')}</td>
              <td>${tx(locale, '登山者の実測電波共有', 'Community trail signal map')}</td>
              <td class="mono">Community</td>
              <td>${tx(locale, '日本の登山界の大先輩。OMS は CC0 API・iOS/Android SDK・双方向ハブで補完。', 'Valued pioneer; OMS adds CC0 API, iOS/Android SDK & two-way hub.')}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p class="small muted" style="margin-top:12px;">${tx(
        locale,
        '※ 将来（v0.2+）は、スマホ直接衛星通信（樹林帯遮蔽や上り帯域制約がある補完経路）に向けて radio 値へ satellite を追加できる拡張余地を設けています。',
        'Future (v0.2+) revisions may add "satellite" to the radio enum to complement terrestrial coverage observations.',
      )}</p>
      <div class="note-line">${esc(locale === 'en' ? OMS_DISCLAIMER_EN : OMS_DISCLAIMER_JA)}</div>
    </section>
  `;

  return layoutShell({
    locale,
    title: 'OMS v0.1 Technical Specification — Open Mountain Network',
    active: 'signal',
    githubRepoUrl,
    body,
  });
}
