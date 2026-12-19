use std::fmt::{self, Write as _};

use ritl_dataflow::{audit_dataflow_graph, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::{materialization_fingerprint, MaterializationIr};
use ritl_semantics::{semantic_graph_hash, SemanticGraph};

use crate::{
    apply_add_tiling, apply_conv2d_relu_fusion, apply_transpose_layout,
    audit_strategy_choice_space, compose_fusion_strategy_step, compose_layout_strategy_step,
    compose_tiling_strategy_step, rebuild_fusion_machine_open_resources,
    rebuild_layout_machine_open_resources, rebuild_tiling_machine_open_resources,
    InitialStrategyChoice, StrategyApplicability, StrategyChoiceEntry, StrategyChoiceSpace,
    StrategyChoiceSpaceError, StrategyStep, StrategyStepKind,
};

pub const STRATEGY_CANDIDATE_SPACE_SCHEMA: &str = "ritl.strategy.candidate-space/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyCandidateStage {
    Application,
    ResourceRebuild,
    StepComposition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyCandidateOutcome {
    ProposalRejected(crate::RewriteTransactionError),
    RuleRejected {
        kind: StrategyStepKind,
        stage: StrategyCandidateStage,
        error: String,
    },
    Admitted(Box<StrategyStep>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyCandidateEntry {
    id: Digest,
    source_choice: Digest,
    outcome: StrategyCandidateOutcome,
}

impl StrategyCandidateEntry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_choice(&self) -> Digest {
        self.source_choice
    }

    #[must_use]
    pub const fn outcome(&self) -> &StrategyCandidateOutcome {
        &self.outcome
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyCandidateSpace {
    schema: &'static str,
    id: Digest,
    label: String,
    source_choice_space: Digest,
    source_execution: Digest,
    source_materialization: Digest,
    semantic_target: Digest,
    max_fiber_visits: u128,
    max_memory_states: usize,
    entries: Vec<StrategyCandidateEntry>,
}

impl StrategyCandidateSpace {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn source_choice_space(&self) -> Digest {
        self.source_choice_space
    }

    #[must_use]
    pub const fn source_execution(&self) -> Digest {
        self.source_execution
    }

    #[must_use]
    pub const fn source_materialization(&self) -> Digest {
        self.source_materialization
    }

    #[must_use]
    pub const fn semantic_target(&self) -> Digest {
        self.semantic_target
    }

    #[must_use]
    pub fn entries(&self) -> &[StrategyCandidateEntry] {
        &self.entries
    }

    #[must_use]
    pub fn proposal_rejected_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.outcome, StrategyCandidateOutcome::ProposalRejected(_)))
            .count()
    }

    #[must_use]
    pub fn rule_rejected_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.outcome, StrategyCandidateOutcome::RuleRejected { .. }))
            .count()
    }

    #[must_use]
    pub fn admitted_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.outcome, StrategyCandidateOutcome::Admitted(_)))
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyCandidateSpaceError {
    EmptyLabel,
    ChoiceSpace(StrategyChoiceSpaceError),
    InvalidSource(String),
    SourceIdentityMismatch { component: &'static str },
    StaleEntry { index: usize },
    StaleSpace,
}

impl fmt::Display for StrategyCandidateSpaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "strategy candidate-space label must not be empty"),
            Self::ChoiceSpace(error) => error.fmt(f),
            Self::InvalidSource(error) => {
                write!(f, "strategy candidate source tuple is invalid: {error}")
            }
            Self::SourceIdentityMismatch { component } => write!(
                f,
                "strategy candidate space consumes another {component} identity"
            ),
            Self::StaleEntry { index } => {
                write!(f, "applied strategy admission {index} is not canonical")
            }
            Self::StaleSpace => write!(f, "strategy candidate space is not canonical"),
        }
    }
}

impl std::error::Error for StrategyCandidateSpaceError {}

impl From<StrategyChoiceSpaceError> for StrategyCandidateSpaceError {
    fn from(value: StrategyChoiceSpaceError) -> Self {
        Self::ChoiceSpace(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn enumerate_applied_strategy_candidate_space(
    label: &str,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<StrategyCandidateSpace, StrategyCandidateSpaceError> {
    if label.trim().is_empty() {
        return Err(StrategyCandidateSpaceError::EmptyLabel);
    }
    audit_strategy_choice_space(choice_space, source_dataflow)?;
    audit_dataflow_graph(source_dataflow, source_execution, source_materialization)
        .map_err(|error| StrategyCandidateSpaceError::InvalidSource(error.to_string()))?;
    if source_execution.target != target.id {
        return Err(StrategyCandidateSpaceError::InvalidSource(
            "execution target differs from the semantic graph".to_owned(),
        ));
    }
    let source_execution_id = execution_graph_hash(source_execution);
    let source_materialization_id =
        materialization_fingerprint(source_materialization, source_execution_id);
    let semantic_target = semantic_graph_hash(target);
    let entries = choice_space
        .entries()
        .iter()
        .map(|choice| {
            build_candidate_entry(
                choice,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
        })
        .collect();
    let mut space = StrategyCandidateSpace {
        schema: STRATEGY_CANDIDATE_SPACE_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_choice_space: choice_space.id(),
        source_execution: source_execution_id,
        source_materialization: source_materialization_id,
        semantic_target,
        max_fiber_visits,
        max_memory_states,
        entries,
    };
    space.id = space_fingerprint(&space);
    Ok(space)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_strategy_candidate_space(
    space: &StrategyCandidateSpace,
    choice_space: &StrategyChoiceSpace,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), StrategyCandidateSpaceError> {
    if space.source_choice_space != choice_space.id() {
        return Err(StrategyCandidateSpaceError::SourceIdentityMismatch {
            component: "choice-space",
        });
    }
    let execution = execution_graph_hash(source_execution);
    if space.source_execution != execution {
        return Err(StrategyCandidateSpaceError::SourceIdentityMismatch {
            component: "execution",
        });
    }
    if space.source_materialization
        != materialization_fingerprint(source_materialization, execution)
    {
        return Err(StrategyCandidateSpaceError::SourceIdentityMismatch {
            component: "materialization",
        });
    }
    if space.semantic_target != semantic_graph_hash(target) {
        return Err(StrategyCandidateSpaceError::SourceIdentityMismatch {
            component: "semantic-target",
        });
    }
    audit_strategy_choice_space(choice_space, source_dataflow)?;
    for (index, (entry, choice)) in space.entries.iter().zip(choice_space.entries()).enumerate() {
        let expected = build_candidate_entry(
            choice,
            source_execution,
            source_materialization,
            source_dataflow,
            target,
            space.max_fiber_visits,
            space.max_memory_states,
        );
        if *entry != expected {
            return Err(StrategyCandidateSpaceError::StaleEntry { index });
        }
    }
    if space.entries.len() != choice_space.entries().len() {
        return Err(StrategyCandidateSpaceError::StaleSpace);
    }
    let expected = enumerate_applied_strategy_candidate_space(
        &space.label,
        choice_space,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
        space.max_fiber_visits,
        space.max_memory_states,
    )?;
    if *space != expected || space.id != space_fingerprint(space) {
        return Err(StrategyCandidateSpaceError::StaleSpace);
    }
    Ok(())
}

#[must_use]
pub fn dump_strategy_candidate_space(space: &StrategyCandidateSpace) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY CANDIDATE SPACE {}", space.label);
    let _ = writeln!(output, "schema: {}", space.schema);
    let _ = writeln!(output, "id: {}", space.id);
    let _ = writeln!(output, "source_choice_space: {}", space.source_choice_space);
    let _ = writeln!(output, "source_execution: {}", space.source_execution);
    let _ = writeln!(
        output,
        "source_materialization: {}",
        space.source_materialization
    );
    let _ = writeln!(output, "semantic_target: {}", space.semantic_target);
    let _ = writeln!(output, "admission_scope: applied-strategy-step");
    let _ = writeln!(output, "max_fiber_visits: {}", space.max_fiber_visits);
    let _ = writeln!(output, "max_memory_states: {}", space.max_memory_states);
    let _ = writeln!(output, "entries: {}", space.entries.len());
    let _ = writeln!(
        output,
        "proposal_rejected: {}",
        space.proposal_rejected_count()
    );
    let _ = writeln!(output, "rule_rejected: {}", space.rule_rejected_count());
    let _ = writeln!(output, "admitted: {}", space.admitted_count());
    for (index, entry) in space.entries.iter().enumerate() {
        match &entry.outcome {
            StrategyCandidateOutcome::ProposalRejected(error) => {
                let _ = writeln!(
                    output,
                    "entry {index}: choice={} [{}] proposal-rejected={error}",
                    entry.source_choice, entry.id
                );
            }
            StrategyCandidateOutcome::RuleRejected { kind, stage, error } => {
                let _ = writeln!(
                    output,
                    "entry {index}: choice={} [{}] rule-rejected kind={kind:?},stage={stage:?},error={error}",
                    entry.source_choice, entry.id
                );
            }
            StrategyCandidateOutcome::Admitted(step) => {
                let _ = writeln!(
                    output,
                    "entry {index}: choice={} [{}] admitted kind={:?},step={}",
                    entry.source_choice,
                    entry.id,
                    step.kind(),
                    step.id()
                );
            }
        }
    }
    output
}

#[allow(clippy::too_many_arguments)]
fn build_candidate_entry(
    choice: &StrategyChoiceEntry,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> StrategyCandidateEntry {
    let outcome = match choice.applicability() {
        StrategyApplicability::Rejected(error) => {
            StrategyCandidateOutcome::ProposalRejected(error.clone())
        }
        StrategyApplicability::Applicable(transaction) => apply_choice(
            choice.choice(),
            transaction,
            source_execution,
            source_materialization,
            source_dataflow,
            target,
            max_fiber_visits,
            max_memory_states,
        )
        .map_or_else(
            |(kind, stage, error)| StrategyCandidateOutcome::RuleRejected { kind, stage, error },
            |step| StrategyCandidateOutcome::Admitted(Box::new(step)),
        ),
    };
    let mut entry = StrategyCandidateEntry {
        id: Digest::ZERO,
        source_choice: choice.id(),
        outcome,
    };
    entry.id = entry_fingerprint(&entry);
    entry
}

type RuleFailure = (StrategyStepKind, StrategyCandidateStage, String);

#[allow(clippy::too_many_arguments)]
fn apply_choice(
    choice: InitialStrategyChoice,
    transaction: &crate::RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
    max_fiber_visits: u128,
    max_memory_states: usize,
) -> Result<StrategyStep, RuleFailure> {
    match choice {
        InitialStrategyChoice::Fuse { .. } => {
            let kind = StrategyStepKind::FuseConv2dRelu;
            let candidate = apply_conv2d_relu_fusion(
                transaction,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| (kind, StrategyCandidateStage::Application, error.to_string()))?;
            let resources = rebuild_fusion_machine_open_resources(
                &candidate,
                transaction,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| {
                (
                    kind,
                    StrategyCandidateStage::ResourceRebuild,
                    error.to_string(),
                )
            })?;
            compose_fusion_strategy_step(
                transaction.name(),
                transaction,
                &candidate,
                &resources,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map(Into::into)
            .map_err(|error| {
                (
                    kind,
                    StrategyCandidateStage::StepComposition,
                    error.to_string(),
                )
            })
        }
        InitialStrategyChoice::TileAdd { .. } => {
            let kind = StrategyStepKind::TileAdd;
            let candidate = apply_add_tiling(
                transaction,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| (kind, StrategyCandidateStage::Application, error.to_string()))?;
            let resources = rebuild_tiling_machine_open_resources(
                &candidate,
                transaction,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| {
                (
                    kind,
                    StrategyCandidateStage::ResourceRebuild,
                    error.to_string(),
                )
            })?;
            compose_tiling_strategy_step(
                transaction.name(),
                transaction,
                &candidate,
                &resources,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map(Into::into)
            .map_err(|error| {
                (
                    kind,
                    StrategyCandidateStage::StepComposition,
                    error.to_string(),
                )
            })
        }
        InitialStrategyChoice::TransposeLayout { .. } => {
            let kind = StrategyStepKind::TransposeLayout;
            let candidate = apply_transpose_layout(
                transaction,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
            )
            .map_err(|error| (kind, StrategyCandidateStage::Application, error.to_string()))?;
            let resources = rebuild_layout_machine_open_resources(
                &candidate,
                transaction,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| {
                (
                    kind,
                    StrategyCandidateStage::ResourceRebuild,
                    error.to_string(),
                )
            })?;
            compose_layout_strategy_step(
                transaction.name(),
                transaction,
                &candidate,
                &resources,
                source_execution,
                source_materialization,
                source_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map(Into::into)
            .map_err(|error| {
                (
                    kind,
                    StrategyCandidateStage::StepComposition,
                    error.to_string(),
                )
            })
        }
    }
}

fn entry_fingerprint(entry: &StrategyCandidateEntry) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.candidate-admission/1");
    bytes.field_digest("source_choice", entry.source_choice);
    match &entry.outcome {
        StrategyCandidateOutcome::ProposalRejected(error) => {
            bytes.field_str("status", "proposal-rejected");
            bytes.field_str("error", &format!("{error:?}"));
        }
        StrategyCandidateOutcome::RuleRejected { kind, stage, error } => {
            bytes.field_str("status", "rule-rejected");
            bytes.field_str("kind", &format!("{kind:?}"));
            bytes.field_str("stage", &format!("{stage:?}"));
            bytes.field_str("error", error);
        }
        StrategyCandidateOutcome::Admitted(step) => {
            bytes.field_str("status", "admitted");
            bytes.field_str("kind", &format!("{:?}", step.kind()));
            bytes.field_digest("step", step.id());
        }
    }
    bytes.finish()
}

fn space_fingerprint(space: &StrategyCandidateSpace) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_CANDIDATE_SPACE_SCHEMA);
    bytes.field_str("label", &space.label);
    bytes.field_digest("source_choice_space", space.source_choice_space);
    bytes.field_digest("source_execution", space.source_execution);
    bytes.field_digest("source_materialization", space.source_materialization);
    bytes.field_digest("semantic_target", space.semantic_target);
    bytes.field_str("max_fiber_visits", &space.max_fiber_visits.to_string());
    bytes.field_str("max_memory_states", &space.max_memory_states.to_string());
    for (index, entry) in space.entries.iter().enumerate() {
        bytes.field_digest(&format!("entry.{index}"), entry.id);
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enumerate_initial_strategy_choice_space;

    fn fixture() -> (
        ritl_semantics::SemanticProgram,
        ExecutionGraph,
        MaterializationIr,
        DataflowGraph,
    ) {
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
        (semantics, execution, materialization, dataflow)
    }

    #[test]
    fn second_gate_preserves_proposal_and_rule_rejections() {
        let (semantics, execution, materialization, dataflow) = fixture();
        let target = semantics.graph(execution.target).unwrap();
        let choices =
            enumerate_initial_strategy_choice_space("r3a", &dataflow, &[2, 3], 1_000).unwrap();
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
        assert_eq!(candidates.entries().len(), choices.entries().len());
        assert_eq!(candidates.proposal_rejected_count(), 12);
        assert_eq!(candidates.rule_rejected_count(), 1);
        assert_eq!(candidates.admitted_count(), 3);
        audit_strategy_candidate_space(
            &candidates,
            &choices,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        assert!(dump_strategy_candidate_space(&candidates).contains("admission_scope"));
    }

    #[test]
    fn second_gate_rejects_tampered_admission() {
        let (semantics, execution, materialization, dataflow) = fixture();
        let target = semantics.graph(execution.target).unwrap();
        let choices =
            enumerate_initial_strategy_choice_space("r3a", &dataflow, &[2], 1_000).unwrap();
        let mut candidates = enumerate_applied_strategy_candidate_space(
            "r3b tampered",
            &choices,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        candidates.entries[0].outcome = StrategyCandidateOutcome::RuleRejected {
            kind: StrategyStepKind::FuseConv2dRelu,
            stage: StrategyCandidateStage::Application,
            error: "fabricated rejection".to_owned(),
        };
        assert_eq!(
            audit_strategy_candidate_space(
                &candidates,
                &choices,
                &execution,
                &materialization,
                &dataflow,
                target,
            ),
            Err(StrategyCandidateSpaceError::StaleEntry { index: 0 })
        );
    }
}
