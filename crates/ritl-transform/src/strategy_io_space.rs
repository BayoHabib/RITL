use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_io::{
    exact_io_no_recomputation, global_weighted_partition_lower_bound, ExactIoOutcome,
    GlobalWeightedPartitionBound, IoInstance, IoMove,
};
use ritl_materialization::{materialization_fingerprint, Bytes, MaterializationIr};
use ritl_semantics::SemanticGraph;

use crate::{
    audit_strategy_feasibility_space, RewriteTransactionError, StrategyCandidateSpace,
    StrategyCandidateStage, StrategyChoiceSpace, StrategyFeasibilityError,
    StrategyFeasibilityOutcome, StrategyFeasibilityPolicy, StrategyFeasibilitySpace,
    StrategyFeasibilityStatus, StrategyStep, StrategyStepKind,
};

pub const STRATEGY_IO_POLICY_SCHEMA: &str = "ritl.strategy.io-analysis-policy/1";
pub const STRATEGY_IO_SPACE_SCHEMA: &str = "ritl.strategy.io-analysis-space/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyIoPolicy {
    schema: &'static str,
    id: Digest,
    label: String,
    fast_capacity: Bytes,
    max_states: usize,
    max_linear_extensions: usize,
}

impl StrategyIoPolicy {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn fast_capacity(&self) -> Bytes {
        self.fast_capacity
    }

    #[must_use]
    pub const fn max_states(&self) -> usize {
        self.max_states
    }

    #[must_use]
    pub const fn max_linear_extensions(&self) -> usize {
        self.max_linear_extensions
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyIoOpenStage {
    Projection,
    ExactGame,
    AnalyticalBound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExactIoSummary {
    Finite {
        optimum_bytes: u64,
        load_bytes: u64,
        store_bytes: u64,
        state_count: usize,
        edge_count: usize,
        witness_steps: usize,
    },
    Infeasible {
        capacity_bytes: u64,
        atomic_threshold_bytes: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalyticalIoSummary {
    pub compulsory_bytes: u64,
    pub weighted_partition_bytes: u64,
    pub combined_lower_bound_bytes: u64,
    pub evaluated_linear_extensions: usize,
    pub evaluated_action_blocks: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyIoEvidence {
    id: Digest,
    step: Digest,
    instance: Digest,
    output_dataflow: Digest,
    output_execution: Digest,
    output_materialization: Digest,
    exact: ExactIoSummary,
    analytical: AnalyticalIoSummary,
}

impl StrategyIoEvidence {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn step(&self) -> Digest {
        self.step
    }

    #[must_use]
    pub const fn instance(&self) -> Digest {
        self.instance
    }

    #[must_use]
    pub const fn output_dataflow(&self) -> Digest {
        self.output_dataflow
    }

    #[must_use]
    pub const fn exact(&self) -> &ExactIoSummary {
        &self.exact
    }

    #[must_use]
    pub const fn analytical(&self) -> &AnalyticalIoSummary {
        &self.analytical
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyIoOutcome {
    ProposalRejected(RewriteTransactionError),
    RuleRejected {
        kind: StrategyStepKind,
        stage: StrategyCandidateStage,
        error: String,
    },
    FeasibilityNotAdmissible {
        step: Digest,
        kind: StrategyStepKind,
        status: StrategyFeasibilityStatus,
    },
    AnalysisOpen {
        step: Digest,
        kind: StrategyStepKind,
        stage: StrategyIoOpenStage,
        error: String,
    },
    Analyzed {
        step: Digest,
        kind: StrategyStepKind,
        evidence: Box<StrategyIoEvidence>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyIoEntry {
    id: Digest,
    source_feasibility: Digest,
    outcome: StrategyIoOutcome,
}

impl StrategyIoEntry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_feasibility(&self) -> Digest {
        self.source_feasibility
    }

    #[must_use]
    pub const fn outcome(&self) -> &StrategyIoOutcome {
        &self.outcome
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyIoSpace {
    schema: &'static str,
    id: Digest,
    label: String,
    source_feasibility_space: Digest,
    policy: Digest,
    entries: Vec<StrategyIoEntry>,
}

impl StrategyIoSpace {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn source_feasibility_space(&self) -> Digest {
        self.source_feasibility_space
    }

    #[must_use]
    pub const fn policy(&self) -> Digest {
        self.policy
    }

    #[must_use]
    pub fn entries(&self) -> &[StrategyIoEntry] {
        &self.entries
    }

    #[must_use]
    pub fn preserved_rejection_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    entry.outcome,
                    StrategyIoOutcome::ProposalRejected(_) | StrategyIoOutcome::RuleRejected { .. }
                )
            })
            .count()
    }

    #[must_use]
    pub fn feasibility_not_admissible_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    entry.outcome,
                    StrategyIoOutcome::FeasibilityNotAdmissible { .. }
                )
            })
            .count()
    }

    #[must_use]
    pub fn analysis_open_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.outcome, StrategyIoOutcome::AnalysisOpen { .. }))
            .count()
    }

    #[must_use]
    pub fn finite_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    &entry.outcome,
                    StrategyIoOutcome::Analyzed {
                        evidence,
                        ..
                    } if matches!(&evidence.exact, ExactIoSummary::Finite { .. })
                )
            })
            .count()
    }

    #[must_use]
    pub fn io_infeasible_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    &entry.outcome,
                    StrategyIoOutcome::Analyzed {
                        evidence,
                        ..
                    } if matches!(&evidence.exact, ExactIoSummary::Infeasible { .. })
                )
            })
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyIoError {
    EmptyLabel,
    InvalidLimit { role: &'static str },
    Feasibility(StrategyFeasibilityError),
    PolicyNotCanonical,
    SourceFeasibilitySpaceMismatch,
    PolicyMismatch,
    StaleEntry { index: usize },
    StaleSpace,
}

impl fmt::Display for StrategyIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "strategy I/O label must not be empty"),
            Self::InvalidLimit { role } => write!(f, "strategy I/O {role} must be positive"),
            Self::Feasibility(error) => error.fmt(f),
            Self::PolicyNotCanonical => write!(f, "strategy I/O policy is not canonical"),
            Self::SourceFeasibilitySpaceMismatch => {
                write!(f, "strategy I/O space consumes another feasibility space")
            }
            Self::PolicyMismatch => write!(f, "strategy I/O space consumes another policy"),
            Self::StaleEntry { index } => {
                write!(f, "strategy I/O analysis {index} is not canonical")
            }
            Self::StaleSpace => write!(f, "strategy I/O space is not canonical"),
        }
    }
}

impl std::error::Error for StrategyIoError {}

impl From<StrategyFeasibilityError> for StrategyIoError {
    fn from(value: StrategyFeasibilityError) -> Self {
        Self::Feasibility(value)
    }
}

pub fn define_strategy_io_policy(
    label: &str,
    fast_capacity_bytes: u64,
    max_states: usize,
    max_linear_extensions: usize,
) -> Result<StrategyIoPolicy, StrategyIoError> {
    if label.trim().is_empty() {
        return Err(StrategyIoError::EmptyLabel);
    }
    if max_states == 0 {
        return Err(StrategyIoError::InvalidLimit {
            role: "state limit",
        });
    }
    if max_linear_extensions == 0 {
        return Err(StrategyIoError::InvalidLimit {
            role: "linear-extension limit",
        });
    }
    let mut policy = StrategyIoPolicy {
        schema: STRATEGY_IO_POLICY_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        fast_capacity: Bytes(fast_capacity_bytes),
        max_states,
        max_linear_extensions,
    };
    policy.id = policy_fingerprint(&policy);
    Ok(policy)
}

pub fn audit_strategy_io_policy(policy: &StrategyIoPolicy) -> Result<(), StrategyIoError> {
    if policy.schema != STRATEGY_IO_POLICY_SCHEMA
        || policy.label.trim().is_empty()
        || policy.max_states == 0
        || policy.max_linear_extensions == 0
        || policy.id != policy_fingerprint(policy)
    {
        return Err(StrategyIoError::PolicyNotCanonical);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_strategy_io_space(
    label: &str,
    feasibility_space: &StrategyFeasibilitySpace,
    io_policy: &StrategyIoPolicy,
    candidate_space: &StrategyCandidateSpace,
    feasibility_policy: &StrategyFeasibilityPolicy,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<StrategyIoSpace, StrategyIoError> {
    if label.trim().is_empty() {
        return Err(StrategyIoError::EmptyLabel);
    }
    audit_strategy_io_policy(io_policy)?;
    audit_strategy_feasibility_space(
        feasibility_space,
        candidate_space,
        feasibility_policy,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    let entries = feasibility_space
        .entries()
        .iter()
        .zip(candidate_space.entries())
        .map(|(feasibility, candidate)| build_io_entry(feasibility, candidate, io_policy))
        .collect();
    let mut space = StrategyIoSpace {
        schema: STRATEGY_IO_SPACE_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_feasibility_space: feasibility_space.id(),
        policy: io_policy.id(),
        entries,
    };
    space.id = space_fingerprint(&space);
    Ok(space)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_strategy_io_space(
    space: &StrategyIoSpace,
    feasibility_space: &StrategyFeasibilitySpace,
    io_policy: &StrategyIoPolicy,
    candidate_space: &StrategyCandidateSpace,
    feasibility_policy: &StrategyFeasibilityPolicy,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), StrategyIoError> {
    if space.source_feasibility_space != feasibility_space.id() {
        return Err(StrategyIoError::SourceFeasibilitySpaceMismatch);
    }
    if space.policy != io_policy.id() {
        return Err(StrategyIoError::PolicyMismatch);
    }
    audit_strategy_io_policy(io_policy)?;
    audit_strategy_feasibility_space(
        feasibility_space,
        candidate_space,
        feasibility_policy,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    for (index, ((entry, feasibility), candidate)) in space
        .entries
        .iter()
        .zip(feasibility_space.entries())
        .zip(candidate_space.entries())
        .enumerate()
    {
        if *entry != build_io_entry(feasibility, candidate, io_policy) {
            return Err(StrategyIoError::StaleEntry { index });
        }
    }
    if space.entries.len() != feasibility_space.entries().len()
        || space.entries.len() != candidate_space.entries().len()
    {
        return Err(StrategyIoError::StaleSpace);
    }
    let expected = evaluate_strategy_io_space(
        &space.label,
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
    if *space != expected || space.id != space_fingerprint(space) {
        return Err(StrategyIoError::StaleSpace);
    }
    Ok(())
}

#[must_use]
pub fn dump_strategy_io_space(space: &StrategyIoSpace) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY I/O ANALYSIS SPACE {}", space.label);
    let _ = writeln!(output, "schema: {}", space.schema);
    let _ = writeln!(output, "id: {}", space.id);
    let _ = writeln!(
        output,
        "source_feasibility_space: {}",
        space.source_feasibility_space
    );
    let _ = writeln!(output, "policy: {}", space.policy);
    let _ = writeln!(output, "entries: {}", space.entries.len());
    let _ = writeln!(
        output,
        "preserved_rejections: {}",
        space.preserved_rejection_count()
    );
    let _ = writeln!(
        output,
        "feasibility_not_admissible: {}",
        space.feasibility_not_admissible_count()
    );
    let _ = writeln!(output, "analysis_open: {}", space.analysis_open_count());
    let _ = writeln!(output, "finite: {}", space.finite_count());
    let _ = writeln!(output, "io_infeasible: {}", space.io_infeasible_count());
    let _ = writeln!(output, "game_model: complete-object,no-recomputation");
    let _ = writeln!(output, "traffic_scope: logical-two-level-game");
    let _ = writeln!(output, "ranking_scope: none");
    for (index, entry) in space.entries.iter().enumerate() {
        match &entry.outcome {
            StrategyIoOutcome::ProposalRejected(error) => {
                let _ = writeln!(
                    output,
                    "entry {index}: feasibility={} [{}] proposal-rejected={error}",
                    entry.source_feasibility, entry.id
                );
            }
            StrategyIoOutcome::RuleRejected { kind, stage, error } => {
                let _ = writeln!(
                    output,
                    "entry {index}: feasibility={} [{}] rule-rejected kind={kind:?},stage={stage:?},error={error}",
                    entry.source_feasibility, entry.id
                );
            }
            StrategyIoOutcome::FeasibilityNotAdmissible { step, kind, status } => {
                let _ = writeln!(
                    output,
                    "entry {index}: feasibility={} [{}] not-analyzed kind={kind:?},step={step},feasibility={status:?}",
                    entry.source_feasibility, entry.id
                );
            }
            StrategyIoOutcome::AnalysisOpen {
                step,
                kind,
                stage,
                error,
            } => {
                let _ = writeln!(
                    output,
                    "entry {index}: feasibility={} [{}] analysis-open kind={kind:?},step={step},stage={stage:?},error={error}",
                    entry.source_feasibility, entry.id
                );
            }
            StrategyIoOutcome::Analyzed {
                step,
                kind,
                evidence,
            } => {
                let exact = match evidence.exact {
                    ExactIoSummary::Finite {
                        optimum_bytes,
                        state_count,
                        edge_count,
                        ..
                    } => format!(
                        "finite(optimum={optimum_bytes} B,states={state_count},edges={edge_count})"
                    ),
                    ExactIoSummary::Infeasible {
                        capacity_bytes,
                        atomic_threshold_bytes,
                    } => format!(
                        "infeasible(capacity={capacity_bytes} B,threshold={atomic_threshold_bytes} B)"
                    ),
                };
                let _ = writeln!(
                    output,
                    "entry {index}: feasibility={} [{}] analyzed kind={kind:?},step={step},evidence={},exact={exact},lower_bound={} B",
                    entry.source_feasibility,
                    entry.id,
                    evidence.id,
                    evidence.analytical.combined_lower_bound_bytes
                );
            }
        }
    }
    output
}

fn build_io_entry(
    feasibility: &crate::StrategyFeasibilityEntry,
    candidate: &crate::StrategyCandidateEntry,
    policy: &StrategyIoPolicy,
) -> StrategyIoEntry {
    let outcome = match feasibility.outcome() {
        StrategyFeasibilityOutcome::ProposalRejected(error) => {
            StrategyIoOutcome::ProposalRejected(error.clone())
        }
        StrategyFeasibilityOutcome::RuleRejected { kind, stage, error } => {
            StrategyIoOutcome::RuleRejected {
                kind: *kind,
                stage: *stage,
                error: error.clone(),
            }
        }
        StrategyFeasibilityOutcome::Assessed {
            step, kind, status, ..
        } if *status != StrategyFeasibilityStatus::Admissible => {
            StrategyIoOutcome::FeasibilityNotAdmissible {
                step: *step,
                kind: *kind,
                status: *status,
            }
        }
        StrategyFeasibilityOutcome::Assessed { step, kind, .. } => {
            let admitted = match candidate.outcome() {
                crate::StrategyCandidateOutcome::Admitted(admitted) if admitted.id() == *step => {
                    admitted
                }
                _ => {
                    return finalize_entry(
                        feasibility.id(),
                        StrategyIoOutcome::AnalysisOpen {
                            step: *step,
                            kind: *kind,
                            stage: StrategyIoOpenStage::Projection,
                            error: "R3C admission does not resolve to its R3B strategy step"
                                .to_owned(),
                        },
                    );
                }
            };
            match analyze_step(admitted, policy) {
                Ok(evidence) => StrategyIoOutcome::Analyzed {
                    step: *step,
                    kind: *kind,
                    evidence: Box::new(evidence),
                },
                Err((stage, error)) => StrategyIoOutcome::AnalysisOpen {
                    step: *step,
                    kind: *kind,
                    stage,
                    error,
                },
            }
        }
    };
    finalize_entry(feasibility.id(), outcome)
}

fn finalize_entry(source_feasibility: Digest, outcome: StrategyIoOutcome) -> StrategyIoEntry {
    let mut entry = StrategyIoEntry {
        id: Digest::ZERO,
        source_feasibility,
        outcome,
    };
    entry.id = entry_fingerprint(&entry);
    entry
}

fn analyze_step(
    step: &StrategyStep,
    policy: &StrategyIoPolicy,
) -> Result<StrategyIoEvidence, (StrategyIoOpenStage, String)> {
    let execution = step.output_execution();
    let materialization = step.output_materialization();
    let dataflow = step.output_dataflow_graph();
    let output_execution = execution_graph_hash(execution);
    let output_materialization = materialization_fingerprint(materialization, output_execution);
    let output_dataflow = dataflow_graph_fingerprint(dataflow);
    if output_dataflow != step.output_dataflow() {
        return Err((
            StrategyIoOpenStage::Projection,
            "strategy output dataflow identity mismatch".to_owned(),
        ));
    }
    let instance = IoInstance::from_materialization(execution, materialization)
        .map_err(|error| (StrategyIoOpenStage::Projection, error.to_string()))?;
    let instance_id = io_instance_fingerprint(&instance);
    let exact = exact_io_no_recomputation(&instance, policy.fast_capacity, policy.max_states)
        .map_err(|error| (StrategyIoOpenStage::ExactGame, error.to_string()))?;
    let partition = global_weighted_partition_lower_bound(
        &instance,
        policy.fast_capacity,
        policy.max_linear_extensions,
    )
    .map_err(|error| (StrategyIoOpenStage::AnalyticalBound, error.to_string()))?;
    let compulsory = instance
        .compulsory_traffic_lower_bound()
        .map_err(|error| (StrategyIoOpenStage::AnalyticalBound, error.to_string()))?;
    let analytical = AnalyticalIoSummary {
        compulsory_bytes: compulsory.value.0,
        weighted_partition_bytes: partition.lower_bound.value.0,
        combined_lower_bound_bytes: compulsory.value.max(partition.lower_bound.value).0,
        evaluated_linear_extensions: partition.evaluated_linear_extensions,
        evaluated_action_blocks: partition.evaluated_action_blocks,
    };
    let exact_summary = exact_summary(&exact);
    let proof = proof_fingerprint(
        step.id(),
        instance_id,
        output_dataflow,
        output_execution,
        output_materialization,
        policy,
        &exact,
        &partition,
        compulsory.value,
    );
    Ok(StrategyIoEvidence {
        id: proof,
        step: step.id(),
        instance: instance_id,
        output_dataflow,
        output_execution,
        output_materialization,
        exact: exact_summary,
        analytical,
    })
}

fn exact_summary(outcome: &ExactIoOutcome) -> ExactIoSummary {
    match outcome {
        ExactIoOutcome::Finite(result) => {
            let witness = result
                .optimum
                .witnesses
                .first()
                .expect("exact I/O solver always returns a witness");
            ExactIoSummary::Finite {
                optimum_bytes: result.optimum.value.0,
                load_bytes: witness.load_payload.0,
                store_bytes: witness.store_payload.0,
                state_count: result.graph.state_count,
                edge_count: result.graph.edge_count,
                witness_steps: witness.steps.len(),
            }
        }
        ExactIoOutcome::Infeasible(infeasible) => ExactIoSummary::Infeasible {
            capacity_bytes: infeasible.capacity.0,
            atomic_threshold_bytes: infeasible.threshold.value.0,
        },
    }
}

fn io_instance_fingerprint(instance: &IoInstance) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.io-instance-projection/1");
    bytes.field_str("name", &instance.name);
    bytes.field_u64("execution", u64::from(instance.execution.0));
    for (index, action) in instance.actions.iter().enumerate() {
        bytes.field_u64(&format!("action.{index}.id"), u64::from(action.id.0));
        bytes.field_str(&format!("action.{index}.name"), &action.name);
        for predecessor in &action.predecessors {
            bytes.field_u64(
                &format!("action.{index}.predecessor"),
                u64::from(predecessor.0),
            );
        }
        for input in &action.inputs {
            bytes.field_u64(&format!("action.{index}.input"), u64::from(input.0));
        }
        for output in &action.outputs {
            bytes.field_u64(&format!("action.{index}.output"), u64::from(output.0));
        }
    }
    for (index, value) in instance.values.iter().enumerate() {
        bytes.field_u64(&format!("value.{index}.id"), u64::from(value.id.0));
        bytes.field_str(&format!("value.{index}.name"), &value.name);
        bytes.field_u64(&format!("value.{index}.size"), value.size.0);
        bytes.field_bool(&format!("value.{index}.source"), value.source);
        bytes.field_bool(&format!("value.{index}.observed"), value.observed);
        if let Some(producer) = value.producer {
            bytes.field_u64(&format!("value.{index}.producer"), u64::from(producer.0));
        }
    }
    for source in &instance.sources {
        bytes.field_u64("source", u64::from(source.0));
    }
    for observed in &instance.observed {
        bytes.field_u64("observed", u64::from(observed.0));
    }
    bytes.finish()
}

#[allow(clippy::too_many_arguments)]
fn proof_fingerprint(
    step: Digest,
    instance: Digest,
    output_dataflow: Digest,
    output_execution: Digest,
    output_materialization: Digest,
    policy: &StrategyIoPolicy,
    exact: &ExactIoOutcome,
    partition: &GlobalWeightedPartitionBound,
    compulsory: Bytes,
) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.io-analysis-evidence/1");
    bytes.field_digest("step", step);
    bytes.field_digest("instance", instance);
    bytes.field_digest("output_dataflow", output_dataflow);
    bytes.field_digest("output_execution", output_execution);
    bytes.field_digest("output_materialization", output_materialization);
    bytes.field_digest("policy", policy.id);
    hash_exact_outcome(&mut bytes, exact);
    hash_partition_bound(&mut bytes, partition);
    bytes.field_u64("compulsory", compulsory.0);
    bytes.finish()
}

fn hash_exact_outcome(bytes: &mut CanonicalBytes, outcome: &ExactIoOutcome) {
    match outcome {
        ExactIoOutcome::Infeasible(infeasible) => {
            bytes.field_str("exact.status", "infeasible");
            bytes.field_u64("exact.capacity", infeasible.capacity.0);
            bytes.field_u64("exact.threshold", infeasible.threshold.value.0);
            for witness in &infeasible.threshold.witnesses {
                bytes.field_u64("exact.threshold.action", u64::from(witness.action.0));
                bytes.field_u64("exact.threshold.footprint", witness.footprint.0);
            }
        }
        ExactIoOutcome::Finite(result) => {
            bytes.field_str("exact.status", "finite");
            bytes.field_u64("exact.capacity", result.capacity.0);
            bytes.field_u64("exact.optimum", result.optimum.value.0);
            bytes.field_str("exact.states", &result.graph.state_count.to_string());
            bytes.field_str("exact.edges", &result.graph.edge_count.to_string());
            for witness in &result.optimum.witnesses {
                bytes.field_u64("exact.load", witness.load_payload.0);
                bytes.field_u64("exact.store", witness.store_payload.0);
                for step in &witness.steps {
                    match step.movement {
                        IoMove::Load(id) => {
                            bytes.field_str("exact.move.kind", "load");
                            bytes.field_u64("exact.move.id", u64::from(id.0));
                        }
                        IoMove::Store(id) => {
                            bytes.field_str("exact.move.kind", "store");
                            bytes.field_u64("exact.move.id", u64::from(id.0));
                        }
                        IoMove::Drop(id) => {
                            bytes.field_str("exact.move.kind", "drop");
                            bytes.field_u64("exact.move.id", u64::from(id.0));
                        }
                        IoMove::Compute(id) => {
                            bytes.field_str("exact.move.kind", "compute");
                            bytes.field_u64("exact.move.id", u64::from(id.0));
                        }
                    }
                    bytes.field_u64("exact.move.cost", step.cost.0);
                }
                for state in &witness.states {
                    bytes.field_u64("exact.state.fast_payload", state.fast_payload.0);
                    for action in &state.completed {
                        bytes.field_u64("exact.state.completed", u64::from(action.0));
                    }
                    for value in &state.fast {
                        bytes.field_u64("exact.state.fast", u64::from(value.0));
                    }
                    for value in &state.backing {
                        bytes.field_u64("exact.state.backing", u64::from(value.0));
                    }
                }
            }
        }
    }
}

fn hash_partition_bound(bytes: &mut CanonicalBytes, bound: &GlobalWeightedPartitionBound) {
    bytes.field_u64("partition.capacity", bound.capacity.0);
    bytes.field_u64("partition.value", bound.lower_bound.value.0);
    bytes.field_str(
        "partition.linear_extensions",
        &bound.evaluated_linear_extensions.to_string(),
    );
    bytes.field_str(
        "partition.action_blocks",
        &bound.evaluated_action_blocks.to_string(),
    );
    for witness in &bound.lower_bound.witnesses {
        for action in &witness.minimizing_compute_order {
            bytes.field_u64("partition.order", u64::from(action.0));
        }
        let partition = &witness.maximizing_partition;
        for end in &partition.block_ends {
            bytes.field_str("partition.block_end", &end.to_string());
        }
        bytes.field_u64("partition.phi", partition.phi.0);
        for block in &partition.blocks {
            for action in &block.boundary.actions {
                bytes.field_u64("partition.block.action", u64::from(action.0));
            }
            for value in &block.boundary.incoming {
                bytes.field_u64("partition.block.incoming", u64::from(value.0));
            }
            for value in &block.boundary.outgoing {
                bytes.field_u64("partition.block.outgoing", u64::from(value.0));
            }
            bytes.field_u64(
                "partition.block.incoming_payload",
                block.boundary.incoming_payload.0,
            );
            bytes.field_u64(
                "partition.block.outgoing_payload",
                block.boundary.outgoing_payload.0,
            );
            bytes.field_u64("partition.block.contribution", block.contribution.0);
        }
    }
}

fn policy_fingerprint(policy: &StrategyIoPolicy) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_IO_POLICY_SCHEMA);
    bytes.field_str("label", &policy.label);
    bytes.field_str("model", "complete-object,no-recomputation");
    bytes.field_u64("fast_capacity", policy.fast_capacity.0);
    bytes.field_str("max_states", &policy.max_states.to_string());
    bytes.field_str(
        "max_linear_extensions",
        &policy.max_linear_extensions.to_string(),
    );
    bytes.finish()
}

fn entry_fingerprint(entry: &StrategyIoEntry) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.io-analysis-entry/1");
    bytes.field_digest("source_feasibility", entry.source_feasibility);
    match &entry.outcome {
        StrategyIoOutcome::ProposalRejected(error) => {
            bytes.field_str("status", "proposal-rejected");
            bytes.field_str("error", &format!("{error:?}"));
        }
        StrategyIoOutcome::RuleRejected { kind, stage, error } => {
            bytes.field_str("status", "rule-rejected");
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_str("stage", &format!("{stage:?}"));
            bytes.field_str("error", error);
        }
        StrategyIoOutcome::FeasibilityNotAdmissible { step, kind, status } => {
            bytes.field_str("status", "feasibility-not-admissible");
            bytes.field_digest("step", *step);
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_str("feasibility", &format!("{status:?}"));
        }
        StrategyIoOutcome::AnalysisOpen {
            step,
            kind,
            stage,
            error,
        } => {
            bytes.field_str("status", "analysis-open");
            bytes.field_digest("step", *step);
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_str("stage", &format!("{stage:?}"));
            bytes.field_str("error", error);
        }
        StrategyIoOutcome::Analyzed {
            step,
            kind,
            evidence,
        } => {
            bytes.field_str("status", "analyzed");
            bytes.field_digest("step", *step);
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_digest("evidence", evidence.id);
        }
    }
    bytes.finish()
}

fn space_fingerprint(space: &StrategyIoSpace) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_IO_SPACE_SCHEMA);
    bytes.field_str("label", &space.label);
    bytes.field_digest("source_feasibility_space", space.source_feasibility_space);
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
        define_strategy_feasibility_policy, enumerate_applied_strategy_candidate_space,
        enumerate_initial_strategy_choice_space, evaluate_strategy_feasibility_space,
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
        Fixture {
            semantics,
            execution,
            materialization,
            dataflow,
            choices,
            candidates,
            feasibility_policy,
            feasibility,
        }
    }

    fn evaluate(
        fixture: &Fixture,
        fast_capacity: u64,
        max_states: usize,
    ) -> (StrategyIoPolicy, StrategyIoSpace) {
        let policy =
            define_strategy_io_policy("r3d policy", fast_capacity, max_states, 1_000_000).unwrap();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let space = evaluate_strategy_io_space(
            "r3d",
            &fixture.feasibility,
            &policy,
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
    fn fourth_gate_builds_exact_games_and_analytical_bounds() {
        let fixture = fixture();
        let (policy, space) = evaluate(&fixture, 1_024, 1_000_000);
        assert_eq!(space.preserved_rejection_count(), 13);
        assert_eq!(space.finite_count(), 3);
        assert_eq!(space.analysis_open_count(), 0);
        for entry in space.entries() {
            if let StrategyIoOutcome::Analyzed { evidence, .. } = entry.outcome() {
                assert!(matches!(
                    evidence.exact(),
                    ExactIoSummary::Finite {
                        optimum_bytes: 48,
                        ..
                    }
                ));
                assert_eq!(evidence.analytical().combined_lower_bound_bytes, 48);
            }
        }
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        audit_strategy_io_space(
            &space,
            &fixture.feasibility,
            &policy,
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
    fn fourth_gate_keeps_infeasible_and_resource_open_distinct() {
        let fixture = fixture();
        let (_, infeasible) = evaluate(&fixture, 0, 1_000_000);
        assert_eq!(infeasible.io_infeasible_count(), 3);
        let (_, open) = evaluate(&fixture, 1_024, 1);
        assert_eq!(open.analysis_open_count(), 3);
    }

    #[test]
    fn fourth_gate_does_not_analyze_open_r3c_candidates() {
        let fixture = fixture();
        let feasibility_policy = define_strategy_feasibility_policy("open", None).unwrap();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let feasibility = evaluate_strategy_feasibility_space(
            "open r3c",
            &fixture.candidates,
            &feasibility_policy,
            &fixture.choices,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
        let policy = define_strategy_io_policy("r3d", 1_024, 1_000_000, 1_000_000).unwrap();
        let space = evaluate_strategy_io_space(
            "r3d skipped",
            &feasibility,
            &policy,
            &fixture.candidates,
            &feasibility_policy,
            &fixture.choices,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
        assert_eq!(space.feasibility_not_admissible_count(), 3);
        assert_eq!(space.finite_count(), 0);
    }

    #[test]
    fn fourth_gate_rejects_tampered_analysis() {
        let fixture = fixture();
        let (policy, mut space) = evaluate(&fixture, 1_024, 1_000_000);
        space.entries[0].source_feasibility = Digest::ZERO;
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        assert_eq!(
            audit_strategy_io_space(
                &space,
                &fixture.feasibility,
                &policy,
                &fixture.candidates,
                &fixture.feasibility_policy,
                &fixture.choices,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target,
            ),
            Err(StrategyIoError::StaleEntry { index: 0 })
        );
    }
}
