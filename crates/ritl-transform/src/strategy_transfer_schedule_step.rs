use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_transfer_schedule_resources, AppliedTransferCandidate, AppliedTransferScheduleCandidate,
    ObligationResolution, RewriteObligation, RewriteTransaction, StrategyObligationEntry,
    StrategyPhase, StrategyStepKind, StrategyTraceEvent, TransferScheduleResourceError,
    TransferScheduleResources,
};

pub const TRANSFER_SCHEDULE_STRATEGY_STEP_SCHEMA: &str = "ritl.strategy.step/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferScheduleStrategyStep {
    schema: &'static str,
    id: Digest,
    name: String,
    source_dataflow: Digest,
    output_dataflow: Digest,
    transaction: RewriteTransaction,
    candidate: AppliedTransferScheduleCandidate,
    resources: TransferScheduleResources,
    trace: Vec<StrategyTraceEvent>,
    obligations: Vec<StrategyObligationEntry>,
    final_closed_obligations: BTreeSet<RewriteObligation>,
    final_open_obligations: BTreeSet<RewriteObligation>,
}

impl TransferScheduleStrategyStep {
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
        StrategyStepKind::ScheduleTransfer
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
    pub const fn candidate(&self) -> &AppliedTransferScheduleCandidate {
        &self.candidate
    }
    #[must_use]
    pub const fn resources(&self) -> &TransferScheduleResources {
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
pub enum TransferScheduleStrategyStepError {
    EmptyName,
    ResourceAudit(TransferScheduleResourceError),
    IdentityMismatch,
    SourceDataflowMismatch,
    InconsistentObligationState,
    StaleStep,
}
impl fmt::Display for TransferScheduleStrategyStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "transfer schedule strategy name must not be empty"),
            Self::ResourceAudit(error) => error.fmt(f),
            Self::IdentityMismatch => {
                write!(f, "transfer schedule strategy identities are inconsistent")
            }
            Self::SourceDataflowMismatch => write!(f, "transfer schedule targets another dataflow"),
            Self::InconsistentObligationState => {
                write!(f, "transfer schedule obligation state is inconsistent")
            }
            Self::StaleStep => write!(f, "transfer schedule strategy step is not canonical"),
        }
    }
}
impl std::error::Error for TransferScheduleStrategyStepError {}
impl From<TransferScheduleResourceError> for TransferScheduleStrategyStepError {
    fn from(value: TransferScheduleResourceError) -> Self {
        Self::ResourceAudit(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compose_transfer_schedule_strategy_step(
    name: &str,
    transaction: &RewriteTransaction,
    candidate: &AppliedTransferScheduleCandidate,
    resources: &TransferScheduleResources,
    transfer_transaction: &RewriteTransaction,
    transfer: &AppliedTransferCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<TransferScheduleStrategyStep, TransferScheduleStrategyStepError> {
    if name.trim().is_empty() {
        return Err(TransferScheduleStrategyStepError::EmptyName);
    }
    audit_transfer_schedule_resources(
        resources,
        candidate,
        transaction,
        transfer_transaction,
        transfer,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if candidate.source_transaction() != transaction.id()
        || candidate.source_transfer().id() != transfer.id()
        || resources.schedule_candidate() != candidate.id()
    {
        return Err(TransferScheduleStrategyStepError::IdentityMismatch);
    }
    let source_fingerprint = dataflow_graph_fingerprint(source_dataflow);
    if transaction.source_dataflow() != source_fingerprint {
        return Err(TransferScheduleStrategyStepError::SourceDataflowMismatch);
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
        return Err(TransferScheduleStrategyStepError::InconsistentObligationState);
    }
    let candidate_closed = candidate.closed_obligations().clone();
    let resource_closed = final_closed
        .difference(&candidate_closed)
        .copied()
        .collect();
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
    let mut step = TransferScheduleStrategyStep {
        schema: TRANSFER_SCHEDULE_STRATEGY_STEP_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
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
pub fn audit_transfer_schedule_strategy_step(
    step: &TransferScheduleStrategyStep,
    transfer_transaction: &RewriteTransaction,
    transfer: &AppliedTransferCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), TransferScheduleStrategyStepError> {
    let expected = compose_transfer_schedule_strategy_step(
        &step.name,
        &step.transaction,
        &step.candidate,
        &step.resources,
        transfer_transaction,
        transfer,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *step != expected || step.id != fingerprint(step) {
        return Err(TransferScheduleStrategyStepError::StaleStep);
    }
    Ok(())
}

#[must_use]
pub fn dump_transfer_schedule_strategy_step(step: &TransferScheduleStrategyStep) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY STEP {}", step.name);
    let _ = writeln!(output, "schema: {}", step.schema);
    let _ = writeln!(output, "id: {}", step.id);
    let _ = writeln!(output, "kind: schedule-transfer");
    let _ = writeln!(
        output,
        "source_movement: {}",
        step.candidate.source_transfer().id()
    );
    let _ = writeln!(output, "output_schedule: {}", step.candidate.id());
    let _ = writeln!(output, "strategy_status: partial-machine-open");
    output
}

fn fingerprint(step: &TransferScheduleStrategyStep) -> Digest {
    let mut bytes = CanonicalBytes::new(TRANSFER_SCHEDULE_STRATEGY_STEP_SCHEMA);
    bytes.field_str("name", &step.name);
    bytes.field_str("kind", "schedule-transfer");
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
