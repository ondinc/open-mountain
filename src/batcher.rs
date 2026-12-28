use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};

use crate::cache::SnapshotCache;
use crate::live::OmsLiveHub;
use crate::omb::{OmbIngestResult, ValidatedOmbSighting};
use crate::oms::SignalCellDelta;
use crate::store::Store;

type CellBucketKey = (i32, i32, String, String);

struct OmsWriteJob {
    source_id: String,
    source_kind: String,
    deltas: Vec<SignalCellDelta>,
    reply: oneshot::Sender<Result<usize, String>>,
}

#[derive(Clone)]
pub struct OmsWriteBatcher {
    tx: mpsc::Sender<OmsWriteJob>,
}

impl OmsWriteBatcher {
    pub fn spawn(
        store: Store,
        cache: SnapshotCache,
        live_hub: Arc<OmsLiveHub>,
        large_dataset: Arc<AtomicBool>,
    ) -> Self {
        let (tx, mut rx) = mpsc::channel::<OmsWriteJob>(4096);
        tokio::spawn(async move {
            let mut last_invalidated: Option<Instant> = None;
            while let Some(first) = rx.recv().await {
                let mut jobs = vec![first];
                let mut total_deltas = jobs[0].deltas.len();
                while jobs.len() < 256 && total_deltas < 20_000 {
                    match rx.try_recv() {
                        Ok(next) => {
                            total_deltas += next.deltas.len();
                            jobs.push(next);
                        }
                        Err(_) => break,
                    }
                }

                // Coalesce duplicate (source_id, lat_idx, lon_idx, carrier, period_month) deltas across concurrent requests.
                let mut by_source: HashMap<String, (String, HashMap<CellBucketKey, SignalCellDelta>)> =
                    HashMap::new();
                let mut reply_counts: Vec<usize> = Vec::with_capacity(jobs.len());
                for job in &jobs {
                    reply_counts.push(job.deltas.len());
                    let (_, map) = by_source
                        .entry(job.source_id.clone())
                        .or_insert_with(|| (job.source_kind.clone(), HashMap::new()));
                    for d in &job.deltas {
                        let key = (d.lat_idx, d.lon_idx, d.carrier.clone(), d.period_month.clone());
                        map.entry(key)
                            .and_modify(|existing| existing.merge_from(d))
                            .or_insert_with(|| d.clone());
                    }
                }

                let mut flush_err: Option<String> = None;
                let mut any_written = false;
                let mut has_community = false;
                for (source_id, (source_kind, delta_map)) in by_source {
                    let merged: Vec<SignalCellDelta> = delta_map.into_values().collect();
                    if merged.is_empty() {
                        continue;
                    }
                    let is_community = source_kind == "community";
                    match store.upsert_cell_deltas(&source_id, &merged).await {
                        Ok(_) => {
                            any_written = true;
                            if is_community {
                                has_community = true;
                            }
                            live_hub.record_batch(&source_kind, &merged);
                        }
                        Err(err) => {
                            flush_err = Some(err.to_string());
                            break;
                        }
                    }
                }

                if any_written {
                    let is_large = large_dataset.load(Ordering::Acquire);
                    let cooldown_elapsed =
                        last_invalidated.is_none_or(|t| t.elapsed() >= Duration::from_secs(60));
                    if !is_large || has_community || cooldown_elapsed {
                        cache.invalidate_all();
                        last_invalidated = Some(Instant::now());
                    }
                }

                for (job, count) in jobs.into_iter().zip(reply_counts) {
                    let res = match &flush_err {
                        Some(err) => Err(err.clone()),
                        None => Ok(count),
                    };
                    let _ = job.reply.send(res);
                }
            }
        });

        Self { tx }
    }

    pub async fn submit(
        &self,
        source_id: String,
        source_kind: String,
        deltas: Vec<SignalCellDelta>,
    ) -> Result<usize, String> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(OmsWriteJob {
                source_id,
                source_kind,
                deltas,
                reply: reply_tx,
            })
            .await
            .map_err(|_| "OMS write batcher closed".to_string())?;
        reply_rx
            .await
            .map_err(|_| "OMS write batcher dropped reply".to_string())?
    }
}

struct OmbWriteJob {
    items: Vec<ValidatedOmbSighting>,
    pre_rejected: usize,
    pre_reasons: Vec<String>,
    reply: oneshot::Sender<Result<OmbIngestResult, String>>,
}

#[derive(Clone)]
pub struct OmbWriteBatcher {
    tx: mpsc::Sender<OmbWriteJob>,
}

impl OmbWriteBatcher {
    pub fn spawn(store: Store) -> Self {
        let (tx, mut rx) = mpsc::channel::<OmbWriteJob>(4096);
        tokio::spawn(async move {
            while let Some(first) = rx.recv().await {
                let mut jobs = vec![first];
                let mut total_items = jobs[0].items.len();
                while jobs.len() < 256 && total_items < 2_000 {
                    match rx.try_recv() {
                        Ok(next) => {
                            total_items += next.items.len();
                            jobs.push(next);
                        }
                        Err(_) => break,
                    }
                }

                let mut combined = Vec::with_capacity(total_items);
                let mut ranges = Vec::with_capacity(jobs.len());
                for job in &jobs {
                    let start = combined.len();
                    combined.extend(job.items.iter().cloned());
                    ranges.push((start, combined.len()));
                }

                let inserted = store.insert_omb_sightings_batch(&combined).await;
                match inserted {
                    Ok(flags) => {
                        for (job, (start, end)) in jobs.into_iter().zip(ranges) {
                            let mut accepted = 0usize;
                            let mut deduped = 0usize;
                            for was_inserted in &flags[start..end] {
                                if *was_inserted {
                                    accepted += 1;
                                } else {
                                    deduped += 1;
                                }
                            }
                            let _ = job.reply.send(Ok(OmbIngestResult {
                                accepted,
                                deduped,
                                rejected: job.pre_rejected,
                                reasons: job.pre_reasons,
                            }));
                        }
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        for job in jobs {
                            let _ = job.reply.send(Err(msg.clone()));
                        }
                    }
                }
            }
        });
        Self { tx }
    }

    pub async fn submit(
        &self,
        items: Vec<ValidatedOmbSighting>,
        pre_rejected: usize,
        pre_reasons: Vec<String>,
    ) -> Result<OmbIngestResult, String> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(OmbWriteJob {
                items,
                pre_rejected,
                pre_reasons,
                reply: reply_tx,
            })
            .await
            .map_err(|_| "OMB write batcher closed".to_string())?;
        reply_rx
            .await
            .map_err(|_| "OMB write batcher dropped reply".to_string())?
    }
}
