use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use ritl_analysis::{precedence_critical_path, ActionDuration};
use ritl_dataflow::{
    audit_dataflow_graph, dataflow_graph_fingerprint, AccessKind, AccessRelationId, DataflowGraph,
};
use ritl_execution::{execution_graph_hash, Action, ExecutionGraph, RegisteredExecutionRule};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{ActionId, HirAttrValue};
use ritl_kernel_demand::{indexed_convolution_demand, pointwise_typed_work, ConvolutionShape};
use ritl_materialization::{materialization_fingerprint, Bytes, MaterializationIr};
use ritl_semantics::SemanticGraph;

use crate::{
    audit_applied_fusion_candidate, AppliedFusionCandidate, AppliedFusionError, RebuildComponent,
    RewriteArtifact, RewriteObligation, RewriteTransaction,
};

pub const FUSION_RESOURCE_SCHEMA: &str = "ritl.fusion.machine-open-resources/1";
pub const LOGICAL_BOUNDARY_CONVENTION: &str =
    "one whole-container logical event per action-value incidence";
pub const PRIMITIVE_DEPTH_CONVENTION: &str =
    "parallel output points; multiply then increasing left-fold additions; fused relu follows conv; tile partials precede finalize";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicalBoundaryDirection {
    IntoAction,
    OutOfAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalBoundaryEvent {
    pub access: AccessRelationId,
    pub action: ActionId,
    pub container: ritl_dataflow::DataContainerId,
    pub direction: LogicalBoundaryDirection,
    pub multiplicity: u64,
    pub payload_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineOpenActionLedger {
    pub action: ActionId,
    pub name: String,
    pub callee: String,
    pub typed_work: BTreeMap<String, u128>,
    pub primitive_dependency_depth: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineOpenPlanLedger {
    pub execution_fingerprint: Digest,
    pub dataflow_fingerprint: Digest,
    pub materialization_fingerprint: Digest,
    pub actions: Vec<MachineOpenActionLedger>,
    pub total_typed_work: BTreeMap<String, u128>,
    pub primitive_span: u64,
    pub critical_path: Vec<ActionId>,
    pub logical_boundary_events: Vec<LogicalBoundaryEvent>,
    pub logical_boundary_payload_bytes: u128,
    pub logical_boundary_event_count: u128,
    pub sequential_logical_peak: Bytes,
    pub total_declared_peak: Bytes,
    pub optimal_trace: Vec<ActionId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionMachineOpenResources {
    schema: &'static str,
    id: Digest,
    fusion_candidate: Digest,
    source: MachineOpenPlanLedger,
    transformed: MachineOpenPlanLedger,
    eliminated_logical_payload_bytes: u128,
    eliminated_logical_events: u128,
    work_preserved: bool,
    primitive_span_preserved: bool,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl FusionMachineOpenResources {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }

    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn fusion_candidate(&self) -> Digest {
        self.fusion_candidate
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
    pub const fn eliminated_logical_payload_bytes(&self) -> u128 {
        self.eliminated_logical_payload_bytes
    }

    #[must_use]
    pub const fn eliminated_logical_events(&self) -> u128 {
        self.eliminated_logical_events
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
pub enum FusionResourceError {
    AppliedFusion(AppliedFusionError),
    SourceDataflow(String),
    TransformedDataflow(String),
    UnsupportedAction {
        action: ActionId,
        reason: &'static str,
    },
    UnsupportedElement(String),
    KernelDemand(String),
    Materialization(String),
    Timing(String),
    ArithmeticOverflow,
    LogicalBoundaryExpanded,
    StaleRecord,
}

impl fmt::Display for FusionResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AppliedFusion(error) => error.fmt(f),
            Self::SourceDataflow(error) => write!(f, "source dataflow audit failed: {error}"),
            Self::TransformedDataflow(error) => {
                write!(f, "transformed dataflow audit failed: {error}")
            }
            Self::UnsupportedAction { action, reason } => {
                write!(
                    f,
                    "unsupported resource rule for action {action:?}: {reason}"
                )
            }
            Self::UnsupportedElement(element) => {
                write!(f, "unsupported logical element type `{element}`")
            }
            Self::KernelDemand(error) => write!(f, "kernel demand reconstruction failed: {error}"),
            Self::Materialization(error) => {
                write!(f, "logical liveness reconstruction failed: {error}")
            }
            Self::Timing(error) => write!(f, "primitive-span reconstruction failed: {error}"),
            Self::ArithmeticOverflow => write!(f, "fusion resource arithmetic overflow"),
            Self::LogicalBoundaryExpanded => {
                write!(
                    f,
                    "registered fusion unexpectedly expanded its logical boundary"
                )
            }
            Self::StaleRecord => write!(f, "fusion resource record is not canonical"),
        }
    }
}

impl std::error::Error for FusionResourceError {}

impl From<AppliedFusionError> for FusionResourceError {
    fn from(value: AppliedFusionError) -> Self {
        Self::AppliedFusion(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_fusion_machine_open_resources(
    candidate: &AppliedFusionCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<FusionMachineOpenResources, FusionResourceError> {
    audit_applied_fusion_candidate(
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    audit_dataflow_graph(source_dataflow, source_execution, source_materialization)
        .map_err(|error| FusionResourceError::SourceDataflow(error.to_string()))?;
    audit_dataflow_graph(
        candidate.dataflow(),
        candidate.execution(),
        candidate.materialization(),
    )
    .map_err(|error| FusionResourceError::TransformedDataflow(error.to_string()))?;

    let source = build_plan_ledger(
        source_execution,
        source_materialization,
        source_dataflow,
        max_fiber_visits,
        max_memory_states,
    )?;
    let transformed = build_plan_ledger(
        candidate.execution(),
        candidate.materialization(),
        candidate.dataflow(),
        max_fiber_visits,
        max_memory_states,
    )?;
    let eliminated_logical_payload_bytes = source
        .logical_boundary_payload_bytes
        .checked_sub(transformed.logical_boundary_payload_bytes)
        .ok_or(FusionResourceError::LogicalBoundaryExpanded)?;
    let eliminated_logical_events = source
        .logical_boundary_event_count
        .checked_sub(transformed.logical_boundary_event_count)
        .ok_or(FusionResourceError::LogicalBoundaryExpanded)?;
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
    let mut record = FusionMachineOpenResources {
        schema: FUSION_RESOURCE_SCHEMA,
        id: Digest::ZERO,
        fusion_candidate: candidate.id(),
        source,
        transformed,
        eliminated_logical_payload_bytes,
        eliminated_logical_events,
        work_preserved,
        primitive_span_preserved,
        closed_obligations,
        open_obligations,
    };
    record.id = resource_fingerprint(&record);
    Ok(record)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_fusion_machine_open_resources(
    record: &FusionMachineOpenResources,
    candidate: &AppliedFusionCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), FusionResourceError> {
    let expected = rebuild_fusion_machine_open_resources(
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )?;
    if *record != expected || record.id != resource_fingerprint(record) {
        return Err(FusionResourceError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_fusion_machine_open_resources(record: &FusionMachineOpenResources) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "FUSION MACHINE-OPEN RESOURCES");
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    let _ = writeln!(output, "fusion_candidate: {}", record.fusion_candidate);
    let _ = writeln!(output, "work_convention: typed primitive occurrences");
    let _ = writeln!(output, "span_convention: {PRIMITIVE_DEPTH_CONVENTION}");
    let _ = writeln!(output, "boundary_convention: {LOGICAL_BOUNDARY_CONVENTION}");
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
        "primitive_span_preserved: {}",
        record.primitive_span_preserved
    );
    let _ = writeln!(
        output,
        "source_logical_boundary: {} bytes / {} events",
        record.source.logical_boundary_payload_bytes, record.source.logical_boundary_event_count
    );
    let _ = writeln!(
        output,
        "transformed_logical_boundary: {} bytes / {} events",
        record.transformed.logical_boundary_payload_bytes,
        record.transformed.logical_boundary_event_count
    );
    let _ = writeln!(
        output,
        "eliminated_logical_boundary: {} bytes / {} events",
        record.eliminated_logical_payload_bytes, record.eliminated_logical_events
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
    let _ = writeln!(output, "physical_message_status: open");
    let _ = writeln!(output, "workspace_and_footprint_status: open");
    let _ = writeln!(output, "machine_time_status: open");
    let _ = writeln!(output, "resource_status: machine-open-partial");
    output
}

pub(crate) fn build_plan_ledger(
    execution: &ExecutionGraph,
    materialization: &MaterializationIr,
    dataflow: &DataflowGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<MachineOpenPlanLedger, FusionResourceError> {
    let actions = execution
        .actions
        .iter()
        .map(|action| action_ledger(execution, action, max_fiber_visits))
        .collect::<Result<Vec<_>, _>>()?;
    let mut total_typed_work = BTreeMap::new();
    for action in &actions {
        for (coordinate, count) in &action.typed_work {
            let total = total_typed_work.entry(coordinate.clone()).or_insert(0_u128);
            *total = total
                .checked_add(*count)
                .ok_or(FusionResourceError::ArithmeticOverflow)?;
        }
    }
    let durations = actions
        .iter()
        .map(|action| {
            ActionDuration::new(action.primitive_dependency_depth).ok_or(
                FusionResourceError::UnsupportedAction {
                    action: action.action,
                    reason: "primitive dependency depth must be positive",
                },
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let timing = precedence_critical_path(execution, &durations)
        .map_err(|error| FusionResourceError::Timing(format!("{error:?}")))?;
    let logical_boundary_events = logical_boundary_events(dataflow)?;
    let logical_boundary_payload_bytes =
        logical_boundary_events
            .iter()
            .try_fold(0_u128, |total, event| {
                total
                    .checked_add(event.payload_bytes)
                    .ok_or(FusionResourceError::ArithmeticOverflow)
            })?;
    let logical_boundary_event_count = u128::try_from(logical_boundary_events.len())
        .map_err(|_| FusionResourceError::ArithmeticOverflow)?;
    let optimum = materialization
        .exact_sequential_optimum(max_memory_states)
        .map_err(|error| FusionResourceError::Materialization(error.to_string()))?;
    let execution_fingerprint = execution_graph_hash(execution);
    Ok(MachineOpenPlanLedger {
        execution_fingerprint,
        dataflow_fingerprint: dataflow_graph_fingerprint(dataflow),
        materialization_fingerprint: materialization_fingerprint(
            materialization,
            execution_fingerprint,
        ),
        actions,
        total_typed_work,
        primitive_span: timing.critical_path.total,
        critical_path: timing.critical_path.actions,
        logical_boundary_events,
        logical_boundary_payload_bytes,
        logical_boundary_event_count,
        sequential_logical_peak: optimum.optimum,
        total_declared_peak: optimum.total_declared,
        optimal_trace: optimum.optimal_trace,
    })
}

fn action_ledger(
    execution: &ExecutionGraph,
    action: &Action,
    max_fiber_visits: u128,
) -> Result<MachineOpenActionLedger, FusionResourceError> {
    let (typed_work, primitive_dependency_depth) = match action.callee.as_str() {
        "conv2d" => {
            if action.semantics.registered_rule != RegisteredExecutionRule::DirectReference {
                return Err(unsupported(
                    action,
                    "conv2d lacks its registered direct rule",
                ));
            }
            convolution_work(execution, action, max_fiber_visits, false)?
        }
        "relu" => {
            if !matches!(
                action.semantics.registered_rule,
                RegisteredExecutionRule::DirectReference
                    | RegisteredExecutionRule::RematerializedReference
            ) {
                return Err(unsupported(
                    action,
                    "relu lacks a registered direct or rematerialized rule",
                ));
            }
            relu_work(execution, action)?
        }
        "fused_conv2d_relu" => {
            if action.semantics.registered_rule != RegisteredExecutionRule::FusedConv2dRelu {
                return Err(unsupported(
                    action,
                    "fused action lacks its registered rule",
                ));
            }
            convolution_work(execution, action, max_fiber_visits, true)?
        }
        "add" => {
            if action.semantics.registered_rule != RegisteredExecutionRule::DirectReference {
                return Err(unsupported(action, "add lacks its registered direct rule"));
            }
            pointwise_add_work(execution, action, None)?
        }
        "tile_add_partial" => {
            if action.semantics.registered_rule != RegisteredExecutionRule::TileAddPartial {
                return Err(unsupported(
                    action,
                    "tile partial lacks its registered rule",
                ));
            }
            let count = attr_scalar(action, "count")
                .filter(|count| *count > 0)
                .ok_or_else(|| unsupported(action, "tile partial lacks a positive count"))?;
            pointwise_add_work(execution, action, Some(count))?
        }
        "tile_add_finalize" => {
            if action.semantics.registered_rule != RegisteredExecutionRule::TileAddFinalize {
                return Err(unsupported(
                    action,
                    "tile finalize lacks its registered rule",
                ));
            }
            let count = attr_scalar(action, "count")
                .filter(|count| *count > 0)
                .ok_or_else(|| unsupported(action, "tile finalize lacks a positive count"))?;
            if action.call_args.len()
                != usize::try_from(count).map_err(|_| FusionResourceError::ArithmeticOverflow)?
                || action.effects.len() != 1
            {
                return Err(unsupported(
                    action,
                    "tile finalize arity differs from count",
                ));
            }
            (BTreeMap::new(), 1)
        }
        _ => {
            return Err(unsupported(
                action,
                "callee has no R1F machine-open work rule",
            ))
        }
    };
    Ok(MachineOpenActionLedger {
        action: action.id,
        name: action.name.clone(),
        callee: action.callee.clone(),
        typed_work,
        primitive_dependency_depth,
    })
}

fn pointwise_add_work(
    execution: &ExecutionGraph,
    action: &Action,
    tile_count: Option<u64>,
) -> Result<(BTreeMap<String, u128>, u64), FusionResourceError> {
    if action.call_args.len() != 2 || action.effects.len() != 1 {
        return Err(unsupported(
            action,
            "pointwise add expects two inputs and one output",
        ));
    }
    let output = execution_value(execution, action.effects[0].1, action)?;
    let points = output
        .signature
        .shape
        .iter()
        .try_fold(1_u128, |total, extent| {
            total
                .checked_mul(u128::from(*extent))
                .ok_or(FusionResourceError::ArithmeticOverflow)
        })?;
    let work = if let Some(count) = tile_count {
        if !points.is_multiple_of(u128::from(count)) {
            return Err(unsupported(
                action,
                "output extent is not divisible by tile count",
            ));
        }
        points / u128::from(count)
    } else {
        points
    };
    Ok((BTreeMap::from([("add".to_owned(), work)]), 1))
}

fn convolution_work(
    execution: &ExecutionGraph,
    action: &Action,
    max_fiber_visits: u128,
    fused_relu: bool,
) -> Result<(BTreeMap<String, u128>, u64), FusionResourceError> {
    let [input_id, weight_id] = action.call_args.as_slice() else {
        return Err(unsupported(
            action,
            "convolution expects two call arguments",
        ));
    };
    let [(_, output_id)] = action.effects.as_slice() else {
        return Err(unsupported(action, "convolution expects one output"));
    };
    let input = execution_value(execution, *input_id, action)?;
    let weight = execution_value(execution, *weight_id, action)?;
    let output = execution_value(execution, *output_id, action)?;
    let [batch, input_channels, input_height, input_width] =
        rank_four(&input.signature.shape, action)?;
    let [output_channels, weight_channels, kernel_height, kernel_width] =
        rank_four(&weight.signature.shape, action)?;
    let [output_batch, output_channels_actual, output_height, output_width] =
        rank_four(&output.signature.shape, action)?;
    if batch != output_batch
        || output_channels != output_channels_actual
        || input_channels != weight_channels
        || attr_scalar(action, "groups") != Some(1)
    {
        return Err(unsupported(
            action,
            "R1F initially supports only consistent ungrouped convolution",
        ));
    }
    let stride = attr_pair(action, "stride")
        .ok_or_else(|| unsupported(action, "missing integer stride pair"))?;
    let padding = attr_pair(action, "padding")
        .ok_or_else(|| unsupported(action, "missing integer padding pair"))?;
    let dilation = attr_pair(action, "dilation")
        .ok_or_else(|| unsupported(action, "missing integer dilation pair"))?;
    if padding != [0, 0] {
        return Err(unsupported(
            action,
            "R1F convolution work rule does not yet admit padding",
        ));
    }
    let input_scalar_bytes = element_bytes(&input.signature.element)?;
    if input.signature.element != weight.signature.element
        || input.signature.element != output.signature.element
    {
        return Err(unsupported(action, "convolution element widths differ"));
    }
    let demand = indexed_convolution_demand(
        ConvolutionShape {
            batch: u128::from(batch),
            input_channels: u128::from(input_channels),
            input_height: u128::from(input_height),
            input_width: u128::from(input_width),
            output_channels: u128::from(output_channels),
            output_height: u128::from(output_height),
            output_width: u128::from(output_width),
            kernel_height: u128::from(kernel_height),
            kernel_width: u128::from(kernel_width),
            stride_height: u128::from(stride[0]),
            stride_width: u128::from(stride[1]),
            dilation_height: u128::from(dilation[0]),
            dilation_width: u128::from(dilation[1]),
            input_scalar_bytes,
        },
        max_fiber_visits,
    )
    .map_err(|error| FusionResourceError::KernelDemand(error.to_string()))?
    .value;
    let mut work = BTreeMap::from([
        ("add".to_owned(), demand.additions),
        ("multiply".to_owned(), demand.multiplications),
    ]);
    let mut depth = u64::try_from(demand.reduction_width)
        .map_err(|_| FusionResourceError::ArithmeticOverflow)?;
    if fused_relu {
        let relu = pointwise_typed_work(
            demand.output_element_count,
            BTreeMap::from([("relu".to_owned(), 1)]),
        )
        .map_err(|error| FusionResourceError::KernelDemand(error.to_string()))?
        .value;
        work.extend(relu.aggregate);
        depth = depth
            .checked_add(1)
            .ok_or(FusionResourceError::ArithmeticOverflow)?;
    }
    Ok((work, depth))
}

fn relu_work(
    execution: &ExecutionGraph,
    action: &Action,
) -> Result<(BTreeMap<String, u128>, u64), FusionResourceError> {
    let [(_, output)] = action.effects.as_slice() else {
        return Err(unsupported(action, "relu expects one output"));
    };
    let output = execution_value(execution, *output, action)?;
    let points = output
        .signature
        .shape
        .iter()
        .try_fold(1_u128, |total, extent| {
            total
                .checked_mul(u128::from(*extent))
                .ok_or(FusionResourceError::ArithmeticOverflow)
        })?;
    let demand = pointwise_typed_work(points, BTreeMap::from([("relu".to_owned(), 1)]))
        .map_err(|error| FusionResourceError::KernelDemand(error.to_string()))?;
    Ok((demand.value.aggregate, 1))
}

fn logical_boundary_events(
    dataflow: &DataflowGraph,
) -> Result<Vec<LogicalBoundaryEvent>, FusionResourceError> {
    let mut events = Vec::new();
    for access in &dataflow.accesses {
        let container = dataflow
            .containers
            .get(access.container.0 as usize)
            .filter(|container| container.id == access.container)
            .ok_or(FusionResourceError::ArithmeticOverflow)?;
        let payload = container_footprint(container)?
            .checked_mul(u128::from(access.multiplicity))
            .ok_or(FusionResourceError::ArithmeticOverflow)?;
        let mut push = |direction| {
            events.push(LogicalBoundaryEvent {
                access: access.id,
                action: access.action,
                container: access.container,
                direction,
                multiplicity: access.multiplicity,
                payload_bytes: payload,
            });
        };
        match access.kind {
            AccessKind::Read => push(LogicalBoundaryDirection::IntoAction),
            AccessKind::Write => push(LogicalBoundaryDirection::OutOfAction),
            AccessKind::Update(_) => {
                push(LogicalBoundaryDirection::IntoAction);
                push(LogicalBoundaryDirection::OutOfAction);
            }
        }
    }
    Ok(events)
}

fn container_footprint(
    container: &ritl_dataflow::DataContainer,
) -> Result<u128, FusionResourceError> {
    container
        .shape
        .iter()
        .try_fold(element_bytes(&container.element)?, |bytes, extent| {
            bytes
                .checked_mul(u128::from(*extent))
                .ok_or(FusionResourceError::ArithmeticOverflow)
        })
}

fn element_bytes(element: &str) -> Result<u128, FusionResourceError> {
    match element {
        "f64" | "i64" | "u64" => Ok(8),
        "f32" | "i32" | "u32" => Ok(4),
        "f16" | "bf16" | "i16" | "u16" => Ok(2),
        "i8" | "u8" | "bool" => Ok(1),
        other => Err(FusionResourceError::UnsupportedElement(other.to_owned())),
    }
}

fn execution_value<'a>(
    execution: &'a ExecutionGraph,
    id: ritl_hir::ExecValueId,
    action: &Action,
) -> Result<&'a ritl_execution::ExecValue, FusionResourceError> {
    execution
        .exec_values
        .get(id.0 as usize)
        .filter(|value| value.id == id)
        .ok_or_else(|| unsupported(action, "unknown execution value"))
}

fn rank_four(shape: &[u64], action: &Action) -> Result<[u64; 4], FusionResourceError> {
    shape
        .try_into()
        .map_err(|_| unsupported(action, "expected rank-four tensor"))
}

fn attr_pair(action: &Action, name: &str) -> Option<[u64; 2]> {
    let attribute = action
        .attrs
        .iter()
        .find(|attribute| attribute.name == name)?;
    let HirAttrValue::List(values) = &attribute.value else {
        return None;
    };
    let [left, right] = values.as_slice() else {
        return None;
    };
    Some([attr_number(left)?, attr_number(right)?])
}

fn attr_scalar(action: &Action, name: &str) -> Option<u64> {
    action
        .attrs
        .iter()
        .find(|attribute| attribute.name == name)
        .and_then(|attribute| attr_number(&attribute.value))
}

fn attr_number(value: &HirAttrValue) -> Option<u64> {
    let HirAttrValue::Number(value) = value else {
        return None;
    };
    value.parse().ok()
}

const fn unsupported(action: &Action, reason: &'static str) -> FusionResourceError {
    FusionResourceError::UnsupportedAction {
        action: action.id,
        reason,
    }
}

fn resource_fingerprint(record: &FusionMachineOpenResources) -> Digest {
    let mut bytes = CanonicalBytes::new(FUSION_RESOURCE_SCHEMA);
    bytes.field_digest("fusion_candidate", record.fusion_candidate);
    canonical_plan(&mut bytes, "source", &record.source);
    canonical_plan(&mut bytes, "transformed", &record.transformed);
    field_u128(
        &mut bytes,
        "eliminated_logical_payload",
        record.eliminated_logical_payload_bytes,
    );
    field_u128(
        &mut bytes,
        "eliminated_logical_events",
        record.eliminated_logical_events,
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

pub(crate) fn canonical_plan(
    bytes: &mut CanonicalBytes,
    prefix: &str,
    plan: &MachineOpenPlanLedger,
) {
    bytes.field_digest(&format!("{prefix}.execution"), plan.execution_fingerprint);
    bytes.field_digest(&format!("{prefix}.dataflow"), plan.dataflow_fingerprint);
    bytes.field_digest(
        &format!("{prefix}.materialization"),
        plan.materialization_fingerprint,
    );
    bytes.field_u64(&format!("{prefix}.action_count"), plan.actions.len() as u64);
    for (index, action) in plan.actions.iter().enumerate() {
        bytes.field_u64(
            &format!("{prefix}.action.{index}.id"),
            u64::from(action.action.0),
        );
        bytes.field_str(&format!("{prefix}.action.{index}.name"), &action.name);
        bytes.field_str(&format!("{prefix}.action.{index}.callee"), &action.callee);
        bytes.field_u64(
            &format!("{prefix}.action.{index}.depth"),
            action.primitive_dependency_depth,
        );
        for (coordinate, count) in &action.typed_work {
            field_u128(
                bytes,
                &format!("{prefix}.action.{index}.work.{coordinate}"),
                *count,
            );
        }
    }
    for (coordinate, count) in &plan.total_typed_work {
        field_u128(bytes, &format!("{prefix}.work.{coordinate}"), *count);
    }
    bytes.field_u64(&format!("{prefix}.span"), plan.primitive_span);
    for (index, action) in plan.critical_path.iter().enumerate() {
        bytes.field_u64(&format!("{prefix}.critical.{index}"), u64::from(action.0));
    }
    for (index, event) in plan.logical_boundary_events.iter().enumerate() {
        bytes.field_u64(
            &format!("{prefix}.event.{index}.access"),
            u64::from(event.access.0),
        );
        bytes.field_u64(
            &format!("{prefix}.event.{index}.action"),
            u64::from(event.action.0),
        );
        bytes.field_u64(
            &format!("{prefix}.event.{index}.container"),
            u64::from(event.container.0),
        );
        bytes.field_str(
            &format!("{prefix}.event.{index}.direction"),
            match event.direction {
                LogicalBoundaryDirection::IntoAction => "in",
                LogicalBoundaryDirection::OutOfAction => "out",
            },
        );
        bytes.field_u64(
            &format!("{prefix}.event.{index}.multiplicity"),
            event.multiplicity,
        );
        field_u128(
            bytes,
            &format!("{prefix}.event.{index}.payload"),
            event.payload_bytes,
        );
    }
    field_u128(
        bytes,
        &format!("{prefix}.logical_payload"),
        plan.logical_boundary_payload_bytes,
    );
    field_u128(
        bytes,
        &format!("{prefix}.logical_events"),
        plan.logical_boundary_event_count,
    );
    field_u128(
        bytes,
        &format!("{prefix}.logical_peak"),
        u128::from(plan.sequential_logical_peak.0),
    );
    field_u128(
        bytes,
        &format!("{prefix}.total_declared_peak"),
        u128::from(plan.total_declared_peak.0),
    );
    for (index, action) in plan.optimal_trace.iter().enumerate() {
        bytes.field_u64(&format!("{prefix}.trace.{index}"), u64::from(action.0));
    }
}

fn field_u128(bytes: &mut CanonicalBytes, name: &str, value: u128) {
    bytes.field_str(name, &value.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_dataflow::{lower_declared_geometry, DataContainerId};

    struct Fixture {
        semantics: ritl_semantics::SemanticProgram,
        execution: ExecutionGraph,
        materialization: MaterializationIr,
        dataflow: DataflowGraph,
        transaction: RewriteTransaction,
        candidate: AppliedFusionCandidate,
    }

    fn fixture() -> Fixture {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "tiny_cnn_activations")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow =
            lower_declared_geometry(&execution, &materialization, &hir.dataflows[0]).unwrap();
        let transaction = crate::propose_fusion_transaction(
            "feature_fusion",
            &dataflow,
            ActionId(0),
            ActionId(1),
            DataContainerId(3),
        )
        .unwrap();
        let target = semantics.graph(execution.target).unwrap();
        let candidate = crate::apply_conv2d_relu_fusion(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        Fixture {
            semantics,
            execution,
            materialization,
            dataflow,
            transaction,
            candidate,
        }
    }

    #[test]
    fn cnn_resource_rebuild_is_exact_and_keeps_physical_claims_open() {
        let fixture = fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let record = rebuild_fusion_machine_open_resources(
            &fixture.candidate,
            &fixture.transaction,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let expected_work = BTreeMap::from([
            ("add".to_owned(), 789),
            ("multiply".to_owned(), 864),
            ("relu".to_owned(), 72),
        ]);
        assert_eq!(record.source().total_typed_work, expected_work);
        assert_eq!(record.transformed().total_typed_work, expected_work);
        assert!(record.work_preserved());
        assert_eq!(record.source().primitive_span, 82);
        assert_eq!(record.transformed().primitive_span, 82);
        assert!(record.primitive_span_preserved());
        assert_eq!(record.source().logical_boundary_event_count, 8);
        assert_eq!(record.transformed().logical_boundary_event_count, 6);
        assert_eq!(record.source().logical_boundary_payload_bytes, 4_712);
        assert_eq!(record.transformed().logical_boundary_payload_bytes, 3_560);
        assert_eq!(record.eliminated_logical_payload_bytes(), 1_152);
        assert_eq!(record.eliminated_logical_events(), 2);
        assert_eq!(record.source().sequential_logical_peak, Bytes(576));
        assert_eq!(record.transformed().sequential_logical_peak, Bytes(576));
        assert_eq!(record.transformed().total_declared_peak, Bytes(2_960));
        for closed in [
            RebuildComponent::Work,
            RebuildComponent::Span,
            RebuildComponent::PeakResidence,
            RebuildComponent::CriticalPath,
        ] {
            assert!(record
                .closed_obligations()
                .contains(&RewriteObligation::RebuildComponent(closed)));
        }
        for open in [
            RebuildComponent::Traffic,
            RebuildComponent::Messages,
            RebuildComponent::Workspace,
            RebuildComponent::Footprint,
            RebuildComponent::Makespan,
        ] {
            assert!(record
                .open_obligations()
                .contains(&RewriteObligation::RebuildComponent(open)));
        }
        audit_fusion_machine_open_resources(
            &record,
            &fixture.candidate,
            &fixture.transaction,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
    }

    #[test]
    fn fusion_resource_audit_rejects_tampering() {
        let fixture = fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let mut record = rebuild_fusion_machine_open_resources(
            &fixture.candidate,
            &fixture.transaction,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        record.id = Digest::ZERO;
        assert_eq!(
            audit_fusion_machine_open_resources(
                &record,
                &fixture.candidate,
                &fixture.transaction,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target,
                1_000_000,
                1_000_000,
            ),
            Err(FusionResourceError::StaleRecord)
        );
    }
}
