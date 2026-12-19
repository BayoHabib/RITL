use std::collections::BTreeSet;
use std::fmt;

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_partition_service_resources, AppliedPartitionScheduleCandidate,
    AppliedPartitionServiceCandidate, ObligationResolution, PartitionServiceResourceError,
    PartitionServiceResources, RewriteObligation, RewriteTransaction, StrategyObligationEntry,
    StrategyPhase, StrategyStepKind, StrategyTraceEvent,
};

pub const PARTITION_SERVICE_STRATEGY_STEP_SCHEMA: &str = "ritl.strategy.step/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionServiceStrategyStep {
    id: Digest,
    name: String,
    source_dataflow: Digest,
    output_dataflow: Digest,
    transaction: RewriteTransaction,
    candidate: AppliedPartitionServiceCandidate,
    resources: PartitionServiceResources,
    trace: Vec<StrategyTraceEvent>,
    obligations: Vec<StrategyObligationEntry>,
    final_closed_obligations: BTreeSet<RewriteObligation>,
    final_open_obligations: BTreeSet<RewriteObligation>,
}
impl PartitionServiceStrategyStep {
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
        StrategyStepKind::ModelPartitionService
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
    pub const fn candidate(&self) -> &AppliedPartitionServiceCandidate {
        &self.candidate
    }
    #[must_use]
    pub const fn resources(&self) -> &PartitionServiceResources {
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
pub enum PartitionServiceStrategyStepError {
    EmptyName,
    ResourceAudit(PartitionServiceResourceError),
    IdentityMismatch,
    SourceDataflowMismatch,
    InconsistentObligationState,
    StaleStep,
}
impl fmt::Display for PartitionServiceStrategyStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "partition service strategy name must not be empty"),
            Self::ResourceAudit(error) => error.fmt(f),
            Self::IdentityMismatch => {
                write!(f, "partition service strategy identities are inconsistent")
            }
            Self::SourceDataflowMismatch => {
                write!(f, "partition service model targets another dataflow")
            }
            Self::InconsistentObligationState => {
                write!(f, "partition service obligation state is inconsistent")
            }
            Self::StaleStep => write!(f, "partition service strategy step is not canonical"),
        }
    }
}
impl std::error::Error for PartitionServiceStrategyStepError {}
impl From<PartitionServiceResourceError> for PartitionServiceStrategyStepError {
    fn from(value: PartitionServiceResourceError) -> Self {
        Self::ResourceAudit(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compose_partition_service_strategy_step(
    name: &str,
    transaction: &RewriteTransaction,
    candidate: &AppliedPartitionServiceCandidate,
    resources: &PartitionServiceResources,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<PartitionServiceStrategyStep, PartitionServiceStrategyStepError> {
    if name.trim().is_empty() {
        return Err(PartitionServiceStrategyStepError::EmptyName);
    }
    audit_partition_service_resources(
        resources,
        candidate,
        transaction,
        schedule_transaction,
        schedule,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if candidate.source_transaction() != transaction.id()
        || candidate.source_schedule().id() != schedule.id()
        || resources.candidate() != candidate.id()
    {
        return Err(PartitionServiceStrategyStepError::IdentityMismatch);
    }
    let source_fingerprint = dataflow_graph_fingerprint(source_dataflow);
    if transaction.source_dataflow() != source_fingerprint {
        return Err(PartitionServiceStrategyStepError::SourceDataflowMismatch);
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
        return Err(PartitionServiceStrategyStepError::InconsistentObligationState);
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
    let mut step = PartitionServiceStrategyStep {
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
pub fn audit_partition_service_strategy_step(
    step: &PartitionServiceStrategyStep,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), PartitionServiceStrategyStepError> {
    let expected = compose_partition_service_strategy_step(
        &step.name,
        &step.transaction,
        &step.candidate,
        &step.resources,
        schedule_transaction,
        schedule,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *step != expected || step.id != fingerprint(step) {
        return Err(PartitionServiceStrategyStepError::StaleStep);
    }
    Ok(())
}

fn fingerprint(step: &PartitionServiceStrategyStep) -> Digest {
    let mut bytes = CanonicalBytes::new(PARTITION_SERVICE_STRATEGY_STEP_SCHEMA);
    bytes.field_str("name", &step.name);
    bytes.field_str("kind", "model-partition-service");
    bytes.field_digest("source_dataflow", step.source_dataflow);
    bytes.field_digest("output_dataflow", step.output_dataflow);
    bytes.field_digest("transaction", step.transaction.id());
    bytes.field_digest("candidate", step.candidate.id());
    bytes.field_digest("resources", step.resources.id());
    for (index, event) in step.trace.iter().enumerate() {
        bytes.field_str(&format!("trace.{index}"), &format!("{event:?}"));
    }
    for (index, entry) in step.obligations.iter().enumerate() {
        bytes.field_str(&format!("obligation.{index}"), &format!("{entry:?}"));
    }
    bytes.finish()
}
