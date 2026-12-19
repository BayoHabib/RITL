use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{
    dataflow_graph_fingerprint, project_rewrite_graph, DataContainerId, DataflowGraph,
};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::ActionId;

use crate::{
    audit_rewrite_transaction, propose_add_tiling_transaction, propose_fusion_transaction,
    propose_transpose_layout_transaction, RewriteTransaction, RewriteTransactionError,
};

pub const STRATEGY_CHOICE_SPACE_SCHEMA: &str = "ritl.strategy.choice-space/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyApplicabilityScope {
    TransactionProposal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InitialStrategyChoice {
    Fuse {
        predecessor: ActionId,
        successor: ActionId,
        intermediate: DataContainerId,
    },
    TileAdd {
        action: ActionId,
        count: u64,
    },
    TransposeLayout {
        value: DataContainerId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyApplicability {
    Applicable(Box<RewriteTransaction>),
    Rejected(RewriteTransactionError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyChoiceEntry {
    id: Digest,
    choice: InitialStrategyChoice,
    applicability: StrategyApplicability,
}

impl StrategyChoiceEntry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn choice(&self) -> InitialStrategyChoice {
        self.choice
    }

    #[must_use]
    pub const fn applicability(&self) -> &StrategyApplicability {
        &self.applicability
    }

    #[must_use]
    pub const fn is_applicable(&self) -> bool {
        matches!(self.applicability, StrategyApplicability::Applicable(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyChoiceSpace {
    schema: &'static str,
    id: Digest,
    label: String,
    source_dataflow: Digest,
    applicability_scope: StrategyApplicabilityScope,
    tiling_counts: Vec<u64>,
    max_choices: usize,
    entries: Vec<StrategyChoiceEntry>,
}

impl StrategyChoiceSpace {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn source_dataflow(&self) -> Digest {
        self.source_dataflow
    }

    #[must_use]
    pub const fn applicability_scope(&self) -> StrategyApplicabilityScope {
        self.applicability_scope
    }

    #[must_use]
    pub fn tiling_counts(&self) -> &[u64] {
        &self.tiling_counts
    }

    #[must_use]
    pub const fn max_choices(&self) -> usize {
        self.max_choices
    }

    #[must_use]
    pub fn entries(&self) -> &[StrategyChoiceEntry] {
        &self.entries
    }

    #[must_use]
    pub fn applicable_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.is_applicable())
            .count()
    }

    #[must_use]
    pub fn rejected_count(&self) -> usize {
        self.entries.len() - self.applicable_count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyChoiceSpaceError {
    EmptyLabel,
    ZeroChoiceLimit,
    DuplicateTilingCount(u64),
    InvalidSourceProjection(String),
    ChoiceCountOverflow,
    ChoiceLimitExceeded { required: u128, limit: usize },
    SourceMismatch { expected: Digest, found: Digest },
    StaleChoice { index: usize },
    StaleSpace,
}

impl fmt::Display for StrategyChoiceSpaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "strategy choice-space label must not be empty"),
            Self::ZeroChoiceLimit => write!(f, "strategy choice limit must be positive"),
            Self::DuplicateTilingCount(count) => {
                write!(f, "strategy choice space repeats tiling count {count}")
            }
            Self::InvalidSourceProjection(error) => {
                write!(f, "strategy choice source projection is invalid: {error}")
            }
            Self::ChoiceCountOverflow => write!(f, "strategy choice count overflows u128"),
            Self::ChoiceLimitExceeded { required, limit } => write!(
                f,
                "strategy choice space needs {required} entries, exceeding limit {limit}"
            ),
            Self::SourceMismatch { expected, found } => write!(
                f,
                "strategy choice space consumes dataflow {expected}, not {found}"
            ),
            Self::StaleChoice { index } => {
                write!(
                    f,
                    "strategy applicability decision {index} is not canonical"
                )
            }
            Self::StaleSpace => write!(f, "strategy choice space is not canonical"),
        }
    }
}

impl std::error::Error for StrategyChoiceSpaceError {}

pub fn enumerate_initial_strategy_choice_space(
    label: &str,
    source: &DataflowGraph,
    tiling_counts: &[u64],
    max_choices: usize,
) -> Result<StrategyChoiceSpace, StrategyChoiceSpaceError> {
    if label.trim().is_empty() {
        return Err(StrategyChoiceSpaceError::EmptyLabel);
    }
    if max_choices == 0 {
        return Err(StrategyChoiceSpaceError::ZeroChoiceLimit);
    }
    project_rewrite_graph(source)
        .map_err(|error| StrategyChoiceSpaceError::InvalidSourceProjection(error.to_string()))?;
    let mut unique_counts = BTreeSet::new();
    for count in tiling_counts {
        if !unique_counts.insert(*count) {
            return Err(StrategyChoiceSpaceError::DuplicateTilingCount(*count));
        }
    }
    let action_count = source.actions.len() as u128;
    let container_count = source.containers.len() as u128;
    let ordered_action_pairs = action_count
        .checked_mul(action_count.saturating_sub(1))
        .ok_or(StrategyChoiceSpaceError::ChoiceCountOverflow)?;
    let fusion_count = ordered_action_pairs
        .checked_mul(container_count)
        .ok_or(StrategyChoiceSpaceError::ChoiceCountOverflow)?;
    let tiling_count = action_count
        .checked_mul(tiling_counts.len() as u128)
        .ok_or(StrategyChoiceSpaceError::ChoiceCountOverflow)?;
    let required = fusion_count
        .checked_add(tiling_count)
        .and_then(|count| count.checked_add(container_count))
        .ok_or(StrategyChoiceSpaceError::ChoiceCountOverflow)?;
    if required > max_choices as u128 {
        return Err(StrategyChoiceSpaceError::ChoiceLimitExceeded {
            required,
            limit: max_choices,
        });
    }

    let source_dataflow = dataflow_graph_fingerprint(source);
    let mut entries = Vec::with_capacity(required as usize);
    for predecessor in &source.actions {
        for successor in &source.actions {
            if predecessor.id == successor.id {
                continue;
            }
            for intermediate in &source.containers {
                let choice = InitialStrategyChoice::Fuse {
                    predecessor: predecessor.id,
                    successor: successor.id,
                    intermediate: intermediate.id,
                };
                entries.push(build_entry(choice, source));
            }
        }
    }
    for action in &source.actions {
        for count in tiling_counts {
            entries.push(build_entry(
                InitialStrategyChoice::TileAdd {
                    action: action.id,
                    count: *count,
                },
                source,
            ));
        }
    }
    for container in &source.containers {
        entries.push(build_entry(
            InitialStrategyChoice::TransposeLayout {
                value: container.id,
            },
            source,
        ));
    }
    let mut space = StrategyChoiceSpace {
        schema: STRATEGY_CHOICE_SPACE_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_dataflow,
        applicability_scope: StrategyApplicabilityScope::TransactionProposal,
        tiling_counts: tiling_counts.to_vec(),
        max_choices,
        entries,
    };
    space.id = space_fingerprint(&space);
    Ok(space)
}

pub fn audit_strategy_choice_space(
    space: &StrategyChoiceSpace,
    source: &DataflowGraph,
) -> Result<(), StrategyChoiceSpaceError> {
    let found = dataflow_graph_fingerprint(source);
    if space.source_dataflow != found {
        return Err(StrategyChoiceSpaceError::SourceMismatch {
            expected: space.source_dataflow,
            found,
        });
    }
    for (index, entry) in space.entries.iter().enumerate() {
        let expected = build_entry(entry.choice, source);
        if *entry != expected {
            return Err(StrategyChoiceSpaceError::StaleChoice { index });
        }
        if let StrategyApplicability::Applicable(transaction) = &entry.applicability {
            audit_rewrite_transaction(transaction, source)
                .map_err(|_| StrategyChoiceSpaceError::StaleChoice { index })?;
        }
    }
    let expected = enumerate_initial_strategy_choice_space(
        &space.label,
        source,
        &space.tiling_counts,
        space.max_choices,
    )?;
    if *space != expected || space.id != space_fingerprint(space) {
        return Err(StrategyChoiceSpaceError::StaleSpace);
    }
    Ok(())
}

#[must_use]
pub fn dump_strategy_choice_space(space: &StrategyChoiceSpace) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY CHOICE SPACE {}", space.label);
    let _ = writeln!(output, "schema: {}", space.schema);
    let _ = writeln!(output, "id: {}", space.id);
    let _ = writeln!(output, "source_dataflow: {}", space.source_dataflow);
    let _ = writeln!(output, "applicability_scope: transaction-proposal");
    let _ = writeln!(output, "tiling_counts: {:?}", space.tiling_counts);
    let _ = writeln!(output, "choice_limit: {}", space.max_choices);
    let _ = writeln!(output, "choices: {}", space.entries.len());
    let _ = writeln!(output, "applicable: {}", space.applicable_count());
    let _ = writeln!(output, "rejected: {}", space.rejected_count());
    for (index, entry) in space.entries.iter().enumerate() {
        match &entry.applicability {
            StrategyApplicability::Applicable(transaction) => {
                let _ = writeln!(
                    output,
                    "choice {index}: {} [{}] proposal-applicable transaction={}",
                    choice_name(entry.choice),
                    entry.id,
                    transaction.id()
                );
            }
            StrategyApplicability::Rejected(error) => {
                let _ = writeln!(
                    output,
                    "choice {index}: {} [{}] rejected={error}",
                    choice_name(entry.choice),
                    entry.id
                );
            }
        }
    }
    output
}

fn build_entry(choice: InitialStrategyChoice, source: &DataflowGraph) -> StrategyChoiceEntry {
    let name = choice_name(choice);
    let applicability = match choice {
        InitialStrategyChoice::Fuse {
            predecessor,
            successor,
            intermediate,
        } => propose_fusion_transaction(&name, source, predecessor, successor, intermediate),
        InitialStrategyChoice::TileAdd { action, count } => {
            propose_add_tiling_transaction(&name, source, action, count)
        }
        InitialStrategyChoice::TransposeLayout { value } => {
            propose_transpose_layout_transaction(&name, source, value)
        }
    }
    .map_or_else(StrategyApplicability::Rejected, |transaction| {
        StrategyApplicability::Applicable(Box::new(transaction))
    });
    let mut entry = StrategyChoiceEntry {
        id: Digest::ZERO,
        choice,
        applicability,
    };
    entry.id = entry_fingerprint(&entry);
    entry
}

fn choice_name(choice: InitialStrategyChoice) -> String {
    match choice {
        InitialStrategyChoice::Fuse {
            predecessor,
            successor,
            intermediate,
        } => format!(
            "search-fuse-a{}-a{}-v{}",
            predecessor.0, successor.0, intermediate.0
        ),
        InitialStrategyChoice::TileAdd { action, count } => {
            format!("search-tile-a{}-n{count}", action.0)
        }
        InitialStrategyChoice::TransposeLayout { value } => {
            format!("search-layout-v{}", value.0)
        }
    }
}

fn entry_fingerprint(entry: &StrategyChoiceEntry) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.choice/1");
    encode_choice(&mut bytes, entry.choice);
    match &entry.applicability {
        StrategyApplicability::Applicable(transaction) => {
            bytes.field_str("status", "applicable");
            bytes.field_digest("transaction", transaction.id());
        }
        StrategyApplicability::Rejected(error) => {
            bytes.field_str("status", "rejected");
            bytes.field_str("error", &format!("{error:?}"));
        }
    }
    bytes.finish()
}

fn space_fingerprint(space: &StrategyChoiceSpace) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_CHOICE_SPACE_SCHEMA);
    bytes.field_str("label", &space.label);
    bytes.field_digest("source_dataflow", space.source_dataflow);
    bytes.field_str("applicability_scope", "transaction-proposal");
    for (index, count) in space.tiling_counts.iter().enumerate() {
        bytes.field_u64(&format!("tiling_count.{index}"), *count);
    }
    bytes.field_str("max_choices", &space.max_choices.to_string());
    for (index, entry) in space.entries.iter().enumerate() {
        bytes.field_digest(&format!("choice.{index}"), entry.id);
    }
    bytes.finish()
}

fn encode_choice(bytes: &mut CanonicalBytes, choice: InitialStrategyChoice) {
    match choice {
        InitialStrategyChoice::Fuse {
            predecessor,
            successor,
            intermediate,
        } => {
            bytes.field_str("kind", "fusion");
            bytes.field_u64("predecessor", u64::from(predecessor.0));
            bytes.field_u64("successor", u64::from(successor.0));
            bytes.field_u64("intermediate", u64::from(intermediate.0));
        }
        InitialStrategyChoice::TileAdd { action, count } => {
            bytes.field_str("kind", "tiling");
            bytes.field_u64("action", u64::from(action.0));
            bytes.field_u64("count", count);
        }
        InitialStrategyChoice::TransposeLayout { value } => {
            bytes.field_str("kind", "layout");
            bytes.field_u64("value", u64::from(value.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_materialization::MaterializationIr;

    fn fixture() -> DataflowGraph {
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
        let execution = executions.graph(plan.execution).unwrap();
        let materialization = MaterializationIr::from_hir(plan, execution).unwrap();
        ritl_dataflow::lower_registered_kernel_geometry(execution, &materialization).unwrap()
    }

    #[test]
    fn finite_logical_space_records_both_admission_outcomes() {
        let dataflow = fixture();
        let space =
            enumerate_initial_strategy_choice_space("r3a fixture", &dataflow, &[2, 3], 1_000)
                .unwrap();
        let actions = dataflow.actions.len();
        let containers = dataflow.containers.len();
        let expected = actions * actions.saturating_sub(1) * containers + actions * 2 + containers;
        assert_eq!(space.entries().len(), expected);
        assert_eq!(
            space.applicability_scope(),
            StrategyApplicabilityScope::TransactionProposal
        );
        assert!(space.applicable_count() > 0);
        assert!(space.rejected_count() > 0);
        assert_eq!(space.applicable_count() + space.rejected_count(), expected);
        audit_strategy_choice_space(&space, &dataflow).unwrap();
        assert!(dump_strategy_choice_space(&space).contains("rejected="));
    }

    #[test]
    fn choice_limit_and_applicability_tampering_are_rejected() {
        let dataflow = fixture();
        assert!(matches!(
            enumerate_initial_strategy_choice_space("too large", &dataflow, &[2, 3], 1),
            Err(StrategyChoiceSpaceError::ChoiceLimitExceeded { .. })
        ));
        assert_eq!(
            enumerate_initial_strategy_choice_space("duplicate", &dataflow, &[2, 2], 1_000),
            Err(StrategyChoiceSpaceError::DuplicateTilingCount(2))
        );

        let mut space =
            enumerate_initial_strategy_choice_space("tampered", &dataflow, &[2], 1_000).unwrap();
        space.entries[0].applicability =
            StrategyApplicability::Rejected(RewriteTransactionError::MissingPrimitivePrecedence);
        assert_eq!(
            audit_strategy_choice_space(&space, &dataflow),
            Err(StrategyChoiceSpaceError::StaleChoice { index: 0 })
        );
    }
}
