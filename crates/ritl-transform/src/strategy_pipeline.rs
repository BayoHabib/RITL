use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_fusion_strategy_step, audit_layout_strategy_step, audit_partition_schedule_strategy_step,
    audit_partition_service_strategy_step, audit_partition_transfer_strategy_step,
    audit_placement_strategy_step, audit_rematerialization_strategy_step,
    audit_tiling_strategy_step, audit_transfer_schedule_strategy_step,
    audit_transfer_strategy_step, FusionStrategyStep, LayoutStrategyStep, ObligationResolution,
    PartitionScheduleStrategyStep, PartitionServiceStrategyStep, PartitionTransferStrategyStep,
    PlacementStrategyStep, RematerializationStrategyStep, RewriteObligation,
    StrategyObligationEntry, StrategyStepKind, TilingStrategyStep, TransferScheduleStrategyStep,
    TransferStrategyStep,
};

pub const STRATEGY_PIPELINE_SCHEMA: &str = "ritl.strategy.pipeline/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopedObligationKey {
    pub introduced_by: Digest,
    pub obligation: RewriteObligation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopedObligationEntry {
    pub key: ScopedObligationKey,
    pub resolution: ObligationResolution,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrategyPhysicalState {
    pub layout: Option<Digest>,
    pub placement: Option<Digest>,
    pub movement: Option<Digest>,
    pub schedule: Option<Digest>,
    pub service: Option<Digest>,
}

impl StrategyPhysicalState {
    pub const EMPTY: Self = Self {
        layout: None,
        placement: None,
        movement: None,
        schedule: None,
        service: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrategyPipelineEdge {
    pub producer_step: Digest,
    pub consumer_step: Digest,
    pub dataflow_boundary: Digest,
    pub physical_boundary: StrategyPhysicalState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyStep {
    Fusion(FusionStrategyStep),
    Tiling(TilingStrategyStep),
    Rematerialization(RematerializationStrategyStep),
    Layout(LayoutStrategyStep),
    Placement(Box<PlacementStrategyStep>),
    Transfer(Box<TransferStrategyStep>),
    PartitionTransfer(Box<PartitionTransferStrategyStep>),
    TransferSchedule(Box<TransferScheduleStrategyStep>),
    PartitionSchedule(Box<PartitionScheduleStrategyStep>),
    PartitionService(Box<PartitionServiceStrategyStep>),
}

impl StrategyStep {
    #[must_use]
    pub const fn id(&self) -> Digest {
        match self {
            Self::Fusion(step) => step.id(),
            Self::Tiling(step) => step.id(),
            Self::Rematerialization(step) => step.id(),
            Self::Layout(step) => step.id(),
            Self::Placement(step) => step.id(),
            Self::Transfer(step) => step.id(),
            Self::PartitionTransfer(step) => step.id(),
            Self::TransferSchedule(step) => step.id(),
            Self::PartitionSchedule(step) => step.id(),
            Self::PartitionService(step) => step.id(),
        }
    }

    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Fusion(step) => step.name(),
            Self::Tiling(step) => step.name(),
            Self::Rematerialization(step) => step.name(),
            Self::Layout(step) => step.name(),
            Self::Placement(step) => step.name(),
            Self::Transfer(step) => step.name(),
            Self::PartitionTransfer(step) => step.name(),
            Self::TransferSchedule(step) => step.name(),
            Self::PartitionSchedule(step) => step.name(),
            Self::PartitionService(step) => step.name(),
        }
    }

    #[must_use]
    pub const fn kind(&self) -> StrategyStepKind {
        match self {
            Self::Fusion(step) => step.kind(),
            Self::Tiling(step) => step.kind(),
            Self::Rematerialization(step) => step.kind(),
            Self::Layout(step) => step.kind(),
            Self::Placement(step) => step.kind(),
            Self::Transfer(step) => step.kind(),
            Self::PartitionTransfer(step) => step.kind(),
            Self::TransferSchedule(step) => step.kind(),
            Self::PartitionSchedule(step) => step.kind(),
            Self::PartitionService(step) => step.kind(),
        }
    }

    #[must_use]
    pub const fn source_dataflow(&self) -> Digest {
        match self {
            Self::Fusion(step) => step.source_dataflow(),
            Self::Tiling(step) => step.source_dataflow(),
            Self::Rematerialization(step) => step.source_dataflow(),
            Self::Layout(step) => step.source_dataflow(),
            Self::Placement(step) => step.source_dataflow(),
            Self::Transfer(step) => step.source_dataflow(),
            Self::PartitionTransfer(step) => step.source_dataflow(),
            Self::TransferSchedule(step) => step.source_dataflow(),
            Self::PartitionSchedule(step) => step.source_dataflow(),
            Self::PartitionService(step) => step.source_dataflow(),
        }
    }

    #[must_use]
    pub const fn output_dataflow(&self) -> Digest {
        match self {
            Self::Fusion(step) => step.output_dataflow(),
            Self::Tiling(step) => step.output_dataflow(),
            Self::Rematerialization(step) => step.output_dataflow(),
            Self::Layout(step) => step.output_dataflow(),
            Self::Placement(step) => step.output_dataflow(),
            Self::Transfer(step) => step.output_dataflow(),
            Self::PartitionTransfer(step) => step.output_dataflow(),
            Self::TransferSchedule(step) => step.output_dataflow(),
            Self::PartitionSchedule(step) => step.output_dataflow(),
            Self::PartitionService(step) => step.output_dataflow(),
        }
    }

    #[must_use]
    pub const fn source_physical_state(&self) -> StrategyPhysicalState {
        match self {
            Self::Fusion(_) | Self::Tiling(_) | Self::Rematerialization(_) | Self::Layout(_) => {
                StrategyPhysicalState::EMPTY
            }
            Self::Placement(step) => StrategyPhysicalState {
                layout: Some(step.candidate().source_layout().id()),
                placement: None,
                movement: None,
                schedule: None,
                service: None,
            },
            Self::Transfer(step) => StrategyPhysicalState {
                layout: Some(step.candidate().source_placement().source_layout().id()),
                placement: Some(step.candidate().source_placement().id()),
                movement: None,
                schedule: None,
                service: None,
            },
            Self::PartitionTransfer(step) => StrategyPhysicalState {
                layout: Some(step.candidate().source_placement().source_layout().id()),
                placement: Some(step.candidate().source_placement().id()),
                movement: None,
                schedule: None,
                service: None,
            },
            Self::TransferSchedule(step) => StrategyPhysicalState {
                layout: Some(
                    step.candidate()
                        .source_transfer()
                        .source_placement()
                        .source_layout()
                        .id(),
                ),
                placement: Some(step.candidate().source_transfer().source_placement().id()),
                movement: Some(step.candidate().source_transfer().id()),
                schedule: None,
                service: None,
            },
            Self::PartitionSchedule(step) => StrategyPhysicalState {
                layout: Some(
                    step.candidate()
                        .source_partition()
                        .source_placement()
                        .source_layout()
                        .id(),
                ),
                placement: Some(step.candidate().source_partition().source_placement().id()),
                movement: Some(step.candidate().source_partition().id()),
                schedule: None,
                service: None,
            },
            Self::PartitionService(step) => StrategyPhysicalState {
                layout: Some(
                    step.candidate()
                        .source_schedule()
                        .source_partition()
                        .source_placement()
                        .source_layout()
                        .id(),
                ),
                placement: Some(
                    step.candidate()
                        .source_schedule()
                        .source_partition()
                        .source_placement()
                        .id(),
                ),
                movement: Some(step.candidate().source_schedule().source_partition().id()),
                schedule: Some(step.candidate().source_schedule().id()),
                service: None,
            },
        }
    }

    #[must_use]
    pub const fn output_physical_state(&self) -> StrategyPhysicalState {
        match self {
            Self::Fusion(_) | Self::Tiling(_) | Self::Rematerialization(_) => {
                StrategyPhysicalState::EMPTY
            }
            Self::Layout(step) => StrategyPhysicalState {
                layout: Some(step.candidate().id()),
                placement: None,
                movement: None,
                schedule: None,
                service: None,
            },
            Self::Placement(step) => StrategyPhysicalState {
                layout: Some(step.candidate().source_layout().id()),
                placement: Some(step.candidate().id()),
                movement: None,
                schedule: None,
                service: None,
            },
            Self::Transfer(step) => StrategyPhysicalState {
                layout: Some(step.candidate().source_placement().source_layout().id()),
                placement: Some(step.candidate().source_placement().id()),
                movement: Some(step.candidate().id()),
                schedule: None,
                service: None,
            },
            Self::PartitionTransfer(step) => StrategyPhysicalState {
                layout: Some(step.candidate().source_placement().source_layout().id()),
                placement: Some(step.candidate().source_placement().id()),
                movement: Some(step.candidate().id()),
                schedule: None,
                service: None,
            },
            Self::TransferSchedule(step) => StrategyPhysicalState {
                layout: Some(
                    step.candidate()
                        .source_transfer()
                        .source_placement()
                        .source_layout()
                        .id(),
                ),
                placement: Some(step.candidate().source_transfer().source_placement().id()),
                movement: Some(step.candidate().source_transfer().id()),
                schedule: Some(step.candidate().id()),
                service: None,
            },
            Self::PartitionSchedule(step) => StrategyPhysicalState {
                layout: Some(
                    step.candidate()
                        .source_partition()
                        .source_placement()
                        .source_layout()
                        .id(),
                ),
                placement: Some(step.candidate().source_partition().source_placement().id()),
                movement: Some(step.candidate().source_partition().id()),
                schedule: Some(step.candidate().id()),
                service: None,
            },
            Self::PartitionService(step) => StrategyPhysicalState {
                layout: Some(
                    step.candidate()
                        .source_schedule()
                        .source_partition()
                        .source_placement()
                        .source_layout()
                        .id(),
                ),
                placement: Some(
                    step.candidate()
                        .source_schedule()
                        .source_partition()
                        .source_placement()
                        .id(),
                ),
                movement: Some(step.candidate().source_schedule().source_partition().id()),
                schedule: Some(step.candidate().source_schedule().id()),
                service: Some(step.candidate().id()),
            },
        }
    }

    #[must_use]
    pub fn obligations(&self) -> &[StrategyObligationEntry] {
        match self {
            Self::Fusion(step) => step.obligations(),
            Self::Tiling(step) => step.obligations(),
            Self::Rematerialization(step) => step.obligations(),
            Self::Layout(step) => step.obligations(),
            Self::Placement(step) => step.obligations(),
            Self::Transfer(step) => step.obligations(),
            Self::PartitionTransfer(step) => step.obligations(),
            Self::TransferSchedule(step) => step.obligations(),
            Self::PartitionSchedule(step) => step.obligations(),
            Self::PartitionService(step) => step.obligations(),
        }
    }

    #[must_use]
    pub const fn final_closed_obligations(&self) -> &BTreeSet<RewriteObligation> {
        match self {
            Self::Fusion(step) => step.final_closed_obligations(),
            Self::Tiling(step) => step.final_closed_obligations(),
            Self::Rematerialization(step) => step.final_closed_obligations(),
            Self::Layout(step) => step.final_closed_obligations(),
            Self::Placement(step) => step.final_closed_obligations(),
            Self::Transfer(step) => step.final_closed_obligations(),
            Self::PartitionTransfer(step) => step.final_closed_obligations(),
            Self::TransferSchedule(step) => step.final_closed_obligations(),
            Self::PartitionSchedule(step) => step.final_closed_obligations(),
            Self::PartitionService(step) => step.final_closed_obligations(),
        }
    }

    #[must_use]
    pub const fn final_open_obligations(&self) -> &BTreeSet<RewriteObligation> {
        match self {
            Self::Fusion(step) => step.final_open_obligations(),
            Self::Tiling(step) => step.final_open_obligations(),
            Self::Rematerialization(step) => step.final_open_obligations(),
            Self::Layout(step) => step.final_open_obligations(),
            Self::Placement(step) => step.final_open_obligations(),
            Self::Transfer(step) => step.final_open_obligations(),
            Self::PartitionTransfer(step) => step.final_open_obligations(),
            Self::TransferSchedule(step) => step.final_open_obligations(),
            Self::PartitionSchedule(step) => step.final_open_obligations(),
            Self::PartitionService(step) => step.final_open_obligations(),
        }
    }

    #[must_use]
    pub const fn output_execution(&self) -> &ExecutionGraph {
        match self {
            Self::Fusion(step) => step.candidate().execution(),
            Self::Tiling(step) => step.candidate().execution(),
            Self::Rematerialization(step) => step.candidate().execution(),
            Self::Layout(step) => step.candidate().execution(),
            Self::Placement(step) => step.candidate().execution(),
            Self::Transfer(step) => step.candidate().execution(),
            Self::PartitionTransfer(step) => step.candidate().execution(),
            Self::TransferSchedule(step) => step.candidate().execution(),
            Self::PartitionSchedule(step) => step.candidate().execution(),
            Self::PartitionService(step) => step.candidate().execution(),
        }
    }

    #[must_use]
    pub const fn output_materialization(&self) -> &MaterializationIr {
        match self {
            Self::Fusion(step) => step.candidate().materialization(),
            Self::Tiling(step) => step.candidate().materialization(),
            Self::Rematerialization(step) => step.candidate().materialization(),
            Self::Layout(step) => step.candidate().materialization(),
            Self::Placement(step) => step.candidate().materialization(),
            Self::Transfer(step) => step.candidate().materialization(),
            Self::PartitionTransfer(step) => step.candidate().materialization(),
            Self::TransferSchedule(step) => step.candidate().materialization(),
            Self::PartitionSchedule(step) => step.candidate().materialization(),
            Self::PartitionService(step) => step.candidate().materialization(),
        }
    }

    #[must_use]
    pub const fn output_dataflow_graph(&self) -> &DataflowGraph {
        match self {
            Self::Fusion(step) => step.candidate().dataflow(),
            Self::Tiling(step) => step.candidate().dataflow(),
            Self::Rematerialization(step) => step.candidate().dataflow(),
            Self::Layout(step) => step.candidate().dataflow(),
            Self::Placement(step) => step.candidate().dataflow(),
            Self::Transfer(step) => step.candidate().dataflow(),
            Self::PartitionTransfer(step) => step.candidate().dataflow(),
            Self::TransferSchedule(step) => step.candidate().dataflow(),
            Self::PartitionSchedule(step) => step.candidate().dataflow(),
            Self::PartitionService(step) => step.candidate().dataflow(),
        }
    }
}

impl From<FusionStrategyStep> for StrategyStep {
    fn from(value: FusionStrategyStep) -> Self {
        Self::Fusion(value)
    }
}

impl From<TilingStrategyStep> for StrategyStep {
    fn from(value: TilingStrategyStep) -> Self {
        Self::Tiling(value)
    }
}

impl From<RematerializationStrategyStep> for StrategyStep {
    fn from(value: RematerializationStrategyStep) -> Self {
        Self::Rematerialization(value)
    }
}

impl From<LayoutStrategyStep> for StrategyStep {
    fn from(value: LayoutStrategyStep) -> Self {
        Self::Layout(value)
    }
}

impl From<PlacementStrategyStep> for StrategyStep {
    fn from(value: PlacementStrategyStep) -> Self {
        Self::Placement(Box::new(value))
    }
}

impl From<TransferStrategyStep> for StrategyStep {
    fn from(value: TransferStrategyStep) -> Self {
        Self::Transfer(Box::new(value))
    }
}

impl From<PartitionTransferStrategyStep> for StrategyStep {
    fn from(value: PartitionTransferStrategyStep) -> Self {
        Self::PartitionTransfer(Box::new(value))
    }
}

impl From<TransferScheduleStrategyStep> for StrategyStep {
    fn from(value: TransferScheduleStrategyStep) -> Self {
        Self::TransferSchedule(Box::new(value))
    }
}

impl From<PartitionScheduleStrategyStep> for StrategyStep {
    fn from(value: PartitionScheduleStrategyStep) -> Self {
        Self::PartitionSchedule(Box::new(value))
    }
}

impl From<PartitionServiceStrategyStep> for StrategyStep {
    fn from(value: PartitionServiceStrategyStep) -> Self {
        Self::PartitionService(Box::new(value))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyPipeline {
    schema: &'static str,
    id: Digest,
    name: String,
    steps: Vec<StrategyStep>,
    source_dataflow: Digest,
    output_dataflow: Digest,
    source_physical_state: StrategyPhysicalState,
    output_physical_state: StrategyPhysicalState,
    edges: Vec<StrategyPipelineEdge>,
    scoped_obligations: Vec<ScopedObligationEntry>,
    closed_scoped_obligations: BTreeSet<ScopedObligationKey>,
    open_scoped_obligations: BTreeSet<ScopedObligationKey>,
}

pub type FusionStrategyPipeline = StrategyPipeline;

impl StrategyPipeline {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }

    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn steps(&self) -> &[StrategyStep] {
        &self.steps
    }

    #[must_use]
    pub const fn source_dataflow(&self) -> Digest {
        self.source_dataflow
    }

    #[must_use]
    pub const fn output_dataflow(&self) -> Digest {
        self.output_dataflow
    }

    #[must_use]
    pub const fn source_physical_state(&self) -> StrategyPhysicalState {
        self.source_physical_state
    }

    #[must_use]
    pub const fn output_physical_state(&self) -> StrategyPhysicalState {
        self.output_physical_state
    }

    #[must_use]
    pub fn edges(&self) -> &[StrategyPipelineEdge] {
        &self.edges
    }

    #[must_use]
    pub fn scoped_obligations(&self) -> &[ScopedObligationEntry] {
        &self.scoped_obligations
    }

    #[must_use]
    pub const fn closed_scoped_obligations(&self) -> &BTreeSet<ScopedObligationKey> {
        &self.closed_scoped_obligations
    }

    #[must_use]
    pub const fn open_scoped_obligations(&self) -> &BTreeSet<ScopedObligationKey> {
        &self.open_scoped_obligations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyPipelineError {
    EmptyName,
    EmptyPipeline,
    DuplicateStep {
        step: usize,
    },
    PhysicalBoundaryMismatch {
        edge: usize,
        expected: Digest,
        found: Digest,
    },
    BoundaryMismatch {
        edge: usize,
        expected: Digest,
        found: Digest,
    },
    InitialBoundaryMismatch {
        expected: Digest,
        found: Digest,
    },
    InitialPhysicalBoundaryMismatch {
        found: Digest,
    },
    StepAudit {
        step: usize,
        error: String,
    },
    InconsistentScopedObligations,
    StalePipeline,
}

impl fmt::Display for StrategyPipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "strategy pipeline name must not be empty"),
            Self::EmptyPipeline => write!(f, "strategy pipeline must contain at least one step"),
            Self::DuplicateStep { step } => {
                write!(
                    f,
                    "strategy pipeline step {step} duplicates an earlier step"
                )
            }
            Self::PhysicalBoundaryMismatch {
                edge,
                expected,
                found,
            } => write!(
                f,
                "strategy pipeline physical edge {edge} is discontinuous: expected state {expected}, found state {found}"
            ),
            Self::BoundaryMismatch {
                edge,
                expected,
                found,
            } => write!(
                f,
                "strategy pipeline edge {edge} is discontinuous: expected {expected}, found {found}"
            ),
            Self::InitialBoundaryMismatch { expected, found } => write!(
                f,
                "strategy pipeline has another initial dataflow: expected {expected}, found {found}"
            ),
            Self::InitialPhysicalBoundaryMismatch { found } => write!(
                f,
                "strategy pipeline requires an empty initial physical state, found state {found}"
            ),
            Self::StepAudit { step, error } => {
                write!(f, "strategy pipeline step {step} failed audit: {error}")
            }
            Self::InconsistentScopedObligations => {
                write!(
                    f,
                    "strategy pipeline scoped obligation state is inconsistent"
                )
            }
            Self::StalePipeline => {
                write!(f, "strategy pipeline differs from canonical reconstruction")
            }
        }
    }
}

impl std::error::Error for StrategyPipelineError {}

pub fn compose_fusion_strategy_pipeline(
    name: &str,
    steps: &[FusionStrategyStep],
) -> Result<FusionStrategyPipeline, StrategyPipelineError> {
    let steps = steps
        .iter()
        .cloned()
        .map(StrategyStep::Fusion)
        .collect::<Vec<_>>();
    compose_strategy_pipeline(name, &steps)
}

pub fn compose_strategy_pipeline(
    name: &str,
    steps: &[StrategyStep],
) -> Result<FusionStrategyPipeline, StrategyPipelineError> {
    if name.trim().is_empty() {
        return Err(StrategyPipelineError::EmptyName);
    }
    let Some(first) = steps.first() else {
        return Err(StrategyPipelineError::EmptyPipeline);
    };
    let last = steps.last().ok_or(StrategyPipelineError::EmptyPipeline)?;
    if first.source_physical_state() != StrategyPhysicalState::EMPTY {
        return Err(StrategyPipelineError::InitialPhysicalBoundaryMismatch {
            found: physical_state_identity(first.source_physical_state()),
        });
    }
    let mut ids = BTreeSet::new();
    for (index, step) in steps.iter().enumerate() {
        if !ids.insert(step.id()) {
            return Err(StrategyPipelineError::DuplicateStep { step: index });
        }
    }

    let mut edges = Vec::with_capacity(steps.len().saturating_sub(1));
    for (index, pair) in steps.windows(2).enumerate() {
        let expected = pair[0].output_dataflow();
        let found = pair[1].source_dataflow();
        if expected != found {
            return Err(StrategyPipelineError::BoundaryMismatch {
                edge: index,
                expected,
                found,
            });
        }
        let expected_physical = pair[0].output_physical_state();
        let found_physical = pair[1].source_physical_state();
        if expected_physical != found_physical {
            return Err(StrategyPipelineError::PhysicalBoundaryMismatch {
                edge: index,
                expected: physical_state_identity(expected_physical),
                found: physical_state_identity(found_physical),
            });
        }
        edges.push(StrategyPipelineEdge {
            producer_step: pair[0].id(),
            consumer_step: pair[1].id(),
            dataflow_boundary: expected,
            physical_boundary: expected_physical,
        });
    }

    let mut scoped_obligations = Vec::new();
    let mut closed_scoped_obligations = BTreeSet::new();
    let mut open_scoped_obligations = BTreeSet::new();
    for step in steps {
        for entry in step.obligations() {
            let key = ScopedObligationKey {
                introduced_by: step.id(),
                obligation: entry.obligation,
            };
            let inserted = match entry.resolution {
                ObligationResolution::Closed { .. } => closed_scoped_obligations.insert(key),
                ObligationResolution::Open => open_scoped_obligations.insert(key),
            };
            if !inserted {
                return Err(StrategyPipelineError::InconsistentScopedObligations);
            }
            scoped_obligations.push(ScopedObligationEntry {
                key,
                resolution: entry.resolution.clone(),
            });
        }
    }
    if !closed_scoped_obligations.is_disjoint(&open_scoped_obligations)
        || closed_scoped_obligations.len() + open_scoped_obligations.len()
            != scoped_obligations.len()
    {
        return Err(StrategyPipelineError::InconsistentScopedObligations);
    }

    let mut pipeline = FusionStrategyPipeline {
        schema: STRATEGY_PIPELINE_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        steps: steps.to_vec(),
        source_dataflow: first.source_dataflow(),
        output_dataflow: last.output_dataflow(),
        source_physical_state: first.source_physical_state(),
        output_physical_state: last.output_physical_state(),
        edges,
        scoped_obligations,
        closed_scoped_obligations,
        open_scoped_obligations,
    };
    pipeline.id = strategy_pipeline_fingerprint(&pipeline);
    Ok(pipeline)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_fusion_strategy_pipeline(
    pipeline: &FusionStrategyPipeline,
    initial_execution: &ExecutionGraph,
    initial_materialization: &MaterializationIr,
    initial_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), StrategyPipelineError> {
    audit_strategy_pipeline(
        pipeline,
        initial_execution,
        initial_materialization,
        initial_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn audit_strategy_pipeline(
    pipeline: &FusionStrategyPipeline,
    initial_execution: &ExecutionGraph,
    initial_materialization: &MaterializationIr,
    initial_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), StrategyPipelineError> {
    let initial_fingerprint = dataflow_graph_fingerprint(initial_dataflow);
    if pipeline.source_dataflow != initial_fingerprint {
        return Err(StrategyPipelineError::InitialBoundaryMismatch {
            expected: pipeline.source_dataflow,
            found: initial_fingerprint,
        });
    }

    let mut source_execution = initial_execution;
    let mut source_materialization = initial_materialization;
    let mut source_dataflow = initial_dataflow;
    let mut physical_state = StrategyPhysicalState::EMPTY;
    for (index, step) in pipeline.steps.iter().enumerate() {
        let found = dataflow_graph_fingerprint(source_dataflow);
        if step.source_dataflow() != found {
            return Err(StrategyPipelineError::BoundaryMismatch {
                edge: index.saturating_sub(1),
                expected: step.source_dataflow(),
                found,
            });
        }
        if step.source_physical_state() != physical_state {
            return Err(StrategyPipelineError::PhysicalBoundaryMismatch {
                edge: index.saturating_sub(1),
                expected: physical_state_identity(step.source_physical_state()),
                found: physical_state_identity(physical_state),
            });
        }
        match step {
            StrategyStep::Fusion(step) => audit_fusion_strategy_step(
                step,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::Tiling(step) => audit_tiling_strategy_step(
                step,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::Rematerialization(step) => audit_rematerialization_strategy_step(
                step,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::Layout(step) => audit_layout_strategy_step(
                step,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::Placement(step) => audit_placement_strategy_step(
                step,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::Transfer(step) => audit_transfer_strategy_step(
                step,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::PartitionTransfer(step) => audit_partition_transfer_strategy_step(
                step,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::TransferSchedule(step) => audit_transfer_schedule_strategy_step(
                step,
                step.candidate().transfer_transaction(),
                step.candidate().source_transfer(),
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::PartitionSchedule(step) => audit_partition_schedule_strategy_step(
                step,
                step.candidate().partition_transaction(),
                step.candidate().source_partition(),
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
            StrategyStep::PartitionService(step) => audit_partition_service_strategy_step(
                step,
                step.candidate().schedule_transaction(),
                step.candidate().source_schedule(),
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| StrategyPipelineError::StepAudit {
                step: index,
                error: error.to_string(),
            })?,
        }
        source_execution = step.output_execution();
        source_materialization = step.output_materialization();
        source_dataflow = step.output_dataflow_graph();
        physical_state = step.output_physical_state();
    }

    let expected = compose_strategy_pipeline(&pipeline.name, &pipeline.steps)?;
    if *pipeline != expected || pipeline.id != strategy_pipeline_fingerprint(pipeline) {
        return Err(StrategyPipelineError::StalePipeline);
    }
    Ok(())
}

#[must_use]
pub fn dump_fusion_strategy_pipeline(pipeline: &FusionStrategyPipeline) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY PIPELINE {}", pipeline.name);
    let _ = writeln!(output, "schema: {}", pipeline.schema);
    let _ = writeln!(output, "id: {}", pipeline.id);
    let _ = writeln!(output, "steps: {}", pipeline.steps.len());
    let _ = writeln!(output, "source_dataflow: {}", pipeline.source_dataflow);
    let _ = writeln!(output, "output_dataflow: {}", pipeline.output_dataflow);
    let _ = writeln!(
        output,
        "source_physical_state: {}",
        physical_state_name(pipeline.source_physical_state)
    );
    let _ = writeln!(
        output,
        "output_physical_state: {}",
        physical_state_name(pipeline.output_physical_state)
    );
    for (index, step) in pipeline.steps.iter().enumerate() {
        let _ = writeln!(
            output,
            "step {index}: {} ({}) [{}] {} -> {}, closed={}, open={}",
            step.name(),
            strategy_kind_name(step.kind()),
            step.id(),
            step.source_dataflow(),
            step.output_dataflow(),
            step.final_closed_obligations().len(),
            step.final_open_obligations().len()
        );
        if let StrategyStep::TransferSchedule(step) = step {
            let _ = writeln!(
                output,
                "  augmented_schedule: makespan={}, episodes={}, no_teleportation_paths={}, capacity_feasible={}",
                step.candidate().schedule().makespan,
                step.candidate().residence().episodes.len(),
                step.resources().no_teleportation_path_count(),
                step.resources().capacity_feasible()
            );
        }
        if let StrategyStep::PartitionSchedule(step) = step {
            let peaks = step
                .resources()
                .store_peaks()
                .iter()
                .map(|peak| {
                    format!(
                        "store{}:{}/{}B",
                        peak.store.0, peak.peak_bytes, peak.capacity_bytes
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let _ = writeln!(
                output,
                "  fragment_schedule: makespan={}, timed_hops={}, episodes={}, no_teleportation_paths={}, peaks={}, capacity_feasible={}",
                step.resources().makespan(),
                step.resources().timed_hop_count(),
                step.candidate().episodes().len(),
                step.resources().fragment_path_count(),
                peaks,
                step.resources().capacity_feasible()
            );
        }
        if let StrategyStep::PartitionService(step) = step {
            let models = step
                .candidate()
                .services()
                .iter()
                .map(|service| {
                    format!(
                        "link{}:startup={},rate={}B/{}t,exclusive={}",
                        service.link.0,
                        service.model.startup,
                        service.model.payload_bytes,
                        service.model.time_units,
                        service.model.exclusive
                    )
                })
                .collect::<Vec<_>>()
                .join(";");
            let peaks = step
                .resources()
                .store_peaks()
                .iter()
                .map(|peak| {
                    let times = peak
                        .peak_times
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("|");
                    format!(
                        "store{}:{}/{}B@{}",
                        peak.store.0, peak.peak_bytes, peak.capacity_bytes, times
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let modeled_capacity = step
                .resources()
                .modeled_capacity_feasible()
                .map_or_else(|| "open".to_owned(), |value| value.to_string());
            let _ = writeln!(
                output,
                "  partition_service: models=[{}], modeled_makespan={}, modeled_episodes={}, modeled_peaks={}, modeled_capacity_feasible={}, evidence={}, modeled_peak_residence={}",
                models,
                step.resources().modeled_makespan(),
                step.candidate().modeled_episodes().len(),
                peaks,
                modeled_capacity,
                step.resources().evidence_source(),
                if step.resources().modeled_capacity_feasible().is_some() {
                    "closed"
                } else {
                    "open"
                }
            );
            if let Some(calibration) = step.candidate().calibration() {
                let _ = writeln!(
                    output,
                    "  calibration: id={}, label={}, samples={}, evidence_commitment={}",
                    calibration.id(),
                    calibration.label(),
                    calibration.sample_count(),
                    calibration.evidence_commitment()
                );
            }
        }
    }
    for (index, edge) in pipeline.edges.iter().enumerate() {
        let _ = writeln!(
            output,
            "edge {index}: {} -> {} @ {}, physical={}",
            edge.producer_step,
            edge.consumer_step,
            edge.dataflow_boundary,
            physical_state_name(edge.physical_boundary)
        );
    }
    let _ = writeln!(
        output,
        "closed_scoped_obligations: {}",
        pipeline.closed_scoped_obligations.len()
    );
    let _ = writeln!(
        output,
        "open_scoped_obligations: {}",
        pipeline.open_scoped_obligations.len()
    );
    let _ = writeln!(output, "audit_status: canonical-and-continuous");
    let _ = writeln!(output, "pipeline_status: partial");
    output
}

const fn strategy_kind_name(kind: StrategyStepKind) -> &'static str {
    match kind {
        StrategyStepKind::FuseConv2dRelu => "fuse-conv2d-relu",
        StrategyStepKind::TileAdd => "tile-add",
        StrategyStepKind::RematerializeRelu => "rematerialize-relu",
        StrategyStepKind::TransposeLayout => "transpose-layout",
        StrategyStepKind::PlaceLayout => "place-layout",
        StrategyStepKind::TransferPlacement => "transfer-placement",
        StrategyStepKind::PartitionTransfer => "partition-transfer",
        StrategyStepKind::ScheduleTransfer => "schedule-transfer",
        StrategyStepKind::SchedulePartitionTransfer => "schedule-partition-transfer",
        StrategyStepKind::ModelPartitionService => "model-partition-service",
    }
}

fn physical_state_name(state: StrategyPhysicalState) -> String {
    format!(
        "layout={},placement={},movement={},schedule={},service={}",
        state
            .layout
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
        state
            .placement
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
        state
            .movement
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
        state
            .schedule
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
        state
            .service
            .map_or_else(|| "none".to_owned(), |id| id.to_string())
    )
}

fn fingerprint_physical_state(
    bytes: &mut CanonicalBytes,
    prefix: &str,
    state: StrategyPhysicalState,
) {
    bytes.field_str(
        &format!("{prefix}.layout"),
        &state
            .layout
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
    );
    bytes.field_str(
        &format!("{prefix}.placement"),
        &state
            .placement
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
    );
    bytes.field_str(
        &format!("{prefix}.movement"),
        &state
            .movement
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
    );
    bytes.field_str(
        &format!("{prefix}.schedule"),
        &state
            .schedule
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
    );
    bytes.field_str(
        &format!("{prefix}.service"),
        &state
            .service
            .map_or_else(|| "none".to_owned(), |id| id.to_string()),
    );
}

fn physical_state_identity(state: StrategyPhysicalState) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.physical-state/1");
    fingerprint_physical_state(&mut bytes, "state", state);
    bytes.finish()
}

fn strategy_pipeline_fingerprint(pipeline: &StrategyPipeline) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_PIPELINE_SCHEMA);
    bytes.field_str("name", &pipeline.name);
    bytes.field_digest("source_dataflow", pipeline.source_dataflow);
    bytes.field_digest("output_dataflow", pipeline.output_dataflow);
    fingerprint_physical_state(
        &mut bytes,
        "source_physical_state",
        pipeline.source_physical_state,
    );
    fingerprint_physical_state(
        &mut bytes,
        "output_physical_state",
        pipeline.output_physical_state,
    );
    for (index, step) in pipeline.steps.iter().enumerate() {
        bytes.field_digest(&format!("step.{index}"), step.id());
    }
    for (index, edge) in pipeline.edges.iter().enumerate() {
        bytes.field_digest(&format!("edge.{index}.producer"), edge.producer_step);
        bytes.field_digest(&format!("edge.{index}.consumer"), edge.consumer_step);
        bytes.field_digest(&format!("edge.{index}.dataflow"), edge.dataflow_boundary);
        fingerprint_physical_state(
            &mut bytes,
            &format!("edge.{index}.physical"),
            edge.physical_boundary,
        );
    }
    for (index, entry) in pipeline.scoped_obligations.iter().enumerate() {
        bytes.field_digest(
            &format!("obligation.{index}.introduced_by"),
            entry.key.introduced_by,
        );
        bytes.field_str(
            &format!("obligation.{index}.kind"),
            &format!("{:?}", entry.key.obligation),
        );
        match entry.resolution {
            ObligationResolution::Closed { phase, evidence } => {
                bytes.field_str(
                    &format!("obligation.{index}.state"),
                    &format!("closed:{phase:?}"),
                );
                bytes.field_digest(&format!("obligation.{index}.evidence"), evidence);
            }
            ObligationResolution::Open => {
                bytes.field_str(&format!("obligation.{index}.state"), "open");
            }
        }
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_dataflow::lower_registered_kernel_geometry;

    fn action_id(dataflow: &DataflowGraph, name: &str) -> ritl_hir::ActionId {
        dataflow
            .actions
            .iter()
            .find(|action| action.name == name)
            .expect("named action")
            .id
    }

    fn container_id(dataflow: &DataflowGraph, name: &str) -> ritl_dataflow::DataContainerId {
        dataflow
            .containers
            .iter()
            .find(|container| container.name == name)
            .expect("named container")
            .id
    }

    struct Fixture {
        semantics: ritl_semantics::SemanticProgram,
        execution: ExecutionGraph,
        materialization: MaterializationIr,
        dataflow: DataflowGraph,
        steps: Vec<FusionStrategyStep>,
    }

    fn fixture() -> Fixture {
        let source = include_str!("../../../examples/two_fusions_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "two_fusions_activations")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let target = semantics.graph(execution.target).unwrap();

        let transaction1 = crate::propose_fusion_transaction(
            "first fusion",
            &dataflow,
            action_id(&dataflow, "Conv1"),
            action_id(&dataflow, "Relu1"),
            container_id(&dataflow, "ex_z1"),
        )
        .unwrap();
        let candidate1 = crate::apply_conv2d_relu_fusion(
            &transaction1,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        let resources1 = crate::rebuild_fusion_machine_open_resources(
            &candidate1,
            &transaction1,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let step1 = crate::compose_fusion_strategy_step(
            "first fusion",
            &transaction1,
            &candidate1,
            &resources1,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let dataflow1 = candidate1.dataflow();
        let transaction2 = crate::propose_fusion_transaction(
            "second fusion",
            dataflow1,
            action_id(dataflow1, "Conv2"),
            action_id(dataflow1, "Relu2"),
            container_id(dataflow1, "ex_z2"),
        )
        .unwrap();
        let candidate2 = crate::apply_conv2d_relu_fusion(
            &transaction2,
            candidate1.execution(),
            candidate1.materialization(),
            candidate1.dataflow(),
            target,
        )
        .unwrap();
        let resources2 = crate::rebuild_fusion_machine_open_resources(
            &candidate2,
            &transaction2,
            candidate1.execution(),
            candidate1.materialization(),
            candidate1.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let step2 = crate::compose_fusion_strategy_step(
            "second fusion",
            &transaction2,
            &candidate2,
            &resources2,
            candidate1.execution(),
            candidate1.materialization(),
            candidate1.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        Fixture {
            semantics,
            execution,
            materialization,
            dataflow,
            steps: vec![step1, step2],
        }
    }

    struct HeterogeneousFixture {
        semantics: ritl_semantics::SemanticProgram,
        execution: ExecutionGraph,
        materialization: MaterializationIr,
        dataflow: DataflowGraph,
        steps: Vec<StrategyStep>,
    }

    fn heterogeneous_fixture() -> HeterogeneousFixture {
        let source = include_str!("../../../examples/fusion_tiling_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "fusion_tiling_values")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let target = semantics.graph(execution.target).unwrap();

        let fusion_transaction = crate::propose_fusion_transaction(
            "fuse conv relu",
            &dataflow,
            action_id(&dataflow, "Conv"),
            action_id(&dataflow, "Relu"),
            container_id(&dataflow, "ex_z"),
        )
        .unwrap();
        let fusion_candidate = crate::apply_conv2d_relu_fusion(
            &fusion_transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        let fusion_resources = crate::rebuild_fusion_machine_open_resources(
            &fusion_candidate,
            &fusion_transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let fusion_step = crate::compose_fusion_strategy_step(
            "fuse conv relu",
            &fusion_transaction,
            &fusion_candidate,
            &fusion_resources,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let tiling_transaction = crate::propose_add_tiling_transaction(
            "tile add twice",
            fusion_candidate.dataflow(),
            action_id(fusion_candidate.dataflow(), "Add"),
            2,
        )
        .unwrap();
        let tiling_candidate = crate::apply_add_tiling(
            &tiling_transaction,
            fusion_candidate.execution(),
            fusion_candidate.materialization(),
            fusion_candidate.dataflow(),
            target,
        )
        .unwrap();
        let tiling_resources = crate::rebuild_tiling_machine_open_resources(
            &tiling_candidate,
            &tiling_transaction,
            fusion_candidate.execution(),
            fusion_candidate.materialization(),
            fusion_candidate.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        assert!(tiling_resources.work_preserved());
        assert!(!tiling_resources.primitive_span_preserved());
        let tiling_step = crate::compose_tiling_strategy_step(
            "tile add twice",
            &tiling_transaction,
            &tiling_candidate,
            &tiling_resources,
            fusion_candidate.execution(),
            fusion_candidate.materialization(),
            fusion_candidate.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        HeterogeneousFixture {
            semantics,
            execution,
            materialization,
            dataflow,
            steps: vec![fusion_step.into(), tiling_step.into()],
        }
    }

    #[test]
    fn two_fusions_form_a_continuous_audited_pipeline() {
        let fixture = fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let pipeline = compose_fusion_strategy_pipeline("two fusions", &fixture.steps).unwrap();
        assert_eq!(pipeline.schema(), STRATEGY_PIPELINE_SCHEMA);
        assert_eq!(pipeline.steps().len(), 2);
        assert_eq!(pipeline.edges().len(), 1);
        assert_eq!(
            pipeline.edges()[0].dataflow_boundary,
            fixture.steps[0].output_dataflow()
        );
        assert_eq!(
            fixture.steps[0].output_dataflow(),
            fixture.steps[1].source_dataflow()
        );
        assert_eq!(pipeline.scoped_obligations().len(), 52);
        assert_eq!(pipeline.closed_scoped_obligations().len(), 32);
        assert_eq!(pipeline.open_scoped_obligations().len(), 20);
        let open_traffic = pipeline
            .open_scoped_obligations()
            .iter()
            .filter(|entry| {
                entry.obligation
                    == RewriteObligation::RebuildComponent(crate::RebuildComponent::Traffic)
            })
            .count();
        assert_eq!(open_traffic, 2);
        assert_ne!(pipeline.source_dataflow(), pipeline.output_dataflow());
        assert_eq!(pipeline.steps()[1].output_execution().actions.len(), 2);
        assert_eq!(pipeline.steps()[1].output_materialization().values.len(), 2);
        audit_fusion_strategy_pipeline(
            &pipeline,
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
    fn pipeline_rejects_discontinuity_and_tampering() {
        let fixture = fixture();
        assert!(matches!(
            compose_fusion_strategy_pipeline(
                "discontinuous",
                &[fixture.steps[1].clone(), fixture.steps[0].clone()]
            ),
            Err(StrategyPipelineError::BoundaryMismatch { .. })
        ));

        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let mut pipeline = compose_fusion_strategy_pipeline("two fusions", &fixture.steps).unwrap();
        pipeline.id = Digest::ZERO;
        assert_eq!(
            audit_fusion_strategy_pipeline(
                &pipeline,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target,
                1_000_000,
                1_000_000,
            ),
            Err(StrategyPipelineError::StalePipeline)
        );
    }

    #[test]
    fn fusion_then_tiling_forms_a_heterogeneous_pipeline() {
        let fixture = heterogeneous_fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let pipeline = compose_strategy_pipeline("fusion then tiling", &fixture.steps).unwrap();
        assert_eq!(pipeline.steps().len(), 2);
        assert_eq!(pipeline.steps()[0].kind(), StrategyStepKind::FuseConv2dRelu);
        assert_eq!(pipeline.steps()[1].kind(), StrategyStepKind::TileAdd);
        assert_eq!(pipeline.edges().len(), 1);
        assert_eq!(pipeline.scoped_obligations().len(), 52);
        assert_eq!(pipeline.closed_scoped_obligations().len(), 32);
        assert_eq!(pipeline.open_scoped_obligations().len(), 20);
        assert_eq!(pipeline.steps()[1].output_execution().actions.len(), 4);
        assert_eq!(pipeline.steps()[1].output_materialization().values.len(), 4);
        assert_eq!(
            pipeline.steps()[1]
                .output_execution()
                .actions
                .iter()
                .filter(|action| action.callee == "tile_add_partial")
                .count(),
            2
        );
        audit_strategy_pipeline(
            &pipeline,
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
    fn rematerialization_is_resource_accounted_and_pipeline_audited() {
        let source = include_str!("../../../examples/rematerialization_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "rematerialization_values")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let target = semantics.graph(execution.target).unwrap();
        let transaction = crate::propose_rematerialization_transaction(
            "rematerialize right",
            &dataflow,
            action_id(&dataflow, "Producer"),
            action_id(&dataflow, "Left"),
            action_id(&dataflow, "Right"),
            container_id(&dataflow, "ex_a"),
        )
        .unwrap();
        let candidate = crate::apply_rematerialization(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        let resources = crate::rebuild_rematerialization_machine_open_resources(
            &candidate,
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        assert_eq!(resources.added_typed_work().get("relu"), Some(&8));
        assert_eq!(resources.added_primitive_span(), 2);
        assert_eq!(resources.added_logical_payload_bytes(), 128);
        assert_eq!(resources.added_logical_events(), 2);
        assert_eq!(resources.source().sequential_logical_peak.0, 128);
        assert_eq!(resources.transformed().sequential_logical_peak.0, 128);

        let step = crate::compose_rematerialization_strategy_step(
            "rematerialize right",
            &transaction,
            &candidate,
            &resources,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let pipeline =
            compose_strategy_pipeline("one rematerialization", &[step.clone().into()]).unwrap();
        assert_eq!(pipeline.steps().len(), 1);
        assert_eq!(
            pipeline.steps()[0].kind(),
            StrategyStepKind::RematerializeRelu
        );
        assert_eq!(pipeline.closed_scoped_obligations().len(), 16);
        assert_eq!(pipeline.open_scoped_obligations().len(), 10);
        audit_strategy_pipeline(
            &pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let tiling_transaction = crate::propose_add_tiling_transaction(
            "tile join",
            candidate.dataflow(),
            action_id(candidate.dataflow(), "Join"),
            2,
        )
        .unwrap();
        let tiling_candidate = crate::apply_add_tiling(
            &tiling_transaction,
            candidate.execution(),
            candidate.materialization(),
            candidate.dataflow(),
            target,
        )
        .unwrap();
        let tiling_resources = crate::rebuild_tiling_machine_open_resources(
            &tiling_candidate,
            &tiling_transaction,
            candidate.execution(),
            candidate.materialization(),
            candidate.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let tiling_step = crate::compose_tiling_strategy_step(
            "tile join",
            &tiling_transaction,
            &tiling_candidate,
            &tiling_resources,
            candidate.execution(),
            candidate.materialization(),
            candidate.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let heterogeneous = compose_strategy_pipeline(
            "rematerialize then tile",
            &[step.into(), tiling_step.into()],
        )
        .unwrap();
        assert_eq!(heterogeneous.edges().len(), 1);
        assert_eq!(heterogeneous.steps()[1].kind(), StrategyStepKind::TileAdd);
        audit_strategy_pipeline(
            &heterogeneous,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
    }
}
