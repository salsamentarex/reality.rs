use std::future::Future;

use crate::error::DnsError;
use crate::models::dns::{DnsRecord, DomainName, RecordId, RecordSpec, ZoneId};
use crate::models::ip_discovery::IpFamily;
use crate::plugins::ProviderKind;

pub trait DnsProvider: Send + Sync {
    fn kind(&self) -> ProviderKind;

    fn find_record<F: IpFamily>(
        &self,
        zone_id: &ZoneId,
        name: &DomainName,
    ) -> impl Future<Output = Result<Option<DnsRecord<F>>, DnsError>> + Send;

    fn create_record<F: IpFamily>(
        &self,
        zone_id: &ZoneId,
        spec: &RecordSpec<'_, F>,
    ) -> impl Future<Output = Result<DnsRecord<F>, DnsError>> + Send;

    fn update_record<F: IpFamily>(
        &self,
        zone_id: &ZoneId,
        record_id: &RecordId,
        spec: &RecordSpec<'_, F>,
    ) -> impl Future<Output = Result<DnsRecord<F>, DnsError>> + Send;
}
