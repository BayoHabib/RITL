use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};

use crate::{
    audit_applied_partition_service_candidate, AppliedPartitionScheduleCandidate,
    AppliedPartitionServiceCandidate, AppliedPartitionServiceError, ModeledFragmentStorePeak,
    RebuildComponent, RewriteArtifact, RewriteObligation, RewriteTransaction,
};

pub const PARTITION_SERVICE_RESOURCE_SCHEMA: &str = "ritl.partition-transfer.service.resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionServiceResources {
    id: Digest,
    candidate: Digest,
    modeled_makespan: String,
    hop_durations: Vec<String>,
    store_peaks: Vec<ModeledFragmentStorePeak>,
    modeled_capacity_feasible: Option<bool>,
    evidence_source: &'static str,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl PartitionServiceResources {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn candidate(&self) -> Digest {
        self.candidate
    }
    #[must_use]
    pub fn modeled_makespan(&self) -> &str {
        &self.modeled_makespan
    }
    #[must_use]
    pub fn hop_durations(&self) -> &[String] {
        &self.hop_durations
    }
    #[must_use]
    pub fn store_peaks(&self) -> &[ModeledFragmentStorePeak] {
        &self.store_peaks
    }
    #[must_use]
    pub const fn modeled_capacity_feasible(&self) -> Option<bool> {
        self.modeled_capacity_feasible
    }
    #[must_use]
    pub const fn evidence_source(&self) -> &'static str {
        self.evidence_source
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
pub enum PartitionServiceResourceError {
    Applied(AppliedPartitionServiceError),
    StaleRecord,
}
impl fmt::Display for PartitionServiceResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::StaleRecord => write!(f, "partition service resource record is not canonical"),
        }
    }
}
impl std::error::Error for PartitionServiceResourceError {}
impl From<AppliedPartitionServiceError> for PartitionServiceResourceError {
    fn from(value: AppliedPartitionServiceError) -> Self {
        Self::Applied(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_partition_service_resources(
    candidate: &AppliedPartitionServiceCandidate,
    transaction: &RewriteTransaction,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<PartitionServiceResources, PartitionServiceResourceError> {
    audit_applied_partition_service_candidate(
        candidate,
        transaction,
        schedule_transaction,
        schedule,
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
    let mut record = PartitionServiceResources {
        id: Digest::ZERO,
        candidate: candidate.id(),
        modeled_makespan: candidate.modeled_makespan().to_string(),
        hop_durations: candidate
            .modeled_hops()
            .iter()
            .map(|hop| hop.duration.to_string())
            .collect(),
        store_peaks: candidate.modeled_store_peaks().to_vec(),
        modeled_capacity_feasible: Some(candidate.modeled_capacity_feasible()),
        evidence_source: if candidate.calibration().is_some() {
            "calibration"
        } else {
            "assumption"
        },
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_partition_service_resources(
    record: &PartitionServiceResources,
    candidate: &AppliedPartitionServiceCandidate,
    transaction: &RewriteTransaction,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), PartitionServiceResourceError> {
    let expected = rebuild_partition_service_resources(
        candidate,
        transaction,
        schedule_transaction,
        schedule,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *record != expected || record.id != fingerprint(record) {
        return Err(PartitionServiceResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_partition_service_resources(record: &PartitionServiceResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION SERVICE MODEL RESOURCES");
    let _ = writeln!(output, "modeled_makespan: {}", record.modeled_makespan);
    let _ = writeln!(output, "hop_durations: {:?}", record.hop_durations);
    let capacity = record
        .modeled_capacity_feasible
        .map_or_else(|| "open".to_owned(), |value| value.to_string());
    let _ = writeln!(output, "modeled_capacity_feasible: {capacity}");
    let residence = "exact-rational-sweep";
    let _ = writeln!(output, "peak_residence_status: {residence}");
    let _ = writeln!(output, "evidence_source: {}", record.evidence_source);
    let _ = writeln!(output, "resource_status: modeled-not-measured");
    output
}

fn fingerprint(record: &PartitionServiceResources) -> Digest {
    let mut bytes = CanonicalBytes::new(PARTITION_SERVICE_RESOURCE_SCHEMA);
    bytes.field_digest("candidate", record.candidate);
    bytes.field_str("makespan", &record.modeled_makespan);
    bytes.field_bool(
        "modeled_capacity_feasible.known",
        record.modeled_capacity_feasible.is_some(),
    );
    if let Some(capacity_feasible) = record.modeled_capacity_feasible {
        bytes.field_bool("modeled_capacity_feasible.value", capacity_feasible);
    }
    bytes.field_str("evidence", record.evidence_source);
    for (index, duration) in record.hop_durations.iter().enumerate() {
        bytes.field_str(&format!("duration.{index}"), duration);
    }
    for peak in &record.store_peaks {
        bytes.field_u64(&format!("peak.{}", peak.store.0), peak.peak_bytes);
        bytes.field_u64(
            &format!("peak.{}.capacity", peak.store.0),
            peak.capacity_bytes,
        );
        for (index, time) in peak.peak_times.iter().enumerate() {
            bytes.field_str(
                &format!("peak.{}.time.{index}", peak.store.0),
                &time.to_string(),
            );
        }
    }
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
