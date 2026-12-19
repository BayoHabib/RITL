use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::check_storewise_capacity;

use crate::{
    audit_applied_transfer_schedule_candidate, AppliedTransferCandidate,
    AppliedTransferScheduleCandidate, AppliedTransferScheduleError, RebuildComponent,
    RewriteArtifact, RewriteObligation, RewriteTransaction,
};

pub const TRANSFER_SCHEDULE_RESOURCE_SCHEMA: &str = "ritl.transfer.schedule.resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledStorePeak {
    pub store_id: u32,
    pub peak_bytes: u64,
    pub capacity_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferScheduleResources {
    schema: &'static str,
    id: Digest,
    schedule_candidate: Digest,
    store_peaks: Vec<ScheduledStorePeak>,
    capacity_feasible: bool,
    no_teleportation_path_count: u64,
    makespan_numerator: u64,
    makespan_denominator: u64,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl TransferScheduleResources {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn schedule_candidate(&self) -> Digest {
        self.schedule_candidate
    }
    #[must_use]
    pub fn store_peaks(&self) -> &[ScheduledStorePeak] {
        &self.store_peaks
    }
    #[must_use]
    pub const fn capacity_feasible(&self) -> bool {
        self.capacity_feasible
    }
    #[must_use]
    pub const fn no_teleportation_path_count(&self) -> u64 {
        self.no_teleportation_path_count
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
pub enum TransferScheduleResourceError {
    Applied(AppliedTransferScheduleError),
    Capacity(String),
    StaleRecord,
}

impl fmt::Display for TransferScheduleResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::Capacity(error) => write!(f, "transfer schedule capacity check failed: {error}"),
            Self::StaleRecord => write!(f, "transfer schedule resource record is not canonical"),
        }
    }
}
impl std::error::Error for TransferScheduleResourceError {}
impl From<AppliedTransferScheduleError> for TransferScheduleResourceError {
    fn from(value: AppliedTransferScheduleError) -> Self {
        Self::Applied(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_transfer_schedule_resources(
    candidate: &AppliedTransferScheduleCandidate,
    transaction: &RewriteTransaction,
    transfer_transaction: &RewriteTransaction,
    transfer: &AppliedTransferCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<TransferScheduleResources, TransferScheduleResourceError> {
    audit_applied_transfer_schedule_candidate(
        candidate,
        transaction,
        transfer_transaction,
        transfer,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    let capacity = check_storewise_capacity(
        candidate.materialization(),
        candidate.execution(),
        candidate.placed(),
        candidate.schedule(),
        candidate.residence(),
        &[],
        &[],
    )
    .map_err(|error| TransferScheduleResourceError::Capacity(error.to_string()))?;
    let store_peaks = capacity
        .profiles
        .iter()
        .map(|profile| ScheduledStorePeak {
            store_id: profile.store.0,
            peak_bytes: profile.peak.0,
            capacity_bytes: profile.capacity.0,
        })
        .collect();
    let newly_closed = BTreeSet::from([
        RewriteObligation::RebuildArtifact(RewriteArtifact::ResourceLedger),
        RewriteObligation::RebuildComponent(RebuildComponent::PeakResidence),
    ]);
    let mut closed_obligations = candidate.closed_obligations().clone();
    closed_obligations.extend(newly_closed.iter().copied());
    let open_obligations = candidate
        .open_obligations()
        .difference(&newly_closed)
        .copied()
        .collect();
    let mut record = TransferScheduleResources {
        schema: TRANSFER_SCHEDULE_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        schedule_candidate: candidate.id(),
        store_peaks,
        capacity_feasible: capacity.feasible,
        no_teleportation_path_count: candidate.residence().no_teleportation.paths.len() as u64,
        makespan_numerator: candidate.schedule().makespan.numerator(),
        makespan_denominator: candidate.schedule().makespan.denominator(),
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_transfer_schedule_resources(
    record: &TransferScheduleResources,
    candidate: &AppliedTransferScheduleCandidate,
    transaction: &RewriteTransaction,
    transfer_transaction: &RewriteTransaction,
    transfer: &AppliedTransferCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), TransferScheduleResourceError> {
    let expected = rebuild_transfer_schedule_resources(
        candidate,
        transaction,
        transfer_transaction,
        transfer,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *record != expected || record.id != fingerprint(record) {
        return Err(TransferScheduleResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_transfer_schedule_resources(record: &TransferScheduleResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRANSFER SCHEDULE RESOURCES");
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    for store in &record.store_peaks {
        let _ = writeln!(
            output,
            "store{}: peak={} bytes / capacity={} bytes",
            store.store_id, store.peak_bytes, store.capacity_bytes
        );
    }
    let _ = writeln!(output, "capacity_feasible: {}", record.capacity_feasible);
    let _ = writeln!(
        output,
        "no_teleportation_paths: {}",
        record.no_teleportation_path_count
    );
    let _ = writeln!(
        output,
        "makespan: {}/{} abstract units",
        record.makespan_numerator, record.makespan_denominator
    );
    let _ = writeln!(
        output,
        "resource_status: exact-abstract-schedule-machine-open"
    );
    output
}

fn fingerprint(record: &TransferScheduleResources) -> Digest {
    let mut bytes = CanonicalBytes::new(TRANSFER_SCHEDULE_RESOURCE_SCHEMA);
    bytes.field_digest("candidate", record.schedule_candidate);
    for (index, store) in record.store_peaks.iter().enumerate() {
        bytes.field_u64(&format!("store.{index}.id"), u64::from(store.store_id));
        bytes.field_u64(&format!("store.{index}.peak"), store.peak_bytes);
        bytes.field_u64(&format!("store.{index}.capacity"), store.capacity_bytes);
    }
    bytes.field_bool("capacity_feasible", record.capacity_feasible);
    bytes.field_u64("no_teleportation_paths", record.no_teleportation_path_count);
    bytes.field_u64("makespan_numerator", record.makespan_numerator);
    bytes.field_u64("makespan_denominator", record.makespan_denominator);
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
