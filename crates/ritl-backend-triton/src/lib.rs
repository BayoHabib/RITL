#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc)]

use std::collections::BTreeSet;
use std::fmt::{self, Write as _};
use std::path::{Component, Path};

use ritl_analysis::{EvidenceSource, MathematicalStatus};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{sha256, CanonicalBytes, Digest};
use ritl_hir::{ActionId, ExecValueId, SemanticOpId};
use ritl_proof::{CheckedActionSummary, ExactProofCertificate, ExactRefinementCertificate};
use serde::Deserialize;

pub const TRITON_IMPLEMENTATION_SCHEMA: &str = "ritl.backend.triton.implementation/1";
pub const TRITON_BINDING_SCHEMA: &str = "ritl.backend.triton.binding/1";
pub const TRITON_REGISTRY_SCHEMA: &str = "ritl.backend.triton.registry/1";
pub const TRITON_ABI_SCHEMA: &str = "ritl.backend.triton.boundary-values/1";
pub const TRITON_TILE_ADD_POLICY_SCHEMA: &str = "ritl.backend.triton.tile-add-policy/1";
pub const TRITON_GENERATED_SOURCE_SCHEMA: &str = "ritl.backend.triton.generated-source/1";
pub const TRITON_TILE_ADD_LOWERING_SCHEMA: &str = "ritl.backend.triton.tile-add-lowering/1";
pub const TRITON_COMPILER_REPORT_SCHEMA: &str = "ritl.backend.triton.compiler-report/1";
pub const EXTERNAL_TRITON_COMPILER_REPORT_SCHEMA: &str = "ritl.external.triton.compiler-report/1";
pub const TRITON_BENCHMARK_REPORT_SCHEMA: &str = "ritl.backend.triton.benchmark-report/1";
pub const EXTERNAL_TRITON_BENCHMARK_REPORT_SCHEMA: &str = "ritl.external.triton.benchmark-report/1";
pub const TRITON_BENCHMARK_CAMPAIGN_SCHEMA: &str = "ritl.backend.triton.benchmark-campaign/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TritonBackendRefinementStatus {
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TritonCompilerEvidenceStatus {
    Absent,
    Imported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TritonTranslationValidationStatus {
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TritonExecutionEvidenceStatus {
    Observed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TritonOutputValidationStatus {
    NotRun,
    Passed,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonTileAddPolicy {
    schema: &'static str,
    id: Digest,
    label: String,
    block_size: u32,
    num_warps: u32,
}

impl TritonTileAddPolicy {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn block_size(&self) -> u32 {
        self.block_size
    }

    #[must_use]
    pub const fn num_warps(&self) -> u32 {
        self.num_warps
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonImplementation {
    schema: &'static str,
    id: Digest,
    label: String,
    module: String,
    entry_point: String,
    source_commitment: Digest,
    abi_schema: &'static str,
    declaration_evidence: EvidenceSource,
}

impl TritonImplementation {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn module(&self) -> &str {
        &self.module
    }

    #[must_use]
    pub fn entry_point(&self) -> &str {
        &self.entry_point
    }

    #[must_use]
    pub const fn source_commitment(&self) -> Digest {
        self.source_commitment
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TritonBindingTarget {
    Action(ActionId),
    Fragment(Vec<ActionId>),
}

impl TritonBindingTarget {
    #[must_use]
    pub fn actions(&self) -> &[ActionId] {
        match self {
            Self::Action(action) => std::slice::from_ref(action),
            Self::Fragment(actions) => actions,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonBoundaryInterface {
    id: Digest,
    inputs: Vec<ExecValueId>,
    outputs: Vec<ExecValueId>,
}

impl TritonBoundaryInterface {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn inputs(&self) -> &[ExecValueId] {
        &self.inputs
    }

    #[must_use]
    pub fn outputs(&self) -> &[ExecValueId] {
        &self.outputs
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonBinding {
    schema: &'static str,
    id: Digest,
    label: String,
    execution: Digest,
    semantic_certificate: Digest,
    target: TritonBindingTarget,
    target_fingerprint: Digest,
    boundary: TritonBoundaryInterface,
    implementation: TritonImplementation,
    semantic_evidence: EvidenceSource,
    backend_refinement: TritonBackendRefinementStatus,
    compiler_evidence: TritonCompilerEvidenceStatus,
}

impl TritonBinding {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn execution(&self) -> Digest {
        self.execution
    }

    #[must_use]
    pub const fn semantic_certificate(&self) -> Digest {
        self.semantic_certificate
    }

    #[must_use]
    pub const fn target(&self) -> &TritonBindingTarget {
        &self.target
    }

    #[must_use]
    pub const fn target_fingerprint(&self) -> Digest {
        self.target_fingerprint
    }

    #[must_use]
    pub const fn boundary(&self) -> &TritonBoundaryInterface {
        &self.boundary
    }

    #[must_use]
    pub const fn implementation(&self) -> &TritonImplementation {
        &self.implementation
    }

    #[must_use]
    pub const fn backend_refinement(&self) -> TritonBackendRefinementStatus {
        self.backend_refinement
    }

    #[must_use]
    pub const fn compiler_evidence(&self) -> TritonCompilerEvidenceStatus {
        self.compiler_evidence
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonGeneratedSource {
    schema: &'static str,
    id: Digest,
    source_sha256: Digest,
    text: String,
}

impl TritonGeneratedSource {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_sha256(&self) -> Digest {
        self.source_sha256
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonTileAddLowering {
    schema: &'static str,
    id: Digest,
    label: String,
    policy: TritonTileAddPolicy,
    binding: TritonBinding,
    source: TritonGeneratedSource,
    tile_count: u64,
    element_type: String,
    shape: Vec<u64>,
    element_count: u64,
    translation_validation: TritonTranslationValidationStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonCompilerArtifactPayload {
    file: String,
    bytes: Vec<u8>,
}

impl TritonCompilerArtifactPayload {
    #[must_use]
    pub fn new(file: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            file: file.into(),
            bytes,
        }
    }

    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonCompilerArtifact {
    stage: String,
    file: String,
    sha256: Digest,
    byte_len: u64,
}

impl TritonCompilerArtifact {
    #[must_use]
    pub fn stage(&self) -> &str {
        &self.stage
    }

    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    #[must_use]
    pub const fn sha256(&self) -> Digest {
        self.sha256
    }

    #[must_use]
    pub const fn byte_len(&self) -> u64 {
        self.byte_len
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonCompilerEnvironment {
    triton_version: String,
    python_version: String,
    backend: String,
    target_arch: String,
    warp_size: u32,
    driver_version: String,
}

impl TritonCompilerEnvironment {
    #[must_use]
    pub fn backend(&self) -> &str {
        &self.backend
    }

    #[must_use]
    pub fn target_arch(&self) -> &str {
        &self.target_arch
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonCompilerReport {
    schema: &'static str,
    id: Digest,
    label: String,
    lowering: Digest,
    source_sha256: Digest,
    report_sha256: Digest,
    report_byte_len: u64,
    environment: TritonCompilerEnvironment,
    kernel_name: String,
    block_size: u32,
    num_warps: u32,
    num_stages: u32,
    shared_memory_bytes: u64,
    artifacts: Vec<TritonCompilerArtifact>,
    compiler_evidence: TritonCompilerEvidenceStatus,
    backend_refinement: TritonBackendRefinementStatus,
    translation_validation: TritonTranslationValidationStatus,
}

impl TritonCompilerReport {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn report_sha256(&self) -> Digest {
        self.report_sha256
    }

    #[must_use]
    pub const fn environment(&self) -> &TritonCompilerEnvironment {
        &self.environment
    }

    #[must_use]
    pub fn artifacts(&self) -> &[TritonCompilerArtifact] {
        &self.artifacts
    }

    #[must_use]
    pub const fn compiler_evidence(&self) -> TritonCompilerEvidenceStatus {
        self.compiler_evidence
    }

    #[must_use]
    pub const fn backend_refinement(&self) -> TritonBackendRefinementStatus {
        self.backend_refinement
    }

    #[must_use]
    pub const fn translation_validation(&self) -> TritonTranslationValidationStatus {
        self.translation_validation
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalCompilerReport {
    schema: String,
    triton_version: String,
    python_version: String,
    backend: String,
    target_arch: String,
    warp_size: u32,
    driver_version: String,
    kernel_name: String,
    source_sha256: String,
    block_size: u32,
    num_warps: u32,
    num_stages: u32,
    shared_memory_bytes: u64,
    artifacts: Vec<ExternalCompilerArtifact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalCompilerArtifact {
    stage: String,
    file: String,
    sha256: String,
    byte_len: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonOutputValidation {
    status: TritonOutputValidationStatus,
    method: String,
    cases: u64,
    evidence_sha256: Option<Digest>,
}

impl TritonOutputValidation {
    #[must_use]
    pub const fn status(&self) -> TritonOutputValidationStatus {
        self.status
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonBenchmarkReport {
    schema: &'static str,
    id: Digest,
    label: String,
    compiler_report: Digest,
    lowering: Digest,
    raw_report_sha256: Digest,
    raw_report_byte_len: u64,
    device_name: String,
    device_uuid: String,
    backend: String,
    target_arch: String,
    driver_version: String,
    host_os: String,
    host_arch: String,
    kernel_name: String,
    block_size: u32,
    num_warps: u32,
    element_count: u64,
    input_sha256: Digest,
    harness_sha256: Digest,
    timer: String,
    synchronization: String,
    warmup_duration_ms: u64,
    measurement_duration_ms: u64,
    samples_ns: Vec<u64>,
    minimum_ns: u64,
    median_lower_ns: u64,
    median_upper_ns: u64,
    maximum_ns: u64,
    output_validation: TritonOutputValidation,
    measurement_evidence: EvidenceSource,
    compiler_evidence: TritonCompilerEvidenceStatus,
    execution_evidence: TritonExecutionEvidenceStatus,
    backend_refinement: TritonBackendRefinementStatus,
    translation_validation: TritonTranslationValidationStatus,
}

#[derive(Clone, Copy)]
pub struct TritonBenchmarkAuditInputs<'a> {
    pub execution: &'a ExecutionGraph,
    pub certificate: &'a ExactRefinementCertificate,
    pub compiler_report_bytes: &'a [u8],
    pub compiler_payloads: &'a [TritonCompilerArtifactPayload],
    pub benchmark_report_bytes: &'a [u8],
}

impl TritonBenchmarkReport {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn samples_ns(&self) -> &[u64] {
        &self.samples_ns
    }

    #[must_use]
    pub const fn minimum_ns(&self) -> u64 {
        self.minimum_ns
    }

    #[must_use]
    pub const fn median_interval_ns(&self) -> (u64, u64) {
        (self.median_lower_ns, self.median_upper_ns)
    }

    #[must_use]
    pub const fn maximum_ns(&self) -> u64 {
        self.maximum_ns
    }

    #[must_use]
    pub const fn output_validation(&self) -> &TritonOutputValidation {
        &self.output_validation
    }

    #[must_use]
    pub const fn measurement_evidence(&self) -> EvidenceSource {
        self.measurement_evidence
    }

    #[must_use]
    pub const fn execution_evidence(&self) -> TritonExecutionEvidenceStatus {
        self.execution_evidence
    }
}

#[derive(Clone, Copy)]
pub struct TritonCampaignCandidate<'a> {
    pub compiler_report: &'a TritonCompilerReport,
    pub benchmark_report: &'a TritonBenchmarkReport,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonBenchmarkCampaignEntry {
    lowering: Digest,
    compiler_report: Digest,
    benchmark_report: Digest,
    block_size: u32,
    num_warps: u32,
    minimum_ns: u64,
    median_lower_ns: u64,
    median_upper_ns: u64,
    maximum_ns: u64,
    empirical_rank: u64,
}

impl TritonBenchmarkCampaignEntry {
    #[must_use]
    pub const fn lowering(&self) -> Digest {
        self.lowering
    }

    #[must_use]
    pub const fn block_size(&self) -> u32 {
        self.block_size
    }

    #[must_use]
    pub const fn empirical_rank(&self) -> u64 {
        self.empirical_rank
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonBenchmarkCampaign {
    schema: &'static str,
    id: Digest,
    label: String,
    compatibility: Digest,
    entries: Vec<TritonBenchmarkCampaignEntry>,
    measurement_evidence: EvidenceSource,
    claim_scope: &'static str,
}

impl TritonBenchmarkCampaign {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn entries(&self) -> &[TritonBenchmarkCampaignEntry] {
        &self.entries
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalBenchmarkReport {
    schema: String,
    compiler_report_id: String,
    device_name: String,
    device_uuid: String,
    backend: String,
    target_arch: String,
    driver_version: String,
    host_os: String,
    host_arch: String,
    kernel_name: String,
    block_size: u32,
    num_warps: u32,
    element_count: u64,
    input_sha256: String,
    harness_sha256: String,
    timer: String,
    synchronization: String,
    warmup_duration_ms: u64,
    measurement_duration_ms: u64,
    samples_ns: Vec<u64>,
    output_validation: ExternalOutputValidation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalOutputValidation {
    status: String,
    method: String,
    cases: u64,
    evidence_sha256: Option<String>,
}

impl TritonTileAddLowering {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn policy(&self) -> &TritonTileAddPolicy {
        &self.policy
    }

    #[must_use]
    pub const fn binding(&self) -> &TritonBinding {
        &self.binding
    }

    #[must_use]
    pub const fn source(&self) -> &TritonGeneratedSource {
        &self.source
    }

    #[must_use]
    pub const fn tile_count(&self) -> u64 {
        self.tile_count
    }

    #[must_use]
    pub const fn element_count(&self) -> u64 {
        self.element_count
    }

    #[must_use]
    pub const fn translation_validation(&self) -> TritonTranslationValidationStatus {
        self.translation_validation
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TritonRegistry {
    schema: &'static str,
    id: Digest,
    label: String,
    bindings: Vec<TritonBinding>,
}

impl TritonRegistry {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn bindings(&self) -> &[TritonBinding] {
        &self.bindings
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TritonRegistryError {
    EmptyLabel,
    EmptyModule,
    EmptyEntryPoint,
    ZeroSourceCommitment,
    ImplementationNotCanonical,
    ExecutionCertificateMismatch,
    CertificateNotExactDerivedProof,
    EmptyTarget,
    SingletonFragment,
    DuplicateTargetAction(ActionId),
    NonCanonicalFragment,
    UnknownAction(ActionId),
    ActionNotCoveredByCertificate(ActionId),
    BindingNotCanonical,
    EmptyRegistry,
    DuplicateRegistryTarget(Digest),
    RegistryNotCanonical,
    InvalidBlockSize,
    InvalidWarpCount,
    InvalidPythonIdentifier,
    UnsupportedTiledAdd(&'static str),
    ArithmeticOverflow,
    LoweringNotCanonical,
    EmptyCompilerReport,
    MalformedCompilerReport(String),
    UnsupportedCompilerBackend(String),
    InvalidCompilerWarpSize,
    CompilerReportMismatch(&'static str),
    EmptyCompilerArtifacts,
    InvalidCompilerArtifact(String),
    DuplicateCompilerStage(String),
    MissingCompilerBinary(String),
    MissingArtifactPayload(String),
    CompilerArtifactMismatch(String),
    CompilerReportNotCanonical,
    EmptyBenchmarkReport,
    MalformedBenchmarkReport(String),
    BenchmarkReportMismatch(&'static str),
    EmptyBenchmarkSamples,
    InvalidBenchmarkSample,
    InvalidOutputValidation,
    BenchmarkReportNotCanonical,
    CampaignTooSmall,
    DuplicateCampaignLowering(Digest),
    IncompatibleCampaign(&'static str),
    UnvalidatedCampaignOutput(Digest),
    CampaignNotCanonical,
}

impl fmt::Display for TritonRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(result) = format_benchmark_error(self, f) {
            return result;
        }
        if let Some(result) = format_compiler_report_error(self, f) {
            return result;
        }
        match self {
            Self::EmptyLabel => write!(f, "Triton registry label must not be empty"),
            Self::EmptyModule => write!(f, "Triton module must not be empty"),
            Self::EmptyEntryPoint => write!(f, "Triton entry point must not be empty"),
            Self::ZeroSourceCommitment => write!(f, "Triton source commitment must be nonzero"),
            Self::ImplementationNotCanonical => write!(f, "Triton implementation is not canonical"),
            Self::ExecutionCertificateMismatch => write!(
                f,
                "Triton binding execution does not match its semantic certificate"
            ),
            Self::CertificateNotExactDerivedProof => write!(
                f,
                "Triton binding requires an exact derived or external semantic proof"
            ),
            Self::EmptyTarget => write!(f, "Triton binding target must not be empty"),
            Self::SingletonFragment => {
                write!(f, "a one-action Triton target must use the action variant")
            }
            Self::DuplicateTargetAction(action) => {
                write!(f, "Triton target repeats action {action:?}")
            }
            Self::NonCanonicalFragment => write!(
                f,
                "Triton fragment actions must be in ascending identity order"
            ),
            Self::UnknownAction(action) => {
                write!(f, "Triton target references unknown action {action:?}")
            }
            Self::ActionNotCoveredByCertificate(action) => write!(
                f,
                "Triton target action {action:?} is not covered by the exact certificate"
            ),
            Self::BindingNotCanonical => write!(f, "Triton binding is not canonical"),
            Self::EmptyRegistry => write!(f, "Triton registry must contain a binding"),
            Self::DuplicateRegistryTarget(target) => {
                write!(f, "Triton registry repeats target {target}")
            }
            Self::RegistryNotCanonical => write!(f, "Triton registry is not canonical"),
            Self::InvalidBlockSize => {
                write!(f, "Triton block size must be a positive power of two")
            }
            Self::InvalidWarpCount => {
                write!(f, "Triton warp count must be a positive power of two")
            }
            Self::InvalidPythonIdentifier => write!(
                f,
                "generated Triton entry point must be a Python identifier"
            ),
            Self::UnsupportedTiledAdd(reason) => {
                write!(f, "unsupported certified tiled-add lowering: {reason}")
            }
            Self::ArithmeticOverflow => write!(f, "Triton lowering arithmetic overflow"),
            Self::LoweringNotCanonical => write!(f, "Triton tiled-add lowering is not canonical"),
            Self::EmptyCompilerReport
            | Self::MalformedCompilerReport(_)
            | Self::UnsupportedCompilerBackend(_)
            | Self::InvalidCompilerWarpSize
            | Self::CompilerReportMismatch(_)
            | Self::EmptyCompilerArtifacts
            | Self::InvalidCompilerArtifact(_)
            | Self::DuplicateCompilerStage(_)
            | Self::MissingCompilerBinary(_)
            | Self::MissingArtifactPayload(_)
            | Self::CompilerArtifactMismatch(_)
            | Self::CompilerReportNotCanonical
            | Self::EmptyBenchmarkReport
            | Self::MalformedBenchmarkReport(_)
            | Self::BenchmarkReportMismatch(_)
            | Self::EmptyBenchmarkSamples
            | Self::InvalidBenchmarkSample
            | Self::InvalidOutputValidation
            | Self::BenchmarkReportNotCanonical
            | Self::CampaignTooSmall
            | Self::DuplicateCampaignLowering(_)
            | Self::IncompatibleCampaign(_)
            | Self::UnvalidatedCampaignOutput(_)
            | Self::CampaignNotCanonical => unreachable!("handled above"),
        }
    }
}

fn format_compiler_report_error(
    error: &TritonRegistryError,
    f: &mut fmt::Formatter<'_>,
) -> Option<fmt::Result> {
    Some(match error {
        TritonRegistryError::EmptyCompilerReport => {
            write!(f, "Triton compiler report must not be empty")
        }
        TritonRegistryError::MalformedCompilerReport(reason) => {
            write!(f, "malformed Triton compiler report: {reason}")
        }
        TritonRegistryError::UnsupportedCompilerBackend(backend) => {
            write!(f, "unsupported Triton compiler backend `{backend}`")
        }
        TritonRegistryError::InvalidCompilerWarpSize => write!(
            f,
            "Triton compiler warp size must be a positive power of two"
        ),
        TritonRegistryError::CompilerReportMismatch(field) => write!(
            f,
            "Triton compiler report `{field}` does not match the lowering"
        ),
        TritonRegistryError::EmptyCompilerArtifacts => {
            write!(f, "Triton compiler report must contain artifacts")
        }
        TritonRegistryError::InvalidCompilerArtifact(reason) => {
            write!(f, "invalid Triton compiler artifact: {reason}")
        }
        TritonRegistryError::DuplicateCompilerStage(stage) => {
            write!(f, "Triton compiler report repeats stage `{stage}`")
        }
        TritonRegistryError::MissingCompilerBinary(stage) => write!(
            f,
            "Triton compiler report is missing `{stage}` binary output"
        ),
        TritonRegistryError::MissingArtifactPayload(file) => {
            write!(f, "Triton compiler artifact payload `{file}` is missing")
        }
        TritonRegistryError::CompilerArtifactMismatch(file) => write!(
            f,
            "Triton compiler artifact `{file}` does not match its report"
        ),
        TritonRegistryError::CompilerReportNotCanonical => {
            write!(f, "Triton compiler report import is not canonical")
        }
        _ => return None,
    })
}

fn format_benchmark_error(
    error: &TritonRegistryError,
    f: &mut fmt::Formatter<'_>,
) -> Option<fmt::Result> {
    Some(match error {
        TritonRegistryError::EmptyBenchmarkReport => {
            write!(f, "Triton benchmark report must not be empty")
        }
        TritonRegistryError::MalformedBenchmarkReport(reason) => {
            write!(f, "malformed Triton benchmark report: {reason}")
        }
        TritonRegistryError::BenchmarkReportMismatch(field) => write!(
            f,
            "Triton benchmark report `{field}` does not match its compiler report"
        ),
        TritonRegistryError::EmptyBenchmarkSamples => {
            write!(f, "Triton benchmark report must contain raw samples")
        }
        TritonRegistryError::InvalidBenchmarkSample => {
            write!(f, "Triton benchmark samples must be positive nanoseconds")
        }
        TritonRegistryError::InvalidOutputValidation => {
            write!(f, "Triton benchmark output validation is inconsistent")
        }
        TritonRegistryError::BenchmarkReportNotCanonical => {
            write!(f, "Triton benchmark report import is not canonical")
        }
        TritonRegistryError::CampaignTooSmall => {
            write!(f, "Triton benchmark campaign needs at least two candidates")
        }
        TritonRegistryError::DuplicateCampaignLowering(lowering) => {
            write!(f, "Triton benchmark campaign repeats lowering `{lowering}`")
        }
        TritonRegistryError::IncompatibleCampaign(field) => {
            write!(f, "Triton benchmark campaign differs on `{field}`")
        }
        TritonRegistryError::UnvalidatedCampaignOutput(report) => write!(
            f,
            "Triton benchmark `{report}` lacks passed finite output validation"
        ),
        TritonRegistryError::CampaignNotCanonical => {
            write!(f, "Triton benchmark campaign is not canonical")
        }
        _ => return None,
    })
}

impl std::error::Error for TritonRegistryError {}

pub fn define_triton_implementation(
    label: &str,
    module: &str,
    entry_point: &str,
    source_commitment: Digest,
) -> Result<TritonImplementation, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    if module.trim().is_empty() {
        return Err(TritonRegistryError::EmptyModule);
    }
    if entry_point.trim().is_empty() {
        return Err(TritonRegistryError::EmptyEntryPoint);
    }
    if source_commitment == Digest::ZERO {
        return Err(TritonRegistryError::ZeroSourceCommitment);
    }
    let mut implementation = TritonImplementation {
        schema: TRITON_IMPLEMENTATION_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        module: module.trim().to_owned(),
        entry_point: entry_point.trim().to_owned(),
        source_commitment,
        abi_schema: TRITON_ABI_SCHEMA,
        declaration_evidence: EvidenceSource::TrustedDefinition,
    };
    implementation.id = implementation_fingerprint(&implementation);
    Ok(implementation)
}

pub fn audit_triton_implementation(
    implementation: &TritonImplementation,
) -> Result<(), TritonRegistryError> {
    let expected = define_triton_implementation(
        &implementation.label,
        &implementation.module,
        &implementation.entry_point,
        implementation.source_commitment,
    )?;
    if implementation.schema != TRITON_IMPLEMENTATION_SCHEMA || *implementation != expected {
        return Err(TritonRegistryError::ImplementationNotCanonical);
    }
    Ok(())
}

pub fn define_triton_target(
    mut actions: Vec<ActionId>,
) -> Result<TritonBindingTarget, TritonRegistryError> {
    if actions.is_empty() {
        return Err(TritonRegistryError::EmptyTarget);
    }
    actions.sort_unstable();
    if let Some(duplicate) = actions
        .windows(2)
        .find(|pair| pair[0] == pair[1])
        .map(|pair| pair[0])
    {
        return Err(TritonRegistryError::DuplicateTargetAction(duplicate));
    }
    Ok(if actions.len() == 1 {
        TritonBindingTarget::Action(actions[0])
    } else {
        TritonBindingTarget::Fragment(actions)
    })
}

pub fn bind_triton_implementation(
    label: &str,
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
    target: TritonBindingTarget,
    implementation: &TritonImplementation,
) -> Result<TritonBinding, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    audit_triton_implementation(implementation)?;
    validate_certificate(execution, certificate)?;
    validate_target(execution, certificate, &target)?;
    let target_fingerprint = target_fingerprint(execution, certificate, &target);
    let boundary = derive_boundary(execution, &target, target_fingerprint);
    let mut binding = TritonBinding {
        schema: TRITON_BINDING_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        execution: execution_graph_hash(execution),
        semantic_certificate: certificate.certificate_id,
        target,
        target_fingerprint,
        boundary,
        implementation: implementation.clone(),
        semantic_evidence: certificate.evidence_source,
        backend_refinement: TritonBackendRefinementStatus::Open,
        compiler_evidence: TritonCompilerEvidenceStatus::Absent,
    };
    binding.id = binding_fingerprint(&binding);
    Ok(binding)
}

pub fn audit_triton_binding(
    binding: &TritonBinding,
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
) -> Result<(), TritonRegistryError> {
    let expected = bind_triton_implementation(
        &binding.label,
        execution,
        certificate,
        binding.target.clone(),
        &binding.implementation,
    )?;
    if binding.schema != TRITON_BINDING_SCHEMA || *binding != expected {
        return Err(TritonRegistryError::BindingNotCanonical);
    }
    Ok(())
}

pub fn build_triton_registry(
    label: &str,
    bindings: &[TritonBinding],
) -> Result<TritonRegistry, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    if bindings.is_empty() {
        return Err(TritonRegistryError::EmptyRegistry);
    }
    let mut targets = BTreeSet::new();
    for binding in bindings {
        audit_triton_implementation(&binding.implementation)?;
        if binding.id != binding_fingerprint(binding) {
            return Err(TritonRegistryError::BindingNotCanonical);
        }
        if !targets.insert(binding.target_fingerprint) {
            return Err(TritonRegistryError::DuplicateRegistryTarget(
                binding.target_fingerprint,
            ));
        }
    }
    let mut bindings = bindings.to_vec();
    bindings.sort_by_key(|binding| binding.target_fingerprint);
    let mut registry = TritonRegistry {
        schema: TRITON_REGISTRY_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        bindings,
    };
    registry.id = registry_fingerprint(&registry);
    Ok(registry)
}

pub fn audit_triton_registry(registry: &TritonRegistry) -> Result<(), TritonRegistryError> {
    let expected = build_triton_registry(&registry.label, &registry.bindings)?;
    if registry.schema != TRITON_REGISTRY_SCHEMA || *registry != expected {
        return Err(TritonRegistryError::RegistryNotCanonical);
    }
    Ok(())
}

pub fn define_triton_tile_add_policy(
    label: &str,
    block_size: u32,
    num_warps: u32,
) -> Result<TritonTileAddPolicy, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    if !block_size.is_power_of_two() {
        return Err(TritonRegistryError::InvalidBlockSize);
    }
    if !num_warps.is_power_of_two() {
        return Err(TritonRegistryError::InvalidWarpCount);
    }
    let mut policy = TritonTileAddPolicy {
        schema: TRITON_TILE_ADD_POLICY_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        block_size,
        num_warps,
    };
    policy.id = tile_add_policy_fingerprint(&policy);
    Ok(policy)
}

pub fn audit_triton_tile_add_policy(
    policy: &TritonTileAddPolicy,
) -> Result<(), TritonRegistryError> {
    let expected =
        define_triton_tile_add_policy(&policy.label, policy.block_size, policy.num_warps)?;
    if policy.schema != TRITON_TILE_ADD_POLICY_SCHEMA || *policy != expected {
        return Err(TritonRegistryError::LoweringNotCanonical);
    }
    Ok(())
}

pub fn lower_certified_tiled_add_to_triton(
    label: &str,
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
    target: TritonBindingTarget,
    policy: &TritonTileAddPolicy,
    module: &str,
    entry_point: &str,
) -> Result<TritonTileAddLowering, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    if !is_python_identifier(entry_point) {
        return Err(TritonRegistryError::InvalidPythonIdentifier);
    }
    audit_triton_tile_add_policy(policy)?;
    validate_certificate(execution, certificate)?;
    validate_target(execution, certificate, &target)?;
    let target_id = target_fingerprint(execution, certificate, &target);
    let boundary = derive_boundary(execution, &target, target_id);
    let pattern = validate_tiled_add_pattern(execution, certificate, &target, &boundary)?;
    let text = generate_tiled_add_source(label, entry_point, policy, &pattern);
    let source_sha256 = sha256(text.as_bytes());
    let mut source = TritonGeneratedSource {
        schema: TRITON_GENERATED_SOURCE_SCHEMA,
        id: Digest::ZERO,
        source_sha256,
        text,
    };
    source.id = generated_source_fingerprint(&source, policy.id, target_id);
    let implementation = define_triton_implementation(
        &format!("{} generated implementation", label.trim()),
        module,
        entry_point,
        source_sha256,
    )?;
    let binding = bind_triton_implementation(
        &format!("{} generated binding", label.trim()),
        execution,
        certificate,
        target,
        &implementation,
    )?;
    let mut lowering = TritonTileAddLowering {
        schema: TRITON_TILE_ADD_LOWERING_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        policy: policy.clone(),
        binding,
        source,
        tile_count: pattern.tile_count,
        element_type: pattern.element_type,
        shape: pattern.shape,
        element_count: pattern.element_count,
        translation_validation: TritonTranslationValidationStatus::Open,
    };
    lowering.id = lowering_fingerprint(&lowering);
    Ok(lowering)
}

pub fn audit_triton_tile_add_lowering(
    lowering: &TritonTileAddLowering,
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
) -> Result<(), TritonRegistryError> {
    let expected = lower_certified_tiled_add_to_triton(
        &lowering.label,
        execution,
        certificate,
        lowering.binding.target.clone(),
        &lowering.policy,
        lowering.binding.implementation.module(),
        lowering.binding.implementation.entry_point(),
    )?;
    if lowering.schema != TRITON_TILE_ADD_LOWERING_SCHEMA || *lowering != expected {
        return Err(TritonRegistryError::LoweringNotCanonical);
    }
    audit_triton_binding(&lowering.binding, execution, certificate)?;
    Ok(())
}

#[must_use]
pub fn dump_triton_tile_add_lowering(
    lowering: &TritonTileAddLowering,
    include_source: bool,
) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRITON TILE-ADD LOWERING {}", lowering.label);
    let _ = writeln!(output, "schema: {}", lowering.schema);
    let _ = writeln!(output, "id: {}", lowering.id);
    let _ = writeln!(output, "policy: {}", lowering.policy.id);
    let _ = writeln!(output, "binding: {}", lowering.binding.id);
    let _ = writeln!(output, "target: {}", lowering.binding.target_fingerprint);
    let _ = writeln!(output, "source_artifact: {}", lowering.source.id);
    let _ = writeln!(output, "source_sha256: {}", lowering.source.source_sha256);
    let _ = writeln!(output, "tile_count: {}", lowering.tile_count);
    let _ = writeln!(output, "element_type: {}", lowering.element_type);
    let _ = writeln!(output, "shape: {:?}", lowering.shape);
    let _ = writeln!(output, "element_count: {}", lowering.element_count);
    let _ = writeln!(output, "block_size: {}", lowering.policy.block_size);
    let _ = writeln!(output, "num_warps: {}", lowering.policy.num_warps);
    let _ = writeln!(
        output,
        "semantic_evidence: {:?}",
        lowering.binding.semantic_evidence
    );
    let _ = writeln!(
        output,
        "backend_refinement: {:?}",
        lowering.binding.backend_refinement
    );
    let _ = writeln!(
        output,
        "translation_validation: {:?}",
        lowering.translation_validation
    );
    let _ = writeln!(
        output,
        "compiler_evidence: {:?}",
        lowering.binding.compiler_evidence
    );
    if include_source {
        let _ = writeln!(output, "--- BEGIN GENERATED TRITON SOURCE ---");
        output.push_str(&lowering.source.text);
        let _ = writeln!(output, "--- END GENERATED TRITON SOURCE ---");
    }
    output
}

pub fn import_triton_compiler_report(
    label: &str,
    lowering: &TritonTileAddLowering,
    report_bytes: &[u8],
    payloads: &[TritonCompilerArtifactPayload],
) -> Result<TritonCompilerReport, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    if report_bytes.is_empty() {
        return Err(TritonRegistryError::EmptyCompilerReport);
    }
    if lowering.id != lowering_fingerprint(lowering) {
        return Err(TritonRegistryError::LoweringNotCanonical);
    }
    let external: ExternalCompilerReport = serde_json::from_slice(report_bytes)
        .map_err(|error| TritonRegistryError::MalformedCompilerReport(error.to_string()))?;
    validate_external_compiler_report(&external, lowering)?;
    let artifacts = validate_compiler_artifacts(&external, payloads)?;
    let report_byte_len =
        u64::try_from(report_bytes.len()).map_err(|_| TritonRegistryError::ArithmeticOverflow)?;
    let mut report = TritonCompilerReport {
        schema: TRITON_COMPILER_REPORT_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        lowering: lowering.id,
        source_sha256: lowering.source.source_sha256,
        report_sha256: sha256(report_bytes),
        report_byte_len,
        environment: TritonCompilerEnvironment {
            triton_version: external.triton_version,
            python_version: external.python_version,
            backend: external.backend,
            target_arch: external.target_arch,
            warp_size: external.warp_size,
            driver_version: external.driver_version,
        },
        kernel_name: external.kernel_name,
        block_size: external.block_size,
        num_warps: external.num_warps,
        num_stages: external.num_stages,
        shared_memory_bytes: external.shared_memory_bytes,
        artifacts,
        compiler_evidence: TritonCompilerEvidenceStatus::Imported,
        backend_refinement: TritonBackendRefinementStatus::Open,
        translation_validation: TritonTranslationValidationStatus::Open,
    };
    report.id = compiler_report_fingerprint(&report);
    Ok(report)
}

pub fn triton_compiler_report_artifact_files(
    report_bytes: &[u8],
) -> Result<Vec<String>, TritonRegistryError> {
    if report_bytes.is_empty() {
        return Err(TritonRegistryError::EmptyCompilerReport);
    }
    let report: ExternalCompilerReport = serde_json::from_slice(report_bytes)
        .map_err(|error| TritonRegistryError::MalformedCompilerReport(error.to_string()))?;
    if report.schema != EXTERNAL_TRITON_COMPILER_REPORT_SCHEMA {
        return Err(TritonRegistryError::MalformedCompilerReport(
            "unsupported schema".to_owned(),
        ));
    }
    let mut files = BTreeSet::new();
    for artifact in report.artifacts {
        validate_relative_artifact_path(&artifact.file)?;
        if !files.insert(artifact.file.clone()) {
            return Err(TritonRegistryError::InvalidCompilerArtifact(format!(
                "duplicate file `{}`",
                artifact.file
            )));
        }
    }
    Ok(files.into_iter().collect())
}

pub fn audit_triton_compiler_report(
    report: &TritonCompilerReport,
    lowering: &TritonTileAddLowering,
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
    report_bytes: &[u8],
    payloads: &[TritonCompilerArtifactPayload],
) -> Result<(), TritonRegistryError> {
    audit_triton_tile_add_lowering(lowering, execution, certificate)?;
    let expected = import_triton_compiler_report(&report.label, lowering, report_bytes, payloads)?;
    if report.schema != TRITON_COMPILER_REPORT_SCHEMA || *report != expected {
        return Err(TritonRegistryError::CompilerReportNotCanonical);
    }
    Ok(())
}

#[must_use]
pub fn dump_triton_compiler_report(report: &TritonCompilerReport) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRITON COMPILER REPORT {}", report.label);
    let _ = writeln!(output, "schema: {}", report.schema);
    let _ = writeln!(output, "id: {}", report.id);
    let _ = writeln!(output, "lowering: {}", report.lowering);
    let _ = writeln!(output, "source_sha256: {}", report.source_sha256);
    let _ = writeln!(output, "report_sha256: {}", report.report_sha256);
    let _ = writeln!(output, "report_byte_len: {}", report.report_byte_len);
    let _ = writeln!(
        output,
        "triton_version: {}",
        report.environment.triton_version
    );
    let _ = writeln!(
        output,
        "python_version: {}",
        report.environment.python_version
    );
    let _ = writeln!(output, "backend: {}", report.environment.backend);
    let _ = writeln!(output, "target_arch: {}", report.environment.target_arch);
    let _ = writeln!(output, "warp_size: {}", report.environment.warp_size);
    let _ = writeln!(
        output,
        "driver_version: {}",
        report.environment.driver_version
    );
    let _ = writeln!(output, "kernel_name: {}", report.kernel_name);
    let _ = writeln!(output, "block_size: {}", report.block_size);
    let _ = writeln!(output, "num_warps: {}", report.num_warps);
    let _ = writeln!(output, "num_stages: {}", report.num_stages);
    let _ = writeln!(
        output,
        "shared_memory_bytes: {}",
        report.shared_memory_bytes
    );
    let _ = writeln!(output, "artifacts: {}", report.artifacts.len());
    for artifact in &report.artifacts {
        let _ = writeln!(
            output,
            "artifact {}: file={},sha256={},bytes={}",
            artifact.stage, artifact.file, artifact.sha256, artifact.byte_len
        );
    }
    let _ = writeln!(output, "compiler_evidence: {:?}", report.compiler_evidence);
    let _ = writeln!(
        output,
        "backend_refinement: {:?}",
        report.backend_refinement
    );
    let _ = writeln!(
        output,
        "translation_validation: {:?}",
        report.translation_validation
    );
    output
}

pub fn import_triton_benchmark_report(
    label: &str,
    compiler_report: &TritonCompilerReport,
    lowering: &TritonTileAddLowering,
    report_bytes: &[u8],
) -> Result<TritonBenchmarkReport, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    if report_bytes.is_empty() {
        return Err(TritonRegistryError::EmptyBenchmarkReport);
    }
    if lowering.id != lowering_fingerprint(lowering) {
        return Err(TritonRegistryError::LoweringNotCanonical);
    }
    if compiler_report.id != compiler_report_fingerprint(compiler_report) {
        return Err(TritonRegistryError::CompilerReportNotCanonical);
    }
    let external: ExternalBenchmarkReport = serde_json::from_slice(report_bytes)
        .map_err(|error| TritonRegistryError::MalformedBenchmarkReport(error.to_string()))?;
    validate_external_benchmark_report(&external, compiler_report, lowering)?;
    let output_validation = validate_output_validation(&external.output_validation)?;
    let mut ordered_samples = external.samples_ns.clone();
    ordered_samples.sort_unstable();
    let sample_count = ordered_samples.len();
    let lower_index = (sample_count - 1) / 2;
    let upper_index = sample_count / 2;
    let raw_report_byte_len =
        u64::try_from(report_bytes.len()).map_err(|_| TritonRegistryError::ArithmeticOverflow)?;
    let input_sha256 = parse_nonzero_report_digest(&external.input_sha256, "input_sha256")?;
    let harness_sha256 = parse_nonzero_report_digest(&external.harness_sha256, "harness_sha256")?;
    let mut report = TritonBenchmarkReport {
        schema: TRITON_BENCHMARK_REPORT_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        compiler_report: compiler_report.id,
        lowering: lowering.id,
        raw_report_sha256: sha256(report_bytes),
        raw_report_byte_len,
        device_name: external.device_name,
        device_uuid: external.device_uuid,
        backend: external.backend,
        target_arch: external.target_arch,
        driver_version: external.driver_version,
        host_os: external.host_os,
        host_arch: external.host_arch,
        kernel_name: external.kernel_name,
        block_size: external.block_size,
        num_warps: external.num_warps,
        element_count: external.element_count,
        input_sha256,
        harness_sha256,
        timer: external.timer,
        synchronization: external.synchronization,
        warmup_duration_ms: external.warmup_duration_ms,
        measurement_duration_ms: external.measurement_duration_ms,
        samples_ns: external.samples_ns,
        minimum_ns: ordered_samples[0],
        median_lower_ns: ordered_samples[lower_index],
        median_upper_ns: ordered_samples[upper_index],
        maximum_ns: ordered_samples[sample_count - 1],
        output_validation,
        measurement_evidence: EvidenceSource::Measurement,
        compiler_evidence: TritonCompilerEvidenceStatus::Imported,
        execution_evidence: TritonExecutionEvidenceStatus::Observed,
        backend_refinement: TritonBackendRefinementStatus::Open,
        translation_validation: TritonTranslationValidationStatus::Open,
    };
    report.id = benchmark_report_fingerprint(&report);
    Ok(report)
}

pub fn audit_triton_benchmark_report(
    report: &TritonBenchmarkReport,
    compiler_report: &TritonCompilerReport,
    lowering: &TritonTileAddLowering,
    inputs: TritonBenchmarkAuditInputs<'_>,
) -> Result<(), TritonRegistryError> {
    audit_triton_compiler_report(
        compiler_report,
        lowering,
        inputs.execution,
        inputs.certificate,
        inputs.compiler_report_bytes,
        inputs.compiler_payloads,
    )?;
    let expected = import_triton_benchmark_report(
        &report.label,
        compiler_report,
        lowering,
        inputs.benchmark_report_bytes,
    )?;
    if report.schema != TRITON_BENCHMARK_REPORT_SCHEMA || *report != expected {
        return Err(TritonRegistryError::BenchmarkReportNotCanonical);
    }
    Ok(())
}

#[must_use]
pub fn dump_triton_benchmark_report(report: &TritonBenchmarkReport) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRITON BENCHMARK REPORT {}", report.label);
    let _ = writeln!(output, "schema: {}", report.schema);
    let _ = writeln!(output, "id: {}", report.id);
    let _ = writeln!(output, "compiler_report: {}", report.compiler_report);
    let _ = writeln!(output, "lowering: {}", report.lowering);
    let _ = writeln!(output, "raw_report_sha256: {}", report.raw_report_sha256);
    let _ = writeln!(output, "device: {}", report.device_name);
    let _ = writeln!(output, "device_uuid: {}", report.device_uuid);
    let _ = writeln!(output, "backend: {}", report.backend);
    let _ = writeln!(output, "target_arch: {}", report.target_arch);
    let _ = writeln!(output, "driver_version: {}", report.driver_version);
    let _ = writeln!(output, "host: {} / {}", report.host_os, report.host_arch);
    let _ = writeln!(output, "kernel_name: {}", report.kernel_name);
    let _ = writeln!(output, "block_size: {}", report.block_size);
    let _ = writeln!(output, "num_warps: {}", report.num_warps);
    let _ = writeln!(output, "element_count: {}", report.element_count);
    let _ = writeln!(output, "input_sha256: {}", report.input_sha256);
    let _ = writeln!(output, "harness_sha256: {}", report.harness_sha256);
    let _ = writeln!(output, "timer: {}", report.timer);
    let _ = writeln!(output, "synchronization: {}", report.synchronization);
    let _ = writeln!(output, "warmup_duration_ms: {}", report.warmup_duration_ms);
    let _ = writeln!(
        output,
        "measurement_duration_ms: {}",
        report.measurement_duration_ms
    );
    let _ = writeln!(output, "sample_count: {}", report.samples_ns.len());
    let _ = writeln!(output, "minimum_ns: {}", report.minimum_ns);
    let _ = writeln!(
        output,
        "median_interval_ns: {}..{}",
        report.median_lower_ns, report.median_upper_ns
    );
    let _ = writeln!(output, "maximum_ns: {}", report.maximum_ns);
    let _ = writeln!(
        output,
        "output_validation: {:?};method={};cases={};evidence={}",
        report.output_validation.status,
        report.output_validation.method,
        report.output_validation.cases,
        report
            .output_validation
            .evidence_sha256
            .map_or_else(|| "none".to_owned(), |digest| digest.to_string())
    );
    let _ = writeln!(
        output,
        "measurement_evidence: {:?}",
        report.measurement_evidence
    );
    let _ = writeln!(output, "compiler_evidence: {:?}", report.compiler_evidence);
    let _ = writeln!(
        output,
        "execution_evidence: {:?}",
        report.execution_evidence
    );
    let _ = writeln!(
        output,
        "backend_refinement: {:?}",
        report.backend_refinement
    );
    let _ = writeln!(
        output,
        "translation_validation: {:?}",
        report.translation_validation
    );
    output
}

pub fn build_triton_benchmark_campaign(
    label: &str,
    candidates: &[TritonCampaignCandidate<'_>],
) -> Result<TritonBenchmarkCampaign, TritonRegistryError> {
    if label.trim().is_empty() {
        return Err(TritonRegistryError::EmptyLabel);
    }
    if candidates.len() < 2 {
        return Err(TritonRegistryError::CampaignTooSmall);
    }
    let first = candidates[0];
    let mut lowerings = BTreeSet::new();
    let mut entries = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        validate_campaign_candidate(*candidate)?;
        if let Some(field) = campaign_incompatibility(first, *candidate) {
            return Err(TritonRegistryError::IncompatibleCampaign(field));
        }
        let lowering = candidate.benchmark_report.lowering;
        if !lowerings.insert(lowering) {
            return Err(TritonRegistryError::DuplicateCampaignLowering(lowering));
        }
        entries.push(TritonBenchmarkCampaignEntry {
            lowering,
            compiler_report: candidate.compiler_report.id,
            benchmark_report: candidate.benchmark_report.id,
            block_size: candidate.benchmark_report.block_size,
            num_warps: candidate.benchmark_report.num_warps,
            minimum_ns: candidate.benchmark_report.minimum_ns,
            median_lower_ns: candidate.benchmark_report.median_lower_ns,
            median_upper_ns: candidate.benchmark_report.median_upper_ns,
            maximum_ns: candidate.benchmark_report.maximum_ns,
            empirical_rank: 0,
        });
    }
    entries.sort_by_key(|entry| {
        (
            entry.median_upper_ns,
            entry.median_lower_ns,
            entry.minimum_ns,
            entry.maximum_ns,
            entry.benchmark_report,
        )
    });
    let mut previous_metrics = None;
    let mut previous_rank = 0;
    for (index, entry) in entries.iter_mut().enumerate() {
        let metrics = (
            entry.median_upper_ns,
            entry.median_lower_ns,
            entry.minimum_ns,
            entry.maximum_ns,
        );
        if previous_metrics != Some(metrics) {
            previous_rank =
                u64::try_from(index + 1).map_err(|_| TritonRegistryError::ArithmeticOverflow)?;
            previous_metrics = Some(metrics);
        }
        entry.empirical_rank = previous_rank;
    }
    let compatibility = campaign_compatibility_fingerprint(first);
    let mut campaign = TritonBenchmarkCampaign {
        schema: TRITON_BENCHMARK_CAMPAIGN_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        compatibility,
        entries,
        measurement_evidence: EvidenceSource::Measurement,
        claim_scope: "observed-compatible-candidates-only",
    };
    campaign.id = benchmark_campaign_fingerprint(&campaign);
    Ok(campaign)
}

pub fn audit_triton_benchmark_campaign(
    campaign: &TritonBenchmarkCampaign,
    candidates: &[TritonCampaignCandidate<'_>],
) -> Result<(), TritonRegistryError> {
    let expected = build_triton_benchmark_campaign(&campaign.label, candidates)?;
    if campaign.schema != TRITON_BENCHMARK_CAMPAIGN_SCHEMA || *campaign != expected {
        return Err(TritonRegistryError::CampaignNotCanonical);
    }
    Ok(())
}

#[must_use]
pub fn dump_triton_benchmark_campaign(campaign: &TritonBenchmarkCampaign) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRITON BENCHMARK CAMPAIGN {}", campaign.label);
    let _ = writeln!(output, "schema: {}", campaign.schema);
    let _ = writeln!(output, "id: {}", campaign.id);
    let _ = writeln!(output, "compatibility: {}", campaign.compatibility);
    let _ = writeln!(output, "candidates: {}", campaign.entries.len());
    let _ = writeln!(
        output,
        "measurement_evidence: {:?}",
        campaign.measurement_evidence
    );
    let _ = writeln!(output, "claim_scope: {}", campaign.claim_scope);
    let _ = writeln!(output, "global_optimality_claim: none");
    for entry in &campaign.entries {
        let _ = writeln!(
            output,
            "rank {}: lowering={},compiler={},benchmark={},block_size={},num_warps={},minimum_ns={},median_interval_ns={}..{},maximum_ns={}",
            entry.empirical_rank,
            entry.lowering,
            entry.compiler_report,
            entry.benchmark_report,
            entry.block_size,
            entry.num_warps,
            entry.minimum_ns,
            entry.median_lower_ns,
            entry.median_upper_ns,
            entry.maximum_ns
        );
    }
    output
}

fn validate_campaign_candidate(
    candidate: TritonCampaignCandidate<'_>,
) -> Result<(), TritonRegistryError> {
    if candidate.compiler_report.id != compiler_report_fingerprint(candidate.compiler_report) {
        return Err(TritonRegistryError::CompilerReportNotCanonical);
    }
    if candidate.benchmark_report.id != benchmark_report_fingerprint(candidate.benchmark_report) {
        return Err(TritonRegistryError::BenchmarkReportNotCanonical);
    }
    if candidate.benchmark_report.compiler_report != candidate.compiler_report.id {
        return Err(TritonRegistryError::BenchmarkReportMismatch(
            "compiler_report_id",
        ));
    }
    if candidate.benchmark_report.output_validation.status != TritonOutputValidationStatus::Passed {
        return Err(TritonRegistryError::UnvalidatedCampaignOutput(
            candidate.benchmark_report.id,
        ));
    }
    Ok(())
}

fn campaign_incompatibility(
    first: TritonCampaignCandidate<'_>,
    candidate: TritonCampaignCandidate<'_>,
) -> Option<&'static str> {
    let compiler_pairs = [
        (
            first.compiler_report.environment.triton_version.as_str(),
            candidate
                .compiler_report
                .environment
                .triton_version
                .as_str(),
            "triton_version",
        ),
        (
            first.compiler_report.environment.python_version.as_str(),
            candidate
                .compiler_report
                .environment
                .python_version
                .as_str(),
            "python_version",
        ),
        (
            first.compiler_report.environment.backend.as_str(),
            candidate.compiler_report.environment.backend.as_str(),
            "backend",
        ),
        (
            first.compiler_report.environment.target_arch.as_str(),
            candidate.compiler_report.environment.target_arch.as_str(),
            "target_arch",
        ),
        (
            first.compiler_report.environment.driver_version.as_str(),
            candidate
                .compiler_report
                .environment
                .driver_version
                .as_str(),
            "driver_version",
        ),
    ];
    if let Some((_, _, field)) = compiler_pairs.iter().find(|(left, right, _)| left != right) {
        return Some(field);
    }
    if first.compiler_report.environment.warp_size
        != candidate.compiler_report.environment.warp_size
    {
        return Some("warp_size");
    }
    benchmark_context_incompatibility(first.benchmark_report, candidate.benchmark_report)
}

fn benchmark_context_incompatibility(
    first: &TritonBenchmarkReport,
    candidate: &TritonBenchmarkReport,
) -> Option<&'static str> {
    let string_pairs = [
        (&first.device_name, &candidate.device_name, "device_name"),
        (&first.device_uuid, &candidate.device_uuid, "device_uuid"),
        (&first.host_os, &candidate.host_os, "host_os"),
        (&first.host_arch, &candidate.host_arch, "host_arch"),
        (&first.kernel_name, &candidate.kernel_name, "kernel_name"),
        (&first.timer, &candidate.timer, "timer"),
        (
            &first.synchronization,
            &candidate.synchronization,
            "synchronization",
        ),
    ];
    if let Some((_, _, field)) = string_pairs.iter().find(|(left, right, _)| left != right) {
        return Some(field);
    }
    let scalar_pairs = [
        (
            first.element_count,
            candidate.element_count,
            "element_count",
        ),
        (
            first.warmup_duration_ms,
            candidate.warmup_duration_ms,
            "warmup_duration_ms",
        ),
        (
            first.measurement_duration_ms,
            candidate.measurement_duration_ms,
            "measurement_duration_ms",
        ),
    ];
    if let Some((_, _, field)) = scalar_pairs.iter().find(|(left, right, _)| left != right) {
        return Some(field);
    }
    if first.input_sha256 != candidate.input_sha256 {
        return Some("input_sha256");
    }
    if first.harness_sha256 != candidate.harness_sha256 {
        return Some("harness_sha256");
    }
    None
}

fn campaign_compatibility_fingerprint(candidate: TritonCampaignCandidate<'_>) -> Digest {
    let compiler = candidate.compiler_report;
    let benchmark = candidate.benchmark_report;
    let mut bytes = CanonicalBytes::new("ritl.backend.triton.benchmark-compatibility/1");
    bytes.field_str("triton_version", &compiler.environment.triton_version);
    bytes.field_str("python_version", &compiler.environment.python_version);
    bytes.field_str("backend", &compiler.environment.backend);
    bytes.field_str("target_arch", &compiler.environment.target_arch);
    bytes.field_u64("warp_size", u64::from(compiler.environment.warp_size));
    bytes.field_str("driver_version", &compiler.environment.driver_version);
    bytes.field_str("device_name", &benchmark.device_name);
    bytes.field_str("device_uuid", &benchmark.device_uuid);
    bytes.field_str("host_os", &benchmark.host_os);
    bytes.field_str("host_arch", &benchmark.host_arch);
    bytes.field_str("kernel_name", &benchmark.kernel_name);
    bytes.field_u64("element_count", benchmark.element_count);
    bytes.field_digest("input_sha256", benchmark.input_sha256);
    bytes.field_digest("harness_sha256", benchmark.harness_sha256);
    bytes.field_str("timer", &benchmark.timer);
    bytes.field_str("synchronization", &benchmark.synchronization);
    bytes.field_u64("warmup_duration_ms", benchmark.warmup_duration_ms);
    bytes.field_u64("measurement_duration_ms", benchmark.measurement_duration_ms);
    bytes.finish()
}

fn validate_external_benchmark_report(
    report: &ExternalBenchmarkReport,
    compiler_report: &TritonCompilerReport,
    lowering: &TritonTileAddLowering,
) -> Result<(), TritonRegistryError> {
    if report.schema != EXTERNAL_TRITON_BENCHMARK_REPORT_SCHEMA {
        return Err(TritonRegistryError::MalformedBenchmarkReport(
            "unsupported schema".to_owned(),
        ));
    }
    for (name, value) in [
        ("device_name", report.device_name.as_str()),
        ("device_uuid", report.device_uuid.as_str()),
        ("host_os", report.host_os.as_str()),
        ("host_arch", report.host_arch.as_str()),
        ("timer", report.timer.as_str()),
        ("synchronization", report.synchronization.as_str()),
    ] {
        if value.is_empty() || value.trim() != value {
            return Err(TritonRegistryError::MalformedBenchmarkReport(format!(
                "`{name}` must be nonempty and trimmed"
            )));
        }
    }
    let compiler_id = Digest::from_hex(&report.compiler_report_id).map_err(|error| {
        TritonRegistryError::MalformedBenchmarkReport(format!(
            "invalid compiler_report_id: {error}"
        ))
    })?;
    for (matches, field) in [
        (compiler_id == compiler_report.id, "compiler_report_id"),
        (
            report.backend == compiler_report.environment.backend,
            "backend",
        ),
        (
            report.target_arch == compiler_report.environment.target_arch,
            "target_arch",
        ),
        (
            report.driver_version == compiler_report.environment.driver_version,
            "driver_version",
        ),
        (
            report.kernel_name == compiler_report.kernel_name,
            "kernel_name",
        ),
        (
            report.block_size == compiler_report.block_size,
            "block_size",
        ),
        (report.num_warps == compiler_report.num_warps, "num_warps"),
        (
            report.element_count == lowering.element_count,
            "element_count",
        ),
    ] {
        if !matches {
            return Err(TritonRegistryError::BenchmarkReportMismatch(field));
        }
    }
    if report.warmup_duration_ms == 0 || report.measurement_duration_ms == 0 {
        return Err(TritonRegistryError::MalformedBenchmarkReport(
            "warmup and measurement durations must be positive".to_owned(),
        ));
    }
    if report.samples_ns.is_empty() {
        return Err(TritonRegistryError::EmptyBenchmarkSamples);
    }
    if report.samples_ns.len() > 1_000_000 {
        return Err(TritonRegistryError::MalformedBenchmarkReport(
            "sample count exceeds one million".to_owned(),
        ));
    }
    if report.samples_ns.contains(&0) {
        return Err(TritonRegistryError::InvalidBenchmarkSample);
    }
    Ok(())
}

fn validate_output_validation(
    validation: &ExternalOutputValidation,
) -> Result<TritonOutputValidation, TritonRegistryError> {
    let status = match validation.status.as_str() {
        "not-run" => TritonOutputValidationStatus::NotRun,
        "passed" => TritonOutputValidationStatus::Passed,
        "failed" => TritonOutputValidationStatus::Failed,
        _ => return Err(TritonRegistryError::InvalidOutputValidation),
    };
    let evidence_sha256 = validation
        .evidence_sha256
        .as_deref()
        .map(|digest| parse_nonzero_report_digest(digest, "output validation evidence"))
        .transpose()?;
    let valid = match status {
        TritonOutputValidationStatus::NotRun => {
            validation.method == "none" && validation.cases == 0 && evidence_sha256.is_none()
        }
        TritonOutputValidationStatus::Passed | TritonOutputValidationStatus::Failed => {
            !validation.method.is_empty()
                && validation.method.trim() == validation.method
                && validation.method != "none"
                && validation.cases > 0
                && evidence_sha256.is_some()
        }
    };
    if !valid {
        return Err(TritonRegistryError::InvalidOutputValidation);
    }
    Ok(TritonOutputValidation {
        status,
        method: validation.method.clone(),
        cases: validation.cases,
        evidence_sha256,
    })
}

fn parse_nonzero_report_digest(text: &str, field: &str) -> Result<Digest, TritonRegistryError> {
    let digest = Digest::from_hex(text).map_err(|error| {
        TritonRegistryError::MalformedBenchmarkReport(format!("invalid {field}: {error}"))
    })?;
    if digest == Digest::ZERO {
        return Err(TritonRegistryError::MalformedBenchmarkReport(format!(
            "{field} must be nonzero"
        )));
    }
    Ok(digest)
}

fn validate_external_compiler_report(
    report: &ExternalCompilerReport,
    lowering: &TritonTileAddLowering,
) -> Result<(), TritonRegistryError> {
    if report.schema != EXTERNAL_TRITON_COMPILER_REPORT_SCHEMA {
        return Err(TritonRegistryError::MalformedCompilerReport(
            "unsupported schema".to_owned(),
        ));
    }
    for (name, value) in [
        ("triton_version", report.triton_version.as_str()),
        ("python_version", report.python_version.as_str()),
        ("target_arch", report.target_arch.as_str()),
        ("driver_version", report.driver_version.as_str()),
        ("kernel_name", report.kernel_name.as_str()),
    ] {
        if value.is_empty() || value.trim() != value {
            return Err(TritonRegistryError::MalformedCompilerReport(format!(
                "`{name}` must be nonempty and trimmed"
            )));
        }
    }
    if !matches!(report.backend.as_str(), "cuda" | "hip") {
        return Err(TritonRegistryError::UnsupportedCompilerBackend(
            report.backend.clone(),
        ));
    }
    if !report.warp_size.is_power_of_two() {
        return Err(TritonRegistryError::InvalidCompilerWarpSize);
    }
    if report.num_stages == 0 {
        return Err(TritonRegistryError::MalformedCompilerReport(
            "`num_stages` must be positive".to_owned(),
        ));
    }
    let source_sha256 = Digest::from_hex(&report.source_sha256).map_err(|error| {
        TritonRegistryError::MalformedCompilerReport(format!("invalid source_sha256: {error}"))
    })?;
    if source_sha256 != lowering.source.source_sha256 {
        return Err(TritonRegistryError::CompilerReportMismatch("source_sha256"));
    }
    if report.kernel_name != lowering.binding.implementation.entry_point {
        return Err(TritonRegistryError::CompilerReportMismatch("kernel_name"));
    }
    if report.block_size != lowering.policy.block_size {
        return Err(TritonRegistryError::CompilerReportMismatch("block_size"));
    }
    if report.num_warps != lowering.policy.num_warps {
        return Err(TritonRegistryError::CompilerReportMismatch("num_warps"));
    }
    Ok(())
}

fn validate_compiler_artifacts(
    report: &ExternalCompilerReport,
    payloads: &[TritonCompilerArtifactPayload],
) -> Result<Vec<TritonCompilerArtifact>, TritonRegistryError> {
    if report.artifacts.is_empty() {
        return Err(TritonRegistryError::EmptyCompilerArtifacts);
    }
    let payload_files = payloads
        .iter()
        .map(|payload| payload.file.as_str())
        .collect::<BTreeSet<_>>();
    if payload_files.len() != payloads.len() || payloads.len() != report.artifacts.len() {
        return Err(TritonRegistryError::MalformedCompilerReport(
            "artifact payload set is not exact".to_owned(),
        ));
    }
    let mut stages = BTreeSet::new();
    let mut artifacts = Vec::with_capacity(report.artifacts.len());
    for declared in &report.artifacts {
        if !is_python_identifier(&declared.stage) {
            return Err(TritonRegistryError::InvalidCompilerArtifact(format!(
                "invalid stage `{}`",
                declared.stage
            )));
        }
        if !stages.insert(declared.stage.as_str()) {
            return Err(TritonRegistryError::DuplicateCompilerStage(
                declared.stage.clone(),
            ));
        }
        validate_relative_artifact_path(&declared.file)?;
        let payload = payloads
            .iter()
            .find(|payload| payload.file == declared.file)
            .ok_or_else(|| TritonRegistryError::MissingArtifactPayload(declared.file.clone()))?;
        let byte_len = u64::try_from(payload.bytes.len())
            .map_err(|_| TritonRegistryError::ArithmeticOverflow)?;
        let declared_sha256 = Digest::from_hex(&declared.sha256).map_err(|error| {
            TritonRegistryError::InvalidCompilerArtifact(format!(
                "invalid SHA-256 for `{}`: {error}",
                declared.file
            ))
        })?;
        let actual_sha256 = sha256(&payload.bytes);
        if payload.bytes.is_empty()
            || declared.byte_len != byte_len
            || declared_sha256 != actual_sha256
        {
            return Err(TritonRegistryError::CompilerArtifactMismatch(
                declared.file.clone(),
            ));
        }
        artifacts.push(TritonCompilerArtifact {
            stage: declared.stage.clone(),
            file: declared.file.clone(),
            sha256: actual_sha256,
            byte_len,
        });
    }
    let required_binary = if report.backend == "cuda" {
        "cubin"
    } else {
        "hsaco"
    };
    if !stages.contains(required_binary) {
        return Err(TritonRegistryError::MissingCompilerBinary(
            required_binary.to_owned(),
        ));
    }
    artifacts.sort_by(|left, right| left.stage.cmp(&right.stage));
    Ok(artifacts)
}

fn validate_relative_artifact_path(file: &str) -> Result<(), TritonRegistryError> {
    let path = Path::new(file);
    if file.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(TritonRegistryError::InvalidCompilerArtifact(format!(
            "`{file}` is not a safe relative path"
        )));
    }
    Ok(())
}

#[must_use]
pub fn dump_triton_registry(registry: &TritonRegistry) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRITON IMPLEMENTATION REGISTRY {}", registry.label);
    let _ = writeln!(output, "schema: {}", registry.schema);
    let _ = writeln!(output, "id: {}", registry.id);
    let _ = writeln!(output, "bindings: {}", registry.bindings.len());
    let _ = writeln!(output, "backend: openai-triton");
    let _ = writeln!(
        output,
        "backend_replaceability: target-identity-independent-of-backend"
    );
    for (index, binding) in registry.bindings.iter().enumerate() {
        let _ = writeln!(output, "binding {index}: [{}] execution={},target={},actions={},certificate={},module={},entry={},source={},abi={},inputs={},outputs={},semantic_evidence={:?},backend_refinement={:?},compiler_evidence={:?}", binding.id, binding.execution, binding.target_fingerprint, join_actions(binding.target.actions()), binding.semantic_certificate, binding.implementation.module, binding.implementation.entry_point, binding.implementation.source_commitment, binding.implementation.abi_schema, join_values(&binding.boundary.inputs), join_values(&binding.boundary.outputs), binding.semantic_evidence, binding.backend_refinement, binding.compiler_evidence);
    }
    output
}

fn validate_certificate(
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
) -> Result<(), TritonRegistryError> {
    if certificate.execution_hash != execution_graph_hash(execution)
        || certificate.execution != execution.id
    {
        return Err(TritonRegistryError::ExecutionCertificateMismatch);
    }
    if certificate.mathematical_status != MathematicalStatus::Exact
        || !matches!(
            certificate.evidence_source,
            EvidenceSource::DerivedProof | EvidenceSource::ExternalProof
        )
    {
        return Err(TritonRegistryError::CertificateNotExactDerivedProof);
    }
    Ok(())
}

fn validate_target(
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
    target: &TritonBindingTarget,
) -> Result<(), TritonRegistryError> {
    match target {
        TritonBindingTarget::Action(_) => {}
        TritonBindingTarget::Fragment(actions) if actions.len() < 2 => {
            return Err(TritonRegistryError::SingletonFragment)
        }
        TritonBindingTarget::Fragment(actions) => {
            if actions.windows(2).any(|pair| pair[0] >= pair[1]) {
                return Err(TritonRegistryError::NonCanonicalFragment);
            }
        }
    }
    for action in target.actions() {
        if execution.action(*action).is_none() {
            return Err(TritonRegistryError::UnknownAction(*action));
        }
        if !certificate_covers_action(certificate, *action) {
            return Err(TritonRegistryError::ActionNotCoveredByCertificate(*action));
        }
    }
    Ok(())
}

fn certificate_covers_action(certificate: &ExactRefinementCertificate, action: ActionId) -> bool {
    match &certificate.proof {
        ExactProofCertificate::DirectConstruction(proof) => proof
            .action_to_semantic
            .iter()
            .any(|(covered, _)| *covered == action),
        ExactProofCertificate::WeakSimulation(proof) => proof
            .checked_action_summaries
            .iter()
            .any(|summary| summary.action() == action),
    }
}

fn derive_boundary(
    execution: &ExecutionGraph,
    target: &TritonBindingTarget,
    target_fingerprint: Digest,
) -> TritonBoundaryInterface {
    let selected = target.actions().iter().copied().collect::<BTreeSet<_>>();
    let mut produced = BTreeSet::new();
    let mut used = BTreeSet::new();
    for action_id in &selected {
        let action = execution.action(*action_id).expect("target was validated");
        used.extend(action.preconditions.iter().map(|(_, value)| *value));
        used.extend(action.call_args.iter().copied());
        produced.extend(action.effects.iter().map(|(_, value)| *value));
    }
    let inputs = used.difference(&produced).copied().collect::<Vec<_>>();
    let mut externally_used = BTreeSet::new();
    for action in &execution.actions {
        if selected.contains(&action.id) {
            continue;
        }
        externally_used.extend(action.preconditions.iter().map(|(_, value)| *value));
        externally_used.extend(action.call_args.iter().copied());
    }
    externally_used.extend(execution.decoder.iter().map(|decoder| decoder.exec_value));
    let outputs = produced
        .intersection(&externally_used)
        .copied()
        .collect::<Vec<_>>();
    let mut boundary = TritonBoundaryInterface {
        id: Digest::ZERO,
        inputs,
        outputs,
    };
    boundary.id = boundary_fingerprint(&boundary, target_fingerprint);
    boundary
}

struct TiledAddPattern {
    tile_count: u64,
    element_type: String,
    shape: Vec<u64>,
    element_count: u64,
}

type PartialSummary = (u64, u64, SemanticOpId, ExecValueId, ActionId);
type FinalizerSummary = (SemanticOpId, u64, Vec<ExecValueId>, ExecValueId);

fn validate_tiled_add_pattern(
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
    target: &TritonBindingTarget,
    boundary: &TritonBoundaryInterface,
) -> Result<TiledAddPattern, TritonRegistryError> {
    let ExactProofCertificate::WeakSimulation(proof) = &certificate.proof else {
        return Err(TritonRegistryError::UnsupportedTiledAdd(
            "target needs checked weak-simulation tile summaries",
        ));
    };
    if boundary.inputs.len() != 2 || boundary.outputs.len() != 1 {
        return Err(TritonRegistryError::UnsupportedTiledAdd(
            "logical boundary is not two inputs and one output",
        ));
    }
    let selected = target.actions().iter().copied().collect::<BTreeSet<_>>();
    let (partials, finalize) =
        collect_tiled_add_summaries(&proof.checked_action_summaries, &selected)?;
    let tile_count = validate_tiled_add_family(execution, boundary, &selected, partials, finalize)?;
    let (element_type, shape, element_count) = validate_tiled_add_signature(execution, boundary)?;
    Ok(TiledAddPattern {
        tile_count,
        element_type,
        shape,
        element_count,
    })
}

fn collect_tiled_add_summaries(
    summaries: &[CheckedActionSummary],
    selected: &BTreeSet<ActionId>,
) -> Result<(Vec<PartialSummary>, FinalizerSummary), TritonRegistryError> {
    let mut partials = Vec::new();
    let mut finalize = None;
    for summary in summaries {
        if !selected.contains(&summary.action()) {
            continue;
        }
        match summary {
            CheckedActionSummary::TileAddPartial {
                action,
                op,
                index,
                count,
                output,
            } => partials.push((*index, *count, *op, *output, *action)),
            CheckedActionSummary::TileAddFinalize {
                op,
                count,
                partials,
                output,
                ..
            } if finalize.is_none() => {
                finalize = Some((*op, *count, partials.clone(), *output));
            }
            _ => {
                return Err(TritonRegistryError::UnsupportedTiledAdd(
                    "target contains a non-tiled-add summary or multiple finalizers",
                ));
            }
        }
    }
    finalize
        .map(|finalize| (partials, finalize))
        .ok_or(TritonRegistryError::UnsupportedTiledAdd(
            "target has no tile-add finalizer",
        ))
}

fn validate_tiled_add_family(
    execution: &ExecutionGraph,
    boundary: &TritonBoundaryInterface,
    selected: &BTreeSet<ActionId>,
    mut partials: Vec<PartialSummary>,
    finalize: FinalizerSummary,
) -> Result<u64, TritonRegistryError> {
    let (op, tile_count, finalized_partials, output) = finalize;
    let expected_partial_count =
        usize::try_from(tile_count).map_err(|_| TritonRegistryError::ArithmeticOverflow)?;
    if tile_count == 0
        || partials.len() != expected_partial_count
        || selected.len() != expected_partial_count.saturating_add(1)
    {
        return Err(TritonRegistryError::UnsupportedTiledAdd(
            "target does not contain exactly one complete tile family",
        ));
    }
    partials.sort_by_key(|(index, ..)| *index);
    for (expected_index, (index, count, partial_op, _, action)) in partials.iter().enumerate() {
        let expected_index =
            u64::try_from(expected_index).map_err(|_| TritonRegistryError::ArithmeticOverflow)?;
        if *index != expected_index || *count != tile_count || *partial_op != op {
            return Err(TritonRegistryError::UnsupportedTiledAdd(
                "partial indices, counts, or semantic operations disagree",
            ));
        }
        let partial_action = execution
            .action(*action)
            .ok_or(TritonRegistryError::UnknownAction(*action))?;
        if partial_action.call_args.as_slice() != boundary.inputs.as_slice() {
            return Err(TritonRegistryError::UnsupportedTiledAdd(
                "partial action boundary differs from the fragment boundary",
            ));
        }
    }
    let ordered_partial_outputs = partials
        .iter()
        .map(|(_, _, _, output, _)| *output)
        .collect::<Vec<_>>();
    if finalized_partials != ordered_partial_outputs || output != boundary.outputs[0] {
        return Err(TritonRegistryError::UnsupportedTiledAdd(
            "finalizer does not consume the ordered partial family",
        ));
    }
    Ok(tile_count)
}

fn validate_tiled_add_signature(
    execution: &ExecutionGraph,
    boundary: &TritonBoundaryInterface,
) -> Result<(String, Vec<u64>, u64), TritonRegistryError> {
    let value = |id: ExecValueId| {
        execution
            .exec_values
            .get(id.0 as usize)
            .filter(|value| value.id == id)
            .ok_or(TritonRegistryError::UnsupportedTiledAdd(
                "boundary execution value is missing",
            ))
    };
    let reference = &value(boundary.outputs[0])?.signature;
    for id in boundary.inputs.iter().chain(boundary.outputs.iter()) {
        if &value(*id)?.signature != reference {
            return Err(TritonRegistryError::UnsupportedTiledAdd(
                "boundary tensor signatures differ",
            ));
        }
    }
    if !matches!(reference.element.as_str(), "f16" | "bf16" | "f32" | "f64") {
        return Err(TritonRegistryError::UnsupportedTiledAdd(
            "initial lowering supports f16, bf16, f32, and f64",
        ));
    }
    let element_count = reference.shape.iter().try_fold(1_u64, |total, extent| {
        if *extent == 0 {
            None
        } else {
            total.checked_mul(*extent)
        }
    });
    let Some(element_count) = element_count else {
        return Err(TritonRegistryError::ArithmeticOverflow);
    };
    Ok((
        reference.element.clone(),
        reference.shape.clone(),
        element_count,
    ))
}

fn generate_tiled_add_source(
    label: &str,
    entry_point: &str,
    policy: &TritonTileAddPolicy,
    pattern: &TiledAddPattern,
) -> String {
    let mut source = String::new();
    let _ = writeln!(source, "# Generated by RITL R4B: {}", label.trim());
    let _ = writeln!(
        source,
        "# Logical tensor: {} {:?}; RITL tile count: {}",
        pattern.element_type, pattern.shape, pattern.tile_count
    );
    let _ = writeln!(source, "# Backend semantic refinement remains OPEN.");
    let _ = writeln!(source);
    let _ = writeln!(source, "import triton");
    let _ = writeln!(source, "import triton.language as tl");
    let _ = writeln!(source);
    let _ = writeln!(source, "@triton.jit");
    let _ = writeln!(
        source,
        "def {entry_point}(x_ptr, y_ptr, output_ptr, n_elements, BLOCK_SIZE: tl.constexpr):"
    );
    let _ = writeln!(source, "    pid = tl.program_id(axis=0)");
    let _ = writeln!(source, "    block_start = pid * BLOCK_SIZE");
    let _ = writeln!(
        source,
        "    offsets = block_start + tl.arange(0, BLOCK_SIZE)"
    );
    let _ = writeln!(source, "    mask = offsets < n_elements");
    let _ = writeln!(source, "    x = tl.load(x_ptr + offsets, mask=mask)");
    let _ = writeln!(source, "    y = tl.load(y_ptr + offsets, mask=mask)");
    let _ = writeln!(source, "    result = x + y");
    let _ = writeln!(
        source,
        "    tl.store(output_ptr + offsets, result, mask=mask)"
    );
    let _ = writeln!(source);
    let _ = writeln!(source, "def launch_{entry_point}(x, y, output):");
    let _ = writeln!(source, "    n_elements = {}", pattern.element_count);
    let _ = writeln!(
        source,
        "    grid = lambda meta: (triton.cdiv(n_elements, meta[\"BLOCK_SIZE\"]),)"
    );
    let _ = writeln!(
        source,
        "    {entry_point}[grid](x, y, output, n_elements, BLOCK_SIZE={}, num_warps={})",
        policy.block_size, policy.num_warps
    );
    let _ = writeln!(source, "    return output");
    source
}

fn is_python_identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first == b'_' || first.is_ascii_alphabetic())
        && bytes.all(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
}

fn implementation_fingerprint(implementation: &TritonImplementation) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_IMPLEMENTATION_SCHEMA);
    bytes.field_str("label", &implementation.label);
    bytes.field_str("module", &implementation.module);
    bytes.field_str("entry_point", &implementation.entry_point);
    bytes.field_digest("source_commitment", implementation.source_commitment);
    bytes.field_str("abi_schema", implementation.abi_schema);
    bytes.field_str(
        "declaration_evidence",
        evidence_source_name(implementation.declaration_evidence),
    );
    bytes.finish()
}

fn tile_add_policy_fingerprint(policy: &TritonTileAddPolicy) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_TILE_ADD_POLICY_SCHEMA);
    bytes.field_str("label", &policy.label);
    bytes.field_u64("block_size", u64::from(policy.block_size));
    bytes.field_u64("num_warps", u64::from(policy.num_warps));
    bytes.finish()
}

fn generated_source_fingerprint(
    source: &TritonGeneratedSource,
    policy: Digest,
    target: Digest,
) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_GENERATED_SOURCE_SCHEMA);
    bytes.field_digest("source_sha256", source.source_sha256);
    bytes.field_digest("policy", policy);
    bytes.field_digest("target", target);
    bytes.finish()
}

fn lowering_fingerprint(lowering: &TritonTileAddLowering) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_TILE_ADD_LOWERING_SCHEMA);
    bytes.field_str("label", &lowering.label);
    bytes.field_digest("policy", lowering.policy.id);
    bytes.field_digest("binding", lowering.binding.id);
    bytes.field_digest("source", lowering.source.id);
    bytes.field_u64("tile_count", lowering.tile_count);
    bytes.field_str("element_type", &lowering.element_type);
    for extent in &lowering.shape {
        bytes.field_u64("shape", *extent);
    }
    bytes.field_u64("element_count", lowering.element_count);
    bytes.field_str("translation_validation", "open");
    bytes.finish()
}

fn compiler_report_fingerprint(report: &TritonCompilerReport) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_COMPILER_REPORT_SCHEMA);
    bytes.field_str("label", &report.label);
    bytes.field_digest("lowering", report.lowering);
    bytes.field_digest("source_sha256", report.source_sha256);
    bytes.field_digest("report_sha256", report.report_sha256);
    bytes.field_u64("report_byte_len", report.report_byte_len);
    bytes.field_str("triton_version", &report.environment.triton_version);
    bytes.field_str("python_version", &report.environment.python_version);
    bytes.field_str("backend", &report.environment.backend);
    bytes.field_str("target_arch", &report.environment.target_arch);
    bytes.field_u64("warp_size", u64::from(report.environment.warp_size));
    bytes.field_str("driver_version", &report.environment.driver_version);
    bytes.field_str("kernel_name", &report.kernel_name);
    bytes.field_u64("block_size", u64::from(report.block_size));
    bytes.field_u64("num_warps", u64::from(report.num_warps));
    bytes.field_u64("num_stages", u64::from(report.num_stages));
    bytes.field_u64("shared_memory_bytes", report.shared_memory_bytes);
    for (index, artifact) in report.artifacts.iter().enumerate() {
        bytes.field_str(&format!("artifact.{index}.stage"), &artifact.stage);
        bytes.field_str(&format!("artifact.{index}.file"), &artifact.file);
        bytes.field_digest(&format!("artifact.{index}.sha256"), artifact.sha256);
        bytes.field_u64(&format!("artifact.{index}.byte_len"), artifact.byte_len);
    }
    bytes.field_str("compiler_evidence", "imported");
    bytes.field_str("backend_refinement", "open");
    bytes.field_str("translation_validation", "open");
    bytes.finish()
}

fn benchmark_report_fingerprint(report: &TritonBenchmarkReport) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_BENCHMARK_REPORT_SCHEMA);
    bytes.field_str("label", &report.label);
    bytes.field_digest("compiler_report", report.compiler_report);
    bytes.field_digest("lowering", report.lowering);
    bytes.field_digest("raw_report_sha256", report.raw_report_sha256);
    bytes.field_u64("raw_report_byte_len", report.raw_report_byte_len);
    bytes.field_str("device_name", &report.device_name);
    bytes.field_str("device_uuid", &report.device_uuid);
    bytes.field_str("backend", &report.backend);
    bytes.field_str("target_arch", &report.target_arch);
    bytes.field_str("driver_version", &report.driver_version);
    bytes.field_str("host_os", &report.host_os);
    bytes.field_str("host_arch", &report.host_arch);
    bytes.field_str("kernel_name", &report.kernel_name);
    bytes.field_u64("block_size", u64::from(report.block_size));
    bytes.field_u64("num_warps", u64::from(report.num_warps));
    bytes.field_u64("element_count", report.element_count);
    bytes.field_digest("input_sha256", report.input_sha256);
    bytes.field_digest("harness_sha256", report.harness_sha256);
    bytes.field_str("timer", &report.timer);
    bytes.field_str("synchronization", &report.synchronization);
    bytes.field_u64("warmup_duration_ms", report.warmup_duration_ms);
    bytes.field_u64("measurement_duration_ms", report.measurement_duration_ms);
    for sample in &report.samples_ns {
        bytes.field_u64("sample_ns", *sample);
    }
    bytes.field_u64("minimum_ns", report.minimum_ns);
    bytes.field_u64("median_lower_ns", report.median_lower_ns);
    bytes.field_u64("median_upper_ns", report.median_upper_ns);
    bytes.field_u64("maximum_ns", report.maximum_ns);
    bytes.field_str(
        "output_validation_status",
        match report.output_validation.status {
            TritonOutputValidationStatus::NotRun => "not-run",
            TritonOutputValidationStatus::Passed => "passed",
            TritonOutputValidationStatus::Failed => "failed",
        },
    );
    bytes.field_str("output_validation_method", &report.output_validation.method);
    bytes.field_u64("output_validation_cases", report.output_validation.cases);
    if let Some(evidence) = report.output_validation.evidence_sha256 {
        bytes.field_digest("output_validation_evidence", evidence);
    }
    bytes.field_str("measurement_evidence", "measurement");
    bytes.field_str("compiler_evidence", "imported");
    bytes.field_str("execution_evidence", "observed");
    bytes.field_str("backend_refinement", "open");
    bytes.field_str("translation_validation", "open");
    bytes.finish()
}

fn benchmark_campaign_fingerprint(campaign: &TritonBenchmarkCampaign) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_BENCHMARK_CAMPAIGN_SCHEMA);
    bytes.field_str("label", &campaign.label);
    bytes.field_digest("compatibility", campaign.compatibility);
    for (index, entry) in campaign.entries.iter().enumerate() {
        bytes.field_digest(&format!("entry.{index}.lowering"), entry.lowering);
        bytes.field_digest(
            &format!("entry.{index}.compiler_report"),
            entry.compiler_report,
        );
        bytes.field_digest(
            &format!("entry.{index}.benchmark_report"),
            entry.benchmark_report,
        );
        bytes.field_u64(
            &format!("entry.{index}.block_size"),
            u64::from(entry.block_size),
        );
        bytes.field_u64(
            &format!("entry.{index}.num_warps"),
            u64::from(entry.num_warps),
        );
        bytes.field_u64(&format!("entry.{index}.minimum_ns"), entry.minimum_ns);
        bytes.field_u64(
            &format!("entry.{index}.median_lower_ns"),
            entry.median_lower_ns,
        );
        bytes.field_u64(
            &format!("entry.{index}.median_upper_ns"),
            entry.median_upper_ns,
        );
        bytes.field_u64(&format!("entry.{index}.maximum_ns"), entry.maximum_ns);
        bytes.field_u64(
            &format!("entry.{index}.empirical_rank"),
            entry.empirical_rank,
        );
    }
    bytes.field_str("measurement_evidence", "measurement");
    bytes.field_str("claim_scope", campaign.claim_scope);
    bytes.finish()
}

fn target_fingerprint(
    execution: &ExecutionGraph,
    certificate: &ExactRefinementCertificate,
    target: &TritonBindingTarget,
) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.backend.target/1");
    bytes.field_digest("execution", execution_graph_hash(execution));
    bytes.field_digest("semantic_certificate", certificate.certificate_id);
    bytes.field_str(
        "target_kind",
        match target {
            TritonBindingTarget::Action(_) => "action",
            TritonBindingTarget::Fragment(_) => "fragment",
        },
    );
    for action in target.actions() {
        bytes.field_u64("action", u64::from(action.0));
    }
    bytes.finish()
}

fn boundary_fingerprint(boundary: &TritonBoundaryInterface, target: Digest) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_ABI_SCHEMA);
    bytes.field_digest("target", target);
    for value in &boundary.inputs {
        bytes.field_u64("input", u64::from(value.0));
    }
    for value in &boundary.outputs {
        bytes.field_u64("output", u64::from(value.0));
    }
    bytes.finish()
}

fn binding_fingerprint(binding: &TritonBinding) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_BINDING_SCHEMA);
    bytes.field_str("label", &binding.label);
    bytes.field_digest("execution", binding.execution);
    bytes.field_digest("semantic_certificate", binding.semantic_certificate);
    bytes.field_digest("target", binding.target_fingerprint);
    bytes.field_digest("boundary", binding.boundary.id);
    bytes.field_digest("implementation", binding.implementation.id);
    bytes.field_str(
        "semantic_evidence",
        evidence_source_name(binding.semantic_evidence),
    );
    bytes.field_str("backend_refinement", "open");
    bytes.field_str("compiler_evidence", "absent");
    bytes.finish()
}

fn registry_fingerprint(registry: &TritonRegistry) -> Digest {
    let mut bytes = CanonicalBytes::new(TRITON_REGISTRY_SCHEMA);
    bytes.field_str("label", &registry.label);
    for (index, binding) in registry.bindings.iter().enumerate() {
        bytes.field_digest(&format!("binding.{index}"), binding.id);
    }
    bytes.finish()
}

fn join_actions(actions: &[ActionId]) -> String {
    actions
        .iter()
        .map(|action| action.0.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn join_values(values: &[ExecValueId]) -> String {
    values
        .iter()
        .map(|value| value.0.to_string())
        .collect::<Vec<_>>()
        .join(",")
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

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_proof::CertificationResult;

    fn fixture(source: &str) -> (ExecutionGraph, ExactRefinementCertificate) {
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let certificate = ritl_proof::check_all_certifications(&hir, &semantics, &executions)
            .into_iter()
            .find_map(|(_, result)| match result {
                CertificationResult::Proved(certificate) => Some(certificate),
                _ => None,
            })
            .unwrap();
        let execution = executions.graph(certificate.execution).unwrap().clone();
        (execution, certificate)
    }

    fn implementation() -> TritonImplementation {
        let mut bytes = CanonicalBytes::new("ritl.test.triton-source/1");
        bytes.field_str("source", "synthetic fixture, not executable source");
        define_triton_implementation(
            "fixture implementation",
            "fixture_kernels",
            "fused_kernel",
            bytes.finish(),
        )
        .unwrap()
    }

    #[test]
    fn certified_fused_action_can_be_registered_without_backend_proof() {
        let (execution, certificate) = fixture(include_str!(
            "../../../examples/fused_chain_weak_simulation.ritl"
        ));
        let target = define_triton_target(vec![execution.actions[0].id]).unwrap();
        let binding = bind_triton_implementation(
            "fused binding",
            &execution,
            &certificate,
            target,
            &implementation(),
        )
        .unwrap();
        assert_eq!(binding.boundary().inputs(), &[ExecValueId(0)]);
        assert_eq!(binding.boundary().outputs(), &[ExecValueId(1)]);
        assert_eq!(
            binding.backend_refinement(),
            TritonBackendRefinementStatus::Open
        );
        assert_eq!(
            binding.compiler_evidence(),
            TritonCompilerEvidenceStatus::Absent
        );
        audit_triton_binding(&binding, &execution, &certificate).unwrap();
        let registry = build_triton_registry("r4a", &[binding]).unwrap();
        audit_triton_registry(&registry).unwrap();
    }

    #[test]
    fn certified_tiled_fragment_derives_only_external_boundary_values() {
        let (execution, certificate) = fixture(include_str!(
            "../../../examples/tiled_add_weak_simulation.ritl"
        ));
        let target =
            define_triton_target(execution.actions.iter().map(|action| action.id).collect())
                .unwrap();
        let binding = bind_triton_implementation(
            "tiled fragment",
            &execution,
            &certificate,
            target,
            &implementation(),
        )
        .unwrap();
        assert_eq!(
            binding.boundary().inputs(),
            &[ExecValueId(0), ExecValueId(1)]
        );
        assert_eq!(binding.boundary().outputs(), &[ExecValueId(4)]);
    }

    #[test]
    fn audit_rejects_a_fabricated_backend_refinement() {
        let (execution, certificate) = fixture(include_str!(
            "../../../examples/fused_chain_weak_simulation.ritl"
        ));
        let target = define_triton_target(vec![execution.actions[0].id]).unwrap();
        let mut binding = bind_triton_implementation(
            "fused binding",
            &execution,
            &certificate,
            target,
            &implementation(),
        )
        .unwrap();
        binding.semantic_certificate = Digest::ZERO;
        assert!(matches!(
            audit_triton_binding(&binding, &execution, &certificate),
            Err(TritonRegistryError::BindingNotCanonical)
        ));
    }

    fn lower_tiled_add(
        block_size: u32,
    ) -> (
        ExecutionGraph,
        ExactRefinementCertificate,
        TritonTileAddLowering,
    ) {
        let (execution, certificate) = fixture(include_str!(
            "../../../examples/tiled_add_weak_simulation.ritl"
        ));
        let target =
            define_triton_target(execution.actions.iter().map(|action| action.id).collect())
                .unwrap();
        let policy = define_triton_tile_add_policy("test policy", block_size, 4).unwrap();
        let lowering = lower_certified_tiled_add_to_triton(
            "test tiled add",
            &execution,
            &certificate,
            target,
            &policy,
            "generated_tiled_add",
            "tiled_add_kernel",
        )
        .unwrap();
        (execution, certificate, lowering)
    }

    fn synthetic_compiler_report(
        lowering: &TritonTileAddLowering,
    ) -> (Vec<u8>, Vec<TritonCompilerArtifactPayload>) {
        let ttir = b"synthetic ttir fixture".to_vec();
        let cubin = b"synthetic cubin fixture".to_vec();
        let report = format!(
            concat!(
                "{{",
                "\"schema\":\"ritl.external.triton.compiler-report/1\",",
                "\"triton_version\":\"test-only\",",
                "\"python_version\":\"test-only\",",
                "\"backend\":\"cuda\",",
                "\"target_arch\":\"sm_test\",",
                "\"warp_size\":32,",
                "\"driver_version\":\"test-only\",",
                "\"kernel_name\":\"tiled_add_kernel\",",
                "\"source_sha256\":\"{}\",",
                "\"block_size\":{},",
                "\"num_warps\":{},",
                "\"num_stages\":3,",
                "\"shared_memory_bytes\":0,",
                "\"artifacts\":[",
                "{{\"stage\":\"ttir\",\"file\":\"kernel.ttir\",",
                "\"sha256\":\"{}\",\"byte_len\":{}}},",
                "{{\"stage\":\"cubin\",\"file\":\"kernel.cubin\",",
                "\"sha256\":\"{}\",\"byte_len\":{}}}",
                "]}}"
            ),
            lowering.source().source_sha256(),
            lowering.policy().block_size(),
            lowering.policy().num_warps(),
            sha256(&ttir),
            ttir.len(),
            sha256(&cubin),
            cubin.len()
        )
        .into_bytes();
        let payloads = vec![
            TritonCompilerArtifactPayload::new("kernel.ttir", ttir),
            TritonCompilerArtifactPayload::new("kernel.cubin", cubin),
        ];
        (report, payloads)
    }

    fn synthetic_benchmark_report(compiler_report: &TritonCompilerReport) -> Vec<u8> {
        let input_sha256 = sha256(b"synthetic benchmark inputs");
        let harness_sha256 = sha256(b"synthetic benchmark harness");
        let validation_sha256 = sha256(b"synthetic output validation");
        format!(
            concat!(
                "{{",
                "\"schema\":\"ritl.external.triton.benchmark-report/1\",",
                "\"compiler_report_id\":\"{}\",",
                "\"device_name\":\"synthetic-test-only\",",
                "\"device_uuid\":\"synthetic-test-only\",",
                "\"backend\":\"cuda\",",
                "\"target_arch\":\"sm_test\",",
                "\"driver_version\":\"test-only\",",
                "\"host_os\":\"synthetic-test-only\",",
                "\"host_arch\":\"synthetic-test-only\",",
                "\"kernel_name\":\"tiled_add_kernel\",",
                "\"block_size\":{},",
                "\"num_warps\":{},",
                "\"element_count\":1,",
                "\"input_sha256\":\"{}\",",
                "\"harness_sha256\":\"{}\",",
                "\"timer\":\"synthetic-test-only\",",
                "\"synchronization\":\"synthetic-test-only\",",
                "\"warmup_duration_ms\":25,",
                "\"measurement_duration_ms\":100,",
                "\"samples_ns\":[1200,1000,1100,1300],",
                "\"output_validation\":{{",
                "\"status\":\"passed\",",
                "\"method\":\"synthetic-test-only\",",
                "\"cases\":4,",
                "\"evidence_sha256\":\"{}\"",
                "}}}}"
            ),
            compiler_report.id(),
            compiler_report.block_size,
            compiler_report.num_warps,
            input_sha256,
            harness_sha256,
            validation_sha256
        )
        .into_bytes()
    }

    #[test]
    fn certified_tiled_add_generates_deterministic_source() {
        let (execution, certificate, lowering) = lower_tiled_add(128);
        assert_eq!(lowering.tile_count(), 2);
        assert_eq!(lowering.element_count(), 1);
        assert_eq!(
            lowering.translation_validation(),
            TritonTranslationValidationStatus::Open
        );
        assert_eq!(
            lowering.binding().backend_refinement(),
            TritonBackendRefinementStatus::Open
        );
        assert_eq!(
            lowering.binding().compiler_evidence(),
            TritonCompilerEvidenceStatus::Absent
        );
        assert_eq!(
            lowering.source().source_sha256(),
            sha256(lowering.source().text().as_bytes())
        );
        assert!(lowering.source().text().contains("@triton.jit"));
        assert!(lowering
            .source()
            .text()
            .contains("tl.arange(0, BLOCK_SIZE)"));
        assert!(lowering
            .source()
            .text()
            .contains("mask = offsets < n_elements"));
        audit_triton_tile_add_lowering(&lowering, &execution, &certificate).unwrap();
    }

    #[test]
    fn generated_source_is_content_addressed_and_policy_sensitive() {
        let (_, _, first) = lower_tiled_add(128);
        let (_, _, second) = lower_tiled_add(256);
        assert_ne!(first.policy().id(), second.policy().id());
        assert_ne!(
            first.source().source_sha256(),
            second.source().source_sha256()
        );
        assert_ne!(first.source().id(), second.source().id());
        assert_ne!(first.id(), second.id());
    }

    #[test]
    fn audit_rejects_tampered_generated_source() {
        let (execution, certificate, mut lowering) = lower_tiled_add(128);
        lowering.source.text.push_str("# tampered\n");
        assert!(matches!(
            audit_triton_tile_add_lowering(&lowering, &execution, &certificate),
            Err(TritonRegistryError::LoweringNotCanonical)
        ));
    }

    #[test]
    fn compiler_report_import_binds_exact_lowering_and_artifact_bytes() {
        let (execution, certificate, lowering) = lower_tiled_add(128);
        let (report_bytes, payloads) = synthetic_compiler_report(&lowering);
        let report = import_triton_compiler_report(
            "synthetic compiler fixture",
            &lowering,
            &report_bytes,
            &payloads,
        )
        .unwrap();
        assert_eq!(
            report.compiler_evidence(),
            TritonCompilerEvidenceStatus::Imported
        );
        assert_eq!(
            report.backend_refinement(),
            TritonBackendRefinementStatus::Open
        );
        assert_eq!(
            report.translation_validation(),
            TritonTranslationValidationStatus::Open
        );
        assert_eq!(report.environment().backend(), "cuda");
        assert_eq!(report.artifacts().len(), 2);
        assert_eq!(report.artifacts()[0].stage(), "cubin");
        assert_eq!(report.artifacts()[1].stage(), "ttir");
        audit_triton_compiler_report(
            &report,
            &lowering,
            &execution,
            &certificate,
            &report_bytes,
            &payloads,
        )
        .unwrap();
    }

    #[test]
    fn compiler_report_rejects_modified_binary_payload() {
        let (_, _, lowering) = lower_tiled_add(128);
        let (report_bytes, mut payloads) = synthetic_compiler_report(&lowering);
        payloads[1].bytes.push(0);
        assert!(matches!(
            import_triton_compiler_report("modified binary", &lowering, &report_bytes, &payloads),
            Err(TritonRegistryError::CompilerArtifactMismatch(_))
        ));
    }

    #[test]
    fn compiler_report_rejects_another_source_commitment() {
        let (_, _, lowering) = lower_tiled_add(128);
        let (report_bytes, payloads) = synthetic_compiler_report(&lowering);
        let report_text = String::from_utf8(report_bytes).unwrap();
        let changed = report_text
            .replace(
                &lowering.source().source_sha256().to_string(),
                &Digest::ZERO.to_string(),
            )
            .into_bytes();
        assert!(matches!(
            import_triton_compiler_report("wrong source", &lowering, &changed, &payloads),
            Err(TritonRegistryError::CompilerReportMismatch("source_sha256"))
        ));
    }

    #[test]
    fn compiler_report_audit_rejects_tampered_import() {
        let (execution, certificate, lowering) = lower_tiled_add(128);
        let (report_bytes, payloads) = synthetic_compiler_report(&lowering);
        let mut report = import_triton_compiler_report(
            "synthetic compiler fixture",
            &lowering,
            &report_bytes,
            &payloads,
        )
        .unwrap();
        report.shared_memory_bytes = 1;
        assert!(matches!(
            audit_triton_compiler_report(
                &report,
                &lowering,
                &execution,
                &certificate,
                &report_bytes,
                &payloads,
            ),
            Err(TritonRegistryError::CompilerReportNotCanonical)
        ));
    }

    #[test]
    fn benchmark_report_preserves_raw_samples_and_separate_evidence() {
        let (execution, certificate, lowering) = lower_tiled_add(128);
        let (compiler_bytes, payloads) = synthetic_compiler_report(&lowering);
        let compiler_report = import_triton_compiler_report(
            "synthetic compiler fixture",
            &lowering,
            &compiler_bytes,
            &payloads,
        )
        .unwrap();
        let benchmark_bytes = synthetic_benchmark_report(&compiler_report);
        let report = import_triton_benchmark_report(
            "synthetic benchmark fixture",
            &compiler_report,
            &lowering,
            &benchmark_bytes,
        )
        .unwrap();
        assert_eq!(report.samples_ns(), &[1200, 1000, 1100, 1300]);
        assert_eq!(report.minimum_ns(), 1000);
        assert_eq!(report.median_interval_ns(), (1100, 1200));
        assert_eq!(report.maximum_ns(), 1300);
        assert_eq!(report.measurement_evidence(), EvidenceSource::Measurement);
        assert_eq!(
            report.execution_evidence(),
            TritonExecutionEvidenceStatus::Observed
        );
        assert_eq!(
            report.output_validation().status(),
            TritonOutputValidationStatus::Passed
        );
        audit_triton_benchmark_report(
            &report,
            &compiler_report,
            &lowering,
            TritonBenchmarkAuditInputs {
                execution: &execution,
                certificate: &certificate,
                compiler_report_bytes: &compiler_bytes,
                compiler_payloads: &payloads,
                benchmark_report_bytes: &benchmark_bytes,
            },
        )
        .unwrap();
    }

    #[test]
    fn benchmark_report_rejects_zero_duration_sample() {
        let (_, _, lowering) = lower_tiled_add(128);
        let (compiler_bytes, payloads) = synthetic_compiler_report(&lowering);
        let compiler_report = import_triton_compiler_report(
            "synthetic compiler fixture",
            &lowering,
            &compiler_bytes,
            &payloads,
        )
        .unwrap();
        let text = String::from_utf8(synthetic_benchmark_report(&compiler_report)).unwrap();
        let changed = text.replace("[1200,1000,1100,1300]", "[1200,0,1100,1300]");
        assert!(matches!(
            import_triton_benchmark_report(
                "zero sample",
                &compiler_report,
                &lowering,
                changed.as_bytes(),
            ),
            Err(TritonRegistryError::InvalidBenchmarkSample)
        ));
    }

    #[test]
    fn benchmark_report_rejects_another_compiler_identity() {
        let (_, _, lowering) = lower_tiled_add(128);
        let (compiler_bytes, payloads) = synthetic_compiler_report(&lowering);
        let compiler_report = import_triton_compiler_report(
            "synthetic compiler fixture",
            &lowering,
            &compiler_bytes,
            &payloads,
        )
        .unwrap();
        let text = String::from_utf8(synthetic_benchmark_report(&compiler_report)).unwrap();
        let changed = text.replace(&compiler_report.id().to_string(), &Digest::ZERO.to_string());
        assert!(matches!(
            import_triton_benchmark_report(
                "wrong compiler",
                &compiler_report,
                &lowering,
                changed.as_bytes(),
            ),
            Err(TritonRegistryError::BenchmarkReportMismatch(
                "compiler_report_id"
            ))
        ));
    }

    #[test]
    fn benchmark_audit_rejects_tampered_statistics() {
        let (execution, certificate, lowering) = lower_tiled_add(128);
        let (compiler_bytes, payloads) = synthetic_compiler_report(&lowering);
        let compiler_report = import_triton_compiler_report(
            "synthetic compiler fixture",
            &lowering,
            &compiler_bytes,
            &payloads,
        )
        .unwrap();
        let benchmark_bytes = synthetic_benchmark_report(&compiler_report);
        let mut report = import_triton_benchmark_report(
            "synthetic benchmark fixture",
            &compiler_report,
            &lowering,
            &benchmark_bytes,
        )
        .unwrap();
        report.minimum_ns = 1;
        assert!(matches!(
            audit_triton_benchmark_report(
                &report,
                &compiler_report,
                &lowering,
                TritonBenchmarkAuditInputs {
                    execution: &execution,
                    certificate: &certificate,
                    compiler_report_bytes: &compiler_bytes,
                    compiler_payloads: &payloads,
                    benchmark_report_bytes: &benchmark_bytes,
                },
            ),
            Err(TritonRegistryError::BenchmarkReportNotCanonical)
        ));
    }

    #[test]
    fn compatible_campaign_ranks_distinct_lowerings_without_optimality_claim() {
        let (_, _, lowering_128) = lower_tiled_add(128);
        let (compiler_bytes_128, payloads_128) = synthetic_compiler_report(&lowering_128);
        let compiler_128 = import_triton_compiler_report(
            "compiler 128",
            &lowering_128,
            &compiler_bytes_128,
            &payloads_128,
        )
        .unwrap();
        let benchmark_bytes_128 = synthetic_benchmark_report(&compiler_128);
        let benchmark_128 = import_triton_benchmark_report(
            "benchmark 128",
            &compiler_128,
            &lowering_128,
            &benchmark_bytes_128,
        )
        .unwrap();

        let (_, _, lowering_256) = lower_tiled_add(256);
        let (compiler_bytes_256, payloads_256) = synthetic_compiler_report(&lowering_256);
        let compiler_256 = import_triton_compiler_report(
            "compiler 256",
            &lowering_256,
            &compiler_bytes_256,
            &payloads_256,
        )
        .unwrap();
        let benchmark_text = String::from_utf8(synthetic_benchmark_report(&compiler_256)).unwrap();
        let benchmark_bytes_256 = benchmark_text
            .replace("[1200,1000,1100,1300]", "[800,700,750,850]")
            .into_bytes();
        let benchmark_256 = import_triton_benchmark_report(
            "benchmark 256",
            &compiler_256,
            &lowering_256,
            &benchmark_bytes_256,
        )
        .unwrap();

        let candidates = [
            TritonCampaignCandidate {
                compiler_report: &compiler_128,
                benchmark_report: &benchmark_128,
            },
            TritonCampaignCandidate {
                compiler_report: &compiler_256,
                benchmark_report: &benchmark_256,
            },
        ];
        let campaign = build_triton_benchmark_campaign("synthetic campaign", &candidates).unwrap();
        assert_eq!(campaign.entries().len(), 2);
        assert_eq!(campaign.entries()[0].block_size(), 256);
        assert_eq!(campaign.entries()[0].empirical_rank(), 1);
        assert_eq!(campaign.entries()[1].block_size(), 128);
        assert_eq!(campaign.entries()[1].empirical_rank(), 2);
        assert!(dump_triton_benchmark_campaign(&campaign).contains("global_optimality_claim: none"));
        audit_triton_benchmark_campaign(&campaign, &candidates).unwrap();
    }

    #[test]
    fn campaign_rejects_incompatible_input_commitment() {
        let (_, _, lowering_128) = lower_tiled_add(128);
        let (bytes_128, payloads_128) = synthetic_compiler_report(&lowering_128);
        let compiler_128 =
            import_triton_compiler_report("c128", &lowering_128, &bytes_128, &payloads_128)
                .unwrap();
        let benchmark_128 = import_triton_benchmark_report(
            "b128",
            &compiler_128,
            &lowering_128,
            &synthetic_benchmark_report(&compiler_128),
        )
        .unwrap();
        let (_, _, lowering_256) = lower_tiled_add(256);
        let (bytes_256, payloads_256) = synthetic_compiler_report(&lowering_256);
        let compiler_256 =
            import_triton_compiler_report("c256", &lowering_256, &bytes_256, &payloads_256)
                .unwrap();
        let text = String::from_utf8(synthetic_benchmark_report(&compiler_256)).unwrap();
        let changed = text.replace(
            &sha256(b"synthetic benchmark inputs").to_string(),
            &sha256(b"different inputs").to_string(),
        );
        let benchmark_256 = import_triton_benchmark_report(
            "b256",
            &compiler_256,
            &lowering_256,
            changed.as_bytes(),
        )
        .unwrap();
        let candidates = [
            TritonCampaignCandidate {
                compiler_report: &compiler_128,
                benchmark_report: &benchmark_128,
            },
            TritonCampaignCandidate {
                compiler_report: &compiler_256,
                benchmark_report: &benchmark_256,
            },
        ];
        assert!(matches!(
            build_triton_benchmark_campaign("incompatible", &candidates),
            Err(TritonRegistryError::IncompatibleCampaign("input_sha256"))
        ));
    }

    #[test]
    fn campaign_rejects_duplicate_lowering() {
        let (_, _, lowering) = lower_tiled_add(128);
        let (compiler_bytes, payloads) = synthetic_compiler_report(&lowering);
        let compiler =
            import_triton_compiler_report("compiler", &lowering, &compiler_bytes, &payloads)
                .unwrap();
        let benchmark = import_triton_benchmark_report(
            "benchmark",
            &compiler,
            &lowering,
            &synthetic_benchmark_report(&compiler),
        )
        .unwrap();
        let candidates = [
            TritonCampaignCandidate {
                compiler_report: &compiler,
                benchmark_report: &benchmark,
            },
            TritonCampaignCandidate {
                compiler_report: &compiler,
                benchmark_report: &benchmark,
            },
        ];
        assert!(matches!(
            build_triton_benchmark_campaign("duplicates", &candidates),
            Err(TritonRegistryError::DuplicateCampaignLowering(id)) if id == lowering.id()
        ));
    }

    #[test]
    fn campaign_rejects_failed_output_validation() {
        let (_, _, lowering_128) = lower_tiled_add(128);
        let (bytes_128, payloads_128) = synthetic_compiler_report(&lowering_128);
        let compiler_128 =
            import_triton_compiler_report("c128", &lowering_128, &bytes_128, &payloads_128)
                .unwrap();
        let benchmark_128 = import_triton_benchmark_report(
            "b128",
            &compiler_128,
            &lowering_128,
            &synthetic_benchmark_report(&compiler_128),
        )
        .unwrap();
        let (_, _, lowering_256) = lower_tiled_add(256);
        let (bytes_256, payloads_256) = synthetic_compiler_report(&lowering_256);
        let compiler_256 =
            import_triton_compiler_report("c256", &lowering_256, &bytes_256, &payloads_256)
                .unwrap();
        let text = String::from_utf8(synthetic_benchmark_report(&compiler_256)).unwrap();
        let failed_bytes = text.replace("\"status\":\"passed\"", "\"status\":\"failed\"");
        let benchmark_256 = import_triton_benchmark_report(
            "b256",
            &compiler_256,
            &lowering_256,
            failed_bytes.as_bytes(),
        )
        .unwrap();
        let candidates = [
            TritonCampaignCandidate {
                compiler_report: &compiler_128,
                benchmark_report: &benchmark_128,
            },
            TritonCampaignCandidate {
                compiler_report: &compiler_256,
                benchmark_report: &benchmark_256,
            },
        ];
        assert!(matches!(
            build_triton_benchmark_campaign("failed validation", &candidates),
            Err(TritonRegistryError::UnvalidatedCampaignOutput(id))
                if id == benchmark_256.id()
        ));
    }

    #[test]
    fn campaign_audit_rejects_tampered_rank() {
        let (_, _, lowering_128) = lower_tiled_add(128);
        let (bytes_128, payloads_128) = synthetic_compiler_report(&lowering_128);
        let compiler_128 =
            import_triton_compiler_report("c128", &lowering_128, &bytes_128, &payloads_128)
                .unwrap();
        let benchmark_128 = import_triton_benchmark_report(
            "b128",
            &compiler_128,
            &lowering_128,
            &synthetic_benchmark_report(&compiler_128),
        )
        .unwrap();
        let (_, _, lowering_256) = lower_tiled_add(256);
        let (bytes_256, payloads_256) = synthetic_compiler_report(&lowering_256);
        let compiler_256 =
            import_triton_compiler_report("c256", &lowering_256, &bytes_256, &payloads_256)
                .unwrap();
        let benchmark_256 = import_triton_benchmark_report(
            "b256",
            &compiler_256,
            &lowering_256,
            &synthetic_benchmark_report(&compiler_256),
        )
        .unwrap();
        let candidates = [
            TritonCampaignCandidate {
                compiler_report: &compiler_128,
                benchmark_report: &benchmark_128,
            },
            TritonCampaignCandidate {
                compiler_report: &compiler_256,
                benchmark_report: &benchmark_256,
            },
        ];
        let mut campaign = build_triton_benchmark_campaign("campaign", &candidates).unwrap();
        assert_eq!(campaign.entries[0].empirical_rank, 1);
        assert_eq!(campaign.entries[1].empirical_rank, 1);
        campaign.entries[0].empirical_rank = 99;
        assert!(matches!(
            audit_triton_benchmark_campaign(&campaign, &candidates),
            Err(TritonRegistryError::CampaignNotCanonical)
        ));
    }
}
