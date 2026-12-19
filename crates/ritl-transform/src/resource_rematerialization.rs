use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use ritl_dataflow::{audit_dataflow_graph, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_applied_rematerialization_candidate, AppliedRematerializationCandidate,
    AppliedRematerializationError, FusionResourceError, MachineOpenPlanLedger, RebuildComponent,
    RewriteArtifact, RewriteObligation, RewriteTransaction,
};

pub const REMATERIALIZATION_RESOURCE_SCHEMA: &str =
    "ritl.rematerialization.machine-open-resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationMachineOpenResources {
    schema: &'static str,
    id: Digest,
    rematerialization_candidate: Digest,
    source: MachineOpenPlanLedger,
    transformed: MachineOpenPlanLedger,
    added_typed_work: BTreeMap<String, u128>,
    added_primitive_span: u64,
    added_logical_payload_bytes: u128,
    added_logical_events: u128,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl RematerializationMachineOpenResources {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn rematerialization_candidate(&self) -> Digest {
        self.rematerialization_candidate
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
    pub const fn added_typed_work(&self) -> &BTreeMap<String, u128> {
        &self.added_typed_work
    }
    #[must_use]
    pub const fn added_primitive_span(&self) -> u64 {
        self.added_primitive_span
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
    pub const fn closed_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.closed_obligations
    }
    #[must_use]
    pub const fn open_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.open_obligations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RematerializationResourceError {
    Applied(AppliedRematerializationError),
    Plan(FusionResourceError),
    SourceDataflow(String),
    TransformedDataflow(String),
    WorkContracted { coordinate: String },
    PrimitiveSpanContracted,
    LogicalBoundaryContracted,
    StaleRecord,
}

impl fmt::Display for RematerializationResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::Plan(error) => error.fmt(f),
            Self::SourceDataflow(error) => write!(f, "source dataflow audit failed: {error}"),
            Self::TransformedDataflow(error) => {
                write!(f, "transformed dataflow audit failed: {error}")
            }
            Self::WorkContracted { coordinate } => write!(
                f,
                "rematerialization unexpectedly contracted work coordinate `{coordinate}`"
            ),
            Self::PrimitiveSpanContracted => write!(
                f,
                "rematerialization unexpectedly contracted the registered primitive span"
            ),
            Self::LogicalBoundaryContracted => write!(
                f,
                "rematerialization unexpectedly contracted its registered logical boundary"
            ),
            Self::StaleRecord => write!(f, "rematerialization resource record is not canonical"),
        }
    }
}

impl std::error::Error for RematerializationResourceError {}

impl From<AppliedRematerializationError> for RematerializationResourceError {
    fn from(value: AppliedRematerializationError) -> Self {
        Self::Applied(value)
    }
}

impl From<FusionResourceError> for RematerializationResourceError {
    fn from(value: FusionResourceError) -> Self {
        Self::Plan(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_rematerialization_machine_open_resources(
    candidate: &AppliedRematerializationCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<RematerializationMachineOpenResources, RematerializationResourceError> {
    audit_applied_rematerialization_candidate(
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    audit_dataflow_graph(source_dataflow, source_execution, source_materialization)
        .map_err(|error| RematerializationResourceError::SourceDataflow(error.to_string()))?;
    audit_dataflow_graph(
        candidate.dataflow(),
        candidate.execution(),
        candidate.materialization(),
    )
    .map_err(|error| RematerializationResourceError::TransformedDataflow(error.to_string()))?;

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
    let mut coordinates = source
        .total_typed_work
        .keys()
        .chain(transformed.total_typed_work.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut added_typed_work = BTreeMap::new();
    for coordinate in &coordinates {
        let before = source
            .total_typed_work
            .get(coordinate)
            .copied()
            .unwrap_or(0);
        let after = transformed
            .total_typed_work
            .get(coordinate)
            .copied()
            .unwrap_or(0);
        let added = after.checked_sub(before).ok_or_else(|| {
            RematerializationResourceError::WorkContracted {
                coordinate: coordinate.clone(),
            }
        })?;
        if added > 0 {
            added_typed_work.insert(coordinate.clone(), added);
        }
    }
    coordinates.clear();
    let added_primitive_span = transformed
        .primitive_span
        .checked_sub(source.primitive_span)
        .ok_or(RematerializationResourceError::PrimitiveSpanContracted)?;
    let added_logical_payload_bytes = transformed
        .logical_boundary_payload_bytes
        .checked_sub(source.logical_boundary_payload_bytes)
        .ok_or(RematerializationResourceError::LogicalBoundaryContracted)?;
    let added_logical_events = transformed
        .logical_boundary_event_count
        .checked_sub(source.logical_boundary_event_count)
        .ok_or(RematerializationResourceError::LogicalBoundaryContracted)?;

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
    let mut record = RematerializationMachineOpenResources {
        schema: REMATERIALIZATION_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        rematerialization_candidate: candidate.id(),
        source,
        transformed,
        added_typed_work,
        added_primitive_span,
        added_logical_payload_bytes,
        added_logical_events,
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_rematerialization_machine_open_resources(
    record: &RematerializationMachineOpenResources,
    candidate: &AppliedRematerializationCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), RematerializationResourceError> {
    let expected = rebuild_rematerialization_machine_open_resources(
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )?;
    if *record != expected || record.id != fingerprint(record) {
        return Err(RematerializationResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_rematerialization_machine_open_resources(
    record: &RematerializationMachineOpenResources,
) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "REMATERIALIZATION MACHINE-OPEN RESOURCES");
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    let _ = writeln!(output, "candidate: {}", record.rematerialization_candidate);
    let _ = writeln!(output, "source_work: {:?}", record.source.total_typed_work);
    let _ = writeln!(
        output,
        "transformed_work: {:?}",
        record.transformed.total_typed_work
    );
    let _ = writeln!(output, "added_work: {:?}", record.added_typed_work);
    let _ = writeln!(
        output,
        "added_primitive_span: {}",
        record.added_primitive_span
    );
    let _ = writeln!(
        output,
        "added_logical_boundary: {} bytes / {} events",
        record.added_logical_payload_bytes, record.added_logical_events
    );
    let _ = writeln!(
        output,
        "source_peak: {} bytes",
        record.source.sequential_logical_peak.0
    );
    let _ = writeln!(
        output,
        "transformed_peak: {} bytes",
        record.transformed.sequential_logical_peak.0
    );
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        record.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", record.open_obligations);
    let _ = writeln!(output, "physical_traffic_status: open");
    let _ = writeln!(output, "resource_status: machine-open-partial");
    output
}

fn fingerprint(record: &RematerializationMachineOpenResources) -> Digest {
    let mut bytes = CanonicalBytes::new(REMATERIALIZATION_RESOURCE_SCHEMA);
    bytes.field_digest("candidate", record.rematerialization_candidate);
    crate::resource_fusion::canonical_plan(&mut bytes, "source", &record.source);
    crate::resource_fusion::canonical_plan(&mut bytes, "transformed", &record.transformed);
    for (index, (coordinate, count)) in record.added_typed_work.iter().enumerate() {
        bytes.field_str(&format!("added_work.{index}.coordinate"), coordinate);
        bytes.field_str(&format!("added_work.{index}.count"), &count.to_string());
    }
    bytes.field_str("added_span", &record.added_primitive_span.to_string());
    bytes.field_str(
        "added_logical_payload_bytes",
        &record.added_logical_payload_bytes.to_string(),
    );
    bytes.field_str(
        "added_logical_events",
        &record.added_logical_events.to_string(),
    );
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
