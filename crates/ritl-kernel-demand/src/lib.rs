#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::too_many_lines
)]

use std::collections::BTreeMap;
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, MathematicalStatus, OpenResult};
use ritl_bounds::Rational;
use ritl_hash::{CanonicalBytes, Digest};

mod access;
mod attention;
mod composition;
mod contraction;
mod normalization;
mod record;
mod specializations;

pub use access::*;
pub use attention::*;
pub use composition::*;
pub use contraction::*;
pub use normalization::*;
pub use record::*;
pub use specializations::*;

pub const CHAPTER_6_DEMAND_RECORD_SPEC_ISSUE: &str = "RITL-OPEN-CH6-DEMAND-RECORD";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftSpecificationStatus {
    SpecMissingFormalDefinition {
        issue_id: &'static str,
        manuscript_revision: &'static str,
    },
}

impl Default for DraftSpecificationStatus {
    fn default() -> Self {
        Self::SpecMissingFormalDefinition {
            issue_id: CHAPTER_6_DEMAND_RECORD_SPEC_ISSUE,
            manuscript_revision: "1.8",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationConventionDraft {
    pub name: String,
    pub operation_unit: String,
    pub specification_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedOperationDemand {
    pub operation: String,
    pub count: u128,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
    pub derivation_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerActionDemandDraft {
    pub action: Digest,
    pub operations: BTreeMap<String, u128>,
    pub raw_working_storage_bytes: u128,
    pub simultaneously_required_objects: u128,
    pub primitive_operation_dependency_depth: u128,
    pub derivation_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryDirection {
    IntoComputeSide,
    OutOfComputeSide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbstractBoundaryEventDraft {
    pub name: String,
    pub direction: BoundaryDirection,
    pub contiguous_payload_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbstractBoundaryDemandDraft {
    pub boundary: Digest,
    pub events: Vec<AbstractBoundaryEventDraft>,
    pub exact_payload_bytes: u128,
    pub derivation_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeObligationDraft {
    pub name: String,
    pub proof_artifact: Digest,
}

/// Provisional Chapter 6 carrier. Revision 1.8 promises but does not define
/// the final demand record; this type therefore always exposes `SpecMissing`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDemandDraft {
    pub name: String,
    pub semantic_kernel: Digest,
    pub certified_candidate: Digest,
    pub fixed_shape: Digest,
    pub numerical_contract: Digest,
    pub materialization_plan: Digest,
    pub operation_convention: OperationConventionDraft,
    pub persistent_parameter_count: u128,
    pub operation_multiset: Vec<TypedOperationDemand>,
    pub per_action_demands: Vec<PerActionDemandDraft>,
    pub abstract_boundaries: Vec<AbstractBoundaryDemandDraft>,
    pub mode_obligations: Vec<ModeObligationDraft>,
    pub units_declaration: Digest,
    pub provenance_artifact: Digest,
    pub specification_status: DraftSpecificationStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDemandDraftAudit {
    pub draft_fingerprint: Digest,
    pub specification_status: DraftSpecificationStatus,
    pub action_count: usize,
    pub boundary_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDemandDraftWitness {
    pub operation_multiset_reconciled: bool,
    pub boundary_events_reconciled: bool,
    pub contains_machine_binding: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelDemandError {
    InvalidReductionSize,
    InvalidParameterDimensions,
    ZeroScalarWidth,
    ZeroBoundaryPayload,
    ArithmeticOverflow,
    EmptyDraftName,
    MissingDraftArtifact(&'static str),
    EmptyOperationConvention,
    EmptyOperationMultiset,
    DuplicateOperation(String),
    MissingOperationProof(String),
    EmptyActionSet,
    DuplicateAction {
        first: usize,
        second: usize,
    },
    MissingActionProof {
        action: usize,
    },
    ActionOperationsMismatch,
    EmptyBoundarySet,
    DuplicateBoundary {
        first: usize,
        second: usize,
    },
    EmptyBoundaryEvents {
        boundary: usize,
    },
    EmptyBoundaryEventName {
        boundary: usize,
        event: usize,
    },
    MissingBoundaryProof {
        boundary: usize,
    },
    BoundaryPayloadMismatch {
        boundary: usize,
        declared: u128,
        summed: u128,
    },
    EmptyModeObligation {
        obligation: usize,
    },
    MissingModeProof {
        obligation: usize,
    },
    WrongDraftSpecificationStatus,
}

impl fmt::Display for KernelDemandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidReductionSize => write!(f, "Table 6.1 requires n=2^h with h>=2"),
            Self::InvalidParameterDimensions => {
                write!(f, "lookup/dense counterexample dimensions must be positive")
            }
            Self::ZeroScalarWidth => write!(f, "scalar representation width must be positive"),
            Self::ZeroBoundaryPayload => {
                write!(f, "boundary-specific intensity needs positive payload")
            }
            Self::ArithmeticOverflow => write!(f, "machine-open demand arithmetic overflow"),
            Self::EmptyDraftName => write!(f, "kernel demand draft name must not be empty"),
            Self::MissingDraftArtifact(field) => {
                write!(f, "kernel demand draft is missing {field}")
            }
            Self::EmptyOperationConvention => {
                write!(f, "operation convention name and unit must not be empty")
            }
            Self::EmptyOperationMultiset => {
                write!(f, "kernel demand draft needs a typed operation multiset")
            }
            Self::DuplicateOperation(operation) => {
                write!(f, "typed operation `{operation}` appears more than once")
            }
            Self::MissingOperationProof(operation) => write!(
                f,
                "typed operation `{operation}` has no derivation artifact"
            ),
            Self::EmptyActionSet => {
                write!(f, "kernel demand draft needs at least one candidate action")
            }
            Self::DuplicateAction { first, second } => {
                write!(f, "action {second} duplicates action {first}")
            }
            Self::MissingActionProof { action } => {
                write!(f, "action {action} has no identity or demand derivation")
            }
            Self::ActionOperationsMismatch => write!(
                f,
                "per-action operation totals do not reproduce the operation multiset"
            ),
            Self::EmptyBoundarySet => write!(
                f,
                "kernel demand draft needs at least one abstract boundary"
            ),
            Self::DuplicateBoundary { first, second } => {
                write!(f, "boundary {second} duplicates boundary {first}")
            }
            Self::EmptyBoundaryEvents { boundary } => {
                write!(f, "boundary {boundary} has no declared contiguous events")
            }
            Self::EmptyBoundaryEventName { boundary, event } => {
                write!(f, "event {event} of boundary {boundary} has an empty name")
            }
            Self::MissingBoundaryProof { boundary } => write!(
                f,
                "boundary {boundary} has no identity or derivation artifact"
            ),
            Self::BoundaryPayloadMismatch {
                boundary,
                declared,
                summed,
            } => write!(
                f,
                "boundary {boundary} declares {declared} bytes but its events sum to {summed}"
            ),
            Self::EmptyModeObligation { obligation } => {
                write!(f, "mode obligation {obligation} has an empty name")
            }
            Self::MissingModeProof { obligation } => {
                write!(f, "mode obligation {obligation} has no proof artifact")
            }
            Self::WrongDraftSpecificationStatus => write!(
                f,
                "revision 1.8 kernel demand carrier must remain explicitly SpecMissing"
            ),
        }
    }
}

impl std::error::Error for KernelDemandError {}

/// Structural audit only. This does not promote the draft to a normative
/// Chapter 6 record because revision 1.8 omits that formal definition.
pub fn audit_kernel_demand_draft(
    draft: &KernelDemandDraft,
) -> Result<Exact<KernelDemandDraftAudit, KernelDemandDraftWitness>, KernelDemandError> {
    validate_draft_header(draft)?;
    let declared_operations = validate_operations(&draft.operation_multiset)?;
    let action_operations = validate_actions(&draft.per_action_demands)?;
    if declared_operations != action_operations {
        return Err(KernelDemandError::ActionOperationsMismatch);
    }
    validate_boundaries(&draft.abstract_boundaries)?;
    for (index, obligation) in draft.mode_obligations.iter().enumerate() {
        if obligation.name.trim().is_empty() {
            return Err(KernelDemandError::EmptyModeObligation { obligation: index });
        }
        if obligation.proof_artifact == Digest::ZERO {
            return Err(KernelDemandError::MissingModeProof { obligation: index });
        }
    }
    if draft.specification_status != DraftSpecificationStatus::default() {
        return Err(KernelDemandError::WrongDraftSpecificationStatus);
    }
    Ok(Exact {
        value: KernelDemandDraftAudit {
            draft_fingerprint: draft_fingerprint(draft),
            specification_status: draft.specification_status.clone(),
            action_count: draft.per_action_demands.len(),
            boundary_count: draft.abstract_boundaries.len(),
        },
        witnesses: vec![KernelDemandDraftWitness {
            operation_multiset_reconciled: true,
            boundary_events_reconciled: true,
            contains_machine_binding: false,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn validate_draft_header(draft: &KernelDemandDraft) -> Result<(), KernelDemandError> {
    if draft.name.trim().is_empty() {
        return Err(KernelDemandError::EmptyDraftName);
    }
    for (field, artifact) in [
        ("semantic kernel", draft.semantic_kernel),
        ("certified candidate", draft.certified_candidate),
        ("fixed shape", draft.fixed_shape),
        ("numerical contract", draft.numerical_contract),
        ("materialization plan", draft.materialization_plan),
        (
            "operation specification",
            draft.operation_convention.specification_artifact,
        ),
        ("units declaration", draft.units_declaration),
        ("provenance artifact", draft.provenance_artifact),
    ] {
        if artifact == Digest::ZERO {
            return Err(KernelDemandError::MissingDraftArtifact(field));
        }
    }
    if draft.operation_convention.name.trim().is_empty()
        || draft.operation_convention.operation_unit.trim().is_empty()
    {
        return Err(KernelDemandError::EmptyOperationConvention);
    }
    Ok(())
}

fn validate_operations(
    operations: &[TypedOperationDemand],
) -> Result<BTreeMap<String, u128>, KernelDemandError> {
    if operations.is_empty() {
        return Err(KernelDemandError::EmptyOperationMultiset);
    }
    let mut totals = BTreeMap::new();
    for operation in operations {
        if operation.operation.trim().is_empty()
            || totals
                .insert(operation.operation.clone(), operation.count)
                .is_some()
        {
            return Err(KernelDemandError::DuplicateOperation(
                operation.operation.clone(),
            ));
        }
        if operation.derivation_artifact == Digest::ZERO {
            return Err(KernelDemandError::MissingOperationProof(
                operation.operation.clone(),
            ));
        }
    }
    Ok(totals)
}

fn validate_actions(
    actions: &[PerActionDemandDraft],
) -> Result<BTreeMap<String, u128>, KernelDemandError> {
    if actions.is_empty() {
        return Err(KernelDemandError::EmptyActionSet);
    }
    let mut identities = BTreeMap::new();
    let mut totals = BTreeMap::new();
    for (index, action) in actions.iter().enumerate() {
        if action.action == Digest::ZERO || action.derivation_artifact == Digest::ZERO {
            return Err(KernelDemandError::MissingActionProof { action: index });
        }
        if let Some(first) = identities.insert(action.action, index) {
            return Err(KernelDemandError::DuplicateAction {
                first,
                second: index,
            });
        }
        for (operation, count) in &action.operations {
            let total = totals.entry(operation.clone()).or_insert(0_u128);
            *total = total
                .checked_add(*count)
                .ok_or(KernelDemandError::ArithmeticOverflow)?;
        }
    }
    Ok(totals)
}

fn validate_boundaries(
    boundaries: &[AbstractBoundaryDemandDraft],
) -> Result<(), KernelDemandError> {
    if boundaries.is_empty() {
        return Err(KernelDemandError::EmptyBoundarySet);
    }
    let mut identities = BTreeMap::new();
    for (index, boundary) in boundaries.iter().enumerate() {
        if boundary.boundary == Digest::ZERO || boundary.derivation_artifact == Digest::ZERO {
            return Err(KernelDemandError::MissingBoundaryProof { boundary: index });
        }
        if let Some(first) = identities.insert(boundary.boundary, index) {
            return Err(KernelDemandError::DuplicateBoundary {
                first,
                second: index,
            });
        }
        if boundary.events.is_empty() {
            return Err(KernelDemandError::EmptyBoundaryEvents { boundary: index });
        }
        let mut sum = 0_u128;
        for (event, declaration) in boundary.events.iter().enumerate() {
            if declaration.name.trim().is_empty() {
                return Err(KernelDemandError::EmptyBoundaryEventName {
                    boundary: index,
                    event,
                });
            }
            sum = sum
                .checked_add(declaration.contiguous_payload_bytes)
                .ok_or(KernelDemandError::ArithmeticOverflow)?;
        }
        if sum != boundary.exact_payload_bytes {
            return Err(KernelDemandError::BoundaryPayloadMismatch {
                boundary: index,
                declared: boundary.exact_payload_bytes,
                summed: sum,
            });
        }
    }
    Ok(())
}

fn draft_fingerprint(draft: &KernelDemandDraft) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.kernel-demand-draft.spec-missing.v1");
    bytes.field_str("issue", CHAPTER_6_DEMAND_RECORD_SPEC_ISSUE);
    bytes.field_str("name", &draft.name);
    bytes.field_digest("semantic", draft.semantic_kernel);
    bytes.field_digest("candidate", draft.certified_candidate);
    bytes.field_digest("shape", draft.fixed_shape);
    bytes.field_digest("numerical", draft.numerical_contract);
    bytes.field_digest("materialization", draft.materialization_plan);
    bytes.field_str("operation_convention", &draft.operation_convention.name);
    bytes.field_str("operation_unit", &draft.operation_convention.operation_unit);
    bytes.field_digest(
        "operation_specification",
        draft.operation_convention.specification_artifact,
    );
    bytes.field_bytes(
        "parameters",
        &draft.persistent_parameter_count.to_be_bytes(),
    );
    for (index, operation) in draft.operation_multiset.iter().enumerate() {
        bytes.field_str(&format!("operation_{index}"), &operation.operation);
        bytes.field_bytes(
            &format!("operation_{index}_count"),
            &operation.count.to_be_bytes(),
        );
        bytes.field_digest(
            &format!("operation_{index}_proof"),
            operation.derivation_artifact,
        );
    }
    for (index, action) in draft.per_action_demands.iter().enumerate() {
        bytes.field_digest(&format!("action_{index}"), action.action);
        bytes.field_digest(&format!("action_{index}_proof"), action.derivation_artifact);
        for (operation, count) in &action.operations {
            bytes.field_bytes(
                &format!("action_{index}_operation_{operation}"),
                &count.to_be_bytes(),
            );
        }
        bytes.field_bytes(
            &format!("action_{index}_raw"),
            &action.raw_working_storage_bytes.to_be_bytes(),
        );
        bytes.field_bytes(
            &format!("action_{index}_simultaneous"),
            &action.simultaneously_required_objects.to_be_bytes(),
        );
        bytes.field_bytes(
            &format!("action_{index}_depth"),
            &action.primitive_operation_dependency_depth.to_be_bytes(),
        );
    }
    for (index, boundary) in draft.abstract_boundaries.iter().enumerate() {
        bytes.field_digest(&format!("boundary_{index}"), boundary.boundary);
        bytes.field_digest(
            &format!("boundary_{index}_proof"),
            boundary.derivation_artifact,
        );
        bytes.field_bytes(
            &format!("boundary_{index}_payload"),
            &boundary.exact_payload_bytes.to_be_bytes(),
        );
        bytes.field_u64(
            &format!("boundary_{index}_events"),
            u64::try_from(boundary.events.len()).unwrap_or(u64::MAX),
        );
        for (event, declaration) in boundary.events.iter().enumerate() {
            bytes.field_str(
                &format!("boundary_{index}_event_{event}_name"),
                &declaration.name,
            );
            bytes.field_str(
                &format!("boundary_{index}_event_{event}_direction"),
                match declaration.direction {
                    BoundaryDirection::IntoComputeSide => "into-compute",
                    BoundaryDirection::OutOfComputeSide => "out-of-compute",
                },
            );
            bytes.field_bytes(
                &format!("boundary_{index}_event_{event}_payload"),
                &declaration.contiguous_payload_bytes.to_be_bytes(),
            );
        }
    }
    for (index, obligation) in draft.mode_obligations.iter().enumerate() {
        bytes.field_str(&format!("mode_{index}_name"), &obligation.name);
        bytes.field_digest(&format!("mode_{index}_proof"), obligation.proof_artifact);
    }
    bytes.field_digest("units", draft.units_declaration);
    bytes.field_digest("provenance", draft.provenance_artifact);
    bytes.finish()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReductionCandidate {
    StreamingChain,
    ResidentTree,
    MaterializedTree,
}

impl fmt::Display for ReductionCandidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::StreamingChain => "C: streaming chain",
            Self::ResidentTree => "R: resident tree",
            Self::MaterializedTree => "M: materialized tree",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineOpenDemandVector {
    pub persistent_parameter_count: u128,
    pub operation_multiset: BTreeMap<String, u128>,
    pub primitive_operation_dependency_depth: u128,
    pub raw_working_storage_bytes: u128,
    pub abstract_boundary_payload_bytes: u128,
    pub abstract_boundary_event_count: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReductionDemandWitness {
    pub candidate: ReductionCandidate,
    pub input_count: u128,
    pub tree_height: u128,
    pub scalar_bytes: u128,
    pub boundary_is_abstract: bool,
}

/// Table 6.1 exact candidate-relative demands.
pub fn monoid_reduction_demands(
    input_count: u128,
    scalar_bytes: u128,
) -> Result<Vec<Exact<MachineOpenDemandVector, ReductionDemandWitness>>, KernelDemandError> {
    if input_count < 4 || !input_count.is_power_of_two() {
        return Err(KernelDemandError::InvalidReductionSize);
    }
    if scalar_bytes == 0 {
        return Err(KernelDemandError::ZeroScalarWidth);
    }
    let height = u128::from(input_count.ilog2());
    let operations = input_count
        .checked_sub(1)
        .ok_or(KernelDemandError::ArithmeticOverflow)?;
    let common_payload_scalars = input_count
        .checked_add(1)
        .ok_or(KernelDemandError::ArithmeticOverflow)?;
    let materialized_payload_scalars = input_count
        .checked_mul(3)
        .and_then(|value| value.checked_sub(3))
        .ok_or(KernelDemandError::ArithmeticOverflow)?;
    let mut results = Vec::new();
    for (candidate, depth, raw_scalars, payload_scalars, events) in [
        (
            ReductionCandidate::StreamingChain,
            operations,
            2,
            common_payload_scalars,
            2,
        ),
        (
            ReductionCandidate::ResidentTree,
            height,
            input_count,
            common_payload_scalars,
            2,
        ),
        (
            ReductionCandidate::MaterializedTree,
            height,
            3,
            materialized_payload_scalars,
            height
                .checked_mul(2)
                .ok_or(KernelDemandError::ArithmeticOverflow)?,
        ),
    ] {
        let raw_working_storage_bytes = raw_scalars
            .checked_mul(scalar_bytes)
            .ok_or(KernelDemandError::ArithmeticOverflow)?;
        let abstract_boundary_payload_bytes = payload_scalars
            .checked_mul(scalar_bytes)
            .ok_or(KernelDemandError::ArithmeticOverflow)?;
        results.push(Exact {
            value: MachineOpenDemandVector {
                persistent_parameter_count: 0,
                operation_multiset: BTreeMap::from([("monoid_apply".to_owned(), operations)]),
                primitive_operation_dependency_depth: depth,
                raw_working_storage_bytes,
                abstract_boundary_payload_bytes,
                abstract_boundary_event_count: events,
            },
            witnesses: vec![ReductionDemandWitness {
                candidate,
                input_count,
                tree_height: height,
                scalar_bytes,
                boundary_is_abstract: true,
            }],
            evidence_source: EvidenceSource::DerivedProof,
        });
    }
    Ok(results)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParameterCountCounterexample {
    pub common_parameter_count: u128,
    pub lookup_operations: BTreeMap<String, u128>,
    pub lookup_parameter_payload_bytes: u128,
    pub dense_operations: BTreeMap<String, u128>,
    pub dense_parameter_payload_bytes: u128,
}

pub fn equal_parameter_count_counterexample(
    vocabulary: u128,
    width: u128,
    scalar_bytes: u128,
) -> Result<Exact<ParameterCountCounterexample>, KernelDemandError> {
    if vocabulary == 0 || width == 0 {
        return Err(KernelDemandError::InvalidParameterDimensions);
    }
    if scalar_bytes == 0 {
        return Err(KernelDemandError::ZeroScalarWidth);
    }
    let parameters = vocabulary
        .checked_mul(width)
        .ok_or(KernelDemandError::ArithmeticOverflow)?;
    let lookup_payload = width
        .checked_mul(scalar_bytes)
        .ok_or(KernelDemandError::ArithmeticOverflow)?;
    let dense_payload = parameters
        .checked_mul(scalar_bytes)
        .ok_or(KernelDemandError::ArithmeticOverflow)?;
    let reductions = width
        .checked_mul(vocabulary - 1)
        .ok_or(KernelDemandError::ArithmeticOverflow)?;
    Ok(Exact {
        value: ParameterCountCounterexample {
            common_parameter_count: parameters,
            lookup_operations: BTreeMap::new(),
            lookup_parameter_payload_bytes: lookup_payload,
            dense_operations: BTreeMap::from([
                ("product".to_owned(), parameters),
                ("reduction".to_owned(), reductions),
            ]),
            dense_parameter_payload_bytes: dense_payload,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScalarSummaryCounterexample {
    pub shared_parameter_count: u128,
    pub shared_operations: BTreeMap<String, u128>,
    pub shared_boundary_payload_bytes: u128,
    pub shared_boundary_event_count: u128,
    pub streaming_raw_bytes: u128,
    pub resident_raw_bytes: u128,
    pub streaming_depth: u128,
    pub resident_depth: u128,
}

/// Proposition 6.1 witnessed by candidates C and R.
pub fn certify_scalar_summaries_insufficient(
    input_count: u128,
    scalar_bytes: u128,
) -> Result<Exact<ScalarSummaryCounterexample>, KernelDemandError> {
    let demands = monoid_reduction_demands(input_count, scalar_bytes)?;
    let streaming = &demands[0].value;
    let resident = &demands[1].value;
    Ok(Exact {
        value: ScalarSummaryCounterexample {
            shared_parameter_count: streaming.persistent_parameter_count,
            shared_operations: streaming.operation_multiset.clone(),
            shared_boundary_payload_bytes: streaming.abstract_boundary_payload_bytes,
            shared_boundary_event_count: streaming.abstract_boundary_event_count,
            streaming_raw_bytes: streaming.raw_working_storage_bytes,
            resident_raw_bytes: resident.raw_working_storage_bytes,
            streaming_depth: streaming.primitive_operation_dependency_depth,
            resident_depth: resident.primitive_operation_dependency_depth,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

pub fn boundary_specific_intensity(
    demand: &MachineOpenDemandVector,
) -> Result<Rational, KernelDemandError> {
    if demand.abstract_boundary_payload_bytes == 0 {
        return Err(KernelDemandError::ZeroBoundaryPayload);
    }
    let operations = demand
        .operation_multiset
        .values()
        .try_fold(0_u128, |total, count| {
            total
                .checked_add(*count)
                .ok_or(KernelDemandError::ArithmeticOverflow)
        })?;
    Rational::new(operations, demand.abstract_boundary_payload_bytes)
        .map_err(|_| KernelDemandError::ArithmeticOverflow)
}

#[must_use]
pub fn demand_vector_dominates(
    candidate: &MachineOpenDemandVector,
    other: &MachineOpenDemandVector,
) -> bool {
    if candidate
        .operation_multiset
        .keys()
        .ne(other.operation_multiset.keys())
    {
        return false;
    }
    let operation_pairs = candidate
        .operation_multiset
        .values()
        .zip(other.operation_multiset.values())
        .collect::<Vec<_>>();
    let pairs = [
        (
            candidate.persistent_parameter_count,
            other.persistent_parameter_count,
        ),
        (
            candidate.primitive_operation_dependency_depth,
            other.primitive_operation_dependency_depth,
        ),
        (
            candidate.raw_working_storage_bytes,
            other.raw_working_storage_bytes,
        ),
        (
            candidate.abstract_boundary_payload_bytes,
            other.abstract_boundary_payload_bytes,
        ),
        (
            candidate.abstract_boundary_event_count,
            other.abstract_boundary_event_count,
        ),
    ];
    operation_pairs.iter().all(|(left, right)| left <= right)
        && pairs.iter().all(|(left, right)| left <= right)
        && (operation_pairs.iter().any(|(left, right)| left < right)
            || pairs.iter().any(|(left, right)| left < right))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingMachineBindingWitness {
    pub compared_candidates: Vec<ReductionCandidate>,
    pub missing_fields: Vec<&'static str>,
}

#[must_use]
pub fn latency_ordering_from_machine_open_demands(
    candidates: Vec<ReductionCandidate>,
) -> OpenResult<MissingMachineBindingWitness> {
    OpenResult {
        reason: "machine-open demand has no capacity, rate, startup law, legal timed schedule, or latency objective".to_owned(),
        witnesses: vec![MissingMachineBindingWitness { compared_candidates: candidates, missing_fields: vec!["physical capacity and allocation rounding", "service rates", "startup law", "legal timed schedule", "latency objective"] }],
        evidence_source: EvidenceSource::TrustedDefinition,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrebindingClaim {
    UniversalPhysicalLinkTraffic,
    FitsEveryAdvertisedStore,
    ElapsedSpanFromPrimitiveDepth,
    EqualLatencyFromEqualIntensity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrebindingAudit {
    pub claim: PrebindingClaim,
    pub supported: bool,
    pub first_missing_binding: &'static str,
    pub strongest_machine_open_statement: &'static str,
}

#[must_use]
pub const fn audit_prebinding_claim(claim: PrebindingClaim) -> PrebindingAudit {
    match claim {
        PrebindingClaim::UniversalPhysicalLinkTraffic => PrebindingAudit {
            claim,
            supported: false,
            first_missing_binding:
                "boundary-to-physical-link mapping and charged-traffic convention",
            strongest_machine_open_statement:
                "the declared abstract-boundary payload is exact for this candidate",
        },
        PrebindingClaim::FitsEveryAdvertisedStore => PrebindingAudit {
            claim,
            supported: false,
            first_missing_binding:
                "physical allocation rounding, store capacity, and concurrent residents",
            strongest_machine_open_statement:
                "raw compute-side working storage is exact before allocation rounding",
        },
        PrebindingClaim::ElapsedSpanFromPrimitiveDepth => PrebindingAudit {
            claim,
            supported: false,
            first_missing_binding: "bound primitive duration and a legal timed schedule",
            strongest_machine_open_statement:
                "primitive-operation dependency depth is exact and is not elapsed time",
        },
        PrebindingClaim::EqualLatencyFromEqualIntensity => PrebindingAudit {
            claim,
            supported: false,
            first_missing_binding:
                "machine service model, capacity, startup law, and legal schedule",
            strongest_machine_open_statement:
                "the candidates have equal boundary-specific arithmetic intensity only",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn digest(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    #[test]
    fn table_six_one_matches_exercise_at_n_sixteen() {
        let demands = monoid_reduction_demands(16, 2).expect("table");
        let c = &demands[0].value;
        let r = &demands[1].value;
        let m = &demands[2].value;
        assert_eq!(
            (
                c.operation_multiset["monoid_apply"],
                c.primitive_operation_dependency_depth,
                c.raw_working_storage_bytes,
                c.abstract_boundary_payload_bytes,
                c.abstract_boundary_event_count
            ),
            (15, 15, 4, 34, 2)
        );
        assert_eq!(
            (
                r.primitive_operation_dependency_depth,
                r.raw_working_storage_bytes,
                r.abstract_boundary_payload_bytes,
                r.abstract_boundary_event_count
            ),
            (4, 32, 34, 2)
        );
        assert_eq!(
            (
                m.primitive_operation_dependency_depth,
                m.raw_working_storage_bytes,
                m.abstract_boundary_payload_bytes,
                m.abstract_boundary_event_count
            ),
            (4, 6, 90, 8)
        );
    }

    #[test]
    fn scalar_summaries_do_not_reconstruct_storage_or_depth() {
        let witness = certify_scalar_summaries_insufficient(16, 2)
            .expect("proposition")
            .value;
        assert_eq!(witness.streaming_raw_bytes, 4);
        assert_eq!(witness.resident_raw_bytes, 32);
        assert_eq!(witness.streaming_depth, 15);
        assert_eq!(witness.resident_depth, 4);
    }

    #[test]
    fn equal_parameter_count_does_not_fix_operations_or_touched_payload() {
        let witness = equal_parameter_count_counterexample(100, 8, 2)
            .expect("counterexample")
            .value;
        assert_eq!(witness.common_parameter_count, 800);
        assert_eq!(witness.lookup_parameter_payload_bytes, 16);
        assert_eq!(witness.dense_parameter_payload_bytes, 1600);
        assert!(witness.lookup_operations.is_empty());
        assert_eq!(witness.dense_operations["product"], 800);
    }

    #[test]
    fn equal_intensity_does_not_order_latency() {
        let demands = monoid_reduction_demands(16, 2).expect("table");
        assert_eq!(
            boundary_specific_intensity(&demands[0].value),
            boundary_specific_intensity(&demands[1].value)
        );
        let open = latency_ordering_from_machine_open_demands(vec![
            ReductionCandidate::StreamingChain,
            ReductionCandidate::ResidentTree,
        ]);
        assert!(open.reason.contains("no capacity"));
    }

    #[test]
    fn exercise_six_one_has_no_dominance_pair() {
        let demands = monoid_reduction_demands(16, 2).expect("table");
        for left in 0..demands.len() {
            for right in 0..demands.len() {
                if left != right {
                    assert!(!demand_vector_dominates(
                        &demands[left].value,
                        &demands[right].value
                    ));
                }
            }
        }
    }

    fn valid_draft() -> KernelDemandDraft {
        KernelDemandDraft {
            name: "reduction-C".into(),
            semantic_kernel: digest("semantic"),
            certified_candidate: digest("candidate"),
            fixed_shape: digest("shape"),
            numerical_contract: digest("numerical"),
            materialization_plan: digest("materialization"),
            operation_convention: OperationConventionDraft {
                name: "monoid".into(),
                operation_unit: "applications".into(),
                specification_artifact: digest("op-spec"),
            },
            persistent_parameter_count: 0,
            operation_multiset: vec![TypedOperationDemand {
                operation: "monoid_apply".into(),
                count: 15,
                mathematical_status: MathematicalStatus::Exact,
                evidence_source: EvidenceSource::DerivedProof,
                derivation_artifact: digest("op-proof"),
            }],
            per_action_demands: vec![PerActionDemandDraft {
                action: digest("action"),
                operations: BTreeMap::from([("monoid_apply".into(), 15)]),
                raw_working_storage_bytes: 4,
                simultaneously_required_objects: 2,
                primitive_operation_dependency_depth: 15,
                derivation_artifact: digest("action-proof"),
            }],
            abstract_boundaries: vec![AbstractBoundaryDemandDraft {
                boundary: digest("boundary"),
                events: vec![
                    AbstractBoundaryEventDraft {
                        name: "input stream".into(),
                        direction: BoundaryDirection::IntoComputeSide,
                        contiguous_payload_bytes: 32,
                    },
                    AbstractBoundaryEventDraft {
                        name: "output".into(),
                        direction: BoundaryDirection::OutOfComputeSide,
                        contiguous_payload_bytes: 2,
                    },
                ],
                exact_payload_bytes: 34,
                derivation_artifact: digest("boundary-proof"),
            }],
            mode_obligations: vec![ModeObligationDraft {
                name: "associative monoid".into(),
                proof_artifact: digest("mode-proof"),
            }],
            units_declaration: digest("units"),
            provenance_artifact: digest("provenance"),
            specification_status: DraftSpecificationStatus::default(),
        }
    }

    #[test]
    fn draft_audit_remains_explicitly_spec_missing() {
        let audit = audit_kernel_demand_draft(&valid_draft()).expect("draft audit");
        assert_eq!(
            audit.value.specification_status,
            DraftSpecificationStatus::default()
        );
        assert!(!audit.witnesses[0].contains_machine_binding);
    }

    #[test]
    fn draft_rejects_mismatched_event_and_operation_ledgers() {
        let mut boundary = valid_draft();
        boundary.abstract_boundaries[0].exact_payload_bytes = 35;
        assert!(matches!(
            audit_kernel_demand_draft(&boundary),
            Err(KernelDemandError::BoundaryPayloadMismatch { .. })
        ));
        let mut operations = valid_draft();
        operations.per_action_demands[0]
            .operations
            .insert("monoid_apply".into(), 14);
        assert!(matches!(
            audit_kernel_demand_draft(&operations),
            Err(KernelDemandError::ActionOperationsMismatch)
        ));
    }

    #[test]
    fn prebinding_claims_are_all_rejected_with_stronger_open_statements() {
        for claim in [
            PrebindingClaim::UniversalPhysicalLinkTraffic,
            PrebindingClaim::FitsEveryAdvertisedStore,
            PrebindingClaim::ElapsedSpanFromPrimitiveDepth,
            PrebindingClaim::EqualLatencyFromEqualIntensity,
        ] {
            let audit = audit_prebinding_claim(claim);
            assert!(!audit.supported);
            assert!(!audit.first_missing_binding.is_empty());
            assert!(!audit.strongest_machine_open_statement.is_empty());
        }
    }
}
