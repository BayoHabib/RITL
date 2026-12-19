#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::struct_excessive_bools,
    clippy::too_many_lines
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, MathematicalStatus};
use ritl_bounds::{Rational, Time};
use ritl_hash::{CanonicalBytes, Digest};

mod applied_fusion;
mod applied_layout;
mod applied_partition_schedule;
mod applied_partition_service;
mod applied_partition_transfer;
mod applied_placement;
mod applied_rematerialization;
mod applied_tiling;
mod applied_transfer;
mod applied_transfer_schedule;
mod dataflow_transaction;
mod decision;
mod discrepancy;
mod fusion;
mod graph;
mod layout;
mod numerical;
mod partition_physical_path;
mod partition_service_calibration;
mod r2_closure;
mod rematerialization;
mod resource_fusion;
mod resource_layout;
mod resource_partition_schedule;
mod resource_partition_service;
mod resource_partition_transfer;
mod resource_placement;
mod resource_rematerialization;
mod resource_tiling;
mod resource_transfer;
mod resource_transfer_schedule;
mod strategy_candidate_space;
mod strategy_choice_space;
mod strategy_feasibility_space;
mod strategy_heuristic_space;
mod strategy_io_space;
mod strategy_layout_step;
mod strategy_pareto_space;
mod strategy_partition_schedule_step;
mod strategy_partition_service_step;
mod strategy_partition_transfer_step;
mod strategy_pipeline;
mod strategy_placement_step;
mod strategy_ranking_space;
mod strategy_rematerialization_step;
mod strategy_step;
mod strategy_tiling_step;
mod strategy_transfer_schedule_step;
mod strategy_transfer_step;
mod tiling;

pub use applied_fusion::*;
pub use applied_layout::*;
pub use applied_partition_schedule::*;
pub use applied_partition_service::*;
pub use applied_partition_transfer::*;
pub use applied_placement::*;
pub use applied_rematerialization::*;
pub use applied_tiling::*;
pub use applied_transfer::*;
pub use applied_transfer_schedule::*;
pub use dataflow_transaction::*;
pub use decision::*;
pub use discrepancy::*;
pub use fusion::*;
pub use graph::*;
pub use layout::*;
pub use numerical::*;
pub use partition_physical_path::*;
pub use partition_service_calibration::*;
pub use r2_closure::*;
pub use rematerialization::*;
pub use resource_fusion::*;
pub use resource_layout::*;
pub use resource_partition_schedule::*;
pub use resource_partition_service::*;
pub use resource_partition_transfer::*;
pub use resource_placement::*;
pub use resource_rematerialization::*;
pub use resource_tiling::*;
pub use resource_transfer::*;
pub use resource_transfer_schedule::*;
pub use strategy_candidate_space::*;
pub use strategy_choice_space::*;
pub use strategy_feasibility_space::*;
pub use strategy_heuristic_space::*;
pub use strategy_io_space::*;
pub use strategy_layout_step::*;
pub use strategy_pareto_space::*;
pub use strategy_partition_schedule_step::*;
pub use strategy_partition_service_step::*;
pub use strategy_partition_transfer_step::*;
pub use strategy_pipeline::*;
pub use strategy_placement_step::*;
pub use strategy_ranking_space::*;
pub use strategy_rematerialization_step::*;
pub use strategy_step::*;
pub use strategy_tiling_step::*;
pub use strategy_transfer_schedule_step::*;
pub use strategy_transfer_step::*;
pub use tiling::*;

/// A quantitative result whose equation is explicitly a model approximation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelApproximation<T, W = ()> {
    pub value: T,
    pub witnesses: Vec<W>,
    pub evidence_source: EvidenceSource,
}

/// A named immutable artifact referenced by a complete implementation record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRef {
    pub name: String,
    pub fingerprint: Digest,
}

/// The declared convention under which operation counts have meaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationCountConvention {
    pub name: String,
    pub operation_unit: String,
    pub specification: Digest,
}

/// Movement declarations are explicit even when movement is outside a claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MovementDeclaration {
    NotModeled { rationale: String },
    Declared(Box<ModeledMovement>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeledMovement {
    pub hierarchy_signature: ArtifactRef,
    pub boundary_placements: ArtifactRef,
    pub compute_placement_requirements: ArtifactRef,
    pub transfer_placement_requirements: ArtifactRef,
    pub residence_plan: ArtifactRef,
}

/// A requirement is either typed by an artifact or explicitly inapplicable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequirementDeclaration {
    Required(ArtifactRef),
    NotApplicable { rationale: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceRequirements {
    pub reservation: RequirementDeclaration,
    pub workspace: RequirementDeclaration,
    pub allocation: RequirementDeclaration,
    pub concurrency: RequirementDeclaration,
    pub renewable_resources: RequirementDeclaration,
}

/// Machine-open requirements never embed numerical machine supply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutionFamilyDeclaration {
    MachineOpen {
        compatible_assignment_schema: ArtifactRef,
    },
    MachineBound {
        configured_machine: ArtifactRef,
        legal_binding: ArtifactRef,
        timed_execution_family: ArtifactRef,
        known_execution_count: Option<u64>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerSubject {
    SemanticTarget,
    ExecutionSystem,
    Declarations,
}

/// A qualitative or theorem-level proof entry. Proof status and provenance
/// remain independent axes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofLedgerEntry {
    pub name: String,
    pub subject: LedgerSubject,
    pub subject_fingerprint: Digest,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
    pub proof_artifact: Option<Digest>,
}

/// The seven quantitative classifications required by Definition 4.2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantitativeKind {
    ExactIdentity,
    LowerBound,
    UpperBound,
    AsymptoticResult,
    ModelApproximation,
    CalibratedQuantity,
    EmpiricalObservation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuantityExpression {
    Exact(Rational),
    Interval { lower: Rational, upper: Rational },
    Symbolic(String),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResourceCoordinate {
    OperationCount,
    LinkPayload(String),
    MessageCount(String),
    StorePeakResidence(String),
    Makespan,
    AugmentedWeightedSpan,
    Work,
    Span,
    Overlap,
    Workspace,
    Footprint,
    CriticalPath,
    TransactionGranularity,
    RepresentationSize,
    OperationMix,
    ServiceRate,
    Tolerance,
    Other(String),
}

/// One quantitative statement tied to the declarations it was derived from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantitativeStatement {
    pub name: String,
    pub coordinate: ResourceCoordinate,
    pub value: QuantityExpression,
    pub unit: String,
    pub kind: QuantitativeKind,
    pub evidence_source: EvidenceSource,
    pub proof_artifact: Digest,
    pub subject_declarations: Digest,
}

/// Equation (4.1.1), exact only for one fully specified constructed plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactPlanLedger {
    pub subject_declarations: Digest,
    pub derivation_artifact: Digest,
    pub operation_count: u128,
    pub link_payloads: BTreeMap<String, u128>,
    pub link_message_counts: BTreeMap<String, u128>,
    pub store_peak_reserved: BTreeMap<String, u128>,
    pub constructed_makespan: Time,
}

/// Definition 4.1 represented by immutable references to already checked IRs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredImplementationRecord {
    pub name: String,
    pub semantic_target: ArtifactRef,
    pub input_domain: ArtifactRef,
    pub execution_system: ArtifactRef,
    pub materialization: ArtifactRef,
    pub operation_count_convention: OperationCountConvention,
    pub movement: MovementDeclaration,
    pub resource_requirements: ResourceRequirements,
    pub execution_family: ExecutionFamilyDeclaration,
    pub proof_ledger: Vec<ProofLedgerEntry>,
    pub resource_ledger: Vec<QuantitativeStatement>,
    pub exact_plan_ledger: Option<ExactPlanLedger>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecordComponent {
    SemanticTarget,
    InputDomain,
    ExecutionSystem,
    Materialization,
    OperationCountConvention,
    HierarchySignature,
    BoundaryPlacements,
    ComputePlacementRequirements,
    TransferPlacementRequirements,
    ResidencePlan,
    ReservationRequirements,
    WorkspaceRequirements,
    AllocationRequirements,
    ConcurrencyRequirements,
    RenewableResourceRequirements,
    ExecutionFamily,
    ProofLedger,
    ResourceLedger,
    ExactPlanLedger,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceClaim {
    pub name: String,
    pub required_components: BTreeSet<RecordComponent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceCompletenessWitness {
    pub claim: String,
    pub declaration_fingerprint: Digest,
    pub fixed_components: BTreeSet<RecordComponent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceCompleteness {
    Complete(Exact<Digest, ResourceCompletenessWitness>),
    Incomplete { missing: BTreeSet<RecordComponent> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransformationClass {
    Scheduling,
    Structural,
    Storage,
    PlacementAndLayout,
    Numerical,
}

/// Resource/declaration fields identified by Table 4.1 as requiring review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RebuildComponent {
    Dependencies,
    Span,
    Overlap,
    PeakResidence,
    Makespan,
    Actions,
    Materializations,
    Work,
    Traffic,
    Messages,
    Workspace,
    Footprint,
    CriticalPath,
    Placement,
    PerStorePeak,
    PerLinkPayload,
    TransactionGranularity,
    RepresentationSize,
    OperationMix,
    Rates,
    Tolerance,
}

impl fmt::Display for TransformationClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(transformation_class_name(*self))
    }
}

impl fmt::Display for RebuildComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(rebuild_component_name(*self))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreconditionStatus {
    SatisfiedBy(Digest),
    Open,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformationPrecondition {
    pub name: String,
    pub status: PreconditionStatus,
}

/// Fresh semantic certificate for the transformed execution against the
/// unchanged target and domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticTransformationProof {
    pub certificate_id: Digest,
    pub semantic_target: Digest,
    pub input_domain: Digest,
    pub transformed_execution: Digest,
    pub safe_on_domain: bool,
    pub tolerance_upper_bound: Rational,
    pub tolerance_budget: Rational,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformationRequest {
    pub name: String,
    pub classes: BTreeSet<TransformationClass>,
    pub preconditions: Vec<TransformationPrecondition>,
    pub semantic_proof: SemanticTransformationProof,
    pub rebuilt_components: BTreeSet<RebuildComponent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformationCertificate {
    pub certificate_id: Digest,
    pub source_record: Digest,
    pub transformed_record: Digest,
    pub source_declarations: Digest,
    pub transformed_declarations: Digest,
    pub classes: BTreeSet<TransformationClass>,
    pub rebuilt_components: BTreeSet<RebuildComponent>,
    pub semantic_certificate_id: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordError {
    EmptyName(&'static str),
    ZeroFingerprint(String),
    EmptyRationale(&'static str),
    EmptyProofLedger,
    OpenProofHasArtifact { entry: String },
    ProvedEntryMissingArtifact { entry: String },
    ProofSubjectMismatch { entry: String },
    EmptyUnit { statement: String },
    InvalidQuantityExpression { statement: String },
    StaleQuantitativeStatement { statement: String },
    MissingQuantitativeProof { statement: String },
    MachineOpenTimingCoordinate { statement: String },
    MachineOpenExactPlanLedger,
    ExactPlanLedgerSubjectMismatch,
    ExactPlanLedgerMissingDerivation,
    LinkLedgerKeyMismatch,
    EmptyTransformationClassSet,
    UnsatisfiedPrecondition { precondition: String },
    SemanticTargetChanged,
    InputDomainChanged,
    UnchangedDeclarations,
    UnsafeTransformedExecution,
    SemanticProofMismatch,
    ToleranceBudgetExceeded,
    SemanticProofNotInTransformedLedger,
    SemanticProofWasNotRebuilt,
    MissingRebuiltComponents { missing: BTreeSet<RebuildComponent> },
    MissingTransformedResourceLedger,
    StaleAffectedProofArtifact { statement: String },
    StaleExactPlanDerivation,
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(kind) => write!(f, "{kind} name must not be empty"),
            Self::ZeroFingerprint(name) => write!(f, "artifact `{name}` has a zero fingerprint"),
            Self::EmptyRationale(kind) => write!(f, "{kind} requires a nonempty rationale"),
            Self::EmptyProofLedger => {
                write!(f, "a complete implementation record needs a proof ledger")
            }
            Self::OpenProofHasArtifact { entry } => write!(
                f,
                "open proof entry `{entry}` must not claim a proof artifact"
            ),
            Self::ProvedEntryMissingArtifact { entry } => write!(
                f,
                "proved ledger entry `{entry}` is missing its proof artifact"
            ),
            Self::ProofSubjectMismatch { entry } => {
                write!(f, "proof ledger entry `{entry}` names the wrong subject")
            }
            Self::EmptyUnit { statement } => {
                write!(f, "quantitative statement `{statement}` has no unit")
            }
            Self::InvalidQuantityExpression { statement } => write!(
                f,
                "quantitative statement `{statement}` has an invalid expression"
            ),
            Self::StaleQuantitativeStatement { statement } => write!(
                f,
                "quantitative statement `{statement}` was not rebuilt for these declarations"
            ),
            Self::MissingQuantitativeProof { statement } => write!(
                f,
                "quantitative statement `{statement}` has no proof artifact"
            ),
            Self::MachineOpenTimingCoordinate { statement } => write!(
                f,
                "machine-open record cannot contain numerical timing coordinate `{statement}`"
            ),
            Self::MachineOpenExactPlanLedger => write!(
                f,
                "machine-open record cannot contain an exact timed plan ledger"
            ),
            Self::ExactPlanLedgerSubjectMismatch => write!(
                f,
                "exact plan ledger was derived for different declarations"
            ),
            Self::ExactPlanLedgerMissingDerivation => {
                write!(f, "exact plan ledger has no derivation artifact")
            }
            Self::LinkLedgerKeyMismatch => write!(
                f,
                "exact plan payload and message ledgers use different link keys"
            ),
            Self::EmptyTransformationClassSet => {
                write!(f, "a transformation must declare at least one class")
            }
            Self::UnsatisfiedPrecondition { precondition } => write!(
                f,
                "transformation precondition `{precondition}` is not proved"
            ),
            Self::SemanticTargetChanged => {
                write!(f, "transformation records do not share one semantic target")
            }
            Self::InputDomainChanged => {
                write!(f, "transformation records do not share one input domain")
            }
            Self::UnchangedDeclarations => {
                write!(f, "transformation did not produce new declarations")
            }
            Self::UnsafeTransformedExecution => {
                write!(f, "semantic proof does not establish transformed safety")
            }
            Self::SemanticProofMismatch => {
                write!(f, "semantic proof does not match the transformed record")
            }
            Self::ToleranceBudgetExceeded => write!(
                f,
                "semantic error upper bound exceeds the declared tolerance budget"
            ),
            Self::SemanticProofNotInTransformedLedger => write!(
                f,
                "fresh semantic proof is absent from the transformed proof ledger"
            ),
            Self::SemanticProofWasNotRebuilt => write!(
                f,
                "transformed semantic proof reuses a source execution proof artifact"
            ),
            Self::MissingRebuiltComponents { missing } => write!(
                f,
                "transformation omitted required rebuilt components: {missing:?}"
            ),
            Self::MissingTransformedResourceLedger => {
                write!(f, "transformed record contains no rebuilt resource ledger")
            }
            Self::StaleAffectedProofArtifact { statement } => write!(
                f,
                "affected resource statement `{statement}` reused an old proof artifact"
            ),
            Self::StaleExactPlanDerivation => write!(
                f,
                "transformed exact plan ledger reused the source derivation artifact"
            ),
        }
    }
}

impl std::error::Error for RecordError {}

impl DeclaredImplementationRecord {
    /// Fingerprint of declarations only. Ledgers cite this identity, avoiding
    /// circularity while preventing resource claims from surviving a change.
    #[must_use]
    pub fn declaration_fingerprint(&self) -> Digest {
        let mut canonical = CanonicalBytes::new("ritl.declared-implementation.v1");
        canonical.field_str("name", &self.name);
        canonical_artifact(&mut canonical, "semantic_target", &self.semantic_target);
        canonical_artifact(&mut canonical, "input_domain", &self.input_domain);
        canonical_artifact(&mut canonical, "execution_system", &self.execution_system);
        canonical_artifact(&mut canonical, "materialization", &self.materialization);
        canonical.field_str(
            "operation_convention_name",
            &self.operation_count_convention.name,
        );
        canonical.field_str(
            "operation_unit",
            &self.operation_count_convention.operation_unit,
        );
        canonical.field_digest(
            "operation_specification",
            self.operation_count_convention.specification,
        );
        canonical_movement(&mut canonical, &self.movement);
        canonical_requirement(
            &mut canonical,
            "reservation",
            &self.resource_requirements.reservation,
        );
        canonical_requirement(
            &mut canonical,
            "workspace",
            &self.resource_requirements.workspace,
        );
        canonical_requirement(
            &mut canonical,
            "allocation",
            &self.resource_requirements.allocation,
        );
        canonical_requirement(
            &mut canonical,
            "concurrency",
            &self.resource_requirements.concurrency,
        );
        canonical_requirement(
            &mut canonical,
            "renewable",
            &self.resource_requirements.renewable_resources,
        );
        canonical_execution_family(&mut canonical, &self.execution_family);
        canonical.finish()
    }

    /// Identity of declarations plus proof and resource ledgers.
    #[must_use]
    pub fn fingerprint(&self) -> Digest {
        let mut canonical = CanonicalBytes::new("ritl.complete-implementation-record.v1");
        canonical.field_digest("declarations", self.declaration_fingerprint());
        canonical.field_u64("proof_count", usize_to_u64(self.proof_ledger.len()));
        for (index, entry) in self.proof_ledger.iter().enumerate() {
            canonical_proof_entry(&mut canonical, index, entry);
        }
        canonical.field_u64("resource_count", usize_to_u64(self.resource_ledger.len()));
        for (index, statement) in self.resource_ledger.iter().enumerate() {
            canonical_statement(&mut canonical, index, statement);
        }
        if let Some(ledger) = &self.exact_plan_ledger {
            canonical_exact_plan(&mut canonical, ledger);
        } else {
            canonical.field_bool("has_exact_plan", false);
        }
        canonical.finish()
    }

    pub fn validate(&self) -> Result<(), RecordError> {
        if self.name.trim().is_empty() {
            return Err(RecordError::EmptyName("record"));
        }
        validate_artifact(&self.semantic_target)?;
        validate_artifact(&self.input_domain)?;
        validate_artifact(&self.execution_system)?;
        validate_artifact(&self.materialization)?;
        if self.operation_count_convention.name.trim().is_empty()
            || self
                .operation_count_convention
                .operation_unit
                .trim()
                .is_empty()
        {
            return Err(RecordError::EmptyName("operation-count convention"));
        }
        validate_digest(
            "operation-count convention",
            self.operation_count_convention.specification,
        )?;
        validate_movement(&self.movement)?;
        validate_requirement(
            "reservation requirement",
            &self.resource_requirements.reservation,
        )?;
        validate_requirement(
            "workspace requirement",
            &self.resource_requirements.workspace,
        )?;
        validate_requirement(
            "allocation requirement",
            &self.resource_requirements.allocation,
        )?;
        validate_requirement(
            "concurrency requirement",
            &self.resource_requirements.concurrency,
        )?;
        validate_requirement(
            "renewable-resource requirement",
            &self.resource_requirements.renewable_resources,
        )?;
        validate_execution_family(&self.execution_family)?;
        if self.proof_ledger.is_empty() {
            return Err(RecordError::EmptyProofLedger);
        }
        let declarations = self.declaration_fingerprint();
        for entry in &self.proof_ledger {
            validate_proof_entry(self, declarations, entry)?;
        }
        let machine_open = matches!(
            self.execution_family,
            ExecutionFamilyDeclaration::MachineOpen { .. }
        );
        for statement in &self.resource_ledger {
            validate_statement(statement, declarations, machine_open)?;
        }
        if let Some(ledger) = &self.exact_plan_ledger {
            if machine_open {
                return Err(RecordError::MachineOpenExactPlanLedger);
            }
            validate_exact_plan(ledger, declarations)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn fixed_components(&self) -> BTreeSet<RecordComponent> {
        let mut components = BTreeSet::from([
            RecordComponent::SemanticTarget,
            RecordComponent::InputDomain,
            RecordComponent::ExecutionSystem,
            RecordComponent::Materialization,
            RecordComponent::OperationCountConvention,
            RecordComponent::ExecutionFamily,
        ]);
        if matches!(self.movement, MovementDeclaration::Declared(_)) {
            components.extend([
                RecordComponent::HierarchySignature,
                RecordComponent::BoundaryPlacements,
                RecordComponent::ComputePlacementRequirements,
                RecordComponent::TransferPlacementRequirements,
                RecordComponent::ResidencePlan,
            ]);
        }
        add_requirement_component(
            &mut components,
            &self.resource_requirements.reservation,
            RecordComponent::ReservationRequirements,
        );
        add_requirement_component(
            &mut components,
            &self.resource_requirements.workspace,
            RecordComponent::WorkspaceRequirements,
        );
        add_requirement_component(
            &mut components,
            &self.resource_requirements.allocation,
            RecordComponent::AllocationRequirements,
        );
        add_requirement_component(
            &mut components,
            &self.resource_requirements.concurrency,
            RecordComponent::ConcurrencyRequirements,
        );
        add_requirement_component(
            &mut components,
            &self.resource_requirements.renewable_resources,
            RecordComponent::RenewableResourceRequirements,
        );
        if !self.proof_ledger.is_empty() {
            components.insert(RecordComponent::ProofLedger);
        }
        if !self.resource_ledger.is_empty() {
            components.insert(RecordComponent::ResourceLedger);
        }
        if self.exact_plan_ledger.is_some() {
            components.insert(RecordComponent::ExactPlanLedger);
        }
        components
    }

    pub fn resource_completeness(
        &self,
        claim: &ResourceClaim,
    ) -> Result<ResourceCompleteness, RecordError> {
        self.validate()?;
        if claim.name.trim().is_empty() {
            return Err(RecordError::EmptyName("resource claim"));
        }
        let fixed = self.fixed_components();
        let missing = claim
            .required_components
            .difference(&fixed)
            .copied()
            .collect::<BTreeSet<_>>();
        if missing.is_empty() {
            let declarations = self.declaration_fingerprint();
            Ok(ResourceCompleteness::Complete(Exact {
                value: declarations,
                witnesses: vec![ResourceCompletenessWitness {
                    claim: claim.name.clone(),
                    declaration_fingerprint: declarations,
                    fixed_components: fixed,
                }],
                evidence_source: EvidenceSource::DerivedProof,
            }))
        } else {
            Ok(ResourceCompleteness::Incomplete { missing })
        }
    }
}

/// Table 4.1 as an executable proof-obligation map.
#[must_use]
pub fn required_rebuild_components(
    classes: &BTreeSet<TransformationClass>,
) -> BTreeSet<RebuildComponent> {
    let mut required = BTreeSet::new();
    for class in classes {
        match class {
            TransformationClass::Scheduling => required.extend([
                RebuildComponent::Dependencies,
                RebuildComponent::Span,
                RebuildComponent::Overlap,
                RebuildComponent::PeakResidence,
                RebuildComponent::Makespan,
            ]),
            TransformationClass::Structural => required.extend([
                RebuildComponent::Actions,
                RebuildComponent::Materializations,
                RebuildComponent::Work,
                RebuildComponent::Traffic,
                RebuildComponent::Messages,
                RebuildComponent::Workspace,
            ]),
            TransformationClass::Storage => required.extend([
                RebuildComponent::Work,
                RebuildComponent::Footprint,
                RebuildComponent::Traffic,
                RebuildComponent::CriticalPath,
            ]),
            TransformationClass::PlacementAndLayout => required.extend([
                RebuildComponent::Placement,
                RebuildComponent::PerStorePeak,
                RebuildComponent::PerLinkPayload,
                RebuildComponent::TransactionGranularity,
            ]),
            TransformationClass::Numerical => required.extend([
                RebuildComponent::RepresentationSize,
                RebuildComponent::OperationMix,
                RebuildComponent::Rates,
                RebuildComponent::Tolerance,
            ]),
        }
    }
    required
}

/// Validates Definition 4.2 and returns a content-addressed certificate.
pub fn certify_transformation(
    source: &DeclaredImplementationRecord,
    transformed: &DeclaredImplementationRecord,
    request: &TransformationRequest,
) -> Result<TransformationCertificate, RecordError> {
    source.validate()?;
    transformed.validate()?;
    if request.name.trim().is_empty() {
        return Err(RecordError::EmptyName("transformation"));
    }
    if request.classes.is_empty() {
        return Err(RecordError::EmptyTransformationClassSet);
    }
    for precondition in &request.preconditions {
        if precondition.name.trim().is_empty() {
            return Err(RecordError::EmptyName("precondition"));
        }
        match precondition.status {
            PreconditionStatus::SatisfiedBy(artifact) if artifact != Digest::ZERO => {}
            _ => {
                return Err(RecordError::UnsatisfiedPrecondition {
                    precondition: precondition.name.clone(),
                });
            }
        }
    }
    if source.semantic_target.fingerprint != transformed.semantic_target.fingerprint {
        return Err(RecordError::SemanticTargetChanged);
    }
    if source.input_domain.fingerprint != transformed.input_domain.fingerprint {
        return Err(RecordError::InputDomainChanged);
    }
    let source_declarations = source.declaration_fingerprint();
    let transformed_declarations = transformed.declaration_fingerprint();
    if source_declarations == transformed_declarations {
        return Err(RecordError::UnchangedDeclarations);
    }
    validate_semantic_proof(source, transformed, request)?;
    let required = required_rebuild_components(&request.classes);
    let missing = required
        .difference(&request.rebuilt_components)
        .copied()
        .collect::<BTreeSet<_>>();
    if !missing.is_empty() {
        return Err(RecordError::MissingRebuiltComponents { missing });
    }
    if transformed.resource_ledger.is_empty() && transformed.exact_plan_ledger.is_none() {
        return Err(RecordError::MissingTransformedResourceLedger);
    }
    reject_stale_affected_artifacts(source, transformed, &required)?;
    if let (Some(before), Some(after)) = (&source.exact_plan_ledger, &transformed.exact_plan_ledger)
    {
        if before.derivation_artifact == after.derivation_artifact {
            return Err(RecordError::StaleExactPlanDerivation);
        }
    }
    let source_record = source.fingerprint();
    let transformed_record = transformed.fingerprint();
    let certificate_id = transformation_certificate_fingerprint(
        request,
        source_record,
        transformed_record,
        source_declarations,
        transformed_declarations,
    );
    Ok(TransformationCertificate {
        certificate_id,
        source_record,
        transformed_record,
        source_declarations,
        transformed_declarations,
        classes: request.classes.clone(),
        rebuilt_components: request.rebuilt_components.clone(),
        semantic_certificate_id: request.semantic_proof.certificate_id,
    })
}

fn validate_semantic_proof(
    source: &DeclaredImplementationRecord,
    transformed: &DeclaredImplementationRecord,
    request: &TransformationRequest,
) -> Result<(), RecordError> {
    let proof = &request.semantic_proof;
    if !proof.safe_on_domain {
        return Err(RecordError::UnsafeTransformedExecution);
    }
    if proof.certificate_id == Digest::ZERO
        || proof.semantic_target != transformed.semantic_target.fingerprint
        || proof.input_domain != transformed.input_domain.fingerprint
        || proof.transformed_execution != transformed.execution_system.fingerprint
    {
        return Err(RecordError::SemanticProofMismatch);
    }
    if proof.tolerance_upper_bound > proof.tolerance_budget {
        return Err(RecordError::ToleranceBudgetExceeded);
    }
    let in_transformed = transformed.proof_ledger.iter().any(|entry| {
        entry.proof_artifact == Some(proof.certificate_id)
            && entry.subject == LedgerSubject::ExecutionSystem
            && entry.subject_fingerprint == transformed.execution_system.fingerprint
            && entry.evidence_source == proof.evidence_source
    });
    if !in_transformed {
        return Err(RecordError::SemanticProofNotInTransformedLedger);
    }
    if source
        .proof_ledger
        .iter()
        .any(|entry| entry.proof_artifact == Some(proof.certificate_id))
    {
        return Err(RecordError::SemanticProofWasNotRebuilt);
    }
    Ok(())
}

fn reject_stale_affected_artifacts(
    source: &DeclaredImplementationRecord,
    transformed: &DeclaredImplementationRecord,
    required: &BTreeSet<RebuildComponent>,
) -> Result<(), RecordError> {
    for after in &transformed.resource_ledger {
        if !coordinate_components(&after.coordinate)
            .iter()
            .any(|component| required.contains(component))
        {
            continue;
        }
        if source.resource_ledger.iter().any(|before| {
            before.coordinate == after.coordinate && before.proof_artifact == after.proof_artifact
        }) {
            return Err(RecordError::StaleAffectedProofArtifact {
                statement: after.name.clone(),
            });
        }
    }
    Ok(())
}

fn coordinate_components(coordinate: &ResourceCoordinate) -> &'static [RebuildComponent] {
    match coordinate {
        ResourceCoordinate::OperationCount => {
            &[RebuildComponent::Work, RebuildComponent::OperationMix]
        }
        ResourceCoordinate::LinkPayload(_) => {
            &[RebuildComponent::Traffic, RebuildComponent::PerLinkPayload]
        }
        ResourceCoordinate::MessageCount(_) => &[RebuildComponent::Messages],
        ResourceCoordinate::StorePeakResidence(_) => &[
            RebuildComponent::PeakResidence,
            RebuildComponent::PerStorePeak,
        ],
        ResourceCoordinate::Makespan => &[RebuildComponent::Makespan],
        ResourceCoordinate::AugmentedWeightedSpan | ResourceCoordinate::Span => {
            &[RebuildComponent::Span]
        }
        ResourceCoordinate::Work => &[RebuildComponent::Work],
        ResourceCoordinate::Overlap => &[RebuildComponent::Overlap],
        ResourceCoordinate::Workspace => &[RebuildComponent::Workspace],
        ResourceCoordinate::Footprint => &[RebuildComponent::Footprint],
        ResourceCoordinate::CriticalPath => &[RebuildComponent::CriticalPath],
        ResourceCoordinate::TransactionGranularity => &[RebuildComponent::TransactionGranularity],
        ResourceCoordinate::RepresentationSize => &[RebuildComponent::RepresentationSize],
        ResourceCoordinate::OperationMix => &[RebuildComponent::OperationMix],
        ResourceCoordinate::ServiceRate => &[RebuildComponent::Rates],
        ResourceCoordinate::Tolerance => &[RebuildComponent::Tolerance],
        ResourceCoordinate::Other(_) => &[],
    }
}

fn validate_artifact(artifact: &ArtifactRef) -> Result<(), RecordError> {
    if artifact.name.trim().is_empty() {
        return Err(RecordError::EmptyName("artifact"));
    }
    validate_digest(&artifact.name, artifact.fingerprint)
}

fn validate_digest(name: &str, digest: Digest) -> Result<(), RecordError> {
    if digest == Digest::ZERO {
        Err(RecordError::ZeroFingerprint(name.to_owned()))
    } else {
        Ok(())
    }
}

fn validate_movement(movement: &MovementDeclaration) -> Result<(), RecordError> {
    match movement {
        MovementDeclaration::NotModeled { rationale } => {
            if rationale.trim().is_empty() {
                Err(RecordError::EmptyRationale("movement declaration"))
            } else {
                Ok(())
            }
        }
        MovementDeclaration::Declared(movement) => {
            for artifact in [
                &movement.hierarchy_signature,
                &movement.boundary_placements,
                &movement.compute_placement_requirements,
                &movement.transfer_placement_requirements,
                &movement.residence_plan,
            ] {
                validate_artifact(artifact)?;
            }
            Ok(())
        }
    }
}

fn validate_requirement(
    kind: &'static str,
    requirement: &RequirementDeclaration,
) -> Result<(), RecordError> {
    match requirement {
        RequirementDeclaration::Required(artifact) => validate_artifact(artifact),
        RequirementDeclaration::NotApplicable { rationale } => {
            if rationale.trim().is_empty() {
                Err(RecordError::EmptyRationale(kind))
            } else {
                Ok(())
            }
        }
    }
}

fn validate_execution_family(family: &ExecutionFamilyDeclaration) -> Result<(), RecordError> {
    match family {
        ExecutionFamilyDeclaration::MachineOpen {
            compatible_assignment_schema,
        } => validate_artifact(compatible_assignment_schema),
        ExecutionFamilyDeclaration::MachineBound {
            configured_machine,
            legal_binding,
            timed_execution_family,
            ..
        } => {
            validate_artifact(configured_machine)?;
            validate_artifact(legal_binding)?;
            validate_artifact(timed_execution_family)
        }
    }
}

fn validate_proof_entry(
    record: &DeclaredImplementationRecord,
    declarations: Digest,
    entry: &ProofLedgerEntry,
) -> Result<(), RecordError> {
    if entry.name.trim().is_empty() {
        return Err(RecordError::EmptyName("proof ledger entry"));
    }
    match (entry.mathematical_status, entry.proof_artifact) {
        (MathematicalStatus::Open, Some(_)) => {
            return Err(RecordError::OpenProofHasArtifact {
                entry: entry.name.clone(),
            });
        }
        (MathematicalStatus::Open, None) => {}
        (_, None) => {
            return Err(RecordError::ProvedEntryMissingArtifact {
                entry: entry.name.clone(),
            });
        }
        (_, Some(artifact)) => validate_digest(&entry.name, artifact)?,
    }
    let expected = match entry.subject {
        LedgerSubject::SemanticTarget => record.semantic_target.fingerprint,
        LedgerSubject::ExecutionSystem => record.execution_system.fingerprint,
        LedgerSubject::Declarations => declarations,
    };
    if entry.subject_fingerprint != expected {
        return Err(RecordError::ProofSubjectMismatch {
            entry: entry.name.clone(),
        });
    }
    Ok(())
}

fn validate_statement(
    statement: &QuantitativeStatement,
    declarations: Digest,
    machine_open: bool,
) -> Result<(), RecordError> {
    if statement.name.trim().is_empty() {
        return Err(RecordError::EmptyName("quantitative statement"));
    }
    if statement.unit.trim().is_empty() {
        return Err(RecordError::EmptyUnit {
            statement: statement.name.clone(),
        });
    }
    match &statement.value {
        QuantityExpression::Interval { lower, upper } if lower > upper => {
            return Err(RecordError::InvalidQuantityExpression {
                statement: statement.name.clone(),
            });
        }
        QuantityExpression::Symbolic(expression) if expression.trim().is_empty() => {
            return Err(RecordError::InvalidQuantityExpression {
                statement: statement.name.clone(),
            });
        }
        _ => {}
    }
    if statement.subject_declarations != declarations {
        return Err(RecordError::StaleQuantitativeStatement {
            statement: statement.name.clone(),
        });
    }
    if statement.proof_artifact == Digest::ZERO {
        return Err(RecordError::MissingQuantitativeProof {
            statement: statement.name.clone(),
        });
    }
    if machine_open
        && matches!(
            statement.coordinate,
            ResourceCoordinate::Makespan | ResourceCoordinate::AugmentedWeightedSpan
        )
        && matches!(
            statement.value,
            QuantityExpression::Exact(_) | QuantityExpression::Interval { .. }
        )
    {
        return Err(RecordError::MachineOpenTimingCoordinate {
            statement: statement.name.clone(),
        });
    }
    Ok(())
}

fn validate_exact_plan(ledger: &ExactPlanLedger, declarations: Digest) -> Result<(), RecordError> {
    if ledger.subject_declarations != declarations {
        return Err(RecordError::ExactPlanLedgerSubjectMismatch);
    }
    if ledger.derivation_artifact == Digest::ZERO {
        return Err(RecordError::ExactPlanLedgerMissingDerivation);
    }
    if ledger
        .link_payloads
        .keys()
        .ne(ledger.link_message_counts.keys())
    {
        return Err(RecordError::LinkLedgerKeyMismatch);
    }
    Ok(())
}

fn add_requirement_component(
    components: &mut BTreeSet<RecordComponent>,
    requirement: &RequirementDeclaration,
    component: RecordComponent,
) {
    if matches!(requirement, RequirementDeclaration::Required(_)) {
        components.insert(component);
    }
}

fn canonical_artifact(canonical: &mut CanonicalBytes, prefix: &str, artifact: &ArtifactRef) {
    canonical.field_str(&format!("{prefix}_name"), &artifact.name);
    canonical.field_digest(&format!("{prefix}_fingerprint"), artifact.fingerprint);
}

fn canonical_movement(canonical: &mut CanonicalBytes, movement: &MovementDeclaration) {
    match movement {
        MovementDeclaration::NotModeled { rationale } => {
            canonical.field_str("movement_kind", "not-modeled");
            canonical.field_str("movement_rationale", rationale);
        }
        MovementDeclaration::Declared(movement) => {
            canonical.field_str("movement_kind", "declared");
            canonical_artifact(canonical, "hierarchy", &movement.hierarchy_signature);
            canonical_artifact(canonical, "boundaries", &movement.boundary_placements);
            canonical_artifact(
                canonical,
                "compute_placements",
                &movement.compute_placement_requirements,
            );
            canonical_artifact(
                canonical,
                "transfer_requirements",
                &movement.transfer_placement_requirements,
            );
            canonical_artifact(canonical, "residence", &movement.residence_plan);
        }
    }
}

fn canonical_requirement(
    canonical: &mut CanonicalBytes,
    prefix: &str,
    requirement: &RequirementDeclaration,
) {
    match requirement {
        RequirementDeclaration::Required(artifact) => {
            canonical.field_str(&format!("{prefix}_kind"), "required");
            canonical_artifact(canonical, prefix, artifact);
        }
        RequirementDeclaration::NotApplicable { rationale } => {
            canonical.field_str(&format!("{prefix}_kind"), "not-applicable");
            canonical.field_str(&format!("{prefix}_rationale"), rationale);
        }
    }
}

fn canonical_execution_family(canonical: &mut CanonicalBytes, family: &ExecutionFamilyDeclaration) {
    match family {
        ExecutionFamilyDeclaration::MachineOpen {
            compatible_assignment_schema,
        } => {
            canonical.field_str("family_kind", "machine-open");
            canonical_artifact(canonical, "assignment_schema", compatible_assignment_schema);
        }
        ExecutionFamilyDeclaration::MachineBound {
            configured_machine,
            legal_binding,
            timed_execution_family,
            known_execution_count,
        } => {
            canonical.field_str("family_kind", "machine-bound");
            canonical_artifact(canonical, "configured_machine", configured_machine);
            canonical_artifact(canonical, "legal_binding", legal_binding);
            canonical_artifact(canonical, "timed_family", timed_execution_family);
            canonical.field_bool("known_execution_count", known_execution_count.is_some());
            if let Some(count) = known_execution_count {
                canonical.field_u64("execution_count", *count);
            }
        }
    }
}

fn canonical_proof_entry(canonical: &mut CanonicalBytes, index: usize, entry: &ProofLedgerEntry) {
    let prefix = format!("proof_{index}");
    canonical.field_str(&format!("{prefix}_name"), &entry.name);
    canonical.field_str(
        &format!("{prefix}_subject"),
        ledger_subject_name(entry.subject),
    );
    canonical.field_digest(&format!("{prefix}_subject_id"), entry.subject_fingerprint);
    canonical.field_str(
        &format!("{prefix}_status"),
        mathematical_status_name(entry.mathematical_status),
    );
    canonical.field_str(
        &format!("{prefix}_evidence"),
        evidence_source_name(entry.evidence_source),
    );
    canonical.field_bool(
        &format!("{prefix}_has_artifact"),
        entry.proof_artifact.is_some(),
    );
    if let Some(artifact) = entry.proof_artifact {
        canonical.field_digest(&format!("{prefix}_artifact"), artifact);
    }
}

fn canonical_statement(
    canonical: &mut CanonicalBytes,
    index: usize,
    statement: &QuantitativeStatement,
) {
    let prefix = format!("statement_{index}");
    canonical.field_str(&format!("{prefix}_name"), &statement.name);
    canonical.field_str(
        &format!("{prefix}_coordinate"),
        &coordinate_name(&statement.coordinate),
    );
    canonical_quantity(canonical, &prefix, &statement.value);
    canonical.field_str(&format!("{prefix}_unit"), &statement.unit);
    canonical.field_str(
        &format!("{prefix}_kind"),
        quantitative_kind_name(statement.kind),
    );
    canonical.field_str(
        &format!("{prefix}_evidence"),
        evidence_source_name(statement.evidence_source),
    );
    canonical.field_digest(&format!("{prefix}_proof"), statement.proof_artifact);
    canonical.field_digest(&format!("{prefix}_subject"), statement.subject_declarations);
}

fn canonical_quantity(canonical: &mut CanonicalBytes, prefix: &str, value: &QuantityExpression) {
    match value {
        QuantityExpression::Exact(value) => {
            canonical.field_str(&format!("{prefix}_value_kind"), "exact");
            canonical_rational(canonical, prefix, *value);
        }
        QuantityExpression::Interval { lower, upper } => {
            canonical.field_str(&format!("{prefix}_value_kind"), "interval");
            canonical_rational(canonical, &format!("{prefix}_lower"), *lower);
            canonical_rational(canonical, &format!("{prefix}_upper"), *upper);
        }
        QuantityExpression::Symbolic(expression) => {
            canonical.field_str(&format!("{prefix}_value_kind"), "symbolic");
            canonical.field_str(&format!("{prefix}_expression"), expression);
        }
    }
}

fn canonical_rational(canonical: &mut CanonicalBytes, prefix: &str, value: Rational) {
    canonical.field_bytes(
        &format!("{prefix}_numerator"),
        &value.numerator().to_be_bytes(),
    );
    canonical.field_bytes(
        &format!("{prefix}_denominator"),
        &value.denominator().to_be_bytes(),
    );
}

fn canonical_exact_plan(canonical: &mut CanonicalBytes, ledger: &ExactPlanLedger) {
    canonical.field_bool("has_exact_plan", true);
    canonical.field_digest("plan_subject", ledger.subject_declarations);
    canonical.field_digest("plan_derivation", ledger.derivation_artifact);
    canonical.field_bytes("plan_operations", &ledger.operation_count.to_be_bytes());
    canonical_map(canonical, "plan_payload", &ledger.link_payloads);
    canonical_map(canonical, "plan_messages", &ledger.link_message_counts);
    canonical_map(canonical, "plan_peaks", &ledger.store_peak_reserved);
    canonical_rational(canonical, "plan_makespan", ledger.constructed_makespan.0);
}

fn canonical_map(canonical: &mut CanonicalBytes, prefix: &str, values: &BTreeMap<String, u128>) {
    canonical.field_u64(&format!("{prefix}_count"), usize_to_u64(values.len()));
    for (index, (name, value)) in values.iter().enumerate() {
        canonical.field_str(&format!("{prefix}_{index}_name"), name);
        canonical.field_bytes(&format!("{prefix}_{index}_value"), &value.to_be_bytes());
    }
}

fn transformation_certificate_fingerprint(
    request: &TransformationRequest,
    source_record: Digest,
    transformed_record: Digest,
    source_declarations: Digest,
    transformed_declarations: Digest,
) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.implementation-transformation-certificate.v1");
    canonical.field_str("name", &request.name);
    canonical.field_digest("source_record", source_record);
    canonical.field_digest("transformed_record", transformed_record);
    canonical.field_digest("source_declarations", source_declarations);
    canonical.field_digest("transformed_declarations", transformed_declarations);
    for (index, class) in request.classes.iter().enumerate() {
        canonical.field_str(&format!("class_{index}"), transformation_class_name(*class));
    }
    for (index, component) in request.rebuilt_components.iter().enumerate() {
        canonical.field_str(
            &format!("rebuilt_{index}"),
            rebuild_component_name(*component),
        );
    }
    for (index, precondition) in request.preconditions.iter().enumerate() {
        canonical.field_str(&format!("precondition_{index}_name"), &precondition.name);
        if let PreconditionStatus::SatisfiedBy(artifact) = precondition.status {
            canonical.field_digest(&format!("precondition_{index}_artifact"), artifact);
        }
    }
    canonical.field_digest("semantic_proof", request.semantic_proof.certificate_id);
    canonical.field_digest("semantic_target", request.semantic_proof.semantic_target);
    canonical.field_digest("input_domain", request.semantic_proof.input_domain);
    canonical.field_digest(
        "transformed_execution",
        request.semantic_proof.transformed_execution,
    );
    canonical.field_bool("safe_on_domain", request.semantic_proof.safe_on_domain);
    canonical_rational(
        &mut canonical,
        "semantic_tolerance",
        request.semantic_proof.tolerance_upper_bound,
    );
    canonical_rational(
        &mut canonical,
        "tolerance_budget",
        request.semantic_proof.tolerance_budget,
    );
    canonical.field_str(
        "semantic_evidence",
        evidence_source_name(request.semantic_proof.evidence_source),
    );
    canonical.finish()
}

const fn ledger_subject_name(subject: LedgerSubject) -> &'static str {
    match subject {
        LedgerSubject::SemanticTarget => "semantic-target",
        LedgerSubject::ExecutionSystem => "execution-system",
        LedgerSubject::Declarations => "declarations",
    }
}

const fn mathematical_status_name(status: MathematicalStatus) -> &'static str {
    match status {
        MathematicalStatus::Exact => "exact",
        MathematicalStatus::LowerBound => "lower-bound",
        MathematicalStatus::UpperBound => "upper-bound",
        MathematicalStatus::Interval => "interval",
        MathematicalStatus::Open => "open",
    }
}

const fn evidence_source_name(source: EvidenceSource) -> &'static str {
    match source {
        EvidenceSource::TrustedDefinition => "trusted-definition",
        EvidenceSource::DerivedProof => "derived-proof",
        EvidenceSource::ExternalProof => "external-proof",
        EvidenceSource::Assumption => "assumption",
        EvidenceSource::Calibration => "calibration",
        EvidenceSource::Measurement => "measurement",
    }
}

const fn quantitative_kind_name(kind: QuantitativeKind) -> &'static str {
    match kind {
        QuantitativeKind::ExactIdentity => "exact-identity",
        QuantitativeKind::LowerBound => "lower-bound",
        QuantitativeKind::UpperBound => "upper-bound",
        QuantitativeKind::AsymptoticResult => "asymptotic-result",
        QuantitativeKind::ModelApproximation => "model-approximation",
        QuantitativeKind::CalibratedQuantity => "calibrated-quantity",
        QuantitativeKind::EmpiricalObservation => "empirical-observation",
    }
}

fn coordinate_name(coordinate: &ResourceCoordinate) -> String {
    match coordinate {
        ResourceCoordinate::OperationCount => "operation-count".to_owned(),
        ResourceCoordinate::LinkPayload(link) => format!("link-payload:{link}"),
        ResourceCoordinate::MessageCount(link) => format!("message-count:{link}"),
        ResourceCoordinate::StorePeakResidence(store) => format!("store-peak:{store}"),
        ResourceCoordinate::Makespan => "makespan".to_owned(),
        ResourceCoordinate::AugmentedWeightedSpan => "augmented-weighted-span".to_owned(),
        ResourceCoordinate::Work => "work".to_owned(),
        ResourceCoordinate::Span => "span".to_owned(),
        ResourceCoordinate::Overlap => "overlap".to_owned(),
        ResourceCoordinate::Workspace => "workspace".to_owned(),
        ResourceCoordinate::Footprint => "footprint".to_owned(),
        ResourceCoordinate::CriticalPath => "critical-path".to_owned(),
        ResourceCoordinate::TransactionGranularity => "transaction-granularity".to_owned(),
        ResourceCoordinate::RepresentationSize => "representation-size".to_owned(),
        ResourceCoordinate::OperationMix => "operation-mix".to_owned(),
        ResourceCoordinate::ServiceRate => "service-rate".to_owned(),
        ResourceCoordinate::Tolerance => "tolerance".to_owned(),
        ResourceCoordinate::Other(name) => format!("other:{name}"),
    }
}

const fn transformation_class_name(class: TransformationClass) -> &'static str {
    match class {
        TransformationClass::Scheduling => "scheduling",
        TransformationClass::Structural => "structural",
        TransformationClass::Storage => "storage",
        TransformationClass::PlacementAndLayout => "placement-and-layout",
        TransformationClass::Numerical => "numerical",
    }
}

const fn rebuild_component_name(component: RebuildComponent) -> &'static str {
    match component {
        RebuildComponent::Dependencies => "dependencies",
        RebuildComponent::Span => "span",
        RebuildComponent::Overlap => "overlap",
        RebuildComponent::PeakResidence => "peak-residence",
        RebuildComponent::Makespan => "makespan",
        RebuildComponent::Actions => "actions",
        RebuildComponent::Materializations => "materializations",
        RebuildComponent::Work => "work",
        RebuildComponent::Traffic => "traffic",
        RebuildComponent::Messages => "messages",
        RebuildComponent::Workspace => "workspace",
        RebuildComponent::Footprint => "footprint",
        RebuildComponent::CriticalPath => "critical-path",
        RebuildComponent::Placement => "placement",
        RebuildComponent::PerStorePeak => "per-store-peak",
        RebuildComponent::PerLinkPayload => "per-link-payload",
        RebuildComponent::TransactionGranularity => "transaction-granularity",
        RebuildComponent::RepresentationSize => "representation-size",
        RebuildComponent::OperationMix => "operation-mix",
        RebuildComponent::Rates => "rates",
        RebuildComponent::Tolerance => "tolerance",
    }
}

fn usize_to_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn digest(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    fn artifact(name: &str) -> ArtifactRef {
        ArtifactRef {
            name: name.to_owned(),
            fingerprint: digest(name),
        }
    }

    fn required(name: &str) -> RequirementDeclaration {
        RequirementDeclaration::Required(artifact(name))
    }

    fn proof(
        name: &str,
        subject: LedgerSubject,
        subject_fingerprint: Digest,
        artifact_name: &str,
    ) -> ProofLedgerEntry {
        ProofLedgerEntry {
            name: name.to_owned(),
            subject,
            subject_fingerprint,
            mathematical_status: MathematicalStatus::Exact,
            evidence_source: EvidenceSource::DerivedProof,
            proof_artifact: Some(digest(artifact_name)),
        }
    }

    fn base_record(
        name: &str,
        execution_name: &str,
        machine_bound: bool,
    ) -> DeclaredImplementationRecord {
        let semantic_target = artifact("semantic-target");
        let input_domain = artifact("input-domain");
        let execution_system = artifact(execution_name);
        let mut record = DeclaredImplementationRecord {
            name: name.to_owned(),
            semantic_target: semantic_target.clone(),
            input_domain: input_domain.clone(),
            execution_system: execution_system.clone(),
            materialization: artifact(&format!("{name}-materialization")),
            operation_count_convention: OperationCountConvention {
                name: "scalar arithmetic".to_owned(),
                operation_unit: "operations".to_owned(),
                specification: digest("scalar-operation-convention"),
            },
            movement: MovementDeclaration::Declared(Box::new(ModeledMovement {
                hierarchy_signature: artifact("hierarchy-signature"),
                boundary_placements: artifact(&format!("{name}-boundaries")),
                compute_placement_requirements: artifact(&format!("{name}-compute-placement")),
                transfer_placement_requirements: artifact(&format!("{name}-transfer-placement")),
                residence_plan: artifact(&format!("{name}-residence")),
            })),
            resource_requirements: ResourceRequirements {
                reservation: required(&format!("{name}-reservation")),
                workspace: required(&format!("{name}-workspace")),
                allocation: required(&format!("{name}-allocation")),
                concurrency: required(&format!("{name}-concurrency")),
                renewable_resources: required(&format!("{name}-renewable")),
            },
            execution_family: if machine_bound {
                ExecutionFamilyDeclaration::MachineBound {
                    configured_machine: artifact("machine"),
                    legal_binding: artifact(&format!("{name}-binding")),
                    timed_execution_family: artifact(&format!("{name}-timed-family")),
                    known_execution_count: Some(1),
                }
            } else {
                ExecutionFamilyDeclaration::MachineOpen {
                    compatible_assignment_schema: artifact(&format!("{name}-assignment-schema")),
                }
            },
            proof_ledger: vec![
                proof(
                    "semantic target construction",
                    LedgerSubject::SemanticTarget,
                    semantic_target.fingerprint,
                    "target-proof",
                ),
                proof(
                    "execution refinement",
                    LedgerSubject::ExecutionSystem,
                    execution_system.fingerprint,
                    &format!("{name}-semantic-proof"),
                ),
            ],
            resource_ledger: Vec::new(),
            exact_plan_ledger: None,
        };
        let declarations = record.declaration_fingerprint();
        record.proof_ledger.push(proof(
            "declaration completeness",
            LedgerSubject::Declarations,
            declarations,
            &format!("{name}-declaration-proof"),
        ));
        record.resource_ledger = vec![
            QuantitativeStatement {
                name: "declared work".to_owned(),
                coordinate: ResourceCoordinate::Work,
                value: QuantityExpression::Exact(Rational::from_integer(10)),
                unit: "operations".to_owned(),
                kind: QuantitativeKind::ExactIdentity,
                evidence_source: EvidenceSource::DerivedProof,
                proof_artifact: digest(&format!("{name}-work-proof")),
                subject_declarations: declarations,
            },
            QuantitativeStatement {
                name: "host link payload".to_owned(),
                coordinate: ResourceCoordinate::LinkPayload("host-device".to_owned()),
                value: QuantityExpression::Exact(Rational::from_integer(8)),
                unit: "bytes".to_owned(),
                kind: QuantitativeKind::ExactIdentity,
                evidence_source: EvidenceSource::DerivedProof,
                proof_artifact: digest(&format!("{name}-traffic-proof")),
                subject_declarations: declarations,
            },
        ];
        if machine_bound {
            record.resource_ledger.push(QuantitativeStatement {
                name: "constructed makespan".to_owned(),
                coordinate: ResourceCoordinate::Makespan,
                value: QuantityExpression::Exact(Rational::from_integer(12)),
                unit: "time units".to_owned(),
                kind: QuantitativeKind::ExactIdentity,
                evidence_source: EvidenceSource::DerivedProof,
                proof_artifact: digest(&format!("{name}-makespan-proof")),
                subject_declarations: declarations,
            });
            record.exact_plan_ledger = Some(ExactPlanLedger {
                subject_declarations: declarations,
                derivation_artifact: digest(&format!("{name}-plan-derivation")),
                operation_count: 10,
                link_payloads: BTreeMap::from([("host-device".to_owned(), 8)]),
                link_message_counts: BTreeMap::from([("host-device".to_owned(), 2)]),
                store_peak_reserved: BTreeMap::from([("device".to_owned(), 16)]),
                constructed_makespan: Time::from_units(12),
            });
        }
        record
    }

    fn structural_request(transformed: &DeclaredImplementationRecord) -> TransformationRequest {
        let classes = BTreeSet::from([TransformationClass::Structural]);
        TransformationRequest {
            name: "certified structural rewrite".to_owned(),
            classes: classes.clone(),
            preconditions: vec![TransformationPrecondition {
                name: "registered structural rule".to_owned(),
                status: PreconditionStatus::SatisfiedBy(digest("structural-rule-proof")),
            }],
            semantic_proof: SemanticTransformationProof {
                certificate_id: digest("after-semantic-proof"),
                semantic_target: transformed.semantic_target.fingerprint,
                input_domain: transformed.input_domain.fingerprint,
                transformed_execution: transformed.execution_system.fingerprint,
                safe_on_domain: true,
                tolerance_upper_bound: Rational::ZERO,
                tolerance_budget: Rational::ZERO,
                evidence_source: EvidenceSource::DerivedProof,
            },
            rebuilt_components: required_rebuild_components(&classes),
        }
    }

    fn install_fresh_semantic_proof(record: &mut DeclaredImplementationRecord) {
        record.proof_ledger.push(proof(
            "fresh transformation refinement",
            LedgerSubject::ExecutionSystem,
            record.execution_system.fingerprint,
            "after-semantic-proof",
        ));
    }

    #[test]
    fn complete_record_fixes_every_component_for_a_full_plan_claim() {
        let record = base_record("bound-plan", "execution-before", true);
        record.validate().expect("complete valid record");
        let claim = ResourceClaim {
            name: "exact plan vector".to_owned(),
            required_components: BTreeSet::from([
                RecordComponent::ExecutionSystem,
                RecordComponent::Materialization,
                RecordComponent::OperationCountConvention,
                RecordComponent::HierarchySignature,
                RecordComponent::BoundaryPlacements,
                RecordComponent::ResidencePlan,
                RecordComponent::ReservationRequirements,
                RecordComponent::WorkspaceRequirements,
                RecordComponent::ConcurrencyRequirements,
                RecordComponent::RenewableResourceRequirements,
                RecordComponent::ProofLedger,
                RecordComponent::ResourceLedger,
                RecordComponent::ExactPlanLedger,
            ]),
        };
        assert!(matches!(
            record.resource_completeness(&claim).unwrap(),
            ResourceCompleteness::Complete(_)
        ));
    }

    #[test]
    fn explicit_not_modeled_does_not_satisfy_a_movement_claim() {
        let mut record = base_record("open", "execution-open", false);
        record.movement = MovementDeclaration::NotModeled {
            rationale: "claim has no movement coordinate".to_owned(),
        };
        let declarations = record.declaration_fingerprint();
        for entry in &mut record.proof_ledger {
            if entry.subject == LedgerSubject::Declarations {
                entry.subject_fingerprint = declarations;
            }
        }
        for statement in &mut record.resource_ledger {
            statement.subject_declarations = declarations;
        }
        let claim = ResourceClaim {
            name: "link payload".to_owned(),
            required_components: BTreeSet::from([RecordComponent::HierarchySignature]),
        };
        assert_eq!(
            record.resource_completeness(&claim).unwrap(),
            ResourceCompleteness::Incomplete {
                missing: BTreeSet::from([RecordComponent::HierarchySignature])
            }
        );
    }

    #[test]
    fn machine_open_record_rejects_numerical_makespan() {
        let mut record = base_record("open", "execution-open", false);
        let declarations = record.declaration_fingerprint();
        record.resource_ledger.push(QuantitativeStatement {
            name: "illegal machine-open makespan".to_owned(),
            coordinate: ResourceCoordinate::Makespan,
            value: QuantityExpression::Exact(Rational::from_integer(7)),
            unit: "milliseconds".to_owned(),
            kind: QuantitativeKind::ExactIdentity,
            evidence_source: EvidenceSource::DerivedProof,
            proof_artifact: digest("illegal-time-proof"),
            subject_declarations: declarations,
        });
        assert!(matches!(
            record.validate(),
            Err(RecordError::MachineOpenTimingCoordinate { .. })
        ));
    }

    #[test]
    fn changing_declarations_invalidates_old_quantitative_statements() {
        let mut record = base_record("before", "execution-before", true);
        record.materialization = artifact("changed-materialization");
        assert!(matches!(
            record.validate(),
            Err(RecordError::ProofSubjectMismatch { .. }
                | RecordError::StaleQuantitativeStatement { .. })
        ));
    }

    #[test]
    fn table_four_one_requires_every_structural_resource_field() {
        let before = base_record("before", "execution-before", true);
        let mut after = base_record("after", "execution-after", true);
        install_fresh_semantic_proof(&mut after);
        let mut request = structural_request(&after);
        request
            .rebuilt_components
            .remove(&RebuildComponent::Workspace);
        assert_eq!(
            certify_transformation(&before, &after, &request),
            Err(RecordError::MissingRebuiltComponents {
                missing: BTreeSet::from([RebuildComponent::Workspace])
            })
        );
    }

    #[test]
    fn transformation_requires_satisfied_preconditions_and_safe_fresh_semantics() {
        let before = base_record("before", "execution-before", true);
        let mut after = base_record("after", "execution-after", true);
        install_fresh_semantic_proof(&mut after);
        let mut request = structural_request(&after);
        request.preconditions[0].status = PreconditionStatus::Open;
        assert!(matches!(
            certify_transformation(&before, &after, &request),
            Err(RecordError::UnsatisfiedPrecondition { .. })
        ));
        request.preconditions[0].status =
            PreconditionStatus::SatisfiedBy(digest("structural-rule-proof"));
        request.semantic_proof.safe_on_domain = false;
        assert_eq!(
            certify_transformation(&before, &after, &request),
            Err(RecordError::UnsafeTransformedExecution)
        );
    }

    #[test]
    fn affected_resource_proof_cannot_be_carried_to_new_record() {
        let before = base_record("before", "execution-before", true);
        let mut after = base_record("after", "execution-after", true);
        install_fresh_semantic_proof(&mut after);
        let old_work_proof = before.resource_ledger[0].proof_artifact;
        after.resource_ledger[0].proof_artifact = old_work_proof;
        let request = structural_request(&after);
        assert!(matches!(
            certify_transformation(&before, &after, &request),
            Err(RecordError::StaleAffectedProofArtifact { .. })
        ));
    }

    #[test]
    fn valid_rebuilt_transformation_gets_a_stable_distinct_certificate() {
        let before = base_record("before", "execution-before", true);
        let mut after = base_record("after", "execution-after", true);
        install_fresh_semantic_proof(&mut after);
        let request = structural_request(&after);
        let first = certify_transformation(&before, &after, &request)
            .expect("fully rebuilt transformation");
        let second = certify_transformation(&before, &after, &request)
            .expect("deterministic transformation identity");
        assert_eq!(first, second);
        assert_ne!(first.source_record, first.transformed_record);
        assert_ne!(first.source_declarations, first.transformed_declarations);
    }

    #[test]
    fn exact_plan_ledger_requires_machine_binding_and_matching_link_axes() {
        let mut open = base_record("open", "execution-open", false);
        let declarations = open.declaration_fingerprint();
        open.exact_plan_ledger = Some(ExactPlanLedger {
            subject_declarations: declarations,
            derivation_artifact: digest("open-plan"),
            operation_count: 1,
            link_payloads: BTreeMap::new(),
            link_message_counts: BTreeMap::new(),
            store_peak_reserved: BTreeMap::new(),
            constructed_makespan: Time::from_units(1),
        });
        assert_eq!(
            open.validate(),
            Err(RecordError::MachineOpenExactPlanLedger)
        );

        let mut bound = base_record("bound", "execution-bound", true);
        bound
            .exact_plan_ledger
            .as_mut()
            .unwrap()
            .link_message_counts
            .insert("different-link".to_owned(), 1);
        assert_eq!(bound.validate(), Err(RecordError::LinkLedgerKeyMismatch));
    }

    #[test]
    fn proof_status_and_evidence_provenance_are_independent() {
        let mut record = base_record("measured", "execution-measured", true);
        let declarations = record.declaration_fingerprint();
        record.resource_ledger.push(QuantitativeStatement {
            name: "measured runtime".to_owned(),
            coordinate: ResourceCoordinate::Other("measured-runtime".to_owned()),
            value: QuantityExpression::Exact(Rational::new(25, 2).unwrap()),
            unit: "milliseconds".to_owned(),
            kind: QuantitativeKind::EmpiricalObservation,
            evidence_source: EvidenceSource::Measurement,
            proof_artifact: digest("measurement-record"),
            subject_declarations: declarations,
        });
        record
            .validate()
            .expect("measurement is valid provenance, not a theorem status");
    }

    #[test]
    fn semantic_upper_bound_above_budget_does_not_certify_transformation() {
        let before = base_record("before", "execution-before", true);
        let mut after = base_record("after", "execution-after", true);
        install_fresh_semantic_proof(&mut after);
        let mut request = structural_request(&after);
        request.semantic_proof.tolerance_upper_bound = Rational::from_integer(2);
        request.semantic_proof.tolerance_budget = Rational::from_integer(1);
        assert_eq!(
            certify_transformation(&before, &after, &request),
            Err(RecordError::ToleranceBudgetExceeded)
        );
    }

    #[test]
    fn transformed_exact_plan_needs_a_fresh_derivation() {
        let before = base_record("before", "execution-before", true);
        let mut after = base_record("after", "execution-after", true);
        install_fresh_semantic_proof(&mut after);
        after
            .exact_plan_ledger
            .as_mut()
            .unwrap()
            .derivation_artifact = before
            .exact_plan_ledger
            .as_ref()
            .unwrap()
            .derivation_artifact;
        let request = structural_request(&after);
        assert_eq!(
            certify_transformation(&before, &after, &request),
            Err(RecordError::StaleExactPlanDerivation)
        );
    }

    #[test]
    fn multiple_transformation_classes_take_the_union_of_table_four_one() {
        let classes = BTreeSet::from([
            TransformationClass::Structural,
            TransformationClass::Storage,
        ]);
        assert_eq!(
            required_rebuild_components(&classes),
            BTreeSet::from([
                RebuildComponent::Actions,
                RebuildComponent::Materializations,
                RebuildComponent::Work,
                RebuildComponent::Traffic,
                RebuildComponent::Messages,
                RebuildComponent::Workspace,
                RebuildComponent::Footprint,
                RebuildComponent::CriticalPath,
            ])
        );
    }
}

#[cfg(test)]
mod m4b_tests {
    use super::*;
    use ritl_analysis::ActionPoset;
    use ritl_bounds::{ByteRate, Rational, Time};
    use ritl_hash::sha256;
    use ritl_hir::ActionId;

    fn digest(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    fn fusion_evidence() -> ExactFusionEvidence {
        ExactFusionEvidence {
            source_safety_certificate: digest("source-safe"),
            transition_composition_certificate: digest("composition"),
            state_space_unchanged: true,
            encoder_unchanged: true,
            decoder_unchanged: true,
            unfused_transitions_unchanged: true,
            exact_under_numerical_contract: true,
        }
    }

    #[test]
    fn exact_fusion_accepts_a_cover_and_rejects_a_non_cover() {
        let chain =
            ActionPoset::from_predecessors(vec![vec![], vec![ActionId(0)], vec![ActionId(1)]])
                .expect("chain");
        let exact = certify_exact_fusion(&chain, 0, 1, &fusion_evidence()).expect("cover");
        assert_eq!(exact.value.predecessors.len(), 2);
        assert!(matches!(
            certify_exact_fusion(&chain, 0, 2, &fusion_evidence()),
            Err(FusionError::NotCoverRelation {
                intervening_action: 1
            })
        ));
    }

    #[test]
    fn fusion_rebuilds_plan_ledger_exactly() {
        let exact = rebuild_fusion_plan_ledger(
            &FusionPlanHypotheses {
                intermediate_single_consumer: true,
                intermediate_unobserved: true,
                intermediate_internalized: true,
                fully_specified_source_plan: true,
                fully_specified_transformed_plan: true,
            },
            100,
            20,
            30,
            40,
            &[FusionLinkLedgerInput {
                link: "memory".into(),
                original_payload: 1000,
                original_messages: 10,
                removed_intermediate_transfers: 2,
                intermediate_bytes: 100,
                added_payload: 20,
                added_messages: 1,
            }],
        )
        .expect("ledger");
        assert_eq!(exact.value.transformed_operation_count, 90);
        assert_eq!(exact.value.links[0].transformed_payload, 820);
        assert_eq!(exact.value.links[0].transformed_messages, 9);
    }

    #[test]
    fn fusion_can_break_capacity_as_in_counterexample_4_7() {
        let effect = analyze_fusion_capacity(4, 4, 4, 0, 0, 8, 8)
            .expect("capacity")
            .value;
        assert_eq!((effect.unfused_peak, effect.fused_peak), (8, 16));
        assert!(effect.unfused_feasible);
        assert!(!effect.fused_feasible);
    }

    #[test]
    fn finite_tiling_checks_reconstruction_on_every_admitted_case() {
        let same = digest("result");
        let declaration = FiniteTilingDeclaration {
            tile_names: vec!["left".into(), "right".into()],
            extractor_artifacts: vec![digest("extract-left"), digest("extract-right")],
            tile_map_artifacts: vec![digest("map-left"), digest("map-right")],
            reconstruction_artifact: digest("reconstruct"),
            numerical_contract: digest("contract"),
            cases: vec![FiniteTilingCase {
                admitted_input: digest("input"),
                reference_output: same,
                reconstructed_output: same,
            }],
            required_dependencies_present: true,
            transformed_execution_safe: true,
            safety_certificate: digest("safe"),
        };
        assert_eq!(
            certify_finite_exact_tiling(&declaration)
                .expect("tiling")
                .value
                .checked_admitted_inputs,
            1
        );
    }

    #[test]
    fn binary32_reassociation_is_not_silently_exact() {
        let result = assess_binary32_reduction_tiling(
            [
                16_777_216.0_f32.to_bits(),
                1.0_f32.to_bits(),
                (-16_777_216.0_f32).to_bits(),
            ],
            Binary32Association::Left,
            Binary32Association::Right,
            None,
        );
        assert!(matches!(
            result,
            ReductionTilingAssessment::RequiresPositiveTolerance { .. }
        ));
    }

    #[test]
    fn stencil_ledger_matches_example_formula() {
        let ledger = stencil_tiling_exact_ledger(10, 4, 4)
            .expect("stencil")
            .value;
        assert_eq!(ledger.tile_count, 3);
        assert_eq!(ledger.payload_bytes, 92);
        assert_eq!(ledger.message_count, 6);
        assert_eq!(ledger.launch_count, 3);
        assert_eq!(ledger.tile_footprint_bytes, 36);
        let service = stencil_affine_service(
            &ledger,
            Time::from_units(1),
            ByteRate::new(4, 1).expect("rate"),
        )
        .expect("model");
        assert_eq!(service.value, Time::from_units(29));
    }

    fn rematerialization_evidence() -> RematerializationEvidence {
        RematerializationEvidence {
            source_action_semantics: digest("action-a"),
            repeated_action_semantics: digest("action-a-repeat"),
            source_pure: true,
            source_deterministic: true,
            same_numerical_map: true,
            same_input_values: true,
            inputs_available: true,
            new_dependencies_safe: true,
            no_hidden_state: true,
            no_side_effects: true,
            transformed_safety_certificate: digest("safe-remat"),
        }
    }

    #[test]
    fn rematerialization_requires_purity_and_rebuilds_traffic() {
        assert!(certify_exact_rematerialization(&rematerialization_evidence()).is_ok());
        let mut impure = rematerialization_evidence();
        impure.source_pure = false;
        assert!(matches!(
            certify_exact_rematerialization(&impure),
            Err(RematerializationError::SourceNotPure)
        ));
        let full =
            rebuild_rematerialization_plan_ledger(100, 1000, 20, 100, 10, false).expect("full");
        let shared =
            rebuild_rematerialization_plan_ledger(100, 1000, 20, 100, 10, true).expect("shared");
        assert_eq!(
            (
                full.value.transformed_operation_count,
                full.value.transformed_payload
            ),
            (120, 810)
        );
        assert_eq!(shared.value.transformed_payload, 910);
    }

    #[test]
    fn rematerialization_break_even_is_only_a_model_approximation() {
        let model = serial_rematerialization_break_even(
            &SerialRematerializationHypotheses {
                exposed_serial_phase: true,
                same_exclusive_affine_interface: true,
                recomputation_inputs_already_resident: true,
                no_other_path_changes: true,
            },
            Time::from_units(4),
            Time::from_units(1),
            8,
            ByteRate::new(8, 1).expect("rate"),
        )
        .expect("model");
        assert_eq!(model.value.avoided_transfer_service, Time::from_units(4));
        assert!(!model.value.rematerialization_favored);
    }

    #[test]
    fn layout_requires_injection_and_a_complete_conjugacy_boundary() {
        let duplicate = PhysicalLayout {
            offsets: vec![0, 0],
            addressable_unit: "byte".into(),
        };
        assert!(matches!(
            validate_physical_layout(&duplicate),
            Err(LayoutError::DuplicateOffset { .. })
        ));
        let layout = PhysicalLayout {
            offsets: vec![0, 4, 8],
            addressable_unit: "byte".into(),
        };
        let evidence = LayoutConjugacyEvidence {
            state_bijection: digest("H"),
            inverse_map: digest("H-inverse"),
            transformed_safety_certificate: digest("layout-safe"),
            source_execution_safe: true,
            map_is_bijective: true,
            inverse_checked: true,
            encoder_conjugated: true,
            every_action_conjugated: true,
            every_producer_consumer_updated: false,
            every_transfer_updated: true,
            decoder_conjugated: true,
            transformed_execution_safe: true,
        };
        assert!(matches!(
            certify_exact_layout_conjugacy(&layout, &evidence),
            Err(LayoutError::IncompleteSemanticBoundary)
        ));
    }

    #[test]
    fn row_padding_and_packing_use_exact_alignment_ledgers() {
        let row = row_padded_layout(3, 5, 4, 16).expect("rows").value;
        assert_eq!(
            (row.row_stride_bytes, row.footprint_bytes, row.padding_bytes),
            (32, 96, 36)
        );
        let packed = packed_quantized_footprint(10, 4, 3, 8)
            .expect("packing")
            .value;
        assert_eq!(
            (
                packed.packed_payload_bytes,
                packed.unaligned_bytes,
                packed.aligned_footprint_bytes
            ),
            (5, 8, 8)
        );
    }

    fn domain_evidence() -> ReachableDomainEvidence {
        ReachableDomainEvidence {
            exact_reachable_domain: digest("exact-domain"),
            transformed_reachable_domain: digest("transformed-domain"),
            local_error_certificates: vec![digest("eta1"), digest("eta2"), digest("eta3")],
            lipschitz_certificates: vec![digest("l1"), digest("l2"), digest("l3")],
            domains_cover_both_executions: true,
            norm_chain_compatible: true,
        }
    }

    #[test]
    fn numerical_error_bound_matches_example_4_16() {
        let errors = [
            Rational::new(1, 100).expect("eta1"),
            Rational::new(2, 100).expect("eta2"),
            Rational::new(5, 1000).expect("eta3"),
        ];
        let lipschitz = [
            Rational::from_integer(1),
            Rational::from_integer(3),
            Rational::from_integer(2),
        ];
        let bound =
            propagate_numerical_error(&errors, &lipschitz, &domain_evidence()).expect("bound");
        assert_eq!(bound.value, Rational::new(105, 1000).expect("expected"));
        assert!(matches!(
            assess_numerical_budget(bound.value, Rational::new(1, 10).expect("budget")),
            NumericalBudgetAssessment::InsufficientCertificate { .. }
        ));
    }

    #[test]
    fn numerical_error_requires_reachable_domain_coverage() {
        let mut evidence = domain_evidence();
        evidence.domains_cover_both_executions = false;
        assert!(matches!(
            propagate_numerical_error(
                &[Rational::ZERO; 3],
                &[Rational::from_integer(1); 3],
                &evidence
            ),
            Err(NumericalError::DomainCoverageNotProved)
        ));
    }
}

#[cfg(test)]
mod m4c_tests {
    use super::*;
    use ritl_bounds::Rational;
    use ritl_hash::sha256;

    fn digest(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    #[test]
    fn directed_discrepancy_uses_sup_sup_inf_and_is_one_sided() {
        let declaration = FiniteDirectedDiscrepancyDeclaration {
            domain: digest("domain"),
            observable_space: digest("outputs"),
            transformed_execution: digest("new"),
            reference_execution: digest("old"),
            transformed_safe_on_domain: true,
            reference_safe_on_domain: true,
            exact_finite_enumeration_artifact: digest("enumeration"),
            cases: vec![FiniteObservableCase {
                input: digest("x"),
                transformed_outputs: vec![digest("z0"), digest("z1")],
                reference_outputs: vec![digest("y0"), digest("y1")],
                distances: vec![
                    Rational::from_integer(0),
                    Rational::from_integer(4),
                    Rational::from_integer(3),
                    Rational::from_integer(1),
                ],
            }],
        };
        let discrepancy =
            finite_directed_observational_discrepancy(&declaration).expect("finite discrepancy");
        assert_eq!(discrepancy.value, Rational::from_integer(1));
        assert_eq!(discrepancy.witnesses[0].transformed_output_index, 1);
    }

    #[test]
    fn pseudometric_error_composition_returns_an_upper_bound() {
        let e0 = digest("e0");
        let e1 = digest("e1");
        let e2 = digest("e2");
        let domain = digest("domain");
        let steps = [
            RelativeDiscrepancyCertificate {
                reference_execution: e0,
                transformed_execution: e1,
                domain,
                transformed_safe_on_domain: true,
                upper_bound: Rational::new(1, 10).expect("eta1"),
                certificate_artifact: digest("relative1"),
            },
            RelativeDiscrepancyCertificate {
                reference_execution: e1,
                transformed_execution: e2,
                domain,
                transformed_safe_on_domain: true,
                upper_bound: Rational::new(1, 5).expect("eta2"),
                certificate_artifact: digest("relative2"),
            },
        ];
        let evidence = PseudometricEvidence {
            observable_space: digest("outputs"),
            triangle_inequality_certified: true,
            certificate_artifact: digest("triangle"),
        };
        let bound = compose_transformation_error(
            e0,
            domain,
            Rational::new(1, 20).expect("epsilon0"),
            true,
            &steps,
            &evidence,
        )
        .expect("composition");
        assert_eq!(bound.value, Rational::new(7, 20).expect("sum"));
        let mut not_metric = evidence;
        not_metric.triangle_inequality_certified = false;
        assert!(matches!(
            compose_transformation_error(e0, domain, Rational::ZERO, true, &steps, &not_metric),
            Err(DiscrepancyError::PseudometricNotCertified)
        ));
    }

    fn declarations() -> ComparabilityDeclarations {
        ComparabilityDeclarations {
            semantic_graph: digest("semantic"),
            parameter_valuation: digest("parameters"),
            input_domain: digest("domain"),
            numerical_contract_and_budget: digest("numerical"),
            hardware_model: digest("hardware"),
            boundary_placements: digest("boundary"),
            workload: digest("workload"),
            accounting_conventions: digest("accounting"),
        }
    }

    fn axes() -> Vec<ResourceAxis> {
        ["M", "Q", "F", "N"]
            .into_iter()
            .map(|name| ResourceAxis {
                name: name.into(),
                unit: "normalized".into(),
            })
            .collect()
    }

    fn node(name: &str, values: [u128; 4], declarations: Digest) -> TransformationGraphNode {
        TransformationGraphNode {
            id: digest(&format!("node-{name}")),
            implementation_record: digest(&format!("record-{name}")),
            feasible_plan: digest(&format!("plan-{name}")),
            comparability_declarations: declarations,
            admissibility_artifact: digest(&format!("admissible-{name}")),
            feasibility_artifact: digest(&format!("feasible-{name}")),
            fully_specified_plan: true,
            resources: JointExactResourceVector {
                axes: axes(),
                values: values.map(Rational::from_integer).to_vec(),
                jointly_attained_derivation: digest(&format!("vector-{name}")),
            },
        }
    }

    fn exercise_graph() -> CertifiedTransformationGraph {
        let declarations = declarations();
        let declaration_id = declarations.fingerprint();
        certify_transformation_graph(
            declarations,
            vec![
                node("A", [11, 24, 9, 2], declaration_id),
                node("B", [14, 0, 8, 0], declaration_id),
                node("C", [8, 12, 11, 4], declaration_id),
                node("D", [12, 24, 10, 3], declaration_id),
                node("E", [8, 0, 15, 0], declaration_id),
            ],
            Vec::new(),
        )
        .expect("graph")
        .value
    }

    #[test]
    fn pareto_frontier_matches_exercise_4_10() {
        let graph = exercise_graph();
        let result = certify_safe_pareto_pruning(
            &graph,
            &MonotoneObjectiveEvidence {
                objective: digest("J"),
                coordinatewise_nondecreasing: true,
                monotonicity_artifact: digest("J-monotone"),
            },
        )
        .expect("Pareto")
        .value;
        assert_eq!(result.dominated, vec![digest("node-D")]);
        assert_eq!(
            result.frontier,
            ["A", "B", "C", "E"].map(|name| digest(&format!("node-{name}")))
        );
        assert_eq!(result.dominators[&digest("node-D")], vec![digest("node-A")]);
    }

    #[test]
    fn graph_rejects_partial_or_incomparable_nodes() {
        let declarations = declarations();
        let declaration_id = declarations.fingerprint();
        let mut partial = node("partial", [1, 1, 1, 1], declaration_id);
        partial.fully_specified_plan = false;
        assert!(matches!(
            certify_transformation_graph(declarations.clone(), vec![partial], Vec::new()),
            Err(TransformationGraphError::InfeasibleOrPartialPlan { node: 0 })
        ));
        let mut incomparable = node("other", [1, 1, 1, 1], declaration_id);
        incomparable.comparability_declarations = digest("other-contract");
        assert!(matches!(
            certify_transformation_graph(declarations, vec![incomparable], Vec::new()),
            Err(TransformationGraphError::ComparabilityMismatch { node: 0 })
        ));
    }

    #[test]
    fn graph_identity_is_deterministic() {
        assert_eq!(
            exercise_graph().graph_fingerprint,
            exercise_graph().graph_fingerprint
        );
    }

    #[test]
    fn interval_dominance_needs_upper_against_lower() {
        let schema = vec![ResourceAxis {
            name: "cost".into(),
            unit: "units".into(),
        }];
        let uncertain = ResourceIntervalVector {
            axes: schema.clone(),
            lower: vec![Rational::from_integer(1)],
            upper: vec![Rational::from_integer(100)],
        };
        let exact_two = ResourceIntervalVector {
            axes: schema.clone(),
            lower: vec![Rational::from_integer(2)],
            upper: vec![Rational::from_integer(2)],
        };
        assert_eq!(
            assess_interval_dominance(&uncertain, &exact_two).expect("assessment"),
            IntervalDominanceAssessment::NotCertified
        );
        let exact_one = ResourceIntervalVector {
            axes: schema,
            lower: vec![Rational::from_integer(1)],
            upper: vec![Rational::from_integer(1)],
        };
        assert_eq!(
            assess_interval_dominance(&exact_one, &exact_two).expect("dominance"),
            IntervalDominanceAssessment::Certified
        );
    }

    fn decision_instance(graph: &CertifiedTransformationGraph) -> DeterministicDecisionInstance {
        DeterministicDecisionInstance {
            semantic_and_numerical_contract: digest("decision-contract"),
            hardware_and_resource_model: digest("decision-hardware"),
            candidate_graph: graph.graph_fingerprint,
            hard_feasibility_constraints: digest("constraints"),
            objective: ObjectiveDeclaration {
                name: "latency".into(),
                unit: "ms".into(),
                objective_artifact: digest("latency-objective"),
                coordinatewise_nondecreasing: true,
            },
            deadline: Rational::from_integer(13),
            observation_boundary: digest("decision-boundary"),
            workload: digest("decision-workload"),
            accounting_conventions: digest("decision-accounting"),
        }
    }

    fn sandwich(
        graph: &CertifiedTransformationGraph,
        lower_value: u128,
        upper_value: Option<u128>,
    ) -> Result<DecisionSandwich, DecisionError> {
        let instance = decision_instance(graph);
        let instance_id = instance.fingerprint();
        let lower = CertifiedFamilyLowerBound {
            decision_instance: instance_id,
            objective: instance.objective.objective_artifact,
            value: Rational::from_integer(lower_value),
            covers_whole_declared_family: true,
            derivation_artifact: digest("family-lower"),
        };
        let upper = upper_value.map_or(ConstructedUpperEndpoint::NoConstructedPlan, |value| {
            ConstructedUpperEndpoint::Finite(ConstructedPlanObjective {
                decision_instance: instance_id,
                objective: instance.objective.objective_artifact,
                graph_node: graph.nodes[0].id,
                value: Rational::from_integer(value),
                exact_plan_derivation: digest("constructed-upper"),
                hard_constraints_satisfied_artifact: digest("hard-constraints"),
            })
        });
        certify_decision_sandwich(&instance, graph, &lower, &upper)
    }

    #[test]
    fn deadline_logic_matches_exercise_4_12() {
        let graph = exercise_graph();
        let rejected = sandwich(&graph, 15, Some(15)).expect("A");
        assert_eq!(rejected.outcome, DeadlineOutcome::RejectDeclaredFamily);
        assert!(rejected.optimum_closed);
        let certified = sandwich(&graph, 10, Some(12)).expect("B");
        assert_eq!(certified.outcome, DeadlineOutcome::CertifyConstructedPlan);
        assert!(!certified.optimum_closed);
        let undecided = sandwich(&graph, 11, None).expect("C");
        assert_eq!(undecided.outcome, DeadlineOutcome::Undecided);
        assert_eq!(undecided.upper, None);
        assert!(matches!(
            sandwich(&graph, 14, Some(12)),
            Err(DecisionError::InvalidSandwich { .. })
        ));
    }

    #[test]
    fn lower_bound_below_deadline_never_certifies_feasibility() {
        let graph = exercise_graph();
        let result = sandwich(&graph, 10, None).expect("open sandwich");
        assert_eq!(result.outcome, DeadlineOutcome::Undecided);
    }

    #[test]
    fn decision_rejects_a_lower_bound_for_only_part_of_the_family() {
        let graph = exercise_graph();
        let instance = decision_instance(&graph);
        let lower = CertifiedFamilyLowerBound {
            decision_instance: instance.fingerprint(),
            objective: instance.objective.objective_artifact,
            value: Rational::from_integer(20),
            covers_whole_declared_family: false,
            derivation_artifact: digest("partial-lower"),
        };
        assert!(matches!(
            certify_decision_sandwich(
                &instance,
                &graph,
                &lower,
                &ConstructedUpperEndpoint::NoConstructedPlan
            ),
            Err(DecisionError::LowerBoundDoesNotCoverFamily)
        ));
    }
}
