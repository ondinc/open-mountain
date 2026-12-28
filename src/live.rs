use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use tokio::sync::broadcast;

use crate::oms::SignalCellDelta;
use crate::store::Store;

pub const LIVE_WINDOW_MINUTES: i64 = 60;
const MAX_STORED_MINUTES: i64 = 65;
const MAX_RECENT_PULSES: usize = 30;
const SNAPSHOT_RECENT_LIMIT: usize = 24;
const BROADCAST_CAPACITY: usize = 256;
const MAX_PULSES_NORMAL_BATCH: usize = 8;
const MAX_PULSES_BULK_BATCH: usize = 3;
const BULK_BATCH_THRESHOLD: usize = 500;

/// Quantize a fine grid index (SIGNAL_GRID_SCALE = 10_000, ~11m) into a coarse 0.1° (~10km) bin
/// so live telemetry never leaks an individual hiker's real-time position.
pub fn coarse_coord(idx: i32) -> (i32, f64) {
    let bin = (idx as f64 / 1000.0).floor() as i32;
    let center = ((bin as f64 + 0.5) / 10.0 * 100.0).round() / 100.0;
    (bin, center)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LivePulseEvent {
    pub ts: String,
    #[serde(rename = "tsMs")]
    pub ts_ms: i64,
    pub lat: f64,
    pub lon: f64,
    pub cells: i64,
    pub samples: i64,
    pub status: &'static str,
    pub network: &'static str,
    pub radio: &'static str,
    #[serde(rename = "sourceKind")]
    pub source_kind: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct LiveMinuteBucket {
    #[serde(rename = "minuteEpoch")]
    pub minute_epoch: i64,
    pub samples: i64,
    pub cells: i64,
    pub good: i64,
    pub weak: i64,
    pub offline: i64,
    pub smartphone: i64,
    pub ltem: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveSnapshot {
    #[serde(rename = "generatedAt")]
    pub generated_at: String,
    #[serde(rename = "windowMinutes")]
    pub window_minutes: i64,
    #[serde(rename = "samplesPerMin")]
    pub samples_per_min: f64,
    #[serde(rename = "samplesLastHour")]
    pub samples_last_hour: i64,
    #[serde(rename = "cellsLastHour")]
    pub cells_last_hour: i64,
    #[serde(rename = "connectedClients")]
    pub connected_clients: usize,
    pub buckets: Vec<LiveMinuteBucket>,
    pub recent: Vec<LivePulseEvent>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveStreamEnvelope {
    pub pulse: LivePulseEvent,
    #[serde(rename = "samplesPerMin")]
    pub samples_per_min: f64,
    #[serde(rename = "samplesLastHour")]
    pub samples_last_hour: i64,
    #[serde(rename = "cellsLastHour")]
    pub cells_last_hour: i64,
    #[serde(rename = "currentBucket")]
    pub current_bucket: LiveMinuteBucket,
}

#[derive(Default)]
struct LiveInner {
    buckets: BTreeMap<i64, LiveMinuteBucket>,
    recent: VecDeque<LivePulseEvent>,
}

#[derive(Default)]
struct RegionAgg {
    cells: i64,
    samples: i64,
    reachable: i64,
    offline: i64,
    level_sum: i64,
    level_count: i64,
    dbm_sum: i64,
    dbm_count: i64,
    radio_5g: i64,
    radio_lte: i64,
    radio_ltem: i64,
    radio_3g: i64,
}

type HydratedRegionKey = (i64, i32, i32, String);
type HydratedRegionEntry = (DateTime<Utc>, RegionAgg);

fn classify_status(
    reachable: i64,
    offline: i64,
    level_sum: i64,
    level_count: i64,
    dbm_sum: i64,
    dbm_count: i64,
) -> &'static str {
    let total = reachable + offline;
    if total == 0 {
        return "good";
    }
    let reachable_rate = reachable as f64 / total as f64;
    let avg_level = if level_count > 0 {
        Some(level_sum as f64 / level_count as f64)
    } else {
        None
    };
    let avg_dbm = if dbm_count > 0 {
        Some((dbm_sum as f64 / dbm_count as f64).round() as i64)
    } else {
        None
    };
    crate::oms::classify_status(reachable_rate, avg_dbm, avg_level, None)
}

fn classify_network(samples: i64, ltem: i64) -> &'static str {
    if ltem <= 0 {
        "smartphone"
    } else if ltem >= samples {
        "ltem"
    } else {
        "mixed"
    }
}

fn classify_radio(r5g: i64, rlte: i64, rltem: i64, r3g: i64) -> &'static str {
    let best = [
        ("5g", r5g),
        ("lte", rlte),
        ("ltem", rltem),
        ("3g", r3g),
    ]
    .into_iter()
    .max_by_key(|&(_, count)| count);
    match best {
        Some((label, count)) if count > 0 => label,
        _ => "unknown",
    }
}

fn normalize_source_kind(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "device" => "device".to_string(),
        "community" => "community".to_string(),
        _ => "app".to_string(),
    }
}

fn prune_old_buckets(buckets: &mut BTreeMap<i64, LiveMinuteBucket>, now_minute: i64) {
    let cutoff = now_minute - (MAX_STORED_MINUTES * 60);
    let keys_to_drop: Vec<i64> = buckets.range(..cutoff).map(|(k, _)| *k).collect();
    for k in keys_to_drop {
        buckets.remove(&k);
    }
}

fn compute_window_metrics(
    buckets: &BTreeMap<i64, LiveMinuteBucket>,
    now_minute: i64,
) -> (Vec<LiveMinuteBucket>, f64, i64, i64) {
    let start_minute = now_minute - ((LIVE_WINDOW_MINUTES - 1) * 60);
    let mut series = Vec::with_capacity(LIVE_WINDOW_MINUTES as usize);
    let mut samples_last_hour = 0i64;
    let mut cells_last_hour = 0i64;
    let mut samples_last_5m = 0i64;
    let five_min_start = now_minute - (4 * 60);

    for i in 0..LIVE_WINDOW_MINUTES {
        let m = start_minute + i * 60;
        let bucket = buckets.get(&m).cloned().unwrap_or(LiveMinuteBucket {
            minute_epoch: m,
            ..Default::default()
        });
        samples_last_hour += bucket.samples;
        cells_last_hour += bucket.cells;
        if m >= five_min_start {
            samples_last_5m += bucket.samples;
        }
        series.push(bucket);
    }
    let samples_per_min = ((samples_last_5m as f64 / 5.0) * 10.0).round() / 10.0;
    (series, samples_per_min, samples_last_hour, cells_last_hour)
}

#[derive(Debug, Clone)]
pub struct RecentLiveCellRow {
    pub lat_idx: i32,
    pub lon_idx: i32,
    pub sample_count: i64,
    pub reachable_count: i64,
    pub offline_count: i64,
    pub level_sum: i64,
    pub level_count: i64,
    pub radio_5g_count: i64,
    pub radio_lte_count: i64,
    pub radio_ltem_count: i64,
    pub radio_3g_count: i64,
    pub source_kind: String,
    pub updated_at: String,
}

pub struct LiveClientGuard {
    counter: Arc<AtomicUsize>,
}

impl Drop for LiveClientGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct OmsLiveHub {
    inner: RwLock<LiveInner>,
    tx: broadcast::Sender<LiveStreamEnvelope>,
    connected_clients: Arc<AtomicUsize>,
}

impl Default for OmsLiveHub {
    fn default() -> Self {
        Self::new()
    }
}

impl OmsLiveHub {
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(BROADCAST_CAPACITY);
        Self {
            inner: RwLock::new(LiveInner::default()),
            tx,
            connected_clients: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn subscribe(&self) -> (broadcast::Receiver<LiveStreamEnvelope>, LiveClientGuard) {
        self.connected_clients.fetch_add(1, Ordering::Relaxed);
        (
            self.tx.subscribe(),
            LiveClientGuard {
                counter: self.connected_clients.clone(),
            },
        )
    }

    pub fn snapshot(&self) -> LiveSnapshot {
        self.snapshot_at(Utc::now())
    }

    pub fn snapshot_at(&self, now: DateTime<Utc>) -> LiveSnapshot {
        let now_minute = now.timestamp().div_euclid(60) * 60;
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let (buckets, samples_per_min, samples_last_hour, cells_last_hour) =
            compute_window_metrics(&guard.buckets, now_minute);
        let recent = guard
            .recent
            .iter()
            .take(SNAPSHOT_RECENT_LIMIT)
            .cloned()
            .collect();
        LiveSnapshot {
            generated_at: now.to_rfc3339_opts(SecondsFormat::Millis, true),
            window_minutes: LIVE_WINDOW_MINUTES,
            samples_per_min,
            samples_last_hour,
            cells_last_hour,
            connected_clients: self.connected_clients.load(Ordering::Relaxed),
            buckets,
            recent,
        }
    }

    pub fn record_batch(&self, source_kind: &str, deltas: &[SignalCellDelta]) {
        self.record_batch_at(source_kind, deltas, Utc::now());
    }

    pub fn record_batch_at(
        &self,
        source_kind: &str,
        deltas: &[SignalCellDelta],
        now: DateTime<Utc>,
    ) {
        if deltas.is_empty() {
            return;
        }
        let kind = normalize_source_kind(source_kind);
        let now_minute = now.timestamp().div_euclid(60) * 60;
        let ts_iso = now.to_rfc3339_opts(SecondsFormat::Millis, true);
        let ts_ms = now.timestamp_millis();

        let mut regions: HashMap<(i32, i32), RegionAgg> = HashMap::new();
        let mut bucket_add = LiveMinuteBucket {
            minute_epoch: now_minute,
            ..Default::default()
        };

        for d in deltas {
            let s = d.sample_count.max(0);
            if s == 0 {
                continue;
            }
            bucket_add.samples += s;
            bucket_add.cells += 1;
            let st = classify_status(
                d.reachable_count,
                d.offline_count,
                d.level_sum,
                d.level_count,
                d.dbm_sum,
                d.dbm_count,
            );
            match st {
                "offline" => bucket_add.offline += 1,
                "weak" => bucket_add.weak += 1,
                _ => bucket_add.good += 1,
            }
            let ltem = d.radio_ltem_count.clamp(0, s);
            bucket_add.ltem += ltem;
            bucket_add.smartphone += (s - ltem).max(0);

            let (lat_bin, _) = coarse_coord(d.lat_idx);
            let (lon_bin, _) = coarse_coord(d.lon_idx);
            let reg = regions.entry((lat_bin, lon_bin)).or_default();
            reg.cells += 1;
            reg.samples += s;
            reg.reachable += d.reachable_count.max(0);
            reg.offline += d.offline_count.max(0);
            reg.level_sum += d.level_sum;
            reg.level_count += d.level_count.max(0);
            reg.dbm_sum += d.dbm_sum;
            reg.dbm_count += d.dbm_count.max(0);
            reg.radio_5g += d.radio_5g_count.max(0);
            reg.radio_lte += d.radio_lte_count.max(0);
            reg.radio_ltem += ltem;
            reg.radio_3g += d.radio_3g_count.max(0);
        }

        if bucket_add.cells == 0 {
            return;
        }

        let max_pulses = if deltas.len() > BULK_BATCH_THRESHOLD {
            MAX_PULSES_BULK_BATCH
        } else {
            MAX_PULSES_NORMAL_BATCH
        };

        let mut sorted_regions: Vec<((i32, i32), RegionAgg)> = regions.into_iter().collect();
        sorted_regions.sort_by(|a, b| b.1.samples.cmp(&a.1.samples).then_with(|| b.1.cells.cmp(&a.1.cells)));
        sorted_regions.truncate(max_pulses);

        let pulses: Vec<LivePulseEvent> = sorted_regions
            .into_iter()
            .map(|((lat_bin, lon_bin), r)| {
                let lat = ((lat_bin as f64 + 0.5) / 10.0 * 100.0).round() / 100.0;
                let lon = ((lon_bin as f64 + 0.5) / 10.0 * 100.0).round() / 100.0;
                LivePulseEvent {
                    ts: ts_iso.clone(),
                    ts_ms,
                    lat,
                    lon,
                    cells: r.cells,
                    samples: r.samples,
                    status: classify_status(r.reachable, r.offline, r.level_sum, r.level_count, r.dbm_sum, r.dbm_count),
                    network: classify_network(r.samples, r.radio_ltem),
                    radio: classify_radio(r.radio_5g, r.radio_lte, r.radio_ltem, r.radio_3g),
                    source_kind: kind.clone(),
                }
            })
            .collect();

        let (current_bucket, samples_per_min, samples_last_hour, cells_last_hour) = {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            let entry = guard
                .buckets
                .entry(now_minute)
                .or_insert_with(|| LiveMinuteBucket {
                    minute_epoch: now_minute,
                    ..Default::default()
                });
            entry.samples += bucket_add.samples;
            entry.cells += bucket_add.cells;
            entry.good += bucket_add.good;
            entry.weak += bucket_add.weak;
            entry.offline += bucket_add.offline;
            entry.smartphone += bucket_add.smartphone;
            entry.ltem += bucket_add.ltem;
            let current = entry.clone();
            prune_old_buckets(&mut guard.buckets, now_minute);

            for p in &pulses {
                guard.recent.push_front(p.clone());
            }
            while guard.recent.len() > MAX_RECENT_PULSES {
                guard.recent.pop_back();
            }

            let (_, spm, sh, ch) = compute_window_metrics(&guard.buckets, now_minute);
            (current, spm, sh, ch)
        };

        for pulse in pulses {
            let _ = self.tx.send(LiveStreamEnvelope {
                pulse,
                samples_per_min,
                samples_last_hour,
                cells_last_hour,
                current_bucket: current_bucket.clone(),
            });
        }
    }

    pub async fn hydrate_from_store(&self, store: &Store) {
        let now = Utc::now();
        let current_ym = now.format("%Y-%m").to_string();
        let since = now - chrono::Duration::minutes(LIVE_WINDOW_MINUTES);
        let since_iso = since.to_rfc3339_opts(SecondsFormat::Millis, true);

        let rows = match store.recent_live_cells(&current_ym, &since_iso, 5000).await {
            Ok(r) => r,
            Err(err) => {
                tracing::warn!(%err, "failed to hydrate live telemetry window from store");
                return;
            }
        };
        if rows.is_empty() {
            return;
        }

        let now_minute = now.timestamp().div_euclid(60) * 60;
        let mut buckets: BTreeMap<i64, LiveMinuteBucket> = BTreeMap::new();
        let mut recent_regions: HashMap<HydratedRegionKey, HydratedRegionEntry> = HashMap::new();

        for row in rows {
            let Ok(dt) = DateTime::parse_from_rfc3339(&row.updated_at).map(|d| d.with_timezone(&Utc))
            else {
                continue;
            };
            let s = row.sample_count.max(0);
            if s == 0 {
                continue;
            }
            let min_epoch = dt.timestamp().div_euclid(60) * 60;
            if min_epoch < now_minute - ((LIVE_WINDOW_MINUTES - 1) * 60) || min_epoch > now_minute {
                continue;
            }

            let entry = buckets.entry(min_epoch).or_insert_with(|| LiveMinuteBucket {
                minute_epoch: min_epoch,
                ..Default::default()
            });
            entry.samples += s;
            entry.cells += 1;
            match classify_status(
                row.reachable_count,
                row.offline_count,
                row.level_sum,
                row.level_count,
                0,
                0,
            ) {
                "offline" => entry.offline += 1,
                "weak" => entry.weak += 1,
                _ => entry.good += 1,
            }
            let ltem = row.radio_ltem_count.clamp(0, s);
            entry.ltem += ltem;
            entry.smartphone += (s - ltem).max(0);

            let (lat_bin, _) = coarse_coord(row.lat_idx);
            let (lon_bin, _) = coarse_coord(row.lon_idx);
            let kind = normalize_source_kind(&row.source_kind);
            let rkey = (min_epoch, lat_bin, lon_bin, kind);
            let reg = recent_regions.entry(rkey).or_insert((dt, RegionAgg::default()));
            if dt > reg.0 {
                reg.0 = dt;
            }
            reg.1.cells += 1;
            reg.1.samples += s;
            reg.1.reachable += row.reachable_count.max(0);
            reg.1.offline += row.offline_count.max(0);
            reg.1.level_sum += row.level_sum;
            reg.1.level_count += row.level_count.max(0);
            reg.1.radio_5g += row.radio_5g_count.max(0);
            reg.1.radio_lte += row.radio_lte_count.max(0);
            reg.1.radio_ltem += ltem;
            reg.1.radio_3g += row.radio_3g_count.max(0);
        }

        let mut pulse_items: Vec<(HydratedRegionKey, DateTime<Utc>, RegionAgg)> = recent_regions
            .into_iter()
            .map(|(k, (dt, agg))| (k, dt, agg))
            .collect();
        pulse_items.sort_by_key(|a| std::cmp::Reverse(a.1));
        pulse_items.truncate(16);

        let hydrated_pulses: Vec<LivePulseEvent> = pulse_items
            .into_iter()
            .map(|((_, lat_bin, lon_bin, kind), dt, r)| LivePulseEvent {
                ts: dt.to_rfc3339_opts(SecondsFormat::Millis, true),
                ts_ms: dt.timestamp_millis(),
                lat: ((lat_bin as f64 + 0.5) / 10.0 * 100.0).round() / 100.0,
                lon: ((lon_bin as f64 + 0.5) / 10.0 * 100.0).round() / 100.0,
                cells: r.cells,
                samples: r.samples,
                status: classify_status(r.reachable, r.offline, r.level_sum, r.level_count, r.dbm_sum, r.dbm_count),
                network: classify_network(r.samples, r.radio_ltem),
                radio: classify_radio(r.radio_5g, r.radio_lte, r.radio_ltem, r.radio_3g),
                source_kind: kind,
            })
            .collect();

        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        for (min_epoch, b) in buckets {
            guard.buckets.entry(min_epoch).or_insert(b);
        }
        prune_old_buckets(&mut guard.buckets, now_minute);
        if guard.recent.is_empty() {
            for p in hydrated_pulses {
                guard.recent.push_back(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample_delta(lat_idx: i32, lon_idx: i32, samples: i64, ltem: i64) -> SignalCellDelta {
        SignalCellDelta {
            lat_idx,
            lon_idx,
            carrier: "unknown".to_string(),
            period_month: "2026-12".to_string(),
            sample_count: samples,
            reachable_count: samples,
            offline_count: 0,
            level_sum: samples * 4,
            level_count: samples,
            dbm_sum: 0,
            dbm_count: 0,
            rtt_ms_sum: 0,
            rtt_count: 0,
            radio_5g_count: 0,
            radio_lte_count: (samples - ltem).max(0),
            radio_ltem_count: ltem,
            radio_3g_count: 0,
            last_observed_date: "2026-12-28".to_string(),
        }
    }

    #[test]
    fn coarse_coord_blurs_to_tenth_degree_center() {
        let (b1, c1) = coarse_coord(350_221);
        let (b2, c2) = coarse_coord(350_999);
        assert_eq!(b1, 350);
        assert_eq!(b2, 350);
        assert!((c1 - 35.05).abs() < 1e-6);
        assert!((c2 - 35.05).abs() < 1e-6);

        let (bn, cn) = coarse_coord(-338_500);
        assert_eq!(bn, -339);
        assert!((cn - -33.85).abs() < 1e-6);
    }

    #[test]
    fn snapshot_aligns_60_buckets_and_computes_rate() {
        let hub = OmsLiveHub::new();
        let t0 = Utc.with_ymd_and_hms(2026, 12, 28, 5, 30, 15).unwrap();
        hub.record_batch_at(
            "device",
            &[sample_delta(350_221, 1_357_964, 10, 10)],
            t0 - chrono::Duration::minutes(2),
        );
        hub.record_batch_at("app", &[sample_delta(351_111, 1_358_111, 5, 0)], t0);

        let snap = hub.snapshot_at(t0);
        assert_eq!(snap.buckets.len(), 60);
        assert_eq!(snap.samples_last_hour, 15);
        assert_eq!(snap.cells_last_hour, 2);
        assert!((snap.samples_per_min - 3.0).abs() < 1e-6);
        assert_eq!(snap.recent.len(), 2);
        assert_eq!(snap.recent[0].lat, 35.15);
        assert_eq!(snap.recent[0].lon, 135.85);
        assert_eq!(snap.recent[0].network, "smartphone");
        assert_eq!(snap.recent[1].network, "ltem");
    }

    #[test]
    fn bulk_batch_caps_emitted_pulses_to_three() {
        let hub = OmsLiveHub::new();
        let (mut rx, _guard) = hub.subscribe();
        let deltas: Vec<SignalCellDelta> = (0..600)
            .map(|i| sample_delta(300_000 + i * 1000, 1_300_000 + i * 1000, i as i64 + 1, 0))
            .collect();
        hub.record_batch("device", &deltas);

        let mut received = 0;
        while rx.try_recv().is_ok() {
            received += 1;
        }
        assert_eq!(received, 3);
    }

    #[test]
    fn classify_status_matches_oms_map_thresholds() {
        assert_eq!(classify_status(1, 0, 2, 1, -90, 1), "good");
        assert_eq!(classify_status(1, 0, 1, 1, -97, 1), "weak");
        assert_eq!(classify_status(1, 0, 3, 1, -110, 1), "weak");
        assert_eq!(classify_status(0, 1, 0, 0, 0, 0), "offline");
    }
}
