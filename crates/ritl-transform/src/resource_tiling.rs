use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{audit_dataflow_graph, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_applied_tiling_candidate, AppliedTilingCandidate, AppliedTilingError,
    FusionResourceError, MachineOpenPlanLedger, RebuildComponent, RewriteArtifact,
    RewriteObligation, RewriteTransaction,
};

pub const TILING_RESOURCE_SCHEMA: &str = "ritl.tiling.machine-open-resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilingMachineOpenResources {
    schema: &'static str,
    id: Digest,
    tiling_candidate: Digest,
    source: MachineOpenPlanLedger,
    transformed: MachineOpenPlanLedger,
    added_logical_payload_bytes: u128,
    added_logical_events: u128,
    work_preserved: bool,
    primitive_span_preserved: bool,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl TilingMachineOpenResources {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }

    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn tiling_candidate(&self) -> Digest {
        self.tiling_candidate
    }

    #[must_use]
    pub const fn source(&self) -> &MachineOpenPlanLedger {
        &self.source
    }

    #[must_use]
    pub const fn transformed(&self) -> &MachineOpenPlanLedger {
        &self.transformed
    }

    #[must_use]
    pub const fn added_logical_payload_bytes(&self) -> u128 {
        self.added_logical_payload_bytes
    }

    #[must_use]
    pub const fn added_logical_events(&self) -> u128 {
        self.added_logical_events
    }

    #[must_use]
    pub const fn work_preserved(&self) -> bool {
        self.work_preserved
    }

    #[must_use]
    pub const fn primitive_span_preserved(&self) -> bool {
        self.primitive_span_preserved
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
pub enum TilingResourceError {
    AppliedTiling(AppliedTilingError),
    Plan(FusionResourceError),
    SourceDataflow(String),
    TransformedDataflow(String),
    LogicalBoundaryContracted,
    StaleRecord,
}

impl fmt::Display for TilingResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AppliedTiling(error) => error.fmt(f),
            Self::Plan(error) => error.fmt(f),
            Self::SourceDataflow(error) => write!(f, "source dataflow audit failed: {error}"),
            Self::TransformedDataflow(error) => {
                write!(f, "transformed dataflow audit failed: {error}")
            }
            Self::LogicalBoundaryContracted => write!(
                f,
                "registered add tiling unexpectedly contracted its logical boundary"
            ),
            Self::StaleRecord => write!(f, "tiling resource record is not canonical"),
        }
    }
}

impl std::error::Error for TilingResourceError {}

impl From<AppliedTilingError> for TilingResourceError {
    fn from(value: AppliedTilingError) -> Self {
        Self::AppliedTiling(value)
    }
}

impl From<FusionResourceError> for TilingResourceError {
    fn from(value: FusionResourceError) -> Self {
        Self::Plan(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_tiling_machine_open_resources(
    candidate: &AppliedTilingCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<TilingMachineOpenResources, TilingResourceError> {
    audit_applied_tiling_candidate(
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    audit_dataflow_graph(source_dataflow, source_execution, source_materialization)
        .map_err(|error| TilingResourceError::SourceDataflow(error.to_string()))?;
    audit_dataflow_graph(
        candidate.dataflow(),
        candidate.execution(),
        candidate.materialization(),
    )
    .map_err(|error| TilingResourceError::TransformedDataflow(error.to_string()))?;
    let source = crate::resource_fusion::build_plan_ledger(
        source_execution,
        source_materialization,
        source_dataflow,
        max_fiber_visits,
        max_memory_states,
    )?;
    let transformed = crate::resource_fusion::build_plan_ledger(
        candidate.execution(),
        candidate.materialization(),
        candidate.dataflow(),
        max_fiber_visits,
        max_memory_states,
    )?;
    let added_logical_payload_bytes = transformed
        .logical_boundary_payload_bytes
        .checked_sub(source.logical_boundary_payload_bytes)
        .ok_or(TilingResourceError::LogicalBoundaryContracted)?;
    let added_logical_events = transformed
        .logical_boundary_event_count
        .checked_sub(source.logical_boundary_event_count)
        .ok_or(TilingResourceError::LogicalBoundaryContracted)?;
    let work_preserved = source.total_typed_work == transformed.total_typed_work;
    let primitive_span_preserved = source.primitive_span == transformed.primitive_span;
    let newly_closed = BTreeSet::from([
        RewriteObligation::RebuildArtifact(RewriteArtifact::ResourceLedger),
        RewriteObligation::RebuildComponent(RebuildComponent::Work),
        RewriteObligation::RebuildComponent(RebuildComponent::Span),
        RewriteObligation::RebuildComponent(RebuildComponent::PeakResidence),
        RewriteObligation::RebuildComponent(RebuildComponent::CriticalPath),
    ]);
    let mut closed_obligations = candidate.closed_obligations().clone();
    closed_obligations.extend(newly_closed.iter().copied());
    let open_obligations = candidate
        .open_obligations()
        .difference(&newly_closed)
        .copied()
        .collect();
    let mut record = TilingMachineOpenResources {
        schema: TILING_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        tiling_candidate: candidate.id(),
        source,
        transformed,
        added_logical_payload_bytes,
        added_logical_events,
        work_preserved,
        primitive_span_preserved,
        closed_obligations,
        open_obligations,
    };
    record.id = tiling_resource_fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_tiling_machine_open_resources(
    record: &TilingMachineOpenResources,
    candidate: &AppliedTilingCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), TilingResourceError> {
    let expected = rebuild_tiling_machine_open_resources(
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )?;
    if *record != expected || record.id != tiling_resource_fingerprint(record) {
        return Err(TilingResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_tiling_machine_open_resources(record: &TilingMachineOpenResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TILING MACHINE-OPEN RESOURCES");
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    let _ = writeln!(output, "tiling_candidate: {}", record.tiling_candidate);
    let _ = writeln!(output, "source_actions: {}", record.source.actions.len());
    let _ = writeln!(
        output,
        "transformed_actions: {}",
        record.transformed.actions.len()
    );
    let _ = writeln!(output, "source_work: {:?}", record.source.total_typed_work);
    let _ = writeln!(
        output,
        "transformed_work: {:?}",
        record.transformed.total_typed_work
    );
    let _ = writeln!(output, "work_preserved: {}", record.work_preserved);
    let _ = writeln!(
        output,
        "source_primitive_span: {}",
        record.source.primitive_span
    );
    let _ = writeln!(
        output,
        "transformed_primitive_span: {}",
        record.transformed.primitive_span
    );
    let _ = writeln!(
        output,
        "added_logical_boundary: {} bytes / {} events",
        record.added_logical_payload_bytes, record.added_logical_events
    );
    let _ = writeln!(
        output,
        "source_sequential_logical_peak: {} bytes",
        record.source.sequential_logical_peak.0
    );
    let _ = writeln!(
        output,
        "transformed_sequential_logical_peak: {} bytes",
        record.transformed.sequential_logical_peak.0
    );
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        record.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", record.open_obligations);
    let _ = writeln!(output, "physical_traffic_status: open");
    let _ = writeln!(output, "machine_time_status: open");
    let _ = writeln!(output, "resource_status: machine-open-partial");
    output
}

fn tiling_resource_fingerprint(record: &TilingMachineOpenResources) -> Digest {
    let mut bytes = CanonicalBytes::new(TILING_RESOURCE_SCHEMA);
    bytes.field_digest("tiling_candidate", record.tiling_candidate);
    crate::resource_fusion::canonical_plan(&mut bytes, "source", &record.source);
    crate::resource_fusion::canonical_plan(&mut bytes, "transformed", &record.transformed);
    bytes.field_str(
        "added_logical_payload_bytes",
        &record.added_logical_payload_bytes.to_string(),
    );
    bytes.field_str(
        "added_logical_events",
        &record.added_logical_events.to_string(),
    );
    bytes.field_bool("work_preserved", record.work_preserved);
    bytes.field_bool("span_preserved", record.primitive_span_preserved);
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
