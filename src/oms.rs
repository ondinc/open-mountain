use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::IpAddr;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;

pub use crate::carriers::{
    carrier_groups, format_carrier_label, normalize_carrier, GLOBAL_CARRIERS,
};

pub const OMS_SPEC_VERSION: &str = "0.1";
pub const OMS_LICENSE: &str = "CC BY 4.0";
pub const SIGNAL_GRID_SCALE: i32 = 10_000; // 0.0001° (~11m lat x ~9m lon around 35°N)
pub const OMS_GRID_DEGREES: f64 = 1.0 / (SIGNAL_GRID_SCALE as f64);
pub const DEFAULT_TRIM_RADIUS_M: f64 = 200.0;
pub const DEFAULT_MAX_PER_CELL: i64 = 3;
/// Maximum plausible ground speed (360 km/h) so Shinkansen/HSR (~320-350 km/h) is preserved
/// while commercial aircraft (~450-950 km/h) are filtered out.
pub const MAX_GROUND_SPEED_MPS: f64 = 100.0;
pub const MAX_SAMPLES_PER_REQUEST: usize = 5_000;
pub const MAX_CELLS_PER_REQUEST: usize = 25_000;

/// Pre-aggregated zoom pyramid levels: (rollup_zoom, lat_lon_idx_divisor).
/// Raw `signal_cells` uses 0.0001° (~11m) for z >= 13.
pub const ROLLUP_ZOOMS: &[(i32, i32)] = &[
    (2, 10_000), // 1.0° (~111 km)
    (5, 1_000),  // 0.1° (~11 km)
    (8, 100),    // 0.01° (~1.1 km)
    (11, 10),    // 0.001° (~110 m)
];

pub const OMS_DISCLAIMER_JA: &str = "本データは実測値に基づく参考情報であり、特定地点・特定時刻での通信可否や安全を保証するものではありません。天候・植生・端末性能・基地局障害等により実際の通信状況は大きく変動します。登山・救助判断は公式情報および現場の安全確認を優先してください。";
pub const OMS_DISCLAIMER_EN: &str = "This dataset is aggregated from real-world measurements for reference only and does not guarantee connectivity or safety at any location or time. Actual cellular reception varies significantly with weather, foliage, device hardware, and carrier outages.";

#[derive(Debug, Clone, Deserialize)]
pub struct SignalSampleInput {
    pub lat: f64,
    pub lon: f64,
    #[serde(rename = "timestampMs")]
    pub timestamp_ms: Option<f64>,
    #[serde(rename = "observedDate")]
    pub observed_date: Option<String>,
    pub carrier: Option<String>,
    pub reachable: bool,
    pub radio: Option<String>,
    pub dbm: Option<f64>,
    pub level: Option<f64>,
    #[serde(rename = "rttMs")]
    pub rtt_ms: Option<f64>,
    #[serde(rename = "altitudeM", default)]
    pub altitude_m: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignalCellDeltaInput {
    #[serde(rename = "latIdx")]
    pub lat_idx: f64,
    #[serde(rename = "lonIdx")]
    pub lon_idx: f64,
    pub carrier: Option<String>,
    #[serde(rename = "sampleCount")]
    pub sample_count: f64,
    #[serde(rename = "reachableCount")]
    pub reachable_count: Option<f64>,
    #[serde(rename = "offlineCount")]
    pub offline_count: Option<f64>,
    #[serde(rename = "levelSum")]
    pub level_sum: Option<f64>,
    #[serde(rename = "levelCount")]
    pub level_count: Option<f64>,
    #[serde(rename = "dbmSum")]
    pub dbm_sum: Option<f64>,
    #[serde(rename = "dbmCount")]
    pub dbm_count: Option<f64>,
    #[serde(rename = "rttMsSum")]
    pub rtt_ms_sum: Option<f64>,
    #[serde(rename = "rttCount")]
    pub rtt_count: Option<f64>,
    #[serde(rename = "radio5gCount")]
    pub radio_5g_count: Option<f64>,
    #[serde(rename = "radioLteCount")]
    pub radio_lte_count: Option<f64>,
    #[serde(rename = "radioLtemCount")]
    pub radio_ltem_count: Option<f64>,
    #[serde(rename = "radio3gCount")]
    pub radio_3g_count: Option<f64>,
    #[serde(rename = "periodMonth")]
    pub period_month: Option<String>,
    #[serde(rename = "lastObservedDate")]
    pub last_observed_date: Option<String>,
    #[serde(rename = "lastObservedAt")]
    pub last_observed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalCellDelta {
    pub lat_idx: i32,
    pub lon_idx: i32,
    pub carrier: String,
    pub period_month: String,
    pub sample_count: i64,
    pub reachable_count: i64,
    pub offline_count: i64,
    pub level_sum: i64,
    pub level_count: i64,
    pub dbm_sum: i64,
    pub dbm_count: i64,
    pub rtt_ms_sum: i64,
    pub rtt_count: i64,
    pub radio_5g_count: i64,
    pub radio_lte_count: i64,
    pub radio_ltem_count: i64,
    pub radio_3g_count: i64,
    pub last_observed_date: String,
}

impl SignalCellDelta {
    pub fn merge_from(&mut self, other: &SignalCellDelta) {
        self.sample_count += other.sample_count;
        self.reachable_count += other.reachable_count;
        self.offline_count += other.offline_count;
        self.level_sum += other.level_sum;
        self.level_count += other.level_count;
        self.dbm_sum += other.dbm_sum;
        self.dbm_count += other.dbm_count;
        self.rtt_ms_sum += other.rtt_ms_sum;
        self.rtt_count += other.rtt_count;
        self.radio_5g_count += other.radio_5g_count;
        self.radio_lte_count += other.radio_lte_count;
        self.radio_ltem_count += other.radio_ltem_count;
        self.radio_3g_count += other.radio_3g_count;
        if other.last_observed_date > self.last_observed_date {
            self.last_observed_date = other.last_observed_date.clone();
        }
    }
}

#[derive(Debug, Clone)]
pub struct RawCellRow {
    pub source_id: String,
    pub lat_idx: i32,
    pub lon_idx: i32,
    pub carrier: String,
    pub sample_count: i64,
    pub reachable_count: i64,
    pub offline_count: i64,
    pub level_sum: i64,
    pub level_count: i64,
    pub dbm_sum: i64,
    pub dbm_count: i64,
    pub rtt_ms_sum: i64,
    pub rtt_count: i64,
    pub radio_5g_count: i64,
    pub radio_lte_count: i64,
    pub radio_ltem_count: i64,
    pub radio_3g_count: i64,
    pub last_observed_date: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CarrierBreakdownItem {
    pub carrier: String,
    pub status: &'static str,
    #[serde(rename = "sampleCount")]
    pub sample_count: i64,
    #[serde(rename = "reachableRate")]
    pub reachable_rate: f64,
    #[serde(rename = "avgDbm")]
    pub avg_dbm: Option<i64>,
    #[serde(rename = "avgLevel")]
    pub avg_level: Option<f64>,
    #[serde(rename = "avgRttMs")]
    pub avg_rtt_ms: Option<i64>,
    #[serde(rename = "dominantRadio")]
    pub dominant_radio: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct OmsFeatureProperties {
    pub id: String,
    #[serde(rename = "latIdx")]
    pub lat_idx: i32,
    #[serde(rename = "lonIdx")]
    pub lon_idx: i32,
    pub carrier: String,
    pub status: &'static str,
    pub confidence: &'static str,
    #[serde(rename = "sampleCount")]
    pub sample_count: i64,
    #[serde(rename = "reachableRate")]
    pub reachable_rate: f64,
    #[serde(rename = "avgDbm")]
    pub avg_dbm: Option<i64>,
    #[serde(rename = "avgLevel")]
    pub avg_level: Option<f64>,
    #[serde(rename = "avgRttMs")]
    pub avg_rtt_ms: Option<i64>,
    #[serde(rename = "dominantRadio")]
    pub dominant_radio: &'static str,
    #[serde(rename = "lastObservedDate")]
    pub last_observed_date: String,
    #[serde(rename = "sourceCount")]
    pub source_count: usize,
    #[serde(rename = "carrierBreakdown")]
    pub carrier_breakdown: Vec<CarrierBreakdownItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OmsGeoJsonGeometry {
    #[serde(rename = "type")]
    pub geom_type: &'static str,
    pub coordinates: [f64; 2],
}

#[derive(Debug, Clone, Serialize)]
pub struct OmsGeoJsonFeature {
    #[serde(rename = "type")]
    pub feat_type: &'static str,
    pub geometry: OmsGeoJsonGeometry,
    pub properties: OmsFeatureProperties,
}

#[derive(Debug, Clone, Serialize)]
pub struct OmsGeoJsonSummary {
    #[serde(rename = "totalCells")]
    pub total_cells: usize,
    #[serde(rename = "totalSamples")]
    pub total_samples: i64,
    #[serde(rename = "byCarrier")]
    pub by_carrier: serde_json::Map<String, serde_json::Value>,
    #[serde(rename = "activeSources")]
    pub active_sources: usize,
    #[serde(rename = "lastObservedDate")]
    pub last_observed_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OmsGeoJson {
    #[serde(rename = "type")]
    pub collection_type: &'static str,
    #[serde(rename = "specVersion")]
    pub spec_version: &'static str,
    pub license: &'static str,
    #[serde(rename = "generatedAt")]
    pub generated_at: String,
    pub disclaimer: &'static str,
    #[serde(rename = "gridDegrees")]
    pub grid_degrees: f64,
    #[serde(rename = "minSamples")]
    pub min_samples: i64,
    pub summary: OmsGeoJsonSummary,
    pub features: Vec<OmsGeoJsonFeature>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContributorSummary {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(rename = "websiteUrl")]
    pub website_url: Option<String>,
    #[serde(rename = "cellCount")]
    pub cell_count: i64,
    #[serde(rename = "sampleCount")]
    pub sample_count: i64,
    #[serde(rename = "lastObservedDate")]
    pub last_observed_date: Option<String>,
    #[serde(rename = "lastUpdatedAt")]
    pub last_updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HubStats {
    #[serde(rename = "specVersion")]
    pub spec_version: &'static str,
    pub license: &'static str,
    #[serde(rename = "gridDegrees")]
    pub grid_degrees: f64,
    #[serde(rename = "totalCells")]
    pub total_cells: i64,
    #[serde(rename = "totalSamples")]
    pub total_samples: i64,
    #[serde(rename = "smartphoneCells")]
    pub smartphone_cells: i64,
    #[serde(rename = "smartphoneSamples")]
    pub smartphone_samples: i64,
    #[serde(rename = "ltemCells")]
    pub ltem_cells: i64,
    #[serde(rename = "ltemSamples")]
    pub ltem_samples: i64,
    #[serde(rename = "byCarrier")]
    pub by_carrier: serde_json::Map<String, serde_json::Value>,
    #[serde(rename = "activeSources")]
    pub active_sources: i64,
    #[serde(rename = "registeredSources")]
    pub registered_sources: i64,
    #[serde(rename = "lastObservedDate")]
    pub last_observed_date: Option<String>,
    #[serde(rename = "lastUpdatedAt")]
    pub last_updated_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct QueryFilters {
    pub carrier: String,
    pub network: String,
    pub radio: String,
    pub period_from: Option<String>,
    pub period_to: Option<String>,
    pub bbox: Option<(f64, f64, f64, f64)>,
    pub min_samples: i64,
    pub source: Option<String>,
    pub limit: i64,
}

pub fn sha256_hex(value: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn timing_safe_equal_hex(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() || a.len() != b.len() {
        return false;
    }
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

pub fn generate_api_key(prefix: &str) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    let mut raw = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut raw);
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(raw))
}

pub fn haversine_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const R: f64 = 6_371_000.0;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lon = (lon2 - lon1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * R * a.sqrt().atan2((1.0 - a).max(0.0).sqrt())
}

pub fn normalize_carrier_filter(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return "all".to_string();
    };
    let trimmed = s.trim().to_lowercase();
    if trimmed.is_empty() || trimmed == "all" {
        return "all".to_string();
    }
    normalize_carrier(Some(&trimmed))
}

pub fn normalize_network_filter(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return "all".to_string();
    };
    match s.trim().to_lowercase().as_str() {
        "smartphone" | "phone" | "mobile" => "smartphone".to_string(),
        "ltem" | "lte-m" | "iot" | "device" | "cat-m1" | "catm1" => "ltem".to_string(),
        _ => "all".to_string(),
    }
}

pub fn normalize_radio_filter(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return "all".to_string();
    };
    match s.trim().to_lowercase().as_str() {
        "5g" | "nr" => "5g".to_string(),
        "4g" | "lte" => "lte".to_string(),
        "ltem" | "lte-m" | "cat-m1" | "catm1" | "iot" => "ltem".to_string(),
        "3g" | "wcdma" | "umts" => "3g".to_string(),
        _ => "all".to_string(),
    }
}

pub fn normalize_radio(raw: Option<&str>) -> &'static str {
    let Some(s) = raw else {
        return "unknown";
    };
    match s.trim().to_lowercase().as_str() {
        "5g" | "nr" => "5g",
        "lte-m" | "ltem" | "cat-m1" | "catm1" | "cat-m" | "nb-iot" | "nbiot" => "lte-m",
        "lte" | "4g" => "lte",
        "3g" | "wcdma" | "umts" | "hspa" => "3g",
        "none" | "offline" => "none",
        _ => "unknown",
    }
}

pub fn normalize_source_id(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim().to_lowercase();
    if s.len() < 2 || s.len() > 48 {
        return None;
    }
    let bytes = s.as_bytes();
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return None;
    }
    if !bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
    {
        return None;
    }
    Some(s)
}

pub fn parse_year_month(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.len() < 7 {
        return None;
    }
    let slice = &s[..7];
    let bytes = slice.as_bytes();
    if bytes[4] != b'-'
        || !bytes[0..4].iter().all(|b| b.is_ascii_digit())
        || !bytes[5..7].iter().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let year: i32 = slice[0..4].parse().ok()?;
    let month: u32 = slice[5..7].parse().ok()?;
    if !(2000..=2100).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    Some(format!("{year:04}-{month:02}"))
}

pub fn current_utc_year_month() -> String {
    Utc::now().format("%Y-%m").to_string()
}

pub fn coerce_period_month(raw: Option<&str>, fallback_date: &str) -> String {
    let now_ym = current_utc_year_month();
    if let Some(ym) = parse_year_month(raw) {
        return if ym > now_ym { now_ym } else { ym };
    }
    if let Some(ym) = parse_year_month(Some(fallback_date)) {
        return if ym > now_ym { now_ym } else { ym };
    }
    now_ym
}

pub fn subtract_months_ym(year: i32, month: u32, months_back: u32) -> String {
    let total = year as i64 * 12 + (month as i64 - 1) - months_back as i64;
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) + 1;
    format!("{y:04}-{m:02}")
}

/// Resolves `period` (`all|5y|3y|2y|1y`) and optional explicit `from`/`to` (`YYYY-MM`).
/// Returns `(period_from, period_to, cache_tag)`.
pub fn resolve_period_range_at(
    period: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
    now_year: i32,
    now_month: u32,
) -> (Option<String>, Option<String>, String) {
    let mut f = parse_year_month(from);
    let mut t = parse_year_month(to);
    if f.is_some() || t.is_some() {
        if let (Some(fv), Some(tv)) = (&f, &t) {
            if fv > tv {
                std::mem::swap(&mut f, &mut t);
            }
        }
        let tag = format!("{}..{}", f.as_deref().unwrap_or(""), t.as_deref().unwrap_or(""));
        return (f, t, tag);
    }

    let months_back = match period.unwrap_or("all").trim().to_lowercase().as_str() {
        "1y" => Some(11u32),
        "2y" => Some(23u32),
        "3y" => Some(35u32),
        "5y" => Some(59u32),
        _ => None,
    };
    if let Some(back) = months_back {
        let start = subtract_months_ym(now_year, now_month, back);
        let tag = format!("{start}..");
        (Some(start), None, tag)
    } else {
        (None, None, "all".to_string())
    }
}

pub fn resolve_period_range(
    period: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
) -> (Option<String>, Option<String>, String) {
    let now = Utc::now();
    resolve_period_range_at(period, from, to, now.year(), now.month())
}

pub fn coerce_utc_date(raw_date: Option<&str>, timestamp_ms: Option<f64>) -> String {
    let today = Utc::now().format("%Y-%m-%d").to_string();
    if let Some(d) = raw_date {
        let t = d.trim();
        if t.len() >= 10 && NaiveDate::parse_from_str(&t[..10], "%Y-%m-%d").is_ok() {
            let parsed = &t[..10];
            return if parsed > today.as_str() {
                today
            } else {
                parsed.to_string()
            };
        }
    }
    if let Some(ms) = timestamp_ms {
        if ms.is_finite() && ms > 0.0 {
            if let Some(dt) = DateTime::<Utc>::from_timestamp_millis(ms as i64) {
                let parsed = dt.format("%Y-%m-%d").to_string();
                return if parsed > today { today } else { parsed };
            }
        }
    }
    today
}

pub fn quantize_grid(lat: f64, lon: f64) -> (i32, i32) {
    (
        (lat * (SIGNAL_GRID_SCALE as f64)).round() as i32,
        (lon * (SIGNAL_GRID_SCALE as f64)).round() as i32,
    )
}

pub fn grid_cell_center(lat_idx: i32, lon_idx: i32) -> [f64; 2] {
    let lon = ((lon_idx as f64 / SIGNAL_GRID_SCALE as f64) * 1e6).round() / 1e6;
    let lat = ((lat_idx as f64 / SIGNAL_GRID_SCALE as f64) * 1e6).round() / 1e6;
    [lon, lat]
}

/// Convert raw (lat_idx, lon_idx) into the bucketed center index for a rollup divisor.
pub fn rollup_bucket_index(raw_idx: i32, divisor: i32) -> i32 {
    raw_idx.div_euclid(divisor) * divisor + divisor / 2
}

/// Convert Web Mercator ZXY tile coordinates to (min_lon, min_lat, max_lon, max_lat).
pub fn tile_to_bbox(z: u8, x: u32, y: u32) -> Option<(f64, f64, f64, f64)> {
    if z > 16 {
        return None;
    }
    let n = 1u32.checked_shl(z as u32)?;
    if x >= n || y >= n {
        return None;
    }
    let nf = n as f64;
    let min_lon = (x as f64 / nf) * 360.0 - 180.0;
    let max_lon = ((x + 1) as f64 / nf) * 360.0 - 180.0;
    let lat_from_y = |yi: f64| -> f64 {
        let merc = std::f64::consts::PI * (1.0 - 2.0 * yi / nf);
        merc.sinh().atan().to_degrees()
    };
    let max_lat = lat_from_y(y as f64).clamp(-90.0, 90.0);
    let min_lat = lat_from_y((y + 1) as f64).clamp(-90.0, 90.0);
    Some((min_lon, min_lat, max_lon, max_lat))
}

/// Choose the pre-aggregated rollup zoom table for a requested tile zoom.
/// Returns `None` when raw 0.0001° `signal_cells` should be queried directly.
pub fn select_rollup_for_zoom(z: u8) -> Option<(i32, f64)> {
    if z <= 3 {
        Some((2, 1.0))
    } else if z <= 6 {
        Some((5, 0.1))
    } else if z <= 9 {
        Some((8, 0.01))
    } else if z <= 12 {
        Some((11, 0.001))
    } else {
        None
    }
}

pub fn parse_bbox(raw: Option<&str>) -> Option<(f64, f64, f64, f64)> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Vec<f64> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    if parts.len() != 4 || parts.iter().any(|n| !n.is_finite()) {
        return None;
    }
    let (min_lon, min_lat, max_lon, max_lat) = (parts[0], parts[1], parts[2], parts[3]);
    if min_lat < -90.0 || max_lat > 90.0 || min_lon < -180.0 || max_lon > 180.0 {
        return None;
    }
    if min_lat > max_lat || min_lon > max_lon {
        return None;
    }
    Some((min_lon, min_lat, max_lon, max_lat))
}

pub fn classify_status(
    reachable_rate: f64,
    avg_dbm: Option<i64>,
    avg_level: Option<f64>,
    avg_rtt_ms: Option<i64>,
) -> &'static str {
    if reachable_rate < 0.35 {
        return "offline";
    }
    if reachable_rate < 0.75 {
        return "weak";
    }
    if avg_dbm.is_some_and(|v| v < -108) {
        return "weak";
    }
    if avg_level.is_some_and(|v| v < 1.5) {
        return "weak";
    }
    if avg_rtt_ms.is_some_and(|v| v > 1800) {
        return "weak";
    }
    "good"
}

pub fn classify_confidence(sample_count: i64) -> &'static str {
    if sample_count >= 10 {
        "high"
    } else if sample_count >= 3 {
        "medium"
    } else {
        "low"
    }
}

fn pick_dominant_radio(
    r5g: i64,
    rlte: i64,
    rltem: i64,
    r3g: i64,
    offline: i64,
    total: i64,
) -> &'static str {
    if rltem > 0 && rltem * 2 >= total {
        return "lte-m";
    }
    if total > 0 && (offline as f64) / (total as f64) > 0.65 {
        return "none";
    }
    if r5g == 0 && rlte == 0 && rltem == 0 && r3g == 0 {
        return "unknown";
    }
    if rltem > 0 && rltem >= r5g && rltem >= rlte && rltem >= r3g {
        "lte-m"
    } else if r5g >= rlte && r5g >= r3g {
        "5g"
    } else if rlte >= r3g {
        "lte"
    } else {
        "3g"
    }
}

fn is_valid_coord(lat: f64, lon: f64) -> bool {
    lat.is_finite() && lon.is_finite() && (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)
}

fn to_safe_i64(value: Option<f64>, min: i64, max: i64) -> Option<i64> {
    let v = value?;
    if !v.is_finite() {
        return None;
    }
    let rounded = v.round() as i64;
    if rounded < min || rounded > max {
        return None;
    }
    Some(rounded)
}

pub fn is_airborne_sample(speed_mps: Option<f64>, altitude_m: Option<f64>) -> bool {
    if altitude_m.is_some_and(|a| a.is_finite() && a > 9_000.0) {
        return true;
    }
    if speed_mps.is_some_and(|v| v.is_finite() && v > MAX_GROUND_SPEED_MPS) {
        return true;
    }
    altitude_m.is_some_and(|a| a.is_finite() && a > 4_500.0)
        && speed_mps.is_some_and(|v| v.is_finite() && v > 28.0)
}

pub fn aggregate_raw_samples(
    raw_samples: &[SignalSampleInput],
    trim_radius_m: f64,
    max_per_cell: i64,
) -> (Vec<SignalCellDelta>, i64, i64) {
    let valid: Vec<&SignalSampleInput> = raw_samples
        .iter()
        .take(MAX_SAMPLES_PER_REQUEST)
        .filter(|s| is_valid_coord(s.lat, s.lon))
        .collect();

    if valid.is_empty() {
        return (Vec::new(), 0, 0);
    }

    let mut airborne = vec![false; valid.len()];
    for (idx, s) in valid.iter().enumerate() {
        if is_airborne_sample(None, s.altitude_m) {
            airborne[idx] = true;
        }
    }
    let mut ts_indices: Vec<(i64, usize)> = valid
        .iter()
        .enumerate()
        .filter_map(|(idx, s)| {
            let ms = s.timestamp_ms?;
            if ms.is_finite() && ms > 1_400_000_000_000.0 {
                Some((ms.round() as i64, idx))
            } else {
                None
            }
        })
        .collect();
    ts_indices.sort_by_key(|&(ms, _)| ms);
    for pair in ts_indices.windows(2) {
        let (t0, i0) = pair[0];
        let (t1, i1) = pair[1];
        let dt_sec = (t1 - t0) as f64 / 1000.0;
        if !(5.0..=3600.0).contains(&dt_sec) {
            continue;
        }
        let s0 = valid[i0];
        let s1 = valid[i1];
        let dist_m = haversine_meters(s0.lat, s0.lon, s1.lat, s1.lon);
        let speed_mps = dist_m / dt_sec;
        let max_alt = match (s0.altitude_m, s1.altitude_m) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        if (dist_m >= 10_000.0 && speed_mps > MAX_GROUND_SPEED_MPS)
            || is_airborne_sample(Some(speed_mps), max_alt)
        {
            airborne[i0] = true;
            airborne[i1] = true;
        }
    }

    let start = if trim_radius_m > 0.0 && valid.len() >= 2 {
        Some(valid[0])
    } else {
        None
    };
    let end = if trim_radius_m > 0.0 && valid.len() >= 2 {
        Some(valid[valid.len() - 1])
    } else {
        None
    };

    let mut map: HashMap<(i32, i32, String, String), SignalCellDelta> = HashMap::new();
    let mut accepted_samples = 0i64;
    let mut trimmed_samples = 0i64;

    for (idx, s) in valid.into_iter().enumerate() {
        if airborne[idx] {
            trimmed_samples += 1;
            continue;
        }
        if let Some(st) = start {
            if haversine_meters(st.lat, st.lon, s.lat, s.lon) < trim_radius_m {
                trimmed_samples += 1;
                continue;
            }
        }
        if let Some(en) = end {
            if haversine_meters(en.lat, en.lon, s.lat, s.lon) < trim_radius_m {
                trimmed_samples += 1;
                continue;
            }
        }

        let (lat_idx, lon_idx) = quantize_grid(s.lat, s.lon);
        let carrier = normalize_carrier(s.carrier.as_deref());
        let date_str = coerce_utc_date(s.observed_date.as_deref(), s.timestamp_ms);
        let period_month = coerce_period_month(None, &date_str);
        let key = (lat_idx, lon_idx, carrier.clone(), period_month.clone());
        if let Some(existing) = map.get(&key) {
            if existing.sample_count >= max_per_cell {
                continue;
            }
        }

        let delta = map.entry(key).or_insert_with(|| SignalCellDelta {
            lat_idx,
            lon_idx,
            carrier,
            period_month,
            sample_count: 0,
            reachable_count: 0,
            offline_count: 0,
            level_sum: 0,
            level_count: 0,
            dbm_sum: 0,
            dbm_count: 0,
            rtt_ms_sum: 0,
            rtt_count: 0,
            radio_5g_count: 0,
            radio_lte_count: 0,
            radio_ltem_count: 0,
            radio_3g_count: 0,
            last_observed_date: date_str.clone(),
        });

        delta.sample_count += 1;
        if s.reachable {
            delta.reachable_count += 1;
        } else {
            delta.offline_count += 1;
        }
        if let Some(dbm) = to_safe_i64(s.dbm, -140, -44) {
            delta.dbm_sum += dbm;
            delta.dbm_count += 1;
        }
        if let Some(level) = to_safe_i64(s.level, 0, 4) {
            delta.level_sum += level;
            delta.level_count += 1;
        }
        if let Some(rtt) = to_safe_i64(s.rtt_ms, 0, 60_000) {
            delta.rtt_ms_sum += rtt;
            delta.rtt_count += 1;
        }
        match normalize_radio(s.radio.as_deref()) {
            "5g" => delta.radio_5g_count += 1,
            "lte-m" => delta.radio_ltem_count += 1,
            "lte" => delta.radio_lte_count += 1,
            "3g" => delta.radio_3g_count += 1,
            _ => {}
        }
        if date_str > delta.last_observed_date {
            delta.last_observed_date = date_str;
        }
        accepted_samples += 1;
    }

    (map.into_values().collect(), accepted_samples, trimmed_samples)
}

pub fn validate_cell_deltas(raw_cells: &[SignalCellDeltaInput]) -> Vec<SignalCellDelta> {
    let mut out = Vec::new();
    for c in raw_cells.iter().take(MAX_CELLS_PER_REQUEST) {
        let Some(lat_idx) = to_safe_i64(
            Some(c.lat_idx),
            -90 * (SIGNAL_GRID_SCALE as i64),
            90 * (SIGNAL_GRID_SCALE as i64),
        ) else {
            continue;
        };
        let Some(lon_idx) = to_safe_i64(
            Some(c.lon_idx),
            -180 * (SIGNAL_GRID_SCALE as i64),
            180 * (SIGNAL_GRID_SCALE as i64),
        ) else {
            continue;
        };
        let Some(sample_count) = to_safe_i64(Some(c.sample_count), 1, 1_000_000) else {
            continue;
        };
        let reachable_count = to_safe_i64(c.reachable_count, 0, sample_count).unwrap_or(0);
        let offline_count = match c.offline_count {
            Some(v) => to_safe_i64(Some(v), 0, sample_count)
                .unwrap_or_else(|| (sample_count - reachable_count).max(0)),
            None => (sample_count - reachable_count).max(0),
        };
        let level_count = to_safe_i64(c.level_count, 0, sample_count).unwrap_or(0);
        let level_sum = if level_count > 0 {
            to_safe_i64(c.level_sum, 0, level_count * 4).unwrap_or(0)
        } else {
            0
        };
        let dbm_count = to_safe_i64(c.dbm_count, 0, sample_count).unwrap_or(0);
        let dbm_sum = if dbm_count > 0 {
            to_safe_i64(c.dbm_sum, dbm_count * -140, dbm_count * -44).unwrap_or(0)
        } else {
            0
        };
        let rtt_count = to_safe_i64(c.rtt_count, 0, sample_count).unwrap_or(0);
        let rtt_ms_sum = if rtt_count > 0 {
            to_safe_i64(c.rtt_ms_sum, 0, rtt_count * 60_000).unwrap_or(0)
        } else {
            0
        };

        let raw_date = c
            .last_observed_date
            .as_deref()
            .or(c.last_observed_at.as_deref());
        let has_explicit_date = raw_date
            .and_then(|d| {
                let t = d.trim();
                (t.len() >= 10 && NaiveDate::parse_from_str(&t[..10], "%Y-%m-%d").is_ok()).then_some(())
            })
            .is_some();
        let coerced_date = coerce_utc_date(raw_date, None);
        let period_month = coerce_period_month(c.period_month.as_deref(), &coerced_date);
        let last_observed_date = if has_explicit_date {
            coerced_date
        } else if parse_year_month(c.period_month.as_deref()).is_some() {
            format!("{period_month}-01")
        } else {
            coerced_date
        };

        out.push(SignalCellDelta {
            lat_idx: lat_idx as i32,
            lon_idx: lon_idx as i32,
            carrier: normalize_carrier(c.carrier.as_deref()),
            period_month,
            sample_count,
            reachable_count,
            offline_count,
            level_sum,
            level_count,
            dbm_sum,
            dbm_count,
            rtt_ms_sum,
            rtt_count,
            radio_5g_count: to_safe_i64(c.radio_5g_count, 0, sample_count).unwrap_or(0),
            radio_lte_count: to_safe_i64(c.radio_lte_count, 0, sample_count).unwrap_or(0),
            radio_ltem_count: to_safe_i64(c.radio_ltem_count, 0, sample_count).unwrap_or(0),
            radio_3g_count: to_safe_i64(c.radio_3g_count, 0, sample_count).unwrap_or(0),
            last_observed_date,
        });
    }
    out
}

#[derive(Default)]
struct AccBucket {
    sample_count: i64,
    reachable_count: i64,
    offline_count: i64,
    level_sum: i64,
    level_count: i64,
    dbm_sum: i64,
    dbm_count: i64,
    rtt_ms_sum: i64,
    rtt_count: i64,
    r5g: i64,
    rlte: i64,
    rltem: i64,
    r3g: i64,
    last_observed_date: String,
    sources: HashSet<String>,
}

impl AccBucket {
    fn add(&mut self, r: &RawCellRow) {
        self.sample_count += r.sample_count;
        self.reachable_count += r.reachable_count;
        self.offline_count += r.offline_count;
        self.level_sum += r.level_sum;
        self.level_count += r.level_count;
        self.dbm_sum += r.dbm_sum;
        self.dbm_count += r.dbm_count;
        self.rtt_ms_sum += r.rtt_ms_sum;
        self.rtt_count += r.rtt_count;
        self.r5g += r.radio_5g_count;
        self.rlte += r.radio_lte_count;
        self.rltem += r.radio_ltem_count;
        self.r3g += r.radio_3g_count;
        if r.last_observed_date > self.last_observed_date {
            self.last_observed_date = r.last_observed_date.clone();
        }
        self.sources.insert(r.source_id.clone());
    }

    fn finalize(&self) -> (f64, Option<i64>, Option<f64>, Option<i64>, &'static str, &'static str) {
        let reachable_rate = if self.sample_count > 0 {
            ((self.reachable_count as f64 / self.sample_count as f64) * 100.0).round() / 100.0
        } else {
            0.0
        };
        let avg_dbm = if self.dbm_count > 0 {
            Some((self.dbm_sum as f64 / self.dbm_count as f64).round() as i64)
        } else {
            None
        };
        let avg_level = if self.level_count > 0 {
            Some(((self.level_sum as f64 / self.level_count as f64) * 10.0).round() / 10.0)
        } else {
            None
        };
        let avg_rtt_ms = if self.rtt_count > 0 {
            Some((self.rtt_ms_sum as f64 / self.rtt_count as f64).round() as i64)
        } else {
            None
        };
        let status = classify_status(reachable_rate, avg_dbm, avg_level, avg_rtt_ms);
        let dominant_radio = pick_dominant_radio(
            self.r5g,
            self.rlte,
            self.rltem,
            self.r3g,
            self.offline_count,
            self.sample_count,
        );
        (reachable_rate, avg_dbm, avg_level, avg_rtt_ms, status, dominant_radio)
    }
}

struct CellAcc {
    lat_idx: i32,
    lon_idx: i32,
    total: AccBucket,
    by_carrier: BTreeMap<String, AccBucket>,
}

pub fn build_geojson_from_rows(
    rows: Vec<RawCellRow>,
    carrier_filter: &str,
    min_samples: i64,
    grid_degrees: f64,
) -> OmsGeoJson {
    let mut cell_map: HashMap<(i32, i32), CellAcc> = HashMap::new();
    let mut order: Vec<(i32, i32)> = Vec::new();

    for r in rows {
        let key = (r.lat_idx, r.lon_idx);
        let carrier = normalize_carrier(Some(&r.carrier));
        let entry = cell_map.entry(key).or_insert_with(|| {
            order.push(key);
            CellAcc {
                lat_idx: r.lat_idx,
                lon_idx: r.lon_idx,
                total: AccBucket {
                    last_observed_date: r.last_observed_date.clone(),
                    ..Default::default()
                },
                by_carrier: BTreeMap::new(),
            }
        });
        entry.total.add(&r);
        let cb = entry.by_carrier.entry(carrier).or_insert_with(|| AccBucket {
            last_observed_date: r.last_observed_date.clone(),
            ..Default::default()
        });
        cb.add(&r);
    }

    let mut by_carrier_counts: HashMap<String, i64> = HashMap::new();
    let mut total_samples = 0i64;
    let mut last_observed_date: Option<String> = None;
    let mut active_sources: HashSet<String> = HashSet::new();
    let mut features = Vec::new();

    for key in order {
        let Some(entry) = cell_map.remove(&key) else {
            continue;
        };
        if entry.total.sample_count < min_samples {
            continue;
        }
        let (reachable_rate, avg_dbm, avg_level, avg_rtt_ms, status, dominant_radio) =
            entry.total.finalize();

        let mut carrier_breakdown = Vec::with_capacity(entry.by_carrier.len());
        for (carrier, cb) in &entry.by_carrier {
            let (cr, cd, cl, crt, cs, cdm) = cb.finalize();
            *by_carrier_counts.entry(carrier.clone()).or_insert(0) += cb.sample_count;
            carrier_breakdown.push(CarrierBreakdownItem {
                carrier: carrier.clone(),
                status: cs,
                sample_count: cb.sample_count,
                reachable_rate: cr,
                avg_dbm: cd,
                avg_level: cl,
                avg_rtt_ms: crt,
                dominant_radio: cdm,
            });
        }
        carrier_breakdown.sort_by(|a, b| {
            b.sample_count
                .cmp(&a.sample_count)
                .then_with(|| a.carrier.cmp(&b.carrier))
        });

        for src in &entry.total.sources {
            active_sources.insert(src.clone());
        }
        total_samples += entry.total.sample_count;
        match &last_observed_date {
            Some(existing) if existing.as_str() >= entry.total.last_observed_date.as_str() => {}
            _ => last_observed_date = Some(entry.total.last_observed_date.clone()),
        }

        features.push(OmsGeoJsonFeature {
            feat_type: "Feature",
            geometry: OmsGeoJsonGeometry {
                geom_type: "Point",
                coordinates: grid_cell_center(entry.lat_idx, entry.lon_idx),
            },
            properties: OmsFeatureProperties {
                id: format!("oms:{}:{}", entry.lat_idx, entry.lon_idx),
                lat_idx: entry.lat_idx,
                lon_idx: entry.lon_idx,
                carrier: carrier_filter.to_string(),
                status,
                confidence: classify_confidence(entry.total.sample_count),
                sample_count: entry.total.sample_count,
                reachable_rate,
                avg_dbm,
                avg_level,
                avg_rtt_ms,
                dominant_radio,
                last_observed_date: entry.total.last_observed_date,
                source_count: entry.total.sources.len(),
                carrier_breakdown,
            },
        });
    }

    let mut carrier_sorted: Vec<(String, i64)> = by_carrier_counts.into_iter().collect();
    carrier_sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut by_carrier = serde_json::Map::new();
    for (k, v) in carrier_sorted {
        by_carrier.insert(k, serde_json::Value::from(v));
    }

    OmsGeoJson {
        collection_type: "FeatureCollection",
        spec_version: OMS_SPEC_VERSION,
        license: OMS_LICENSE,
        generated_at: Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        disclaimer: OMS_DISCLAIMER_JA,
        grid_degrees,
        min_samples,
        summary: OmsGeoJsonSummary {
            total_cells: features.len(),
            total_samples,
            by_carrier,
            active_sources: active_sources.len(),
            last_observed_date,
        },
        features,
    }
}

pub fn feature_to_ndjson_line(f: &OmsGeoJsonFeature) -> String {
    let mut obj = serde_json::Map::new();
    obj.insert("lon".into(), serde_json::json!(f.geometry.coordinates[0]));
    obj.insert("lat".into(), serde_json::json!(f.geometry.coordinates[1]));
    if let Ok(serde_json::Value::Object(props)) = serde_json::to_value(&f.properties) {
        obj.extend(props);
    }
    serde_json::Value::Object(obj).to_string()
}

pub fn is_private_or_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            o[0] == 10
                || o[0] == 127
                || o[0] == 0
                || (o[0] == 169 && o[1] == 254)
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 168)
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || o[0] >= 224
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_private_or_disallowed_ip(IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || (seg0 & 0xfe00) == 0xfc00
                || (seg0 & 0xffc0) == 0xfe80
                || v6.is_multicast()
        }
    }
}

pub async fn assert_safe_federation_url(raw_url: &str) -> Result<Url, String> {
    let parsed = Url::parse(raw_url).map_err(|_| "Invalid federation feed URL".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Federation feed URL must use https://".to_string());
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| "Federation feed host is not allowed".to_string())?
        .trim_matches(['[', ']'])
        .to_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return Err("Federation feed host is not allowed".to_string());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_private_or_disallowed_ip(ip) {
            return Err("Federation feed IP is not allowed".to_string());
        }
        return Ok(parsed);
    }
    let port = parsed.port().unwrap_or(443);
    let addrs = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| "Could not resolve federation feed host".to_string())?;
    let mut found = false;
    for addr in addrs {
        found = true;
        if is_private_or_disallowed_ip(addr.ip()) {
            return Err("Federation feed resolves to a disallowed private IP".to_string());
        }
    }
    if !found {
        return Err("Could not resolve federation feed host".to_string());
    }
    Ok(parsed)
}

fn feature_props_to_deltas(
    props: &serde_json::Map<String, serde_json::Value>,
    coords: Option<[f64; 2]>,
) -> Vec<SignalCellDelta> {
    let lat_idx = props
        .get("latIdx")
        .and_then(|v| v.as_f64())
        .map(|n| n.round() as i32)
        .or_else(|| coords.map(|c| (c[1] * SIGNAL_GRID_SCALE as f64).round() as i32));
    let lon_idx = props
        .get("lonIdx")
        .and_then(|v| v.as_f64())
        .map(|n| n.round() as i32)
        .or_else(|| coords.map(|c| (c[0] * SIGNAL_GRID_SCALE as f64).round() as i32));
    let (Some(lat_idx), Some(lon_idx)) = (lat_idx, lon_idx) else {
        return Vec::new();
    };

    let date_str = coerce_utc_date(
        props
            .get("lastObservedDate")
            .and_then(|v| v.as_str())
            .or_else(|| props.get("lastObservedAt").and_then(|v| v.as_str())),
        None,
    );

    if let Some(arr) = props.get("carrierBreakdown").and_then(|v| v.as_array()) {
        let mut out = Vec::new();
        for item in arr {
            let Some(b) = item.as_object() else { continue };
            let Some(count) = to_safe_i64(b.get("sampleCount").and_then(|v| v.as_f64()), 1, 1_000_000) else {
                continue;
            };
            let rate = b
                .get("reachableRate")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let reachable_count = ((count as f64) * rate).round() as i64;
            let avg_dbm = to_safe_i64(b.get("avgDbm").and_then(|v| v.as_f64()), -140, -44);
            let avg_level = b
                .get("avgLevel")
                .and_then(|v| v.as_f64())
                .filter(|n| n.is_finite() && (0.0..=4.0).contains(n));
            let avg_rtt = to_safe_i64(b.get("avgRttMs").and_then(|v| v.as_f64()), 0, 60_000);
            let dom_radio = normalize_radio(b.get("dominantRadio").and_then(|v| v.as_str()));
            let period_month = coerce_period_month(
                b.get("periodMonth").and_then(|v| v.as_str()),
                &date_str,
            );
            out.push(SignalCellDelta {
                lat_idx,
                lon_idx,
                carrier: normalize_carrier(b.get("carrier").and_then(|v| v.as_str())),
                period_month,
                sample_count: count,
                reachable_count,
                offline_count: (count - reachable_count).max(0),
                level_sum: avg_level.map(|l| (l * count as f64).round() as i64).unwrap_or(0),
                level_count: if avg_level.is_some() { count } else { 0 },
                dbm_sum: avg_dbm.map(|d| d * count).unwrap_or(0),
                dbm_count: if avg_dbm.is_some() { count } else { 0 },
                rtt_ms_sum: avg_rtt.map(|r| r * count).unwrap_or(0),
                rtt_count: if avg_rtt.is_some() { count } else { 0 },
                radio_5g_count: if dom_radio == "5g" { count } else { 0 },
                radio_lte_count: if dom_radio == "lte" { count } else { 0 },
                radio_ltem_count: if dom_radio == "lte-m" { count } else { 0 },
                radio_3g_count: if dom_radio == "3g" { count } else { 0 },
                last_observed_date: date_str.clone(),
            });
        }
        if !out.is_empty() {
            return out;
        }
    }

    let Some(count) = to_safe_i64(props.get("sampleCount").and_then(|v| v.as_f64()), 1, 1_000_000) else {
        return Vec::new();
    };
    let rate = props
        .get("reachableRate")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let reachable_count = ((count as f64) * rate).round() as i64;
    let avg_dbm = to_safe_i64(props.get("avgDbm").and_then(|v| v.as_f64()), -140, -44);
    let avg_level = props
        .get("avgLevel")
        .and_then(|v| v.as_f64())
        .filter(|n| n.is_finite() && (0.0..=4.0).contains(n));
    let avg_rtt = to_safe_i64(props.get("avgRttMs").and_then(|v| v.as_f64()), 0, 60_000);
    let dom_radio = normalize_radio(props.get("dominantRadio").and_then(|v| v.as_str()));
    let period_month = coerce_period_month(
        props.get("periodMonth").and_then(|v| v.as_str()),
        &date_str,
    );
    vec![SignalCellDelta {
        lat_idx,
        lon_idx,
        carrier: normalize_carrier(props.get("carrier").and_then(|v| v.as_str())),
        period_month,
        sample_count: count,
        reachable_count,
        offline_count: (count - reachable_count).max(0),
        level_sum: avg_level.map(|l| (l * count as f64).round() as i64).unwrap_or(0),
        level_count: if avg_level.is_some() { count } else { 0 },
        dbm_sum: avg_dbm.map(|d| d * count).unwrap_or(0),
        dbm_count: if avg_dbm.is_some() { count } else { 0 },
        rtt_ms_sum: avg_rtt.map(|r| r * count).unwrap_or(0),
        rtt_count: if avg_rtt.is_some() { count } else { 0 },
        radio_5g_count: if dom_radio == "5g" { count } else { 0 },
        radio_lte_count: if dom_radio == "lte" { count } else { 0 },
        radio_ltem_count: if dom_radio == "lte-m" { count } else { 0 },
        radio_3g_count: if dom_radio == "3g" { count } else { 0 },
        last_observed_date: date_str,
    }]
}

pub fn parse_federation_feed(text: &str) -> Result<Vec<SignalCellDelta>, String> {
    let mut deltas = Vec::new();
    let trimmed_start = text.trim_start();
    if trimmed_start.starts_with('{') {
        let json: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("Invalid GeoJSON feed: {e}"))?;
        if json.get("type").and_then(|v| v.as_str()) == Some("FeatureCollection") {
            if let Some(features) = json.get("features").and_then(|v| v.as_array()) {
                for f in features.iter().take(MAX_CELLS_PER_REQUEST) {
                    let Some(props) = f.get("properties").and_then(|v| v.as_object()) else {
                        continue;
                    };
                    let coords = f
                        .get("geometry")
                        .and_then(|g| g.get("coordinates"))
                        .and_then(|c| c.as_array())
                        .and_then(|arr| {
                            if arr.len() >= 2 {
                                Some([arr[0].as_f64()?, arr[1].as_f64()?])
                            } else {
                                None
                            }
                        });
                    deltas.extend(feature_props_to_deltas(props, coords));
                }
            }
        }
    } else {
        for line in text.lines().take(MAX_CELLS_PER_REQUEST) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let obj: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(trimmed).map_err(|e| format!("Invalid NDJSON line: {e}"))?;
            let coords = match (
                obj.get("lon").and_then(|v| v.as_f64()),
                obj.get("lat").and_then(|v| v.as_f64()),
            ) {
                (Some(lon), Some(lat)) => Some([lon, lat]),
                _ => None,
            };
            deltas.extend(feature_props_to_deltas(&obj, coords));
        }
    }
    Ok(deltas)
}

pub async fn fetch_federation_feed(feed_url: &str) -> Result<(Url, Vec<SignalCellDelta>), String> {
    let safe_url = assert_safe_federation_url(feed_url).await?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let res = client
        .get(safe_url.clone())
        .header(
            reqwest::header::ACCEPT,
            "application/geo+json, application/json, application/x-ndjson, text/plain",
        )
        .send()
        .await
        .map_err(|e| format!("Feed fetch failed: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Feed returned HTTP {}", res.status().as_u16()));
    }
    let text = res
        .text()
        .await
        .map_err(|e| format!("Feed body read failed: {e}"))?;
    let deltas = parse_federation_feed(&text)?;
    Ok((safe_url, deltas))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coerce_utc_date_clamps_future_dates_to_today() {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        assert_eq!(coerce_utc_date(Some("2034-07-06"), None), today);
        assert_eq!(coerce_utc_date(Some("2024-03-15"), None), "2024-03-15");
        let far_future_ms = (Utc::now().timestamp_millis() + 365 * 86_400_000_i64) as f64;
        assert_eq!(coerce_utc_date(None, Some(far_future_ms)), today);
    }

    #[test]
    fn period_range_resolution_and_validation() {
        assert_eq!(subtract_months_ym(2026, 12, 11), "2026-01");
        assert_eq!(subtract_months_ym(2026, 12, 35), "2024-01");
        assert_eq!(subtract_months_ym(2026, 2, 11), "2025-03");
        assert_eq!(parse_year_month(Some("2024-08")), Some("2024-08".to_string()));
        assert_eq!(parse_year_month(Some("2024-13")), None);
        assert_eq!(parse_year_month(Some("invalid")), None);

        let (f, t, tag) = resolve_period_range_at(Some("3y"), None, None, 2026, 12);
        assert_eq!(f.as_deref(), Some("2024-01"));
        assert_eq!(t, None);
        assert_eq!(tag, "2024-01..");

        let (f, t, tag) = resolve_period_range_at(Some("1y"), Some("2025-09"), Some("2024-02"), 2026, 12);
        assert_eq!(f.as_deref(), Some("2024-02"));
        assert_eq!(t.as_deref(), Some("2025-09"));
        assert_eq!(tag, "2024-02..2025-09");

        let (f, t, tag) = resolve_period_range_at(None, None, None, 2026, 12);
        assert_eq!(f, None);
        assert_eq!(t, None);
        assert_eq!(tag, "all");

        let deltas = validate_cell_deltas(&[
            SignalCellDeltaInput {
                lat_idx: 350221.0,
                lon_idx: 1357964.0,
                carrier: Some("docomo".to_string()),
                sample_count: 2.0,
                reachable_count: Some(2.0),
                offline_count: None,
                level_sum: None,
                level_count: None,
                dbm_sum: None,
                dbm_count: None,
                rtt_ms_sum: None,
                rtt_count: None,
                radio_5g_count: None,
                radio_lte_count: None,
                radio_ltem_count: Some(2.0),
                radio_3g_count: None,
                period_month: Some("2022-05".to_string()),
                last_observed_date: None,
                last_observed_at: None,
            },
            SignalCellDeltaInput {
                lat_idx: 350221.0,
                lon_idx: 1357964.0,
                carrier: Some("docomo".to_string()),
                sample_count: 1.0,
                reachable_count: Some(1.0),
                offline_count: None,
                level_sum: None,
                level_count: None,
                dbm_sum: None,
                dbm_count: None,
                rtt_ms_sum: None,
                rtt_count: None,
                radio_5g_count: None,
                radio_lte_count: None,
                radio_ltem_count: None,
                radio_3g_count: None,
                period_month: None,
                last_observed_date: Some("2025-04-12".to_string()),
                last_observed_at: None,
            },
        ]);
        assert_eq!(deltas.len(), 2);
        assert_eq!(deltas[0].period_month, "2022-05");
        assert_eq!(deltas[0].last_observed_date, "2022-05-01");
        assert_eq!(deltas[1].period_month, "2025-04");
        assert_eq!(deltas[1].last_observed_date, "2025-04-12");
    }

    #[test]
    fn aircraft_filter_drops_flights_and_preserves_shinkansen_and_everest() {
        let mk = |lat: f64, lon: f64, ts_sec: i64, alt: Option<f64>| SignalSampleInput {
            lat,
            lon,
            timestamp_ms: Some((ts_sec * 1000) as f64),
            observed_date: Some("2026-12-28".to_string()),
            carrier: Some("docomo".to_string()),
            reachable: false,
            radio: Some("lte-m".to_string()),
            dbm: None,
            level: None,
            rtt_ms: None,
            altitude_m: alt,
        };
        let t0 = 1_798_416_000i64;
        // Shinkansen ~300 km/h (0.135 deg lat ≈ 15.0 km in 180s = 83.3 m/s) -> KEEP
        let (hsr_d, hsr_acc, hsr_trim) =
            aggregate_raw_samples(&[mk(35.0, 136.0, t0, Some(50.0)), mk(35.135, 136.0, t0 + 180, Some(50.0))], 0.0, 3);
        assert_eq!(hsr_acc, 2);
        assert_eq!(hsr_trim, 0);
        assert_eq!(hsr_d.len(), 2);

        // Everest climber at 8,800m walking ~3 km/h -> KEEP
        let (ev_d, ev_acc, ev_trim) =
            aggregate_raw_samples(&[mk(27.988, 86.925, t0, Some(8_800.0)), mk(27.989, 86.925, t0 + 180, Some(8_800.0))], 0.0, 3);
        assert_eq!(ev_acc, 2);
        assert_eq!(ev_trim, 0);
        assert_eq!(ev_d.len(), 2);

        // Airplane ~720 km/h (0.324 deg lat ≈ 36.0 km in 180s = 200 m/s) -> DROP
        let (flt_d, flt_acc, flt_trim) =
            aggregate_raw_samples(&[mk(31.60, 131.73, t0, None), mk(31.924, 131.73, t0 + 180, None)], 0.0, 3);
        assert_eq!(flt_acc, 0);
        assert_eq!(flt_trim, 2);
        assert!(flt_d.is_empty());

        // High altitude 10,000m single point -> DROP
        let (alt_d, alt_acc, alt_trim) =
            aggregate_raw_samples(&[mk(35.0, 135.0, t0, Some(10_000.0))], 0.0, 3);
        assert_eq!(alt_acc, 0);
        assert_eq!(alt_trim, 1);
        assert!(alt_d.is_empty());
    }
}
