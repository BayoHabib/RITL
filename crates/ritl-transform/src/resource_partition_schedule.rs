use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};

use crate::{
    audit_applied_partition_schedule_candidate, AppliedPartitionScheduleCandidate,
    AppliedPartitionScheduleError, AppliedPartitionTransferCandidate, FragmentStorePeak,
    RebuildComponent, RewriteArtifact, RewriteObligation, RewriteTransaction,
};

pub const PARTITION_SCHEDULE_RESOURCE_SCHEMA: &str = "ritl.partition-transfer.schedule.resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionScheduleResources {
    schema: &'static str,
    id: Digest,
    candidate: Digest,
    store_peaks: Vec<FragmentStorePeak>,
    capacity_feasible: bool,
    fragment_path_count: u64,
    timed_hop_count: u64,
    makespan: u64,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl PartitionScheduleResources {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn candidate(&self) -> Digest {
        self.candidate
    }
    #[must_use]
    pub fn store_peaks(&self) -> &[FragmentStorePeak] {
        &self.store_peaks
    }
    #[must_use]
    pub const fn capacity_feasible(&self) -> bool {
        self.capacity_feasible
    }
    #[must_use]
    pub const fn fragment_path_count(&self) -> u64 {
        self.fragment_path_count
    }
    #[must_use]
    pub const fn timed_hop_count(&self) -> u64 {
        self.timed_hop_count
    }
    #[must_use]
    pub const fn makespan(&self) -> u64 {
        self.makespan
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
pub enum PartitionScheduleResourceError {
    Applied(AppliedPartitionScheduleError),
    StaleRecord,
}
impl fmt::Display for PartitionScheduleResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::StaleRecord => write!(f, "partition schedule resource record is not canonical"),
        }
    }
}
impl std::error::Error for PartitionScheduleResourceError {}
impl From<AppliedPartitionScheduleError> for PartitionScheduleResourceError {
    fn from(value: AppliedPartitionScheduleError) -> Self {
        Self::Applied(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_partition_schedule_resources(
    candidate: &AppliedPartitionScheduleCandidate,
    transaction: &RewriteTransaction,
    partition_transaction: &RewriteTransaction,
    partition: &AppliedPartitionTransferCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<PartitionScheduleResources, PartitionScheduleResourceError> {
    audit_applied_partition_schedule_candidate(
        candidate,
        transaction,
        partition_transaction,
        partition,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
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
    let mut record = PartitionScheduleResources {
        schema: PARTITION_SCHEDULE_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        candidate: candidate.id(),
        store_peaks: candidate.store_peaks().to_vec(),
        capacity_feasible: candidate.capacity_feasible(),
        fragment_path_count: candidate.no_teleportation_paths().len() as u64,
        timed_hop_count: candidate.hop_schedule().len() as u64,
        makespan: candidate.observation_time(),
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_partition_schedule_resources(
    record: &PartitionScheduleResources,
    candidate: &AppliedPartitionScheduleCandidate,
    transaction: &RewriteTransaction,
    partition_transaction: &RewriteTransaction,
    partition: &AppliedPartitionTransferCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), PartitionScheduleResourceError> {
    let expected = rebuild_partition_schedule_resources(
        candidate,
        transaction,
        partition_transaction,
        partition,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *record != expected || record.id != fingerprint(record) {
        return Err(PartitionScheduleResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_partition_schedule_resources(record: &PartitionScheduleResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION TRANSFER SCHEDULE RESOURCES");
    let _ = writeln!(output, "timed_hops: {}", record.timed_hop_count);
    let _ = writeln!(output, "fragment_paths: {}", record.fragment_path_count);
    for peak in &record.store_peaks {
        let _ = writeln!(
            output,
            "store{}: peak={} / {} bytes",
            peak.store.0, peak.peak_bytes, peak.capacity_bytes
        );
    }
    let _ = writeln!(output, "capacity_feasible: {}", record.capacity_feasible);
    let _ = writeln!(output, "makespan: {} abstract units", record.makespan);
    let _ = writeln!(
        output,
        "resource_status: exact-fragment-schedule-machine-open"
    );
    output
}

fn fingerprint(record: &PartitionScheduleResources) -> Digest {
    let mut bytes = CanonicalBytes::new(PARTITION_SCHEDULE_RESOURCE_SCHEMA);
    bytes.field_digest("candidate", record.candidate);
    bytes.field_bool("capacity_feasible", record.capacity_feasible);
    bytes.field_u64("fragment_paths", record.fragment_path_count);
    bytes.field_u64("timed_hops", record.timed_hop_count);
    bytes.field_u64("makespan", record.makespan);
    for peak in &record.store_peaks {
        bytes.field_u64(&format!("peak.{}", peak.store.0), peak.peak_bytes);
        bytes.field_u64(&format!("capacity.{}", peak.store.0), peak.capacity_bytes);
    }
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
