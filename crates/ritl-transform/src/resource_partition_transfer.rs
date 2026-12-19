use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};

use crate::{
    audit_applied_partition_transfer_candidate, AppliedPartitionTransferCandidate,
    AppliedPartitionTransferError, AppliedPlacementCandidate, RebuildComponent, RewriteArtifact,
    RewriteObligation, RewriteTransaction,
};

pub const PARTITION_TRANSFER_RESOURCE_SCHEMA: &str =
    "ritl.partition-transfer.machine-open-resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionStoreResource {
    pub store_id: u32,
    pub store_name: String,
    pub capacity_bytes: u64,
    pub placed_peak_bytes: u64,
    pub tail_slack_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionLinkResource {
    pub link_id: u32,
    pub link_name: String,
    pub payload_bytes: u64,
    pub message_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionTransferMachineOpenResources {
    schema: &'static str,
    id: Digest,
    candidate: Digest,
    stores: Vec<PartitionStoreResource>,
    links: Vec<PartitionLinkResource>,
    partition_count: u64,
    hop_count: u64,
    transfer_event_count: u64,
    total_network_payload_bytes: u64,
    complete_partition_transaction_bytes: u64,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl PartitionTransferMachineOpenResources {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn candidate(&self) -> Digest {
        self.candidate
    }
    #[must_use]
    pub fn stores(&self) -> &[PartitionStoreResource] {
        &self.stores
    }
    #[must_use]
    pub fn links(&self) -> &[PartitionLinkResource] {
        &self.links
    }
    #[must_use]
    pub const fn partition_count(&self) -> u64 {
        self.partition_count
    }
    #[must_use]
    pub const fn hop_count(&self) -> u64 {
        self.hop_count
    }
    #[must_use]
    pub const fn transfer_event_count(&self) -> u64 {
        self.transfer_event_count
    }
    #[must_use]
    pub const fn total_network_payload_bytes(&self) -> u64 {
        self.total_network_payload_bytes
    }
    #[must_use]
    pub const fn complete_partition_transaction_bytes(&self) -> u64 {
        self.complete_partition_transaction_bytes
    }
    #[must_use]
    pub const fn closed_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.closed_obligations
    }
    #[must_use]
    pub const fn open_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.open_obligations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartitionTransferResourceError {
    Applied(AppliedPartitionTransferError),
    CapacityUnderflow,
    ArithmeticOverflow,
    MalformedPath,
    StaleRecord,
}

impl fmt::Display for PartitionTransferResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::CapacityUnderflow => write!(f, "partition placement exceeds store capacity"),
            Self::ArithmeticOverflow => write!(f, "partition resource arithmetic overflow"),
            Self::MalformedPath => write!(f, "partition path is not a complete directed path"),
            Self::StaleRecord => write!(f, "partition resource record is not canonical"),
        }
    }
}

impl std::error::Error for PartitionTransferResourceError {}
impl From<AppliedPartitionTransferError> for PartitionTransferResourceError {
    fn from(value: AppliedPartitionTransferError) -> Self {
        Self::Applied(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_partition_transfer_machine_open_resources(
    candidate: &AppliedPartitionTransferCandidate,
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<PartitionTransferMachineOpenResources, PartitionTransferResourceError> {
    audit_applied_partition_transfer_candidate(
        candidate,
        transaction,
        placement_transaction,
        placement,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if candidate.hierarchy().links.len() < 2
        || candidate.hierarchy().stores.len() != candidate.hierarchy().links.len() + 1
        || candidate
            .hierarchy()
            .links
            .iter()
            .enumerate()
            .any(|(index, link)| {
                link.source.0 as usize != index || link.destination.0 as usize != index + 1
            })
    {
        return Err(PartitionTransferResourceError::MalformedPath);
    }
    let source = candidate.source_placement().placement();
    let make_store = |placement: &crate::PhysicalStorePlacement|
     -> Result<PartitionStoreResource, PartitionTransferResourceError> {
        Ok(PartitionStoreResource {
            store_id: placement.store_id,
            store_name: placement.store_name.clone(),
            capacity_bytes: placement.capacity_bytes,
            placed_peak_bytes: placement.footprint_bytes,
            tail_slack_bytes: placement
                .capacity_bytes
                .checked_sub(placement.end_bytes)
                .ok_or(PartitionTransferResourceError::CapacityUnderflow)?,
        })
    };
    let mut stores = Vec::with_capacity(candidate.hierarchy().stores.len());
    stores.push(make_store(source)?);
    for placement in candidate.path_placements() {
        stores.push(make_store(placement)?);
    }
    let partition_count = u64::try_from(candidate.partitions().len())
        .map_err(|_| PartitionTransferResourceError::ArithmeticOverflow)?;
    let mut links = Vec::with_capacity(candidate.hierarchy().links.len());
    for link in &candidate.hierarchy().links {
        let events = candidate
            .hop_events()
            .iter()
            .filter(|event| event.link == link.id)
            .collect::<Vec<_>>();
        if events.len() != candidate.partitions().len() {
            return Err(PartitionTransferResourceError::MalformedPath);
        }
        let payload_bytes = events.iter().try_fold(0_u64, |sum, event| {
            sum.checked_add(event.payload_bytes)
                .ok_or(PartitionTransferResourceError::ArithmeticOverflow)
        })?;
        links.push(PartitionLinkResource {
            link_id: link.id.0,
            link_name: link.name.clone(),
            payload_bytes,
            message_count: u64::try_from(events.len())
                .map_err(|_| PartitionTransferResourceError::ArithmeticOverflow)?,
        });
    }
    let total_network_payload_bytes = links.iter().try_fold(0_u64, |sum, link| {
        sum.checked_add(link.payload_bytes)
            .ok_or(PartitionTransferResourceError::ArithmeticOverflow)
    })?;
    let transfer_event_count = u64::try_from(candidate.hop_events().len())
        .map_err(|_| PartitionTransferResourceError::ArithmeticOverflow)?;
    let transaction_bytes = candidate
        .partitions()
        .first()
        .ok_or(PartitionTransferResourceError::MalformedPath)?
        .byte_count;
    let newly_closed = BTreeSet::from([
        RewriteObligation::RebuildArtifact(RewriteArtifact::ResourceLedger),
        RewriteObligation::RebuildComponent(RebuildComponent::PerStorePeak),
        RewriteObligation::RebuildComponent(RebuildComponent::PerLinkPayload),
        RewriteObligation::RebuildComponent(RebuildComponent::TransactionGranularity),
    ]);
    let mut closed_obligations = candidate.closed_obligations().clone();
    closed_obligations.extend(newly_closed.iter().copied());
    let open_obligations = candidate
        .open_obligations()
        .difference(&newly_closed)
        .copied()
        .collect();
    let mut record = PartitionTransferMachineOpenResources {
        schema: PARTITION_TRANSFER_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        candidate: candidate.id(),
        stores,
        links,
        partition_count,
        hop_count: u64::try_from(candidate.hierarchy().links.len())
            .map_err(|_| PartitionTransferResourceError::ArithmeticOverflow)?,
        transfer_event_count,
        total_network_payload_bytes,
        complete_partition_transaction_bytes: transaction_bytes,
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_partition_transfer_machine_open_resources(
    record: &PartitionTransferMachineOpenResources,
    candidate: &AppliedPartitionTransferCandidate,
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), PartitionTransferResourceError> {
    let expected = rebuild_partition_transfer_machine_open_resources(
        candidate,
        transaction,
        placement_transaction,
        placement,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *record != expected || record.id != fingerprint(record) {
        return Err(PartitionTransferResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_partition_transfer_machine_open_resources(
    record: &PartitionTransferMachineOpenResources,
) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION TRANSFER MACHINE-OPEN RESOURCES");
    let _ = writeln!(output, "partitions: {}", record.partition_count);
    let _ = writeln!(output, "path_hops: {}", record.hop_count);
    for link in &record.links {
        let _ = writeln!(
            output,
            "{}: payload={} bytes, messages={}",
            link.link_name, link.payload_bytes, link.message_count
        );
    }
    let _ = writeln!(
        output,
        "total_network_payload: {} bytes",
        record.total_network_payload_bytes
    );
    let _ = writeln!(output, "transfer_events: {}", record.transfer_event_count);
    let _ = writeln!(
        output,
        "transaction_granularity: partition / {} bytes",
        record.complete_partition_transaction_bytes
    );
    let _ = writeln!(output, "timing_and_replica_legality: open");
    output
}

fn fingerprint(record: &PartitionTransferMachineOpenResources) -> Digest {
    let mut bytes = CanonicalBytes::new(PARTITION_TRANSFER_RESOURCE_SCHEMA);
    bytes.field_digest("candidate", record.candidate);
    bytes.field_u64("partition_count", record.partition_count);
    bytes.field_u64("hop_count", record.hop_count);
    bytes.field_u64("event_count", record.transfer_event_count);
    bytes.field_u64("network_payload", record.total_network_payload_bytes);
    bytes.field_u64(
        "transaction_bytes",
        record.complete_partition_transaction_bytes,
    );
    for (index, store) in record.stores.iter().enumerate() {
        bytes.field_u64(&format!("store.{index}.id"), u64::from(store.store_id));
        bytes.field_u64(&format!("store.{index}.capacity"), store.capacity_bytes);
        bytes.field_u64(&format!("store.{index}.peak"), store.placed_peak_bytes);
        bytes.field_u64(&format!("store.{index}.slack"), store.tail_slack_bytes);
    }
    for (index, link) in record.links.iter().enumerate() {
        bytes.field_u64(&format!("link.{index}.id"), u64::from(link.link_id));
        bytes.field_u64(&format!("link.{index}.payload"), link.payload_bytes);
        bytes.field_u64(&format!("link.{index}.messages"), link.message_count);
    }
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
