#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::too_many_lines
)]

//! Chapter 7 numerical-realization and admission boundary.
//!
//! Milestones 7A-7G implement the proof-carrying interface common to numerical
//! models, finite binary geometry, accumulation structure, and affine/block
//! quantization with exact physical metadata footprints, followed by
//! stability, observation-boundary propagation, and controlled numerical
//! specializations, plus the executable closure audit for all eleven Section
//! 7.8 exercises. The crate keeps numerical bounds distinct from
//! machine-relative performance claims and unrestricted real-domain proofs.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ritl_bounds::Rational;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_kernel_demand::{
    audit_kernel_demand_record, KernelDemandExtraction, KernelDemandRecordAudit,
};

mod accumulation;
mod closure;
mod floating;
mod quantization;
mod specializations;
mod stability;

pub use accumulation::*;
pub use closure::*;
pub use floating::*;
pub use quantization::*;
pub use specializations::*;
pub use stability::*;

pub const CHAPTER_7_INTERFACE_REVISION: &str = "2.6";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RealizationField {
    Representation,
    Conversion,
    Primitive,
    Exception,
    Evaluation,
    Packing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NumericalLookup {
    pub field: RealizationField,
    pub subject: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepresentationAssignment {
    pub object: Digest,
    pub code_set: Digest,
    pub decoded_value_set: Digest,
    pub encoder: Digest,
    pub decoder: Digest,
    pub valid_parameter_range: Digest,
    pub parameters: Vec<Digest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversionRule {
    pub conversion: Digest,
    pub source_type: Digest,
    pub destination_type: Digest,
    pub rounding_mode: Digest,
    pub deterministic_tie_rule: Digest,
    pub clipping_rule: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimitiveNumericalRule {
    pub primitive: Digest,
    pub operand_types: Vec<Digest>,
    pub result_types: Vec<Digest>,
    pub accumulator_type: Digest,
    pub fused_operation_semantics: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExceptionalBehavior {
    pub scope: Digest,
    pub overflow: Digest,
    pub underflow: Digest,
    pub subnormal: Digest,
    pub infinity: Digest,
    pub nan: Digest,
    pub saturation: Digest,
    pub trap: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnorderedActionPair {
    pub first: Digest,
    pub second: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommutationEvidence {
    pub pair: UnorderedActionPair,
    pub proof_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationPlan {
    pub augmented_action_graph: Digest,
    pub fusion_and_decomposition: Digest,
    pub deterministic_evaluation_order: Digest,
    pub unordered_pairs: Vec<UnorderedActionPair>,
    pub commutation_evidence: Vec<CommutationEvidence>,
    pub unordered_pair_coverage_proof: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackingAssignment {
    pub object: Digest,
    pub block_partition: Digest,
    pub code_order: Digest,
    pub metadata_layout: Digest,
    pub index_layout: Digest,
    pub padding_rule: Digest,
    pub alignment_rule: Digest,
    pub access_map: Digest,
    pub boundary_event_map: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtractorMapTotality {
    pub map: Digest,
    pub finite_domain: Digest,
    pub proof_artifact: Digest,
}

/// `rho = (Rep, Conv, Prim, Exc, Eval, Pack)` from Definition 7.6.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteNumericalRealization {
    pub reference_candidate: Digest,
    pub realized_candidate: Digest,
    pub representations: Vec<RepresentationAssignment>,
    pub conversions: Vec<ConversionRule>,
    pub primitives: Vec<PrimitiveNumericalRule>,
    pub exceptions: Vec<ExceptionalBehavior>,
    pub evaluation: EvaluationPlan,
    pub packing: Vec<PackingAssignment>,
    pub required_lookups: Vec<NumericalLookup>,
    pub required_lookup_coverage_proof: Digest,
    pub required_extractor_maps: Vec<Digest>,
    pub extractor_totality: Vec<ExtractorMapTotality>,
    pub extractor_map_coverage_proof: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealizationIssue {
    MissingArtifact(&'static str),
    DuplicateProvider(NumericalLookup),
    DuplicateRequirement(NumericalLookup),
    MissingRequiredLookup(NumericalLookup),
    InvalidUnorderedPair(usize),
    DuplicateUnorderedPair(UnorderedActionPair),
    MissingCommutationProof(UnorderedActionPair),
    UnexpectedCommutationProof(UnorderedActionPair),
    DuplicateExtractorRequirement(Digest),
    DuplicateExtractorTotality(Digest),
    MissingExtractorTotality(Digest),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealizationAudit {
    pub realization_fingerprint: Digest,
    pub complete: bool,
    pub issues: Vec<RealizationIssue>,
    pub required_lookup_count: usize,
    pub commuting_pair_count: usize,
    pub total_extractor_map_count: usize,
}

/// Performs the finite structural part of Definition 7.6.
#[must_use]
pub fn audit_numerical_realization(realization: &CompleteNumericalRealization) -> RealizationAudit {
    let mut issues = Vec::new();
    if realization.reference_candidate == Digest::ZERO {
        issues.push(RealizationIssue::MissingArtifact("reference candidate"));
    }
    if realization.realized_candidate == Digest::ZERO {
        issues.push(RealizationIssue::MissingArtifact("realized candidate"));
    }

    let mut providers = BTreeMap::<NumericalLookup, usize>::new();
    for assignment in &realization.representations {
        require_artifacts(
            &mut issues,
            "representation",
            &[
                assignment.object,
                assignment.code_set,
                assignment.decoded_value_set,
                assignment.encoder,
                assignment.decoder,
                assignment.valid_parameter_range,
            ],
        );
        require_artifacts(
            &mut issues,
            "representation parameter",
            &assignment.parameters,
        );
        add_provider(
            &mut providers,
            NumericalLookup {
                field: RealizationField::Representation,
                subject: assignment.object,
            },
        );
    }
    for rule in &realization.conversions {
        require_artifacts(
            &mut issues,
            "conversion",
            &[
                rule.conversion,
                rule.source_type,
                rule.destination_type,
                rule.rounding_mode,
                rule.deterministic_tie_rule,
                rule.clipping_rule,
            ],
        );
        add_provider(
            &mut providers,
            NumericalLookup {
                field: RealizationField::Conversion,
                subject: rule.conversion,
            },
        );
    }
    for rule in &realization.primitives {
        require_artifacts(
            &mut issues,
            "primitive",
            &[
                rule.primitive,
                rule.accumulator_type,
                rule.fused_operation_semantics,
            ],
        );
        if rule.operand_types.is_empty() {
            issues.push(RealizationIssue::MissingArtifact("primitive operand type"));
        }
        if rule.result_types.is_empty() {
            issues.push(RealizationIssue::MissingArtifact("primitive result type"));
        }
        require_artifacts(&mut issues, "primitive operand type", &rule.operand_types);
        require_artifacts(&mut issues, "primitive result type", &rule.result_types);
        add_provider(
            &mut providers,
            NumericalLookup {
                field: RealizationField::Primitive,
                subject: rule.primitive,
            },
        );
    }
    for policy in &realization.exceptions {
        require_artifacts(
            &mut issues,
            "exception policy",
            &[
                policy.scope,
                policy.overflow,
                policy.underflow,
                policy.subnormal,
                policy.infinity,
                policy.nan,
                policy.saturation,
                policy.trap,
            ],
        );
        add_provider(
            &mut providers,
            NumericalLookup {
                field: RealizationField::Exception,
                subject: policy.scope,
            },
        );
    }
    require_artifacts(
        &mut issues,
        "evaluation",
        &[
            realization.evaluation.augmented_action_graph,
            realization.evaluation.fusion_and_decomposition,
            realization.evaluation.deterministic_evaluation_order,
            realization.evaluation.unordered_pair_coverage_proof,
        ],
    );
    add_provider(
        &mut providers,
        NumericalLookup {
            field: RealizationField::Evaluation,
            subject: realization.evaluation.augmented_action_graph,
        },
    );
    for assignment in &realization.packing {
        require_artifacts(
            &mut issues,
            "packing",
            &[
                assignment.object,
                assignment.block_partition,
                assignment.code_order,
                assignment.metadata_layout,
                assignment.index_layout,
                assignment.padding_rule,
                assignment.alignment_rule,
                assignment.access_map,
                assignment.boundary_event_map,
            ],
        );
        add_provider(
            &mut providers,
            NumericalLookup {
                field: RealizationField::Packing,
                subject: assignment.object,
            },
        );
    }
    for (lookup, count) in &providers {
        if *count != 1 {
            issues.push(RealizationIssue::DuplicateProvider(*lookup));
        }
    }
    require_artifacts(
        &mut issues,
        "required lookup coverage",
        &[realization.required_lookup_coverage_proof],
    );
    let mut requirements = BTreeSet::new();
    for lookup in &realization.required_lookups {
        if !requirements.insert(*lookup) {
            issues.push(RealizationIssue::DuplicateRequirement(*lookup));
        }
        if providers.get(lookup) != Some(&1) {
            issues.push(RealizationIssue::MissingRequiredLookup(*lookup));
        }
    }

    validate_commutation(&realization.evaluation, &mut issues);
    let total_extractor_map_count = validate_extractor_totality(realization, &mut issues);
    let complete = issues.is_empty();
    RealizationAudit {
        realization_fingerprint: realization_fingerprint(realization),
        complete,
        issues,
        required_lookup_count: requirements.len(),
        commuting_pair_count: realization.evaluation.unordered_pairs.len(),
        total_extractor_map_count,
    }
}

fn require_artifacts(issues: &mut Vec<RealizationIssue>, name: &'static str, artifacts: &[Digest]) {
    if artifacts.contains(&Digest::ZERO) {
        issues.push(RealizationIssue::MissingArtifact(name));
    }
}

fn add_provider(providers: &mut BTreeMap<NumericalLookup, usize>, lookup: NumericalLookup) {
    *providers.entry(lookup).or_default() += 1;
}

fn validate_commutation(plan: &EvaluationPlan, issues: &mut Vec<RealizationIssue>) {
    let mut pairs = BTreeSet::new();
    for (index, pair) in plan.unordered_pairs.iter().enumerate() {
        if pair.first == Digest::ZERO || pair.second == Digest::ZERO || pair.first >= pair.second {
            issues.push(RealizationIssue::InvalidUnorderedPair(index));
        }
        if !pairs.insert(*pair) {
            issues.push(RealizationIssue::DuplicateUnorderedPair(*pair));
        }
    }
    let mut evidence = BTreeSet::new();
    for item in &plan.commutation_evidence {
        if !pairs.contains(&item.pair) {
            issues.push(RealizationIssue::UnexpectedCommutationProof(item.pair));
        }
        if item.proof_artifact == Digest::ZERO || !evidence.insert(item.pair) {
            issues.push(RealizationIssue::MissingCommutationProof(item.pair));
        }
    }
    for pair in pairs.difference(&evidence) {
        issues.push(RealizationIssue::MissingCommutationProof(*pair));
    }
}

fn validate_extractor_totality(
    realization: &CompleteNumericalRealization,
    issues: &mut Vec<RealizationIssue>,
) -> usize {
    require_artifacts(
        issues,
        "extractor map coverage",
        &[realization.extractor_map_coverage_proof],
    );
    let mut required = BTreeSet::new();
    for map in &realization.required_extractor_maps {
        if *map == Digest::ZERO {
            issues.push(RealizationIssue::MissingArtifact("required extractor map"));
        }
        if !required.insert(*map) {
            issues.push(RealizationIssue::DuplicateExtractorRequirement(*map));
        }
    }
    let mut total = BTreeSet::new();
    for evidence in &realization.extractor_totality {
        require_artifacts(
            issues,
            "extractor totality",
            &[
                evidence.map,
                evidence.finite_domain,
                evidence.proof_artifact,
            ],
        );
        if !total.insert(evidence.map) {
            issues.push(RealizationIssue::DuplicateExtractorTotality(evidence.map));
        }
    }
    for map in required.difference(&total) {
        issues.push(RealizationIssue::MissingExtractorTotality(*map));
    }
    total.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Chapter6Coordinate {
    AccountingContract,
    AugmentedActions,
    Precedence,
    Materialization,
    AbstractStoreBoundarySignature,
    PrimitiveDemand,
    RawAllocations,
    Reservations,
    BoundaryPayloads,
    BoundaryEvents,
    RequiredModes,
    NumericalContract,
    RecordProvenance,
    QuantitativeCertificates,
}

pub const CHAPTER_6_COORDINATES: [Chapter6Coordinate; 14] = [
    Chapter6Coordinate::AccountingContract,
    Chapter6Coordinate::AugmentedActions,
    Chapter6Coordinate::Precedence,
    Chapter6Coordinate::Materialization,
    Chapter6Coordinate::AbstractStoreBoundarySignature,
    Chapter6Coordinate::PrimitiveDemand,
    Chapter6Coordinate::RawAllocations,
    Chapter6Coordinate::Reservations,
    Chapter6Coordinate::BoundaryPayloads,
    Chapter6Coordinate::BoundaryEvents,
    Chapter6Coordinate::RequiredModes,
    Chapter6Coordinate::NumericalContract,
    Chapter6Coordinate::RecordProvenance,
    Chapter6Coordinate::QuantitativeCertificates,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RebuildDependency {
    pub field: RealizationField,
    pub coordinate: Chapter6Coordinate,
}

/// Computes Equation 7.18 from the dependency manifest of the actual
/// Chapter 6 extractor. Its exhaustiveness is separately certified.
#[must_use]
pub fn required_rebuild_closure(
    changed_fields: &BTreeSet<RealizationField>,
    dependencies: &BTreeSet<RebuildDependency>,
) -> BTreeSet<Chapter6Coordinate> {
    dependencies
        .iter()
        .filter_map(|dependency| {
            changed_fields
                .contains(&dependency.field)
                .then_some(dependency.coordinate)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RebuildCertificate {
    pub reference_record: Digest,
    pub rebuilt_record: Digest,
    pub changed_fields: BTreeSet<RealizationField>,
    pub extractor_dependencies: BTreeSet<RebuildDependency>,
    pub dependency_coverage_proof: Digest,
    pub rebuilt_coordinates: BTreeMap<Chapter6Coordinate, Digest>,
    pub retained_coordinates: BTreeMap<Chapter6Coordinate, Digest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainCertificate {
    pub input_domain: Digest,
    pub reachable_sets: Vec<Digest>,
    pub reachability_coverage_proof: Digest,
    pub termination_proof: Digest,
    pub no_undefined_observation_proof: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InequalityEvidence {
    pub statement: Digest,
    pub reachable_set: Digest,
    pub hypotheses: Vec<Digest>,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericalCertificateStatus {
    Certified,
    Rejected,
    Open,
}

impl fmt::Display for NumericalCertificateStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Certified => f.write_str("certified"),
            Self::Rejected => f.write_str("rejected"),
            Self::Open => f.write_str("open"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumericalRejectionWitness {
    IncompleteRealization {
        proof_artifact: Digest,
    },
    ReachableUndefinedBehavior {
        proof_artifact: Digest,
    },
    StructuralMismatch {
        proof_artifact: Digest,
    },
    IncorrectRebuild {
        proof_artifact: Digest,
    },
    ObservationErrorExceedsTolerance {
        proved_lower_bound: Rational,
        proof_artifact: Digest,
    },
}

/// `NCert_rho` from Definition 7.9.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericalCertificate {
    pub realization: Digest,
    pub domain: DomainCertificate,
    pub codec: Vec<Digest>,
    pub arithmetic: Vec<Digest>,
    pub exception_obligations: Vec<Digest>,
    pub local_error: Vec<InequalityEvidence>,
    pub sensitivity: Vec<InequalityEvidence>,
    pub observation_contract: Digest,
    pub observation_metric: Digest,
    pub observation_error_upper_bound: Rational,
    pub observation_error_proof: Digest,
    pub tolerance: Rational,
    pub rebuild: RebuildCertificate,
    pub status: NumericalCertificateStatus,
    pub provenance: Vec<Digest>,
    pub rejection_witness: Option<NumericalRejectionWitness>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericalAdmissionAudit {
    pub status: NumericalCertificateStatus,
    pub realization_fingerprint: Digest,
    pub reference_record_fingerprint: Option<Digest>,
    pub rebuilt_record_fingerprint: Option<Digest>,
    pub required_rebuild_coordinates: BTreeSet<Chapter6Coordinate>,
    pub observation_error_upper_bound: Rational,
    pub tolerance: Rational,
    pub open_obligations: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumericalAdmissionError {
    ConflictingProofStates,
    StatusMismatch {
        declared: NumericalCertificateStatus,
        derived: NumericalCertificateStatus,
    },
}

impl fmt::Display for NumericalAdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConflictingProofStates => {
                f.write_str("the dossier simultaneously proves certification and rejection")
            }
            Self::StatusMismatch { declared, derived } => write!(
                f,
                "numerical certificate declares `{declared}` but its evidence derives `{derived}`"
            ),
        }
    }
}

impl std::error::Error for NumericalAdmissionError {}

/// Audits both branches of Figure 7.2 without treating a loose upper bound as
/// evidence of rejection.
pub fn audit_numerical_admission(
    reference: &KernelDemandExtraction,
    rebuilt: &KernelDemandExtraction,
    realization: &CompleteNumericalRealization,
    certificate: &NumericalCertificate,
) -> Result<NumericalAdmissionAudit, NumericalAdmissionError> {
    let realization_audit = audit_numerical_realization(realization);
    let reference_audit = audit_kernel_demand_record(reference).ok();
    let rebuilt_audit = audit_kernel_demand_record(rebuilt).ok();
    let required = required_rebuild_closure(
        &certificate.rebuild.changed_fields,
        &certificate.rebuild.extractor_dependencies,
    );
    let mut obligations = Vec::new();

    if !realization_audit.complete {
        obligations.push("complete numerical realization".to_owned());
    }
    if realization.reference_candidate != reference.certified_candidate {
        obligations.push("reference-candidate identity".to_owned());
    }
    if realization.realized_candidate != rebuilt.certified_candidate {
        obligations.push("realized-candidate identity".to_owned());
    }
    if certificate.realization != realization_audit.realization_fingerprint {
        obligations.push("certificate-to-realization identity".to_owned());
    }
    if rebuilt.record.numerical_contract != realization_audit.realization_fingerprint {
        obligations.push("rebuilt numerical-contract identity".to_owned());
    }
    validate_numerical_evidence(certificate, &mut obligations);
    validate_rebuild(
        reference,
        rebuilt,
        reference_audit.as_ref(),
        rebuilt_audit.as_ref(),
        certificate,
        &required,
        &mut obligations,
    );

    let certifiable = obligations.is_empty()
        && certificate.observation_error_upper_bound <= certificate.tolerance;
    if certificate.observation_error_upper_bound > certificate.tolerance {
        obligations.push(
            "prove a tighter observation-error upper bound or an actual violation".to_owned(),
        );
    }
    let rejectable = valid_rejection_witness(
        certificate.rejection_witness.as_ref(),
        realization_audit.complete,
        reference,
        rebuilt,
        reference_audit.as_ref(),
        rebuilt_audit.as_ref(),
        certificate.tolerance,
    );
    if certifiable && rejectable {
        return Err(NumericalAdmissionError::ConflictingProofStates);
    }
    let derived = if rejectable {
        NumericalCertificateStatus::Rejected
    } else if certifiable {
        NumericalCertificateStatus::Certified
    } else {
        NumericalCertificateStatus::Open
    };
    if certificate.status != derived {
        return Err(NumericalAdmissionError::StatusMismatch {
            declared: certificate.status,
            derived,
        });
    }
    Ok(NumericalAdmissionAudit {
        status: derived,
        realization_fingerprint: realization_audit.realization_fingerprint,
        reference_record_fingerprint: reference_audit
            .as_ref()
            .map(|audit| audit.record_fingerprint),
        rebuilt_record_fingerprint: rebuilt_audit.as_ref().map(|audit| audit.record_fingerprint),
        required_rebuild_coordinates: required,
        observation_error_upper_bound: certificate.observation_error_upper_bound,
        tolerance: certificate.tolerance,
        open_obligations: obligations,
    })
}

fn validate_numerical_evidence(certificate: &NumericalCertificate, obligations: &mut Vec<String>) {
    let domain = &certificate.domain;
    if domain.input_domain == Digest::ZERO
        || domain.reachable_sets.is_empty()
        || domain.reachable_sets.contains(&Digest::ZERO)
        || domain.reachability_coverage_proof == Digest::ZERO
        || domain.termination_proof == Digest::ZERO
        || domain.no_undefined_observation_proof == Digest::ZERO
    {
        obligations.push("domain, reachability, termination, and safety evidence".to_owned());
    }
    if certificate.codec.is_empty() || certificate.codec.contains(&Digest::ZERO) {
        obligations.push("codec evidence".to_owned());
    }
    if certificate.arithmetic.is_empty() || certificate.arithmetic.contains(&Digest::ZERO) {
        obligations.push("arithmetic evidence".to_owned());
    }
    if certificate.exception_obligations.is_empty()
        || certificate.exception_obligations.contains(&Digest::ZERO)
    {
        obligations.push("exception evidence".to_owned());
    }
    validate_inequalities(
        "local-error evidence",
        &certificate.local_error,
        &domain.reachable_sets,
        obligations,
    );
    validate_inequalities(
        "sensitivity evidence",
        &certificate.sensitivity,
        &domain.reachable_sets,
        obligations,
    );
    if certificate.observation_contract == Digest::ZERO
        || certificate.observation_metric == Digest::ZERO
        || certificate.observation_error_proof == Digest::ZERO
    {
        obligations.push("observation-error proof".to_owned());
    }
    if certificate.provenance.is_empty() || certificate.provenance.contains(&Digest::ZERO) {
        obligations.push("proof provenance".to_owned());
    }
}

fn validate_inequalities(
    name: &str,
    evidence: &[InequalityEvidence],
    reachable_sets: &[Digest],
    obligations: &mut Vec<String>,
) {
    if evidence.is_empty()
        || evidence.iter().any(|item| {
            item.statement == Digest::ZERO
                || item.reachable_set == Digest::ZERO
                || !reachable_sets.contains(&item.reachable_set)
                || item.hypotheses.is_empty()
                || item.hypotheses.contains(&Digest::ZERO)
                || item.proof_artifact == Digest::ZERO
        })
    {
        obligations.push(name.to_owned());
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_rebuild(
    reference: &KernelDemandExtraction,
    rebuilt: &KernelDemandExtraction,
    reference_audit: Option<&KernelDemandRecordAudit>,
    rebuilt_audit: Option<&KernelDemandRecordAudit>,
    certificate: &NumericalCertificate,
    required: &BTreeSet<Chapter6Coordinate>,
    obligations: &mut Vec<String>,
) {
    if certificate.rebuild.dependency_coverage_proof == Digest::ZERO {
        obligations.push("complete Chapter 6 extractor dependency manifest".to_owned());
    }
    for field in &certificate.rebuild.changed_fields {
        if !certificate
            .rebuild
            .extractor_dependencies
            .iter()
            .any(|dependency| dependency.field == *field)
        {
            obligations.push(format!(
                "extractor dependencies for changed field {field:?}"
            ));
        }
    }
    let Some(reference_audit) = reference_audit else {
        obligations.push("valid reference Chapter 6 record".to_owned());
        return;
    };
    let Some(rebuilt_audit) = rebuilt_audit else {
        obligations.push("valid rebuilt Chapter 6 record".to_owned());
        return;
    };
    if certificate.rebuild.reference_record != reference_audit.record_fingerprint {
        obligations.push("reference record fingerprint".to_owned());
    }
    if certificate.rebuild.rebuilt_record != rebuilt_audit.record_fingerprint {
        obligations.push("rebuilt record fingerprint".to_owned());
    }
    for coordinate in required {
        if certificate
            .rebuild
            .rebuilt_coordinates
            .get(coordinate)
            .is_none_or(|proof| *proof == Digest::ZERO)
        {
            obligations.push(format!("rederive Chapter 6 coordinate {coordinate:?}"));
        }
        if certificate
            .rebuild
            .retained_coordinates
            .contains_key(coordinate)
        {
            obligations.push(format!("coordinate {coordinate:?} cannot be retained"));
        }
    }
    for coordinate in CHAPTER_6_COORDINATES {
        if required.contains(&coordinate) {
            continue;
        }
        let retained = certificate
            .rebuild
            .retained_coordinates
            .get(&coordinate)
            .is_some_and(|proof| *proof != Digest::ZERO);
        if !retained
            || !coordinate_equal(
                coordinate,
                reference,
                rebuilt,
                reference_audit,
                rebuilt_audit,
            )
        {
            obligations.push(format!(
                "equality/dependency proof for retained coordinate {coordinate:?}"
            ));
        }
        if certificate
            .rebuild
            .rebuilt_coordinates
            .contains_key(&coordinate)
        {
            obligations.push(format!(
                "coordinate {coordinate:?} has ambiguous rebuild status"
            ));
        }
    }
}

fn coordinate_equal(
    coordinate: Chapter6Coordinate,
    reference: &KernelDemandExtraction,
    rebuilt: &KernelDemandExtraction,
    reference_audit: &KernelDemandRecordAudit,
    rebuilt_audit: &KernelDemandRecordAudit,
) -> bool {
    match coordinate {
        Chapter6Coordinate::AccountingContract => {
            reference.accounting_contract == rebuilt.accounting_contract
        }
        Chapter6Coordinate::AugmentedActions => reference.record.actions == rebuilt.record.actions,
        Chapter6Coordinate::Precedence => reference.record.precedence == rebuilt.record.precedence,
        Chapter6Coordinate::Materialization => {
            reference.record.materialization == rebuilt.record.materialization
        }
        Chapter6Coordinate::AbstractStoreBoundarySignature => {
            reference.record.abstract_store_boundary_signature
                == rebuilt.record.abstract_store_boundary_signature
        }
        Chapter6Coordinate::PrimitiveDemand => {
            reference.record.per_action_demands == rebuilt.record.per_action_demands
        }
        Chapter6Coordinate::RawAllocations => {
            reference.record.raw_allocations == rebuilt.record.raw_allocations
        }
        Chapter6Coordinate::Reservations => {
            reference.record.reservation_witnesses == rebuilt.record.reservation_witnesses
        }
        Chapter6Coordinate::BoundaryPayloads => reference_audit
            .boundary_summaries
            .iter()
            .map(|(id, summary)| (*id, summary.payload_bytes))
            .eq(rebuilt_audit
                .boundary_summaries
                .iter()
                .map(|(id, summary)| (*id, summary.payload_bytes))),
        Chapter6Coordinate::BoundaryEvents => reference_audit
            .boundary_summaries
            .iter()
            .map(|(id, summary)| (*id, summary.event_count))
            .eq(rebuilt_audit
                .boundary_summaries
                .iter()
                .map(|(id, summary)| (*id, summary.event_count))),
        Chapter6Coordinate::RequiredModes => {
            reference.record.required_modes == rebuilt.record.required_modes
        }
        Chapter6Coordinate::NumericalContract => {
            reference.record.numerical_contract == rebuilt.record.numerical_contract
        }
        Chapter6Coordinate::RecordProvenance => {
            reference.record.provenance == rebuilt.record.provenance
        }
        Chapter6Coordinate::QuantitativeCertificates => {
            reference.certificate == rebuilt.certificate
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn valid_rejection_witness(
    witness: Option<&NumericalRejectionWitness>,
    realization_complete: bool,
    reference: &KernelDemandExtraction,
    rebuilt: &KernelDemandExtraction,
    reference_audit: Option<&KernelDemandRecordAudit>,
    rebuilt_audit: Option<&KernelDemandRecordAudit>,
    tolerance: Rational,
) -> bool {
    let Some(witness) = witness else {
        return false;
    };
    match witness {
        NumericalRejectionWitness::IncompleteRealization { proof_artifact } => {
            !realization_complete && *proof_artifact != Digest::ZERO
        }
        NumericalRejectionWitness::ReachableUndefinedBehavior { proof_artifact } => {
            *proof_artifact != Digest::ZERO
        }
        NumericalRejectionWitness::StructuralMismatch { proof_artifact } => {
            *proof_artifact != Digest::ZERO
                && (reference.semantic_kernel != rebuilt.semantic_kernel
                    || reference.boundary_object != rebuilt.boundary_object)
        }
        NumericalRejectionWitness::IncorrectRebuild { proof_artifact } => {
            *proof_artifact != Digest::ZERO
                && (reference_audit.is_none() || rebuilt_audit.is_none())
        }
        NumericalRejectionWitness::ObservationErrorExceedsTolerance {
            proved_lower_bound,
            proof_artifact,
        } => *proof_artifact != Digest::ZERO && *proved_lower_bound > tolerance,
    }
}

fn realization_fingerprint(realization: &CompleteNumericalRealization) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.numerical-realization.r2.6.v1");
    bytes.field_digest("reference_candidate", realization.reference_candidate);
    bytes.field_digest("realized_candidate", realization.realized_candidate);
    for (index, item) in realization.representations.iter().enumerate() {
        bytes.field_digest(&format!("rep_{index}_object"), item.object);
        for (name, artifact) in [
            ("code", item.code_set),
            ("values", item.decoded_value_set),
            ("encoder", item.encoder),
            ("decoder", item.decoder),
            ("range", item.valid_parameter_range),
        ] {
            bytes.field_digest(&format!("rep_{index}_{name}"), artifact);
        }
        for (parameter, artifact) in item.parameters.iter().enumerate() {
            bytes.field_digest(&format!("rep_{index}_parameter_{parameter}"), *artifact);
        }
    }
    for (index, item) in realization.conversions.iter().enumerate() {
        for (name, artifact) in [
            ("id", item.conversion),
            ("source", item.source_type),
            ("destination", item.destination_type),
            ("round", item.rounding_mode),
            ("tie", item.deterministic_tie_rule),
            ("clip", item.clipping_rule),
        ] {
            bytes.field_digest(&format!("conv_{index}_{name}"), artifact);
        }
    }
    for (index, item) in realization.primitives.iter().enumerate() {
        bytes.field_digest(&format!("prim_{index}_id"), item.primitive);
        for (operand, artifact) in item.operand_types.iter().enumerate() {
            bytes.field_digest(&format!("prim_{index}_operand_{operand}"), *artifact);
        }
        for (result, artifact) in item.result_types.iter().enumerate() {
            bytes.field_digest(&format!("prim_{index}_result_{result}"), *artifact);
        }
        bytes.field_digest(&format!("prim_{index}_accumulator"), item.accumulator_type);
        bytes.field_digest(
            &format!("prim_{index}_fused"),
            item.fused_operation_semantics,
        );
    }
    for (index, item) in realization.exceptions.iter().enumerate() {
        for (name, artifact) in [
            ("scope", item.scope),
            ("overflow", item.overflow),
            ("underflow", item.underflow),
            ("subnormal", item.subnormal),
            ("infinity", item.infinity),
            ("nan", item.nan),
            ("saturation", item.saturation),
            ("trap", item.trap),
        ] {
            bytes.field_digest(&format!("exc_{index}_{name}"), artifact);
        }
    }
    bytes.field_digest("eval_graph", realization.evaluation.augmented_action_graph);
    bytes.field_digest(
        "eval_fusion",
        realization.evaluation.fusion_and_decomposition,
    );
    bytes.field_digest(
        "eval_order",
        realization.evaluation.deterministic_evaluation_order,
    );
    bytes.field_digest(
        "eval_unordered_coverage",
        realization.evaluation.unordered_pair_coverage_proof,
    );
    for (index, pair) in realization.evaluation.unordered_pairs.iter().enumerate() {
        bytes.field_digest(&format!("unordered_{index}_first"), pair.first);
        bytes.field_digest(&format!("unordered_{index}_second"), pair.second);
    }
    for (index, proof) in realization
        .evaluation
        .commutation_evidence
        .iter()
        .enumerate()
    {
        bytes.field_digest(&format!("commute_{index}_first"), proof.pair.first);
        bytes.field_digest(&format!("commute_{index}_second"), proof.pair.second);
        bytes.field_digest(&format!("commute_{index}_proof"), proof.proof_artifact);
    }
    for (index, item) in realization.packing.iter().enumerate() {
        for (name, artifact) in [
            ("object", item.object),
            ("block", item.block_partition),
            ("order", item.code_order),
            ("metadata", item.metadata_layout),
            ("index", item.index_layout),
            ("padding", item.padding_rule),
            ("alignment", item.alignment_rule),
            ("access", item.access_map),
            ("events", item.boundary_event_map),
        ] {
            bytes.field_digest(&format!("pack_{index}_{name}"), artifact);
        }
    }
    for (index, lookup) in realization.required_lookups.iter().enumerate() {
        bytes.field_str(&format!("lookup_{index}_field"), field_name(lookup.field));
        bytes.field_digest(&format!("lookup_{index}_subject"), lookup.subject);
    }
    bytes.field_digest(
        "lookup_coverage",
        realization.required_lookup_coverage_proof,
    );
    for (index, map) in realization.required_extractor_maps.iter().enumerate() {
        bytes.field_digest(&format!("required_map_{index}"), *map);
    }
    for (index, totality) in realization.extractor_totality.iter().enumerate() {
        bytes.field_digest(&format!("total_map_{index}"), totality.map);
        bytes.field_digest(&format!("total_domain_{index}"), totality.finite_domain);
        bytes.field_digest(&format!("total_proof_{index}"), totality.proof_artifact);
    }
    bytes.field_digest(
        "extractor_map_coverage",
        realization.extractor_map_coverage_proof,
    );
    bytes.finish()
}

const fn field_name(field: RealizationField) -> &'static str {
    match field {
        RealizationField::Representation => "representation",
        RealizationField::Conversion => "conversion",
        RealizationField::Primitive => "primitive",
        RealizationField::Exception => "exception",
        RealizationField::Evaluation => "evaluation",
        RealizationField::Packing => "packing",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn h(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    fn complete_realization(reference: Digest, realized: Digest) -> CompleteNumericalRealization {
        let object = h("object");
        let conversion = h("conversion");
        let primitive = h("primitive");
        let exception = h("exception");
        let graph = h("graph");
        let map = h("extractor-map");
        let pair = UnorderedActionPair {
            first: h("action-a").min(h("action-b")),
            second: h("action-a").max(h("action-b")),
        };
        CompleteNumericalRealization {
            reference_candidate: reference,
            realized_candidate: realized,
            representations: vec![RepresentationAssignment {
                object,
                code_set: h("code-set"),
                decoded_value_set: h("value-set"),
                encoder: h("encoder"),
                decoder: h("decoder"),
                valid_parameter_range: h("parameter-range"),
                parameters: vec![h("scale")],
            }],
            conversions: vec![ConversionRule {
                conversion,
                source_type: h("source-type"),
                destination_type: h("destination-type"),
                rounding_mode: h("rounding"),
                deterministic_tie_rule: h("tie"),
                clipping_rule: h("clipping"),
            }],
            primitives: vec![PrimitiveNumericalRule {
                primitive,
                operand_types: vec![h("operand-type")],
                result_types: vec![h("result-type")],
                accumulator_type: h("accumulator-type"),
                fused_operation_semantics: h("no-fusion"),
            }],
            exceptions: vec![ExceptionalBehavior {
                scope: exception,
                overflow: h("overflow"),
                underflow: h("underflow"),
                subnormal: h("subnormal"),
                infinity: h("infinity"),
                nan: h("nan"),
                saturation: h("saturation"),
                trap: h("trap"),
            }],
            evaluation: EvaluationPlan {
                augmented_action_graph: graph,
                fusion_and_decomposition: h("fusion"),
                deterministic_evaluation_order: h("evaluation-order"),
                unordered_pairs: vec![pair],
                commutation_evidence: vec![CommutationEvidence {
                    pair,
                    proof_artifact: h("commutation-proof"),
                }],
                unordered_pair_coverage_proof: h("unordered-pair-coverage"),
            },
            packing: vec![PackingAssignment {
                object,
                block_partition: h("blocks"),
                code_order: h("code-order"),
                metadata_layout: h("metadata-layout"),
                index_layout: h("index-layout"),
                padding_rule: h("padding"),
                alignment_rule: h("alignment"),
                access_map: map,
                boundary_event_map: h("boundary-events"),
            }],
            required_lookups: vec![
                NumericalLookup {
                    field: RealizationField::Representation,
                    subject: object,
                },
                NumericalLookup {
                    field: RealizationField::Conversion,
                    subject: conversion,
                },
                NumericalLookup {
                    field: RealizationField::Primitive,
                    subject: primitive,
                },
                NumericalLookup {
                    field: RealizationField::Exception,
                    subject: exception,
                },
                NumericalLookup {
                    field: RealizationField::Evaluation,
                    subject: graph,
                },
                NumericalLookup {
                    field: RealizationField::Packing,
                    subject: object,
                },
            ],
            required_lookup_coverage_proof: h("required-lookup-coverage"),
            required_extractor_maps: vec![map],
            extractor_totality: vec![ExtractorMapTotality {
                map,
                finite_domain: h("finite-domain"),
                proof_artifact: h("totality-proof"),
            }],
            extractor_map_coverage_proof: h("extractor-map-coverage"),
        }
    }

    fn dossier(
        bound: Rational,
        tolerance: Rational,
        status: NumericalCertificateStatus,
    ) -> (
        KernelDemandExtraction,
        KernelDemandExtraction,
        CompleteNumericalRealization,
        NumericalCertificate,
    ) {
        let reference = ritl_kernel_demand::affine_kernel_record(2, 2).expect("fixture");
        let mut rebuilt = reference.clone();
        rebuilt.certified_candidate = h("realized-candidate");
        let realization =
            complete_realization(reference.certified_candidate, rebuilt.certified_candidate);
        let realization_audit = audit_numerical_realization(&realization);
        rebuilt.record.numerical_contract = realization_audit.realization_fingerprint;
        let reference_audit = audit_kernel_demand_record(&reference).expect("valid reference");
        let rebuilt_audit = audit_kernel_demand_record(&rebuilt).expect("valid rebuild");
        let changed_fields = BTreeSet::from([RealizationField::Representation]);
        let extractor_dependencies = [
            Chapter6Coordinate::PrimitiveDemand,
            Chapter6Coordinate::RawAllocations,
            Chapter6Coordinate::BoundaryPayloads,
            Chapter6Coordinate::RequiredModes,
            Chapter6Coordinate::NumericalContract,
            Chapter6Coordinate::QuantitativeCertificates,
        ]
        .into_iter()
        .map(|coordinate| RebuildDependency {
            field: RealizationField::Representation,
            coordinate,
        })
        .collect::<BTreeSet<_>>();
        let required = required_rebuild_closure(&changed_fields, &extractor_dependencies);
        let rebuilt_coordinates = required
            .iter()
            .copied()
            .map(|coordinate| (coordinate, h(&format!("rebuild-{coordinate:?}"))))
            .collect();
        let retained_coordinates = CHAPTER_6_COORDINATES
            .iter()
            .copied()
            .filter(|coordinate| !required.contains(coordinate))
            .map(|coordinate| (coordinate, h(&format!("retain-{coordinate:?}"))))
            .collect();
        let reachable = h("reachable");
        let inequality = |name: &str| InequalityEvidence {
            statement: h(&format!("{name}-statement")),
            reachable_set: reachable,
            hypotheses: vec![h(&format!("{name}-hypothesis"))],
            proof_artifact: h(&format!("{name}-proof")),
        };
        let certificate = NumericalCertificate {
            realization: realization_audit.realization_fingerprint,
            domain: DomainCertificate {
                input_domain: h("input-domain"),
                reachable_sets: vec![reachable],
                reachability_coverage_proof: h("reachability-proof"),
                termination_proof: h("termination-proof"),
                no_undefined_observation_proof: h("safety-proof"),
            },
            codec: vec![h("codec-proof")],
            arithmetic: vec![h("arithmetic-proof")],
            exception_obligations: vec![h("exception-proof")],
            local_error: vec![inequality("local")],
            sensitivity: vec![inequality("sensitivity")],
            observation_contract: h("observation-contract"),
            observation_metric: h("linfinity"),
            observation_error_upper_bound: bound,
            observation_error_proof: h("observation-error-proof"),
            tolerance,
            rebuild: RebuildCertificate {
                reference_record: reference_audit.record_fingerprint,
                rebuilt_record: rebuilt_audit.record_fingerprint,
                changed_fields,
                extractor_dependencies,
                dependency_coverage_proof: h("dependency-coverage-proof"),
                rebuilt_coordinates,
                retained_coordinates,
            },
            status,
            provenance: vec![h("book-r2.6"), h("proof-provenance")],
            rejection_witness: None,
        };
        (reference, rebuilt, realization, certificate)
    }

    #[test]
    fn complete_realization_has_six_single_valued_fields() {
        let realization = complete_realization(h("reference"), h("realized"));
        let audit = audit_numerical_realization(&realization);
        assert!(audit.complete, "{:?}", audit.issues);
        assert_eq!(audit.required_lookup_count, 6);
        assert_eq!(audit.commuting_pair_count, 1);
        assert_eq!(audit.total_extractor_map_count, 1);
    }

    #[test]
    fn missing_tie_rule_makes_realization_incomplete() {
        let mut realization = complete_realization(h("reference"), h("realized"));
        realization.conversions[0].deterministic_tie_rule = Digest::ZERO;
        let audit = audit_numerical_realization(&realization);
        assert!(!audit.complete);
        assert!(audit
            .issues
            .contains(&RealizationIssue::MissingArtifact("conversion")));
    }

    #[test]
    fn changed_representation_rebuilds_book_mandatory_coordinates() {
        let dependencies = [
            Chapter6Coordinate::NumericalContract,
            Chapter6Coordinate::PrimitiveDemand,
            Chapter6Coordinate::RawAllocations,
            Chapter6Coordinate::BoundaryPayloads,
            Chapter6Coordinate::RequiredModes,
        ]
        .into_iter()
        .map(|coordinate| RebuildDependency {
            field: RealizationField::Representation,
            coordinate,
        })
        .collect();
        let closure = required_rebuild_closure(
            &BTreeSet::from([RealizationField::Representation]),
            &dependencies,
        );
        for coordinate in [
            Chapter6Coordinate::NumericalContract,
            Chapter6Coordinate::PrimitiveDemand,
            Chapter6Coordinate::RawAllocations,
            Chapter6Coordinate::BoundaryPayloads,
            Chapter6Coordinate::RequiredModes,
        ] {
            assert!(closure.contains(&coordinate));
        }
        assert!(!closure.contains(&Chapter6Coordinate::BoundaryEvents));
    }

    #[test]
    fn one_sixth_bound_is_certified_under_one_fifth_budget() {
        let (reference, rebuilt, realization, certificate) = dossier(
            Rational::new(1, 6).unwrap(),
            Rational::new(1, 5).unwrap(),
            NumericalCertificateStatus::Certified,
        );
        let audit = audit_numerical_admission(&reference, &rebuilt, &realization, &certificate)
            .expect("Example 7.11-style dossier certifies");
        assert_eq!(audit.status, NumericalCertificateStatus::Certified);
        assert!(audit.open_obligations.is_empty());
    }

    #[test]
    fn loose_upper_bound_above_budget_is_open_not_rejected() {
        let (reference, rebuilt, realization, certificate) = dossier(
            Rational::new(1, 4).unwrap(),
            Rational::new(1, 5).unwrap(),
            NumericalCertificateStatus::Open,
        );
        let audit = audit_numerical_admission(&reference, &rebuilt, &realization, &certificate)
            .expect("loose bound is a valid open dossier");
        assert_eq!(audit.status, NumericalCertificateStatus::Open);
    }

    #[test]
    fn actual_error_lower_bound_above_budget_rejects() {
        let (reference, rebuilt, realization, mut certificate) = dossier(
            Rational::new(1, 4).unwrap(),
            Rational::new(1, 5).unwrap(),
            NumericalCertificateStatus::Rejected,
        );
        certificate.rejection_witness = Some(
            NumericalRejectionWitness::ObservationErrorExceedsTolerance {
                proved_lower_bound: Rational::new(1, 4).unwrap(),
                proof_artifact: h("actual-violation-proof"),
            },
        );
        let audit = audit_numerical_admission(&reference, &rebuilt, &realization, &certificate)
            .expect("actual violation rejects");
        assert_eq!(audit.status, NumericalCertificateStatus::Rejected);
    }

    #[test]
    fn stale_retained_coordinate_keeps_dossier_open() {
        let (reference, mut rebuilt, realization, mut certificate) = dossier(
            Rational::new(1, 6).unwrap(),
            Rational::new(1, 5).unwrap(),
            NumericalCertificateStatus::Open,
        );
        rebuilt.record.materialization = h("stale-changed-materialization");
        certificate.rebuild.rebuilt_record = audit_kernel_demand_record(&rebuilt)
            .expect("valid modified record")
            .record_fingerprint;
        let audit = audit_numerical_admission(&reference, &rebuilt, &realization, &certificate)
            .expect("incorrect retention is open without a rejection witness");
        assert_eq!(audit.status, NumericalCertificateStatus::Open);
        assert!(audit
            .open_obligations
            .iter()
            .any(|item| item.contains("Materialization")));
    }

    #[test]
    fn dependency_manifest_needs_a_coverage_proof() {
        let (reference, rebuilt, realization, mut certificate) = dossier(
            Rational::new(1, 6).unwrap(),
            Rational::new(1, 5).unwrap(),
            NumericalCertificateStatus::Open,
        );
        certificate.rebuild.dependency_coverage_proof = Digest::ZERO;
        let audit = audit_numerical_admission(&reference, &rebuilt, &realization, &certificate)
            .expect("an uncovered dependency manifest remains open");
        assert_eq!(audit.status, NumericalCertificateStatus::Open);
        assert!(audit
            .open_obligations
            .iter()
            .any(|item| item.contains("dependency manifest")));
    }
}
