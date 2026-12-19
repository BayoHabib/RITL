use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_transfer_machine_open_resources, AppliedTransferCandidate, ObligationResolution,
    RewriteObligation, RewriteTransaction, StrategyObligationEntry, StrategyPhase,
    StrategyStepKind, StrategyTraceEvent, TransferMachineOpenResources, TransferResourceError,
};

pub const TRANSFER_STRATEGY_STEP_SCHEMA: &str = "ritl.strategy.step/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferStrategyStep {
    schema: &'static str,
    id: Digest,
    name: String,
    kind: StrategyStepKind,
    source_dataflow: Digest,
    output_dataflow: Digest,
    transaction: RewriteTransaction,
    candidate: AppliedTransferCandidate,
    resources: TransferMachineOpenResources,
    trace: Vec<StrategyTraceEvent>,
    obligations: Vec<StrategyObligationEntry>,
    final_closed_obligations: BTreeSet<RewriteObligation>,
    final_open_obligations: BTreeSet<RewriteObligation>,
}

impl TransferStrategyStep {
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
    pub const fn candidate(&self) -> &AppliedTransferCandidate {
        &self.candidate
    }
    #[must_use]
    pub const fn resources(&self) -> &TransferMachineOpenResources {
        &self.resources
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
pub enum TransferStrategyStepError {
    EmptyName,
    ResourceAudit(TransferResourceError),
    TransactionCandidateMismatch,
    CandidateResourceMismatch,
    SourceDataflowMismatch,
    InconsistentObligationState,
    StaleStep,
}

impl fmt::Display for TransferStrategyStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "strategy step name must not be empty"),
            Self::ResourceAudit(error) => error.fmt(f),
            Self::TransactionCandidateMismatch => {
                write!(f, "transfer candidate is not derived from its transaction")
            }
            Self::CandidateResourceMismatch => {
                write!(f, "transfer resource record targets another candidate")
            }
            Self::SourceDataflowMismatch => {
                write!(f, "transfer transaction targets another source dataflow")
            }
            Self::InconsistentObligationState => write!(
                f,
                "transfer strategy obligation state is incomplete or non-monotone"
            ),
            Self::StaleStep => write!(f, "transfer strategy step is not canonical"),
        }
    }
}

impl std::error::Error for TransferStrategyStepError {}
impl From<TransferResourceError> for TransferStrategyStepError {
    fn from(value: TransferResourceError) -> Self {
        Self::ResourceAudit(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compose_transfer_strategy_step(
    name: &str,
    transaction: &RewriteTransaction,
    candidate: &AppliedTransferCandidate,
    resources: &TransferMachineOpenResources,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<TransferStrategyStep, TransferStrategyStepError> {
    if name.trim().is_empty() {
        return Err(TransferStrategyStepError::EmptyName);
    }
    audit_transfer_machine_open_resources(
        resources,
        candidate,
        transaction,
        candidate.placement_transaction(),
        candidate.source_placement(),
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if candidate.source_transaction() != transaction.id() {
        return Err(TransferStrategyStepError::TransactionCandidateMismatch);
    }
    if resources.transfer_candidate() != candidate.id() {
        return Err(TransferStrategyStepError::CandidateResourceMismatch);
    }
    let source_fingerprint = dataflow_graph_fingerprint(source_dataflow);
    if transaction.source_dataflow() != source_fingerprint {
        return Err(TransferStrategyStepError::SourceDataflowMismatch);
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
        return Err(TransferStrategyStepError::InconsistentObligationState);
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
    let mut step = TransferStrategyStep {
        schema: TRANSFER_STRATEGY_STEP_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        kind: StrategyStepKind::TransferPlacement,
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
pub fn audit_transfer_strategy_step(
    step: &TransferStrategyStep,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), TransferStrategyStepError> {
    let expected = compose_transfer_strategy_step(
        &step.name,
        &step.transaction,
        &step.candidate,
        &step.resources,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *step != expected || step.id != fingerprint(step) {
        return Err(TransferStrategyStepError::StaleStep);
    }
    Ok(())
}

#[must_use]
pub fn dump_transfer_strategy_step(step: &TransferStrategyStep) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY STEP {}", step.name);
    let _ = writeln!(output, "schema: {}", step.schema);
    let _ = writeln!(output, "id: {}", step.id);
    let _ = writeln!(output, "kind: transfer-placement");
    let _ = writeln!(
        output,
        "source_placement: {}",
        step.candidate.source_placement().id()
    );
    let _ = writeln!(output, "output_transfer: {}", step.candidate.id());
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
    let _ = writeln!(output, "strategy_status: partial");
    output
}

fn fingerprint(step: &TransferStrategyStep) -> Digest {
    let mut bytes = CanonicalBytes::new(TRANSFER_STRATEGY_STEP_SCHEMA);
    bytes.field_str("name", &step.name);
    bytes.field_str("kind", "transfer-placement");
    bytes.field_digest("source_dataflow", step.source_dataflow);
    bytes.field_digest("output_dataflow", step.output_dataflow);
    bytes.field_digest("transaction", step.transaction.id());
    bytes.field_digest("candidate", step.candidate.id());
    bytes.field_digest("resources", step.resources.id());
    for (index, event) in step.trace.iter().enumerate() {
        bytes.field_str(
            &format!("trace.{index}.phase"),
            &format!("{:?}", event.phase),
        );
        bytes.field_digest(&format!("trace.{index}.input"), event.input);
        bytes.field_digest(&format!("trace.{index}.output"), event.output);
    }
    for (index, entry) in step.obligations.iter().enumerate() {
        bytes.field_str(&format!("obligation.{index}"), &format!("{entry:?}"));
    }
    bytes.finish()
}
