use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use ritl_analysis::EvidenceSource;
use ritl_dataflow::DataflowGraph;
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_strategy_ranking_space, StrategyCandidateSpace, StrategyChoiceSpace,
    StrategyEmpiricalCatalog, StrategyFeasibilityPolicy, StrategyFeasibilitySpace,
    StrategyIoPolicy, StrategyIoSpace, StrategyParetoIneligibleReason, StrategyParetoPointStatus,
    StrategyParetoPolicy, StrategyParetoSpace, StrategyRankingError, StrategyRankingOutcome,
    StrategyRankingPolicy, StrategyRankingSpace, StrategyStepKind,
};

pub const STRATEGY_HEURISTIC_POLICY_SCHEMA: &str = "ritl.strategy.heuristic-policy/1";
pub const STRATEGY_HEURISTIC_PROPOSAL_SCHEMA: &str = "ritl.strategy.heuristic-proposal/1";
pub const STRATEGY_HEURISTIC_SPACE_SCHEMA: &str = "ritl.strategy.heuristic-space/1";
pub const STRATEGY_HEURISTIC_CLAIM_SCOPE: &str = "evaluation-order-only";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyObjectiveDirection {
    Minimize,
    Maximize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyHeuristicPolicy {
    schema: &'static str,
    id: Digest,
    label: String,
    objective: String,
    unit: String,
    direction: StrategyObjectiveDirection,
    selection_limit: usize,
    claim_scope: &'static str,
}

impl StrategyHeuristicPolicy {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn objective(&self) -> &str {
        &self.objective
    }

    #[must_use]
    pub fn unit(&self) -> &str {
        &self.unit
    }

    #[must_use]
    pub const fn direction(&self) -> StrategyObjectiveDirection {
        self.direction
    }

    #[must_use]
    pub const fn selection_limit(&self) -> usize {
        self.selection_limit
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyHeuristicEstimate {
    step: Digest,
    value: u128,
}

impl StrategyHeuristicEstimate {
    #[must_use]
    pub const fn step(&self) -> Digest {
        self.step
    }

    #[must_use]
    pub const fn value(&self) -> u128 {
        self.value
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyHeuristicProposal {
    schema: &'static str,
    id: Digest,
    label: String,
    source_ranking_space: Digest,
    policy: Digest,
    engine: String,
    evidence_commitment: Digest,
    evidence_source: EvidenceSource,
    estimates: Vec<StrategyHeuristicEstimate>,
}

impl StrategyHeuristicProposal {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_ranking_space(&self) -> Digest {
        self.source_ranking_space
    }

    #[must_use]
    pub const fn policy(&self) -> Digest {
        self.policy
    }

    #[must_use]
    pub fn engine(&self) -> &str {
        &self.engine
    }

    #[must_use]
    pub const fn evidence_commitment(&self) -> Digest {
        self.evidence_commitment
    }

    #[must_use]
    pub const fn evidence_source(&self) -> EvidenceSource {
        self.evidence_source
    }

    #[must_use]
    pub fn estimates(&self) -> &[StrategyHeuristicEstimate] {
        &self.estimates
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyHeuristicDisposition {
    Selected {
        heuristic_rank: usize,
        selection_rank: usize,
        estimate: u128,
    },
    DeferredByBudget {
        heuristic_rank: usize,
        estimate: u128,
    },
    NotProposed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyHeuristicPoint {
    step: Digest,
    kind: StrategyStepKind,
    pareto_status: StrategyParetoPointStatus,
    pareto_dominators: Vec<Digest>,
    model_rank: usize,
    empirical_rank: Option<usize>,
    disposition: StrategyHeuristicDisposition,
}

impl StrategyHeuristicPoint {
    #[must_use]
    pub const fn step(&self) -> Digest {
        self.step
    }

    #[must_use]
    pub const fn kind(&self) -> StrategyStepKind {
        self.kind
    }

    #[must_use]
    pub const fn pareto_status(&self) -> StrategyParetoPointStatus {
        self.pareto_status
    }

    #[must_use]
    pub fn pareto_dominators(&self) -> &[Digest] {
        &self.pareto_dominators
    }

    #[must_use]
    pub const fn model_rank(&self) -> usize {
        self.model_rank
    }

    #[must_use]
    pub const fn empirical_rank(&self) -> Option<usize> {
        self.empirical_rank
    }

    #[must_use]
    pub const fn disposition(&self) -> StrategyHeuristicDisposition {
        self.disposition
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyHeuristicOutcome {
    Ineligible {
        reason: StrategyParetoIneligibleReason,
    },
    Eligible(Box<StrategyHeuristicPoint>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyHeuristicEntry {
    id: Digest,
    source_ranking_entry: Digest,
    outcome: StrategyHeuristicOutcome,
}

impl StrategyHeuristicEntry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_ranking_entry(&self) -> Digest {
        self.source_ranking_entry
    }

    #[must_use]
    pub const fn outcome(&self) -> &StrategyHeuristicOutcome {
        &self.outcome
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyHeuristicSpace {
    schema: &'static str,
    id: Digest,
    label: String,
    source_ranking_space: Digest,
    policy: Digest,
    proposal: Digest,
    compatibility_class: Digest,
    entries: Vec<StrategyHeuristicEntry>,
    heuristic_order: Vec<Digest>,
    selected_order: Vec<Digest>,
}

impl StrategyHeuristicSpace {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn source_ranking_space(&self) -> Digest {
        self.source_ranking_space
    }

    #[must_use]
    pub const fn policy(&self) -> Digest {
        self.policy
    }

    #[must_use]
    pub const fn proposal(&self) -> Digest {
        self.proposal
    }

    #[must_use]
    pub const fn compatibility_class(&self) -> Digest {
        self.compatibility_class
    }

    #[must_use]
    pub fn entries(&self) -> &[StrategyHeuristicEntry] {
        &self.entries
    }

    #[must_use]
    pub fn heuristic_order(&self) -> &[Digest] {
        &self.heuristic_order
    }

    #[must_use]
    pub fn selected_order(&self) -> &[Digest] {
        &self.selected_order
    }

    #[must_use]
    pub fn selected_count(&self) -> usize {
        self.selected_order.len()
    }

    #[must_use]
    pub fn deferred_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                matches!(
                    entry.outcome,
                    StrategyHeuristicOutcome::Eligible(ref point)
                        if !matches!(point.disposition, StrategyHeuristicDisposition::Selected { .. })
                )
            })
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyHeuristicError {
    EmptyLabel,
    EmptyObjective,
    EmptyUnit,
    EmptyEngine,
    ZeroSelectionLimit,
    ZeroEvidenceCommitment,
    EmptyProposal,
    DuplicateEstimate { step: Digest },
    UnknownOrIneligibleStep { step: Digest },
    Ranking(StrategyRankingError),
    PolicyNotCanonical,
    ProposalNotCanonical,
    ProposalSourceMismatch,
    ProposalPolicyMismatch,
    SourceRankingSpaceMismatch,
    PolicyMismatch,
    ProposalMismatch,
    StaleEntry { index: usize },
    StaleSpace,
}

impl fmt::Display for StrategyHeuristicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "strategy heuristic label must not be empty"),
            Self::EmptyObjective => write!(f, "strategy heuristic objective must not be empty"),
            Self::EmptyUnit => write!(f, "strategy heuristic unit must not be empty"),
            Self::EmptyEngine => write!(f, "strategy heuristic engine must not be empty"),
            Self::ZeroSelectionLimit => {
                write!(f, "strategy heuristic selection limit must be positive")
            }
            Self::ZeroEvidenceCommitment => {
                write!(f, "strategy heuristic evidence commitment must be nonzero")
            }
            Self::EmptyProposal => {
                write!(f, "strategy heuristic proposal must contain an estimate")
            }
            Self::DuplicateEstimate { step } => write!(f, "strategy heuristic repeats step {step}"),
            Self::UnknownOrIneligibleStep { step } => write!(
                f,
                "strategy heuristic references unknown or ineligible step {step}"
            ),
            Self::Ranking(error) => error.fmt(f),
            Self::PolicyNotCanonical => write!(f, "strategy heuristic policy is not canonical"),
            Self::ProposalNotCanonical => write!(f, "strategy heuristic proposal is not canonical"),
            Self::ProposalSourceMismatch => write!(
                f,
                "strategy heuristic proposal consumes another ranking space"
            ),
            Self::ProposalPolicyMismatch => {
                write!(f, "strategy heuristic proposal consumes another policy")
            }
            Self::SourceRankingSpaceMismatch => {
                write!(f, "strategy heuristic space consumes another ranking space")
            }
            Self::PolicyMismatch => write!(f, "strategy heuristic space consumes another policy"),
            Self::ProposalMismatch => {
                write!(f, "strategy heuristic space consumes another proposal")
            }
            Self::StaleEntry { index } => {
                write!(f, "strategy heuristic entry {index} is not canonical")
            }
            Self::StaleSpace => write!(f, "strategy heuristic space is not canonical"),
        }
    }
}

impl std::error::Error for StrategyHeuristicError {}

impl From<StrategyRankingError> for StrategyHeuristicError {
    fn from(value: StrategyRankingError) -> Self {
        Self::Ranking(value)
    }
}

pub fn define_strategy_heuristic_policy(
    label: &str,
    objective: &str,
    unit: &str,
    direction: StrategyObjectiveDirection,
    selection_limit: usize,
) -> Result<StrategyHeuristicPolicy, StrategyHeuristicError> {
    if label.trim().is_empty() {
        return Err(StrategyHeuristicError::EmptyLabel);
    }
    if objective.trim().is_empty() {
        return Err(StrategyHeuristicError::EmptyObjective);
    }
    if unit.trim().is_empty() {
        return Err(StrategyHeuristicError::EmptyUnit);
    }
    if selection_limit == 0 {
        return Err(StrategyHeuristicError::ZeroSelectionLimit);
    }
    let mut policy = StrategyHeuristicPolicy {
        schema: STRATEGY_HEURISTIC_POLICY_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        objective: objective.trim().to_owned(),
        unit: unit.trim().to_owned(),
        direction,
        selection_limit,
        claim_scope: STRATEGY_HEURISTIC_CLAIM_SCOPE,
    };
    policy.id = policy_fingerprint(&policy);
    Ok(policy)
}

pub fn audit_strategy_heuristic_policy(
    policy: &StrategyHeuristicPolicy,
) -> Result<(), StrategyHeuristicError> {
    if policy.schema != STRATEGY_HEURISTIC_POLICY_SCHEMA
        || policy.label.trim().is_empty()
        || policy.objective.trim().is_empty()
        || policy.unit.trim().is_empty()
        || policy.selection_limit == 0
        || policy.claim_scope != STRATEGY_HEURISTIC_CLAIM_SCOPE
        || policy.id != policy_fingerprint(policy)
    {
        return Err(StrategyHeuristicError::PolicyNotCanonical);
    }
    Ok(())
}

pub fn define_strategy_heuristic_proposal(
    label: &str,
    ranking: &StrategyRankingSpace,
    policy: &StrategyHeuristicPolicy,
    engine: &str,
    evidence_commitment: Digest,
    estimates: Vec<(Digest, u128)>,
) -> Result<StrategyHeuristicProposal, StrategyHeuristicError> {
    if label.trim().is_empty() {
        return Err(StrategyHeuristicError::EmptyLabel);
    }
    if engine.trim().is_empty() {
        return Err(StrategyHeuristicError::EmptyEngine);
    }
    if evidence_commitment == Digest::ZERO {
        return Err(StrategyHeuristicError::ZeroEvidenceCommitment);
    }
    if estimates.is_empty() {
        return Err(StrategyHeuristicError::EmptyProposal);
    }
    audit_strategy_heuristic_policy(policy)?;
    let eligible = eligible_steps(ranking);
    let mut seen = BTreeSet::new();
    let mut estimates = estimates
        .into_iter()
        .map(|(step, value)| StrategyHeuristicEstimate { step, value })
        .collect::<Vec<_>>();
    estimates.sort_by_key(|estimate| estimate.step);
    for estimate in &estimates {
        if !seen.insert(estimate.step) {
            return Err(StrategyHeuristicError::DuplicateEstimate {
                step: estimate.step,
            });
        }
        if !eligible.contains(&estimate.step) {
            return Err(StrategyHeuristicError::UnknownOrIneligibleStep {
                step: estimate.step,
            });
        }
    }
    let mut proposal = StrategyHeuristicProposal {
        schema: STRATEGY_HEURISTIC_PROPOSAL_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_ranking_space: ranking.id(),
        policy: policy.id(),
        engine: engine.trim().to_owned(),
        evidence_commitment,
        evidence_source: EvidenceSource::Assumption,
        estimates,
    };
    proposal.id = proposal_fingerprint(&proposal);
    Ok(proposal)
}

pub fn audit_strategy_heuristic_proposal(
    proposal: &StrategyHeuristicProposal,
    ranking: &StrategyRankingSpace,
    policy: &StrategyHeuristicPolicy,
) -> Result<(), StrategyHeuristicError> {
    if proposal.source_ranking_space != ranking.id() {
        return Err(StrategyHeuristicError::ProposalSourceMismatch);
    }
    if proposal.policy != policy.id() {
        return Err(StrategyHeuristicError::ProposalPolicyMismatch);
    }
    let expected = define_strategy_heuristic_proposal(
        &proposal.label,
        ranking,
        policy,
        &proposal.engine,
        proposal.evidence_commitment,
        proposal
            .estimates
            .iter()
            .map(|estimate| (estimate.step, estimate.value))
            .collect(),
    )?;
    if proposal.schema != STRATEGY_HEURISTIC_PROPOSAL_SCHEMA
        || proposal.evidence_source != EvidenceSource::Assumption
        || *proposal != expected
    {
        return Err(StrategyHeuristicError::ProposalNotCanonical);
    }
    Ok(())
}

pub fn evaluate_strategy_heuristic_space(
    label: &str,
    ranking: &StrategyRankingSpace,
    policy: &StrategyHeuristicPolicy,
    proposal: &StrategyHeuristicProposal,
) -> Result<StrategyHeuristicSpace, StrategyHeuristicError> {
    if label.trim().is_empty() {
        return Err(StrategyHeuristicError::EmptyLabel);
    }
    audit_strategy_heuristic_policy(policy)?;
    audit_strategy_heuristic_proposal(proposal, ranking, policy)?;
    let mut ordered = proposal
        .estimates
        .iter()
        .map(|estimate| (estimate.step, estimate.value))
        .collect::<Vec<_>>();
    ordered.sort_by(|left, right| compare_estimates(*left, *right, policy.direction));
    let heuristic_order = ordered.iter().map(|(step, _)| *step).collect::<Vec<_>>();
    let selected_order = ordered
        .iter()
        .take(policy.selection_limit)
        .map(|(step, _)| *step)
        .collect::<Vec<_>>();
    let decisions = ordered
        .iter()
        .enumerate()
        .map(|(position, (step, value))| {
            let heuristic_rank = position + 1;
            let disposition = if position < policy.selection_limit {
                StrategyHeuristicDisposition::Selected {
                    heuristic_rank,
                    selection_rank: heuristic_rank,
                    estimate: *value,
                }
            } else {
                StrategyHeuristicDisposition::DeferredByBudget {
                    heuristic_rank,
                    estimate: *value,
                }
            };
            (*step, disposition)
        })
        .collect::<BTreeMap<_, _>>();
    let mut entries = ranking
        .entries()
        .iter()
        .map(|entry| {
            let outcome = match entry.outcome() {
                StrategyRankingOutcome::Ineligible { reason } => {
                    StrategyHeuristicOutcome::Ineligible { reason: *reason }
                }
                StrategyRankingOutcome::Ranked(point) => {
                    StrategyHeuristicOutcome::Eligible(Box::new(StrategyHeuristicPoint {
                        step: point.step(),
                        kind: point.kind(),
                        pareto_status: point.pareto_status(),
                        pareto_dominators: point.pareto_dominators().to_vec(),
                        model_rank: point.model_rank(),
                        empirical_rank: point.empirical_rank(),
                        disposition: decisions
                            .get(&point.step())
                            .copied()
                            .unwrap_or(StrategyHeuristicDisposition::NotProposed),
                    }))
                }
            };
            StrategyHeuristicEntry {
                id: Digest::ZERO,
                source_ranking_entry: entry.id(),
                outcome,
            }
        })
        .collect::<Vec<_>>();
    for entry in &mut entries {
        entry.id = entry_fingerprint(entry);
    }
    let mut space = StrategyHeuristicSpace {
        schema: STRATEGY_HEURISTIC_SPACE_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_ranking_space: ranking.id(),
        policy: policy.id(),
        proposal: proposal.id(),
        compatibility_class: ranking.compatibility_class(),
        entries,
        heuristic_order,
        selected_order,
    };
    space.id = space_fingerprint(&space);
    Ok(space)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_strategy_heuristic_space(
    space: &StrategyHeuristicSpace,
    ranking: &StrategyRankingSpace,
    heuristic_policy: &StrategyHeuristicPolicy,
    proposal: &StrategyHeuristicProposal,
    pareto: &StrategyParetoSpace,
    ranking_policy: &StrategyRankingPolicy,
    empirical: Option<&StrategyEmpiricalCatalog>,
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
) -> Result<(), StrategyHeuristicError> {
    if space.source_ranking_space != ranking.id() {
        return Err(StrategyHeuristicError::SourceRankingSpaceMismatch);
    }
    if space.policy != heuristic_policy.id() {
        return Err(StrategyHeuristicError::PolicyMismatch);
    }
    if space.proposal != proposal.id() {
        return Err(StrategyHeuristicError::ProposalMismatch);
    }
    audit_strategy_ranking_space(
        ranking,
        pareto,
        ranking_policy,
        empirical,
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
    let expected =
        evaluate_strategy_heuristic_space(&space.label, ranking, heuristic_policy, proposal)?;
    for (index, (entry, expected_entry)) in space
        .entries
        .iter()
        .zip(expected.entries.iter())
        .enumerate()
    {
        if entry != expected_entry {
            return Err(StrategyHeuristicError::StaleEntry { index });
        }
    }
    if *space != expected || space.id != space_fingerprint(space) {
        return Err(StrategyHeuristicError::StaleSpace);
    }
    Ok(())
}

#[must_use]
pub fn dump_strategy_heuristic_space(space: &StrategyHeuristicSpace) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY HEURISTIC SPACE {}", space.label);
    let _ = writeln!(output, "schema: {}", space.schema);
    let _ = writeln!(output, "id: {}", space.id);
    let _ = writeln!(
        output,
        "source_ranking_space: {}",
        space.source_ranking_space
    );
    let _ = writeln!(output, "policy: {}", space.policy);
    let _ = writeln!(output, "proposal: {}", space.proposal);
    let _ = writeln!(output, "compatibility_class: {}", space.compatibility_class);
    let _ = writeln!(output, "claim_scope: {STRATEGY_HEURISTIC_CLAIM_SCOPE}");
    let _ = writeln!(output, "heuristic_evidence: assumption");
    let _ = writeln!(output, "optimality_claim: none");
    let _ = writeln!(output, "entries: {}", space.entries.len());
    let _ = writeln!(output, "selected: {}", space.selected_count());
    let _ = writeln!(output, "deferred: {}", space.deferred_count());
    let _ = writeln!(
        output,
        "heuristic_order: {}",
        join_digests(&space.heuristic_order)
    );
    let _ = writeln!(
        output,
        "selected_order: {}",
        join_digests(&space.selected_order)
    );
    for (index, entry) in space.entries.iter().enumerate() {
        match &entry.outcome {
            StrategyHeuristicOutcome::Ineligible { reason } => {
                let _ = writeln!(
                    output,
                    "entry {index}: ranking={} [{}] ineligible={reason:?}",
                    entry.source_ranking_entry, entry.id
                );
            }
            StrategyHeuristicOutcome::Eligible(point) => {
                let _ = writeln!(output, "entry {index}: ranking={} [{}] point kind={:?},step={},proven_status={:?},proven_dominators={},model_rank={},empirical_rank={},heuristic={:?}", entry.source_ranking_entry, entry.id, point.kind, point.step, point.pareto_status, join_digests(&point.pareto_dominators), point.model_rank, point.empirical_rank.map_or_else(|| "absent".to_owned(), |rank| rank.to_string()), point.disposition);
            }
        }
    }
    output
}

fn eligible_steps(ranking: &StrategyRankingSpace) -> BTreeSet<Digest> {
    ranking
        .entries()
        .iter()
        .filter_map(|entry| match entry.outcome() {
            StrategyRankingOutcome::Ranked(point) => Some(point.step()),
            StrategyRankingOutcome::Ineligible { .. } => None,
        })
        .collect()
}

fn compare_estimates(
    left: (Digest, u128),
    right: (Digest, u128),
    direction: StrategyObjectiveDirection,
) -> std::cmp::Ordering {
    let by_value = match direction {
        StrategyObjectiveDirection::Minimize => left.1.cmp(&right.1),
        StrategyObjectiveDirection::Maximize => right.1.cmp(&left.1),
    };
    by_value.then_with(|| left.0.cmp(&right.0))
}

fn policy_fingerprint(policy: &StrategyHeuristicPolicy) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_HEURISTIC_POLICY_SCHEMA);
    bytes.field_str("label", &policy.label);
    bytes.field_str("objective", &policy.objective);
    bytes.field_str("unit", &policy.unit);
    bytes.field_str("direction", &format!("{:?}", policy.direction));
    bytes.field_u64("selection_limit", policy.selection_limit as u64);
    bytes.field_str("claim_scope", policy.claim_scope);
    bytes.finish()
}

fn proposal_fingerprint(proposal: &StrategyHeuristicProposal) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_HEURISTIC_PROPOSAL_SCHEMA);
    bytes.field_str("label", &proposal.label);
    bytes.field_digest("source_ranking_space", proposal.source_ranking_space);
    bytes.field_digest("policy", proposal.policy);
    bytes.field_str("engine", &proposal.engine);
    bytes.field_digest("evidence_commitment", proposal.evidence_commitment);
    bytes.field_str("evidence_source", "assumption");
    for (index, estimate) in proposal.estimates.iter().enumerate() {
        bytes.field_digest(&format!("estimate.{index}.step"), estimate.step);
        bytes.field_str(
            &format!("estimate.{index}.value"),
            &estimate.value.to_string(),
        );
    }
    bytes.finish()
}

fn entry_fingerprint(entry: &StrategyHeuristicEntry) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.heuristic-entry/1");
    bytes.field_digest("source_ranking_entry", entry.source_ranking_entry);
    match &entry.outcome {
        StrategyHeuristicOutcome::Ineligible { reason } => {
            bytes.field_str("status", "ineligible");
            bytes.field_str("reason", &format!("{reason:?}"));
        }
        StrategyHeuristicOutcome::Eligible(point) => {
            bytes.field_str("status", "eligible");
            bytes.field_digest("step", point.step);
            bytes.field_str("kind", &format!("{:?}", point.kind));
            bytes.field_str("pareto_status", &format!("{:?}", point.pareto_status));
            for dominator in &point.pareto_dominators {
                bytes.field_digest("pareto_dominator", *dominator);
            }
            bytes.field_u64("model_rank", point.model_rank as u64);
            if let Some(rank) = point.empirical_rank {
                bytes.field_u64("empirical_rank", rank as u64);
            }
            bytes.field_str("disposition", &format!("{:?}", point.disposition));
        }
    }
    bytes.finish()
}

fn space_fingerprint(space: &StrategyHeuristicSpace) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_HEURISTIC_SPACE_SCHEMA);
    bytes.field_str("label", &space.label);
    bytes.field_digest("source_ranking_space", space.source_ranking_space);
    bytes.field_digest("policy", space.policy);
    bytes.field_digest("proposal", space.proposal);
    bytes.field_digest("compatibility_class", space.compatibility_class);
    for (index, entry) in space.entries.iter().enumerate() {
        bytes.field_digest(&format!("entry.{index}"), entry.id);
    }
    for step in &space.heuristic_order {
        bytes.field_digest("heuristic_order", *step);
    }
    for step in &space.selected_order {
        bytes.field_digest("selected_order", *step);
    }
    bytes.finish()
}

fn join_digests(digests: &[Digest]) -> String {
    digests
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        define_strategy_feasibility_policy, define_strategy_io_policy,
        define_strategy_pareto_policy, define_strategy_ranking_policy,
        enumerate_applied_strategy_candidate_space, enumerate_initial_strategy_choice_space,
        evaluate_strategy_feasibility_space, evaluate_strategy_io_space,
        evaluate_strategy_pareto_space, evaluate_strategy_ranking_space,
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
        pareto_policy: StrategyParetoPolicy,
        pareto: StrategyParetoSpace,
        ranking_policy: StrategyRankingPolicy,
        ranking: StrategyRankingSpace,
    }

    fn fixture() -> Fixture {
        let ast =
            ritl_syntax::parse_source(include_str!("../../../examples/layout_walkthrough.ritl"))
                .unwrap();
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
        let pareto_policy = define_strategy_pareto_policy("r3e policy").unwrap();
        let pareto = evaluate_strategy_pareto_space(
            "r3e",
            &io_space,
            &pareto_policy,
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
        let ranking_policy =
            define_strategy_ranking_policy("r3f policy", [1, 1, 1, 1], "logical-score-unit")
                .unwrap();
        let ranking =
            evaluate_strategy_ranking_space("r3f", &pareto, &ranking_policy, None).unwrap();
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
            pareto_policy,
            pareto,
            ranking_policy,
            ranking,
        }
    }

    fn point_steps(ranking: &StrategyRankingSpace) -> Vec<Digest> {
        ranking
            .entries()
            .iter()
            .filter_map(|entry| match entry.outcome() {
                StrategyRankingOutcome::Ranked(point) => Some(point.step()),
                StrategyRankingOutcome::Ineligible { .. } => None,
            })
            .collect()
    }

    fn proposal(fixture: &Fixture, policy: &StrategyHeuristicPolicy) -> StrategyHeuristicProposal {
        let steps = point_steps(&fixture.ranking);
        let mut evidence = CanonicalBytes::new("ritl.test.external-heuristic/1");
        evidence.field_str("warning", "synthetic heuristic fixture");
        define_strategy_heuristic_proposal(
            "r3g proposal",
            &fixture.ranking,
            policy,
            "synthetic-engine/1",
            evidence.finish(),
            vec![(steps[0], 20), (steps[1], 10), (steps[2], 30)],
        )
        .unwrap()
    }

    #[test]
    fn external_priority_selects_under_budget_and_retains_every_alternative() {
        let fixture = fixture();
        let policy = define_strategy_heuristic_policy(
            "r3g policy",
            "external priority",
            "priority-unit",
            StrategyObjectiveDirection::Minimize,
            2,
        )
        .unwrap();
        let proposal = proposal(&fixture, &policy);
        let space =
            evaluate_strategy_heuristic_space("r3g", &fixture.ranking, &policy, &proposal).unwrap();
        assert_eq!(space.entries().len(), 16);
        assert_eq!(space.selected_count(), 2);
        assert_eq!(space.deferred_count(), 1);
        assert_eq!(
            space.selected_order(),
            &point_steps(&fixture.ranking)[1..=1]
                .iter()
                .chain(point_steps(&fixture.ranking)[0..=0].iter())
                .copied()
                .collect::<Vec<_>>()
        );
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        audit_strategy_heuristic_space(
            &space,
            &fixture.ranking,
            &policy,
            &proposal,
            &fixture.pareto,
            &fixture.ranking_policy,
            None,
            &fixture.io_space,
            &fixture.pareto_policy,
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
    fn heuristic_can_prefer_a_dominated_point_without_rewriting_proof() {
        let fixture = fixture();
        let policy = define_strategy_heuristic_policy(
            "r3g policy",
            "external priority",
            "priority-unit",
            StrategyObjectiveDirection::Minimize,
            1,
        )
        .unwrap();
        let proposal = proposal(&fixture, &policy);
        let space =
            evaluate_strategy_heuristic_space("r3g", &fixture.ranking, &policy, &proposal).unwrap();
        let selected = space
            .entries()
            .iter()
            .find_map(|entry| match entry.outcome() {
                StrategyHeuristicOutcome::Eligible(point)
                    if matches!(
                        point.disposition(),
                        StrategyHeuristicDisposition::Selected { .. }
                    ) =>
                {
                    Some(point)
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(
            selected.pareto_status(),
            StrategyParetoPointStatus::Dominated
        );
        assert_eq!(space.entries().iter().filter(|entry| matches!(entry.outcome(), StrategyHeuristicOutcome::Eligible(point) if point.pareto_status() == StrategyParetoPointStatus::Frontier)).count(), 1);
    }

    #[test]
    fn audit_rejects_tampered_selection() {
        let fixture = fixture();
        let policy = define_strategy_heuristic_policy(
            "r3g policy",
            "external priority",
            "priority-unit",
            StrategyObjectiveDirection::Minimize,
            2,
        )
        .unwrap();
        let proposal = proposal(&fixture, &policy);
        let mut space =
            evaluate_strategy_heuristic_space("r3g", &fixture.ranking, &policy, &proposal).unwrap();
        space.selected_order.reverse();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        assert!(matches!(
            audit_strategy_heuristic_space(
                &space,
                &fixture.ranking,
                &policy,
                &proposal,
                &fixture.pareto,
                &fixture.ranking_policy,
                None,
                &fixture.io_space,
                &fixture.pareto_policy,
                &fixture.feasibility,
                &fixture.io_policy,
                &fixture.candidates,
                &fixture.feasibility_policy,
                &fixture.choices,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target
            ),
            Err(StrategyHeuristicError::StaleSpace)
        ));
    }
}
