#![forbid(unsafe_code)]
#![allow(
    clippy::large_enum_variant,
    clippy::manual_let_else,
    clippy::manual_pattern_char_comparison,
    clippy::match_same_arms,
    clippy::match_wildcard_for_single_variants,
    clippy::too_many_lines
)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::path::Path;

use ritl_analysis::{
    check_safety, structural_frontier, ProofStatus, SafetyCertificate, SafetyCounterexample,
};
pub use ritl_analysis::{EvidenceSource, MathematicalStatus};
use ritl_execution::{
    execution_graph_hash, Action, ExecutionGraph, ExecutionProgram, RegisteredExecutionRule,
};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{
    ActionId, ActionSummaryHir, CanonicalAttr, CertifyHir, CertifyId, DiscrepancyId, DomainId,
    ExecValueId, ExecutionModuleId, HirAttrValue, ParameterSetId, ProofMethodHir,
    ResolvedDiscrepancySpec, ResolvedDomainSpec, ResolvedProgram, SafetyMethodHir,
    SemanticModuleId, SemanticOpId, SemanticValueId,
};
use ritl_params::{empty_parameter_manifest, verify_parameter_set, VerifiedParameterSet};
use ritl_semantics::{
    numerical_contract_hash, semantic_graph_hash, SemanticGraph, SemanticOp, SemanticProgram,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectConstructionCertificate {
    pub construction_rule: String,
    pub action_to_semantic: Vec<(ActionId, SemanticOpId)>,
    pub execution_to_semantic_values: Vec<(ExecValueId, SemanticValueId)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckedActionSummary {
    Direct {
        action: ActionId,
        op: SemanticOpId,
    },
    OperationalStutter {
        action: ActionId,
    },
    FusedAddConstScale {
        action: ActionId,
        add: SemanticOpId,
        scale: SemanticOpId,
    },
    FusedConv2dRelu {
        action: ActionId,
        convolution: SemanticOpId,
        relu: SemanticOpId,
    },
    TileAddPartial {
        action: ActionId,
        op: SemanticOpId,
        index: u64,
        count: u64,
        output: ExecValueId,
    },
    TileAddFinalize {
        action: ActionId,
        op: SemanticOpId,
        count: u64,
        partials: Vec<ExecValueId>,
        output: ExecValueId,
    },
    RematerializedReference {
        action: ActionId,
        op: SemanticOpId,
        output: ExecValueId,
    },
}

impl CheckedActionSummary {
    #[must_use]
    pub fn action(&self) -> ActionId {
        match self {
            Self::Direct { action, .. }
            | Self::OperationalStutter { action }
            | Self::FusedAddConstScale { action, .. }
            | Self::FusedConv2dRelu { action, .. }
            | Self::TileAddPartial { action, .. }
            | Self::TileAddFinalize { action, .. }
            | Self::RematerializedReference { action, .. } => *action,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeakSimulationCertificate {
    pub construction_rule: String,
    pub explored_product_states: usize,
    pub checked_weak_transitions: usize,
    pub checked_action_summaries: Vec<CheckedActionSummary>,
    pub terminal_decoder_relations: Vec<(ExecValueId, SemanticValueId)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExactProofCertificate {
    DirectConstruction(DirectConstructionCertificate),
    WeakSimulation(WeakSimulationCertificate),
}

impl ExactProofCertificate {
    #[must_use]
    pub fn construction_rule(&self) -> &str {
        match self {
            Self::DirectConstruction(certificate) => &certificate.construction_rule,
            Self::WeakSimulation(certificate) => &certificate.construction_rule,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactRefinementCertificate {
    pub claim: CertifyId,
    pub target: SemanticModuleId,
    pub execution: ExecutionModuleId,
    pub parameter_set: Option<ParameterSetId>,
    pub domain: DomainId,
    pub discrepancy: DiscrepancyId,
    pub epsilon: String,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
    pub semantic_graph_hash: Digest,
    pub reference_contract_hash: Digest,
    pub parameter_manifest_hash: Digest,
    pub execution_hash: Digest,
    pub domain_hash: Digest,
    pub discrepancy_hash: Digest,
    pub target_fingerprint: Digest,
    pub candidate_fingerprint: Digest,
    pub claim_fingerprint: Digest,
    pub certificate_id: Digest,
    pub safety: SafetyCertificate,
    pub proof: ExactProofCertificate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefinementOpenReason {
    ExternalSafetyMethodNotImplemented,
    UnsupportedProofMethod,
    DomainIsNotAllInputs,
    DiscrepancyIsNotExact,
    NonZeroTolerance,
    ParameterSetNotDeclared {
        parameter_count: usize,
    },
    ParameterSetNotVerified {
        parameter_set: ParameterSetId,
    },
    VerifiedParameterSetMismatch,
    ExecutionActionCountDiffersFromSemanticOpCount,
    ActionNeedsSingleSemanticProvenance {
        action: ActionId,
    },
    SemanticOpRealizedMoreThanOnce {
        op: SemanticOpId,
    },
    SemanticOpNotRealized {
        op: SemanticOpId,
    },
    ActionSemanticsNotCertifiedExact {
        action: ActionId,
    },
    EncoderSemanticsNotCertifiedExact {
        value: ExecValueId,
    },
    DecoderSemanticsNotCertifiedExact {
        value: ExecValueId,
    },
    ActionIntrinsicMismatch {
        action: ActionId,
        op: SemanticOpId,
    },
    ActionAttributesMismatch {
        action: ActionId,
        op: SemanticOpId,
    },
    ActionArityMismatch {
        action: ActionId,
        op: SemanticOpId,
    },
    ExecutionInputHasNoSemanticRepresentation {
        value: ExecValueId,
        action: ActionId,
    },
    ExecutionInputRepresentsWrongSemanticValue {
        value: ExecValueId,
        expected: SemanticValueId,
        found: SemanticValueId,
        action: ActionId,
    },
    ConflictingExecutionValueRepresentation {
        value: ExecValueId,
        previous: SemanticValueId,
        next: SemanticValueId,
    },
    SemanticSourceNotEncoded {
        value: SemanticValueId,
    },
    DecoderRepresentationMismatch {
        value: ExecValueId,
        expected: SemanticValueId,
        found: Option<SemanticValueId>,
    },
    SemanticObservationNotDecoded {
        value: SemanticValueId,
    },
    SemanticObservationDecodedMoreThanOnce {
        value: SemanticValueId,
    },
    ActionSummaryRequired {
        action: ActionId,
    },
    UnknownSummaryRule {
        action: ActionId,
        rule: String,
    },
    ActionSummaryRuleMismatch {
        action: ActionId,
        registered: RegisteredExecutionRule,
    },
    SummaryOpCountMismatch {
        action: ActionId,
        expected: usize,
        found: usize,
    },
    SemanticOpAlreadySimulated {
        action: ActionId,
        op: SemanticOpId,
    },
    RematerializedOpNotAvailable {
        action: ActionId,
        op: SemanticOpId,
    },
    SemanticOpNotEnabled {
        action: ActionId,
        op: SemanticOpId,
    },
    EffectfulOperationalStutter {
        action: ActionId,
    },
    FusedSemanticPatternMismatch {
        action: ActionId,
        add: SemanticOpId,
        scale: SemanticOpId,
    },
    FusedIntermediateMismatch {
        action: ActionId,
        add: SemanticOpId,
        scale: SemanticOpId,
    },
    FusedBoundaryMismatch {
        action: ActionId,
    },
    FusedAttributesMismatch {
        action: ActionId,
    },
    FusedConvReluPatternMismatch {
        action: ActionId,
        convolution: SemanticOpId,
        relu: SemanticOpId,
    },
    FusedConvReluIntermediateMismatch {
        action: ActionId,
        convolution: SemanticOpId,
        relu: SemanticOpId,
    },
    FusedConvReluBoundaryMismatch {
        action: ActionId,
    },
    FusedConvReluAttributesMismatch {
        action: ActionId,
    },
    SummaryCallAttributesMismatch {
        action: ActionId,
        rule: String,
    },
    InvalidTileSummaryAttributes {
        action: ActionId,
        rule: String,
    },
    TileSemanticPatternMismatch {
        action: ActionId,
        op: SemanticOpId,
    },
    TileBoundaryMismatch {
        action: ActionId,
    },
    AuxiliaryOutputConflict {
        action: ActionId,
        value: ExecValueId,
    },
    TilePartialMismatch {
        action: ActionId,
        value: ExecValueId,
        op: SemanticOpId,
        index: u64,
        count: u64,
    },
    SemanticOpNotSimulatedAtTerminal {
        op: SemanticOpId,
    },
}

impl fmt::Display for RefinementOpenReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExternalSafetyMethodNotImplemented => {
                write!(f, "external safety methods are not implemented by the Core 0.1 proof engine")
            }
            Self::UnsupportedProofMethod => write!(
                f,
                "the selected semantic proof method is not implemented by the Core 0.1 proof engine"
            ),
            Self::DomainIsNotAllInputs => write!(f, "direct construction currently certifies only the `all` input domain"),
            Self::DiscrepancyIsNotExact => write!(f, "direct construction currently certifies only the exact discrepancy"),
            Self::NonZeroTolerance => write!(f, "the exact construction checker requires tolerance exactly equal to zero"),
            Self::ParameterSetNotDeclared { parameter_count } => write!(
                f,
                "the semantic target has {parameter_count} parameter value(s), but the certification claim does not select a parameter set"
            ),
            Self::ParameterSetNotVerified { parameter_set } => write!(
                f,
                "parameter set {parameter_set:?} has not been verified against its external artifacts"
            ),
            Self::VerifiedParameterSetMismatch => write!(
                f,
                "the verified parameter set does not match the set selected by the certification claim"
            ),
            Self::ExecutionActionCountDiffersFromSemanticOpCount => write!(
                f,
                "the direct construction rule requires one execution action per semantic operator"
            ),
            Self::ActionNeedsSingleSemanticProvenance { action } => write!(
                f,
                "action {action:?} does not have exactly one semantic provenance occurrence"
            ),
            Self::SemanticOpRealizedMoreThanOnce { op } => write!(f, "semantic operator {op:?} is realized by more than one action"),
            Self::SemanticOpNotRealized { op } => write!(f, "semantic operator {op:?} has no direct realizing action"),
            Self::ActionSemanticsNotCertifiedExact { action } => write!(
                f,
                "action {action:?} has no trusted exact-reference semantics evidence"
            ),
            Self::EncoderSemanticsNotCertifiedExact { value } => write!(
                f,
                "encoder for execution value {value:?} has no trusted exact-adapter evidence"
            ),
            Self::DecoderSemanticsNotCertifiedExact { value } => write!(
                f,
                "decoder for execution value {value:?} has no trusted exact-adapter evidence"
            ),
            Self::ActionIntrinsicMismatch { action, op } => write!(
                f,
                "action {action:?} and semantic operator {op:?} use different intrinsics"
            ),
            Self::ActionAttributesMismatch { action, op } => write!(
                f,
                "action {action:?} and semantic operator {op:?} use different attributes"
            ),
            Self::ActionArityMismatch { action, op } => write!(
                f,
                "action {action:?} and semantic operator {op:?} have incompatible ordered arity"
            ),
            Self::ExecutionInputHasNoSemanticRepresentation { value, action } => write!(
                f,
                "execution value {value:?} used by action {action:?} has no established semantic representation"
            ),
            Self::ExecutionInputRepresentsWrongSemanticValue {
                value,
                expected,
                found,
                action,
            } => write!(
                f,
                "execution value {value:?} used by action {action:?} represents {found:?}, expected {expected:?}"
            ),
            Self::ConflictingExecutionValueRepresentation {
                value,
                previous,
                next,
            } => write!(
                f,
                "execution value {value:?} would represent both {previous:?} and {next:?}"
            ),
            Self::SemanticSourceNotEncoded { value } => write!(f, "semantic source {value:?} has no exact encoder representation"),
            Self::DecoderRepresentationMismatch {
                value,
                expected,
                found,
            } => write!(
                f,
                "decoder execution value {value:?} represents {found:?}, expected observation {expected:?}"
            ),
            Self::SemanticObservationNotDecoded { value } => write!(f, "semantic observation {value:?} is not decoded"),
            Self::SemanticObservationDecodedMoreThanOnce { value } => write!(
                f,
                "semantic observation {value:?} is decoded more than once"
            ),
            Self::ActionSummaryRequired { action } => write!(
                f,
                "action {action:?} has no semantic summary in a weak-simulation proof"
            ),
            Self::UnknownSummaryRule { action, rule } => write!(
                f,
                "action {action:?} selects unknown semantic-summary rule `{rule}`"
            ),
            Self::ActionSummaryRuleMismatch { action, registered } => write!(
                f,
                "action {action:?} summary is incompatible with registered execution rule {registered:?}"
            ),
            Self::SummaryOpCountMismatch {
                action,
                expected,
                found,
            } => write!(
                f,
                "action {action:?} summary contains {found} semantic occurrence(s), expected {expected}"
            ),
            Self::SemanticOpAlreadySimulated { action, op } => write!(
                f,
                "action {action:?} attempts to simulate semantic operator {op:?} more than once"
            ),
            Self::RematerializedOpNotAvailable { action, op } => write!(
                f,
                "action {action:?} rematerializes semantic operator {op:?} before its reference result exists"
            ),
            Self::SemanticOpNotEnabled { action, op } => write!(
                f,
                "semantic operator {op:?} summarized by action {action:?} is not enabled"
            ),
            Self::EffectfulOperationalStutter { action } => write!(
                f,
                "operational stutter action {action:?} has execution-value effects"
            ),
            Self::FusedSemanticPatternMismatch { action, add, scale } => write!(
                f,
                "fused action {action:?} summary ({add:?}, {scale:?}) is not an add_const/scale fragment"
            ),
            Self::FusedIntermediateMismatch { action, add, scale } => write!(
                f,
                "fused action {action:?} scale {scale:?} does not consume the output of add_const {add:?}"
            ),
            Self::FusedBoundaryMismatch { action } => write!(
                f,
                "fused action {action:?} has incompatible ordered boundary inputs or outputs"
            ),
            Self::FusedAttributesMismatch { action } => write!(
                f,
                "fused action {action:?} attributes do not match the summarized add_const and scale attributes"
            ),
            Self::FusedConvReluPatternMismatch {
                action,
                convolution,
                relu,
            } => write!(
                f,
                "fused action {action:?} summary ({convolution:?}, {relu:?}) is not a conv2d/relu fragment"
            ),
            Self::FusedConvReluIntermediateMismatch {
                action,
                convolution,
                relu,
            } => write!(
                f,
                "fused action {action:?} relu {relu:?} does not consume convolution {convolution:?}"
            ),
            Self::FusedConvReluBoundaryMismatch { action } => write!(
                f,
                "fused conv2d/relu action {action:?} has incompatible ordered boundary inputs or outputs"
            ),
            Self::FusedConvReluAttributesMismatch { action } => write!(
                f,
                "fused conv2d/relu action {action:?} attributes do not match the convolution"
            ),
            Self::SummaryCallAttributesMismatch { action, rule } => write!(
                f,
                "action {action:?} call attributes do not match summary rule `{rule}` attributes"
            ),
            Self::InvalidTileSummaryAttributes { action, rule } => write!(
                f,
                "action {action:?} has invalid attributes for tile summary rule `{rule}`"
            ),
            Self::TileSemanticPatternMismatch { action, op } => write!(
                f,
                "tile action {action:?} must summarize one binary semantic add, found {op:?}"
            ),
            Self::TileBoundaryMismatch { action } => write!(
                f,
                "tile action {action:?} has incompatible ordered boundary inputs or outputs"
            ),
            Self::AuxiliaryOutputConflict { action, value } => write!(
                f,
                "action {action:?} cannot establish a fresh auxiliary invariant for execution value {value:?}"
            ),
            Self::TilePartialMismatch {
                action,
                value,
                op,
                index,
                count,
            } => write!(
                f,
                "finalize action {action:?} input {value:?} is not certified as tile {index}/{count} for semantic add {op:?}"
            ),
            Self::SemanticOpNotSimulatedAtTerminal { op } => write!(
                f,
                "terminal execution state leaves semantic operator {op:?} unsimulated"
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefinementOpen {
    pub claim: CertifyId,
    pub reason: RefinementOpenReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CertificationResult {
    Proved(ExactRefinementCertificate),
    DisprovedWithSafetyCounterexample(SafetyCounterexample),
    Open(RefinementOpen),
    IllFormed(String),
}

#[must_use]
pub fn check_certification(
    hir: &ResolvedProgram,
    semantics: &SemanticProgram,
    executions: &ExecutionProgram,
    claim: &CertifyHir,
) -> CertificationResult {
    check_certification_with_parameters(hir, semantics, executions, None, claim)
}

#[must_use]
pub fn check_certification_with_parameters(
    hir: &ResolvedProgram,
    semantics: &SemanticProgram,
    executions: &ExecutionProgram,
    verified_parameters: Option<&VerifiedParameterSet>,
    claim: &CertifyHir,
) -> CertificationResult {
    let target = match semantics.graph(claim.target) {
        Some(graph) => graph,
        None => {
            return CertificationResult::IllFormed(
                "certification target Semantic IR is missing".to_owned(),
            )
        }
    };
    let execution = match executions.graph(claim.execution) {
        Some(graph) => graph,
        None => {
            return CertificationResult::IllFormed(
                "certification Execution IR is missing".to_owned(),
            )
        }
    };

    if execution.target != target.id {
        return CertificationResult::IllFormed(
            "certification execution and semantic target do not refer to the same module"
                .to_owned(),
        );
    }

    match &claim.safety {
        SafetyMethodHir::SlotAnalysis => {}
        SafetyMethodHir::External(_) => {
            return open(
                claim,
                RefinementOpenReason::ExternalSafetyMethodNotImplemented,
            );
        }
    }

    let safety = match check_safety(execution) {
        ProofStatus::Proved(certificate) => certificate,
        ProofStatus::DisprovedWithCounterexample(witness) => {
            return CertificationResult::DisprovedWithSafetyCounterexample(witness);
        }
        ProofStatus::Open => {
            return CertificationResult::Open(RefinementOpen {
                claim: claim.id,
                reason: RefinementOpenReason::UnsupportedProofMethod,
            });
        }
        ProofStatus::IllFormed => {
            return CertificationResult::IllFormed(
                "slot safety received an ill-formed execution".to_owned(),
            );
        }
    };

    let construction_rule = match &claim.semantics {
        ProofMethodHir::Construction(name) => name.clone(),
        ProofMethodHir::TranslationValidation(_)
        | ProofMethodHir::NumericalBound(_)
        | ProofMethodHir::External(_) => {
            return open(claim, RefinementOpenReason::UnsupportedProofMethod);
        }
    };

    let domain = match hir.domains.iter().find(|domain| domain.id == claim.domain) {
        Some(domain) => domain,
        None => {
            return CertificationResult::IllFormed("certification domain is missing".to_owned())
        }
    };
    if !matches!(&domain.spec, ResolvedDomainSpec::All) {
        return open(claim, RefinementOpenReason::DomainIsNotAllInputs);
    }

    let discrepancy = match hir
        .discrepancies
        .iter()
        .find(|discrepancy| discrepancy.id == claim.discrepancy)
    {
        Some(discrepancy) => discrepancy,
        None => {
            return CertificationResult::IllFormed(
                "certification discrepancy is missing".to_owned(),
            )
        }
    };
    if !matches!(&discrepancy.spec, ResolvedDiscrepancySpec::Exact) {
        return open(claim, RefinementOpenReason::DiscrepancyIsNotExact);
    }
    if !decimal_literal_is_zero(&claim.tolerance) {
        return open(claim, RefinementOpenReason::NonZeroTolerance);
    }

    let parameter_manifest_hash = if target.parameters.is_empty() {
        if let Some(verified) = verified_parameters {
            if claim.parameters != Some(verified.id) || verified.target != target.id {
                return open(claim, RefinementOpenReason::VerifiedParameterSetMismatch);
            }
            verified.manifest_hash
        } else {
            empty_parameter_manifest(target.id)
        }
    } else {
        let Some(parameter_set) = claim.parameters else {
            return open(
                claim,
                RefinementOpenReason::ParameterSetNotDeclared {
                    parameter_count: target.parameters.len(),
                },
            );
        };
        let Some(verified) = verified_parameters else {
            return open(
                claim,
                RefinementOpenReason::ParameterSetNotVerified { parameter_set },
            );
        };
        if verified.id != parameter_set || verified.target != target.id {
            return open(claim, RefinementOpenReason::VerifiedParameterSetMismatch);
        }
        verified.manifest_hash
    };

    let proof = if execution
        .actions
        .iter()
        .all(|action| action.summary.is_none())
    {
        match check_direct_construction(target, execution, construction_rule) {
            Ok(certificate) => ExactProofCertificate::DirectConstruction(certificate),
            Err(reason) => return open(claim, reason),
        }
    } else {
        match check_weak_simulation(target, execution, construction_rule) {
            Ok(certificate) => ExactProofCertificate::WeakSimulation(certificate),
            Err(reason) => return open(claim, reason),
        }
    };

    let reference_contract = match hir
        .numerics
        .iter()
        .find(|contract| contract.id == target.contract)
    {
        Some(contract) => contract,
        None => {
            return CertificationResult::IllFormed(
                "reference numerical contract is missing".to_owned(),
            )
        }
    };
    let semantic_graph_hash = semantic_graph_hash(target);
    let reference_contract_hash = numerical_contract_hash(reference_contract);
    let execution_hash = execution_graph_hash(execution);
    let domain_hash = hash_domain(domain);
    let discrepancy_hash = hash_discrepancy(discrepancy);
    let target_fingerprint = hash_target(
        semantic_graph_hash,
        reference_contract_hash,
        parameter_manifest_hash,
    );
    let candidate_fingerprint = hash_candidate(execution_hash, target_fingerprint);
    let claim_fingerprint = hash_claim(
        target_fingerprint,
        candidate_fingerprint,
        domain_hash,
        discrepancy_hash,
        "0",
    );
    let certificate_id = hash_certificate(claim_fingerprint, &proof);

    CertificationResult::Proved(ExactRefinementCertificate {
        claim: claim.id,
        target: target.id,
        execution: execution.id,
        parameter_set: claim.parameters,
        domain: claim.domain,
        discrepancy: claim.discrepancy,
        epsilon: claim.tolerance.clone(),
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
        semantic_graph_hash,
        reference_contract_hash,
        parameter_manifest_hash,
        execution_hash,
        domain_hash,
        discrepancy_hash,
        target_fingerprint,
        candidate_fingerprint,
        claim_fingerprint,
        certificate_id,
        safety,
        proof,
    })
}

#[must_use]
pub fn check_all_certifications(
    hir: &ResolvedProgram,
    semantics: &SemanticProgram,
    executions: &ExecutionProgram,
) -> Vec<(String, CertificationResult)> {
    hir.certifications
        .iter()
        .map(|claim| {
            (
                claim.name.clone(),
                check_certification(hir, semantics, executions, claim),
            )
        })
        .collect()
}

#[must_use]
pub fn check_all_certifications_with_artifacts(
    hir: &ResolvedProgram,
    semantics: &SemanticProgram,
    executions: &ExecutionProgram,
    base_dir: &Path,
) -> Vec<(String, CertificationResult)> {
    hir.certifications
        .iter()
        .map(|claim| {
            let verified = match claim.parameters {
                Some(parameter_set) => {
                    match verify_parameter_set(hir, semantics, parameter_set, base_dir) {
                        Ok(set) => Some(set),
                        Err(error) => {
                            return (
                                claim.name.clone(),
                                CertificationResult::IllFormed(error.to_string()),
                            );
                        }
                    }
                }
                None => None,
            };
            (
                claim.name.clone(),
                check_certification_with_parameters(
                    hir,
                    semantics,
                    executions,
                    verified.as_ref(),
                    claim,
                ),
            )
        })
        .collect()
}

fn hash_domain(domain: &ritl_hir::DomainHir) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.domain.v1");
    canonical.field_u64("target", u64::from(domain.target.0));
    match &domain.spec {
        ResolvedDomainSpec::All => canonical.field_str("kind", "all"),
        ResolvedDomainSpec::External(name) => {
            canonical.field_str("kind", "external");
            canonical.field_str("external_id", name);
        }
    }
    canonical.finish()
}

fn hash_discrepancy(discrepancy: &ritl_hir::DiscrepancyHir) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.discrepancy.v1");
    canonical.field_u64("target", u64::from(discrepancy.target.0));
    match &discrepancy.spec {
        ResolvedDiscrepancySpec::Exact => canonical.field_str("kind", "exact"),
        ResolvedDiscrepancySpec::External(name) => {
            canonical.field_str("kind", "external");
            canonical.field_str("external_id", name);
        }
    }
    let mut traits = discrepancy.traits.clone();
    traits.sort_by_key(|item| match item {
        ritl_hir::DiscrepancyTrait::Reflexive => 0u8,
        ritl_hir::DiscrepancyTrait::Separating => 1,
        ritl_hir::DiscrepancyTrait::Symmetric => 2,
        ritl_hir::DiscrepancyTrait::Triangle => 3,
    });
    canonical.field_u64("trait_count", traits.len() as u64);
    for item in traits {
        canonical.field_u64(
            "trait",
            match item {
                ritl_hir::DiscrepancyTrait::Reflexive => 0,
                ritl_hir::DiscrepancyTrait::Separating => 1,
                ritl_hir::DiscrepancyTrait::Symmetric => 2,
                ritl_hir::DiscrepancyTrait::Triangle => 3,
            },
        );
    }
    canonical.finish()
}

fn hash_target(semantic: Digest, contract: Digest, parameters: Digest) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.semantic-target.v1");
    canonical.field_digest("semantic_graph", semantic);
    canonical.field_digest("reference_contract", contract);
    canonical.field_digest("parameter_manifest", parameters);
    canonical.finish()
}

fn hash_candidate(execution: Digest, target: Digest) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.execution-candidate.v1");
    canonical.field_digest("execution", execution);
    canonical.field_digest("target", target);
    canonical.finish()
}

fn hash_claim(
    target: Digest,
    candidate: Digest,
    domain: Digest,
    discrepancy: Digest,
    epsilon: &str,
) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.refinement-claim.v1");
    canonical.field_digest("target", target);
    canonical.field_digest("candidate", candidate);
    canonical.field_digest("domain", domain);
    canonical.field_digest("discrepancy", discrepancy);
    canonical.field_str("epsilon", epsilon);
    canonical.finish()
}

fn hash_certificate(claim: Digest, proof: &ExactProofCertificate) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.exact-refinement-certificate.v2");
    canonical.field_digest("claim", claim);
    match proof {
        ExactProofCertificate::DirectConstruction(construction) => {
            hash_direct_construction(&mut canonical, construction);
        }
        ExactProofCertificate::WeakSimulation(simulation) => {
            canonical.field_str("proof_family", "weak-forward-simulation");
            canonical.field_str("construction_rule", &simulation.construction_rule);
            canonical.field_u64(
                "explored_product_states",
                simulation.explored_product_states as u64,
            );
            canonical.field_u64(
                "checked_weak_transitions",
                simulation.checked_weak_transitions as u64,
            );
            canonical.field_u64(
                "checked_summary_count",
                simulation.checked_action_summaries.len() as u64,
            );
            for summary in &simulation.checked_action_summaries {
                hash_checked_summary(&mut canonical, summary);
            }
            canonical.field_u64(
                "terminal_decoder_relation_count",
                simulation.terminal_decoder_relations.len() as u64,
            );
            for (execution, semantic) in &simulation.terminal_decoder_relations {
                canonical.field_u64("decoder_execution_value", u64::from(execution.0));
                canonical.field_u64("decoder_semantic_value", u64::from(semantic.0));
            }
        }
    }
    canonical.finish()
}

fn hash_direct_construction(
    canonical: &mut CanonicalBytes,
    construction: &DirectConstructionCertificate,
) {
    canonical.field_str("proof_family", "direct-construction");
    canonical.field_str("construction_rule", &construction.construction_rule);
    canonical.field_u64(
        "action_mapping_count",
        construction.action_to_semantic.len() as u64,
    );
    for (action, op) in &construction.action_to_semantic {
        canonical.field_u64("action", u64::from(action.0));
        canonical.field_u64("semantic_op", u64::from(op.0));
    }
    canonical.field_u64(
        "representation_mapping_count",
        construction.execution_to_semantic_values.len() as u64,
    );
    for (execution, semantic) in &construction.execution_to_semantic_values {
        canonical.field_u64("execution_value", u64::from(execution.0));
        canonical.field_u64("semantic_value", u64::from(semantic.0));
    }
}

fn hash_checked_summary(canonical: &mut CanonicalBytes, summary: &CheckedActionSummary) {
    match summary {
        CheckedActionSummary::Direct { action, op } => {
            canonical.field_u64("summary_kind", 0);
            canonical.field_u64("summary_action", u64::from(action.0));
            canonical.field_u64("summary_op", u64::from(op.0));
        }
        CheckedActionSummary::OperationalStutter { action } => {
            canonical.field_u64("summary_kind", 1);
            canonical.field_u64("summary_action", u64::from(action.0));
        }
        CheckedActionSummary::FusedAddConstScale { action, add, scale } => {
            canonical.field_u64("summary_kind", 2);
            canonical.field_u64("summary_action", u64::from(action.0));
            canonical.field_u64("summary_add", u64::from(add.0));
            canonical.field_u64("summary_scale", u64::from(scale.0));
        }
        CheckedActionSummary::FusedConv2dRelu {
            action,
            convolution,
            relu,
        } => {
            canonical.field_u64("summary_kind", 5);
            canonical.field_u64("summary_action", u64::from(action.0));
            canonical.field_u64("summary_convolution", u64::from(convolution.0));
            canonical.field_u64("summary_relu", u64::from(relu.0));
        }
        CheckedActionSummary::TileAddPartial {
            action,
            op,
            index,
            count,
            output,
        } => {
            canonical.field_u64("summary_kind", 3);
            canonical.field_u64("summary_action", u64::from(action.0));
            canonical.field_u64("summary_op", u64::from(op.0));
            canonical.field_u64("summary_index", *index);
            canonical.field_u64("summary_count", *count);
            canonical.field_u64("summary_output", u64::from(output.0));
        }
        CheckedActionSummary::TileAddFinalize {
            action,
            op,
            count,
            partials,
            output,
        } => {
            canonical.field_u64("summary_kind", 4);
            canonical.field_u64("summary_action", u64::from(action.0));
            canonical.field_u64("summary_op", u64::from(op.0));
            canonical.field_u64("summary_count", *count);
            canonical.field_u64("summary_partial_count", partials.len() as u64);
            for partial in partials {
                canonical.field_u64("summary_partial", u64::from(partial.0));
            }
            canonical.field_u64("summary_output", u64::from(output.0));
        }
        CheckedActionSummary::RematerializedReference { action, op, output } => {
            canonical.field_u64("summary_kind", 6);
            canonical.field_u64("summary_action", u64::from(action.0));
            canonical.field_u64("summary_op", u64::from(op.0));
            canonical.field_u64("summary_output", u64::from(output.0));
        }
    }
}

fn open(claim: &CertifyHir, reason: RefinementOpenReason) -> CertificationResult {
    CertificationResult::Open(RefinementOpen {
        claim: claim.id,
        reason,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum AuxiliaryInvariant {
    TileAddPartial {
        op: SemanticOpId,
        index: u64,
        count: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ProductState {
    completed_execution: Vec<bool>,
    slot_tags: Vec<Option<ExecValueId>>,
    completed_semantic: Vec<bool>,
    representations: Vec<Option<SemanticValueId>>,
    auxiliary: Vec<Option<AuxiliaryInvariant>>,
}

/// Checks the public weak-forward-simulation boundary for an already built
/// execution candidate.
///
/// # Errors
///
/// Returns the precise open refinement reason when safety, registered action
/// summaries, representation relations, or terminal decoding cannot close the
/// simulation proof.
pub fn check_weak_forward_simulation(
    target: &SemanticGraph,
    execution: &ExecutionGraph,
    construction_rule: &str,
) -> Result<WeakSimulationCertificate, RefinementOpenReason> {
    check_weak_simulation(target, execution, construction_rule.to_owned())
}

fn check_weak_simulation(
    target: &SemanticGraph,
    execution: &ExecutionGraph,
    construction_rule: String,
) -> Result<WeakSimulationCertificate, RefinementOpenReason> {
    let mut initial = ProductState {
        completed_execution: vec![false; execution.actions.len()],
        slot_tags: execution.initial_tags.clone(),
        completed_semantic: vec![false; target.ops.len()],
        representations: vec![None; execution.exec_values.len()],
        auxiliary: vec![None; execution.exec_values.len()],
    };

    for binding in &execution.encoder {
        if binding.exact_adapter.is_none() {
            return Err(RefinementOpenReason::EncoderSemanticsNotCertifiedExact {
                value: binding.exec_value,
            });
        }
        bind_product_representation(
            &mut initial,
            binding.exec_value,
            binding.semantic_value,
            None,
        )?;
    }

    let represented_sources: HashSet<_> =
        initial.representations.iter().flatten().copied().collect();
    for source in target.inputs.iter().chain(target.parameters.iter()) {
        if !represented_sources.contains(source) {
            return Err(RefinementOpenReason::SemanticSourceNotEncoded { value: *source });
        }
    }

    let mut queue = VecDeque::new();
    queue.push_back(initial.clone());
    let mut visited = HashSet::new();
    visited.insert(initial);
    let mut checked_weak_transitions = 0usize;
    let mut checked_summaries: HashMap<ActionId, CheckedActionSummary> = HashMap::new();
    let mut terminal_decoder_relations: Option<Vec<(ExecValueId, SemanticValueId)>> = None;

    while let Some(state) = queue.pop_front() {
        if state.completed_execution.iter().all(|done| *done) {
            for op in &target.ops {
                if !state.completed_semantic[op.id.0 as usize] {
                    return Err(RefinementOpenReason::SemanticOpNotSimulatedAtTerminal {
                        op: op.id,
                    });
                }
            }
            let relations = check_terminal_relation(target, execution, &state)?;
            if let Some(previous) = &terminal_decoder_relations {
                debug_assert_eq!(previous, &relations);
            } else {
                terminal_decoder_relations = Some(relations);
            }
            continue;
        }

        for action_id in structural_frontier(execution, &state.completed_execution) {
            let action = execution
                .action(action_id)
                .expect("lowered structural frontier contains a known action");
            let mut next = state.clone();
            let checked = apply_weak_summary(target, action, &mut next)?;
            if let Some(previous) = checked_summaries.insert(action.id, checked.clone()) {
                debug_assert_eq!(previous, checked);
            }

            next.completed_execution[action.id.0 as usize] = true;
            for &(slot, value) in &action.effects {
                next.slot_tags[slot.0 as usize] = Some(value);
            }
            checked_weak_transitions += 1;
            if visited.insert(next.clone()) {
                queue.push_back(next);
            }
        }
    }

    let mut checked_action_summaries: Vec<_> = checked_summaries.into_values().collect();
    checked_action_summaries.sort_by_key(CheckedActionSummary::action);
    let terminal_decoder_relations = terminal_decoder_relations.unwrap_or_default();

    Ok(WeakSimulationCertificate {
        construction_rule,
        explored_product_states: visited.len(),
        checked_weak_transitions,
        checked_action_summaries,
        terminal_decoder_relations,
    })
}

fn check_terminal_relation(
    target: &SemanticGraph,
    execution: &ExecutionGraph,
    state: &ProductState,
) -> Result<Vec<(ExecValueId, SemanticValueId)>, RefinementOpenReason> {
    let mut decoded = HashSet::new();
    let mut relations = Vec::with_capacity(execution.decoder.len());
    for decoder in &execution.decoder {
        if decoder.exact_adapter.is_none() {
            return Err(RefinementOpenReason::DecoderSemanticsNotCertifiedExact {
                value: decoder.exec_value,
            });
        }
        let found = state.representations[decoder.exec_value.0 as usize];
        if found != Some(decoder.output) {
            return Err(RefinementOpenReason::DecoderRepresentationMismatch {
                value: decoder.exec_value,
                expected: decoder.output,
                found,
            });
        }
        if !decoded.insert(decoder.output) {
            return Err(
                RefinementOpenReason::SemanticObservationDecodedMoreThanOnce {
                    value: decoder.output,
                },
            );
        }
        relations.push((decoder.exec_value, decoder.output));
    }
    for observation in &target.observations {
        if !decoded.contains(observation) {
            return Err(RefinementOpenReason::SemanticObservationNotDecoded {
                value: *observation,
            });
        }
    }
    relations.sort_unstable();
    Ok(relations)
}

fn apply_weak_summary(
    target: &SemanticGraph,
    action: &Action,
    state: &mut ProductState,
) -> Result<CheckedActionSummary, RefinementOpenReason> {
    let summary = action
        .summary
        .as_ref()
        .ok_or(RefinementOpenReason::ActionSummaryRequired { action: action.id })?;

    if let ActionSummaryHir::ByRule { rule, .. } = summary {
        if !matches!(
            rule.as_str(),
            "tile_add_partial" | "tile_add_finalize" | "rematerialize"
        ) {
            return Err(RefinementOpenReason::UnknownSummaryRule {
                action: action.id,
                rule: rule.clone(),
            });
        }
    }

    match (action.semantics.registered_rule, summary) {
        (RegisteredExecutionRule::DirectReference, ActionSummaryHir::Exact { ops, .. }) => {
            apply_direct_summary(target, action, ops, state)
        }
        (RegisteredExecutionRule::OperationalStutter, ActionSummaryHir::Stutter { .. }) => {
            if !action.effects.is_empty() {
                return Err(RefinementOpenReason::EffectfulOperationalStutter {
                    action: action.id,
                });
            }
            Ok(CheckedActionSummary::OperationalStutter { action: action.id })
        }
        (RegisteredExecutionRule::FusedAddConstScale, ActionSummaryHir::Exact { ops, .. }) => {
            apply_fused_summary(target, action, ops, state)
        }
        (RegisteredExecutionRule::FusedConv2dRelu, ActionSummaryHir::Exact { ops, .. }) => {
            apply_fused_conv_relu_summary(target, action, ops, state)
        }
        (
            RegisteredExecutionRule::TileAddPartial,
            ActionSummaryHir::ByRule {
                rule, ops, attrs, ..
            },
        ) if rule == "tile_add_partial" => {
            apply_tile_partial_summary(target, action, ops, attrs, state)
        }
        (
            RegisteredExecutionRule::TileAddFinalize,
            ActionSummaryHir::ByRule {
                rule, ops, attrs, ..
            },
        ) if rule == "tile_add_finalize" => {
            apply_tile_finalize_summary(target, action, ops, attrs, state)
        }
        (
            RegisteredExecutionRule::RematerializedReference,
            ActionSummaryHir::ByRule {
                rule, ops, attrs, ..
            },
        ) if rule == "rematerialize" => {
            apply_rematerialized_summary(target, action, ops, attrs, state)
        }
        (registered, _) => Err(RefinementOpenReason::ActionSummaryRuleMismatch {
            action: action.id,
            registered,
        }),
    }
}

fn apply_direct_summary(
    target: &SemanticGraph,
    action: &Action,
    ops: &[SemanticOpId],
    state: &mut ProductState,
) -> Result<CheckedActionSummary, RefinementOpenReason> {
    let [op_id] = ops else {
        return Err(RefinementOpenReason::SummaryOpCountMismatch {
            action: action.id,
            expected: 1,
            found: ops.len(),
        });
    };
    let op = semantic_op(target, *op_id)?;
    ensure_semantic_enabled(target, action.id, op.id, state)?;
    if !matches!(
        action.semantics.exact_reference,
        Some(evidence) if evidence.reference_contract == target.contract
    ) {
        return Err(RefinementOpenReason::ActionSemanticsNotCertifiedExact { action: action.id });
    }
    if action.callee != op.intrinsic {
        return Err(RefinementOpenReason::ActionIntrinsicMismatch {
            action: action.id,
            op: op.id,
        });
    }
    if !canonical_attrs_equal(&action.attrs, &op.attrs) {
        return Err(RefinementOpenReason::ActionAttributesMismatch {
            action: action.id,
            op: op.id,
        });
    }
    if action.call_args.len() != op.inputs.len() || action.effects.len() != op.outputs.len() {
        return Err(RefinementOpenReason::ActionArityMismatch {
            action: action.id,
            op: op.id,
        });
    }
    check_ordered_representations(action, &action.call_args, &op.inputs, state)?;
    for ((_, execution_value), semantic_value) in action.effects.iter().zip(&op.outputs) {
        bind_product_representation(state, *execution_value, *semantic_value, Some(action.id))?;
    }
    state.completed_semantic[op.id.0 as usize] = true;
    Ok(CheckedActionSummary::Direct {
        action: action.id,
        op: op.id,
    })
}

fn apply_rematerialized_summary(
    target: &SemanticGraph,
    action: &Action,
    ops: &[SemanticOpId],
    summary_attrs: &[CanonicalAttr],
    state: &mut ProductState,
) -> Result<CheckedActionSummary, RefinementOpenReason> {
    let [op_id] = ops else {
        return Err(RefinementOpenReason::SummaryOpCountMismatch {
            action: action.id,
            expected: 1,
            found: ops.len(),
        });
    };
    let op = semantic_op(target, *op_id)?;
    if !state.completed_semantic[op.id.0 as usize] {
        return Err(RefinementOpenReason::RematerializedOpNotAvailable {
            action: action.id,
            op: op.id,
        });
    }
    if !matches!(
        action.semantics.exact_reference,
        Some(evidence) if evidence.reference_contract == target.contract
    ) {
        return Err(RefinementOpenReason::ActionSemanticsNotCertifiedExact { action: action.id });
    }
    if action.callee != op.intrinsic {
        return Err(RefinementOpenReason::ActionIntrinsicMismatch {
            action: action.id,
            op: op.id,
        });
    }
    if !canonical_attrs_equal(&action.attrs, &op.attrs)
        || !canonical_attrs_equal(&action.attrs, summary_attrs)
    {
        return Err(RefinementOpenReason::ActionAttributesMismatch {
            action: action.id,
            op: op.id,
        });
    }
    if action.call_args.len() != op.inputs.len() || action.effects.len() != op.outputs.len() {
        return Err(RefinementOpenReason::ActionArityMismatch {
            action: action.id,
            op: op.id,
        });
    }
    check_ordered_representations(action, &action.call_args, &op.inputs, state)?;
    let [(_, output)] = action.effects.as_slice() else {
        return Err(RefinementOpenReason::ActionArityMismatch {
            action: action.id,
            op: op.id,
        });
    };
    bind_product_representation(state, *output, op.outputs[0], Some(action.id))?;
    Ok(CheckedActionSummary::RematerializedReference {
        action: action.id,
        op: op.id,
        output: *output,
    })
}

fn apply_fused_summary(
    target: &SemanticGraph,
    action: &Action,
    ops: &[SemanticOpId],
    state: &mut ProductState,
) -> Result<CheckedActionSummary, RefinementOpenReason> {
    let [add_id, scale_id] = ops else {
        return Err(RefinementOpenReason::SummaryOpCountMismatch {
            action: action.id,
            expected: 2,
            found: ops.len(),
        });
    };
    let add = semantic_op(target, *add_id)?;
    let scale = semantic_op(target, *scale_id)?;
    if add.intrinsic != "add_const"
        || scale.intrinsic != "scale"
        || add.inputs.len() != 1
        || add.outputs.len() != 1
        || scale.inputs.len() != 1
        || scale.outputs.len() != 1
    {
        return Err(RefinementOpenReason::FusedSemanticPatternMismatch {
            action: action.id,
            add: add.id,
            scale: scale.id,
        });
    }
    if scale.inputs[0] != add.outputs[0] {
        return Err(RefinementOpenReason::FusedIntermediateMismatch {
            action: action.id,
            add: add.id,
            scale: scale.id,
        });
    }
    if !matches!(
        action.semantics.exact_reference,
        Some(evidence) if evidence.reference_contract == target.contract
    ) {
        return Err(RefinementOpenReason::ActionSemanticsNotCertifiedExact { action: action.id });
    }
    if action.call_args.len() != 1 || action.effects.len() != 1 {
        return Err(RefinementOpenReason::FusedBoundaryMismatch { action: action.id });
    }
    if !fused_attrs_match(action, add, scale) {
        return Err(RefinementOpenReason::FusedAttributesMismatch { action: action.id });
    }
    ensure_semantic_enabled(target, action.id, add.id, state)?;
    check_ordered_representations(action, &action.call_args, &add.inputs, state)?;
    state.completed_semantic[add.id.0 as usize] = true;
    ensure_semantic_enabled(target, action.id, scale.id, state)?;
    let output = action.effects[0].1;
    bind_product_representation(state, output, scale.outputs[0], Some(action.id))?;
    state.completed_semantic[scale.id.0 as usize] = true;
    Ok(CheckedActionSummary::FusedAddConstScale {
        action: action.id,
        add: add.id,
        scale: scale.id,
    })
}

fn apply_fused_conv_relu_summary(
    target: &SemanticGraph,
    action: &Action,
    ops: &[SemanticOpId],
    state: &mut ProductState,
) -> Result<CheckedActionSummary, RefinementOpenReason> {
    let [convolution_id, relu_id] = ops else {
        return Err(RefinementOpenReason::SummaryOpCountMismatch {
            action: action.id,
            expected: 2,
            found: ops.len(),
        });
    };
    let convolution = semantic_op(target, *convolution_id)?;
    let relu = semantic_op(target, *relu_id)?;
    if convolution.intrinsic != "conv2d"
        || relu.intrinsic != "relu"
        || convolution.outputs.len() != 1
        || relu.inputs.len() != 1
        || relu.outputs.len() != 1
    {
        return Err(RefinementOpenReason::FusedConvReluPatternMismatch {
            action: action.id,
            convolution: convolution.id,
            relu: relu.id,
        });
    }
    if relu.inputs[0] != convolution.outputs[0] {
        return Err(RefinementOpenReason::FusedConvReluIntermediateMismatch {
            action: action.id,
            convolution: convolution.id,
            relu: relu.id,
        });
    }
    if !matches!(
        action.semantics.exact_reference,
        Some(evidence) if evidence.reference_contract == target.contract
    ) {
        return Err(RefinementOpenReason::ActionSemanticsNotCertifiedExact { action: action.id });
    }
    if action.call_args.len() != convolution.inputs.len() || action.effects.len() != 1 {
        return Err(RefinementOpenReason::FusedConvReluBoundaryMismatch { action: action.id });
    }
    if !canonical_attrs_equal(&action.attrs, &convolution.attrs) || !relu.attrs.is_empty() {
        return Err(RefinementOpenReason::FusedConvReluAttributesMismatch { action: action.id });
    }
    ensure_semantic_enabled(target, action.id, convolution.id, state)?;
    check_ordered_representations(action, &action.call_args, &convolution.inputs, state)?;
    state.completed_semantic[convolution.id.0 as usize] = true;
    ensure_semantic_enabled(target, action.id, relu.id, state)?;
    bind_product_representation(state, action.effects[0].1, relu.outputs[0], Some(action.id))?;
    state.completed_semantic[relu.id.0 as usize] = true;
    Ok(CheckedActionSummary::FusedConv2dRelu {
        action: action.id,
        convolution: convolution.id,
        relu: relu.id,
    })
}

fn apply_tile_partial_summary(
    target: &SemanticGraph,
    action: &Action,
    ops: &[SemanticOpId],
    summary_attrs: &[CanonicalAttr],
    state: &mut ProductState,
) -> Result<CheckedActionSummary, RefinementOpenReason> {
    let [op_id] = ops else {
        return Err(RefinementOpenReason::SummaryOpCountMismatch {
            action: action.id,
            expected: 1,
            found: ops.len(),
        });
    };
    if !canonical_attrs_equal(&action.attrs, summary_attrs) {
        return Err(RefinementOpenReason::SummaryCallAttributesMismatch {
            action: action.id,
            rule: "tile_add_partial".to_owned(),
        });
    }
    let (index, count) = parse_tile_partial_attrs(summary_attrs).ok_or_else(|| {
        RefinementOpenReason::InvalidTileSummaryAttributes {
            action: action.id,
            rule: "tile_add_partial".to_owned(),
        }
    })?;
    let op = semantic_op(target, *op_id)?;
    ensure_binary_add(action, op)?;
    ensure_semantic_enabled(target, action.id, op.id, state)?;
    if action.call_args.len() != 2 || action.effects.len() != 1 {
        return Err(RefinementOpenReason::TileBoundaryMismatch { action: action.id });
    }
    check_ordered_representations(action, &action.call_args, &op.inputs, state)?;
    let output = action.effects[0].1;
    let output_index = output.0 as usize;
    if state.representations[output_index].is_some() || state.auxiliary[output_index].is_some() {
        return Err(RefinementOpenReason::AuxiliaryOutputConflict {
            action: action.id,
            value: output,
        });
    }
    state.auxiliary[output_index] = Some(AuxiliaryInvariant::TileAddPartial {
        op: op.id,
        index,
        count,
    });
    Ok(CheckedActionSummary::TileAddPartial {
        action: action.id,
        op: op.id,
        index,
        count,
        output,
    })
}

fn apply_tile_finalize_summary(
    target: &SemanticGraph,
    action: &Action,
    ops: &[SemanticOpId],
    summary_attrs: &[CanonicalAttr],
    state: &mut ProductState,
) -> Result<CheckedActionSummary, RefinementOpenReason> {
    let [op_id] = ops else {
        return Err(RefinementOpenReason::SummaryOpCountMismatch {
            action: action.id,
            expected: 1,
            found: ops.len(),
        });
    };
    if !canonical_attrs_equal(&action.attrs, summary_attrs) {
        return Err(RefinementOpenReason::SummaryCallAttributesMismatch {
            action: action.id,
            rule: "tile_add_finalize".to_owned(),
        });
    }
    let count = parse_tile_finalize_attrs(summary_attrs).ok_or_else(|| {
        RefinementOpenReason::InvalidTileSummaryAttributes {
            action: action.id,
            rule: "tile_add_finalize".to_owned(),
        }
    })?;
    let op = semantic_op(target, *op_id)?;
    ensure_binary_add(action, op)?;
    ensure_semantic_enabled(target, action.id, op.id, state)?;
    let input_count =
        usize::try_from(count).map_err(|_| RefinementOpenReason::InvalidTileSummaryAttributes {
            action: action.id,
            rule: "tile_add_finalize".to_owned(),
        })?;
    if action.call_args.len() != input_count || action.effects.len() != 1 {
        return Err(RefinementOpenReason::TileBoundaryMismatch { action: action.id });
    }
    for (index, execution_value) in action.call_args.iter().enumerate() {
        let expected = AuxiliaryInvariant::TileAddPartial {
            op: op.id,
            index: index as u64,
            count,
        };
        if state.auxiliary[execution_value.0 as usize] != Some(expected) {
            return Err(RefinementOpenReason::TilePartialMismatch {
                action: action.id,
                value: *execution_value,
                op: op.id,
                index: index as u64,
                count,
            });
        }
    }
    let output = action.effects[0].1;
    bind_product_representation(state, output, op.outputs[0], Some(action.id))?;
    state.completed_semantic[op.id.0 as usize] = true;
    Ok(CheckedActionSummary::TileAddFinalize {
        action: action.id,
        op: op.id,
        count,
        partials: action.call_args.clone(),
        output,
    })
}

fn semantic_op(
    target: &SemanticGraph,
    id: SemanticOpId,
) -> Result<&SemanticOp, RefinementOpenReason> {
    target
        .ops
        .get(id.0 as usize)
        .filter(|op| op.id == id)
        .ok_or(RefinementOpenReason::SemanticOpNotRealized { op: id })
}

fn ensure_semantic_enabled(
    target: &SemanticGraph,
    action: ActionId,
    op: SemanticOpId,
    state: &ProductState,
) -> Result<(), RefinementOpenReason> {
    if state.completed_semantic[op.0 as usize] {
        return Err(RefinementOpenReason::SemanticOpAlreadySimulated { action, op });
    }
    if target
        .direct_dependencies
        .iter()
        .any(|(before, after)| *after == op && !state.completed_semantic[before.0 as usize])
    {
        return Err(RefinementOpenReason::SemanticOpNotEnabled { action, op });
    }
    Ok(())
}

fn check_ordered_representations(
    action: &Action,
    execution_values: &[ExecValueId],
    semantic_values: &[SemanticValueId],
    state: &ProductState,
) -> Result<(), RefinementOpenReason> {
    for (&execution_value, &semantic_value) in execution_values.iter().zip(semantic_values) {
        let found = state.representations[execution_value.0 as usize].ok_or(
            RefinementOpenReason::ExecutionInputHasNoSemanticRepresentation {
                value: execution_value,
                action: action.id,
            },
        )?;
        if found != semantic_value {
            return Err(
                RefinementOpenReason::ExecutionInputRepresentsWrongSemanticValue {
                    value: execution_value,
                    expected: semantic_value,
                    found,
                    action: action.id,
                },
            );
        }
    }
    Ok(())
}

fn bind_product_representation(
    state: &mut ProductState,
    execution: ExecValueId,
    semantic: SemanticValueId,
    action: Option<ActionId>,
) -> Result<(), RefinementOpenReason> {
    let index = execution.0 as usize;
    if state.auxiliary[index].is_some() {
        return Err(RefinementOpenReason::AuxiliaryOutputConflict {
            action: action.expect("only action outputs can conflict with auxiliary state"),
            value: execution,
        });
    }
    if let Some(previous) = state.representations[index] {
        if previous != semantic {
            return Err(
                RefinementOpenReason::ConflictingExecutionValueRepresentation {
                    value: execution,
                    previous,
                    next: semantic,
                },
            );
        }
    } else {
        state.representations[index] = Some(semantic);
    }
    Ok(())
}

fn ensure_binary_add(action: &Action, op: &SemanticOp) -> Result<(), RefinementOpenReason> {
    if op.intrinsic != "add" || op.inputs.len() != 2 || op.outputs.len() != 1 {
        return Err(RefinementOpenReason::TileSemanticPatternMismatch {
            action: action.id,
            op: op.id,
        });
    }
    Ok(())
}

fn fused_attrs_match(action: &Action, add: &SemanticOp, scale: &SemanticOp) -> bool {
    if action.attrs.len() != 2 {
        return false;
    }
    let Some(add_value) = add.attrs.iter().find(|attr| attr.name == "value") else {
        return false;
    };
    let Some(scale_alpha) = scale.attrs.iter().find(|attr| attr.name == "alpha") else {
        return false;
    };
    action.attrs.iter().all(|attr| match attr.name.as_str() {
        "value" => attr.value == add_value.value,
        "alpha" => attr.value == scale_alpha.value,
        _ => false,
    })
}

fn parse_tile_partial_attrs(attrs: &[CanonicalAttr]) -> Option<(u64, u64)> {
    if attrs.len() != 2 || attrs[0].name != "count" || attrs[1].name != "index" {
        return None;
    }
    let count = unsigned_number(&attrs[0].value)?;
    let index = unsigned_number(&attrs[1].value)?;
    (count > 0 && index < count).then_some((index, count))
}

fn parse_tile_finalize_attrs(attrs: &[CanonicalAttr]) -> Option<u64> {
    if attrs.len() != 1 || attrs[0].name != "count" {
        return None;
    }
    let count = unsigned_number(&attrs[0].value)?;
    (count > 0).then_some(count)
}

fn unsigned_number(value: &HirAttrValue) -> Option<u64> {
    match value {
        HirAttrValue::Number(text) => text.parse().ok(),
        _ => None,
    }
}

fn check_direct_construction(
    target: &SemanticGraph,
    execution: &ExecutionGraph,
    construction_rule: String,
) -> Result<DirectConstructionCertificate, RefinementOpenReason> {
    if execution.actions.len() != target.ops.len() {
        return Err(RefinementOpenReason::ExecutionActionCountDiffersFromSemanticOpCount);
    }

    let mut action_for_op: HashMap<SemanticOpId, ActionId> = HashMap::new();
    for action in &execution.actions {
        if action.provenance.len() != 1 {
            return Err(RefinementOpenReason::ActionNeedsSingleSemanticProvenance {
                action: action.id,
            });
        }
        let op = action.provenance[0];
        if action_for_op.insert(op, action.id).is_some() {
            return Err(RefinementOpenReason::SemanticOpRealizedMoreThanOnce { op });
        }
    }

    for op in &target.ops {
        if !action_for_op.contains_key(&op.id) {
            return Err(RefinementOpenReason::SemanticOpNotRealized { op: op.id });
        }
    }

    let mut exec_to_semantic: HashMap<ExecValueId, SemanticValueId> = HashMap::new();
    for binding in &execution.encoder {
        if binding.exact_adapter.is_none() {
            return Err(RefinementOpenReason::EncoderSemanticsNotCertifiedExact {
                value: binding.exec_value,
            });
        }
        bind_representation(
            &mut exec_to_semantic,
            binding.exec_value,
            binding.semantic_value,
        )?;
    }

    let represented_sources: HashSet<_> = exec_to_semantic.values().copied().collect();
    for source in target.inputs.iter().chain(target.parameters.iter()) {
        if !represented_sources.contains(source) {
            return Err(RefinementOpenReason::SemanticSourceNotEncoded { value: *source });
        }
    }

    let op_by_id: HashMap<_, _> = target.ops.iter().map(|op| (op.id, op)).collect();
    let mut action_to_semantic = Vec::with_capacity(target.ops.len());

    for op_id in &target.topological_order {
        let op = op_by_id
            .get(op_id)
            .copied()
            .ok_or(RefinementOpenReason::SemanticOpNotRealized { op: *op_id })?;
        let action_id = *action_for_op
            .get(op_id)
            .ok_or(RefinementOpenReason::SemanticOpNotRealized { op: *op_id })?;
        let action = execution.action(action_id).ok_or(
            RefinementOpenReason::ActionNeedsSingleSemanticProvenance { action: action_id },
        )?;

        if !matches!(
            action.semantics.exact_reference,
            Some(evidence) if evidence.reference_contract == target.contract
        ) {
            return Err(RefinementOpenReason::ActionSemanticsNotCertifiedExact {
                action: action.id,
            });
        }
        if action.callee != op.intrinsic {
            return Err(RefinementOpenReason::ActionIntrinsicMismatch {
                action: action.id,
                op: op.id,
            });
        }
        if !canonical_attrs_equal(&action.attrs, &op.attrs) {
            return Err(RefinementOpenReason::ActionAttributesMismatch {
                action: action.id,
                op: op.id,
            });
        }
        if action.call_args.len() != op.inputs.len() || action.effects.len() != op.outputs.len() {
            return Err(RefinementOpenReason::ActionArityMismatch {
                action: action.id,
                op: op.id,
            });
        }

        for (&exec_value, &semantic_input) in action.call_args.iter().zip(op.inputs.iter()) {
            let found = exec_to_semantic.get(&exec_value).copied().ok_or(
                RefinementOpenReason::ExecutionInputHasNoSemanticRepresentation {
                    value: exec_value,
                    action: action.id,
                },
            )?;
            if found != semantic_input {
                return Err(
                    RefinementOpenReason::ExecutionInputRepresentsWrongSemanticValue {
                        value: exec_value,
                        expected: semantic_input,
                        found,
                        action: action.id,
                    },
                );
            }
        }

        for ((_, exec_value), &semantic_output) in action.effects.iter().zip(op.outputs.iter()) {
            bind_representation(&mut exec_to_semantic, *exec_value, semantic_output)?;
        }
        action_to_semantic.push((action.id, op.id));
    }

    let mut decoded = HashSet::new();
    for decoder in &execution.decoder {
        if decoder.exact_adapter.is_none() {
            return Err(RefinementOpenReason::DecoderSemanticsNotCertifiedExact {
                value: decoder.exec_value,
            });
        }
        let found = exec_to_semantic.get(&decoder.exec_value).copied();
        if found != Some(decoder.output) {
            return Err(RefinementOpenReason::DecoderRepresentationMismatch {
                value: decoder.exec_value,
                expected: decoder.output,
                found,
            });
        }
        if !decoded.insert(decoder.output) {
            return Err(
                RefinementOpenReason::SemanticObservationDecodedMoreThanOnce {
                    value: decoder.output,
                },
            );
        }
    }
    for observation in &target.observations {
        if !decoded.contains(observation) {
            return Err(RefinementOpenReason::SemanticObservationNotDecoded {
                value: *observation,
            });
        }
    }

    let mut execution_to_semantic_values: Vec<_> = exec_to_semantic.into_iter().collect();
    execution_to_semantic_values.sort_by_key(|(exec, semantic)| (*exec, *semantic));
    action_to_semantic.sort_by_key(|(action, op)| (*action, *op));

    Ok(DirectConstructionCertificate {
        construction_rule,
        action_to_semantic,
        execution_to_semantic_values,
    })
}

fn canonical_attrs_equal(
    left: &[ritl_hir::CanonicalAttr],
    right: &[ritl_hir::CanonicalAttr],
) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| left.name == right.name && left.value == right.value)
}

fn bind_representation(
    mapping: &mut HashMap<ExecValueId, SemanticValueId>,
    execution: ExecValueId,
    semantic: SemanticValueId,
) -> Result<(), RefinementOpenReason> {
    if let Some(previous) = mapping.insert(execution, semantic) {
        if previous != semantic {
            return Err(
                RefinementOpenReason::ConflictingExecutionValueRepresentation {
                    value: execution,
                    previous,
                    next: semantic,
                },
            );
        }
    }
    Ok(())
}

fn decimal_literal_is_zero(text: &str) -> bool {
    let unsigned = text
        .strip_prefix('+')
        .or_else(|| text.strip_prefix('-'))
        .unwrap_or(text);
    let mantissa = unsigned
        .find(|ch| ch == 'e' || ch == 'E')
        .map_or(unsigned, |index| &unsigned[..index]);
    let mut saw_digit = false;
    for ch in mantissa.chars() {
        match ch {
            '0' => saw_digit = true,
            '.' => {}
            '1'..='9' => return false,
            _ => return false,
        }
    }
    saw_digit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(source: &str) -> (ResolvedProgram, SemanticProgram, ExecutionProgram) {
        let ast = ritl_syntax::parse_source(source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let semantics = ritl_semantics::lower(&hir).expect("Semantic IR builds");
        let executions = ritl_execution::lower(&hir, &semantics).expect("Execution IR builds");
        (hir, semantics, executions)
    }

    fn certify(source: &str) -> ExactRefinementCertificate {
        let (hir, semantics, executions) = build(source);
        let claim = &hir.certifications[0];
        match check_certification(&hir, &semantics, &executions, claim) {
            CertificationResult::Proved(certificate) => certificate,
            other => panic!("expected exact certificate, got {other:?}"),
        }
    }

    fn weak_certificate(source: &str) -> WeakSimulationCertificate {
        let certificate = certify(source);
        match certificate.proof {
            ExactProofCertificate::WeakSimulation(simulation) => simulation,
            other => panic!("expected weak-simulation certificate, got {other:?}"),
        }
    }

    #[test]
    fn parameter_free_fork_join_gets_exact_refinement_certificate() {
        let source = include_str!("../../../examples/fork_join_exact.ritl");
        let (hir, semantics, executions) = build(source);
        let claim = &hir.certifications[0];
        match check_certification(&hir, &semantics, &executions, claim) {
            CertificationResult::Proved(certificate) => {
                assert_eq!(certificate.mathematical_status, MathematicalStatus::Exact);
                let ExactProofCertificate::DirectConstruction(construction) = certificate.proof
                else {
                    panic!("expected backward-compatible direct construction certificate");
                };
                assert_eq!(construction.action_to_semantic.len(), 3);
            }
            other => panic!("expected exact certificate, got {other:?}"),
        }
    }

    #[test]
    fn total_but_non_reference_actions_leave_refinement_open() {
        let source = include_str!("../../../examples/fork_join_exact.ritl")
            .replace("action F using real_exact", "action F using exact_f64")
            .replace("action G using real_exact", "action G using exact_f64")
            .replace("action H using real_exact", "action H using exact_f64");
        let (hir, semantics, executions) = build(&source);
        let claim = &hir.certifications[0];
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, claim),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::ActionSemanticsNotCertifiedExact { .. },
                ..
            })
        ));
    }

    #[test]
    fn fused_chain_is_proved_by_one_two_step_weak_transition() {
        let certificate = weak_certificate(include_str!(
            "../../../examples/fused_chain_weak_simulation.ritl"
        ));
        assert_eq!(certificate.explored_product_states, 2);
        assert_eq!(certificate.checked_weak_transitions, 1);
        assert!(matches!(
            certificate.checked_action_summaries.as_slice(),
            [CheckedActionSummary::FusedAddConstScale { .. }]
        ));
    }

    #[test]
    fn operational_stutter_checks_both_structural_orders() {
        let certificate = weak_certificate(include_str!(
            "../../../examples/operational_stutter_weak_simulation.ritl"
        ));
        assert_eq!(certificate.explored_product_states, 4);
        assert_eq!(certificate.checked_weak_transitions, 4);
        assert_eq!(certificate.checked_action_summaries.len(), 2);
        assert!(certificate
            .checked_action_summaries
            .iter()
            .any(|summary| matches!(summary, CheckedActionSummary::OperationalStutter { .. })));
    }

    #[test]
    fn tiled_add_tracks_auxiliary_invariants_on_both_orders() {
        let certificate = weak_certificate(include_str!(
            "../../../examples/tiled_add_weak_simulation.ritl"
        ));
        assert_eq!(certificate.explored_product_states, 5);
        assert_eq!(certificate.checked_weak_transitions, 5);
        assert_eq!(certificate.checked_action_summaries.len(), 3);
        assert!(matches!(
            certificate.checked_action_summaries[2],
            CheckedActionSummary::TileAddFinalize { count: 2, .. }
        ));
    }

    #[test]
    fn weak_proof_never_infers_a_missing_summary_from_provenance() {
        let source = include_str!("../../../examples/operational_stutter_weak_simulation.ritl")
            .replace("        summary stutter;\n", "");
        let (hir, semantics, executions) = build(&source);
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, &hir.certifications[0]),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::ActionSummaryRequired { .. },
                ..
            })
        ));
    }

    #[test]
    fn source_declaration_cannot_replace_registered_execution_evidence() {
        let source = include_str!("../../../examples/fused_chain_weak_simulation.ritl");
        let (hir, semantics, mut executions) = build(source);
        executions.graphs[0].actions[0].semantics.registered_rule =
            RegisteredExecutionRule::OperationalStutter;
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, &hir.certifications[0]),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::ActionSummaryRuleMismatch { .. },
                ..
            })
        ));
    }

    #[test]
    fn fused_summary_must_name_the_registered_ordered_fragment() {
        let source = include_str!("../../../examples/fused_chain_weak_simulation.ritl").replace(
            "summary exact [add1, scale2];",
            "summary exact [scale2, add1];",
        );
        let (hir, semantics, executions) = build(&source);
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, &hir.certifications[0]),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::FusedSemanticPatternMismatch { .. },
                ..
            })
        ));
    }

    #[test]
    fn operational_stutter_must_not_produce_execution_values() {
        let source = include_str!("../../../examples/operational_stutter_weak_simulation.ritl");
        let (hir, semantics, mut executions) = build(source);
        let produced = executions.graphs[0].actions[1].effects[0];
        executions.graphs[0].actions[0].effects.push(produced);
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, &hir.certifications[0]),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::EffectfulOperationalStutter { .. },
                ..
            })
        ));
    }

    #[test]
    fn tile_summary_attributes_must_match_registered_call_attributes() {
        let source = include_str!("../../../examples/tiled_add_weak_simulation.ritl").replace(
            "summary by tile_add_partial [sum] (index = 0, count = 2);",
            "summary by tile_add_partial [sum] (index = 0, count = 3);",
        );
        let (hir, semantics, executions) = build(&source);
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, &hir.certifications[0]),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::SummaryCallAttributesMismatch { .. },
                ..
            })
        ));
    }

    #[test]
    fn tile_finalize_requires_one_certified_partial_per_ordered_index() {
        let source = include_str!("../../../examples/tiled_add_weak_simulation.ritl").replace(
            "tile_add_finalize(ex_p0, ex_p1",
            "tile_add_finalize(ex_p0, ex_p0",
        );
        let (hir, semantics, executions) = build(&source);
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, &hir.certifications[0]),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::TilePartialMismatch { index: 1, .. },
                ..
            })
        ));
    }

    #[test]
    fn v2_certificate_hash_includes_checked_tile_attributes() {
        let certificate = certify(include_str!(
            "../../../examples/tiled_add_weak_simulation.ritl"
        ));
        let mut changed = certificate.proof.clone();
        let ExactProofCertificate::WeakSimulation(simulation) = &mut changed else {
            panic!("expected weak simulation");
        };
        let CheckedActionSummary::TileAddPartial { index, .. } =
            &mut simulation.checked_action_summaries[0]
        else {
            panic!("first summary should be a tile partial");
        };
        *index += 1;
        assert_ne!(
            certificate.certificate_id,
            hash_certificate(certificate.claim_fingerprint, &changed)
        );
    }

    #[test]
    fn direct_construction_requires_exact_encoder_and_decoder_evidence() {
        let source = include_str!("../../../examples/fork_join_exact.ritl");
        let (hir, semantics, mut executions) = build(source);
        let claim = &hir.certifications[0];

        let encoder_evidence = executions.graphs[0].encoder[0].exact_adapter.take();
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, claim),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::EncoderSemanticsNotCertifiedExact { .. },
                ..
            })
        ));
        executions.graphs[0].encoder[0].exact_adapter = encoder_evidence;

        executions.graphs[0].decoder[0].exact_adapter = None;
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, claim),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::DecoderSemanticsNotCertifiedExact { .. },
                ..
            })
        ));
    }

    #[test]
    fn direct_construction_rejects_duplicate_observation_decoders() {
        let source = include_str!("../../../examples/fork_join_exact.ritl");
        let (hir, semantics, mut executions) = build(source);
        let duplicate = executions.graphs[0].decoder[0].clone();
        executions.graphs[0].decoder.push(duplicate);
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, &hir.certifications[0]),
            CertificationResult::Open(RefinementOpen {
                reason: RefinementOpenReason::SemanticObservationDecodedMoreThanOnce { .. },
                ..
            })
        ));
    }

    #[test]
    fn parameterized_projected_residual_gets_exact_certificate_after_artifact_verification() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let (hir, semantics, executions) = build(source);
        let claim = &hir.certifications[0];
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let parameter_set = verify_parameter_set(
            &hir,
            &semantics,
            claim.parameters.expect("parameter set selected"),
            &base,
        )
        .expect("parameter artifacts verify");
        match check_certification_with_parameters(
            &hir,
            &semantics,
            &executions,
            Some(&parameter_set),
            claim,
        ) {
            CertificationResult::Proved(certificate) => {
                assert_ne!(certificate.certificate_id, Digest::ZERO);
                assert_eq!(certificate.parameter_set, claim.parameters);
            }
            other => panic!("expected exact parameterized certificate, got {other:?}"),
        }
    }

    #[test]
    fn zero_parser_is_exact_not_floating_point() {
        assert!(decimal_literal_is_zero("0"));
        assert!(decimal_literal_is_zero("-0.000e+123"));
        assert!(!decimal_literal_is_zero("1e-9999"));
    }

    #[test]
    fn missing_join_refinement_is_disproved_by_safety_before_semantic_proof() {
        let source = include_str!("../../../examples/projected_residual_missing_join.ritl");
        let (hir, semantics, executions) = build(source);
        let claim = &hir.certifications[0];
        assert!(matches!(
            check_certification(&hir, &semantics, &executions, claim),
            CertificationResult::DisprovedWithSafetyCounterexample(_)
        ));
    }
}
