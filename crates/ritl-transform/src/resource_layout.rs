use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{audit_dataflow_graph, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_applied_layout_candidate, validate_physical_layout, AppliedLayoutCandidate,
    AppliedLayoutError, FusionResourceError, LayoutError, MachineOpenPlanLedger, RewriteArtifact,
    RewriteObligation, RewriteTransaction,
};

pub const LAYOUT_RESOURCE_SCHEMA: &str = "ritl.layout.machine-open-resources/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutMachineOpenResources {
    schema: &'static str,
    id: Digest,
    layout_candidate: Digest,
    source: MachineOpenPlanLedger,
    transformed_logical: MachineOpenPlanLedger,
    logical_resources_preserved: bool,
    selected_logical_footprint_bytes: u64,
    physical_span_units: u128,
    padding_units: u128,
    addressable_unit: String,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl LayoutMachineOpenResources {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn layout_candidate(&self) -> Digest {
        self.layout_candidate
    }
    #[must_use]
    pub const fn source(&self) -> &MachineOpenPlanLedger {
        &self.source
    }
    #[must_use]
    pub const fn transformed_logical(&self) -> &MachineOpenPlanLedger {
        &self.transformed_logical
    }
    #[must_use]
    pub const fn logical_resources_preserved(&self) -> bool {
        self.logical_resources_preserved
    }
    #[must_use]
    pub const fn selected_logical_footprint_bytes(&self) -> u64 {
        self.selected_logical_footprint_bytes
    }
    #[must_use]
    pub const fn physical_span_units(&self) -> u128 {
        self.physical_span_units
    }
    #[must_use]
    pub const fn padding_units(&self) -> u128 {
        self.padding_units
    }
    #[must_use]
    pub fn addressable_unit(&self) -> &str {
        &self.addressable_unit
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
pub enum LayoutResourceError {
    Applied(AppliedLayoutError),
    Plan(FusionResourceError),
    Layout(LayoutError),
    SourceDataflow(String),
    TransformedDataflow(String),
    MissingMaterialization,
    StaleRecord,
}

impl fmt::Display for LayoutResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied(error) => error.fmt(f),
            Self::Plan(error) => error.fmt(f),
            Self::Layout(error) => error.fmt(f),
            Self::SourceDataflow(error) => write!(f, "source dataflow audit failed: {error}"),
            Self::TransformedDataflow(error) => {
                write!(f, "transformed dataflow audit failed: {error}")
            }
            Self::MissingMaterialization => write!(f, "layout container has no materialization"),
            Self::StaleRecord => write!(f, "layout resource record is not canonical"),
        }
    }
}

impl std::error::Error for LayoutResourceError {}

impl From<AppliedLayoutError> for LayoutResourceError {
    fn from(value: AppliedLayoutError) -> Self {
        Self::Applied(value)
    }
}
impl From<FusionResourceError> for LayoutResourceError {
    fn from(value: FusionResourceError) -> Self {
        Self::Plan(value)
    }
}
impl From<LayoutError> for LayoutResourceError {
    fn from(value: LayoutError) -> Self {
        Self::Layout(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_layout_machine_open_resources(
    candidate: &AppliedLayoutCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<LayoutMachineOpenResources, LayoutResourceError> {
    audit_applied_layout_candidate(
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    audit_dataflow_graph(source_dataflow, source_execution, source_materialization)
        .map_err(|error| LayoutResourceError::SourceDataflow(error.to_string()))?;
    audit_dataflow_graph(
        candidate.dataflow(),
        candidate.execution(),
        candidate.materialization(),
    )
    .map_err(|error| LayoutResourceError::TransformedDataflow(error.to_string()))?;
    let source = crate::resource_fusion::build_plan_ledger(
        source_execution,
        source_materialization,
        source_dataflow,
        max_fiber_visits,
        max_memory_states,
    )?;
    let transformed_logical = crate::resource_fusion::build_plan_ledger(
        candidate.execution(),
        candidate.materialization(),
        candidate.dataflow(),
        max_fiber_visits,
        max_memory_states,
    )?;
    let logical_resources_preserved = source.total_typed_work
        == transformed_logical.total_typed_work
        && source.primitive_span == transformed_logical.primitive_span
        && source.logical_boundary_events == transformed_logical.logical_boundary_events
        && source.sequential_logical_peak == transformed_logical.sequential_logical_peak;
    let container = candidate
        .dataflow()
        .containers
        .get(candidate.container().0 as usize)
        .filter(|container| container.id == candidate.container())
        .ok_or(LayoutResourceError::MissingMaterialization)?;
    let materialization = container
        .materialization
        .and_then(|id| candidate.materialization().values.get(id.0 as usize))
        .filter(|value| Some(value.id) == container.materialization)
        .ok_or(LayoutResourceError::MissingMaterialization)?;
    let summary = validate_physical_layout(candidate.layout())?.value;
    let newly_closed = BTreeSet::from([RewriteObligation::RebuildArtifact(
        RewriteArtifact::ResourceLedger,
    )]);
    let mut closed_obligations = candidate.closed_obligations().clone();
    closed_obligations.extend(newly_closed.iter().copied());
    let open_obligations = candidate
        .open_obligations()
        .difference(&newly_closed)
        .copied()
        .collect();
    let mut record = LayoutMachineOpenResources {
        schema: LAYOUT_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        layout_candidate: candidate.id(),
        source,
        transformed_logical,
        logical_resources_preserved,
        selected_logical_footprint_bytes: materialization.footprint.0,
        physical_span_units: summary.physical_span,
        padding_units: summary.padding_units,
        addressable_unit: candidate.layout().addressable_unit.clone(),
        closed_obligations,
        open_obligations,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_layout_machine_open_resources(
    record: &LayoutMachineOpenResources,
    candidate: &AppliedLayoutCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), LayoutResourceError> {
    let expected = rebuild_layout_machine_open_resources(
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
        return Err(LayoutResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_layout_machine_open_resources(record: &LayoutMachineOpenResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "LAYOUT MACHINE-OPEN RESOURCES");
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    let _ = writeln!(output, "layout_candidate: {}", record.layout_candidate);
    let _ = writeln!(
        output,
        "logical_resources_preserved: {}",
        record.logical_resources_preserved
    );
    let _ = writeln!(
        output,
        "logical_footprint: {} bytes",
        record.selected_logical_footprint_bytes
    );
    let _ = writeln!(
        output,
        "physical_span: {} {}",
        record.physical_span_units, record.addressable_unit
    );
    let _ = writeln!(
        output,
        "padding: {} {}",
        record.padding_units, record.addressable_unit
    );
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        record.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", record.open_obligations);
    let _ = writeln!(output, "physical_traffic_status: open");
    let _ = writeln!(output, "machine_placement_status: open");
    let _ = writeln!(output, "resource_status: machine-open-partial");
    output
}

fn fingerprint(record: &LayoutMachineOpenResources) -> Digest {
    let mut bytes = CanonicalBytes::new(LAYOUT_RESOURCE_SCHEMA);
    bytes.field_digest("layout_candidate", record.layout_candidate);
    crate::resource_fusion::canonical_plan(&mut bytes, "source", &record.source);
    crate::resource_fusion::canonical_plan(
        &mut bytes,
        "transformed_logical",
        &record.transformed_logical,
    );
    bytes.field_bool(
        "logical_resources_preserved",
        record.logical_resources_preserved,
    );
    bytes.field_u64("logical_footprint", record.selected_logical_footprint_bytes);
    bytes.field_str("physical_span", &record.physical_span_units.to_string());
    bytes.field_str("padding", &record.padding_units.to_string());
    bytes.field_str("unit", &record.addressable_unit);
    for (index, obligation) in record.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in record.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
