use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_tiling_machine_open_resources, AppliedTilingCandidate, ObligationResolution,
    RewriteObligation, RewriteTransaction, StrategyObligationEntry, StrategyPhase,
    StrategyStepKind, StrategyTraceEvent, TilingMachineOpenResources, TilingResourceError,
};

pub const TILING_STRATEGY_STEP_SCHEMA: &str = "ritl.strategy.step/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilingStrategyStep {
    schema: &'static str,
    id: Digest,
    name: String,
    kind: StrategyStepKind,
    source_dataflow: Digest,
    output_dataflow: Digest,
    transaction: RewriteTransaction,
    candidate: AppliedTilingCandidate,
    resources: TilingMachineOpenResources,
    trace: Vec<StrategyTraceEvent>,
    obligations: Vec<StrategyObligationEntry>,
    final_closed_obligations: BTreeSet<RewriteObligation>,
    final_open_obligations: BTreeSet<RewriteObligation>,
}

impl TilingStrategyStep {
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
    pub const fn candidate(&self) -> &AppliedTilingCandidate {
        &self.candidate
    }

    #[must_use]
    pub const fn resources(&self) -> &TilingMachineOpenResources {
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
pub enum TilingStrategyStepError {
    EmptyName,
    ResourceAudit(TilingResourceError),
    TransactionCandidateMismatch,
    CandidateResourceMismatch,
    SourceDataflowMismatch,
    InconsistentObligationState,
    StaleStep,
}

impl fmt::Display for TilingStrategyStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "strategy step name must not be empty"),
            Self::ResourceAudit(error) => error.fmt(f),
            Self::TransactionCandidateMismatch => {
                write!(f, "tiling candidate is not derived from its transaction")
            }
            Self::CandidateResourceMismatch => {
                write!(f, "tiling resource record targets another candidate")
            }
            Self::SourceDataflowMismatch => {
                write!(f, "tiling transaction targets another source dataflow")
            }
            Self::InconsistentObligationState => {
                write!(
                    f,
                    "tiling strategy obligation state is incomplete or non-monotone"
                )
            }
            Self::StaleStep => write!(f, "tiling strategy step is not canonical"),
        }
    }
}

impl std::error::Error for TilingStrategyStepError {}

impl From<TilingResourceError> for TilingStrategyStepError {
    fn from(value: TilingResourceError) -> Self {
        Self::ResourceAudit(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compose_tiling_strategy_step(
    name: &str,
    transaction: &RewriteTransaction,
    candidate: &AppliedTilingCandidate,
    resources: &TilingMachineOpenResources,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<TilingStrategyStep, TilingStrategyStepError> {
    if name.trim().is_empty() {
        return Err(TilingStrategyStepError::EmptyName);
    }
    audit_tiling_machine_open_resources(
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
        return Err(TilingStrategyStepError::TransactionCandidateMismatch);
    }
    if resources.tiling_candidate() != candidate.id() {
        return Err(TilingStrategyStepError::CandidateResourceMismatch);
    }
    let source_fingerprint = dataflow_graph_fingerprint(source_dataflow);
    if transaction.source_dataflow() != source_fingerprint {
        return Err(TilingStrategyStepError::SourceDataflowMismatch);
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
        return Err(TilingStrategyStepError::InconsistentObligationState);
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
    let mut step = TilingStrategyStep {
        schema: TILING_STRATEGY_STEP_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        kind: StrategyStepKind::TileAdd,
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
    step.id = tiling_strategy_step_fingerprint(&step);
    Ok(step)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_tiling_strategy_step(
    step: &TilingStrategyStep,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<(), TilingStrategyStepError> {
    let expected = compose_tiling_strategy_step(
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
    if *step != expected || step.id != tiling_strategy_step_fingerprint(step) {
        return Err(TilingStrategyStepError::StaleStep);
    }
    Ok(())
}

#[must_use]
pub fn dump_tiling_strategy_step(step: &TilingStrategyStep) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY STEP {}", step.name);
    let _ = writeln!(output, "schema: {}", step.schema);
    let _ = writeln!(output, "id: {}", step.id);
    let _ = writeln!(output, "kind: tile-add");
    let _ = writeln!(output, "source_dataflow: {}", step.source_dataflow);
    let _ = writeln!(output, "output_dataflow: {}", step.output_dataflow);
    for event in &step.trace {
        let _ = writeln!(
            output,
            "phase {}: {} -> {}, closed={}",
            phase_name(event.phase),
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

fn tiling_strategy_step_fingerprint(step: &TilingStrategyStep) -> Digest {
    let mut bytes = CanonicalBytes::new(TILING_STRATEGY_STEP_SCHEMA);
    bytes.field_str("name", &step.name);
    bytes.field_str("kind", "tile-add");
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
