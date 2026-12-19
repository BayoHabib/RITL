use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_layout_machine_open_resources, AppliedLayoutCandidate, LayoutMachineOpenResources,
    LayoutResourceError, ObligationResolution, RewriteObligation, RewriteTransaction,
    StrategyObligationEntry, StrategyPhase, StrategyStepKind, StrategyTraceEvent,
};

pub const LAYOUT_STRATEGY_STEP_SCHEMA: &str = "ritl.strategy.step/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutStrategyStep {
    schema: &'static str,
    id: Digest,
    name: String,
    kind: StrategyStepKind,
    source_dataflow: Digest,
    output_dataflow: Digest,
    transaction: RewriteTransaction,
    candidate: AppliedLayoutCandidate,
    resources: LayoutMachineOpenResources,
    trace: Vec<StrategyTraceEvent>,
    obligations: Vec<StrategyObligationEntry>,
    final_closed_obligations: BTreeSet<RewriteObligation>,
    final_open_obligations: BTreeSet<RewriteObligation>,
}

impl LayoutStrategyStep {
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
    pub const fn candidate(&self) -> &AppliedLayoutCandidate {
        &self.candidate
    }
    #[must_use]
    pub const fn resources(&self) -> &LayoutMachineOpenResources {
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
pub enum LayoutStrategyStepError {
    EmptyName,
    ResourceAudit(LayoutResourceError),
    TransactionCandidateMismatch,
    CandidateResourceMismatch,
    SourceDataflowMismatch,
    InconsistentObligationState,
    StaleStep,
}

impl fmt::Display for LayoutStrategyStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "strategy step name must not be empty"),
            Self::ResourceAudit(error) => error.fmt(f),
            Self::TransactionCandidateMismatch => {
                write!(f, "layout candidate is not derived from its transaction")
            }
            Self::CandidateResourceMismatch => {
                write!(f, "layout resource record targets another candidate")
            }
            Self::SourceDataflowMismatch => {
                write!(f, "layout transaction targets another source dataflow")
            }
            Self::InconsistentObligationState => write!(
                f,
                "layout strategy obligation state is incomplete or non-monotone"
            ),
            Self::StaleStep => write!(f, "layout strategy step is not canonical"),
        }
    }
}

impl std::error::Error for LayoutStrategyStepError {}
impl From<LayoutResourceError> for LayoutStrategyStepError {
    fn from(value: LayoutResourceError) -> Self {
        Self::ResourceAudit(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compose_layout_strategy_step(
    name: &str,
    transaction: &RewriteTransaction,
    candidate: &AppliedLayoutCandidate,
    resources: &LayoutMachineOpenResources,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<LayoutStrategyStep, LayoutStrategyStepError> {
    if name.trim().is_empty() {
        return Err(LayoutStrategyStepError::EmptyName);
    }
    audit_layout_machine_open_resources(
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
        return Err(LayoutStrategyStepError::TransactionCandidateMismatch);
    }
    if resources.layout_candidate() != candidate.id() {
        return Err(LayoutStrategyStepError::CandidateResourceMismatch);
    }
    let source_fingerprint = dataflow_graph_fingerprint(source_dataflow);
    if transaction.source_dataflow() != source_fingerprint {
        return Err(LayoutStrategyStepError::SourceDataflowMismatch);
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
        return Err(LayoutStrategyStepError::InconsistentObligationState);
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
            input: source_fingerprint,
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
    let mut step = LayoutStrategyStep {
        schema: LAYOUT_STRATEGY_STEP_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        kind: StrategyStepKind::TransposeLayout,
        source_dataflow: source_fingerprint,
        output_dataflow,
        transaction: transaction.clone(),
        candidate: candidate.clone(),
        resources: resources.clone(),
        trace,
        obligations,
        final_closed_obligations: final_closed.clone(),
        final_open_obligations: final_open.clone(),
    };
    step.id = fingerprint(&step);
    Ok(step)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_layout_strategy_step(
    step: &LayoutStrategyStep,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), LayoutStrategyStepError> {
    let expected = compose_layout_strategy_step(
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
    if *step != expected || step.id != fingerprint(step) {
        return Err(LayoutStrategyStepError::StaleStep);
    }
    Ok(())
}

#[must_use]
pub fn dump_layout_strategy_step(step: &LayoutStrategyStep) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY STEP {}", step.name);
    let _ = writeln!(output, "schema: {}", step.schema);
    let _ = writeln!(output, "id: {}", step.id);
    let _ = writeln!(output, "kind: transpose-layout");
    let _ = writeln!(output, "source_dataflow: {}", step.source_dataflow);
    let _ = writeln!(output, "output_dataflow: {}", step.output_dataflow);
    let _ = writeln!(output, "layout_candidate: {}", step.candidate.id());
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
    let _ = writeln!(output, "composition_scope: terminal-layout");
    let _ = writeln!(output, "strategy_status: partial");
    output
}

fn fingerprint(step: &LayoutStrategyStep) -> Digest {
    let mut bytes = CanonicalBytes::new(LAYOUT_STRATEGY_STEP_SCHEMA);
    bytes.field_str("name", &step.name);
    bytes.field_str("kind", "transpose-layout");
    bytes.field_digest("source_dataflow", step.source_dataflow);
    bytes.field_digest("output_dataflow", step.output_dataflow);
    bytes.field_digest("transaction", step.transaction.id());
    bytes.field_digest("candidate", step.candidate.id());
    bytes.field_digest("resources", step.resources.id());
    for (index, event) in step.trace.iter().enumerate() {
        bytes.field_str(&format!("trace.{index}.phase"), phase_name(event.phase));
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
                bytes.field_str(&format!("obligation.{index}.state"), phase_name(phase));
                bytes.field_digest(&format!("obligation.{index}.evidence"), evidence);
            }
            ObligationResolution::Open => {
                bytes.field_str(&format!("obligation.{index}.state"), "open");
            }
        }
    }
    bytes.finish()
}

const fn phase_name(phase: StrategyPhase) -> &'static str {
    match phase {
        StrategyPhase::ProposalValidated => "proposal-validated",
        StrategyPhase::CandidateRebuilt => "candidate-rebuilt",
        StrategyPhase::ResourcesRebuilt => "resources-rebuilt",
    }
}
