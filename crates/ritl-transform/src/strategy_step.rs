use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_fusion_machine_open_resources, AppliedFusionCandidate, FusionMachineOpenResources,
    FusionResourceError, RewriteObligation, RewriteTransaction,
};

pub const STRATEGY_STEP_SCHEMA: &str = "ritl.strategy.step/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyStepKind {
    FuseConv2dRelu,
    TileAdd,
    RematerializeRelu,
    TransposeLayout,
    PlaceLayout,
    TransferPlacement,
    PartitionTransfer,
    ScheduleTransfer,
    SchedulePartitionTransfer,
    ModelPartitionService,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StrategyPhase {
    ProposalValidated,
    CandidateRebuilt,
    ResourcesRebuilt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObligationResolution {
    Closed {
        phase: StrategyPhase,
        evidence: Digest,
    },
    Open,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyObligationEntry {
    pub obligation: RewriteObligation,
    pub resolution: ObligationResolution,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyTraceEvent {
    pub phase: StrategyPhase,
    pub input: Digest,
    pub output: Digest,
    pub closed_obligations: BTreeSet<RewriteObligation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionStrategyStep {
    schema: &'static str,
    id: Digest,
    name: String,
    kind: StrategyStepKind,
    source_dataflow: Digest,
    output_dataflow: Digest,
    transaction: RewriteTransaction,
    candidate: AppliedFusionCandidate,
    resources: FusionMachineOpenResources,
    trace: Vec<StrategyTraceEvent>,
    obligations: Vec<StrategyObligationEntry>,
    final_closed_obligations: BTreeSet<RewriteObligation>,
    final_open_obligations: BTreeSet<RewriteObligation>,
}

impl FusionStrategyStep {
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
    pub const fn kind(&self) -> StrategyStepKind {
        self.kind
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
    pub const fn transaction(&self) -> &RewriteTransaction {
        &self.transaction
    }

    #[must_use]
    pub const fn candidate(&self) -> &AppliedFusionCandidate {
        &self.candidate
    }

    #[must_use]
    pub const fn resources(&self) -> &FusionMachineOpenResources {
        &self.resources
    }

    #[must_use]
    pub fn trace(&self) -> &[StrategyTraceEvent] {
        &self.trace
    }

    #[must_use]
    pub fn obligations(&self) -> &[StrategyObligationEntry] {
        &self.obligations
    }

    #[must_use]
    pub const fn final_closed_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.final_closed_obligations
    }

    #[must_use]
    pub const fn final_open_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.final_open_obligations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyStepError {
    EmptyName,
    ResourceAudit(FusionResourceError),
    TransactionCandidateMismatch,
    CandidateResourceMismatch,
    SourceDataflowMismatch,
    InconsistentObligationState,
    StaleStep,
}

impl fmt::Display for StrategyStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "strategy step name must not be empty"),
            Self::ResourceAudit(error) => error.fmt(f),
            Self::TransactionCandidateMismatch => {
                write!(f, "strategy candidate is not derived from its transaction")
            }
            Self::CandidateResourceMismatch => {
                write!(f, "strategy resource record targets another candidate")
            }
            Self::SourceDataflowMismatch => {
                write!(f, "strategy transaction targets another source dataflow")
            }
            Self::InconsistentObligationState => {
                write!(f, "strategy obligation state is incomplete or non-monotone")
            }
            Self::StaleStep => write!(f, "strategy step differs from canonical reconstruction"),
        }
    }
}

impl std::error::Error for StrategyStepError {}

impl From<FusionResourceError> for StrategyStepError {
    fn from(value: FusionResourceError) -> Self {
        Self::ResourceAudit(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compose_fusion_strategy_step(
    name: &str,
    transaction: &RewriteTransaction,
    candidate: &AppliedFusionCandidate,
    resources: &FusionMachineOpenResources,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<FusionStrategyStep, StrategyStepError> {
    if name.trim().is_empty() {
        return Err(StrategyStepError::EmptyName);
    }
    audit_fusion_machine_open_resources(
        resources,
        candidate,
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )?;
    if candidate.source_transaction() != transaction.id() {
        return Err(StrategyStepError::TransactionCandidateMismatch);
    }
    if resources.fusion_candidate() != candidate.id() {
        return Err(StrategyStepError::CandidateResourceMismatch);
    }
    let source_dataflow_fingerprint = dataflow_graph_fingerprint(source_dataflow);
    if transaction.source_dataflow() != source_dataflow_fingerprint {
        return Err(StrategyStepError::SourceDataflowMismatch);
    }
    let initial = transaction.open_obligations();
    let final_closed = resources.closed_obligations();
    let final_open = resources.open_obligations();
    if !final_closed.is_disjoint(final_open)
        || final_closed
            .union(final_open)
            .copied()
            .collect::<BTreeSet<_>>()
            != *initial
        || !candidate.closed_obligations().is_subset(final_closed)
        || !candidate.open_obligations().is_superset(final_open)
    {
        return Err(StrategyStepError::InconsistentObligationState);
    }

    let candidate_closed = candidate.closed_obligations().clone();
    let resource_closed = final_closed
        .difference(&candidate_closed)
        .copied()
        .collect::<BTreeSet<_>>();
    let output_dataflow = dataflow_graph_fingerprint(candidate.dataflow());
    let trace = vec![
        StrategyTraceEvent {
            phase: StrategyPhase::ProposalValidated,
            input: source_dataflow_fingerprint,
            output: transaction.id(),
            closed_obligations: BTreeSet::new(),
        },
        StrategyTraceEvent {
            phase: StrategyPhase::CandidateRebuilt,
            input: transaction.id(),
            output: candidate.id(),
            closed_obligations: candidate_closed.clone(),
        },
        StrategyTraceEvent {
            phase: StrategyPhase::ResourcesRebuilt,
            input: candidate.id(),
            output: resources.id(),
            closed_obligations: resource_closed,
        },
    ];
    let obligations = initial
        .iter()
        .copied()
        .map(|obligation| {
            let resolution = if candidate_closed.contains(&obligation) {
                ObligationResolution::Closed {
                    phase: StrategyPhase::CandidateRebuilt,
                    evidence: candidate.id(),
                }
            } else if final_closed.contains(&obligation) {
                ObligationResolution::Closed {
                    phase: StrategyPhase::ResourcesRebuilt,
                    evidence: resources.id(),
                }
            } else {
                ObligationResolution::Open
            };
            StrategyObligationEntry {
                obligation,
                resolution,
            }
        })
        .collect();
    let mut step = FusionStrategyStep {
        schema: STRATEGY_STEP_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        kind: StrategyStepKind::FuseConv2dRelu,
        source_dataflow: source_dataflow_fingerprint,
        output_dataflow,
        transaction: transaction.clone(),
        candidate: candidate.clone(),
        resources: resources.clone(),
        trace,
        obligations,
        final_closed_obligations: final_closed.clone(),
        final_open_obligations: final_open.clone(),
    };
    step.id = strategy_step_fingerprint(&step);
    Ok(step)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_fusion_strategy_step(
    step: &FusionStrategyStep,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), StrategyStepError> {
    let expected = compose_fusion_strategy_step(
        &step.name,
        &step.transaction,
        &step.candidate,
        &step.resources,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )?;
    if *step != expected || step.id != strategy_step_fingerprint(step) {
        return Err(StrategyStepError::StaleStep);
    }
    Ok(())
}

#[must_use]
pub fn dump_fusion_strategy_step(step: &FusionStrategyStep) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY STEP {}", step.name);
    let _ = writeln!(output, "schema: {}", step.schema);
    let _ = writeln!(output, "id: {}", step.id);
    let _ = writeln!(output, "kind: fuse-conv2d-relu");
    let _ = writeln!(output, "source_dataflow: {}", step.source_dataflow);
    let _ = writeln!(output, "output_dataflow: {}", step.output_dataflow);
    for event in &step.trace {
        let _ = writeln!(
            output,
            "phase {}: {} -> {}, closed={}",
            strategy_phase_name(event.phase),
            event.input,
            event.output,
            event.closed_obligations.len()
        );
    }
    let _ = writeln!(
        output,
        "final_closed_obligations: {:?}",
        step.final_closed_obligations
    );
    let _ = writeln!(
        output,
        "final_open_obligations: {:?}",
        step.final_open_obligations
    );
    let _ = writeln!(output, "trace_status: canonical-and-audited");
    let _ = writeln!(output, "composition_boundary: {}", step.output_dataflow);
    let _ = writeln!(output, "strategy_status: partial");
    output
}

fn strategy_step_fingerprint(step: &FusionStrategyStep) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_STEP_SCHEMA);
    bytes.field_str("name", &step.name);
    bytes.field_str("kind", "fuse-conv2d-relu");
    bytes.field_digest("source_dataflow", step.source_dataflow);
    bytes.field_digest("output_dataflow", step.output_dataflow);
    bytes.field_digest("transaction", step.transaction.id());
    bytes.field_digest("candidate", step.candidate.id());
    bytes.field_digest("resources", step.resources.id());
    for (index, event) in step.trace.iter().enumerate() {
        bytes.field_str(
            &format!("trace.{index}.phase"),
            strategy_phase_name(event.phase),
        );
        bytes.field_digest(&format!("trace.{index}.input"), event.input);
        bytes.field_digest(&format!("trace.{index}.output"), event.output);
        for (closed_index, obligation) in event.closed_obligations.iter().enumerate() {
            bytes.field_str(
                &format!("trace.{index}.closed.{closed_index}"),
                &format!("{obligation:?}"),
            );
        }
    }
    for (index, entry) in step.obligations.iter().enumerate() {
        bytes.field_str(
            &format!("obligation.{index}"),
            &format!("{:?}", entry.obligation),
        );
        match entry.resolution {
            ObligationResolution::Closed { phase, evidence } => {
                bytes.field_str(
                    &format!("obligation.{index}.state"),
                    strategy_phase_name(phase),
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

const fn strategy_phase_name(phase: StrategyPhase) -> &'static str {
    match phase {
        StrategyPhase::ProposalValidated => "proposal-validated",
        StrategyPhase::CandidateRebuilt => "candidate-rebuilt",
        StrategyPhase::ResourcesRebuilt => "resources-rebuilt",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_dataflow::{lower_declared_geometry, DataContainerId};
    use ritl_hir::ActionId;

    struct Fixture {
        semantics: ritl_semantics::SemanticProgram,
        execution: ExecutionGraph,
        materialization: MaterializationIr,
        dataflow: DataflowGraph,
        transaction: RewriteTransaction,
        candidate: AppliedFusionCandidate,
        resources: FusionMachineOpenResources,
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
        let resources = crate::rebuild_fusion_machine_open_resources(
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
        Fixture {
            semantics,
            execution,
            materialization,
            dataflow,
            transaction,
            candidate,
            resources,
        }
    }

    #[test]
    fn fusion_strategy_step_tracks_monotone_obligation_closure() {
        let fixture = fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let step = compose_fusion_strategy_step(
            "fuse feature extractor",
            &fixture.transaction,
            &fixture.candidate,
            &fixture.resources,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        assert_eq!(step.schema(), STRATEGY_STEP_SCHEMA);
        assert_eq!(step.trace().len(), 3);
        assert_ne!(step.source_dataflow(), step.output_dataflow());
        assert_eq!(step.trace()[1].output, fixture.candidate.id());
        assert_eq!(step.trace()[2].output, fixture.resources.id());
        let work = step
            .obligations()
            .iter()
            .find(|entry| {
                entry.obligation
                    == RewriteObligation::RebuildComponent(crate::RebuildComponent::Work)
            })
            .unwrap();
        assert_eq!(
            work.resolution,
            ObligationResolution::Closed {
                phase: StrategyPhase::ResourcesRebuilt,
                evidence: fixture.resources.id(),
            }
        );
        assert!(step
            .final_open_obligations()
            .contains(&RewriteObligation::RebuildComponent(
                crate::RebuildComponent::Traffic
            )));
        audit_fusion_strategy_step(
            &step,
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
    fn strategy_step_audit_rejects_tampering() {
        let fixture = fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let mut step = compose_fusion_strategy_step(
            "fuse feature extractor",
            &fixture.transaction,
            &fixture.candidate,
            &fixture.resources,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        step.id = Digest::ZERO;
        assert_eq!(
            audit_fusion_strategy_step(
                &step,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target,
                1_000_000,
                1_000_000,
            ),
            Err(StrategyStepError::StaleStep)
        );
    }
}
