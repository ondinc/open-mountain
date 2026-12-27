use chrono::DateTime;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateItem {
    pub id: &'static str,
    pub date: &'static str,
    pub tag: &'static str,
    #[serde(rename = "titleJa")]
    pub title_ja: &'static str,
    #[serde(rename = "titleEn")]
    pub title_en: &'static str,
    #[serde(rename = "summaryJa")]
    pub summary_ja: &'static str,
    #[serde(rename = "summaryEn")]
    pub summary_en: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<&'static str>,
}

pub const UPDATES: &[UpdateItem] = &[
    UpdateItem {
        id: "2026-12-28-monthly-period-filter",
        date: "2026-12-28",
        tag: "OMS",
        title_ja: "月単位バケットによる期間フィルタ（直近3年デフォルト／全期間・5年・2年・1年・任意期間指定）を追加",
        title_en: "Added monthly-bucketed period filter (default last 3y, plus all/5y/2y/1y and custom YYYY-MM range)",
        summary_ja: "基地局増設や世代交代による電波環境の変化を反映できるよう、セル集計を月単位 (period_month) に分割し、マップと全 API（タイル / GeoJSON / NDJSON / stats）に period および from/to クエリを追加しました。マップ表示は直近3年をデフォルトにし、API 省略時は後方互換のため全期間を返します。",
        summary_en: "Split cell aggregates into monthly buckets (period_month) to reflect carrier upgrades over time and added period plus custom from/to query parameters across map tiles, GeoJSON, NDJSON, and stats APIs. Maps default to the last 3 years while API calls omitting period keep returning all-time data.",
        href: Some("/signal"),
    },
    UpdateItem {
        id: "2026-12-28-ccby4-dual-tiles-3d-terrain",
        date: "2026-12-28",
        tag: "OMS",
        title_ja: "OMS ライセンスを CC BY 4.0 へ変更、公式 PNG タイル＋軽量 MVT の二本立て配信と 3D 地形表示に対応",
        title_en: "Updated OMS license to CC BY 4.0, added styled PNG + lean MVT dual tiles and 3D terrain on tilt",
        summary_ja: "OMS 公開データのライセンスを CC BY 4.0（クレジット表記「© Open Mountain Signal」／略称「© OMS」のみ必須、Share-Alike なし）へ更新しました。あわせて、そのまま貼れる公式 Retina .png カバレッジタイル（サンプル数加重平均・上限付き重なり濃淡・3D建物＆トレイル手前＆地名ラベル下）と加工向けの軽量点専用 .mvt の二本立て配信、地図を傾けた際の自動 3D 地形表示、初期展開・折りたたみ可能な右下 i クレジットに対応しました。",
        summary_en: "Updated the OMS data license to CC BY 4.0 (credit \"© Open Mountain Signal\" or short \"© OMS\", no Share-Alike). Added dual OSM-style tile delivery—official Retina .png coverage tiles (sample-weighted fair colors, capped overlap deepening, above 3D buildings/trails and below labels) alongside lean point-only .mvt vector tiles—plus automatic 3D terrain on tilt and collapsible default-open attribution.",
        href: Some("/signal"),
    },
    UpdateItem {
        id: "2026-12-26-developer-kit-spm-openapi",
        date: "2026-12-26",
        tag: "SDK",
        title_ja: "開発者向け導入キット（Swift Package / Kotlin / TS / OpenAPI 3.1 / テストベクタ）を公開",
        title_en: "Released Developer Kit: Swift Package (OpenMountainKit), Kotlin/TS drop-ins, OpenAPI 3.1 & test vectors",
        summary_ja: "地図アプリ開発者が 5 分〜半日で段階的に組み込める 3 段階ガイド (/developers)、Xcode URL 1 本で入る Swift Package (OpenMountainKit)、Kotlin/TypeScript 単一ファイル実装、MapLibre/Leaflet オーバーレイ例、OpenAPI 3.1 (/openapi.yaml)、言語横断テストベクタ (/test-vectors/omb-v0.1.json) を公開しました。",
        summary_en: "Published a 3-level onboarding guide (/developers), drop-in Swift Package (OpenMountainKit), Kotlin/TypeScript single-file modules, MapLibre/Leaflet overlay examples, OpenAPI 3.1 (/openapi.yaml), and shared cross-language test vectors (/test-vectors/omb-v0.1.json).",
        href: Some("/developers"),
    },
    UpdateItem {
        id: "2026-12-26-rust-pg17-zxy-tiles",
        date: "2026-12-26",
        tag: "HUB",
        title_ja: "ハブ本体を Rust (Tokio + Axum) + PostgreSQL 17 へ刷新し、ZXY ズームタイル API を公開",
        title_en: "Rewrote hub in Rust (Tokio + Axum) + PostgreSQL 17 with ZXY zoom pyramid tiles",
        summary_ja: "将来の世界規模データ・バースト書き込みに備え、単一バイナリの Rust コア（グループコミット一括集約・ストリーミング NDJSON 出力・PostgreSQL 17 / SQLite 両対応）と、事前集計 ZXY タイル API（/api/v1/oms/tiles/{z}/{x}/{y}.geojson）へ刷新しました。/signal の見出し表記も Open Mountain Signal (OMS) に統一しています。",
        summary_en: "Migrated the hub server to a single-binary Rust (Tokio + Axum) engine with group-commit write coalescing, streaming NDJSON exports, dual PostgreSQL 17 / SQLite storage, and pre-aggregated ZXY zoom pyramid tiles (/api/v1/oms/tiles/{z}/{x}/{y}.geojson). Standardized /signal heading to Open Mountain Signal (OMS).",
        href: Some("/signal"),
    },
    UpdateItem {
        id: "2026-12-26-omb-v01-live-hub",
        date: "2026-12-26",
        tag: "OMB",
        title_ja: "OMB v0.1 技術仕様・E2EE 盲目郵便局ハブ・公開サンドボックス (0001) を公開",
        title_en: "Launched OMB v0.1 spec, E2EE Blind Post Office hub, and public sandbox (0001)",
        summary_ja: "事業者プレフィックス（2B issuer_id）＋ X25519 / AES-256-GCM の「盲目の郵便局」設計による OMB v0.1 仕様 (/beacon/spec) と稼働ハブ API (/api/v1/omb/*) を公開しました。ハブは位置情報を復号できず 72 時間で自動削除され、IBUKI (0100) が第 1 号参加者として接続します。",
        summary_en: "Published the OMB v0.1 draft specification (/beacon/spec) and live Blind Post Office relay APIs (/api/v1/omb/*) with 2-byte issuer prefixes, X25519/AES-256-GCM E2EE, 72h automatic TTL, and unauthenticated public sandbox 0001. IBUKI (0100) connects as the first live issuer.",
        href: Some("/beacon/spec"),
    },
    UpdateItem {
        id: "2026-12-26-global-globe-and-carriers",
        date: "2026-12-26",
        tag: "OMS",
        title_ja: "統合電波マップを OpenStreetMap 3D 地球儀化し、世界中のキャリア正規化に対応",
        title_en: "Upgraded signal map to a global OpenStreetMap 3D globe with worldwide carrier normalization",
        summary_ja: "背景地図を国土地理院タイルから世界対応の OpenStreetMap ベクトルタイル（OpenFreeMap / MapLibre GL JS v5 球体投影・ライト/ダーク連動・地域ジャンプ）へ刷新し、キャリアコードも日本の後方互換を維持しつつ主要山岳地域の <iso2>-<operator> および汎用 ITU mccmnc:<5〜6桁> に対応しました。",
        summary_en: "Switched the combined signal map to global OpenStreetMap vector tiles (OpenFreeMap) on a MapLibre GL JS v5 3D globe with light/dark sync and region jumps, and expanded carrier normalization to support global <iso2>-<operator> slugs and universal ITU mccmnc:<5-6 digits> codes.",
        href: Some("/signal"),
    },
    UpdateItem {
        id: "2026-12-26-spec-and-cache",
        date: "2026-12-26",
        tag: "OMS",
        title_ja: "技術仕様 (/signal/spec) を統合し、ETag・gzip スナップショットキャッシュを導入",
        title_en: "Consolidated authoritative /signal/spec and added ETag/gzip snapshot caching",
        summary_ja: "プライバシー 4 重ガード・OS 計測方式・先行事例比較・全フィールド表を /signal/spec に一本化し、読み取り API へインメモリ LRU キャッシュ・ETag (304)・gzip 圧縮を導入しました。",
        summary_en: "Consolidated the 4-layer privacy safeguards, OS measurement notes, related projects, and full field reference into /signal/spec, and added LRU response caching, ETag (304), and gzip compression.",
        href: Some("/signal/spec"),
    },
    UpdateItem {
        id: "2026-12-26-omb-draft",
        date: "2026-12-26",
        tag: "OMB",
        title_ja: "Open Mountain Beacon (OMB) 準備会ドラフト趣意書を公開",
        title_en: "Published Open Mountain Beacon (OMB) Working Group Charter Draft",
        summary_ja: "圏外すれ違い・固定局見守り規格の理念と範囲境界をドラフトとして公開しました。正式な知財（FTO）・安全レビュー完了まで議論段階に限定して進めます。",
        summary_en: "Published the draft charter and scope boundaries for the offline safety beacon working group. Discussion-only pending formal FTO and safety reviews.",
        href: Some("/beacon"),
    },
    UpdateItem {
        id: "2026-12-26-expo-sdk",
        date: "2026-12-26",
        tag: "SDK",
        title_ja: "中立 Expo 計測モジュール packages/oms-expo-signal を公開",
        title_en: "Released brand-neutral Expo module packages/oms-expo-signal",
        summary_ja: "Android（READ_PHONE_STATE 不要の TelephonyManager）および iOS（公開 NWPathMonitor のみ）で匿名 OMS サンプルを取得できる Apache-2.0 モジュールを公開しました。",
        summary_en: "Released an Apache-2.0 Expo native module capturing anonymous OMS cellular samples on Android (no READ_PHONE_STATE) and iOS (public NWPathMonitor only).",
        href: Some("https://github.com/ondinc/open-mountain/tree/main/packages/oms-expo-signal"),
    },
    UpdateItem {
        id: "2026-12-26-oms-v01-api",
        date: "2026-12-26",
        tag: "OMS",
        title_ja: "OMS v0.1 双方向 API と 0.0001°（約11m × 9m）メッシュ仕様を公開",
        title_en: "Launched OMS v0.1 two-way APIs and 0.0001° (~11m × 9m) grid spec",
        summary_ja: "CC0-1.0 の GeoJSON / NDJSON 公開 API に加え、ソース分離保存・Push Ingest API・HTTPS Pull フェデレーション（SSRF 対策付き）・開発不要のスポット報告を追加しました。",
        summary_en: "Added source-isolated storage, Push Ingest API, SSRF-safe HTTPS pull federation, and rate-limited manual spot reports alongside CC0-1.0 GeoJSON/NDJSON exports.",
        href: Some("/signal"),
    },
    UpdateItem {
        id: "2026-12-26-hub-launch",
        date: "2026-12-26",
        tag: "HUB",
        title_ja: "Open Mountain Network 中立ハブと OSS リポジトリを開設",
        title_en: "Opened Open Mountain Network neutral hub & Apache-2.0 repository",
        summary_ja: "1社に囲い込まず複数アプリ・山小屋・大会・自治体で共有するための中立ハブを公開し、全ソースコードを Apache-2.0（github.com/ondinc/open-mountain）で公開しました。",
        summary_en: "Launched the neutral hub to share mountain safety layers across apps, huts, races, and authorities, with full source code under Apache-2.0.",
        href: Some("https://github.com/ondinc/open-mountain"),
    },
];

fn esc_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn render_updates_rss(base_url: &str, is_ja: bool) -> String {
    let clean_base = base_url.trim_end_matches('/');
    let mut items_xml = String::new();
    for item in UPDATES {
        let link = match item.href {
            Some(href) if href.starts_with("http") => href.to_string(),
            Some(href) if !is_ja => {
                let (path, frag) = match href.split_once('#') {
                    Some((p, f)) => (p, format!("#{f}")),
                    None => (href, String::new()),
                };
                let sep = if path.contains('?') { '&' } else { '?' };
                format!("{clean_base}{path}{sep}lang=en{frag}")
            }
            Some(href) => format!("{clean_base}{href}"),
            None if !is_ja => format!("{clean_base}/updates?lang=en#{}", item.id),
            None => format!("{clean_base}/updates#{}", item.id),
        };
        let (title, summary) = if is_ja {
            (item.title_ja, item.summary_ja)
        } else {
            (item.title_en, item.summary_en)
        };
        let pub_date = DateTime::parse_from_rfc3339(&format!("{}T00:00:00Z", item.date))
            .map(|dt| dt.to_rfc2822())
            .unwrap_or_else(|_| item.date.to_string());
        items_xml.push_str(&format!(
            "    <item>\n      <title>{}</title>\n      <link>{}</link>\n      <guid isPermaLink=\"false\">{}</guid>\n      <pubDate>{}</pubDate>\n      <description>{}</description>\n    </item>\n",
            esc_xml(&format!("[{}] {}", item.tag, title)),
            esc_xml(&link),
            esc_xml(item.id),
            esc_xml(&pub_date),
            esc_xml(summary),
        ));
    }

    let (lang, channel_link, self_link, channel_desc) = if is_ja {
        (
            "ja",
            format!("{clean_base}/updates"),
            format!("{clean_base}/feed.xml?lang=ja"),
            "Open Mountain Network (OMS・OMB) の更新情報と告知。",
        )
    } else {
        (
            "en",
            format!("{clean_base}/updates?lang=en"),
            format!("{clean_base}/feed.xml"),
            "Changelog and announcements for Open Mountain Network (OMS &amp; OMB).",
        )
    };

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n  <channel>\n    <title>Open Mountain Network Updates</title>\n    <link>{channel_link}</link>\n    <description>{channel_desc}</description>\n    <language>{lang}</language>\n    <atom:link href=\"{self_link}\" rel=\"self\" type=\"application/rss+xml\" />\n{items_xml}  </channel>\n</rss>\n"
    )
}
