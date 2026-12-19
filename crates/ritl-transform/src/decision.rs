use std::fmt;

use ritl_analysis::EvidenceSource;
use ritl_bounds::Rational;
use ritl_hash::{CanonicalBytes, Digest};

use crate::CertifiedTransformationGraph;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectiveDeclaration {
    pub name: String,
    pub unit: String,
    pub objective_artifact: Digest,
    pub coordinatewise_nondecreasing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeterministicDecisionInstance {
    pub semantic_and_numerical_contract: Digest,
    pub hardware_and_resource_model: Digest,
    pub candidate_graph: Digest,
    pub hard_feasibility_constraints: Digest,
    pub objective: ObjectiveDeclaration,
    pub deadline: Rational,
    pub observation_boundary: Digest,
    pub workload: Digest,
    pub accounting_conventions: Digest,
}

impl DeterministicDecisionInstance {
    #[must_use]
    pub fn fingerprint(&self) -> Digest {
        let mut bytes = CanonicalBytes::new("ritl.deterministic-decision-instance.v1");
        bytes.field_digest("contract", self.semantic_and_numerical_contract);
        bytes.field_digest("hardware", self.hardware_and_resource_model);
        bytes.field_digest("candidate_graph", self.candidate_graph);
        bytes.field_digest("hard_constraints", self.hard_feasibility_constraints);
        bytes.field_str("objective_name", &self.objective.name);
        bytes.field_str("objective_unit", &self.objective.unit);
        bytes.field_digest("objective", self.objective.objective_artifact);
        bytes.field_bool(
            "objective_coordinatewise_nondecreasing",
            self.objective.coordinatewise_nondecreasing,
        );
        bytes.field_bytes(
            "deadline_numerator",
            &self.deadline.numerator().to_be_bytes(),
        );
        bytes.field_bytes(
            "deadline_denominator",
            &self.deadline.denominator().to_be_bytes(),
        );
        bytes.field_digest("observation_boundary", self.observation_boundary);
        bytes.field_digest("workload", self.workload);
        bytes.field_digest("accounting", self.accounting_conventions);
        bytes.finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertifiedFamilyLowerBound {
    pub decision_instance: Digest,
    pub objective: Digest,
    pub value: Rational,
    pub covers_whole_declared_family: bool,
    pub derivation_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstructedPlanObjective {
    pub decision_instance: Digest,
    pub objective: Digest,
    pub graph_node: Digest,
    pub value: Rational,
    pub exact_plan_derivation: Digest,
    pub hard_constraints_satisfied_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstructedUpperEndpoint {
    Finite(ConstructedPlanObjective),
    NoConstructedPlan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineOutcome {
    RejectDeclaredFamily,
    CertifyConstructedPlan,
    Undecided,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionSandwich {
    pub decision_instance: Digest,
    pub lower: Rational,
    pub upper: Option<Rational>,
    pub deadline: Rational,
    pub outcome: DeadlineOutcome,
    pub optimum_closed: bool,
    pub multiplicative_proof_gap: Option<Rational>,
    pub lower_bound_artifact: Digest,
    pub constructed_plan: Option<Digest>,
    pub upper_bound_artifact: Option<Digest>,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionError {
    EmptyObjectiveName,
    EmptyObjectiveUnit,
    MissingDecisionArtifact(&'static str),
    CandidateGraphMismatch,
    LowerBoundInstanceMismatch,
    LowerBoundObjectiveMismatch,
    LowerBoundDoesNotCoverFamily,
    MissingLowerBoundArtifact,
    UpperBoundInstanceMismatch,
    UpperBoundObjectiveMismatch,
    UnknownConstructedPlan,
    MissingConstructedPlanArtifact,
    InvalidSandwich { lower: Rational, upper: Rational },
    ArithmeticOverflow,
}

impl fmt::Display for DecisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyObjectiveName => write!(f, "decision objective name must not be empty"),
            Self::EmptyObjectiveUnit => write!(f, "decision objective unit must not be empty"),
            Self::MissingDecisionArtifact(field) => write!(f, "decision instance is missing {field}"),
            Self::CandidateGraphMismatch => write!(f, "decision instance cites another certified transformation graph"),
            Self::LowerBoundInstanceMismatch => write!(f, "family lower bound cites another decision instance"),
            Self::LowerBoundObjectiveMismatch => write!(f, "family lower bound cites another objective"),
            Self::LowerBoundDoesNotCoverFamily => write!(f, "lower bound does not cover the whole declared feasible family"),
            Self::MissingLowerBoundArtifact => write!(f, "family lower bound has no derivation artifact"),
            Self::UpperBoundInstanceMismatch => write!(f, "constructed upper endpoint cites another decision instance"),
            Self::UpperBoundObjectiveMismatch => write!(f, "constructed upper endpoint cites another objective"),
            Self::UnknownConstructedPlan => write!(f, "constructed upper endpoint is not a node of the candidate graph"),
            Self::MissingConstructedPlanArtifact => write!(f, "constructed plan objective has no exact derivation artifact"),
            Self::InvalidSandwich { lower, upper } => write!(f, "invalid decision sandwich: lower bound {lower} exceeds constructed upper bound {upper}"),
            Self::ArithmeticOverflow => write!(f, "decision proof-gap arithmetic overflow"),
        }
    }
}

impl std::error::Error for DecisionError {}

/// Definitions 4.19-4.20 and Proposition 4.21.
pub fn certify_decision_sandwich(
    instance: &DeterministicDecisionInstance,
    graph: &CertifiedTransformationGraph,
    lower: &CertifiedFamilyLowerBound,
    upper: &ConstructedUpperEndpoint,
) -> Result<DecisionSandwich, DecisionError> {
    validate_instance(instance, graph)?;
    let instance_id = instance.fingerprint();
    if lower.decision_instance != instance_id {
        return Err(DecisionError::LowerBoundInstanceMismatch);
    }
    if lower.objective != instance.objective.objective_artifact {
        return Err(DecisionError::LowerBoundObjectiveMismatch);
    }
    if !lower.covers_whole_declared_family {
        return Err(DecisionError::LowerBoundDoesNotCoverFamily);
    }
    if lower.derivation_artifact == Digest::ZERO {
        return Err(DecisionError::MissingLowerBoundArtifact);
    }
    let (upper_value, plan, upper_artifact) = match upper {
        ConstructedUpperEndpoint::NoConstructedPlan => (None, None, None),
        ConstructedUpperEndpoint::Finite(construction) => {
            if construction.decision_instance != instance_id {
                return Err(DecisionError::UpperBoundInstanceMismatch);
            }
            if construction.objective != instance.objective.objective_artifact {
                return Err(DecisionError::UpperBoundObjectiveMismatch);
            }
            if !graph
                .nodes
                .iter()
                .any(|node| node.id == construction.graph_node)
            {
                return Err(DecisionError::UnknownConstructedPlan);
            }
            if construction.exact_plan_derivation == Digest::ZERO {
                return Err(DecisionError::MissingConstructedPlanArtifact);
            }
            if construction.hard_constraints_satisfied_artifact == Digest::ZERO {
                return Err(DecisionError::MissingConstructedPlanArtifact);
            }
            if lower.value > construction.value {
                return Err(DecisionError::InvalidSandwich {
                    lower: lower.value,
                    upper: construction.value,
                });
            }
            (
                Some(construction.value),
                Some(construction.graph_node),
                Some(construction.exact_plan_derivation),
            )
        }
    };
    let outcome = if lower.value > instance.deadline {
        DeadlineOutcome::RejectDeclaredFamily
    } else if upper_value.is_some_and(|value| value <= instance.deadline) {
        DeadlineOutcome::CertifyConstructedPlan
    } else {
        DeadlineOutcome::Undecided
    };
    let optimum_closed = upper_value == Some(lower.value);
    let multiplicative_proof_gap = if lower.value.is_zero() {
        None
    } else {
        upper_value
            .map(|value| {
                value
                    .checked_div(lower.value)
                    .map_err(|_| DecisionError::ArithmeticOverflow)
            })
            .transpose()?
    };
    Ok(DecisionSandwich {
        decision_instance: instance_id,
        lower: lower.value,
        upper: upper_value,
        deadline: instance.deadline,
        outcome,
        optimum_closed,
        multiplicative_proof_gap,
        lower_bound_artifact: lower.derivation_artifact,
        constructed_plan: plan,
        upper_bound_artifact: upper_artifact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn validate_instance(
    instance: &DeterministicDecisionInstance,
    graph: &CertifiedTransformationGraph,
) -> Result<(), DecisionError> {
    if instance.objective.name.trim().is_empty() {
        return Err(DecisionError::EmptyObjectiveName);
    }
    if instance.objective.unit.trim().is_empty() {
        return Err(DecisionError::EmptyObjectiveUnit);
    }
    for (field, artifact) in [
        (
            "semantic/numerical contract",
            instance.semantic_and_numerical_contract,
        ),
        (
            "hardware/resource model",
            instance.hardware_and_resource_model,
        ),
        ("candidate graph", instance.candidate_graph),
        (
            "hard feasibility constraints",
            instance.hard_feasibility_constraints,
        ),
        ("objective artifact", instance.objective.objective_artifact),
        ("observation boundary", instance.observation_boundary),
        ("workload", instance.workload),
        ("accounting conventions", instance.accounting_conventions),
    ] {
        if artifact == Digest::ZERO {
            return Err(DecisionError::MissingDecisionArtifact(field));
        }
    }
    if instance.candidate_graph != graph.graph_fingerprint {
        return Err(DecisionError::CandidateGraphMismatch);
    }
    Ok(())
}
