use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;

use tokio::time::{self, MissedTickBehavior};

use crate::error::{DnsError, SyncError};
use crate::models::config::RecordConfig;
use crate::models::dns::RecordSpec;
use crate::models::ip_discovery::{IpFamily, Ipv4, Ipv6};
use crate::models::sync::{RunMode, SyncOutcome, SyncReport};
use crate::services::dns::DnsProvider;
use crate::services::ip_discovery::IpDiscoverer;

/// Indexed cache aligned 1:1 with `Reconciler::records`.
type FamilyCache<F> = Vec<Option<<F as IpFamily>::Addr>>;

/// Dual-stack reconciler with independent, lock-free IPv4 and IPv6 lanes.
pub struct Reconciler<D, P> {
    discoverer: D,
    provider: P,
    records: Vec<RecordConfig>,
    v4_cache: FamilyCache<Ipv4>,
    v6_cache: FamilyCache<Ipv6>,
}

impl<D, P> Reconciler<D, P>
where
    D: IpDiscoverer,
    P: DnsProvider,
{
    pub fn new(discoverer: D, provider: P, records: Vec<RecordConfig>) -> Self {
        let count = records.len();
        Self {
            discoverer,
            provider,
            records,
            v4_cache: vec![None; count],
            v6_cache: vec![None; count],
        }
    }

    /// One-shot mode surfaces `SyncError` on any failed record; daemon mode logs and continues.
    pub async fn run(mut self, mode: RunMode) -> Result<(), SyncError> {
        match mode {
            RunMode::Once => {
                tracing::info!("running reality in one-shot mode");
                let report = self.sync_once().await;
                if report.has_failures() {
                    return Err(SyncError::Incomplete {
                        failed: report.failed,
                        attempted: report.attempted,
                    });
                }
                Ok(())
            }
            RunMode::Daemon { interval } => {
                tracing::info!(
                    interval_secs = interval.as_secs(),
                    "running reality in daemon mode"
                );
                let mut ticker = time::interval(interval);
                ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

                loop {
                    tokio::select! {
                        _ = ticker.tick() => {
                            let _ = self.sync_once().await;
                        }
                        _ = tokio::signal::ctrl_c() => {
                            tracing::info!("received shutdown signal; exiting");
                            break;
                        }
                    }
                }
                Ok(())
            }
        }
    }

    pub async fn sync_once(&mut self) -> SyncReport {
        let discoverer = &self.discoverer;
        let provider = &self.provider;
        let records = &self.records;

        let (v4_report, v6_report) = tokio::join!(
            Self::sync_family::<Ipv4>(discoverer, provider, records, &mut self.v4_cache),
            Self::sync_family::<Ipv6>(discoverer, provider, records, &mut self.v6_cache),
        );
        v4_report.merge(v6_report)
    }

    async fn sync_family<F: IpFamily>(
        discoverer: &D,
        provider: &P,
        records: &[RecordConfig],
        cache: &mut [Option<F::Addr>],
    ) -> SyncReport {
        let record_type = F::RECORD_TYPE;
        let targets: Vec<(usize, &RecordConfig)> = records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.types.contains(record_type))
            .collect();

        if targets.is_empty() {
            return SyncReport::default();
        }

        let desired_addr = match discoverer.discover::<F>().await {
            Ok(addr) => {
                tracing::debug!(%record_type, ip = %addr, "discovered public IP");
                addr
            }
            Err(err) => {
                tracing::error!(%record_type, error = %err, "IP discovery failed");
                for &(_, record) in &targets {
                    tracing::warn!(
                        zone_id = %record.zone_id,
                        name = %record.name,
                        %record_type,
                        "skipping record: no discovered IP available"
                    );
                }
                return SyncReport {
                    attempted: targets.len(),
                    failed: targets.len(),
                };
            }
        };

        let provider_kind = provider.kind();
        let mut report = SyncReport {
            attempted: targets.len(),
            failed: 0,
        };
        let mut pending = Vec::new();

        for (idx, record) in targets {
            if cache[idx] == Some(desired_addr) {
                tracing::debug!(
                    provider = %provider_kind,
                    name = %record.name,
                    %record_type,
                    content = %desired_addr,
                    "IP unchanged in local cache; skipping API call"
                );
                continue;
            }

            pending.push(async move {
                let result = Self::reconcile_remote::<F>(provider, record, desired_addr).await;
                (idx, record, result)
            });
        }

        if pending.is_empty() {
            return report;
        }

        for (idx, record, result) in join_all(pending).await {
            match result {
                Ok(SyncOutcome::SkippedRemoteMatched) => {
                    cache[idx] = Some(desired_addr);
                    tracing::info!(
                        provider = %provider_kind,
                        name = %record.name,
                        %record_type,
                        content = %desired_addr,
                        "remote DNS record already matches; cache updated"
                    );
                }
                Ok(SyncOutcome::Created(created)) => {
                    cache[idx] = Some(created.addr);
                    tracing::info!(
                        provider = %provider_kind,
                        id = %created.id,
                        name = %created.name,
                        %record_type,
                        content = %created.addr,
                        "created DNS record"
                    );
                }
                Ok(SyncOutcome::Updated { previous, current }) => {
                    cache[idx] = Some(current.addr);
                    tracing::info!(
                        provider = %provider_kind,
                        id = %current.id,
                        name = %current.name,
                        %record_type,
                        %previous,
                        current = %current.addr,
                        "updated DNS record"
                    );
                }
                Err(err) => {
                    report.failed += 1;
                    tracing::error!(
                        provider = %provider_kind,
                        zone_id = %record.zone_id,
                        name = %record.name,
                        %record_type,
                        error = %err,
                        "failed to reconcile DNS record"
                    );
                }
            }
        }

        report
    }

    async fn reconcile_remote<F: IpFamily>(
        provider: &P,
        record: &RecordConfig,
        desired_addr: F::Addr,
    ) -> Result<SyncOutcome<F>, DnsError> {
        let spec = RecordSpec::<F> {
            name: &record.name,
            addr: desired_addr,
            ttl: record.ttl,
            proxied: record.proxied,
        };

        match provider
            .find_record::<F>(&record.zone_id, &record.name)
            .await?
        {
            Some(existing)
                if existing.addr == desired_addr
                    && existing.proxied == record.proxied
                    && existing.ttl == record.ttl =>
            {
                Ok(SyncOutcome::SkippedRemoteMatched)
            }
            Some(existing) => {
                let updated = provider
                    .update_record(&record.zone_id, &existing.id, &spec)
                    .await?;
                Ok(SyncOutcome::Updated {
                    previous: existing.addr,
                    current: updated,
                })
            }
            None => {
                let created = provider.create_record(&record.zone_id, &spec).await?;
                Ok(SyncOutcome::Created(created))
            }
        }
    }
}

/// Polls futures concurrently on the current task, with a stack fast path for a single future.
async fn join_all<F: Future>(mut futures: Vec<F>) -> Vec<F::Output> {
    if futures.len() == 1 {
        return vec![futures.pop().unwrap().await];
    }

    let mut pending: Vec<Option<Pin<Box<F>>>> =
        futures.into_iter().map(|f| Some(Box::pin(f))).collect();
    let mut outputs: Vec<Option<F::Output>> = (0..pending.len()).map(|_| None).collect();
    let mut remaining = pending.len();

    poll_fn(|cx| {
        for (slot, out) in pending.iter_mut().zip(outputs.iter_mut()) {
            if let Some(fut) = slot.as_mut()
                && let Poll::Ready(val) = fut.as_mut().poll(cx)
            {
                *out = Some(val);
                *slot = None;
                remaining -= 1;
            }
        }

        if remaining == 0 {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;

    outputs.into_iter().map(Option::unwrap).collect()
}
