use std::time::Duration;

use crate::models::dns::DnsRecord;
use crate::models::ip_discovery::IpFamily;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    Once,
    Daemon { interval: Duration },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub attempted: usize,
    pub failed: usize,
}

impl SyncReport {
    pub fn has_failures(self) -> bool {
        self.failed > 0
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            attempted: self.attempted + other.attempted,
            failed: self.failed + other.failed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncOutcome<F: IpFamily> {
    SkippedRemoteMatched,
    Created(DnsRecord<F>),
    Updated {
        previous: F::Addr,
        current: DnsRecord<F>,
    },
}
