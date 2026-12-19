use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use ritl_analysis::EvidenceSource;
use ritl_dataflow::DataflowGraph;
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::MaterializationIr;
use ritl_semantics::SemanticGraph;

use crate::{
    audit_strategy_pareto_space, StrategyCandidateSpace, StrategyChoiceSpace,
    StrategyFeasibilityPolicy, StrategyFeasibilitySpace, StrategyIoPolicy, StrategyIoSpace,
    StrategyParetoError, StrategyParetoIneligibleReason, StrategyParetoOutcome,
    StrategyParetoPointStatus, StrategyParetoPolicy, StrategyParetoSpace, StrategyStepKind,
};

pub const STRATEGY_RANKING_POLICY_SCHEMA: &str = "ritl.strategy.ranking-policy/1";
pub const STRATEGY_EMPIRICAL_CATALOG_SCHEMA: &str = "ritl.strategy.empirical-catalog/1";
pub const STRATEGY_RANKING_SPACE_SCHEMA: &str = "ritl.strategy.ranking-space/1";
pub const STRATEGY_RANKING_FORMULA: &str =
    "weighted-sum(sequential-peak,boundary-payload,boundary-events,exact-io-optimum)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyRankingPolicy {
    schema: &'static str,
    id: Digest,
    label: String,
    weights: [u64; 4],
    unit: String,
    minimize: bool,
}

impl StrategyRankingPolicy {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn weights(&self) -> &[u64; 4] {
        &self.weights
    }

    #[must_use]
    pub fn unit(&self) -> &str {
        &self.unit
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyEmpiricalObservation {
    step: Digest,
    value: u128,
}

impl StrategyEmpiricalObservation {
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
pub struct StrategyEmpiricalCatalog {
    schema: &'static str,
    id: Digest,
    label: String,
    unit: String,
    sample_count: u64,
    evidence_commitment: Digest,
    observations: Vec<StrategyEmpiricalObservation>,
}

impl StrategyEmpiricalCatalog {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn unit(&self) -> &str {
        &self.unit
    }

    #[must_use]
    pub const fn sample_count(&self) -> u64 {
        self.sample_count
    }

    #[must_use]
    pub const fn evidence_commitment(&self) -> Digest {
        self.evidence_commitment
    }

    #[must_use]
    pub fn observations(&self) -> &[StrategyEmpiricalObservation] {
        &self.observations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyModelScore {
    id: Digest,
    value: u128,
    unit: String,
    vector: Digest,
    policy: Digest,
    evidence_source: EvidenceSource,
}

impl StrategyModelScore {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn value(&self) -> u128 {
        self.value
    }

    #[must_use]
    pub fn unit(&self) -> &str {
        &self.unit
    }

    #[must_use]
    pub const fn evidence_source(&self) -> EvidenceSource {
        self.evidence_source
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyEmpiricalScore {
    id: Digest,
    value: u128,
    unit: String,
    sample_count: u64,
    evidence_commitment: Digest,
    catalog: Digest,
    evidence_source: EvidenceSource,
}

impl StrategyEmpiricalScore {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn value(&self) -> u128 {
        self.value
    }

    #[must_use]
    pub fn unit(&self) -> &str {
        &self.unit
    }

    #[must_use]
    pub const fn sample_count(&self) -> u64 {
        self.sample_count
    }

    #[must_use]
    pub const fn evidence_commitment(&self) -> Digest {
        self.evidence_commitment
    }

    #[must_use]
    pub const fn catalog(&self) -> Digest {
        self.catalog
    }

    #[must_use]
    pub const fn evidence_source(&self) -> EvidenceSource {
        self.evidence_source
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyRankedPoint {
    step: Digest,
    kind: StrategyStepKind,
    source_vector: Digest,
    pareto_status: StrategyParetoPointStatus,
    pareto_dominators: Vec<Digest>,
    pareto_evidence_source: EvidenceSource,
    model_score: StrategyModelScore,
    model_rank: usize,
    empirical_score: Option<StrategyEmpiricalScore>,
    empirical_rank: Option<usize>,
}

impl StrategyRankedPoint {
    #[must_use]
    pub const fn step(&self) -> Digest {
        self.step
    }

    #[must_use]
    pub const fn kind(&self) -> StrategyStepKind {
        self.kind
    }

    #[must_use]
    pub const fn source_vector(&self) -> Digest {
        self.source_vector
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
    pub const fn pareto_evidence_source(&self) -> EvidenceSource {
        self.pareto_evidence_source
    }

    #[must_use]
    pub const fn model_score(&self) -> &StrategyModelScore {
        &self.model_score
    }

    #[must_use]
    pub const fn model_rank(&self) -> usize {
        self.model_rank
    }

    #[must_use]
    pub const fn empirical_score(&self) -> Option<&StrategyEmpiricalScore> {
        self.empirical_score.as_ref()
    }

    #[must_use]
    pub const fn empirical_rank(&self) -> Option<usize> {
        self.empirical_rank
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyRankingOutcome {
    Ineligible {
        reason: StrategyParetoIneligibleReason,
    },
    Ranked(Box<StrategyRankedPoint>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyRankingEntry {
    id: Digest,
    source_pareto_entry: Digest,
    outcome: StrategyRankingOutcome,
}

impl StrategyRankingEntry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_pareto_entry(&self) -> Digest {
        self.source_pareto_entry
    }

    #[must_use]
    pub const fn outcome(&self) -> &StrategyRankingOutcome {
        &self.outcome
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyRankingSpace {
    schema: &'static str,
    id: Digest,
    label: String,
    source_pareto_space: Digest,
    policy: Digest,
    empirical_catalog: Option<Digest>,
    compatibility_class: Digest,
    entries: Vec<StrategyRankingEntry>,
    model_order: Vec<Digest>,
    empirical_order: Option<Vec<Digest>>,
}

impl StrategyRankingSpace {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn source_pareto_space(&self) -> Digest {
        self.source_pareto_space
    }

    #[must_use]
    pub const fn policy(&self) -> Digest {
        self.policy
    }

    #[must_use]
    pub const fn empirical_catalog(&self) -> Option<Digest> {
        self.empirical_catalog
    }

    #[must_use]
    pub const fn compatibility_class(&self) -> Digest {
        self.compatibility_class
    }

    #[must_use]
    pub fn entries(&self) -> &[StrategyRankingEntry] {
        &self.entries
    }

    #[must_use]
    pub fn model_order(&self) -> &[Digest] {
        &self.model_order
    }

    #[must_use]
    pub fn empirical_order(&self) -> Option<&[Digest]> {
        self.empirical_order.as_deref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategyRankingError {
    EmptyLabel,
    EmptyUnit,
    ZeroModelWeights,
    EmptyEmpiricalCatalog,
    ZeroSampleCount,
    ZeroEvidenceCommitment,
    DuplicateEmpiricalStep { step: Digest },
    EmpiricalCoverageMismatch { missing: usize, extra: usize },
    ArithmeticOverflow { step: Digest },
    Pareto(StrategyParetoError),
    PolicyNotCanonical,
    CatalogNotCanonical,
    SourceParetoSpaceMismatch,
    PolicyMismatch,
    CatalogMismatch,
    StaleEntry { index: usize },
    StaleSpace,
}

impl fmt::Display for StrategyRankingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "strategy ranking label must not be empty"),
            Self::EmptyUnit => write!(f, "strategy ranking unit must not be empty"),
            Self::ZeroModelWeights => write!(f, "at least one strategy model weight must be nonzero"),
            Self::EmptyEmpiricalCatalog => write!(f, "empirical ranking catalog must not be empty"),
            Self::ZeroSampleCount => write!(f, "empirical sample count must be nonzero"),
            Self::ZeroEvidenceCommitment => write!(f, "empirical evidence commitment must be nonzero"),
            Self::DuplicateEmpiricalStep { step } => write!(f, "duplicate empirical observation for step {step}"),
            Self::EmpiricalCoverageMismatch { missing, extra } => write!(f, "empirical catalog does not exactly cover ranked points (missing={missing}, extra={extra})"),
            Self::ArithmeticOverflow { step } => write!(f, "model score arithmetic overflow for step {step}"),
            Self::Pareto(error) => error.fmt(f),
            Self::PolicyNotCanonical => write!(f, "strategy ranking policy is not canonical"),
            Self::CatalogNotCanonical => write!(f, "strategy empirical catalog is not canonical"),
            Self::SourceParetoSpaceMismatch => write!(f, "strategy ranking consumes another Pareto space"),
            Self::PolicyMismatch => write!(f, "strategy ranking consumes another ranking policy"),
            Self::CatalogMismatch => write!(f, "strategy ranking consumes another empirical catalog"),
            Self::StaleEntry { index } => write!(f, "strategy ranking entry {index} is not canonical"),
            Self::StaleSpace => write!(f, "strategy ranking space is not canonical"),
        }
    }
}

impl std::error::Error for StrategyRankingError {}

impl From<StrategyParetoError> for StrategyRankingError {
    fn from(value: StrategyParetoError) -> Self {
        Self::Pareto(value)
    }
}

pub fn define_strategy_ranking_policy(
    label: &str,
    weights: [u64; 4],
    unit: &str,
) -> Result<StrategyRankingPolicy, StrategyRankingError> {
    if label.trim().is_empty() {
        return Err(StrategyRankingError::EmptyLabel);
    }
    if unit.trim().is_empty() {
        return Err(StrategyRankingError::EmptyUnit);
    }
    if weights.iter().all(|weight| *weight == 0) {
        return Err(StrategyRankingError::ZeroModelWeights);
    }
    let mut policy = StrategyRankingPolicy {
        schema: STRATEGY_RANKING_POLICY_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        weights,
        unit: unit.trim().to_owned(),
        minimize: true,
    };
    policy.id = ranking_policy_fingerprint(&policy);
    Ok(policy)
}

pub fn define_strategy_empirical_catalog(
    label: &str,
    unit: &str,
    sample_count: u64,
    evidence_commitment: Digest,
    observations: Vec<(Digest, u128)>,
) -> Result<StrategyEmpiricalCatalog, StrategyRankingError> {
    if label.trim().is_empty() {
        return Err(StrategyRankingError::EmptyLabel);
    }
    if unit.trim().is_empty() {
        return Err(StrategyRankingError::EmptyUnit);
    }
    if sample_count == 0 {
        return Err(StrategyRankingError::ZeroSampleCount);
    }
    if evidence_commitment == Digest::ZERO {
        return Err(StrategyRankingError::ZeroEvidenceCommitment);
    }
    if observations.is_empty() {
        return Err(StrategyRankingError::EmptyEmpiricalCatalog);
    }
    let mut seen = BTreeSet::new();
    let mut observations = observations
        .into_iter()
        .map(|(step, value)| StrategyEmpiricalObservation { step, value })
        .collect::<Vec<_>>();
    observations.sort_by_key(|observation| observation.step);
    for observation in &observations {
        if !seen.insert(observation.step) {
            return Err(StrategyRankingError::DuplicateEmpiricalStep {
                step: observation.step,
            });
        }
    }
    let mut catalog = StrategyEmpiricalCatalog {
        schema: STRATEGY_EMPIRICAL_CATALOG_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        unit: unit.trim().to_owned(),
        sample_count,
        evidence_commitment,
        observations,
    };
    catalog.id = empirical_catalog_fingerprint(&catalog);
    Ok(catalog)
}

pub fn audit_strategy_ranking_policy(
    policy: &StrategyRankingPolicy,
) -> Result<(), StrategyRankingError> {
    if policy.schema != STRATEGY_RANKING_POLICY_SCHEMA
        || policy.label.trim().is_empty()
        || policy.unit.trim().is_empty()
        || policy.weights.iter().all(|weight| *weight == 0)
        || !policy.minimize
        || policy.id != ranking_policy_fingerprint(policy)
    {
        return Err(StrategyRankingError::PolicyNotCanonical);
    }
    Ok(())
}

pub fn audit_strategy_empirical_catalog(
    catalog: &StrategyEmpiricalCatalog,
) -> Result<(), StrategyRankingError> {
    let rebuilt = define_strategy_empirical_catalog(
        &catalog.label,
        &catalog.unit,
        catalog.sample_count,
        catalog.evidence_commitment,
        catalog
            .observations
            .iter()
            .map(|observation| (observation.step, observation.value))
            .collect(),
    )?;
    if catalog.schema != STRATEGY_EMPIRICAL_CATALOG_SCHEMA || *catalog != rebuilt {
        return Err(StrategyRankingError::CatalogNotCanonical);
    }
    Ok(())
}

pub fn evaluate_strategy_ranking_space(
    label: &str,
    pareto: &StrategyParetoSpace,
    policy: &StrategyRankingPolicy,
    empirical: Option<&StrategyEmpiricalCatalog>,
) -> Result<StrategyRankingSpace, StrategyRankingError> {
    if label.trim().is_empty() {
        return Err(StrategyRankingError::EmptyLabel);
    }
    audit_strategy_ranking_policy(policy)?;
    if let Some(catalog) = empirical {
        audit_strategy_empirical_catalog(catalog)?;
        validate_empirical_coverage(pareto, catalog)?;
    }
    let empirical_values = empirical.map(|catalog| {
        catalog
            .observations
            .iter()
            .map(|observation| (observation.step, observation.value))
            .collect::<BTreeMap<_, _>>()
    });
    let mut entries = Vec::with_capacity(pareto.entries().len());
    for entry in pareto.entries() {
        let outcome = match entry.outcome() {
            StrategyParetoOutcome::Ineligible { reason } => {
                StrategyRankingOutcome::Ineligible { reason: *reason }
            }
            StrategyParetoOutcome::Point {
                step,
                kind,
                vector,
                status,
                dominators,
            } => {
                let value = model_score_value(vector, policy)?;
                let mut model_score = StrategyModelScore {
                    id: Digest::ZERO,
                    value,
                    unit: policy.unit.clone(),
                    vector: vector.id(),
                    policy: policy.id,
                    evidence_source: EvidenceSource::Assumption,
                };
                model_score.id = model_score_fingerprint(&model_score);
                let empirical_score =
                    empirical
                        .zip(empirical_values.as_ref())
                        .map(|(catalog, values)| {
                            let mut score = StrategyEmpiricalScore {
                                id: Digest::ZERO,
                                value: values[step],
                                unit: catalog.unit.clone(),
                                sample_count: catalog.sample_count,
                                evidence_commitment: catalog.evidence_commitment,
                                catalog: catalog.id,
                                evidence_source: EvidenceSource::Measurement,
                            };
                            score.id = empirical_score_fingerprint(&score, *step);
                            score
                        });
                StrategyRankingOutcome::Ranked(Box::new(StrategyRankedPoint {
                    step: *step,
                    kind: *kind,
                    source_vector: vector.id(),
                    pareto_status: *status,
                    pareto_dominators: dominators.clone(),
                    pareto_evidence_source: EvidenceSource::DerivedProof,
                    model_score,
                    model_rank: 0,
                    empirical_score,
                    empirical_rank: None,
                }))
            }
        };
        entries.push(StrategyRankingEntry {
            id: Digest::ZERO,
            source_pareto_entry: entry.id(),
            outcome,
        });
    }
    let model_order = assign_model_ranks(&mut entries);
    let empirical_order = empirical.map(|_| assign_empirical_ranks(&mut entries));
    for entry in &mut entries {
        entry.id = ranking_entry_fingerprint(entry);
    }
    let mut space = StrategyRankingSpace {
        schema: STRATEGY_RANKING_SPACE_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        source_pareto_space: pareto.id(),
        policy: policy.id,
        empirical_catalog: empirical.map(StrategyEmpiricalCatalog::id),
        compatibility_class: pareto.compatibility_class(),
        entries,
        model_order,
        empirical_order,
    };
    space.id = ranking_space_fingerprint(&space);
    Ok(space)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_strategy_ranking_space(
    space: &StrategyRankingSpace,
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
) -> Result<(), StrategyRankingError> {
    if space.source_pareto_space != pareto.id() {
        return Err(StrategyRankingError::SourceParetoSpaceMismatch);
    }
    if space.policy != ranking_policy.id() {
        return Err(StrategyRankingError::PolicyMismatch);
    }
    if space.empirical_catalog != empirical.map(StrategyEmpiricalCatalog::id) {
        return Err(StrategyRankingError::CatalogMismatch);
    }
    audit_strategy_pareto_space(
        pareto,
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
        evaluate_strategy_ranking_space(&space.label, pareto, ranking_policy, empirical)?;
    for (index, (entry, expected_entry)) in space
        .entries
        .iter()
        .zip(expected.entries.iter())
        .enumerate()
    {
        if entry != expected_entry {
            return Err(StrategyRankingError::StaleEntry { index });
        }
    }
    if *space != expected || space.id != ranking_space_fingerprint(space) {
        return Err(StrategyRankingError::StaleSpace);
    }
    Ok(())
}

#[must_use]
pub fn dump_strategy_ranking_space(space: &StrategyRankingSpace) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "STRATEGY RANKING SPACE {}", space.label);
    let _ = writeln!(output, "schema: {}", space.schema);
    let _ = writeln!(output, "id: {}", space.id);
    let _ = writeln!(output, "source_pareto_space: {}", space.source_pareto_space);
    let _ = writeln!(output, "policy: {}", space.policy);
    let _ = writeln!(output, "compatibility_class: {}", space.compatibility_class);
    let _ = writeln!(output, "formula: {STRATEGY_RANKING_FORMULA}");
    let _ = writeln!(output, "proven_dominance_source: R3E/derived-proof");
    let _ = writeln!(output, "model_ranking_source: assumption");
    let _ = writeln!(
        output,
        "empirical_ranking_source: {}",
        if space.empirical_catalog.is_some() {
            "measurement"
        } else {
            "absent"
        }
    );
    let _ = writeln!(output, "entries: {}", space.entries.len());
    let _ = writeln!(output, "model_order: {}", join_digests(&space.model_order));
    let _ = writeln!(
        output,
        "empirical_order: {}",
        space
            .empirical_order
            .as_ref()
            .map_or_else(|| "absent".to_owned(), |order| join_digests(order))
    );
    for (index, entry) in space.entries.iter().enumerate() {
        match &entry.outcome {
            StrategyRankingOutcome::Ineligible { reason } => {
                let _ = writeln!(
                    output,
                    "entry {index}: pareto={} [{}] ineligible={reason:?}",
                    entry.source_pareto_entry, entry.id
                );
            }
            StrategyRankingOutcome::Ranked(point) => {
                let empirical = point.empirical_score.as_ref().map_or_else(
                    || "absent".to_owned(),
                    |score| {
                        format!(
                            "value={},unit={},rank={},samples={},commitment={}",
                            score.value,
                            score.unit,
                            point.empirical_rank.unwrap_or(0),
                            score.sample_count,
                            score.evidence_commitment
                        )
                    },
                );
                let _ = writeln!(output, "entry {index}: pareto={} [{}] point kind={:?},step={},proven_status={:?},proven_dominators={},model_value={},model_unit={},model_rank={},model_evidence=assumption,empirical={empirical}", entry.source_pareto_entry, entry.id, point.kind, point.step, point.pareto_status, join_digests(&point.pareto_dominators), point.model_score.value, point.model_score.unit, point.model_rank);
            }
        }
    }
    output
}

fn validate_empirical_coverage(
    pareto: &StrategyParetoSpace,
    catalog: &StrategyEmpiricalCatalog,
) -> Result<(), StrategyRankingError> {
    let expected = pareto
        .entries()
        .iter()
        .filter_map(|entry| match entry.outcome() {
            StrategyParetoOutcome::Point { step, .. } => Some(*step),
            StrategyParetoOutcome::Ineligible { .. } => None,
        })
        .collect::<BTreeSet<_>>();
    let actual = catalog
        .observations
        .iter()
        .map(|observation| observation.step)
        .collect::<BTreeSet<_>>();
    let missing = expected.difference(&actual).count();
    let extra = actual.difference(&expected).count();
    if missing != 0 || extra != 0 {
        return Err(StrategyRankingError::EmpiricalCoverageMismatch { missing, extra });
    }
    Ok(())
}

fn model_score_value(
    vector: &crate::StrategyExactParetoVector,
    policy: &StrategyRankingPolicy,
) -> Result<u128, StrategyRankingError> {
    let coordinates = [
        u128::from(vector.sequential_logical_peak_bytes()),
        vector.logical_boundary_payload_bytes(),
        vector.logical_boundary_event_count(),
        u128::from(vector.exact_logical_io_optimum_bytes()),
    ];
    coordinates
        .into_iter()
        .zip(policy.weights)
        .try_fold(0_u128, |total, (coordinate, weight)| {
            coordinate
                .checked_mul(u128::from(weight))
                .and_then(|term| total.checked_add(term))
                .ok_or(StrategyRankingError::ArithmeticOverflow {
                    step: vector.step(),
                })
        })
}

fn assign_model_ranks(entries: &mut [StrategyRankingEntry]) -> Vec<Digest> {
    let mut order = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| match &entry.outcome {
            StrategyRankingOutcome::Ranked(point) => {
                Some((index, point.model_score.value, point.step))
            }
            StrategyRankingOutcome::Ineligible { .. } => None,
        })
        .collect::<Vec<_>>();
    order.sort_by_key(|(_, value, step)| (*value, *step));
    assign_ranks(entries, &order, false);
    order.into_iter().map(|(_, _, step)| step).collect()
}

fn assign_empirical_ranks(entries: &mut [StrategyRankingEntry]) -> Vec<Digest> {
    let mut order = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| match &entry.outcome {
            StrategyRankingOutcome::Ranked(point) => point
                .empirical_score
                .as_ref()
                .map(|score| (index, score.value, point.step)),
            StrategyRankingOutcome::Ineligible { .. } => None,
        })
        .collect::<Vec<_>>();
    order.sort_by_key(|(_, value, step)| (*value, *step));
    assign_ranks(entries, &order, true);
    order.into_iter().map(|(_, _, step)| step).collect()
}

fn assign_ranks(
    entries: &mut [StrategyRankingEntry],
    order: &[(usize, u128, Digest)],
    empirical: bool,
) {
    let mut previous_value = None;
    let mut rank = 0;
    for (position, (index, value, _)) in order.iter().enumerate() {
        if previous_value != Some(*value) {
            rank = position + 1;
            previous_value = Some(*value);
        }
        let StrategyRankingOutcome::Ranked(point) = &mut entries[*index].outcome else {
            unreachable!("rank order only contains ranked points")
        };
        if empirical {
            point.empirical_rank = Some(rank);
        } else {
            point.model_rank = rank;
        }
    }
}

fn ranking_policy_fingerprint(policy: &StrategyRankingPolicy) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_RANKING_POLICY_SCHEMA);
    bytes.field_str("label", &policy.label);
    bytes.field_str("formula", STRATEGY_RANKING_FORMULA);
    bytes.field_str("unit", &policy.unit);
    bytes.field_bool("minimize", policy.minimize);
    for (index, weight) in policy.weights.iter().enumerate() {
        bytes.field_u64(&format!("weight.{index}"), *weight);
    }
    bytes.finish()
}

fn empirical_catalog_fingerprint(catalog: &StrategyEmpiricalCatalog) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_EMPIRICAL_CATALOG_SCHEMA);
    bytes.field_str("label", &catalog.label);
    bytes.field_str("unit", &catalog.unit);
    bytes.field_u64("sample_count", catalog.sample_count);
    bytes.field_digest("evidence_commitment", catalog.evidence_commitment);
    for (index, observation) in catalog.observations.iter().enumerate() {
        bytes.field_digest(&format!("observation.{index}.step"), observation.step);
        bytes.field_str(
            &format!("observation.{index}.value"),
            &observation.value.to_string(),
        );
    }
    bytes.finish()
}

fn model_score_fingerprint(score: &StrategyModelScore) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.model-score/1");
    bytes.field_str("value", &score.value.to_string());
    bytes.field_str("unit", &score.unit);
    bytes.field_digest("vector", score.vector);
    bytes.field_digest("policy", score.policy);
    bytes.field_str("evidence_source", "assumption");
    bytes.finish()
}

fn empirical_score_fingerprint(score: &StrategyEmpiricalScore, step: Digest) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.empirical-score/1");
    bytes.field_digest("step", step);
    bytes.field_str("value", &score.value.to_string());
    bytes.field_str("unit", &score.unit);
    bytes.field_u64("sample_count", score.sample_count);
    bytes.field_digest("evidence_commitment", score.evidence_commitment);
    bytes.field_digest("catalog", score.catalog);
    bytes.field_str("evidence_source", "measurement");
    bytes.finish()
}

fn ranking_entry_fingerprint(entry: &StrategyRankingEntry) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.strategy.ranking-entry/1");
    bytes.field_digest("source_pareto_entry", entry.source_pareto_entry);
    match &entry.outcome {
        StrategyRankingOutcome::Ineligible { reason } => {
            bytes.field_str("status", "ineligible");
            bytes.field_str("reason", &format!("{reason:?}"));
        }
        StrategyRankingOutcome::Ranked(point) => {
            bytes.field_str("status", "ranked");
            bytes.field_digest("step", point.step);
            bytes.field_str("kind", &format!("{:?}", point.kind));
            bytes.field_digest("source_vector", point.source_vector);
            bytes.field_str("pareto_status", &format!("{:?}", point.pareto_status));
            for dominator in &point.pareto_dominators {
                bytes.field_digest("pareto_dominator", *dominator);
            }
            bytes.field_str("pareto_evidence_source", "derived-proof");
            bytes.field_digest("model_score", point.model_score.id);
            bytes.field_u64("model_rank", point.model_rank as u64);
            if let Some(score) = &point.empirical_score {
                bytes.field_digest("empirical_score", score.id);
                bytes.field_u64("empirical_rank", point.empirical_rank.unwrap_or(0) as u64);
            }
        }
    }
    bytes.finish()
}

fn ranking_space_fingerprint(space: &StrategyRankingSpace) -> Digest {
    let mut bytes = CanonicalBytes::new(STRATEGY_RANKING_SPACE_SCHEMA);
    bytes.field_str("label", &space.label);
    bytes.field_digest("source_pareto_space", space.source_pareto_space);
    bytes.field_digest("policy", space.policy);
    bytes.field_digest("compatibility_class", space.compatibility_class);
    if let Some(catalog) = space.empirical_catalog {
        bytes.field_digest("empirical_catalog", catalog);
    }
    for (index, entry) in space.entries.iter().enumerate() {
        bytes.field_digest(&format!("entry.{index}"), entry.id);
    }
    for step in &space.model_order {
        bytes.field_digest("model_order", *step);
    }
    if let Some(order) = &space.empirical_order {
        for step in order {
            bytes.field_digest("empirical_order", *step);
        }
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
        define_strategy_pareto_policy, enumerate_applied_strategy_candidate_space,
        enumerate_initial_strategy_choice_space, evaluate_strategy_feasibility_space,
        evaluate_strategy_io_space, evaluate_strategy_pareto_space,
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
        }
    }

    fn points(space: &StrategyRankingSpace) -> Vec<&StrategyRankedPoint> {
        space
            .entries()
            .iter()
            .filter_map(|entry| match entry.outcome() {
                StrategyRankingOutcome::Ranked(point) => Some(point.as_ref()),
                StrategyRankingOutcome::Ineligible { .. } => None,
            })
            .collect()
    }

    #[test]
    fn model_ranking_is_separate_from_proven_dominance() {
        let fixture = fixture();
        let policy =
            define_strategy_ranking_policy("r3f policy", [1, 1, 1, 1], "logical-score-unit")
                .unwrap();
        let space = evaluate_strategy_ranking_space("r3f", &fixture.pareto, &policy, None).unwrap();
        let ranked = points(&space);
        assert_eq!(
            ranked
                .iter()
                .map(|point| point.model_score().value())
                .collect::<Vec<_>>(),
            vec![635, 831, 341]
        );
        assert_eq!(
            ranked
                .iter()
                .map(|point| point.model_rank())
                .collect::<Vec<_>>(),
            vec![2, 3, 1]
        );
        assert_eq!(
            ranked
                .iter()
                .filter(|point| point.pareto_status() == StrategyParetoPointStatus::Frontier)
                .count(),
            1
        );
        assert!(ranked
            .iter()
            .all(|point| point.model_score().evidence_source() == EvidenceSource::Assumption));
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        audit_strategy_ranking_space(
            &space,
            &fixture.pareto,
            &policy,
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
    fn empirical_disagreement_does_not_rewrite_the_pareto_frontier() {
        let fixture = fixture();
        let policy =
            define_strategy_ranking_policy("r3f policy", [1, 1, 1, 1], "logical-score-unit")
                .unwrap();
        let original = fixture
            .pareto
            .entries()
            .iter()
            .filter_map(|entry| match entry.outcome() {
                StrategyParetoOutcome::Point { step, status, .. } => Some((*step, *status)),
                StrategyParetoOutcome::Ineligible { .. } => None,
            })
            .collect::<Vec<_>>();
        let observations = original
            .iter()
            .enumerate()
            .map(|(index, (step, _))| (*step, [200, 100, 300][index]))
            .collect();
        let mut commitment = CanonicalBytes::new("ritl.test.synthetic-measurements/1");
        commitment.field_str("warning", "synthetic test data");
        let catalog = define_strategy_empirical_catalog(
            "synthetic fixture",
            "nanoseconds",
            10,
            commitment.finish(),
            observations,
        )
        .unwrap();
        let space =
            evaluate_strategy_ranking_space("r3f", &fixture.pareto, &policy, Some(&catalog))
                .unwrap();
        let ranked = points(&space);
        assert!(ranked
            .iter()
            .all(|point| point.empirical_score().unwrap().evidence_source()
                == EvidenceSource::Measurement));
        for point in ranked {
            assert_eq!(
                point.pareto_status(),
                original
                    .iter()
                    .find(|(step, _)| *step == point.step())
                    .unwrap()
                    .1
            );
        }
        assert_ne!(space.model_order(), space.empirical_order().unwrap());
    }

    #[test]
    fn audit_rejects_a_tampered_model_rank() {
        let fixture = fixture();
        let policy =
            define_strategy_ranking_policy("r3f policy", [1, 1, 1, 1], "logical-score-unit")
                .unwrap();
        let mut space =
            evaluate_strategy_ranking_space("r3f", &fixture.pareto, &policy, None).unwrap();
        let entry = space
            .entries
            .iter_mut()
            .find(|entry| matches!(entry.outcome, StrategyRankingOutcome::Ranked(_)))
            .unwrap();
        let StrategyRankingOutcome::Ranked(point) = &mut entry.outcome else {
            unreachable!()
        };
        point.model_rank += 1;
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        assert!(matches!(
            audit_strategy_ranking_space(
                &space,
                &fixture.pareto,
                &policy,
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
            Err(StrategyRankingError::StaleEntry { .. })
        ));
    }
}
