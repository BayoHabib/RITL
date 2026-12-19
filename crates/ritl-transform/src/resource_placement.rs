use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};

use crate::{
    audit_applied_placement_candidate, AppliedLayoutCandidate, AppliedPlacementCandidate,
    AppliedPlacementError, RebuildComponent, RewriteArtifact, RewriteObligation,
    RewriteTransaction,
};

pub const PLACEMENT_RESOURCE_SCHEMA: &str = "ritl.placement.machine-open-resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementMachineOpenResources {
    schema: &'static str,
    id: Digest,
    placement_candidate: Digest,
    store_capacity_bytes: u64,
    placed_peak_bytes: u64,
    capacity_slack_bytes: u64,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl PlacementMachineOpenResources {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn placement_candidate(&self) -> Digest {
        self.placement_candidate
    }
    #[must_use]
    pub const fn store_capacity_bytes(&self) -> u64 {
        self.store_capacity_bytes
    }
    #[must_use]
    pub const fn placed_peak_bytes(&self) -> u64 {
        self.placed_peak_bytes
    }
    #[must_use]
    pub const fn capacity_slack_bytes(&self) -> u64 {
        self.capacity_slack_bytes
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
pub enum PlacementResourceError {
    Applied(AppliedPlacementError),
    CapacityUnderflow,
    StaleRecord,
}

impl fmt::Display for PlacementResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::CapacityUnderflow => write!(f, "placed footprint exceeds store capacity"),
            Self::StaleRecord => write!(f, "placement resource record is not canonical"),
        }
    }
}
impl std::error::Error for PlacementResourceError {}
impl From<AppliedPlacementError> for PlacementResourceError {
    fn from(value: AppliedPlacementError) -> Self {
        Self::Applied(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_placement_machine_open_resources(
    candidate: &AppliedPlacementCandidate,
    transaction: &RewriteTransaction,
    layout_transaction: &RewriteTransaction,
    layout: &AppliedLayoutCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<PlacementMachineOpenResources, PlacementResourceError> {
    audit_applied_placement_candidate(
        candidate,
        transaction,
        layout_transaction,
        layout,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    let placement = candidate.placement();
    let capacity_slack_bytes = placement
        .capacity_bytes
        .checked_sub(placement.end_bytes)
        .ok_or(PlacementResourceError::CapacityUnderflow)?;
    let newly_closed = BTreeSet::from([
        RewriteObligation::RebuildArtifact(RewriteArtifact::ResourceLedger),
        RewriteObligation::RebuildComponent(RebuildComponent::PerStorePeak),
    ]);
    let mut closed_obligations = candidate.closed_obligations().clone();
    closed_obligations.extend(newly_closed.iter().copied());
    let open_obligations = candidate
        .open_obligations()
        .difference(&newly_closed)
        .copied()
        .collect();
    let mut record = PlacementMachineOpenResources {
        schema: PLACEMENT_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        placement_candidate: candidate.id(),
        store_capacity_bytes: placement.capacity_bytes,
        placed_peak_bytes: placement.footprint_bytes,
        capacity_slack_bytes,
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_placement_machine_open_resources(
    record: &PlacementMachineOpenResources,
    candidate: &AppliedPlacementCandidate,
    transaction: &RewriteTransaction,
    layout_transaction: &RewriteTransaction,
    layout: &AppliedLayoutCandidate,
    source_execution: &ritl_execution::ExecutionGraph,
    source_materialization: &ritl_materialization::MaterializationIr,
    source_dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), PlacementResourceError> {
    let expected = rebuild_placement_machine_open_resources(
        candidate,
        transaction,
        layout_transaction,
        layout,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *record != expected || record.id != fingerprint(record) {
        return Err(PlacementResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_placement_machine_open_resources(record: &PlacementMachineOpenResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PLACEMENT MACHINE-OPEN RESOURCES");
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    let _ = writeln!(
        output,
        "placement_candidate: {}",
        record.placement_candidate
    );
    let _ = writeln!(
        output,
        "store_capacity: {} bytes",
        record.store_capacity_bytes
    );
    let _ = writeln!(output, "placed_peak: {} bytes", record.placed_peak_bytes);
    let _ = writeln!(
        output,
        "capacity_slack: {} bytes",
        record.capacity_slack_bytes
    );
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        record.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", record.open_obligations);
    let _ = writeln!(output, "links_and_transfers_status: open");
    let _ = writeln!(output, "resource_status: machine-open-partial");
    output
}

fn fingerprint(record: &PlacementMachineOpenResources) -> Digest {
    let mut bytes = CanonicalBytes::new(PLACEMENT_RESOURCE_SCHEMA);
    bytes.field_digest("candidate", record.placement_candidate);
    bytes.field_u64("capacity", record.store_capacity_bytes);
    bytes.field_u64("peak", record.placed_peak_bytes);
    bytes.field_u64("slack", record.capacity_slack_bytes);
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
