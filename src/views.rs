use std::collections::HashSet;

use crate::omb::{
    OmbStats, PublicOmbIssuer, OMB_CHAR_UUID, OMB_DEFAULT_TTL_HOURS, OMB_ENC_SCHEME,
    OMB_LEGACY_IBEACON_UUID, OMB_SANDBOX_ISSUER_ID, OMB_SANDBOX_KEY_ID,
    OMB_SANDBOX_PRIVATE_KEY_B64, OMB_SANDBOX_PUBLIC_KEY_B64, OMB_SERVICE_UUID, OMB_SPEC_VERSION,
};
use crate::oms::{
    carrier_groups, format_carrier_label, ContributorSummary, HubStats, GLOBAL_CARRIERS,
    OMS_DISCLAIMER_EN, OMS_DISCLAIMER_JA, OMS_LICENSE, OMS_SPEC_VERSION,
};
use crate::updates::{UpdateItem, UPDATES};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    Ja,
    En,
}

impl Locale {
    pub fn from_query(raw: Option<&str>) -> Self {
        match raw.map(|s| s.trim().to_lowercase()).as_deref() {
            Some("en") => Self::En,
            _ => Self::Ja,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }

    fn q(self) -> &'static str {
        match self {
            Self::Ja => "",
            Self::En => "?lang=en",
        }
    }
}

fn tx<'a>(locale: Locale, ja: &'a str, en: &'a str) -> &'a str {
    match locale {
        Locale::Ja => ja,
        Locale::En => en,
    }
}

fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn fmt_num(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

const SHARED_CSS: &str = include_str!("../assets/styles.css");
const SIGNAL_PAGE_JS: &str = include_str!("../assets/signal-page.js");
const THEME_INIT_SCRIPT: &str = "(function(){try{var t=localStorage.getItem('omn-theme');if(t==='dark'||t==='light'){document.documentElement.dataset.theme=t;}else{document.documentElement.dataset.theme='light';}}catch(e){document.documentElement.dataset.theme='light';}})();";
const THEME_TOGGLE_SCRIPT: &str = "document.getElementById('theme-toggle')?.addEventListener('click',function(){var r=document.documentElement;var next=r.dataset.theme==='dark'?'light':'dark';r.dataset.theme=next;this.textContent=next==='dark'?'LIGHT':'DARK';try{localStorage.setItem('omn-theme',next);}catch(e){}window.dispatchEvent(new CustomEvent('omn-theme-change',{detail:{theme:next}}));});(function(){var b=document.getElementById('theme-toggle');if(b){b.textContent=document.documentElement.dataset.theme==='dark'?'LIGHT':'DARK';}})();";
const LOCAL_TIME_SCRIPT: &str = r#"(function(){function parseUtc(iso){try{if(typeof Temporal!=='undefined'&&Temporal.Instant){return new Date(Temporal.Instant.from(iso).epochMilliseconds);}}catch(e){}var d=new Date(iso);return isNaN(d.getTime())?null:d;}window.__omnFormatLocalTime=function(iso,mode){var d=parseUtc(iso);if(!d)return null;var dateStr=new Intl.DateTimeFormat('en-CA',{year:'numeric',month:'2-digit',day:'2-digit'}).format(d);var lang=document.documentElement.lang||undefined;var parts=new Intl.DateTimeFormat(lang,{hour:'2-digit',minute:'2-digit',hourCycle:'h23',timeZoneName:'short'}).formatToParts(d);var hh='',mm='',tz='';for(var i=0;i<parts.length;i++){if(parts[i].type==='hour')hh=parts[i].value;else if(parts[i].type==='minute')mm=parts[i].value;else if(parts[i].type==='timeZoneName')tz=parts[i].value;}var timeStr=(hh&&mm)?(hh+':'+mm+(tz?' '+tz:'')):tz;var full=timeStr?(dateStr+' '+timeStr):dateStr;if(mode==='ledger')return {date:dateStr,time:timeStr,full:full};return full;};var els=document.querySelectorAll('time[data-local-time]');for(var i=0;i<els.length;i++){var el=els[i];var iso=el.getAttribute('data-local-time');if(!iso)continue;var mode=el.getAttribute('data-local-time-mode')||'compact';var res=window.__omnFormatLocalTime(iso,mode);if(!res)continue;if(mode==='ledger'){el.textContent=res.date;el.setAttribute('title',res.full+' (UTC: '+iso+')');var sub=el.parentElement&&el.parentElement.parentElement?el.parentElement.parentElement.querySelector('[data-local-time-sub]'):null;if(sub&&res.time)sub.textContent=res.time;}else{el.textContent=res;el.setAttribute('title','UTC: '+iso);}}})();"#;

const LOGO_SVG: &str = "<svg width=\"20\" height=\"16\" viewBox=\"0 0 24 18\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.9\" stroke-linejoin=\"miter\" aria-hidden=\"true\"><path d=\"M1.5 16.5L9 3.5L13.5 11L16.5 6.5L22.5 16.5H1.5Z\"/></svg>";

#[derive(Debug, Clone, Default)]
pub struct AnalyticsSnippet {
    pub script_url: Option<String>,
    pub website_id: Option<String>,
    pub domains: Option<String>,
}

impl AnalyticsSnippet {
    pub fn render_tag(&self) -> String {
        let (Some(src), Some(wid)) = (self.script_url.as_deref(), self.website_id.as_deref()) else {
            return String::new();
        };
        let src = src.trim();
        let wid = wid.trim();
        if src.is_empty() || wid.is_empty() {
            return String::new();
        }
        let domains_attr = self
            .domains
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|d| format!(" data-domains=\"{}\"", esc(d)))
            .unwrap_or_default();
        format!(
            "<script defer src=\"{}\" data-website-id=\"{}\"{domains_attr}></script>",
            esc(src),
            esc(wid)
        )
    }
}

pub struct PageMeta<'a> {
    pub canonical_path: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub json_ld: Option<String>,
}

#[allow(clippy::too_many_arguments)]
fn layout_shell(
    locale: Locale,
    base_url: &str,
    meta: PageMeta<'_>,
    active: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
    extra_head: &str,
    extra_script: &str,
    body: &str,
) -> String {
    let (alt_lang, alt_label) = match locale {
        Locale::Ja => ("en", "EN"),
        Locale::En => ("ja", "JA"),
    };
    let q = locale.q();
    let base = base_url.trim_end_matches('/');
    let canonical_url = format!("{base}{}{q}", meta.canonical_path);
    let ja_url = format!("{base}{}", meta.canonical_path);
    let en_url = format!("{base}{}?lang=en", meta.canonical_path);
    let og_image = format!("{base}/og-image.png");
    let og_locale = match locale {
        Locale::Ja => "ja_JP",
        Locale::En => "en_US",
    };
    let og_alt_locale = match locale {
        Locale::Ja => "en_US",
        Locale::En => "ja_JP",
    };
    let json_ld_tag = meta
        .json_ld
        .as_deref()
        .map(|j| format!("\n  <script type=\"application/ld+json\">{j}</script>"))
        .unwrap_or_default();
    let analytics_tag = analytics.render_tag();
    let cls = |name: &str| if active == name { "active" } else { "" };

    format!(
        r#"<!DOCTYPE html>
<html lang="{lang}" data-theme="light">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <title>{title}</title>
  <meta name="description" content="{desc}" />
  <meta name="robots" content="index, follow, max-image-preview:large, max-snippet:-1" />
  <link rel="canonical" href="{canonical_url}" />
  <link rel="alternate" hreflang="ja" href="{ja_url}" />
  <link rel="alternate" hreflang="en" href="{en_url}" />
  <link rel="alternate" hreflang="x-default" href="{en_url}" />
  <meta property="og:type" content="website" />
  <meta property="og:site_name" content="Open Mountain Network" />
  <meta property="og:title" content="{title}" />
  <meta property="og:description" content="{desc}" />
  <meta property="og:url" content="{canonical_url}" />
  <meta property="og:locale" content="{og_locale}" />
  <meta property="og:locale:alternate" content="{og_alt_locale}" />
  <meta property="og:image" content="{og_image}" />
  <meta property="og:image:width" content="1200" />
  <meta property="og:image:height" content="630" />
  <meta property="og:image:alt" content="Open Mountain Network — Global Mountain Cellular &amp; Beacon Hub" />
  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:title" content="{title}" />
  <meta name="twitter:description" content="{desc}" />
  <meta name="twitter:image" content="{og_image}" />
  <link rel="icon" type="image/svg+xml" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Crect width='24' height='24' rx='5' fill='%23171717'/%3E%3Cpath d='M3.5 17.5L9.5 6.5L13 13L15.5 9L20.5 17.5H3.5Z' fill='none' stroke='%23ffffff' stroke-width='1.8'/%3E%3C/svg%3E" />
  <link rel="alternate" type="text/markdown" title="LLMs.txt" href="/llms.txt" />
  <link rel="alternate" type="application/rss+xml" title="Open Mountain Network Updates (English)" href="/feed.xml" />
  <link rel="alternate" type="application/rss+xml" title="Open Mountain Network Updates (日本語)" href="/feed.xml?lang=ja" />{json_ld_tag}
  {analytics_tag}
  <script>{THEME_INIT_SCRIPT}</script>
  {extra_head}
  <style>{SHARED_CSS}</style>
</head>
<body>
  <header>
    <div class="wrap nav">
      <a class="brand" href="/{q}">
        {LOGO_SVG}
        <span>Open Mountain Network</span>
      </a>
      <nav class="nav-links" aria-label="Main">
        <a href="/{q}" class="{c_home}">{t_home}</a>
        <a href="/signal{q}" class="{c_signal}">{t_signal}</a>
        <a href="/beacon{q}" class="{c_beacon}">{t_beacon}</a>
        <a href="/developers{q}" class="{c_dev}">{t_dev}</a>
        <a href="/updates{q}" class="{c_updates}">{t_updates}</a>
        <a href="{gh}" target="_blank" rel="noopener noreferrer">GitHub ↗</a>
      </nav>
      <div class="nav-utils">
        <a href="{path}?lang={alt_lang}" class="nav-util">{alt_label}</a>
        <span style="color:var(--border-strong);font-size:11px;">/</span>
        <button id="theme-toggle" type="button" class="nav-util" aria-label="Toggle theme">DARK</button>
      </div>
    </div>
  </header>
  <main class="wrap">
    {body}
  </main>
  <footer>
    <div class="wrap footer-row">
      <div>
        <span class="footer-strong">Open Mountain Network</span> &nbsp;·&nbsp; {t_code}: Apache-2.0 &nbsp;·&nbsp; {t_data}: {OMS_LICENSE}
      </div>
      <div>{t_maintainer}</div>
    </div>
  </footer>
  <script>{THEME_TOGGLE_SCRIPT}{LOCAL_TIME_SCRIPT}{extra_script}</script>
</body>
</html>"#,
        lang = locale.code(),
        title = esc(meta.title),
        desc = esc(meta.description),
        canonical_url = esc(&canonical_url),
        ja_url = esc(&ja_url),
        en_url = esc(&en_url),
        og_image = esc(&og_image),
        og_locale = og_locale,
        og_alt_locale = og_alt_locale,
        json_ld_tag = json_ld_tag,
        analytics_tag = analytics_tag,
        path = esc(meta.canonical_path),
        c_home = cls("home"),
        c_signal = cls("signal"),
        c_beacon = cls("beacon"),
        c_dev = cls("developers"),
        c_updates = cls("updates"),
        t_home = tx(locale, "概要", "Overview"),
        t_signal = tx(locale, "電波ハブ", "Signal"),
        t_beacon = tx(locale, "ビーコン", "Beacon"),
        t_dev = tx(locale, "開発者向け", "Developers"),
        t_updates = tx(locale, "更新情報", "Updates"),
        gh = esc(github_repo_url),
        t_code = tx(locale, "コード", "Code"),
        t_data = tx(locale, "OMS データ", "OMS Data"),
        t_maintainer = tx(
            locale,
            "暫定事務局・インフラ提供: 株式会社OND（中立運営委員会へ移管可能な構成）",
            "Initial maintainer: OND Inc. (transferable to a neutral steering committee)",
        ),
    )
}

fn render_update_rows(items: &[UpdateItem], locale: Locale) -> String {
    let q = locale.q();
    let mut out = String::new();
    for item in items {
        let title = tx(locale, item.title_ja, item.title_en);
        let summary = tx(locale, item.summary_ja, item.summary_en);
        let title_html = match item.href {
            Some(href) if href.starts_with("http") => format!(
                "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{} ↗</a>",
                esc(href),
                esc(title)
            ),
            Some(href) => format!("<a href=\"{}{}\">{}</a>", esc(href), q, esc(title)),
            None => esc(title),
        };
        out.push_str(&format!(
            "<article class=\"update-row\" id=\"{}\"><div class=\"update-meta\"><time datetime=\"{}\">{}</time><span class=\"update-tag\">{}</span></div><div><h3 class=\"update-title\">{}</h3><p class=\"update-summary\">{}</p></div></article>",
            esc(item.id),
            esc(item.date),
            esc(item.date),
            esc(item.tag),
            title_html,
            esc(summary),
        ));
    }
    out
}

pub fn render_home_page(
    locale: Locale,
    base_url: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
    stats: &HubStats,
) -> String {
    let q = locale.q();
    let body = format!(
        r#"<section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>OMS v{OMS_SPEC_VERSION} LIVE</span>
        <span>·</span>
        <span>OMB v{OMB_SPEC_VERSION} LIVE</span>
        <span>·</span>
        <span>DATA {OMS_LICENSE}</span>
        <span>·</span>
        <span>CODE APACHE-2.0</span>
      </div>
      <h1>{h1}</h1>
      <p class="lead">{lead}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/signal{q}">{btn_signal}</a>
        <a class="btn" href="/beacon{q}">{btn_beacon}</a>
        <a class="btn" href="/developers{q}">{btn_dev}</a>
        <a class="text-link" href="{gh}" target="_blank" rel="noopener noreferrer">{btn_src} ↗</a>
      </div>
    </section>

    <section class="ledger" aria-label="OMS Hub Stats">
      <div class="ledger-item">
        <div class="ledger-label">Cells (~11m)</div>
        <div class="ledger-val">{cells}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">Samples</div>
        <div class="ledger-val">{samples}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">Sources</div>
        <div class="ledger-val">{sources}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">Last Updated</div>
        <div class="ledger-val" style="font-size:21px; padding-top:5px;">{last_obs}</div>
        {last_obs_sub}
      </div>
    </section>

    <section class="band" style="border-top:0; margin-top:44px; padding-top:0;">
      <div class="cols-2">
        <div>
          <h2>{why_h}</h2>
          <p class="small">{why_p}</p>
        </div>
        <div>
          <h2>{what_h}</h2>
          <p class="small">{what_p}</p>
        </div>
      </div>
    </section>

    <section class="band">
      <div class="cols-3">
        <div class="col-item">
          <div class="col-index"><span>01</span><span class="col-status"><span class="status-dot neutral"></span>EXTERNAL</span></div>
          <h3>OpenStreetMap (OSM)</h3>
          <p class="small">{osm_desc}</p>
          <div class="col-foot"><a href="https://www.openstreetmap.org/" target="_blank" rel="noopener noreferrer">openstreetmap.org ↗</a></div>
        </div>
        <div class="col-item">
          <div class="col-index"><span>02</span><span class="col-status"><span class="status-dot live"></span>LIVE · CC BY 4.0</span></div>
          <h3>Open Mountain Signal (OMS)</h3>
          <p class="small">{oms_desc}</p>
          <div class="col-foot"><a href="/signal{q}">{oms_cta}</a></div>
        </div>
        <div class="col-item">
          <div class="col-index"><span>03</span><span class="col-status"><span class="status-dot live"></span>LIVE · E2EE</span></div>
          <h3>Open Mountain Beacon (OMB)</h3>
          <p class="small">{omb_desc}</p>
          <div class="col-foot"><a href="/beacon{q}">{omb_cta}</a></div>
        </div>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>{neutral_h}</h2>
          <p class="small">{neutral_p}</p>
        </div>
        <div>
          <h2>{scale_h}</h2>
          <p class="small">{scale_p}</p>
        </div>
      </div>
    </section>

    <section class="band">
      <div class="updates-head">
        <h2 style="margin:0;">{upd_h}</h2>
        <div class="updates-links">
          <a href="{rss_href}" class="mono muted" style="font-size:11.5px; text-decoration:none;">RSS ↗</a>
          <a href="/updates{q}">{upd_all}</a>
        </div>
      </div>
      <div class="update-list">{upd_rows}</div>
    </section>"#,
        h1 = tx(locale, "山の安全情報を、みんなで開く。", "Open safety infrastructure for the mountains."),
        lead = tx(
            locale,
            "山で迷ったり動けなくなったりしたとき、「あと数メートル登れば電波が入る場所」や「圏外ですれ違った人の記録」は、そのまま命を救う手がかりになります。Open Mountain Network は、こうした山の安全に直結する情報を特定のアプリや会社に囲い込まず、登山者・アプリ開発者・山小屋・大会・救助関係者が共有できるようにする中立のオープン基盤です。",
            "In the mountains, knowing where a weak cellular signal actually reaches—or sharing an offline proximity sighting when someone goes missing—can save a life. Open Mountain Network is a neutral, open foundation so hikers, map apps, mountain huts, race organizers, and rescue teams can share these safety layers across apps instead of locking them inside a single vendor.",
        ),
        btn_signal = tx(locale, "電波マップを見る", "Open Signal Map"),
        btn_beacon = tx(locale, "すれ違い通信 (OMB)", "Beacon Hub (OMB)"),
        btn_dev = tx(locale, "開発者向け", "Developers"),
        btn_src = tx(locale, "GitHub", "GitHub"),
        rss_href = tx(locale, "/feed.xml?lang=ja", "/feed.xml"),
        gh = esc(github_repo_url),
        cells = fmt_num(stats.total_cells),
        samples = fmt_num(stats.total_samples),
        sources = fmt_num(stats.registered_sources),
        last_obs = match stats.last_updated_at.as_deref() {
            Some(iso) if !iso.is_empty() => {
                let fallback = stats
                    .last_observed_date
                    .as_deref()
                    .unwrap_or_else(|| &iso[..iso.len().min(10)]);
                format!(
                    "<time data-local-time=\"{}\" data-local-time-mode=\"ledger\" datetime=\"{}\">{}</time>",
                    esc(iso),
                    esc(iso),
                    esc(fallback),
                )
            }
            _ => esc(stats.last_observed_date.as_deref().unwrap_or("—")),
        },
        last_obs_sub = if stats.last_updated_at.as_deref().is_some_and(|s| !s.is_empty()) {
            "<div class=\"ledger-sub\" data-local-time-sub>UTC</div>"
        } else {
            ""
        },
        why_h = tx(locale, "なぜつくるのか — 山にある2つの壁", "Why we build this — two gaps in mountain safety"),
        why_p = tx(
            locale,
            "携帯会社のエリアマップは山間部では粗く、「稜線の数メートルだけ入る」といった実測情報は個人の経験に埋もれています。また、圏外でのすれ違い通信や位置共有もアプリごとに分断されており、違うアプリを使う登山者同士は助け合えません。雪崩ビーコンがメーカーを越えて世界共通の 457 kHz で統一されているように、命に関わる安全の土台は会社を越えてつながるべきだと考えています。",
            "Carrier coverage maps are too coarse in the backcountry, leaving life-saving knowledge—like a single 10-meter ridge spot with reception—trapped in personal memory. Offline proximity relays are also fragmented by vendor, so hikers using different apps cannot help each other. Just as avalanche transceivers standardized on 457 kHz across brands, mountain safety layers should work across every app and device.",
        ),
        what_h = tx(locale, "何を実現したいのか — 2つのオープン基盤", "What we are building — two shared open layers"),
        what_p = tx(
            locale,
            "登山道などの静かな地図は OpenStreetMap に任せ、その上に不足している「生きた安全情報」を重ねます。①普段の山行ログから約11m四方の実測電波マップ（OMS）を育てて誰でも使えるパブリックデータにすること、②誰の位置も運営者すら見られない暗号化方式で、アプリや専用端末を越えて圏外のすれ違い記録を届け合う共通ハブ（OMB）を広げること——この2つを中立に育てていくのが目標です。",
            "Instead of duplicating OpenStreetMap trails, we focus on two live safety layers: (1) Open Mountain Signal (OMS), an ~11m real-world cellular coverage map built from anonymized hike logs and published under CC BY 4.0 (credit: © Open Mountain Signal, short: © OMS); and (2) Open Mountain Beacon (OMB), an end-to-end encrypted blind relay so different apps and hardware beacons can interoperate off-grid without exposing anyone's location.",
        ),
        osm_desc = tx(
            locale,
            "登山道・林道・地物などの静的な地図データ。重複する地図DBは作らず、既存の世界標準を利用し還元します。",
            "Static trail geometry and terrain features. We reuse and contribute back to OSM instead of duplicating it.",
        ),
        oms_desc = tx(
            locale,
            "登山者・ランナー・山小屋の実測から集約する約11m四方の実測電波マップ。緊急時の通信地点探しや、大会の救護・ライブ配信設計にも活用できます。",
            "An ~11m real-world cellular coverage mesh aggregated from hikers, runners, and huts—useful for emergency calls, rescue planning, and race operations.",
        ),
        oms_cta = tx(locale, "マップと参加方法 →", "Explore map & participate →"),
        omb_desc = tx(
            locale,
            "15分ごとに変わる一時IDとエンドツーエンド暗号化でプライバシーを守りつつ、アプリや専用端末を越えて圏外のすれ違い記録を届け合う共通ハブです。",
            "A shared blind post office relay using 15-minute rotating ephemeral IDs and end-to-end encryption so different apps and beacons can interoperate off-grid.",
        ),
        omb_cta = tx(locale, "ハブと仕様を見る →", "Explore hub & spec →"),
        neutral_h = tx(locale, "中立性と出口の保証", "Neutrality & Open Exit"),
        neutral_p = tx(
            locale,
            "ハブ本体は Apache-2.0 のオープンソース（単一バイナリの Rust 実装）、集約データは CC BY 4.0（クレジット表記「© Open Mountain Signal」または略称「© OMS」のみ必須・Share-Alike なし）で全量エクスポート可能です。立ち上げ期は株式会社OND（IBUKI）が暫定事務局を担いますが、IBUKI も参加ソースの1つ（source_id: ibuki）として並列に扱います。",
            "The hub server is Apache-2.0 open source (single-binary Rust) and aggregated OMS data is CC BY 4.0 (credit \"© Open Mountain Signal\" or short \"© OMS\", no Share-Alike) with full bulk export. OND Inc. (IBUKI) serves as the initial maintainer, while IBUKI participates as one regular source (source_id: ibuki).",
        ),
        scale_h = tx(locale, "世界規模に伸びる高スループット設計", "Planet-Scale High-Throughput Core"),
        scale_p = tx(
            locale,
            "Rust (Tokio + Axum) のグループコミット一括書き込み、PostgreSQL 17 ステートレス多台数構成、事前集計 ZXY ズームピラミッドタイル、ストリーミング NDJSON 出力で、大量のアクセスとデータ流入に備えています。",
            "Engineered with Rust (Tokio + Axum) group-commit write coalescing, stateless PostgreSQL 17 multi-replica hosting, pre-aggregated ZXY zoom pyramid tiles, and streaming NDJSON exports.",
        ),
        upd_h = tx(locale, "更新情報", "Updates"),
        upd_all = tx(locale, "すべて見る →", "All updates →"),
        upd_rows = render_update_rows(&UPDATES[..UPDATES.len().min(4)], locale),
    );

    let json_ld = serde_json::json!({
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "Organization",
                "name": "Open Mountain Network",
                "url": base_url.trim_end_matches('/'),
                "logo": format!("{}/og-image.png", base_url.trim_end_matches('/')),
                "sameAs": [github_repo_url],
            },
            {
                "@type": "WebSite",
                "name": "Open Mountain Network",
                "url": base_url.trim_end_matches('/'),
                "inLanguage": ["ja", "en"],
            }
        ]
    })
    .to_string();

    layout_shell(
        locale,
        base_url,
        PageMeta {
            canonical_path: "/",
            title: tx(
                locale,
                "Open Mountain Network — 山岳携帯電波マップ (OMS) と圏外安全ビーコン (OMB)",
                "Open Mountain Network — Open Mountain Cellular Map (OMS) & Off-Grid Beacon (OMB)",
            ),
            description: tx(
                locale,
                "世界中の山域・トレイルの携帯電波実測マップ (OMS / CC BY 4.0) と、プライバシー保護型圏外すれ違いビーコン規格 (OMB) を公開・運用する中立オープンソースハブ。",
                "Neutral open-source hub hosting Open Mountain Signal (OMS, CC BY 4.0 global mountain cellular reception data at ~11m grid) and Open Mountain Beacon (OMB, E2EE off-grid relay).",
            ),
            json_ld: Some(json_ld),
        },
        "home",
        github_repo_url,
        analytics,
        "",
        "",
        &body,
    )
}

pub fn render_signal_hub_page(
    locale: Locale,
    base_url: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
    stats: &HubStats,
    contributors: &[ContributorSummary],
) -> String {
    let q = locale.q();
    let geojson_url = format!("{base_url}/api/v1/signal.geojson");
    let ndjson_url = format!("{base_url}/api/v1/signal.ndjson");
    let tile_url = format!("{base_url}/api/v1/oms/tiles/{{z}}/{{x}}/{{y}}.geojson");
    let ingest_url = format!("{base_url}/api/v1/signal/ingest");

    let mut contributor_rows = String::new();
    for c in contributors {
        let name_html = match &c.website_url {
            Some(url) => format!(
                "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{}</a>",
                esc(url),
                esc(&c.name)
            ),
            None => esc(&c.name),
        };
        let last_html = match c.last_updated_at.as_deref() {
            Some(iso) if !iso.is_empty() => {
                let fallback = c
                    .last_observed_date
                    .as_deref()
                    .unwrap_or_else(|| &iso[..iso.len().min(10)]);
                format!(
                    "<time data-local-time=\"{}\" data-local-time-mode=\"compact\" datetime=\"{}\">{}</time>",
                    esc(iso),
                    esc(iso),
                    esc(fallback),
                )
            }
            _ => esc(c.last_observed_date.as_deref().unwrap_or("—")),
        };
        contributor_rows.push_str(&format!(
            "<tr><td>{} <span class=\"mono muted\" style=\"font-size:12px;\">{}</span></td><td><span class=\"kind-tag\">{}</span></td><td class=\"num mono\">{}</td><td class=\"num mono\">{}</td><td class=\"mono muted\">{}</td></tr>",
            name_html,
            esc(&c.id),
            esc(&c.kind),
            fmt_num(c.cell_count),
            fmt_num(c.sample_count),
            last_html,
        ));
    }

    let catalog_codes: HashSet<&str> = GLOBAL_CARRIERS.iter().map(|c| c.code).collect();
    let mut observed_entries: Vec<(String, i64)> = stats
        .by_carrier
        .iter()
        .filter_map(|(k, v)| {
            let cnt = v.as_i64().unwrap_or(0);
            if cnt > 0 {
                Some((k.clone(), cnt))
            } else {
                None
            }
        })
        .collect();
    observed_entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let extra_observed: Vec<String> = observed_entries
        .iter()
        .map(|(k, _)| k.clone())
        .filter(|code| code != "unknown" && !catalog_codes.contains(code.as_str()))
        .collect();

    let render_carrier_opt_groups = |include_unknown: bool| -> String {
        let mut s = String::new();
        for g in carrier_groups() {
            s.push_str(&format!(
                "<optgroup label=\"{}\">",
                esc(tx(locale, g.label_ja, g.label_en))
            ));
            for c in g.carriers {
                s.push_str(&format!(
                    "<option value=\"{}\">{}</option>",
                    esc(c.code),
                    esc(c.label)
                ));
            }
            s.push_str("</optgroup>");
        }
        if !extra_observed.is_empty() {
            s.push_str(&format!(
                "<optgroup label=\"{}\">",
                esc(tx(locale, "その他（観測済み）", "Other (observed)"))
            ));
            for code in &extra_observed {
                s.push_str(&format!(
                    "<option value=\"{}\">{}</option>",
                    esc(code),
                    esc(&format_carrier_label(code))
                ));
            }
            s.push_str("</optgroup>");
        }
        if include_unknown {
            s.push_str(&format!(
                "<option value=\"unknown\">{}</option>",
                esc(tx(locale, "不明 / 未選択", "Unknown / Unset"))
            ));
        }
        s
    };

    let observed_filter_group = if !observed_entries.is_empty() {
        let mut s = format!(
            "<optgroup label=\"{}\">",
            esc(tx(locale, "ハブで観測済み", "Observed in hub"))
        );
        for (code, count) in &observed_entries {
            s.push_str(&format!(
                "<option value=\"{}\">{} ({})</option>",
                esc(code),
                esc(&format_carrier_label(code)),
                fmt_num(*count)
            ));
        }
        s.push_str("</optgroup>");
        s
    } else {
        String::new()
    };

    let mut carrier_labels = serde_json::Map::new();
    for c in GLOBAL_CARRIERS {
        carrier_labels.insert(c.code.to_string(), serde_json::Value::from(c.label));
    }
    let initial_center: [f64; 2] = match locale {
        Locale::Ja => [136.0, 30.0],
        Locale::En => [12.0, 26.0],
    };

    let body = format!(
        r#"<section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>OMS v{OMS_SPEC_VERSION}</span>
        <span>·</span>
        <span>GLOBAL OSM 3D GLOBE</span>
        <span>·</span>
        <span>GRID 0.0001° (~11m × 9m)</span>
        <span>·</span>
        <span>LICENSE {OMS_LICENSE}</span>
      </div>
      <h1>Open Mountain Signal (OMS)</h1>
      <p class="lead">{lead}</p>
      <div class="actions">
        <a id="dl-geojson" class="btn btn-primary" href="/api/v1/signal.geojson?download=1&amp;period=3y">GeoJSON</a>
        <a id="dl-ndjson" class="btn" href="/api/v1/signal.ndjson?download=1&amp;period=3y">NDJSON</a>
        <a class="text-link" href="/signal/spec{q}">{spec_link} →</a>
        <a class="text-link" href="{gh}/tree/main/packages/oms-expo-signal" target="_blank" rel="noopener noreferrer">{sdk_link} ↗</a>
      </div>
    </section>

    <section class="band-tight">
      <div id="oms-map-shell" class="map-shell">
      <div class="map-head">
        <h2 style="margin:0;">{map_h}</h2>
        <div style="display:flex;align-items:center;gap:12px;flex-wrap:wrap;">
          <span class="map-meta">CELLS <strong id="map-cell-count" style="color:var(--text);">{cells}</strong> &nbsp;/&nbsp; SAMPLES <strong id="map-sample-count" style="color:var(--text);">{samples}</strong></span>
          <button type="button" id="map-fullscreen-btn" class="btn-map-fs" aria-pressed="false">{fs_open}</button>
        </div>
      </div>
      <div id="oms-live-strip" class="live-strip" aria-label="Live telemetry">
        <div class="live-left">
          <span class="live-badge"><span id="live-dot" class="live-dot"></span>LIVE</span>
          <span class="live-metric"><strong id="live-rate">0.0</strong> <span class="muted">samples/min</span></span>
          <span class="live-metric muted" id="live-hour-total">· 0 / 1h</span>
        </div>
        <div id="live-sparkline" class="live-sparkline" role="img" aria-label="{live_spark_aria}"></div>
        <div class="live-right">
          <button type="button" id="live-ticker" class="live-ticker" title="{live_ticker_tip}" disabled>
            <span class="muted">{live_waiting}</span>
          </button>
          <button type="button" id="live-toggle-btn" class="live-toggle" aria-pressed="true">{live_toggle_lbl}</button>
        </div>
      </div>
      <div class="map-fs-overlay" aria-label="Fullscreen controls">
        <button type="button" id="map-fs-close-btn" class="fs-pill fs-pill-primary">{fs_close}</button>
        <button type="button" id="map-fs-filter-btn" class="fs-pill" aria-expanded="false" aria-controls="map-controls-panel">{fs_filter}</button>
        <span class="fs-pill fs-pill-count"><strong id="map-fs-cell-count">{cells}</strong></span>
      </div>
      <div id="map-controls-panel" class="map-controls-panel">
        <div class="map-toolbar">
          <div class="chips" role="group" aria-label="Network type">
            <button type="button" class="chip active" data-network="all">{net_all}</button>
            <button type="button" class="chip" data-network="smartphone">{net_phone}</button>
            <button type="button" class="chip" data-network="ltem">{net_ltem}</button>
          </div>
          <div class="chips" role="group" aria-label="Base map">
            <button type="button" class="chip active" data-basemap="topo">{bm_topo}</button>
            <button type="button" class="chip" data-basemap="opentopomap">OpenTopoMap</button>
            <button type="button" class="chip" data-basemap="standard">{bm_std}</button>
          </div>
        </div>
        <div class="map-toolbar">
          <div class="chips" role="group" aria-label="Observation period">
            <button type="button" class="chip active" data-period="3y">{p_3y}</button>
            <button type="button" class="chip" data-period="1y">{p_1y}</button>
            <button type="button" class="chip" data-period="2y">{p_2y}</button>
            <button type="button" class="chip" data-period="5y">{p_5y}</button>
            <button type="button" class="chip" data-period="all">{p_all}</button>
            <button type="button" class="chip" data-period="custom">{p_custom}</button>
          </div>
          <div id="period-custom-wrap" class="period-custom-wrap" style="display:none;">
            <input type="month" id="period-from" class="map-month" aria-label="{p_from_lbl}" />
            <span class="muted">–</span>
            <input type="month" id="period-to" class="map-month" aria-label="{p_to_lbl}" />
          </div>
        </div>
        <div class="map-toolbar">
          <div style="display:flex;flex-wrap:wrap;align-items:center;gap:12px 18px;">
            <div class="map-filter">
              <label for="radio-filter" class="map-filter-label">Radio</label>
              <select id="radio-filter" class="map-select" aria-label="Filter by radio generation">
                <option value="all">{all_radios}</option>
                <option value="5g">5G</option>
                <option value="lte">4G (LTE)</option>
                <option value="ltem">LTE-M (IoT)</option>
                <option value="3g">3G</option>
              </select>
            </div>
            <div class="map-filter">
              <label for="carrier-filter" class="map-filter-label">Carrier</label>
              <select id="carrier-filter" class="map-select" aria-label="Filter by carrier">
                <option value="all">{all_carriers}</option>
                {observed_filter_group}
                {carrier_opts_filter}
              </select>
            </div>
          </div>
        </div>
      </div>
      <div id="oms-map" aria-label="Open Mountain Signal Global 3D Globe Map"></div>
      <div class="map-fs-legend" aria-hidden="true">
        <span><span class="status-dot" style="background:#15803d;"></span>{fs_l_strong}</span>
        <span><span class="status-dot live"></span>{fs_l_good}</span>
        <span><span class="status-dot" style="background:#eab308;"></span>{fs_l_weak}</span>
        <span><span class="status-dot" style="background:#ea580c;"></span>{fs_l_vweak}</span>
        <span><span class="status-dot off"></span>{fs_l_off}</span>
      </div>
      <div class="legend">
        <div class="legend-group">
          <span><span class="status-dot" style="background:#15803d;"></span>{l_strong}</span>
          <span><span class="status-dot live"></span>{l_good}</span>
          <span><span class="status-dot" style="background:#eab308;"></span>{l_weak}</span>
          <span><span class="status-dot" style="background:#ea580c;"></span>{l_vweak}</span>
          <span><span class="status-dot off"></span>{l_off}</span>
        </div>
        <span>{legend_tip}</span>
      </div>
      <div id="network-note" class="note-line warn" style="display:block;margin-top:10px;">{net_note}</div>
      </div>
    </section>

    <section class="band">
      <h2>{contrib_h}</h2>
      <p class="small">{contrib_p}</p>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Source</th>
              <th>Kind</th>
              <th class="num">Cells</th>
              <th class="num">Samples</th>
              <th>Last Updated</th>
            </tr>
          </thead>
          <tbody id="contributors-tbody">{contributor_rows}</tbody>
        </table>
      </div>
    </section>

    <section class="band" id="apply">
      <div class="cols-2">
        <div>
          <h2>{spot_h}</h2>
          <p class="small">{spot_p}</p>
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
                <label for="spot-carrier">Carrier</label>
                <select id="spot-carrier" name="carrier">
                  {carrier_opts_spot}
                  <option value="__custom__">{opt_custom}</option>
                  <option value="unknown">{opt_unknown}</option>
                </select>
              </div>
              <div>
                <label for="spot-status">Status</label>
                <select id="spot-status" name="status">
                  <option value="good">{s_good}</option>
                  <option value="weak">{s_weak}</option>
                  <option value="offline">{s_off}</option>
                </select>
              </div>
            </div>
            <div class="field" id="spot-carrier-custom-wrap" style="display:none;">
              <label for="spot-carrier-custom">Custom Carrier (MCC/MNC or cc-slug)</label>
              <input id="spot-carrier-custom" type="text" placeholder="mccmnc:73001 or cl-entel" />
            </div>
            <div style="margin-top:16px;">
              <button type="submit" class="btn btn-primary">{spot_btn}</button>
            </div>
            <div id="spot-msg" class="msg" role="status"></div>
          </form>
        </div>

        <div>
          <h2>{apply_h}</h2>
          <p class="small">{apply_p}</p>
          <form id="apply-form">
            <div class="form-grid">
              <div>
                <label for="app-org">Organization / App</label>
                <input id="app-org" name="orgName" type="text" required placeholder="Example Trail App" />
              </div>
              <div>
                <label for="app-kind">Kind</label>
                <select id="app-kind" name="kind">
                  <option value="app">{k_app}</option>
                  <option value="hut">{k_hut}</option>
                  <option value="race">{k_race}</option>
                  <option value="municipality">{k_muni}</option>
                  <option value="federation">{k_fed}</option>
                </select>
              </div>
              <div>
                <label for="app-email">Contact Email</label>
                <input id="app-email" name="contactEmail" type="email" required placeholder="team@example.org" />
              </div>
              <div>
                <label for="app-url">Website (optional)</label>
                <input id="app-url" name="websiteUrl" type="url" placeholder="https://example.org" />
              </div>
            </div>
            <div class="field">
              <label for="app-feed">HTTPS OMS Feed URL (optional)</label>
              <input id="app-feed" name="feedUrl" type="url" placeholder="https://example.org/api/signal.ndjson" />
            </div>
            <div class="field">
              <label for="app-note">Notes / Region</label>
              <textarea id="app-note" name="message" placeholder="{note_ph}"></textarea>
            </div>
            <div style="margin-top:16px;">
              <button type="submit" class="btn btn-primary">{apply_btn}</button>
            </div>
            <div id="apply-msg" class="msg" role="status"></div>
          </form>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>{api_h}</h2>
      <div class="code-label">{api_lbl_read}</div>
      <pre><code>curl "{tile_url}?carrier=all"
curl "{geojson_url}?carrier=ch-swisscom&amp;minSamples=1"
curl "{ndjson_url}?bbox=7.5,45.9,8.1,46.2&amp;stream=1"</code></pre>
      <div class="code-label">{api_lbl_push}</div>
      <pre><code>curl -X POST "{ingest_url}" \
  -H "Authorization: Bearer $OMS_CONTRIBUTOR_KEY" \
  -H "Content-Type: application/json" \
  -d '{{"cells":[{{"latIdx":459767,"lonIdx":76586,"carrier":"mccmnc:22801","sampleCount":3,"reachableCount":3,"dbmSum":-276,"dbmCount":3}}]}}'</code></pre>
      <p class="small" style="margin-top:16px;"><a href="/signal/spec{q}">{spec_full}</a></p>
      <div class="note-line">{disclaimer}</div>
    </section>"#,
        lead = tx(
            locale,
            "世界中の山域・トレイルでの実測携帯電波メッシュを OpenStreetMap 3D 地球儀上に集約・公開する双方向ハブです。未測定地点は補間せず空白のままにし、誤認を防ぎます。",
            "Worldwide two-way hub aggregating real-world mountain cellular reception measurements onto a global OpenStreetMap 3D globe at 0.0001° (~11m × 9m) resolution. Unmeasured terrain stays blank to avoid false confidence.",
        ),
        spec_link = tx(locale, "技術仕様", "Technical Specification"),
        sdk_link = tx(locale, "計測 SDK (Expo)", "Expo SDK"),
        gh = esc(github_repo_url),
        map_h = tx(locale, "統合電波マップ（世界・3D地球儀）", "Combined Signal Map (Global 3D Globe)"),
        fs_open = tx(locale, "全画面", "Fullscreen"),
        fs_close = tx(locale, "閉じる", "Exit"),
        fs_filter = tx(locale, "フィルタ", "Filter"),
        fs_l_strong = tx(locale, "強", "Strong"),
        fs_l_good = tx(locale, "良", "Good"),
        fs_l_weak = tx(locale, "弱", "Weak"),
        fs_l_vweak = tx(locale, "極弱", "Poor"),
        fs_l_off = tx(locale, "圏外", "Off"),
        live_spark_aria = tx(locale, "直近60分間の受信量推移", "Received samples per minute over the last 60 minutes"),
        live_ticker_tip = tx(locale, "クリックして約10km圏のエリアへ移動（個人位置はぼかし済み）", "Click to fly to the ~10km coarse region (exact location is blurred)"),
        live_waiting = tx(locale, "受信待機中…", "Waiting for signal…"),
        live_toggle_lbl = tx(locale, "ライブ", "Live"),
        cells = fmt_num(stats.total_cells),
        samples = fmt_num(stats.total_samples),
        net_all = tx(locale, "すべて", "All"),
        net_phone = tx(locale, "スマホ", "Smartphone"),
        net_ltem = tx(locale, "IoT (LTE-M)", "IoT (LTE-M)"),
        bm_topo = tx(locale, "地形・登山道", "Topo & Trails"),
        bm_std = tx(locale, "標準", "Standard"),
        p_3y = tx(locale, "直近3年", "Last 3y"),
        p_1y = tx(locale, "直近1年", "1y"),
        p_2y = tx(locale, "直近2年", "2y"),
        p_5y = tx(locale, "直近5年", "5y"),
        p_all = tx(locale, "全期間", "All"),
        p_custom = tx(locale, "期間指定", "Custom"),
        p_from_lbl = tx(locale, "開始年月", "Start month"),
        p_to_lbl = tx(locale, "終了年月", "End month"),
        all_radios = tx(locale, "すべての方式", "All radios"),
        net_note = tx(
            locale,
            "「すべて」と「IoT (LTE-M)」には低消費電力・狭帯域（LPWA）トラッカーの実測データが含まれます。一般のスマートフォンの音声通話・4G/5Gデータ通信より遠くまで届く傾向があるため、スマホ通信の可否確認時は「スマホ」表示や方式フィルタ（5G / 4G）と併せてご確認ください。",
            "\"All\" and \"IoT (LTE-M)\" include narrowband LPWA tracker measurements that often reach farther than smartphone voice or 4G/5G data. Switch to \"Smartphone\" or filter by 5G / 4G (LTE) when planning hiker phone coverage.",
        ),
        all_carriers = tx(locale, "すべてのキャリア", "All carriers"),
        carrier_opts_filter = render_carrier_opt_groups(true),
        carrier_opts_spot = render_carrier_opt_groups(false),
        l_strong = tx(locale, "強 strong", "strong"),
        l_good = tx(locale, "良 good", "good"),
        l_weak = tx(locale, "弱 weak", "weak"),
        l_vweak = tx(locale, "極弱 poor", "poor"),
        l_off = tx(locale, "圏外 offline", "offline"),
        legend_tip = tx(locale, "地球儀上のクリックで下のスポット報告に座標を自動入力 · 右上で球体/平面切替", "Click anywhere on the globe to fill coordinates · Toggle Globe/Flat top-right"),
        contrib_h = tx(locale, "参加ソース", "Contributors"),
        contrib_p = tx(locale, "提供元 (source_id) ごとに分離保存し、公開 API で合算配信しています。異常時は該当ソースのみ即時に隔離できます。", "Stored per source_id and merged on read. Faulty or abusive sources can be paused independently."),
        spot_h = tx(locale, "スポット報告", "Quick Spot Report"),
        spot_p = tx(locale, "山小屋前・分岐・山頂などでの実測を1点から匿名投稿できます。個人情報は保存しません。", "Submit a single anonymous field observation. No personal data is stored."),
        opt_custom = tx(locale, "その他（MCC/MNC または cc-slug を入力）", "Other (MCC/MNC or cc-slug)"),
        opt_unknown = tx(locale, "不明 / 未選択", "Unknown / Unset"),
        s_good = tx(locale, "良好 (good)", "Good"),
        s_weak = tx(locale, "不安定 (weak)", "Weak"),
        s_off = tx(locale, "圏外 (offline)", "Offline"),
        spot_btn = tx(locale, "匿名で送信", "Submit Report"),
        apply_h = tx(locale, "パートナー参加申請", "Join as a Data Partner"),
        apply_p = tx(locale, "登山アプリ、山小屋、大会運営、自治体、研究機関の参加を受け付けています。Push API または HTTPS Pull 連携に対応します。", "Open to apps, mountain huts, race organizers, authorities, and researchers via Push API or HTTPS federation feeds."),
        k_app = tx(locale, "アプリ / サービス", "App / Service"),
        k_hut = tx(locale, "山小屋 / ガイド", "Mountain Hut / Guide"),
        k_race = tx(locale, "大会運営", "Race Organizer"),
        k_muni = tx(locale, "自治体 / 団体", "Municipality / Org"),
        k_fed = tx(locale, "Pull フェデレーション", "Federation Feed"),
        note_ph = tx(locale, "対象山域、Push API 利用希望など", "Target region, Push API interest, or questions"),
        apply_btn = tx(locale, "申請を送信", "Submit Application"),
        api_h = tx(locale, "API クイックスタート", "API Quickstart"),
        api_lbl_read = tx(locale, "Read · 認証不要 / CORS * / ZXY タイル & ストリーミング NDJSON", "Read · No auth / CORS * / ZXY Tiles & Streaming NDJSON"),
        api_lbl_push = tx(locale, "Push Ingest · API キー制 / 生サンプルまたは匿名セル差分", "Push Ingest · API key / Raw samples or pre-aggregated cell deltas"),
        tile_url = esc(&tile_url),
        geojson_url = esc(&geojson_url),
        ndjson_url = esc(&ndjson_url),
        ingest_url = esc(&ingest_url),
        spec_full = tx(locale, "完全な技術仕様・プライバシー設計・キャリアコード・先行事例比較を見る →", "Read the full technical specification, privacy model, carrier codes, and related projects →"),
        disclaimer = esc(tx(locale, OMS_DISCLAIMER_JA, OMS_DISCLAIMER_EN)),
    );

    let extra_head = r#"<link rel="preconnect" href="https://cdn.jsdelivr.net" crossorigin />
    <link rel="preconnect" href="https://tiles.openfreemap.org" crossorigin />
    <link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/maplibre-gl@5.24.2/dist/maplibre-gl.css" />"#;
    let cfg_json = serde_json::json!({
        "carrierLabels": carrier_labels,
        "initialCenter": initial_center,
        "fsOpenLabel": tx(locale, "全画面", "Fullscreen"),
        "fsCloseLabel": tx(locale, "閉じる", "Exit"),
        "liveWaiting": tx(locale, "受信待機中…", "Waiting for signal…"),
        "livePaused": tx(locale, "一時停止中", "Live paused"),
        "liveAreaHint": tx(locale, "~10km", "~10km"),
        "liveJustNow": tx(locale, "たった今", "just now"),
        "liveSecAgo": tx(locale, "秒前", "s ago"),
        "liveMinAgo": tx(locale, "分前", "m ago"),
    });
    let extra_script = format!(
        "</script><script src=\"https://cdn.jsdelivr.net/npm/maplibre-gl@5.24.2/dist/maplibre-gl.js\"></script><script src=\"https://cdn.jsdelivr.net/npm/maplibre-contour@0.2.0/dist/index.min.js\"></script><script>window.__OMS_PAGE_CFG__={cfg_json};{SIGNAL_PAGE_JS}"
    );

    let base = base_url.trim_end_matches('/');
    let dataset_ld = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "Dataset",
        "name": tx(
            locale,
            "Open Mountain Signal (OMS) — 山岳・トレイル携帯電波実測データセット",
            "Open Mountain Signal (OMS) — Global Mountain Cellular Coverage Dataset"
        ),
        "description": tx(
            locale,
            "登山者・ランナー・専用端末による実測値を 0.0001°（約11m × 9m）メッシュに匿名集約した携帯電波カバレッジオープンデータ。期間フィルタ・キャリア別・通信方式別（5G / 4G / LTE-M）対応。",
            "Anonymized real-world mountain cellular reception measurements aggregated on a 0.0001° (~11m x 9m) grid worldwide, filterable by observation period, carrier, and radio generation (5G/4G/LTE-M)."
        ),
        "url": format!("{base}/signal"),
        "license": "https://creativecommons.org/licenses/by/4.0/",
        "isAccessibleForFree": true,
        "creator": {
            "@type": "Organization",
            "name": "Open Mountain Network",
            "url": base
        },
        "spatialCoverage": {
            "@type": "Place",
            "name": "Global mountain trails"
        },
        "temporalCoverage": "2018/..",
        "keywords": [
            "登山 電波", "携帯電波 マップ", "山 圏外 マップ", "トレイル 電波強度",
            "mountain cellular coverage map", "hiking cell signal map",
            "open data cellular reception", "trail LTE 5G coverage",
            "Open Mountain Signal", "OMS", "CC BY 4.0", "GeoJSON", "MVT"
        ],
        "variableMeasured": [
            format!("{} measured cells (last 3y default view)", stats.total_cells),
            format!("{} aggregated samples (last 3y default view)", stats.total_samples)
        ],
        "distribution": [
            {
                "@type": "DataDownload",
                "encodingFormat": "application/geo+json",
                "contentUrl": format!("{base}/api/v1/signal.geojson?download=1")
            },
            {
                "@type": "DataDownload",
                "encodingFormat": "application/x-ndjson",
                "contentUrl": format!("{base}/api/v1/signal.ndjson?download=1")
            },
            {
                "@type": "DataDownload",
                "encodingFormat": "image/png",
                "contentUrl": format!("{base}/api/v1/oms/tiles/{{z}}/{{x}}/{{y}}.png")
            },
            {
                "@type": "DataDownload",
                "encodingFormat": "application/vnd.mapbox-vector-tile",
                "contentUrl": format!("{base}/api/v1/oms/tiles/{{z}}/{{x}}/{{y}}.mvt")
            }
        ]
    })
    .to_string();

    layout_shell(
        locale,
        base_url,
        PageMeta {
            canonical_path: "/signal",
            title: tx(
                locale,
                "Open Mountain Signal (OMS) — 登山・山岳の携帯電波マップ（オープンデータ）",
                "Open Mountain Signal (OMS) — Global Mountain Cell Signal Map & Open Data",
            ),
            description: tx(
                locale,
                "登山・トレイルの携帯電波強度と圏外エリアを約11mメッシュで可視化する世界対応オープンデータマップ（CC BY 4.0）。キャリア別・5G/4G/LTE-M・期間別に切替可能。GeoJSON / NDJSON / PNG・MVT タイル API 公開。",
                "Global mountain and trail cellular signal coverage map aggregated at ~11m (0.0001°) resolution under CC BY 4.0. Filter by period, carrier, and 5G/4G/LTE-M. Free PNG, MVT, GeoJSON, and NDJSON APIs.",
            ),
            json_ld: Some(dataset_ld),
        },
        "signal",
        github_repo_url,
        analytics,
        extra_head,
        &extra_script,
        &body,
    )
}

pub fn render_beacon_page(
    locale: Locale,
    base_url: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
    omb_stats: &OmbStats,
    omb_issuers: &[PublicOmbIssuer],
) -> String {
    let q = locale.q();
    let mut issuer_rows = String::new();
    for issuer in omb_issuers {
        let pub_short = if issuer.public_key_b64.len() > 22 {
            format!(
                "{}…{}",
                &issuer.public_key_b64[..12],
                &issuer.public_key_b64[issuer.public_key_b64.len() - 8..]
            )
        } else {
            issuer.public_key_b64.clone()
        };
        let role = if issuer.is_sandbox {
            tx(locale, "公開テスト", "Sandbox")
        } else {
            tx(locale, "参加事業者", "Issuer")
        };
        let name_html = match &issuer.website_url {
            Some(url) => format!(
                "<a class=\"text-link\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{}</a>",
                esc(url),
                esc(&issuer.name)
            ),
            None => esc(&issuer.name),
        };
        issuer_rows.push_str(&format!(
            "<tr><td><code>0x{}</code></td><td>{}</td><td>{}</td><td><code>{}</code></td><td><code>{}</code></td></tr>",
            esc(&issuer.issuer_id),
            name_html,
            esc(role),
            esc(&issuer.key_id),
            esc(&pub_short),
        ));
    }
    if issuer_rows.is_empty() {
        issuer_rows = "<tr><td colspan=\"5\" class=\"muted\">No active issuers</td></tr>".to_string();
    }

    let body = format!(
        r#"<section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>OMB v{OMB_SPEC_VERSION} DRAFT LIVE</span>
        <span>·</span>
        <span>E2EE BLIND POST OFFICE</span>
        <span>·</span>
        <span>{OMB_DEFAULT_TTL_HOURS}H TTL</span>
      </div>
      <h1>Open Mountain Beacon (OMB)</h1>
      <p class="lead">{lead}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/beacon/spec{q}">{btn_spec}</a>
        <a class="btn" href="{gh}/blob/main/docs/omb-spec-v0.1.md" target="_blank" rel="noopener noreferrer">Markdown ↗</a>
        <a class="text-link" href="{gh}/blob/main/docs/omb-charter-draft.md" target="_blank" rel="noopener noreferrer">{btn_charter}</a>
      </div>
    </section>

    <section class="ledger" aria-label="OMB Hub Stats">
      <div class="ledger-item">
        <div class="ledger-label">{l_issuers}</div>
        <div class="ledger-val">{active_issuers}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">{l_queued}</div>
        <div class="ledger-val">{queued_sightings}</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">{l_ttl}</div>
        <div class="ledger-val">{ttl_hours}h</div>
      </div>
      <div class="ledger-item">
        <div class="ledger-label">Sandbox 0001</div>
        <div class="ledger-val">{sandbox_state}</div>
      </div>
    </section>

    <section class="band">
      <h2>{how_h}</h2>
      <div class="cols-2" style="margin-top:18px;">
        <div>
          <ul class="plain-list">
            <li><strong>1. {s1_t}:</strong> {s1_p}</li>
            <li><strong>2. {s2_t}:</strong> {s2_p}</li>
            <li><strong>3. {s3_t}:</strong> {s3_p}</li>
            <li><strong>4. {s4_t}:</strong> {s4_p}</li>
          </ul>
        </div>
        <div>
          <div class="note-line warn" style="margin-top:0;">
            <strong>{warn_t}:</strong> {warn_p}
          </div>
          <p class="small" style="margin-top:14px;">{join_p}</p>
          <div class="actions" style="margin-top:16px;">
            <a class="text-link" href="/signal{q}#apply">{join_cta}</a>
          </div>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>{dir_h}</h2>
      <p class="small">{dir_p}</p>
      <div class="table-wrap" style="margin-top:16px;">
        <table>
          <thead>
            <tr>
              <th>issuer_id</th>
              <th>{th_org}</th>
              <th>{th_kind}</th>
              <th>key_id</th>
              <th>X25519 publicKey</th>
            </tr>
          </thead>
          <tbody>{issuer_rows}</tbody>
        </table>
      </div>
    </section>"#,
        lead = tx(
            locale,
            "雪崩ビーコンの 457 kHz 世界標準化にならい、異なるアプリ・機器・固定局のあいだで圏外すれ違い検知を相互に助け合うためのオープン安全規格です。ハブは中身の位置情報を一切復号できない「盲目の郵便局」として稼働しています。",
            "An interoperable offline proximity and fixed-station safety beacon protocol — a \"digital 457 kHz\". The hub operates as a blind post office that cannot decrypt hiker locations.",
        ),
        btn_spec = tx(locale, "OMB v0.1 技術仕様・サンドボックス", "OMB v0.1 Spec & Sandbox"),
        btn_charter = tx(locale, "設立趣意ドラフト ↗", "Charter Draft ↗"),
        gh = esc(github_repo_url),
        l_issuers = tx(locale, "登録 ISSUER", "ACTIVE ISSUERS"),
        l_queued = tx(locale, "保管中暗号文", "QUEUED CIPHERTEXTS"),
        l_ttl = tx(locale, "自動削除 TTL", "AUTO TTL"),
        active_issuers = omb_stats.active_issuers,
        queued_sightings = omb_stats.queued_sightings,
        ttl_hours = omb_stats.ttl_hours,
        sandbox_state = if omb_stats.sandbox_enabled { "LIVE" } else { "OFF" },
        how_h = tx(locale, "仕組み（盲目の郵便局 / E2EE）", "How It Works (Blind Post Office)"),
        s1_t = tx(locale, "発信（位置なし）", "Broadcast (No Location)"),
        s1_p = tx(locale, "端末は [ver | flags | issuer_id(2B) | 15分回転EID(8B)] の 12 バイトのみ発信。GPS 座標や軌跡は無線に出しません。", "Devices broadcast only 12 bytes: [ver | flags | issuer_id(2B) | 15-min rotating EID(8B)]. Never GPS coordinates or trails."),
        s2_t = tx(locale, "受信・暗号化", "Observe & Encrypt"),
        s2_p = tx(locale, "すれ違ったアプリや固定局が issuer_id に対応する公開鍵で単一点目撃 {lat, lon, accuracy, observedAt} を X25519 + AES-256-GCM で暗号化。", "Passing apps or fixed stations seal single-point sightings directly to the target issuer X25519 public key."),
        s3_t = tx(locale, "ハブ一時保管", "Blind Hub Relay"),
        s3_p = tx(locale, "openmountain.org は暗号文のみ保管（復号不可）。72 時間後に自動消滅し、全登山者の名簿や軌跡は作りません。", "openmountain.org stores only opaque ciphertexts and deletes them automatically after 72 hours."),
        s4_t = tx(locale, "各社 Pull・復号", "Issuer Pull & Decrypt"),
        s4_p = tx(locale, "各事業者が自社プレフィックス宛てのみ取得して復号し、観測時刻と受信時刻を分けて本人・家族へ表示します。", "Each issuer pulls only its own prefix, decrypts with its private key, and separates observed time from received time."),
        warn_t = tx(locale, "ドラフト運用と境界", "Draft Notice & Boundaries"),
        warn_p = tx(
            locale,
            "OMB v0.1 は相互運用検証・参加準備のための Draft 稼働版です。観測データは過去の近接事実に限られ、現在地・安否・救助を保証しません。正式な運営委員会移管および v1.0 採択に向けて継続的に議論・検証を進めます。",
            "OMB v0.1 is a live draft for interoperability evaluation. Sightings represent past proximity only and do not guarantee current location, safety, or rescue. Governance transfer and v1.0 stabilization remain open to participating organizations.",
        ),
        join_p = tx(locale, "自社の issuer_id（2B）と X25519 公開鍵の登録、または意見交換は GitHub Discussions または電波ハブの参加申請フォームからご連絡ください。", "To register your issuer_id prefix and X25519 public key, reach out via GitHub Discussions or the partner application form on the Signal Hub page."),
        join_cta = tx(locale, "参加申請・お問い合わせ →", "Apply to Participate →"),
        dir_h = tx(locale, "公開鍵ディレクトリ（/api/v1/omb/issuers）", "Public Issuer Directory"),
        dir_p = tx(locale, "受信アプリ・固定局はこの JSON を取得してオフラインキャッシュし、圏外の山中でも即座に E2EE 暗号化できます。", "Observer apps and fixed stations can cache this JSON offline to seal sightings even without cellular coverage."),
        th_org = tx(locale, "組織 / サービス", "Organization"),
        th_kind = tx(locale, "種別", "Kind"),
    );

    layout_shell(
        locale,
        base_url,
        PageMeta {
            canonical_path: "/beacon",
            title: tx(
                locale,
                "Open Mountain Beacon (OMB) — 圏外すれ違い E2EE リレーハブ",
                "Open Mountain Beacon (OMB) — Off-Grid E2EE Encounter Relay Hub",
            ),
            description: tx(
                locale,
                "15分回転一時IDと X25519 / AES-256-GCM でプライバシーを守りつつ、アプリ・端末を越えて圏外のすれ違い記録を届け合う盲目郵便局ハブ。",
                "Open blind post office relay using 15-minute rotating ephemeral IDs and X25519/AES-256-GCM E2EE so apps and devices can share off-grid proximity sightings safely.",
            ),
            json_ld: None,
        },
        "beacon",
        github_repo_url,
        analytics,
        "",
        "",
        &body,
    )
}

pub fn render_beacon_spec_page(
    locale: Locale,
    base_url: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
) -> String {
    let q = locale.q();
    let node_example = format!(
        r#"import crypto from 'node:crypto';

const HUB = '{base_url}';
const ISSUER_ID = '{OMB_SANDBOX_ISSUER_ID}';
const KEY_ID = '{OMB_SANDBOX_KEY_ID}';
const PUB_B64 = '{OMB_SANDBOX_PUBLIC_KEY_B64}';
const PRIV_B64 = '{OMB_SANDBOX_PRIVATE_KEY_B64}'; // public sandbox only!
const EID = '0123456789abcdef';

const SPKI = Buffer.from('302a300506032b656e032100', 'hex');
const recipientPubRaw = Buffer.from(PUB_B64, 'base64');
const recipientPub = crypto.createPublicKey({{ key: Buffer.concat([SPKI, recipientPubRaw]), format: 'der', type: 'spki' }});
const eph = crypto.generateKeyPairSync('x25519');
const ephPubRaw = eph.publicKey.export({{ format: 'der', type: 'spki' }}).subarray(-32);
const ss = crypto.diffieHellman({{ privateKey: eph.privateKey, publicKey: recipientPub }});
const aad = Buffer.from(`omb-v0.1|${{ISSUER_ID}}|${{EID}}`, 'utf8');
const key = Buffer.from(crypto.hkdfSync('sha256', ss, Buffer.concat([ephPubRaw, recipientPubRaw]), aad, 32));
const nonce = crypto.randomBytes(12);
const cipher = crypto.createCipheriv('aes-256-gcm', key, nonce);
cipher.setAAD(aad);
const pt = JSON.stringify({{ v: 1, lat: 35.0262, lon: 135.7985, accuracyM: 12, observedAtMs: Date.now(), rssi: -70, observerKind: 'sandbox' }});
const ct = Buffer.concat([cipher.update(pt, 'utf8'), cipher.final()]);
const sealedB64 = Buffer.concat([ephPubRaw, nonce, cipher.getAuthTag(), ct]).toString('base64');

await fetch(`${{HUB}}/api/v1/omb/sightings`, {{
  method: 'POST',
  headers: {{ 'Content-Type': 'application/json' }},
  body: JSON.stringify({{ sightings: [{{ issuerId: ISSUER_ID, eidHex: EID, keyId: KEY_ID, sealedB64 }}] }}),
}});
const pulled = await fetch(`${{HUB}}/api/v1/omb/issuers/${{ISSUER_ID}}/sightings?after=0&limit=10`).then(r => r.json());
console.log('pulled count:', pulled.sightings.length);"#
    );

    let body = format!(
        r#"<section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>SPECIFICATION v{OMB_SPEC_VERSION} DRAFT</span>
        <span>·</span>
        <span>{OMB_ENC_SCHEME}</span>
        <span>·</span>
        <span>APACHE-2.0</span>
      </div>
      <h1>{h1}</h1>
      <p class="lead">{lead}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/beacon{q}">{btn_hub}</a>
        <a class="btn" href="{gh}/blob/main/docs/omb-spec-v0.1.md" target="_blank" rel="noopener noreferrer">Markdown (GitHub) ↗</a>
        <a class="text-link" href="/api/v1/omb/issuers">/api/v1/omb/issuers ↗</a>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>1. {s1_h}</h2>
          <div class="table-wrap" style="margin-top:12px;">
            <table><tbody>
              <tr><th>Service UUID</th><td><code>{OMB_SERVICE_UUID}</code></td></tr>
              <tr><th>GATT Char UUID</th><td><code>{OMB_CHAR_UUID}</code></td></tr>
              <tr><th>Payload (12B)</th><td><code>[0x01, flags, issuer_hi, issuer_lo, eid(8B)]</code></td></tr>
              <tr><th>LocalName</th><td><code>OMB:&lt;issuer4hex&gt;:&lt;eid16hex&gt;</code></td></tr>
              <tr><th>Legacy iBeacon</th><td><code>{OMB_LEGACY_IBEACON_UUID}</code></td></tr>
            </tbody></table>
          </div>
          <p class="small" style="margin-top:12px;">{ib_p}</p>
          <pre><code>major = 0xC000 | (((b0 &amp; 0x3F) &lt;&lt; 8) | b1)
minor = (b2 &lt;&lt; 8) | b3</code></pre>
        </div>
        <div>
          <h2>2. {s2_h}</h2>
          <div class="table-wrap" style="margin-top:12px;">
            <table>
              <thead><tr><th>Range</th><th>Purpose</th></tr></thead>
              <tbody>
                <tr><td><code>0x0000</code></td><td>{r_res}</td></tr>
                <tr><td><code>0x0001</code></td><td>{r_sb}</td></tr>
                <tr><td><code>0x0002–0x00ff</code></td><td>{r_wg}</td></tr>
                <tr><td><code>0x0100</code></td><td>IBUKI (OND Inc.)</td></tr>
                <tr><td><code>0x0101–0xfeff</code></td><td>{r_part}</td></tr>
                <tr><td><code>0xff00–0xffff</code></td><td>{r_loc}</td></tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>3. E2EE ({OMB_ENC_SCHEME})</h2>
      <p class="small">{e2ee_p}</p>
      <pre><code>1. (ephPriv, ephPub[32]) = X25519.generateKeyPair()
2. ss  = X25519(ephPriv, issuerPub[32])
3. aad = UTF8("omb-v0.1|" + issuerIdLowerHex4 + "|" + eidLowerHex16)
4. key = HKDF-SHA256(ikm=ss, salt=ephPub || issuerPub, info=aad, len=32)
5. ct, tag[16] = AES-256-GCM(key, nonce[12], aad, JSON_PLAINTEXT)
6. sealedB64 = base64(ephPub[32] || nonce[12] || tag[16] || ct)</code></pre>
    </section>

    <section class="band">
      <h2>4. HTTP API Reference</h2>
      <div class="table-wrap" style="margin-top:12px;">
        <table>
          <thead><tr><th>Method</th><th>Path</th><th>Auth</th><th>Description</th></tr></thead>
          <tbody>
            <tr><td><code>GET</code></td><td><code>/api/v1/omb/issuers</code></td><td>Public</td><td>Active issuer public key directory</td></tr>
            <tr><td><code>GET</code></td><td><code>/api/v1/omb/stats</code></td><td>Public</td><td>Anonymous operational stats</td></tr>
            <tr><td><code>POST</code></td><td><code>/api/v1/omb/sightings</code></td><td>Bearer / 0001 Public</td><td>Submit E2EE-sealed sightings (max 200)</td></tr>
            <tr><td><code>GET</code></td><td><code>/api/v1/omb/issuers/:id/sightings</code></td><td>Issuer Bearer / 0001 Public</td><td>Cursor pull (?after=0&amp;limit=200)</td></tr>
          </tbody>
        </table>
      </div>
    </section>

    <section class="band">
      <h2>5. {sb_h}</h2>
      <p class="small">{sb_p}</p>
      <pre><code>{node_example}</code></pre>
    </section>"#,
        h1 = tx(locale, "OMB v0.1 技術仕様", "OMB v0.1 Technical Specification"),
        lead = tx(locale, "Open Mountain Beacon (OMB) の BLE パケット形式、事業者プレフィックス（issuer_id）、X25519 / AES-256-GCM 盲目リレー暗号、API リファレンス、公開サンドボックス (0001) の検証手順です。", "Wire format, 2-byte issuer prefixes, X25519/AES-256-GCM blind relay encryption, hub HTTP APIs, and public sandbox (0001) quickstart for Open Mountain Beacon v0.1."),
        btn_hub = tx(locale, "OMB ハブ状況へ", "Open OMB Hub"),
        gh = esc(github_repo_url),
        s1_h = tx(locale, "BLE 識別子・パケット形式", "BLE Identifiers & Packet"),
        s2_h = tx(locale, "issuer_id プレフィックス割当", "Issuer Prefix Allocation"),
        ib_p = tx(locale, "固定ゲートウェイ等の旧型 iBeacon 受信機では、EID 先頭 4 バイト (b0..b3) を専用 Major 範囲 0xC000..0xFFFF に決定論的マッピングして互換発信できます。", "Legacy iBeacon-only gateways can map the first 4 bytes of EID deterministically into Major 0xC000..0xFFFF."),
        r_res = tx(locale, "予約（無効）", "Reserved (invalid)"),
        r_sb = tx(locale, "公開サンドボックス（無認証テスト可）", "Public Sandbox (unauthenticated)"),
        r_wg = tx(locale, "準備会・共同試験用予約", "Working group reserved"),
        r_part = tx(locale, "参加アプリ・山小屋・大会・機器", "Participating issuers"),
        r_loc = tx(locale, "ローカル実験専用（ハブ非転送）", "Local-only (never relayed)"),
        e2ee_p = tx(locale, "標準暗号プリミティブ（Rust / Node.js 22+ / Swift CryptoKit / Kotlin）で実装可能です。ハブ側は issuer_id と 15 分丸め時刻バケットしか見られず、緯度経度・精度・RSSI・観測者の身元は暗号文内に閉じ込められます。", "Uses standard primitives available in Rust, Node.js 22+, Swift CryptoKit, and Kotlin. The hub only sees the issuer prefix and 15-minute rounded bucket; coordinates and metadata stay sealed."),
        sb_h = tx(locale, "公開サンドボックス (0x0001) クイックテスト", "Public Sandbox (0x0001) Quickstart"),
        sb_p = tx(locale, "登録不要で以下の公開テスト鍵ペアを使って、今すぐ暗号化 POST → Pull 取得 → 復号の往復テストを試せます（実利用者の位置情報は絶対に送らないでください）。", "Test end-to-end encrypt → POST → Pull → decrypt immediately with this intentionally public test keypair (never send real hiker locations to 0001)."),
        node_example = esc(&node_example),
    );

    layout_shell(
        locale,
        base_url,
        PageMeta {
            canonical_path: "/beacon/spec",
            title: tx(
                locale,
                "OMB v0.1 技術仕様 — Open Mountain Network",
                "OMB v0.1 Technical Specification — Open Mountain Network",
            ),
            description: tx(
                locale,
                "Open Mountain Beacon v0.1 の BLE パケット形式、issuer_id 割当、E2EE 暗号仕様、公開サンドボックス (0x0001) クイックスタート。",
                "Wire format, issuer_id prefix allocation, X25519/AES-256-GCM E2EE spec, and public sandbox (0x0001) quickstart for OMB v0.1.",
            ),
            json_ld: None,
        },
        "beacon",
        github_repo_url,
        analytics,
        "",
        "",
        &body,
    )
}

pub fn render_developers_page(
    locale: Locale,
    base_url: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
) -> String {
    let q = locale.q();
    let tile_snippet = format!(
        r#"// Level 1: 5-minute read-only overlay (no auth, CC BY 4.0, CORS *)
const res = await fetch('{base_url}/api/v1/oms/tiles/13/7186/3244.geojson?carrier=all');
const geojson = await res.json();
map.addSource('oms', {{ type: 'geojson', data: geojson }});"#
    );
    let spm_snippet = format!(
        r#"// Xcode -> File -> Add Package Dependencies:
// {github_repo_url}
import OpenMountainKit

let client = OpenMountainClient()
let issuers = try await client.fetchOmbIssuers()
let sealed = try OmbCrypto.encryptSighting(
    issuerId: "0001",
    eidHex: "0123456789abcdef",
    recipientPublicKeyB64: OmbCrypto.sandboxPublicKeyB64,
    payload: OmbPlaintextPayload(lat: 35.0262, lon: 135.7985, observedAtMs: 1766740000000)
)"#
    );

    let body = format!(
        r#"<section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>DEVELOPER KIT v0.2</span>
        <span>·</span>
        <span>APACHE-2.0</span>
        <span>·</span>
        <span>ZERO LOCK-IN</span>
      </div>
      <h1>{h1}</h1>
      <p class="lead">{lead}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/openapi.yaml">OpenAPI 3.1 (YAML)</a>
        <a class="btn" href="/test-vectors/omb-v0.1.json">Test Vectors (JSON)</a>
        <a class="text-link" href="{gh}" target="_blank" rel="noopener noreferrer">GitHub ↗</a>
      </div>
    </section>

    <section class="band" style="border-top:0; margin-top:44px; padding-top:0;">
      <div class="cols-3">
        <div class="col-item">
          <div class="col-index"><span>LEVEL 1</span><span class="col-status"><span class="status-dot live"></span>5 MIN · NO AUTH</span></div>
          <h3>{l1_h}</h3>
          <p class="small">{l1_p}</p>
          <div class="col-foot"><a href="{gh}/tree/main/examples/web" target="_blank" rel="noopener noreferrer">examples/web ↗</a></div>
        </div>
        <div class="col-item">
          <div class="col-index"><span>LEVEL 2</span><span class="col-status"><span class="status-dot live"></span>30 MIN · API KEY</span></div>
          <h3>{l2_h}</h3>
          <p class="small">{l2_p}</p>
          <div class="col-foot"><a href="/signal{q}#apply">{l2_cta}</a></div>
        </div>
        <div class="col-item">
          <div class="col-index"><span>LEVEL 3</span><span class="col-status"><span class="status-dot live"></span>OMB v0.1 · E2EE</span></div>
          <h3>{l3_h}</h3>
          <p class="small">{l3_p}</p>
          <div class="col-foot"><a href="/beacon/spec{q}">{l3_cta}</a></div>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>{pkg_h}</h2>
      <div class="table-wrap" style="margin-top:12px;">
        <table>
          <thead><tr><th>Platform</th><th>Path / Install</th><th>{th_inc}</th></tr></thead>
          <tbody>
            <tr><td><strong>iOS / macOS (SPM)</strong></td><td class="mono"><a href="{gh}/blob/main/Package.swift" target="_blank" rel="noopener noreferrer">OpenMountainKit ↗</a></td><td>CryptoKit E2EE, BLE 12B, OmsGrid, NWPathMonitor, HTTP</td></tr>
            <tr><td><strong>Android / Kotlin</strong></td><td class="mono"><a href="{gh}/tree/main/sdk/kotlin" target="_blank" rel="noopener noreferrer">sdk/kotlin ↗</a></td><td>OmbPacket.kt, OmbCrypto.kt, OmsGrid.kt</td></tr>
            <tr><td><strong>TypeScript / Node</strong></td><td class="mono"><a href="{gh}/tree/main/sdk/typescript" target="_blank" rel="noopener noreferrer">sdk/typescript ↗</a></td><td>open-mountain.ts, verify-vectors.mjs</td></tr>
            <tr><td><strong>React Native / Expo</strong></td><td class="mono"><a href="{gh}/tree/main/packages/oms-expo-signal" target="_blank" rel="noopener noreferrer">packages/oms-expo-signal ↗</a></td><td>{expo_desc}</td></tr>
            <tr><td><strong>Web (MapLibre / Leaflet)</strong></td><td class="mono"><a href="{gh}/tree/main/examples/web" target="_blank" rel="noopener noreferrer">examples/web ↗</a></td><td>ZXY tile &amp; bbox GeoJSON overlays</td></tr>
          </tbody>
        </table>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>Level 1 · {snip1_h}</h2>
          <pre><code>{tile_snippet}</code></pre>
        </div>
        <div>
          <h2>Swift Package · OpenMountainKit</h2>
          <pre><code>{spm_snippet}</code></pre>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>{spec_h}</h2>
      <ul class="plain-list">
        <li><a href="/openapi.yaml"><code>/openapi.yaml</code></a> — {d_openapi}</li>
        <li><a href="/test-vectors/omb-v0.1.json"><code>/test-vectors/omb-v0.1.json</code></a> — {d_vec}</li>
        <li><a href="/signal/spec{q}"><code>/signal/spec</code></a> — {d_oms}</li>
        <li><a href="/beacon/spec{q}"><code>/beacon/spec</code></a> — {d_omb}</li>
      </ul>
    </section>"#,
        h1 = tx(locale, "開発者向け導入ガイド", "Developer Integration Guide"),
        lead = tx(
            locale,
            "重厚なブラックボックス SDK ではなく、透明性の高いコピペ可能な単一ファイル実装・Swift Package・OpenAPI 3.1・公式テストベクタで、5 分から段階的に組み込めます。",
            "Instead of a heavy black-box SDK, Open Mountain Network ships transparent single-file drop-ins, a zero-dependency Swift Package, OpenAPI 3.1, and shared conformance test vectors.",
        ),
        gh = esc(github_repo_url),
        l1_h = tx(locale, "電波マップを表示する", "Display OMS Signal Map"),
        l1_p = tx(locale, "認証不要・CC BY 4.0（クレジット表記のみ必須）。公式 Retina .png タイルや軽量 .mvt ベクトルタイルを重ねるだけで MapLibre / Leaflet の地図上に実測電波を表示できます。", "No auth, CC BY 4.0 (attribution required). Overlay styled Retina .png tiles or lean .mvt vector tiles onto MapLibre or Leaflet in minutes."),
        l2_h = tx(locale, "電波データを還元する", "Contribute OMS Telemetry"),
        l2_p = tx(locale, "発着 200m 除外・1 セル最大 3 件キャップの匿名セル差分を API キーで Push 送信し、全員の地図を改善します。", "Push anonymized 0.0001° cell deltas (200m trim, max 3/cell) using a contributor API key."),
        l2_cta = tx(locale, "API キー申請へ →", "Request API key →"),
        l3_h = tx(locale, "すれ違い通信 (OMB) 連携", "Relay & Issue OMB Beacons"),
        l3_p = tx(locale, "まずは他社ビーコンの受信・E2EE 送信から参加でき、慣れたら自社 issuer_id を登録して双方向化できます。", "Start as a zero-key E2EE relay or register your own 2-byte issuer_id prefix for bidirectional discovery."),
        l3_cta = tx(locale, "OMB 仕様を見る →", "Read OMB spec →"),
        pkg_h = tx(locale, "公式パッケージ & コピペ実装", "Packages & Drop-In Implementations"),
        th_inc = tx(locale, "内容", "Included"),
        expo_desc = tx(locale, "READ_PHONE_STATE 不要の Android/iOS 電波計測", "READ_PHONE_STATE-free Android/iOS signal capture"),
        snip1_h = tx(locale, "5 分オーバーレイ", "5-Minute Overlay"),
        tile_snippet = esc(&tile_snippet),
        spm_snippet = esc(&spm_snippet),
        spec_h = tx(locale, "機械可読な仕様・テストベクタ", "Machine-Readable Specs & Test Vectors"),
        d_openapi = tx(locale, "全公開 API の OpenAPI 3.1.0 定義（クライアント自動生成可）", "OpenAPI 3.1.0 schema for code generation"),
        d_vec = tx(locale, "Rust / Swift / TypeScript で共通検証済みの E2EE・BLE・グリッド公式テストベクタ", "Shared E2EE, BLE, and grid conformance vectors verified across Rust, Swift, and TypeScript"),
        d_oms = tx(locale, "OMS v0.1 技術仕様・プライバシー 4 重ガード", "OMS v0.1 technical reference & 4-layer privacy safeguards"),
        d_omb = tx(locale, "OMB v0.1 BLE 形式・E2EE 暗号仕様・公開サンドボックス (0x0001)", "OMB v0.1 wire format, E2EE spec & public sandbox (0x0001)"),
    );

    layout_shell(
        locale,
        base_url,
        PageMeta {
            canonical_path: "/developers",
            title: tx(
                locale,
                "開発者向けガイド・SDK・OpenAPI — Open Mountain Network",
                "Developers, SDKs & OpenAPI — Open Mountain Network",
            ),
            description: tx(
                locale,
                "Swift Package (OpenMountainKit)、Kotlin / TypeScript SDK、Expo モジュール、OpenAPI 3.1、テストベクタを使った 5 分導入ガイド。",
                "Drop-in developer kit: OpenMountainKit (SwiftPM), Kotlin/TypeScript modules, Expo signal capture, OpenAPI 3.1, and cross-language test vectors.",
            ),
            json_ld: None,
        },
        "developers",
        github_repo_url,
        analytics,
        "",
        "",
        &body,
    )
}

pub fn render_updates_page(
    locale: Locale,
    base_url: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
) -> String {
    let body = format!(
        r#"<section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>CHANGELOG</span>
        <span>·</span>
        <span>{count} ENTRIES</span>
      </div>
      <h1>{h1}</h1>
      <p class="lead">{lead}</p>
      <div class="actions">
        <a class="btn" href="{rss_href}">RSS Feed</a>
        <a class="btn" href="/api/v1/updates">JSON API</a>
        <a class="text-link" href="{gh}/commits/main" target="_blank" rel="noopener noreferrer">{gh_hist} ↗</a>
      </div>
    </section>
    <section class="band" style="border-top:0; margin-top:40px; padding-top:0;">
      <div class="update-list">{rows}</div>
    </section>"#,
        count = UPDATES.len(),
        h1 = tx(locale, "更新情報", "Updates & Changelog"),
        rss_href = tx(locale, "/feed.xml?lang=ja", "/feed.xml"),
        lead = tx(locale, "Open Mountain Network ハブ、OMS 仕様・API、計測 SDK、OMB 規格の更新履歴です。", "Release notes and announcements for the Open Mountain Network hub, OMS specifications, Expo SDK, and OMB."),
        gh = esc(github_repo_url),
        gh_hist = tx(locale, "GitHub コミット履歴", "Commit history"),
        rows = render_update_rows(UPDATES, locale),
    );

    layout_shell(
        locale,
        base_url,
        PageMeta {
            canonical_path: "/updates",
            title: tx(
                locale,
                "更新情報 — Open Mountain Network",
                "Updates & Changelog — Open Mountain Network",
            ),
            description: tx(
                locale,
                "Open Mountain Network ハブ、OMS 仕様・API、SDK、OMB 規格の最新更新情報。",
                "Release notes and changelog for Open Mountain Network, OMS APIs, SDKs, and OMB.",
            ),
            json_ld: None,
        },
        "updates",
        github_repo_url,
        analytics,
        "",
        "",
        &body,
    )
}

pub fn render_signal_spec_page(
    locale: Locale,
    base_url: &str,
    github_repo_url: &str,
    analytics: &AnalyticsSnippet,
) -> String {
    let q = locale.q();
    let sample_json = format!(
        r#"{{
  "type": "FeatureCollection",
  "specVersion": "{OMS_SPEC_VERSION}",
  "license": "{OMS_LICENSE}",
  "generatedAt": "2026-12-26T05:00:00Z",
  "gridDegrees": 0.0001,
  "minSamples": 1,
  "summary": {{
    "totalCells": 1,
    "totalSamples": 12,
    "byCarrier": {{ "docomo": 6, "au": 4, "softbank": 2 }},
    "activeSources": 2,
    "lastObservedDate": "2026-12-26"
  }},
  "features": [
    {{
      "type": "Feature",
      "geometry": {{ "type": "Point", "coordinates": [135.7964, 35.0221] }},
      "properties": {{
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
          {{ "carrier": "docomo", "status": "good", "sampleCount": 6, "reachableRate": 1.0, "avgDbm": -91, "avgLevel": 3, "avgRttMs": 72, "dominantRadio": "lte" }}
        ]
      }}
    }}
  ]
}}"#
    );

    let body = format!(
        r#"<section>
      <div class="meta-line">
        <span><span class="status-dot live"></span>SPECIFICATION v{OMS_SPEC_VERSION}</span>
        <span>·</span>
        <span>DATA {OMS_LICENSE}</span>
        <span>·</span>
        <span>RUST + POSTGRES 17</span>
      </div>
      <h1>{h1}</h1>
      <p class="lead">{lead}</p>
      <div class="actions">
        <a class="btn btn-primary" href="/signal{q}">{btn_hub}</a>
        <a class="btn" href="{gh}/blob/main/docs/oms-spec-v0.1.md" target="_blank" rel="noopener noreferrer">Markdown (GitHub) ↗</a>
        <a class="text-link" href="{gh}/tree/main/packages/oms-expo-signal" target="_blank" rel="noopener noreferrer">Expo SDK ↗</a>
      </div>
    </section>

    <section class="band">
      <div class="cols-2">
        <div>
          <h2>1. {s1_h}</h2>
          <p class="small">{s1_p1}</p>
          <p class="small">{s1_p2}</p>
        </div>
        <div>
          <h2>2. {s2_h}</h2>
          <p class="small">{s2_p}</p>
          <pre><code>latIdx = Math.round(lat * 10000)
lonIdx = Math.round(lon * 10000)
id     = "oms:" + latIdx + ":" + lonIdx
// Rollup pyramid: z2 (1.0°), z5 (0.1°), z8 (0.01°), z11 (0.001°), z13+ (0.0001°)</code></pre>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>3. {s3_h}</h2>
      <div class="cols-2">
        <div>
          <h3>Android</h3>
          <p class="small">{android_p}</p>
        </div>
        <div>
          <h3>iOS</h3>
          <p class="small">{ios_p}</p>
        </div>
      </div>
    </section>

    <section class="band">
      <h2>4. {s4_h}</h2>
      <div class="cols-2" style="gap:24px 48px;">
        <div><div class="mono muted" style="font-size:11px; margin-bottom:4px;">01</div><h3>{p1_h}</h3><p class="small">{p1_p}</p></div>
        <div><div class="mono muted" style="font-size:11px; margin-bottom:4px;">02</div><h3>{p2_h}</h3><p class="small">{p2_p}</p></div>
        <div><div class="mono muted" style="font-size:11px; margin-bottom:4px;">03</div><h3>{p3_h}</h3><p class="small">{p3_p}</p></div>
        <div><div class="mono muted" style="font-size:11px; margin-bottom:4px;">04</div><h3>{p4_h}</h3><p class="small">{p4_p}</p></div>
      </div>
    </section>

    <section class="band">
      <h2>5. {s5_h}</h2>
      <p class="small">{s5_p}</p>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Endpoint</th><th>Cache</th><th>{s5_desc}</th></tr></thead>
          <tbody>
            <tr><td class="mono">GET /api/v1/oms/tiles/{{z}}/{{x}}/{{y}}.png</td><td class="mono">s-maxage=1800</td><td>{e_tile_png}</td></tr>
            <tr><td class="mono">GET /api/v1/oms/tiles/{{z}}/{{x}}/{{y}}.mvt</td><td class="mono">s-maxage=1800</td><td>{e_tile_mvt}</td></tr>
            <tr><td class="mono">GET /api/v1/oms/tiles/{{z}}/{{x}}/{{y}}.geojson</td><td class="mono">s-maxage=300</td><td>{e_tile}</td></tr>
            <tr><td class="mono">GET /api/v1/oms/tiles/{{z}}/{{x}}/{{y}}.json</td><td class="mono">s-maxage=300</td><td>{e_tile_json}</td></tr>
            <tr><td class="mono">GET /api/v1/signal.geojson</td><td class="mono">s-maxage=300</td><td>{e_geo}</td></tr>
            <tr><td class="mono">GET /api/v1/signal.ndjson?stream=1</td><td class="mono">streaming</td><td>{e_ndjson}</td></tr>
            <tr><td class="mono">GET /api/v1/stats</td><td class="mono">s-maxage=120</td><td>{e_stats}</td></tr>
          </tbody>
        </table>
      </div>
    </section>

    <section class="band">
      <h2>6. Sample GeoJSON</h2>
      <div class="code-label">GET {base_url}/api/v1/signal.geojson</div>
      <pre><code>{sample_json}</code></pre>
      <div class="note-line">{disclaimer}</div>
    </section>"#,
        h1 = tx(locale, "OMS v0.1 技術仕様", "OMS v0.1 Technical Specification"),
        lead = tx(locale, "Open Mountain Signal (OMS) のデータモデル、0.0001° メッシュ計算、ZXY ズームピラミッドタイル、端末計測方式、プライバシー 4 重ガード、高負荷配信設計のリファレンスです。", "Technical reference covering the OMS data model, 0.0001° grid math, ZXY zoom pyramid tiles, mobile measurement architecture, 4-layer privacy safeguards, and high-throughput design."),
        btn_hub = tx(locale, "電波マップ・ハブへ", "Open Signal Hub"),
        gh = esc(github_repo_url),
        s1_h = tx(locale, "理念と役割分担", "Philosophy & Scope"),
        s1_p1 = tx(locale, "キャリア公式エリア図はシミュレーションベースであり、深い谷・湿った樹林帯・稜線の陰などの山岳実態を反映しきれないことがあります。", "Carrier coverage maps are simulation-based and often miss deep valleys, wet canopy, and ridge shadows."),
        s1_p2 = tx(locale, "静的な登山道の「線」は OpenStreetMap (OSM) に委ね、OMS は「実際にどの尾根・谷で電波が届いたか（確認済み圏外を含む）」という安全レイヤーを CC BY 4.0（クレジット表記「© Open Mountain Signal」／略称「© OMS」）で開きます。", "Static trail geometry stays in OpenStreetMap (OSM). OMS publishes real-world cellular reachability — including confirmed offline zones — under CC BY 4.0 (credit: \"© Open Mountain Signal\" or short \"© OMS\")."),
        s2_h = tx(locale, "メッシュ定義（0.0001°）", "Grid Definition (0.0001°)"),
        s2_p = tx(locale, "WGS84 座標を 0.0001°（緯度約 11m × 経度約 9m）で量子化し、書き込み時に ZXY ズームピラミッド（z2/z5/z8/z11）へも同時ロールアップします。", "WGS84 coordinates are quantized to 0.0001° (~11m × ~9m) and atomically rolled up into ZXY zoom pyramid tables (z2/z5/z8/z11) on write."),
        s3_h = tx(locale, "端末計測の仕組み（OS 制約への対応）", "Mobile Measurement Architecture"),
        android_p = tx(locale, "TelephonyManager / CellInfo + ConnectivityManager を使用し、READ_PHONE_STATE 権限なしで MCC/MNC・通信種別・レベル・dBm・RTT を取得します。", "Uses TelephonyManager / CellInfo + ConnectivityManager (no READ_PHONE_STATE required) to record MCC/MNC, radio, bar level, dBm, and RTT."),
        ios_p = tx(locale, "Apple の公開 API（NWPathMonitor）のみで到達可否・セルラー接続有無・RTT を計測します。キャリア自動取得と dBm は OS 制約で不可のため任意選択を使用します。", "Uses Apple public NWPathMonitor only for reachability, cellular state, and RTT. Carrier selection is optional and user-provided."),
        s4_h = tx(locale, "プライバシー 4 重ガード", "Four-Layer Privacy Safeguards"),
        p1_h = tx(locale, "識別子を一切保存しない", "Zero Identifiers Stored"),
        p1_p = tx(locale, "集約テーブルは構造上、ユーザー ID・端末 ID・山行 ID を保持しません。", "The aggregation schema holds no user ID, device ID, or activity ID."),
        p2_h = tx(locale, "発着 200m の強制除外", "200m Endpoint Trim"),
        p2_p = tx(locale, "生サンプルバッチの開始・終了地点から 200m 以内を自動破棄します。", "Raw sample batches discard points within 200m of start and end locations."),
        p3_h = tx(locale, "滞留バイアス防止（最大 3 件）", "Dwell Bias Cap (Max 3)"),
        p3_p = tx(locale, "1 回の送信バッチで同一セルにカウントするのは最大 3 サンプルまでに制限します。", "At most 3 samples per cell per uploaded batch are counted."),
        p4_h = tx(locale, "日付丸め＆信頼度表示", "Date Coarsening & Confidence"),
        p4_p = tx(locale, "公開 API は観測日時を UTC YYYY-MM-DD に丸め、サンプル数に応じた confidence を明示します。", "Exports round observation times to UTC YYYY-MM-DD and include explicit confidence tiers."),
        s5_h = tx(locale, "高負荷配信・ZXY タイル API", "High-Throughput APIs & ZXY Tiles"),
        s5_p = tx(
            locale,
            "公開読み取り API は事前集計 ZXY ズームタイル、ETag（304）・gzip LRU キャッシュ、および O(1) メモリのストリーミング NDJSON 出力で大量アクセスをさばきます。",
            "Public read APIs serve pre-aggregated ZXY zoom tiles, ETag (304) / gzip LRU cached responses, and constant-memory streaming NDJSON exports.",
        ),
        s5_desc = tx(locale, "説明", "Description"),
        e_tile_png = tx(locale, "公式 Retina 512×512 PNG カバレッジタイル（そのまま重畳可・上限付き濃淡）", "Official styled 512×512 Retina PNG coverage tile (capped overlap deepening)"),
        e_tile_mvt = tx(locale, "軽量な点専用 MVT v2.1 ベクトルタイル（独自スタイル・解析向け）", "Lean point-only MVT v2.1 vector tile (custom styling & analysis)"),
        e_tile = tx(locale, "事前集計ピラミッド利用の GeoJSON タイル（CDN キャッシュ最適）", "Pre-aggregated GeoJSON ZXY tile (CDN cache friendly)"),
        e_tile_json = tx(locale, "同タイル JSON 形式（軽量クライアント向け）", "Compact JSON ZXY tile"),
        e_geo = tx(locale, "ETag / gzip LRU キャッシュ付き GeoJSON", "ETag / gzip LRU cached GeoJSON"),
        e_ndjson = tx(locale, "O(1) メモリで全量出力できるストリーミング NDJSON", "Constant-memory streaming NDJSON export"),
        e_stats = tx(locale, "SQL 集計ベースの統計 API", "Direct SQL aggregated stats API"),
        base_url = esc(base_url),
        sample_json = esc(&sample_json),
        disclaimer = esc(tx(locale, OMS_DISCLAIMER_JA, OMS_DISCLAIMER_EN)),
    );

    layout_shell(
        locale,
        base_url,
        PageMeta {
            canonical_path: "/signal/spec",
            title: tx(
                locale,
                "OMS v0.1 技術仕様 — Open Mountain Network",
                "OMS v0.1 Technical Specification — Open Mountain Network",
            ),
            description: tx(
                locale,
                "Open Mountain Signal v0.1 のプライバシー 4 重ガード、キャリア正規化、ZXY タイル API（.png/.mvt/.geojson）、期間フィルタ仕様。",
                "Technical specification for Open Mountain Signal v0.1: 4-layer privacy safeguards, global carrier codes, ZXY tiles (.png/.mvt/.geojson), and period filtering.",
            ),
            json_ld: None,
        },
        "signal",
        github_repo_url,
        analytics,
        "",
        "",
        &body,
    )
}
