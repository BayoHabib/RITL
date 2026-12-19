use std::fmt::{self, Write as _};

use ritl_dataflow::DataflowGraph;
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_strategy_io_space, ExactIoSummary, StrategyCandidateOutcome, StrategyCandidateSpace,
    StrategyChoiceSpace, StrategyFeasibilityPolicy, StrategyFeasibilitySpace,
    StrategyFeasibilityStatus, StrategyIoError, StrategyIoOpenStage, StrategyIoOutcome,
    StrategyIoPolicy, StrategyIoSpace, StrategyStep, StrategyStepKind,
};

pub const STRATEGY_PARETO_POLICY_SCHEMA: &str = "ritl.strategy.pareto-policy/1";
pub const STRATEGY_PARETO_SPACE_SCHEMA: &str = "ritl.strategy.pareto-space/1";

pub const STRATEGY_PARETO_AXES: [&str; 4] = [
    "sequential-logical-peak-bytes",
    "logical-boundary-payload-bytes",
    "logical-boundary-event-count",
    "exact-logical-io-optimum-bytes",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyParetoPolicy {
    schema: &'static str,
    id: Digest,
    label: String,
    axes: [&'static str; 4],
    coordinatewise_nondecreasing: bool,
}

impl StrategyParetoPolicy {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn axes(&self) -> &[&'static str; 4] {
        &self.axes
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyExactParetoVector {
    id: Digest,
    compatibility_class: Digest,
    step: Digest,
    sequential_logical_peak_bytes: u64,
    logical_boundary_payload_bytes: u128,
    logical_boundary_event_count: u128,
    exact_logical_io_optimum_bytes: u64,
    resource_evidence: Digest,
    io_evidence: Digest,
    joint_derivation: Digest,
}

impl StrategyExactParetoVector {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn compatibility_class(&self) -> Digest {
        self.compatibility_class
    }

    #[must_use]
    pub const fn step(&self) -> Digest {
        self.step
    }

    #[must_use]
    pub const fn sequential_logical_peak_bytes(&self) -> u64 {
        self.sequential_logical_peak_bytes
    }

    #[must_use]
    pub const fn logical_boundary_payload_bytes(&self) -> u128 {
        self.logical_boundary_payload_bytes
    }

    #[must_use]
    pub const fn logical_boundary_event_count(&self) -> u128 {
        self.logical_boundary_event_count
    }

    #[must_use]
    pub const fn exact_logical_io_optimum_bytes(&self) -> u64 {
        self.exact_logical_io_optimum_bytes
    }
}

#[must_use]
pub fn strategy_exact_vector_dominates(
    candidate: &StrategyExactParetoVector,
    other: &StrategyExactParetoVector,
) -> bool {
    if candidate.compatibility_class != other.compatibility_class {
        return false;
    }
    let all = candidate.sequential_logical_peak_bytes <= other.sequential_logical_peak_bytes
        && candidate.logical_boundary_payload_bytes <= other.logical_boundary_payload_bytes
        && candidate.logical_boundary_event_count <= other.logical_boundary_event_count
        && candidate.exact_logical_io_optimum_bytes <= other.exact_logical_io_optimum_bytes;
    let strict = candidate.sequential_logical_peak_bytes < other.sequential_logical_peak_bytes
        || candidate.logical_boundary_payload_bytes < other.logical_boundary_payload_bytes
        || candidate.logical_boundary_event_count < other.logical_boundary_event_count
        || candidate.exact_logical_io_optimum_bytes < other.exact_logical_io_optimum_bytes;
    all && strict
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyParetoPointStatus {
    Frontier,
    Dominated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyParetoIneligibleReason {
    PriorRejection,
    FeasibilityNotAdmissible(StrategyFeasibilityStatus),
    IoAnalysisOpen(StrategyIoOpenStage),
    IoInfeasible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyParetoOutcome {
    Ineligible {
        reason: StrategyParetoIneligibleReason,
    },
    Point {
        step: Digest,
        kind: StrategyStepKind,
        vector: Box<StrategyExactParetoVector>,
        status: StrategyParetoPointStatus,
        dominators: Vec<Digest>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyParetoEntry {
    id: Digest,
    source_io_analysis: Digest,
    outcome: StrategyParetoOutcome,
}

impl StrategyParetoEntry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_io_analysis(&self) -> Digest {
        self.source_io_analysis
    }

    #[must_use]
    pub const fn outcome(&self) -> &StrategyParetoOutcome {
        &self.outcome
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyParetoSpace {
    schema: &'static str,
    id: Digest,
    label: String,
    source_io_space: Digest,
    policy: Digest,
    compatibility_class: Digest,
    entries: Vec<StrategyParetoEntry>,
}

impl StrategyParetoSpace {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn source_io_space(&self) -> Digest {
        self.source_io_space
    }

    #[must_use]
    pub const fn policy(&self) -> Digest {
        self.policy
    }

    #[must_use]
    pub const fn compatibility_class(&self) -> Digest {
        self.compatibility_class
    }

    #[must_use]
    pub fn entries(&self) -> &[StrategyParetoEntry] {
        &self.entries
    }

    #[must_use]
    pub fn ineligible_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.outcome, StrategyParetoOutcome::Ineligible { .. }))
            .count()
    }

    #[must_use]
    pub fn frontier_count(&self) -> usize {
        self.point_status_count(StrategyParetoPointStatus::Frontier)
    }

    #[must_use]
    pub fn dominated_count(&self) -> usize {
        self.point_status_count(StrategyParetoPointStatus::Dominated)
    }

    fn point_status_count(&self, expected: StrategyParetoPointStatus) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    &entry.outcome,
                    StrategyParetoOutcome::Point { status, .. } if *status == expected
                )
            })
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyParetoError {
    EmptyLabel,
    IoSpace(StrategyIoError),
    PolicyNotCanonical,
    SourceIoSpaceMismatch,
    PolicyMismatch,
    SourceAlignment { index: usize },
    UnsupportedEligibleStep { index: usize },
    StaleEntry { index: usize },
    StaleSpace,
}

impl fmt::Display for StrategyParetoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "strategy Pareto label must not be empty"),
            Self::IoSpace(error) => error.fmt(f),
            Self::PolicyNotCanonical => write!(f, "strategy Pareto policy is not canonical"),
            Self::SourceIoSpaceMismatch => {
                write!(
                    f,
                    "strategy Pareto space consumes another I/O analysis space"
                )
            }
            Self::PolicyMismatch => write!(f, "strategy Pareto space consumes another policy"),
            Self::SourceAlignment { index } => write!(
                f,
                "strategy Pareto entry {index} does not resolve to its admitted step"
            ),
            Self::UnsupportedEligibleStep { index } => write!(
                f,
                "strategy Pareto entry {index} has no compatible exact logical ledger"
            ),
            Self::StaleEntry { index } => {
                write!(f, "strategy Pareto entry {index} is not canonical")
            }
            Self::StaleSpace => write!(f, "strategy Pareto space is not canonical"),
        }
    }
}

impl std::error::Error for StrategyParetoError {}

impl From<StrategyIoError> for StrategyParetoError {
    fn from(value: StrategyIoError) -> Self {
        Self::IoSpace(value)
    }
}

pub fn define_strategy_pareto_policy(
    label: &str,
) -> Result<StrategyParetoPolicy, StrategyParetoError> {
    if label.trim().is_empty() {
        return Err(StrategyParetoError::EmptyLabel);
    }
    let mut policy = StrategyParetoPolicy {
        schema: STRATEGY_PARETO_POLICY_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        axes: STRATEGY_PARETO_AXES,
        coordinatewise_nondecreasing: true,
    };
    policy.id = policy_fingerprint(&policy);
    Ok(policy)
}

pub fn audit_strategy_pareto_policy(
    policy: &StrategyParetoPolicy,
) -> Result<(), StrategyParetoError> {
    if policy.schema != STRATEGY_PARETO_POLICY_SCHEMA
        || policy.label.trim().is_empty()
        || policy.axes != STRATEGY_PARETO_AXES
        || !policy.coordinatewise_nondecreasing
        || policy.id != policy_fingerprint(policy)
    {
        return Err(StrategyParetoError::PolicyNotCanonical);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_strategy_pareto_space(
    label: &str,
    io_space: &StrategyIoSpace,
    pareto_policy: &StrategyParetoPolicy,
    feasibility_space: &StrategyFeasibilitySpace,
    io_policy: &StrategyIoPolicy,
    candidate_space: &StrategyCandidateSpace,
    feasibility_policy: &StrategyFeasibilityPolicy,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<StrategyParetoSpace, StrategyParetoError> {
    if label.trim().is_empty() {
        return Err(StrategyParetoError::EmptyLabel);
    }
    audit_strategy_pareto_policy(pareto_policy)?;
    audit_strategy_io_space(
        io_space,
        feasibility_space,
        io_policy,
        candidate_space,
        feasibility_policy,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    let compatibility_class = compatibility_fingerprint(
        candidate_space,
        feasibility_space,
        io_space,
        feasibility_policy,
        io_policy,
        pareto_policy,
    );
    let mut entries = Vec::with_capacity(io_space.entries().len());
    for (index, (io_entry, candidate_entry)) in io_space
        .entries()
        .iter()
        .zip(candidate_space.entries())
        .enumerate()
    {
        entries.push(build_provisional_entry(
            index,
            io_entry,
            candidate_entry,
            compatibility_class,
        )?);
    }
    assign_dominance(&mut entries);
    refresh_entry_ids(&mut entries);
    let mut space = StrategyParetoSpace {
        schema: STRATEGY_PARETO_SPACE_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_io_space: io_space.id(),
        policy: pareto_policy.id(),
        compatibility_class,
        entries,
    };
    space.id = space_fingerprint(&space);
    Ok(space)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_strategy_pareto_space(
    space: &StrategyParetoSpace,
    io_space: &StrategyIoSpace,
    pareto_policy: &StrategyParetoPolicy,
    feasibility_space: &StrategyFeasibilitySpace,
    io_policy: &StrategyIoPolicy,
    candidate_space: &StrategyCandidateSpace,
    feasibility_policy: &StrategyFeasibilityPolicy,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), StrategyParetoError> {
    if space.source_io_space != io_space.id() {
        return Err(StrategyParetoError::SourceIoSpaceMismatch);
    }
    if space.policy != pareto_policy.id() {
        return Err(StrategyParetoError::PolicyMismatch);
    }
    audit_strategy_pareto_policy(pareto_policy)?;
    audit_strategy_io_space(
        io_space,
        feasibility_space,
        io_policy,
        candidate_space,
        feasibility_policy,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    let expected = evaluate_strategy_pareto_space(
        &space.label,
        io_space,
        pareto_policy,
        feasibility_space,
        io_policy,
        candidate_space,
        feasibility_policy,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    for (index, (entry, expected_entry)) in space.entries.iter().zip(expected.entries()).enumerate()
    {
        if entry != expected_entry {
            return Err(StrategyParetoError::StaleEntry { index });
        }
    }
    if *space != expected || space.id != space_fingerprint(space) {
        return Err(StrategyParetoError::StaleSpace);
    }
    Ok(())
}

#[must_use]
pub fn dump_strategy_pareto_space(space: &StrategyParetoSpace) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY PARETO SPACE {}", space.label);
    let _ = writeln!(output, "schema: {}", space.schema);
    let _ = writeln!(output, "id: {}", space.id);
    let _ = writeln!(output, "source_io_space: {}", space.source_io_space);
    let _ = writeln!(output, "policy: {}", space.policy);
    let _ = writeln!(output, "compatibility_class: {}", space.compatibility_class);
    let _ = writeln!(output, "entries: {}", space.entries.len());
    let _ = writeln!(output, "ineligible: {}", space.ineligible_count());
    let _ = writeln!(output, "frontier: {}", space.frontier_count());
    let _ = writeln!(output, "dominated: {}", space.dominated_count());
    let _ = writeln!(output, "axes: {}", STRATEGY_PARETO_AXES.join(","));
    let _ = writeln!(output, "objective_family: coordinatewise-nondecreasing");
    let _ = writeln!(output, "claim_scope: exact-logical-coordinates-only");
    let _ = writeln!(output, "ranking_scope: none");
    for (index, entry) in space.entries.iter().enumerate() {
        match &entry.outcome {
            StrategyParetoOutcome::Ineligible { reason } => {
                let _ = writeln!(
                    output,
                    "entry {index}: io={} [{}] ineligible={reason:?}",
                    entry.source_io_analysis, entry.id
                );
            }
            StrategyParetoOutcome::Point {
                step,
                kind,
                vector,
                status,
                dominators,
            } => {
                let _ = writeln!(
                    output,
                    "entry {index}: io={} [{}] point kind={kind:?},step={step},vector=({},{},{},{}),status={status:?},dominators={}",
                    entry.source_io_analysis,
                    entry.id,
                    vector.sequential_logical_peak_bytes,
                    vector.logical_boundary_payload_bytes,
                    vector.logical_boundary_event_count,
                    vector.exact_logical_io_optimum_bytes,
                    dominators
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(",")
                );
            }
        }
    }
    output
}

fn build_provisional_entry(
    index: usize,
    io_entry: &crate::StrategyIoEntry,
    candidate_entry: &crate::StrategyCandidateEntry,
    compatibility_class: Digest,
) -> Result<StrategyParetoEntry, StrategyParetoError> {
    let outcome = match io_entry.outcome() {
        StrategyIoOutcome::ProposalRejected(_) | StrategyIoOutcome::RuleRejected { .. } => {
            StrategyParetoOutcome::Ineligible {
                reason: StrategyParetoIneligibleReason::PriorRejection,
            }
        }
        StrategyIoOutcome::FeasibilityNotAdmissible { status, .. } => {
            StrategyParetoOutcome::Ineligible {
                reason: StrategyParetoIneligibleReason::FeasibilityNotAdmissible(*status),
            }
        }
        StrategyIoOutcome::AnalysisOpen { stage, .. } => StrategyParetoOutcome::Ineligible {
            reason: StrategyParetoIneligibleReason::IoAnalysisOpen(*stage),
        },
        StrategyIoOutcome::Analyzed { evidence, .. }
            if matches!(evidence.exact(), ExactIoSummary::Infeasible { .. }) =>
        {
            StrategyParetoOutcome::Ineligible {
                reason: StrategyParetoIneligibleReason::IoInfeasible,
            }
        }
        StrategyIoOutcome::Analyzed {
            step,
            kind,
            evidence,
        } => {
            let admitted = match candidate_entry.outcome() {
                StrategyCandidateOutcome::Admitted(admitted) if admitted.id() == *step => admitted,
                _ => return Err(StrategyParetoError::SourceAlignment { index }),
            };
            let ExactIoSummary::Finite { optimum_bytes, .. } = evidence.exact() else {
                unreachable!("infeasible outcome was handled above")
            };
            let (peak, payload, events, resource_evidence) = logical_metrics(admitted)
                .ok_or(StrategyParetoError::UnsupportedEligibleStep { index })?;
            let joint_derivation = joint_derivation_fingerprint(
                *step,
                compatibility_class,
                peak,
                payload,
                events,
                *optimum_bytes,
                resource_evidence,
                evidence.id(),
            );
            let mut vector = StrategyExactParetoVector {
                id: Digest::ZERO,
                compatibility_class,
                step: *step,
                sequential_logical_peak_bytes: peak,
                logical_boundary_payload_bytes: payload,
                logical_boundary_event_count: events,
                exact_logical_io_optimum_bytes: *optimum_bytes,
                resource_evidence,
                io_evidence: evidence.id(),
                joint_derivation,
            };
            vector.id = vector_fingerprint(&vector);
            StrategyParetoOutcome::Point {
                step: *step,
                kind: *kind,
                vector: Box::new(vector),
                status: StrategyParetoPointStatus::Frontier,
                dominators: Vec::new(),
            }
        }
    };
    Ok(StrategyParetoEntry {
        id: Digest::ZERO,
        source_io_analysis: io_entry.id(),
        outcome,
    })
}

fn logical_metrics(step: &StrategyStep) -> Option<(u64, u128, u128, Digest)> {
    let (ledger, evidence) = match step {
        StrategyStep::Fusion(step) => (step.resources().transformed(), step.resources().id()),
        StrategyStep::Tiling(step) => (step.resources().transformed(), step.resources().id()),
        StrategyStep::Layout(step) => (
            step.resources().transformed_logical(),
            step.resources().id(),
        ),
        StrategyStep::Rematerialization(_)
        | StrategyStep::Placement(_)
        | StrategyStep::Transfer(_)
        | StrategyStep::PartitionTransfer(_)
        | StrategyStep::TransferSchedule(_)
        | StrategyStep::PartitionSchedule(_)
        | StrategyStep::PartitionService(_) => return None,
    };
    Some((
        ledger.sequential_logical_peak.0,
        ledger.logical_boundary_payload_bytes,
        ledger.logical_boundary_event_count,
        evidence,
    ))
}

fn assign_dominance(entries: &mut [StrategyParetoEntry]) {
    let vectors = entries
        .iter()
        .filter_map(|entry| match &entry.outcome {
            StrategyParetoOutcome::Point { vector, .. } => Some((vector.step, vector.clone())),
            StrategyParetoOutcome::Ineligible { .. } => None,
        })
        .collect::<Vec<_>>();
    for entry in entries {
        let StrategyParetoOutcome::Point {
            vector,
            status,
            dominators,
            ..
        } = &mut entry.outcome
        else {
            continue;
        };
        *dominators = vectors
            .iter()
            .filter(|(step, candidate)| {
                *step != vector.step && strategy_exact_vector_dominates(candidate, vector)
            })
            .map(|(step, _)| *step)
            .collect();
        *status = if dominators.is_empty() {
            StrategyParetoPointStatus::Frontier
        } else {
            StrategyParetoPointStatus::Dominated
        };
    }
}

fn refresh_entry_ids(entries: &mut [StrategyParetoEntry]) {
    for entry in entries {
        entry.id = entry_fingerprint(entry);
    }
}

fn compatibility_fingerprint(
    candidate_space: &StrategyCandidateSpace,
    feasibility_space: &StrategyFeasibilitySpace,
    io_space: &StrategyIoSpace,
    feasibility_policy: &StrategyFeasibilityPolicy,
    io_policy: &StrategyIoPolicy,
    pareto_policy: &StrategyParetoPolicy,
) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.pareto-compatibility/1");
    bytes.field_digest("semantic_target", candidate_space.semantic_target());
    bytes.field_digest("candidate_space", candidate_space.id());
    bytes.field_digest("feasibility_space", feasibility_space.id());
    bytes.field_digest("feasibility_policy", feasibility_policy.id());
    bytes.field_digest("io_space", io_space.id());
    bytes.field_digest("io_policy", io_policy.id());
    bytes.field_digest("pareto_policy", pareto_policy.id());
    bytes.field_str(
        "logical_boundary_convention",
        crate::LOGICAL_BOUNDARY_CONVENTION,
    );
    for axis in STRATEGY_PARETO_AXES {
        bytes.field_str("axis", axis);
    }
    bytes.finish()
}

#[allow(clippy::too_many_arguments)]
fn joint_derivation_fingerprint(
    step: Digest,
    compatibility: Digest,
    peak: u64,
    payload: u128,
    events: u128,
    optimum: u64,
    resource_evidence: Digest,
    io_evidence: Digest,
) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.pareto-joint-derivation/1");
    bytes.field_digest("step", step);
    bytes.field_digest("compatibility", compatibility);
    bytes.field_u64("sequential_peak", peak);
    bytes.field_str("boundary_payload", &payload.to_string());
    bytes.field_str("boundary_events", &events.to_string());
    bytes.field_u64("io_optimum", optimum);
    bytes.field_digest("resource_evidence", resource_evidence);
    bytes.field_digest("io_evidence", io_evidence);
    bytes.finish()
}

fn policy_fingerprint(policy: &StrategyParetoPolicy) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_PARETO_POLICY_SCHEMA);
    bytes.field_str("label", &policy.label);
    bytes.field_str("objective_family", "coordinatewise-nondecreasing");
    bytes.field_str("claim_scope", "exact-logical-coordinates-only");
    bytes.field_bool(
        "coordinatewise_nondecreasing",
        policy.coordinatewise_nondecreasing,
    );
    for axis in policy.axes {
        bytes.field_str("axis", axis);
    }
    bytes.finish()
}

fn vector_fingerprint(vector: &StrategyExactParetoVector) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.exact-pareto-vector/1");
    bytes.field_digest("compatibility", vector.compatibility_class);
    bytes.field_digest("step", vector.step);
    bytes.field_u64("sequential_peak", vector.sequential_logical_peak_bytes);
    bytes.field_str(
        "boundary_payload",
        &vector.logical_boundary_payload_bytes.to_string(),
    );
    bytes.field_str(
        "boundary_events",
        &vector.logical_boundary_event_count.to_string(),
    );
    bytes.field_u64("io_optimum", vector.exact_logical_io_optimum_bytes);
    bytes.field_digest("resource_evidence", vector.resource_evidence);
    bytes.field_digest("io_evidence", vector.io_evidence);
    bytes.field_digest("joint_derivation", vector.joint_derivation);
    bytes.finish()
}

fn entry_fingerprint(entry: &StrategyParetoEntry) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.pareto-entry/1");
    bytes.field_digest("source_io_analysis", entry.source_io_analysis);
    match &entry.outcome {
        StrategyParetoOutcome::Ineligible { reason } => {
            bytes.field_str("status", "ineligible");
            bytes.field_str("reason", &format!("{reason:?}"));
        }
        StrategyParetoOutcome::Point {
            step,
            kind,
            vector,
            status,
            dominators,
        } => {
            bytes.field_str("status", &format!("{status:?}"));
            bytes.field_digest("step", *step);
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_digest("vector", vector.id);
            for dominator in dominators {
                bytes.field_digest("dominator", *dominator);
            }
        }
    }
    bytes.finish()
}

fn space_fingerprint(space: &StrategyParetoSpace) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_PARETO_SPACE_SCHEMA);
    bytes.field_str("label", &space.label);
    bytes.field_digest("source_io_space", space.source_io_space);
    bytes.field_digest("policy", space.policy);
    bytes.field_digest("compatibility", space.compatibility_class);
    for (index, entry) in space.entries.iter().enumerate() {
        bytes.field_digest(&format!("entry.{index}"), entry.id);
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        define_strategy_feasibility_policy, define_strategy_io_policy,
        enumerate_applied_strategy_candidate_space, enumerate_initial_strategy_choice_space,
        evaluate_strategy_feasibility_space, evaluate_strategy_io_space,
    };

    struct Fixture {
        semantics: ritl_semantics::SemanticProgram,
        execution: ExecutionGraph,
        materialization: MaterializationIr,
        dataflow: DataflowGraph,
        choices: StrategyChoiceSpace,
        candidates: StrategyCandidateSpace,
        feasibility_policy: StrategyFeasibilityPolicy,
        feasibility: StrategyFeasibilitySpace,
        io_policy: StrategyIoPolicy,
        io_space: StrategyIoSpace,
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
        let feasibility_policy =
            define_strategy_feasibility_policy("r3c policy", Some(64)).unwrap();
        let feasibility = evaluate_strategy_feasibility_space(
            "r3c",
            &candidates,
            &feasibility_policy,
            &choices,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        let io_policy =
            define_strategy_io_policy("r3d policy", 1_024, 1_000_000, 1_000_000).unwrap();
        let io_space = evaluate_strategy_io_space(
            "r3d",
            &feasibility,
            &io_policy,
            &candidates,
            &feasibility_policy,
            &choices,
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
            choices,
            candidates,
            feasibility_policy,
            feasibility,
            io_policy,
            io_space,
        }
    }

    fn evaluate(fixture: &Fixture) -> (StrategyParetoPolicy, StrategyParetoSpace) {
        let policy = define_strategy_pareto_policy("r3e policy").unwrap();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let space = evaluate_strategy_pareto_space(
            "r3e",
            &fixture.io_space,
            &policy,
            &fixture.feasibility,
            &fixture.io_policy,
            &fixture.candidates,
            &fixture.feasibility_policy,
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
    fn fifth_gate_prunes_only_exact_compatible_vectors() {
        let fixture = fixture();
        let (policy, space) = evaluate(&fixture);
        assert_eq!(space.ineligible_count(), 13);
        assert_eq!(space.frontier_count(), 1);
        assert_eq!(space.dominated_count(), 2);
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        audit_strategy_pareto_space(
            &space,
            &fixture.io_space,
            &policy,
            &fixture.feasibility,
            &fixture.io_policy,
            &fixture.candidates,
            &fixture.feasibility_policy,
            &fixture.choices,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
    }

    #[test]
    fn equal_vectors_do_not_strictly_dominate() {
        let fixture = fixture();
        let (_, space) = evaluate(&fixture);
        let vector = space
            .entries()
            .iter()
            .find_map(|entry| match entry.outcome() {
                StrategyParetoOutcome::Point { vector, .. } => Some(vector),
                StrategyParetoOutcome::Ineligible { .. } => None,
            })
            .unwrap();
        assert!(!strategy_exact_vector_dominates(vector, vector));
    }

    #[test]
    fn fifth_gate_rejects_tampered_dominance() {
        let fixture = fixture();
        let (policy, mut space) = evaluate(&fixture);
        let entry = space
            .entries
            .iter_mut()
            .find(|entry| {
                matches!(
                    entry.outcome,
                    StrategyParetoOutcome::Point {
                        status: StrategyParetoPointStatus::Frontier,
                        ..
                    }
                )
            })
            .unwrap();
        if let StrategyParetoOutcome::Point { status, .. } = &mut entry.outcome {
            *status = StrategyParetoPointStatus::Dominated;
        }
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        assert!(matches!(
            audit_strategy_pareto_space(
                &space,
                &fixture.io_space,
                &policy,
                &fixture.feasibility,
                &fixture.io_policy,
                &fixture.candidates,
                &fixture.feasibility_policy,
                &fixture.choices,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target,
            ),
            Err(StrategyParetoError::StaleEntry { .. })
        ));
    }
}
