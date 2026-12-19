use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact};
use ritl_bounds::Rational;
use ritl_hash::{CanonicalBytes, Digest};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparabilityDeclarations {
    pub semantic_graph: Digest,
    pub parameter_valuation: Digest,
    pub input_domain: Digest,
    pub numerical_contract_and_budget: Digest,
    pub hardware_model: Digest,
    pub boundary_placements: Digest,
    pub workload: Digest,
    pub accounting_conventions: Digest,
}

impl ComparabilityDeclarations {
    #[must_use]
    pub fn fingerprint(&self) -> Digest {
        let mut bytes = CanonicalBytes::new("ritl.transformation-comparability.v1");
        bytes.field_digest("semantic_graph", self.semantic_graph);
        bytes.field_digest("parameter_valuation", self.parameter_valuation);
        bytes.field_digest("input_domain", self.input_domain);
        bytes.field_digest(
            "numerical_contract_and_budget",
            self.numerical_contract_and_budget,
        );
        bytes.field_digest("hardware_model", self.hardware_model);
        bytes.field_digest("boundary_placements", self.boundary_placements);
        bytes.field_digest("workload", self.workload);
        bytes.field_digest("accounting_conventions", self.accounting_conventions);
        bytes.finish()
    }

    fn missing_field(&self) -> Option<&'static str> {
        [
            ("semantic graph", self.semantic_graph),
            ("parameter valuation", self.parameter_valuation),
            ("input domain", self.input_domain),
            (
                "numerical contract and budget",
                self.numerical_contract_and_budget,
            ),
            ("hardware model", self.hardware_model),
            ("boundary placements", self.boundary_placements),
            ("workload", self.workload),
            ("accounting conventions", self.accounting_conventions),
        ]
        .into_iter()
        .find_map(|(name, digest)| (digest == Digest::ZERO).then_some(name))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceAxis {
    pub name: String,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JointExactResourceVector {
    pub axes: Vec<ResourceAxis>,
    pub values: Vec<Rational>,
    pub jointly_attained_derivation: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformationGraphNode {
    pub id: Digest,
    pub implementation_record: Digest,
    pub feasible_plan: Digest,
    pub comparability_declarations: Digest,
    pub admissibility_artifact: Digest,
    pub feasibility_artifact: Digest,
    pub fully_specified_plan: bool,
    pub resources: JointExactResourceVector,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformationGraphEdge {
    pub source: Digest,
    pub target: Digest,
    pub transformation_certificate: Digest,
    pub semantic_proof_ledger: Digest,
    pub resource_proof_ledger: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertifiedTransformationGraph {
    pub declarations: ComparabilityDeclarations,
    pub declarations_fingerprint: Digest,
    pub nodes: Vec<TransformationGraphNode>,
    pub edges: Vec<TransformationGraphEdge>,
    pub graph_fingerprint: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformationGraphWitness {
    pub node_count: usize,
    pub edge_count: usize,
    pub common_axes: Vec<ResourceAxis>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransformationGraphError {
    MissingComparabilityDeclaration(&'static str),
    EmptyGraph,
    MissingNodeArtifact { node: usize, field: &'static str },
    DuplicateNode { first: usize, second: usize },
    DuplicateRecordPlan { first: usize, second: usize },
    InadmissibleRecord { node: usize },
    InfeasibleOrPartialPlan { node: usize },
    ComparabilityMismatch { node: usize },
    EmptyResourceVector { node: usize },
    ResourceDimensionMismatch { node: usize },
    EmptyResourceAxis { node: usize, axis: usize },
    DuplicateResourceAxis { node: usize, axis: usize },
    ResourceSchemaMismatch { node: usize },
    MissingJointAttainmentProof { node: usize },
    MissingEdgeEndpoint { edge: usize, endpoint: &'static str },
    SelfEdge { edge: usize },
    MissingEdgeProof { edge: usize, field: &'static str },
    MissingMonotonicityProof,
    ObjectiveNotMonotone,
    IntervalDimensionMismatch,
    InvalidInterval { axis: usize },
}

impl fmt::Display for TransformationGraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingComparabilityDeclaration(field) => {
                write!(f, "transformation graph is missing fixed {field}")
            }
            Self::EmptyGraph => write!(f, "certified transformation graph needs at least one node"),
            Self::MissingNodeArtifact { node, field } => {
                write!(f, "node {node} is missing {field}")
            }
            Self::DuplicateNode { first, second } => {
                write!(f, "node {second} duplicates node {first}")
            }
            Self::DuplicateRecordPlan { first, second } => write!(
                f,
                "node {second} repeats the record/plan pair of node {first}"
            ),
            Self::InadmissibleRecord { node } => {
                write!(f, "node {node} has no record-admissibility certificate")
            }
            Self::InfeasibleOrPartialPlan { node } => {
                write!(f, "node {node} is not a feasible fully specified plan")
            }
            Self::ComparabilityMismatch { node } => {
                write!(f, "node {node} uses different fixed declarations")
            }
            Self::EmptyResourceVector { node } => {
                write!(f, "node {node} has an empty exact resource vector")
            }
            Self::ResourceDimensionMismatch { node } => write!(
                f,
                "node {node} resource axes and values have different lengths"
            ),
            Self::EmptyResourceAxis { node, axis } => write!(
                f,
                "node {node} resource axis {axis} has an empty name or unit"
            ),
            Self::DuplicateResourceAxis { node, axis } => {
                write!(f, "node {node} resource axis {axis} is duplicated")
            }
            Self::ResourceSchemaMismatch { node } => write!(
                f,
                "node {node} resource schema is not comparable with the graph schema"
            ),
            Self::MissingJointAttainmentProof { node } => {
                write!(f, "node {node} lacks a jointly-attained-vector derivation")
            }
            Self::MissingEdgeEndpoint { edge, endpoint } => {
                write!(f, "edge {edge} has an unknown {endpoint} endpoint")
            }
            Self::SelfEdge { edge } => write!(f, "edge {edge} does not change the graph node"),
            Self::MissingEdgeProof { edge, field } => write!(f, "edge {edge} is missing {field}"),
            Self::MissingMonotonicityProof => write!(
                f,
                "Pareto pruning is missing an objective monotonicity proof"
            ),
            Self::ObjectiveNotMonotone => write!(
                f,
                "Pareto pruning objective is not certified coordinatewise nondecreasing"
            ),
            Self::IntervalDimensionMismatch => {
                write!(f, "interval vectors are not dimensionally comparable")
            }
            Self::InvalidInterval { axis } => write!(
                f,
                "resource interval {axis} has lower bound above upper bound"
            ),
        }
    }
}

impl std::error::Error for TransformationGraphError {}

/// Definition 4.17: validates nodes, exact jointly attained vectors, and proof-carrying edges.
pub fn certify_transformation_graph(
    declarations: ComparabilityDeclarations,
    nodes: Vec<TransformationGraphNode>,
    edges: Vec<TransformationGraphEdge>,
) -> Result<Exact<CertifiedTransformationGraph, TransformationGraphWitness>, TransformationGraphError>
{
    if let Some(field) = declarations.missing_field() {
        return Err(TransformationGraphError::MissingComparabilityDeclaration(
            field,
        ));
    }
    if nodes.is_empty() {
        return Err(TransformationGraphError::EmptyGraph);
    }
    let declarations_fingerprint = declarations.fingerprint();
    let common_axes = nodes[0].resources.axes.clone();
    let mut ids = BTreeMap::new();
    let mut record_plans = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        for (field, artifact) in [
            ("node identity", node.id),
            ("implementation record", node.implementation_record),
            ("plan identity", node.feasible_plan),
        ] {
            if artifact == Digest::ZERO {
                return Err(TransformationGraphError::MissingNodeArtifact { node: index, field });
            }
        }
        if let Some(first) = ids.insert(node.id, index) {
            return Err(TransformationGraphError::DuplicateNode {
                first,
                second: index,
            });
        }
        if let Some(first) =
            record_plans.insert((node.implementation_record, node.feasible_plan), index)
        {
            return Err(TransformationGraphError::DuplicateRecordPlan {
                first,
                second: index,
            });
        }
        if node.admissibility_artifact == Digest::ZERO {
            return Err(TransformationGraphError::InadmissibleRecord { node: index });
        }
        if !node.fully_specified_plan || node.feasibility_artifact == Digest::ZERO {
            return Err(TransformationGraphError::InfeasibleOrPartialPlan { node: index });
        }
        if node.comparability_declarations != declarations_fingerprint {
            return Err(TransformationGraphError::ComparabilityMismatch { node: index });
        }
        validate_vector(index, &node.resources)?;
        if node.resources.axes != common_axes {
            return Err(TransformationGraphError::ResourceSchemaMismatch { node: index });
        }
    }
    for (index, edge) in edges.iter().enumerate() {
        if !ids.contains_key(&edge.source) {
            return Err(TransformationGraphError::MissingEdgeEndpoint {
                edge: index,
                endpoint: "source",
            });
        }
        if !ids.contains_key(&edge.target) {
            return Err(TransformationGraphError::MissingEdgeEndpoint {
                edge: index,
                endpoint: "target",
            });
        }
        if edge.source == edge.target {
            return Err(TransformationGraphError::SelfEdge { edge: index });
        }
        for (field, artifact) in [
            (
                "transformation certificate",
                edge.transformation_certificate,
            ),
            ("semantic proof ledger", edge.semantic_proof_ledger),
            ("resource proof ledger", edge.resource_proof_ledger),
        ] {
            if artifact == Digest::ZERO {
                return Err(TransformationGraphError::MissingEdgeProof { edge: index, field });
            }
        }
    }
    let graph_fingerprint = graph_fingerprint(declarations_fingerprint, &nodes, &edges);
    let witness = TransformationGraphWitness {
        node_count: nodes.len(),
        edge_count: edges.len(),
        common_axes,
    };
    Ok(Exact {
        value: CertifiedTransformationGraph {
            declarations,
            declarations_fingerprint,
            nodes,
            edges,
            graph_fingerprint,
        },
        witnesses: vec![witness],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn validate_vector(
    node: usize,
    vector: &JointExactResourceVector,
) -> Result<(), TransformationGraphError> {
    if vector.axes.is_empty() {
        return Err(TransformationGraphError::EmptyResourceVector { node });
    }
    if vector.axes.len() != vector.values.len() {
        return Err(TransformationGraphError::ResourceDimensionMismatch { node });
    }
    let mut axes = BTreeSet::new();
    for (axis, declaration) in vector.axes.iter().enumerate() {
        if declaration.name.trim().is_empty() || declaration.unit.trim().is_empty() {
            return Err(TransformationGraphError::EmptyResourceAxis { node, axis });
        }
        if !axes.insert((declaration.name.clone(), declaration.unit.clone())) {
            return Err(TransformationGraphError::DuplicateResourceAxis { node, axis });
        }
    }
    if vector.jointly_attained_derivation == Digest::ZERO {
        return Err(TransformationGraphError::MissingJointAttainmentProof { node });
    }
    Ok(())
}

fn graph_fingerprint(
    declarations: Digest,
    nodes: &[TransformationGraphNode],
    edges: &[TransformationGraphEdge],
) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.certified-transformation-graph.v1");
    bytes.field_digest("declarations", declarations);
    bytes.field_u64("node_count", u64::try_from(nodes.len()).unwrap_or(u64::MAX));
    for (index, node) in nodes.iter().enumerate() {
        bytes.field_digest(&format!("node_{index}_id"), node.id);
        bytes.field_digest(&format!("node_{index}_record"), node.implementation_record);
        bytes.field_digest(&format!("node_{index}_plan"), node.feasible_plan);
        bytes.field_digest(
            &format!("node_{index}_vector"),
            node.resources.jointly_attained_derivation,
        );
        bytes.field_digest(
            &format!("node_{index}_admissibility"),
            node.admissibility_artifact,
        );
        bytes.field_digest(
            &format!("node_{index}_feasibility"),
            node.feasibility_artifact,
        );
        bytes.field_bool(
            &format!("node_{index}_fully_specified"),
            node.fully_specified_plan,
        );
        for (axis, declaration) in node.resources.axes.iter().enumerate() {
            bytes.field_str(&format!("node_{index}_axis_{axis}_name"), &declaration.name);
            bytes.field_str(&format!("node_{index}_axis_{axis}_unit"), &declaration.unit);
        }
        for (axis, value) in node.resources.values.iter().enumerate() {
            bytes.field_bytes(
                &format!("node_{index}_value_{axis}_numerator"),
                &value.numerator().to_be_bytes(),
            );
            bytes.field_bytes(
                &format!("node_{index}_value_{axis}_denominator"),
                &value.denominator().to_be_bytes(),
            );
        }
    }
    bytes.field_u64("edge_count", u64::try_from(edges.len()).unwrap_or(u64::MAX));
    for (index, edge) in edges.iter().enumerate() {
        bytes.field_digest(&format!("edge_{index}_source"), edge.source);
        bytes.field_digest(&format!("edge_{index}_target"), edge.target);
        bytes.field_digest(
            &format!("edge_{index}_certificate"),
            edge.transformation_certificate,
        );
        bytes.field_digest(
            &format!("edge_{index}_semantic_ledger"),
            edge.semantic_proof_ledger,
        );
        bytes.field_digest(
            &format!("edge_{index}_resource_ledger"),
            edge.resource_proof_ledger,
        );
    }
    bytes.finish()
}

#[must_use]
pub fn exact_vector_dominates(
    candidate: &JointExactResourceVector,
    other: &JointExactResourceVector,
) -> bool {
    candidate.axes == other.axes
        && candidate.values.len() == other.values.len()
        && candidate
            .values
            .iter()
            .zip(&other.values)
            .all(|(left, right)| left <= right)
        && candidate
            .values
            .iter()
            .zip(&other.values)
            .any(|(left, right)| left < right)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonotoneObjectiveEvidence {
    pub objective: Digest,
    pub coordinatewise_nondecreasing: bool,
    pub monotonicity_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParetoPruningCertificate {
    pub frontier: Vec<Digest>,
    pub dominated: Vec<Digest>,
    pub dominators: BTreeMap<Digest, Vec<Digest>>,
    pub preserves_at_least_one_minimizer: bool,
}

/// Theorem 4.18 for a finite already-certified exact-vector graph.
pub fn certify_safe_pareto_pruning(
    graph: &CertifiedTransformationGraph,
    objective: &MonotoneObjectiveEvidence,
) -> Result<Exact<ParetoPruningCertificate>, TransformationGraphError> {
    if objective.objective == Digest::ZERO || objective.monotonicity_artifact == Digest::ZERO {
        return Err(TransformationGraphError::MissingMonotonicityProof);
    }
    if !objective.coordinatewise_nondecreasing {
        return Err(TransformationGraphError::ObjectiveNotMonotone);
    }
    let mut frontier = Vec::new();
    let mut dominated = Vec::new();
    let mut dominators = BTreeMap::new();
    for node in &graph.nodes {
        let by = graph
            .nodes
            .iter()
            .filter(|candidate| {
                candidate.id != node.id
                    && exact_vector_dominates(&candidate.resources, &node.resources)
            })
            .map(|candidate| candidate.id)
            .collect::<Vec<_>>();
        if by.is_empty() {
            frontier.push(node.id);
        } else {
            dominated.push(node.id);
            dominators.insert(node.id, by);
        }
    }
    Ok(Exact {
        value: ParetoPruningCertificate {
            frontier,
            dominated,
            dominators,
            preserves_at_least_one_minimizer: true,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceIntervalVector {
    pub axes: Vec<ResourceAxis>,
    pub lower: Vec<Rational>,
    pub upper: Vec<Rational>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntervalDominanceAssessment {
    Certified,
    NotCertified,
}

/// Equation 4.1.22. Lower-bound comparison alone is intentionally insufficient.
pub fn assess_interval_dominance(
    candidate: &ResourceIntervalVector,
    other: &ResourceIntervalVector,
) -> Result<IntervalDominanceAssessment, TransformationGraphError> {
    let length = candidate.axes.len();
    if candidate.axes != other.axes
        || candidate.lower.len() != length
        || candidate.upper.len() != length
        || other.lower.len() != length
        || other.upper.len() != length
    {
        return Err(TransformationGraphError::IntervalDimensionMismatch);
    }
    for axis in 0..length {
        if candidate.lower[axis] > candidate.upper[axis] || other.lower[axis] > other.upper[axis] {
            return Err(TransformationGraphError::InvalidInterval { axis });
        }
    }
    let all = candidate
        .upper
        .iter()
        .zip(&other.lower)
        .all(|(upper, lower)| upper <= lower);
    let strict = candidate
        .upper
        .iter()
        .zip(&other.lower)
        .any(|(upper, lower)| upper < lower);
    Ok(if all && strict {
        IntervalDominanceAssessment::Certified
    } else {
        IntervalDominanceAssessment::NotCertified
    })
}
