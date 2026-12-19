use std::fmt::{self, Write as _};

use ritl_dataflow::DataflowGraph;
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_strategy_candidate_space, ObligationResolution, RewriteObligation,
    RewriteTransactionError, StrategyCandidateOutcome, StrategyCandidateSpace,
    StrategyCandidateSpaceError, StrategyCandidateStage, StrategyChoiceSpace, StrategyStep,
    StrategyStepKind,
};

pub const STRATEGY_FEASIBILITY_POLICY_SCHEMA: &str = "ritl.strategy.feasibility-policy/1";
pub const STRATEGY_FEASIBILITY_SPACE_SCHEMA: &str = "ritl.strategy.feasibility-space/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyFeasibilityPolicy {
    schema: &'static str,
    id: Digest,
    label: String,
    sequential_logical_capacity_bytes: Option<u64>,
}

impl StrategyFeasibilityPolicy {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn sequential_logical_capacity_bytes(&self) -> Option<u64> {
        self.sequential_logical_capacity_bytes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityOpenReason {
    CapacityEnvelopeUndeclared,
    CompatibleLogicalPeakUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapacityFeasibility {
    Admissible {
        required_bytes: u64,
        capacity_bytes: u64,
        ledger: Digest,
        evidence: Digest,
    },
    Infeasible {
        required_bytes: u64,
        capacity_bytes: u64,
        ledger: Digest,
        evidence: Digest,
    },
    Open {
        reason: CapacityOpenReason,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericalOpenReason {
    EquivalenceObligationNotClosed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumericalFeasibility {
    Admissible { equivalence_evidence: Digest },
    Infeasible { counterexample: Digest },
    Open { reason: NumericalOpenReason },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyFeasibilityStatus {
    Admissible,
    Infeasible,
    Open,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyFeasibilityOutcome {
    ProposalRejected(RewriteTransactionError),
    RuleRejected {
        kind: StrategyStepKind,
        stage: StrategyCandidateStage,
        error: String,
    },
    Assessed {
        step: Digest,
        kind: StrategyStepKind,
        capacity: CapacityFeasibility,
        numerical: NumericalFeasibility,
        status: StrategyFeasibilityStatus,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyFeasibilityEntry {
    id: Digest,
    source_candidate: Digest,
    outcome: StrategyFeasibilityOutcome,
}

impl StrategyFeasibilityEntry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_candidate(&self) -> Digest {
        self.source_candidate
    }

    #[must_use]
    pub const fn outcome(&self) -> &StrategyFeasibilityOutcome {
        &self.outcome
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyFeasibilitySpace {
    schema: &'static str,
    id: Digest,
    label: String,
    source_candidate_space: Digest,
    policy: Digest,
    entries: Vec<StrategyFeasibilityEntry>,
}

impl StrategyFeasibilitySpace {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn source_candidate_space(&self) -> Digest {
        self.source_candidate_space
    }

    #[must_use]
    pub const fn policy(&self) -> Digest {
        self.policy
    }

    #[must_use]
    pub fn entries(&self) -> &[StrategyFeasibilityEntry] {
        &self.entries
    }

    #[must_use]
    pub fn admissible_count(&self) -> usize {
        self.status_count(StrategyFeasibilityStatus::Admissible)
    }

    #[must_use]
    pub fn infeasible_count(&self) -> usize {
        self.status_count(StrategyFeasibilityStatus::Infeasible)
    }

    #[must_use]
    pub fn open_count(&self) -> usize {
        self.status_count(StrategyFeasibilityStatus::Open)
    }

    #[must_use]
    pub fn preserved_rejection_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    entry.outcome,
                    StrategyFeasibilityOutcome::ProposalRejected(_)
                        | StrategyFeasibilityOutcome::RuleRejected { .. }
                )
            })
            .count()
    }

    fn status_count(&self, expected: StrategyFeasibilityStatus) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    &entry.outcome,
                    StrategyFeasibilityOutcome::Assessed { status, .. } if *status == expected
                )
            })
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyFeasibilityError {
    EmptyLabel,
    CandidateSpace(StrategyCandidateSpaceError),
    PolicyNotCanonical,
    SourceCandidateSpaceMismatch,
    PolicyMismatch,
    StaleEntry { index: usize },
    StaleSpace,
}

impl fmt::Display for StrategyFeasibilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "strategy feasibility label must not be empty"),
            Self::CandidateSpace(error) => error.fmt(f),
            Self::PolicyNotCanonical => write!(f, "strategy feasibility policy is not canonical"),
            Self::SourceCandidateSpaceMismatch => {
                write!(
                    f,
                    "strategy feasibility space consumes another candidate space"
                )
            }
            Self::PolicyMismatch => {
                write!(f, "strategy feasibility space consumes another policy")
            }
            Self::StaleEntry { index } => {
                write!(
                    f,
                    "strategy feasibility assessment {index} is not canonical"
                )
            }
            Self::StaleSpace => write!(f, "strategy feasibility space is not canonical"),
        }
    }
}

impl std::error::Error for StrategyFeasibilityError {}

impl From<StrategyCandidateSpaceError> for StrategyFeasibilityError {
    fn from(value: StrategyCandidateSpaceError) -> Self {
        Self::CandidateSpace(value)
    }
}

pub fn define_strategy_feasibility_policy(
    label: &str,
    sequential_logical_capacity_bytes: Option<u64>,
) -> Result<StrategyFeasibilityPolicy, StrategyFeasibilityError> {
    if label.trim().is_empty() {
        return Err(StrategyFeasibilityError::EmptyLabel);
    }
    let mut policy = StrategyFeasibilityPolicy {
        schema: STRATEGY_FEASIBILITY_POLICY_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        sequential_logical_capacity_bytes,
    };
    policy.id = policy_fingerprint(&policy);
    Ok(policy)
}

pub fn audit_strategy_feasibility_policy(
    policy: &StrategyFeasibilityPolicy,
) -> Result<(), StrategyFeasibilityError> {
    if policy.label.trim().is_empty()
        || policy.schema != STRATEGY_FEASIBILITY_POLICY_SCHEMA
        || policy.id != policy_fingerprint(policy)
    {
        return Err(StrategyFeasibilityError::PolicyNotCanonical);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_strategy_feasibility_space(
    label: &str,
    candidate_space: &StrategyCandidateSpace,
    policy: &StrategyFeasibilityPolicy,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<StrategyFeasibilitySpace, StrategyFeasibilityError> {
    if label.trim().is_empty() {
        return Err(StrategyFeasibilityError::EmptyLabel);
    }
    audit_strategy_feasibility_policy(policy)?;
    audit_strategy_candidate_space(
        candidate_space,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    let entries = candidate_space
        .entries()
        .iter()
        .map(|entry| build_feasibility_entry(entry, policy))
        .collect();
    let mut space = StrategyFeasibilitySpace {
        schema: STRATEGY_FEASIBILITY_SPACE_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_candidate_space: candidate_space.id(),
        policy: policy.id(),
        entries,
    };
    space.id = space_fingerprint(&space);
    Ok(space)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_strategy_feasibility_space(
    space: &StrategyFeasibilitySpace,
    candidate_space: &StrategyCandidateSpace,
    policy: &StrategyFeasibilityPolicy,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), StrategyFeasibilityError> {
    if space.source_candidate_space != candidate_space.id() {
        return Err(StrategyFeasibilityError::SourceCandidateSpaceMismatch);
    }
    if space.policy != policy.id() {
        return Err(StrategyFeasibilityError::PolicyMismatch);
    }
    audit_strategy_feasibility_policy(policy)?;
    audit_strategy_candidate_space(
        candidate_space,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    for (index, (entry, candidate)) in space
        .entries
        .iter()
        .zip(candidate_space.entries())
        .enumerate()
    {
        if *entry != build_feasibility_entry(candidate, policy) {
            return Err(StrategyFeasibilityError::StaleEntry { index });
        }
    }
    if space.entries.len() != candidate_space.entries().len() {
        return Err(StrategyFeasibilityError::StaleSpace);
    }
    let expected = evaluate_strategy_feasibility_space(
        &space.label,
        candidate_space,
        policy,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *space != expected || space.id != space_fingerprint(space) {
        return Err(StrategyFeasibilityError::StaleSpace);
    }
    Ok(())
}

#[must_use]
pub fn dump_strategy_feasibility_space(space: &StrategyFeasibilitySpace) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY FEASIBILITY SPACE {}", space.label);
    let _ = writeln!(output, "schema: {}", space.schema);
    let _ = writeln!(output, "id: {}", space.id);
    let _ = writeln!(
        output,
        "source_candidate_space: {}",
        space.source_candidate_space
    );
    let _ = writeln!(output, "policy: {}", space.policy);
    let _ = writeln!(output, "entries: {}", space.entries.len());
    let _ = writeln!(
        output,
        "preserved_rejections: {}",
        space.preserved_rejection_count()
    );
    let _ = writeln!(output, "admissible: {}", space.admissible_count());
    let _ = writeln!(output, "infeasible: {}", space.infeasible_count());
    let _ = writeln!(output, "open: {}", space.open_count());
    let _ = writeln!(output, "ranking_scope: none");
    for (index, entry) in space.entries.iter().enumerate() {
        match &entry.outcome {
            StrategyFeasibilityOutcome::ProposalRejected(error) => {
                let _ = writeln!(
                    output,
                    "entry {index}: candidate={} [{}] proposal-rejected={error}",
                    entry.source_candidate, entry.id
                );
            }
            StrategyFeasibilityOutcome::RuleRejected { kind, stage, error } => {
                let _ = writeln!(
                    output,
                    "entry {index}: candidate={} [{}] rule-rejected kind={kind:?},stage={stage:?},error={error}",
                    entry.source_candidate, entry.id
                );
            }
            StrategyFeasibilityOutcome::Assessed {
                step,
                kind,
                capacity,
                numerical,
                status,
            } => {
                let _ = writeln!(
                    output,
                    "entry {index}: candidate={} [{}] assessed kind={kind:?},step={step},status={status:?},capacity={},numerical={}",
                    entry.source_candidate,
                    entry.id,
                    capacity_description(capacity),
                    numerical_description(numerical)
                );
            }
        }
    }
    output
}

fn build_feasibility_entry(
    candidate: &crate::StrategyCandidateEntry,
    policy: &StrategyFeasibilityPolicy,
) -> StrategyFeasibilityEntry {
    let outcome = match candidate.outcome() {
        StrategyCandidateOutcome::ProposalRejected(error) => {
            StrategyFeasibilityOutcome::ProposalRejected(error.clone())
        }
        StrategyCandidateOutcome::RuleRejected { kind, stage, error } => {
            StrategyFeasibilityOutcome::RuleRejected {
                kind: *kind,
                stage: *stage,
                error: error.clone(),
            }
        }
        StrategyCandidateOutcome::Admitted(step) => {
            let capacity = assess_capacity(step, policy);
            let numerical = assess_numerical(step);
            let status = combined_status(&capacity, &numerical);
            StrategyFeasibilityOutcome::Assessed {
                step: step.id(),
                kind: step.kind(),
                capacity,
                numerical,
                status,
            }
        }
    };
    let mut entry = StrategyFeasibilityEntry {
        id: Digest::ZERO,
        source_candidate: candidate.id(),
        outcome,
    };
    entry.id = entry_fingerprint(&entry);
    entry
}

fn assess_capacity(step: &StrategyStep, policy: &StrategyFeasibilityPolicy) -> CapacityFeasibility {
    let Some(capacity_bytes) = policy.sequential_logical_capacity_bytes else {
        return CapacityFeasibility::Open {
            reason: CapacityOpenReason::CapacityEnvelopeUndeclared,
        };
    };
    let Some((required_bytes, ledger)) = transformed_logical_peak(step) else {
        return CapacityFeasibility::Open {
            reason: CapacityOpenReason::CompatibleLogicalPeakUnavailable,
        };
    };
    let evidence =
        capacity_evidence_fingerprint(step.id(), ledger, required_bytes, capacity_bytes, policy.id);
    if required_bytes <= capacity_bytes {
        CapacityFeasibility::Admissible {
            required_bytes,
            capacity_bytes,
            ledger,
            evidence,
        }
    } else {
        CapacityFeasibility::Infeasible {
            required_bytes,
            capacity_bytes,
            ledger,
            evidence,
        }
    }
}

fn transformed_logical_peak(step: &StrategyStep) -> Option<(u64, Digest)> {
    match step {
        StrategyStep::Fusion(step) => Some((
            step.resources().transformed().sequential_logical_peak.0,
            step.resources().id(),
        )),
        StrategyStep::Tiling(step) => Some((
            step.resources().transformed().sequential_logical_peak.0,
            step.resources().id(),
        )),
        StrategyStep::Layout(step) => Some((
            step.resources()
                .transformed_logical()
                .sequential_logical_peak
                .0,
            step.resources().id(),
        )),
        StrategyStep::Rematerialization(_)
        | StrategyStep::Placement(_)
        | StrategyStep::Transfer(_)
        | StrategyStep::PartitionTransfer(_)
        | StrategyStep::TransferSchedule(_)
        | StrategyStep::PartitionSchedule(_)
        | StrategyStep::PartitionService(_) => None,
    }
}

fn assess_numerical(step: &StrategyStep) -> NumericalFeasibility {
    step.obligations()
        .iter()
        .find_map(|entry| {
            if entry.obligation != RewriteObligation::CheckNumericalEquivalence {
                return None;
            }
            match entry.resolution {
                ObligationResolution::Closed { evidence, .. } => {
                    Some(NumericalFeasibility::Admissible {
                        equivalence_evidence: evidence,
                    })
                }
                ObligationResolution::Open => None,
            }
        })
        .unwrap_or(NumericalFeasibility::Open {
            reason: NumericalOpenReason::EquivalenceObligationNotClosed,
        })
}

const fn combined_status(
    capacity: &CapacityFeasibility,
    numerical: &NumericalFeasibility,
) -> StrategyFeasibilityStatus {
    if matches!(capacity, CapacityFeasibility::Infeasible { .. })
        || matches!(numerical, NumericalFeasibility::Infeasible { .. })
    {
        StrategyFeasibilityStatus::Infeasible
    } else if matches!(capacity, CapacityFeasibility::Admissible { .. })
        && matches!(numerical, NumericalFeasibility::Admissible { .. })
    {
        StrategyFeasibilityStatus::Admissible
    } else {
        StrategyFeasibilityStatus::Open
    }
}

fn capacity_description(assessment: &CapacityFeasibility) -> String {
    match assessment {
        CapacityFeasibility::Admissible {
            required_bytes,
            capacity_bytes,
            ..
        } => format!("admissible({required_bytes}<={capacity_bytes} B)"),
        CapacityFeasibility::Infeasible {
            required_bytes,
            capacity_bytes,
            ..
        } => format!("infeasible({required_bytes}>{capacity_bytes} B)"),
        CapacityFeasibility::Open { reason } => format!("open({reason:?})"),
    }
}

fn numerical_description(assessment: &NumericalFeasibility) -> String {
    match assessment {
        NumericalFeasibility::Admissible { .. } => "admissible(exact-equivalence)".to_owned(),
        NumericalFeasibility::Infeasible { counterexample } => {
            format!("infeasible(counterexample={counterexample})")
        }
        NumericalFeasibility::Open { reason } => format!("open({reason:?})"),
    }
}

fn capacity_evidence_fingerprint(
    step: Digest,
    ledger: Digest,
    required_bytes: u64,
    capacity_bytes: u64,
    policy: Digest,
) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.capacity-feasibility-evidence/1");
    bytes.field_str("coordinate", "sequential-logical-peak-bytes");
    bytes.field_digest("step", step);
    bytes.field_digest("ledger", ledger);
    bytes.field_u64("required_bytes", required_bytes);
    bytes.field_u64("capacity_bytes", capacity_bytes);
    bytes.field_digest("policy", policy);
    bytes.finish()
}

fn policy_fingerprint(policy: &StrategyFeasibilityPolicy) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_FEASIBILITY_POLICY_SCHEMA);
    bytes.field_str("label", &policy.label);
    match policy.sequential_logical_capacity_bytes {
        Some(capacity) => {
            bytes.field_bool("has_sequential_logical_capacity", true);
            bytes.field_u64("sequential_logical_capacity_bytes", capacity);
        }
        None => bytes.field_bool("has_sequential_logical_capacity", false),
    }
    bytes.finish()
}

fn entry_fingerprint(entry: &StrategyFeasibilityEntry) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.feasibility-entry/1");
    bytes.field_digest("source_candidate", entry.source_candidate);
    match &entry.outcome {
        StrategyFeasibilityOutcome::ProposalRejected(error) => {
            bytes.field_str("status", "proposal-rejected");
            bytes.field_str("error", &format!("{error:?}"));
        }
        StrategyFeasibilityOutcome::RuleRejected { kind, stage, error } => {
            bytes.field_str("status", "rule-rejected");
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_str("stage", &format!("{stage:?}"));
            bytes.field_str("error", error);
        }
        StrategyFeasibilityOutcome::Assessed {
            step,
            kind,
            capacity,
            numerical,
            status,
        } => {
            bytes.field_str("status", &format!("{status:?}"));
            bytes.field_digest("step", *step);
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_str("capacity", &format!("{capacity:?}"));
            bytes.field_str("numerical", &format!("{numerical:?}"));
        }
    }
    bytes.finish()
}

fn space_fingerprint(space: &StrategyFeasibilitySpace) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_FEASIBILITY_SPACE_SCHEMA);
    bytes.field_str("label", &space.label);
    bytes.field_digest("source_candidate_space", space.source_candidate_space);
    bytes.field_digest("policy", space.policy);
    for (index, entry) in space.entries.iter().enumerate() {
        bytes.field_digest(&format!("entry.{index}"), entry.id);
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        enumerate_applied_strategy_candidate_space, enumerate_initial_strategy_choice_space,
    };

    struct Fixture {
        semantics: ritl_semantics::SemanticProgram,
        execution: ExecutionGraph,
        materialization: MaterializationIr,
        dataflow: DataflowGraph,
        choices: StrategyChoiceSpace,
        candidates: StrategyCandidateSpace,
    }

    fn fixture() -> Fixture {
        let source = include_str!("../../../examples/layout_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "layout_values")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow =
            ritl_dataflow::lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let choices =
            enumerate_initial_strategy_choice_space("r3a", &dataflow, &[2, 3], 1_000).unwrap();
        let target = semantics.graph(execution.target).unwrap();
        let candidates = enumerate_applied_strategy_candidate_space(
            "r3b",
            &choices,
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
            choices,
            candidates,
        }
    }

    fn evaluate(
        fixture: &Fixture,
        capacity: Option<u64>,
    ) -> (StrategyFeasibilityPolicy, StrategyFeasibilitySpace) {
        let policy = define_strategy_feasibility_policy("policy", capacity).unwrap();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let space = evaluate_strategy_feasibility_space(
            "r3c",
            &fixture.candidates,
            &policy,
            &fixture.choices,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
        (policy, space)
    }

    #[test]
    fn third_gate_distinguishes_admissible_infeasible_and_open() {
        let fixture = fixture();
        let (_, open) = evaluate(&fixture, None);
        assert_eq!(open.preserved_rejection_count(), 13);
        assert_eq!(open.open_count(), 3);
        assert_eq!(open.admissible_count(), 0);
        assert_eq!(open.infeasible_count(), 0);

        let (_, infeasible) = evaluate(&fixture, Some(0));
        assert_eq!(infeasible.infeasible_count(), 3);
        assert_eq!(infeasible.open_count(), 0);

        let (policy, admissible) = evaluate(&fixture, Some(u64::MAX));
        assert_eq!(admissible.admissible_count(), 3);
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        audit_strategy_feasibility_space(
            &admissible,
            &fixture.candidates,
            &policy,
            &fixture.choices,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
    }

    #[test]
    fn third_gate_rejects_tampered_assessment() {
        let fixture = fixture();
        let (policy, mut space) = evaluate(&fixture, Some(u64::MAX));
        space.entries[0].source_candidate = Digest::ZERO;
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        assert_eq!(
            audit_strategy_feasibility_space(
                &space,
                &fixture.candidates,
                &policy,
                &fixture.choices,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target,
            ),
            Err(StrategyFeasibilityError::StaleEntry { index: 0 })
        );
    }
}
