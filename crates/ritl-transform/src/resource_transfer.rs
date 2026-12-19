use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};

use crate::{
    audit_applied_transfer_candidate, AppliedPlacementCandidate, AppliedTransferCandidate,
    AppliedTransferError, RebuildComponent, RewriteArtifact, RewriteObligation, RewriteTransaction,
};

pub const TRANSFER_RESOURCE_SCHEMA: &str = "ritl.transfer.machine-open-resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferStoreResource {
    pub store_id: u32,
    pub store_name: String,
    pub capacity_bytes: u64,
    pub placed_peak_bytes: u64,
    pub tail_slack_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferMachineOpenResources {
    schema: &'static str,
    id: Digest,
    transfer_candidate: Digest,
    stores: Vec<TransferStoreResource>,
    link_name: String,
    link_payload_bytes: u64,
    link_message_count: u64,
    transfer_event_count: u64,
    complete_object_transaction_bytes: u64,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl TransferMachineOpenResources {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn transfer_candidate(&self) -> Digest {
        self.transfer_candidate
    }
    #[must_use]
    pub fn stores(&self) -> &[TransferStoreResource] {
        &self.stores
    }
    #[must_use]
    pub fn link_name(&self) -> &str {
        &self.link_name
    }
    #[must_use]
    pub const fn link_payload_bytes(&self) -> u64 {
        self.link_payload_bytes
    }
    #[must_use]
    pub const fn link_message_count(&self) -> u64 {
        self.link_message_count
    }
    #[must_use]
    pub const fn transfer_event_count(&self) -> u64 {
        self.transfer_event_count
    }
    #[must_use]
    pub const fn complete_object_transaction_bytes(&self) -> u64 {
        self.complete_object_transaction_bytes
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
pub enum TransferResourceError {
    Applied(AppliedTransferError),
    CapacityUnderflow,
    MalformedHierarchy,
    StaleRecord,
}

impl fmt::Display for TransferResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::CapacityUnderflow => write!(f, "transfer placement exceeds store capacity"),
            Self::MalformedHierarchy => write!(f, "transfer candidate hierarchy is incomplete"),
            Self::StaleRecord => write!(f, "transfer resource record is not canonical"),
        }
    }
}

impl std::error::Error for TransferResourceError {}
impl From<AppliedTransferError> for TransferResourceError {
    fn from(value: AppliedTransferError) -> Self {
        Self::Applied(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_transfer_machine_open_resources(
    candidate: &AppliedTransferCandidate,
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<TransferMachineOpenResources, TransferResourceError> {
    audit_applied_transfer_candidate(
        candidate,
        transaction,
        placement_transaction,
        placement,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    let source = candidate.source_placement().placement();
    let destination = candidate.destination();
    let source_slack = source
        .capacity_bytes
        .checked_sub(source.end_bytes)
        .ok_or(TransferResourceError::CapacityUnderflow)?;
    let destination_slack = destination
        .capacity_bytes
        .checked_sub(destination.end_bytes)
        .ok_or(TransferResourceError::CapacityUnderflow)?;
    let link = candidate
        .hierarchy()
        .links
        .first()
        .filter(|_| candidate.hierarchy().links.len() == 1)
        .ok_or(TransferResourceError::MalformedHierarchy)?;
    let stores = vec![
        TransferStoreResource {
            store_id: source.store_id,
            store_name: source.store_name.clone(),
            capacity_bytes: source.capacity_bytes,
            placed_peak_bytes: source.footprint_bytes,
            tail_slack_bytes: source_slack,
        },
        TransferStoreResource {
            store_id: destination.store_id,
            store_name: destination.store_name.clone(),
            capacity_bytes: destination.capacity_bytes,
            placed_peak_bytes: destination.footprint_bytes,
            tail_slack_bytes: destination_slack,
        },
    ];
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
    let mut record = TransferMachineOpenResources {
        schema: TRANSFER_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        transfer_candidate: candidate.id(),
        stores,
        link_name: link.name.clone(),
        link_payload_bytes: destination.footprint_bytes,
        link_message_count: 1,
        transfer_event_count: 1,
        complete_object_transaction_bytes: destination.footprint_bytes,
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_transfer_machine_open_resources(
    record: &TransferMachineOpenResources,
    candidate: &AppliedTransferCandidate,
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), TransferResourceError> {
    let expected = rebuild_transfer_machine_open_resources(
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
        return Err(TransferResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_transfer_machine_open_resources(record: &TransferMachineOpenResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRANSFER MACHINE-OPEN RESOURCES");
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    let _ = writeln!(output, "transfer_candidate: {}", record.transfer_candidate);
    for store in &record.stores {
        let _ = writeln!(
            output,
            "store {}: peak={} bytes, capacity={} bytes, tail_slack={} bytes",
            store.store_name, store.placed_peak_bytes, store.capacity_bytes, store.tail_slack_bytes
        );
    }
    let _ = writeln!(
        output,
        "link {}: payload={} bytes, messages={}",
        record.link_name, record.link_payload_bytes, record.link_message_count
    );
    let _ = writeln!(output, "transfer_events: {}", record.transfer_event_count);
    let _ = writeln!(
        output,
        "transaction_granularity: complete-object / {} bytes",
        record.complete_object_transaction_bytes
    );
    let _ = writeln!(output, "link_timing_status: open");
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        record.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", record.open_obligations);
    let _ = writeln!(output, "resource_status: explicit-movement-machine-open");
    output
}

fn fingerprint(record: &TransferMachineOpenResources) -> Digest {
    let mut bytes = CanonicalBytes::new(TRANSFER_RESOURCE_SCHEMA);
    bytes.field_digest("candidate", record.transfer_candidate);
    for (index, store) in record.stores.iter().enumerate() {
        bytes.field_u64(&format!("store.{index}.id"), u64::from(store.store_id));
        bytes.field_str(&format!("store.{index}.name"), &store.store_name);
        bytes.field_u64(&format!("store.{index}.capacity"), store.capacity_bytes);
        bytes.field_u64(&format!("store.{index}.peak"), store.placed_peak_bytes);
        bytes.field_u64(&format!("store.{index}.slack"), store.tail_slack_bytes);
    }
    bytes.field_str("link", &record.link_name);
    bytes.field_u64("payload", record.link_payload_bytes);
    bytes.field_u64("messages", record.link_message_count);
    bytes.field_u64("events", record.transfer_event_count);
    bytes.field_u64(
        "transaction_bytes",
        record.complete_object_transaction_bytes,
    );
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
