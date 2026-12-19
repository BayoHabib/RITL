#![forbid(unsafe_code)]
#![allow(clippy::too_many_lines)]

use std::collections::BTreeSet;
use std::fmt::{self, Write};

use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{sha256, CanonicalBytes, Digest};
use ritl_transform::{
    FusionStrategyStep, StrategyEmpiricalCatalog, StrategyParetoOutcome, StrategyParetoSpace,
    StrategyRankingError,
};
use serde::Deserialize;

pub const ONNX_RUNTIME_BINDING_SCHEMA: &str = "ritl.backend.onnx-runtime.binding/1";
pub const ONNX_RUNTIME_BENCHMARK_SCHEMA: &str = "ritl.backend.onnx-runtime.benchmark/1";
pub const ONNX_RUNTIME_STRATEGY_BINDING_SCHEMA: &str =
    "ritl.backend.onnx-runtime.strategy-binding/1";
pub const ONNX_RUNTIME_STRATEGY_CAMPAIGN_SCHEMA: &str =
    "ritl.backend.onnx-runtime.strategy-campaign/1";
pub const ONNX_RUNTIME_R3_EMPIRICAL_BRIDGE_SCHEMA: &str =
    "ritl.backend.onnx-runtime.r3-empirical-bridge/1";
pub const EXTERNAL_ONNX_RUNTIME_BENCHMARK_SCHEMA: &str = "ritl.external.onnx-runtime.benchmark/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnnxTranslationValidationStatus {
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnnxBackendRefinementStatus {
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnnxExecutionEvidenceStatus {
    Observed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnnxOutputValidationStatus {
    Passed,
}

/// A content-addressed declaration that one complete RITL execution graph is
/// intended to be realized by one exact ONNX byte stream.
///
/// The binding commits to both objects but deliberately does not assert that
/// the ONNX model refines the RITL execution. That claim remains open until a
/// translation checker is added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnnxRuntimeBinding {
    schema: &'static str,
    id: Digest,
    label: String,
    execution_name: String,
    execution_fingerprint: Digest,
    model_sha256: Digest,
    model_byte_len: u64,
    translation_validation: OnnxTranslationValidationStatus,
    backend_refinement: OnnxBackendRefinementStatus,
}

impl OnnxRuntimeBinding {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn execution_fingerprint(&self) -> Digest {
        self.execution_fingerprint
    }

    #[must_use]
    pub const fn model_sha256(&self) -> Digest {
        self.model_sha256
    }

    #[must_use]
    pub const fn model_byte_len(&self) -> u64 {
        self.model_byte_len
    }

    #[must_use]
    pub const fn translation_validation(&self) -> OnnxTranslationValidationStatus {
        self.translation_validation
    }
}

/// A backend commitment for one fully rebuilt fusion strategy step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnnxRuntimeStrategyBinding {
    schema: &'static str,
    id: Digest,
    label: String,
    strategy_step: Digest,
    strategy_kind: &'static str,
    source_execution_fingerprint: Digest,
    realized_execution_fingerprint: Digest,
    source_dataflow: Digest,
    output_dataflow: Digest,
    model_sha256: Digest,
    model_byte_len: u64,
    translation_validation: OnnxTranslationValidationStatus,
    backend_refinement: OnnxBackendRefinementStatus,
}

impl OnnxRuntimeStrategyBinding {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn strategy_step(&self) -> Digest {
        self.strategy_step
    }

    #[must_use]
    pub const fn realized_execution_fingerprint(&self) -> Digest {
        self.realized_execution_fingerprint
    }

    #[must_use]
    pub const fn model_sha256(&self) -> Digest {
        self.model_sha256
    }

    #[must_use]
    pub const fn model_byte_len(&self) -> u64 {
        self.model_byte_len
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnnxOutputValidation {
    status: OnnxOutputValidationStatus,
    method: String,
    cases: u64,
    absolute_tolerance: f64,
    relative_tolerance: f64,
    maximum_absolute_error: f64,
    maximum_relative_error: f64,
    evidence_sha256: Digest,
}

impl OnnxOutputValidation {
    #[must_use]
    pub const fn status(&self) -> OnnxOutputValidationStatus {
        self.status
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnnxRuntimeBenchmarkReport {
    schema: &'static str,
    id: Digest,
    label: String,
    binding: Digest,
    raw_report_sha256: Digest,
    raw_report_byte_len: u64,
    runtime_version: String,
    execution_provider: String,
    available_providers: Vec<String>,
    host_os: String,
    host_arch: String,
    cpu: String,
    logical_processors: u32,
    model_graph_name: String,
    model_ir_version: u64,
    opset: u64,
    numerical_lowering: String,
    graph_optimization_level: String,
    optimized_model_sha256: Option<Digest>,
    execution_mode: String,
    intra_op_threads: u32,
    inter_op_threads: u32,
    enable_cpu_mem_arena: bool,
    enable_mem_pattern: bool,
    input_sha256: Digest,
    harness_sha256: Digest,
    timer: String,
    warmup_iterations: u64,
    samples_ns: Vec<u64>,
    minimum_ns: u64,
    median_lower_ns: u64,
    median_upper_ns: u64,
    maximum_ns: u64,
    profiling_enabled: bool,
    profile_sha256: Option<Digest>,
    output_validation: OnnxOutputValidation,
    execution_evidence: OnnxExecutionEvidenceStatus,
    translation_validation: OnnxTranslationValidationStatus,
    backend_refinement: OnnxBackendRefinementStatus,
}

impl OnnxRuntimeBenchmarkReport {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn samples_ns(&self) -> &[u64] {
        &self.samples_ns
    }

    #[must_use]
    pub const fn output_validation(&self) -> &OnnxOutputValidation {
        &self.output_validation
    }
}

#[derive(Clone, Copy, Debug)]
pub enum OnnxRuntimeMeasuredSubject<'a> {
    BaselineExecution(&'a OnnxRuntimeBinding),
    FusionStrategy(&'a OnnxRuntimeStrategyBinding),
}

impl OnnxRuntimeMeasuredSubject<'_> {
    const fn binding_id(self) -> Digest {
        match self {
            Self::BaselineExecution(binding) => binding.id,
            Self::FusionStrategy(binding) => binding.id,
        }
    }

    const fn subject_id(self) -> Digest {
        match self {
            Self::BaselineExecution(binding) => binding.execution_fingerprint,
            Self::FusionStrategy(binding) => binding.strategy_step,
        }
    }

    const fn kind(self) -> OnnxRuntimeCampaignSubjectKind {
        match self {
            Self::BaselineExecution(_) => OnnxRuntimeCampaignSubjectKind::BaselineExecution,
            Self::FusionStrategy(_) => OnnxRuntimeCampaignSubjectKind::FusionStrategy,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OnnxRuntimeCampaignCandidate<'a> {
    pub subject: OnnxRuntimeMeasuredSubject<'a>,
    pub report: &'a OnnxRuntimeBenchmarkReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnnxRuntimeCampaignSubjectKind {
    BaselineExecution,
    FusionStrategy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnnxRuntimeCampaignEntry {
    subject_kind: OnnxRuntimeCampaignSubjectKind,
    subject: Digest,
    binding: Digest,
    report: Digest,
    empirical_rank: u64,
    minimum_ns: u64,
    median_lower_ns: u64,
    median_upper_ns: u64,
    maximum_ns: u64,
}

impl OnnxRuntimeCampaignEntry {
    #[must_use]
    pub const fn subject_kind(&self) -> OnnxRuntimeCampaignSubjectKind {
        self.subject_kind
    }

    #[must_use]
    pub const fn subject(&self) -> Digest {
        self.subject
    }

    #[must_use]
    pub const fn empirical_rank(&self) -> u64 {
        self.empirical_rank
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnnxRuntimeStrategyCampaign {
    schema: &'static str,
    id: Digest,
    label: String,
    compatibility: Digest,
    entries: Vec<OnnxRuntimeCampaignEntry>,
    claim_scope: &'static str,
}

impl OnnxRuntimeStrategyCampaign {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn entries(&self) -> &[OnnxRuntimeCampaignEntry] {
        &self.entries
    }
}

/// The scalar statistic exported from a compatible ONNX Runtime campaign.
///
/// R3 currently accepts one integer per strategy. The upper order statistic
/// is retained explicitly instead of silently averaging an even-sized median
/// interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnnxRuntimeR3Statistic {
    MedianUpperNanoseconds,
}

/// A checked projection from backend-relative ONNX Runtime measurements to a
/// complete R3 empirical catalog.
///
/// Baseline executions remain contextual controls: they are recorded as
/// excluded subjects and are never disguised as R3 strategy steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnnxRuntimeR3EmpiricalBridge {
    schema: &'static str,
    id: Digest,
    label: String,
    campaign: Digest,
    pareto_space: Digest,
    compatibility: Digest,
    statistic: OnnxRuntimeR3Statistic,
    sample_count: u64,
    excluded_baselines: Vec<Digest>,
    catalog: StrategyEmpiricalCatalog,
    claim_scope: &'static str,
}

impl OnnxRuntimeR3EmpiricalBridge {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn campaign(&self) -> Digest {
        self.campaign
    }

    #[must_use]
    pub const fn pareto_space(&self) -> Digest {
        self.pareto_space
    }

    #[must_use]
    pub const fn statistic(&self) -> OnnxRuntimeR3Statistic {
        self.statistic
    }

    #[must_use]
    pub fn excluded_baselines(&self) -> &[Digest] {
        &self.excluded_baselines
    }

    #[must_use]
    pub const fn catalog(&self) -> &StrategyEmpiricalCatalog {
        &self.catalog
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalBenchmarkReport {
    schema: String,
    binding_id: String,
    execution_fingerprint: String,
    model_sha256: String,
    model_byte_len: u64,
    model_ir_version: u64,
    opset: u64,
    numerical_lowering: String,
    runtime_version: String,
    execution_provider: String,
    available_providers: Vec<String>,
    host_os: String,
    host_arch: String,
    cpu: String,
    logical_processors: u32,
    model_graph_name: String,
    graph_optimization_level: String,
    optimized_model_sha256: Option<String>,
    execution_mode: String,
    intra_op_threads: u32,
    inter_op_threads: u32,
    enable_cpu_mem_arena: bool,
    enable_mem_pattern: bool,
    input_sha256: String,
    harness_sha256: String,
    timer: String,
    warmup_iterations: u64,
    samples_ns: Vec<u64>,
    profiling_enabled: bool,
    profile_sha256: Option<String>,
    output_validation: ExternalOutputValidation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalOutputValidation {
    status: String,
    method: String,
    cases: u64,
    absolute_tolerance: f64,
    relative_tolerance: f64,
    maximum_absolute_error: f64,
    maximum_relative_error: f64,
    evidence_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnnxRuntimeError {
    EmptyLabel,
    EmptyModel,
    ModelTooLarge,
    BindingNotCanonical,
    StrategyBindingNotCanonical,
    EmptyBenchmarkReport,
    MalformedBenchmarkReport(String),
    BenchmarkReportMismatch(&'static str),
    InvalidDigest(&'static str),
    InvalidRuntimeConfiguration(&'static str),
    EmptyBenchmarkSamples,
    InvalidBenchmarkSample,
    InvalidOutputValidation,
    BenchmarkReportNotCanonical,
    CampaignTooSmall,
    DuplicateCampaignSubject(Digest),
    CampaignReportMismatch(Digest),
    IncompatibleCampaign(&'static str),
    CampaignNotCanonical,
    R3CoverageMismatch { missing: usize, extra: usize },
    R3SampleCountTooLarge,
    R3Catalog(StrategyRankingError),
    R3BridgeNotCanonical,
}

impl fmt::Display for OnnxRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "ONNX Runtime record label must not be empty"),
            Self::EmptyModel => write!(f, "ONNX model must not be empty"),
            Self::ModelTooLarge => write!(f, "ONNX model length does not fit in u64"),
            Self::BindingNotCanonical => write!(f, "ONNX Runtime binding is not canonical"),
            Self::StrategyBindingNotCanonical => {
                write!(f, "ONNX Runtime strategy binding is not canonical")
            }
            Self::EmptyBenchmarkReport => {
                write!(f, "ONNX Runtime benchmark report must not be empty")
            }
            Self::MalformedBenchmarkReport(reason) => {
                write!(f, "malformed ONNX Runtime benchmark report: {reason}")
            }
            Self::BenchmarkReportMismatch(field) => write!(
                f,
                "ONNX Runtime benchmark report `{field}` does not match its binding"
            ),
            Self::InvalidDigest(field) => {
                write!(
                    f,
                    "ONNX Runtime report `{field}` is not a nonzero SHA-256 digest"
                )
            }
            Self::InvalidRuntimeConfiguration(field) => {
                write!(f, "invalid ONNX Runtime configuration field `{field}`")
            }
            Self::EmptyBenchmarkSamples => {
                write!(f, "ONNX Runtime report must contain raw timing samples")
            }
            Self::InvalidBenchmarkSample => {
                write!(
                    f,
                    "ONNX Runtime timing samples must be positive nanoseconds"
                )
            }
            Self::InvalidOutputValidation => {
                write!(
                    f,
                    "ONNX Runtime output validation is not a finite passing check"
                )
            }
            Self::BenchmarkReportNotCanonical => {
                write!(f, "ONNX Runtime benchmark report import is not canonical")
            }
            Self::CampaignTooSmall => {
                write!(
                    f,
                    "ONNX Runtime strategy campaign needs at least two subjects"
                )
            }
            Self::DuplicateCampaignSubject(subject) => {
                write!(f, "ONNX Runtime campaign repeats subject `{subject}`")
            }
            Self::CampaignReportMismatch(subject) => write!(
                f,
                "ONNX Runtime campaign report is not bound to subject `{subject}`"
            ),
            Self::IncompatibleCampaign(field) => {
                write!(f, "ONNX Runtime campaign differs on `{field}`")
            }
            Self::CampaignNotCanonical => {
                write!(f, "ONNX Runtime strategy campaign is not canonical")
            }
            Self::R3CoverageMismatch { missing, extra } => write!(
                f,
                "ONNX Runtime strategy measurements do not exactly cover R3 Pareto points (missing={missing}, extra={extra})"
            ),
            Self::R3SampleCountTooLarge => write!(
                f,
                "ONNX Runtime campaign sample count cannot be represented by the R3 catalog"
            ),
            Self::R3Catalog(error) => error.fmt(f),
            Self::R3BridgeNotCanonical => write!(
                f,
                "ONNX Runtime to R3 empirical bridge is not canonical"
            ),
        }
    }
}

impl std::error::Error for OnnxRuntimeError {}

impl From<StrategyRankingError> for OnnxRuntimeError {
    fn from(value: StrategyRankingError) -> Self {
        Self::R3Catalog(value)
    }
}

/// Commits a complete execution graph to exact ONNX bytes without claiming
/// translation correctness.
///
/// # Errors
///
/// Returns an error when the label or model is empty, or when the model length
/// cannot be represented by the record schema.
pub fn bind_execution_to_onnx(
    label: &str,
    execution: &ExecutionGraph,
    model_bytes: &[u8],
) -> Result<OnnxRuntimeBinding, OnnxRuntimeError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(OnnxRuntimeError::EmptyLabel);
    }
    if model_bytes.is_empty() {
        return Err(OnnxRuntimeError::EmptyModel);
    }
    let model_byte_len =
        u64::try_from(model_bytes.len()).map_err(|_| OnnxRuntimeError::ModelTooLarge)?;
    let mut binding = OnnxRuntimeBinding {
        schema: ONNX_RUNTIME_BINDING_SCHEMA,
        id: Digest::ZERO,
        label: label.to_owned(),
        execution_name: execution.name.clone(),
        execution_fingerprint: execution_graph_hash(execution),
        model_sha256: sha256(model_bytes),
        model_byte_len,
        translation_validation: OnnxTranslationValidationStatus::Open,
        backend_refinement: OnnxBackendRefinementStatus::Open,
    };
    binding.id = binding_fingerprint(&binding);
    Ok(binding)
}

/// Commits one complete rebuilt fusion strategy and its realized execution to
/// exact ONNX bytes without claiming backend refinement.
///
/// # Errors
///
/// Returns an error when the label or model is empty, or when the model length
/// cannot be represented by the record schema.
pub fn bind_fusion_strategy_to_onnx(
    label: &str,
    source_execution: &ExecutionGraph,
    step: &FusionStrategyStep,
    model_bytes: &[u8],
) -> Result<OnnxRuntimeStrategyBinding, OnnxRuntimeError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(OnnxRuntimeError::EmptyLabel);
    }
    if model_bytes.is_empty() {
        return Err(OnnxRuntimeError::EmptyModel);
    }
    let model_byte_len =
        u64::try_from(model_bytes.len()).map_err(|_| OnnxRuntimeError::ModelTooLarge)?;
    let mut binding = OnnxRuntimeStrategyBinding {
        schema: ONNX_RUNTIME_STRATEGY_BINDING_SCHEMA,
        id: Digest::ZERO,
        label: label.to_owned(),
        strategy_step: step.id(),
        strategy_kind: "fuse-conv2d-relu",
        source_execution_fingerprint: execution_graph_hash(source_execution),
        realized_execution_fingerprint: execution_graph_hash(step.candidate().execution()),
        source_dataflow: step.source_dataflow(),
        output_dataflow: step.output_dataflow(),
        model_sha256: sha256(model_bytes),
        model_byte_len,
        translation_validation: OnnxTranslationValidationStatus::Open,
        backend_refinement: OnnxBackendRefinementStatus::Open,
    };
    binding.id = strategy_binding_fingerprint(&binding);
    Ok(binding)
}

#[must_use]
pub fn dump_onnx_runtime_binding(binding: &OnnxRuntimeBinding) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "ONNX RUNTIME BINDING {}", binding.label);
    let _ = writeln!(output, "schema: {}", binding.schema);
    let _ = writeln!(output, "id: {}", binding.id);
    let _ = writeln!(output, "execution: {}", binding.execution_name);
    let _ = writeln!(
        output,
        "execution_fingerprint: {}",
        binding.execution_fingerprint
    );
    let _ = writeln!(output, "model_sha256: {}", binding.model_sha256);
    let _ = writeln!(output, "model_byte_len: {}", binding.model_byte_len);
    let _ = writeln!(
        output,
        "translation_validation: {:?}",
        binding.translation_validation
    );
    let _ = writeln!(
        output,
        "backend_refinement: {:?}",
        binding.backend_refinement
    );
    output
}

#[must_use]
pub fn dump_onnx_runtime_strategy_binding(binding: &OnnxRuntimeStrategyBinding) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "ONNX RUNTIME STRATEGY BINDING {}", binding.label);
    let _ = writeln!(output, "schema: {}", binding.schema);
    let _ = writeln!(output, "id: {}", binding.id);
    let _ = writeln!(output, "strategy_step: {}", binding.strategy_step);
    let _ = writeln!(output, "strategy_kind: {}", binding.strategy_kind);
    let _ = writeln!(
        output,
        "source_execution_fingerprint: {}",
        binding.source_execution_fingerprint
    );
    let _ = writeln!(
        output,
        "realized_execution_fingerprint: {}",
        binding.realized_execution_fingerprint
    );
    let _ = writeln!(output, "source_dataflow: {}", binding.source_dataflow);
    let _ = writeln!(output, "output_dataflow: {}", binding.output_dataflow);
    let _ = writeln!(output, "model_sha256: {}", binding.model_sha256);
    let _ = writeln!(output, "model_byte_len: {}", binding.model_byte_len);
    let _ = writeln!(
        output,
        "translation_validation: {:?}",
        binding.translation_validation
    );
    let _ = writeln!(
        output,
        "backend_refinement: {:?}",
        binding.backend_refinement
    );
    output
}

/// Imports and reconstructs a strict external ONNX Runtime report.
///
/// # Errors
///
/// Returns an error for malformed or inconsistent reports, invalid digests,
/// unsupported runtime policy, missing timings, or failed output validation.
pub fn import_onnx_runtime_benchmark_report(
    label: &str,
    binding: &OnnxRuntimeBinding,
    report_bytes: &[u8],
) -> Result<OnnxRuntimeBenchmarkReport, OnnxRuntimeError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(OnnxRuntimeError::EmptyLabel);
    }
    if report_bytes.is_empty() {
        return Err(OnnxRuntimeError::EmptyBenchmarkReport);
    }
    if binding.id != binding_fingerprint(binding) {
        return Err(OnnxRuntimeError::BindingNotCanonical);
    }
    import_benchmark_report(
        label,
        BindingExpectation::for_execution(binding),
        report_bytes,
    )
}

/// Imports a report bound to one exact fusion-strategy realization.
///
/// # Errors
///
/// Returns an error for a stale strategy binding or any malformed,
/// inconsistent, unvalidated, or unsupported external report.
pub fn import_onnx_runtime_strategy_benchmark_report(
    label: &str,
    binding: &OnnxRuntimeStrategyBinding,
    report_bytes: &[u8],
) -> Result<OnnxRuntimeBenchmarkReport, OnnxRuntimeError> {
    if binding.id != strategy_binding_fingerprint(binding) {
        return Err(OnnxRuntimeError::StrategyBindingNotCanonical);
    }
    import_benchmark_report(
        label,
        BindingExpectation::for_strategy(binding),
        report_bytes,
    )
}

fn import_benchmark_report(
    label: &str,
    binding: BindingExpectation,
    report_bytes: &[u8],
) -> Result<OnnxRuntimeBenchmarkReport, OnnxRuntimeError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(OnnxRuntimeError::EmptyLabel);
    }
    if report_bytes.is_empty() {
        return Err(OnnxRuntimeError::EmptyBenchmarkReport);
    }
    let external: ExternalBenchmarkReport = serde_json::from_slice(report_bytes)
        .map_err(|error| OnnxRuntimeError::MalformedBenchmarkReport(error.to_string()))?;
    validate_external_report(&external, binding)?;
    let output_validation = validate_output_validation(&external.output_validation)?;
    let mut ordered_samples = external.samples_ns.clone();
    ordered_samples.sort_unstable();
    let sample_count = ordered_samples.len();
    let lower_index = (sample_count - 1) / 2;
    let upper_index = sample_count / 2;
    let raw_report_byte_len =
        u64::try_from(report_bytes.len()).map_err(|_| OnnxRuntimeError::ModelTooLarge)?;
    let mut report = OnnxRuntimeBenchmarkReport {
        schema: ONNX_RUNTIME_BENCHMARK_SCHEMA,
        id: Digest::ZERO,
        label: label.to_owned(),
        binding: binding.id,
        raw_report_sha256: sha256(report_bytes),
        raw_report_byte_len,
        runtime_version: external.runtime_version,
        execution_provider: external.execution_provider,
        available_providers: external.available_providers,
        host_os: external.host_os,
        host_arch: external.host_arch,
        cpu: external.cpu,
        logical_processors: external.logical_processors,
        model_graph_name: external.model_graph_name,
        model_ir_version: external.model_ir_version,
        opset: external.opset,
        numerical_lowering: external.numerical_lowering,
        graph_optimization_level: external.graph_optimization_level,
        optimized_model_sha256: parse_optional_digest(
            external.optimized_model_sha256.as_deref(),
            "optimized_model_sha256",
        )?,
        execution_mode: external.execution_mode,
        intra_op_threads: external.intra_op_threads,
        inter_op_threads: external.inter_op_threads,
        enable_cpu_mem_arena: external.enable_cpu_mem_arena,
        enable_mem_pattern: external.enable_mem_pattern,
        input_sha256: parse_digest(&external.input_sha256, "input_sha256")?,
        harness_sha256: parse_digest(&external.harness_sha256, "harness_sha256")?,
        timer: external.timer,
        warmup_iterations: external.warmup_iterations,
        samples_ns: external.samples_ns,
        minimum_ns: ordered_samples[0],
        median_lower_ns: ordered_samples[lower_index],
        median_upper_ns: ordered_samples[upper_index],
        maximum_ns: ordered_samples[sample_count - 1],
        profiling_enabled: external.profiling_enabled,
        profile_sha256: parse_optional_digest(
            external.profile_sha256.as_deref(),
            "profile_sha256",
        )?,
        output_validation,
        execution_evidence: OnnxExecutionEvidenceStatus::Observed,
        translation_validation: OnnxTranslationValidationStatus::Open,
        backend_refinement: OnnxBackendRefinementStatus::Open,
    };
    report.id = benchmark_fingerprint(&report);
    Ok(report)
}

/// Rebuilds the complete execution/model/report chain and checks canonicality.
///
/// # Errors
///
/// Returns an error if any binding input, model byte, report byte, or derived
/// identity differs from the supplied record.
pub fn audit_onnx_runtime_benchmark_report(
    report: &OnnxRuntimeBenchmarkReport,
    binding: &OnnxRuntimeBinding,
    execution: &ExecutionGraph,
    model_bytes: &[u8],
    report_bytes: &[u8],
) -> Result<(), OnnxRuntimeError> {
    let expected_binding = bind_execution_to_onnx(&binding.label, execution, model_bytes)?;
    if *binding != expected_binding {
        return Err(OnnxRuntimeError::BindingNotCanonical);
    }
    let expected = import_onnx_runtime_benchmark_report(&report.label, binding, report_bytes)?;
    if report.schema != ONNX_RUNTIME_BENCHMARK_SCHEMA || *report != expected {
        return Err(OnnxRuntimeError::BenchmarkReportNotCanonical);
    }
    Ok(())
}

/// Rebuilds a complete fusion-step/model/report chain and checks canonicality.
///
/// # Errors
///
/// Returns an error if the strategy, realized execution, model, report, or any
/// derived identity differs from the supplied record.
pub fn audit_onnx_runtime_strategy_benchmark_report(
    report: &OnnxRuntimeBenchmarkReport,
    binding: &OnnxRuntimeStrategyBinding,
    source_execution: &ExecutionGraph,
    step: &FusionStrategyStep,
    model_bytes: &[u8],
    report_bytes: &[u8],
) -> Result<(), OnnxRuntimeError> {
    let expected_binding =
        bind_fusion_strategy_to_onnx(&binding.label, source_execution, step, model_bytes)?;
    if *binding != expected_binding {
        return Err(OnnxRuntimeError::StrategyBindingNotCanonical);
    }
    let expected =
        import_onnx_runtime_strategy_benchmark_report(&report.label, binding, report_bytes)?;
    if report.schema != ONNX_RUNTIME_BENCHMARK_SCHEMA || *report != expected {
        return Err(OnnxRuntimeError::BenchmarkReportNotCanonical);
    }
    Ok(())
}

#[must_use]
pub fn dump_onnx_runtime_benchmark_report(report: &OnnxRuntimeBenchmarkReport) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "ONNX RUNTIME BENCHMARK REPORT {}", report.label);
    let _ = writeln!(output, "schema: {}", report.schema);
    let _ = writeln!(output, "id: {}", report.id);
    let _ = writeln!(output, "binding: {}", report.binding);
    let _ = writeln!(output, "raw_report_sha256: {}", report.raw_report_sha256);
    let _ = writeln!(output, "runtime_version: {}", report.runtime_version);
    let _ = writeln!(output, "execution_provider: {}", report.execution_provider);
    let _ = writeln!(
        output,
        "available_providers: {}",
        report.available_providers.join(",")
    );
    let _ = writeln!(output, "host: {} / {}", report.host_os, report.host_arch);
    let _ = writeln!(output, "cpu: {}", report.cpu);
    let _ = writeln!(output, "logical_processors: {}", report.logical_processors);
    let _ = writeln!(output, "model_graph_name: {}", report.model_graph_name);
    let _ = writeln!(output, "model_ir_version: {}", report.model_ir_version);
    let _ = writeln!(output, "opset: {}", report.opset);
    let _ = writeln!(output, "numerical_lowering: {}", report.numerical_lowering);
    let _ = writeln!(
        output,
        "graph_optimization_level: {}",
        report.graph_optimization_level
    );
    let _ = writeln!(
        output,
        "optimized_model_sha256: {}",
        report
            .optimized_model_sha256
            .map_or_else(|| "none".to_owned(), Digest::to_hex)
    );
    let _ = writeln!(output, "execution_mode: {}", report.execution_mode);
    let _ = writeln!(output, "intra_op_threads: {}", report.intra_op_threads);
    let _ = writeln!(output, "inter_op_threads: {}", report.inter_op_threads);
    let _ = writeln!(
        output,
        "enable_cpu_mem_arena: {}",
        report.enable_cpu_mem_arena
    );
    let _ = writeln!(output, "enable_mem_pattern: {}", report.enable_mem_pattern);
    let _ = writeln!(output, "input_sha256: {}", report.input_sha256);
    let _ = writeln!(output, "harness_sha256: {}", report.harness_sha256);
    let _ = writeln!(output, "timer: {}", report.timer);
    let _ = writeln!(output, "warmup_iterations: {}", report.warmup_iterations);
    let _ = writeln!(output, "sample_count: {}", report.samples_ns.len());
    let _ = writeln!(output, "minimum_ns: {}", report.minimum_ns);
    let _ = writeln!(
        output,
        "median_interval_ns: {}..{}",
        report.median_lower_ns, report.median_upper_ns
    );
    let _ = writeln!(output, "maximum_ns: {}", report.maximum_ns);
    let _ = writeln!(output, "profiling_enabled: {}", report.profiling_enabled);
    let _ = writeln!(
        output,
        "profile_sha256: {}",
        report
            .profile_sha256
            .map_or_else(|| "none".to_owned(), Digest::to_hex)
    );
    let _ = writeln!(
        output,
        "output_validation: {:?}; method={}; cases={}; max_abs={}; max_rel={}; atol={}; rtol={}; evidence={}",
        report.output_validation.status,
        report.output_validation.method,
        report.output_validation.cases,
        report.output_validation.maximum_absolute_error,
        report.output_validation.maximum_relative_error,
        report.output_validation.absolute_tolerance,
        report.output_validation.relative_tolerance,
        report.output_validation.evidence_sha256
    );
    let _ = writeln!(
        output,
        "execution_evidence: {:?}",
        report.execution_evidence
    );
    let _ = writeln!(
        output,
        "translation_validation: {:?}",
        report.translation_validation
    );
    let _ = writeln!(
        output,
        "backend_refinement: {:?}",
        report.backend_refinement
    );
    output
}

/// Builds a deterministic empirical ordering over compatible baseline and
/// complete-strategy observations.
///
/// # Errors
///
/// Returns an error for fewer than two subjects, duplicate identities, stale
/// reports, binding mismatches, or incompatible measurement contexts.
pub fn build_onnx_runtime_strategy_campaign(
    label: &str,
    candidates: &[OnnxRuntimeCampaignCandidate<'_>],
) -> Result<OnnxRuntimeStrategyCampaign, OnnxRuntimeError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(OnnxRuntimeError::EmptyLabel);
    }
    if candidates.len() < 2 {
        return Err(OnnxRuntimeError::CampaignTooSmall);
    }
    let first = candidates[0].report;
    let compatibility = campaign_compatibility_fingerprint(first);
    let mut seen = Vec::with_capacity(candidates.len());
    let mut entries = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let subject = candidate.subject.subject_id();
        if seen.contains(&subject) {
            return Err(OnnxRuntimeError::DuplicateCampaignSubject(subject));
        }
        seen.push(subject);
        if candidate.report.id != benchmark_fingerprint(candidate.report)
            || candidate.report.binding != candidate.subject.binding_id()
        {
            return Err(OnnxRuntimeError::CampaignReportMismatch(subject));
        }
        validate_campaign_compatibility(first, candidate.report)?;
        entries.push(OnnxRuntimeCampaignEntry {
            subject_kind: candidate.subject.kind(),
            subject,
            binding: candidate.subject.binding_id(),
            report: candidate.report.id,
            empirical_rank: 0,
            minimum_ns: candidate.report.minimum_ns,
            median_lower_ns: candidate.report.median_lower_ns,
            median_upper_ns: candidate.report.median_upper_ns,
            maximum_ns: candidate.report.maximum_ns,
        });
    }
    entries.sort_by(|left, right| {
        (
            left.median_lower_ns,
            left.median_upper_ns,
            left.minimum_ns,
            left.maximum_ns,
            left.subject,
        )
            .cmp(&(
                right.median_lower_ns,
                right.median_upper_ns,
                right.minimum_ns,
                right.maximum_ns,
                right.subject,
            ))
    });
    let mut rank = 0_u64;
    let mut previous = None;
    for entry in &mut entries {
        let key = (
            entry.median_lower_ns,
            entry.median_upper_ns,
            entry.minimum_ns,
            entry.maximum_ns,
        );
        if previous != Some(key) {
            rank += 1;
            previous = Some(key);
        }
        entry.empirical_rank = rank;
    }
    let mut campaign = OnnxRuntimeStrategyCampaign {
        schema: ONNX_RUNTIME_STRATEGY_CAMPAIGN_SCHEMA,
        id: Digest::ZERO,
        label: label.to_owned(),
        compatibility,
        entries,
        claim_scope: "observed-compatible-baseline-and-strategy-only",
    };
    campaign.id = campaign_fingerprint(&campaign);
    Ok(campaign)
}

/// Reconstructs and audits an ONNX Runtime strategy campaign.
///
/// # Errors
///
/// Returns an error if reconstruction fails or the supplied campaign differs
/// from its canonical form.
pub fn audit_onnx_runtime_strategy_campaign(
    campaign: &OnnxRuntimeStrategyCampaign,
    candidates: &[OnnxRuntimeCampaignCandidate<'_>],
) -> Result<(), OnnxRuntimeError> {
    let expected = build_onnx_runtime_strategy_campaign(&campaign.label, candidates)?;
    if campaign.schema != ONNX_RUNTIME_STRATEGY_CAMPAIGN_SCHEMA || *campaign != expected {
        return Err(OnnxRuntimeError::CampaignNotCanonical);
    }
    Ok(())
}

#[must_use]
pub fn dump_onnx_runtime_strategy_campaign(campaign: &OnnxRuntimeStrategyCampaign) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "ONNX RUNTIME STRATEGY CAMPAIGN {}", campaign.label);
    let _ = writeln!(output, "schema: {}", campaign.schema);
    let _ = writeln!(output, "id: {}", campaign.id);
    let _ = writeln!(output, "compatibility: {}", campaign.compatibility);
    let _ = writeln!(output, "claim_scope: {}", campaign.claim_scope);
    let _ = writeln!(output, "global_optimality_claim: none");
    let _ = writeln!(output, "analytical_pareto_effect: none");
    for entry in &campaign.entries {
        let _ = writeln!(
            output,
            "rank {}: kind={:?},subject={},binding={},report={},median_ns={}..{}",
            entry.empirical_rank,
            entry.subject_kind,
            entry.subject,
            entry.binding,
            entry.report,
            entry.median_lower_ns,
            entry.median_upper_ns
        );
    }
    output
}

/// Projects a canonical compatible ONNX Runtime campaign into an R3 empirical
/// catalog when, and only when, every analytical Pareto point has one exact
/// strategy measurement and no measured strategy falls outside that set.
///
/// Baseline execution subjects are retained in the bridge as contextual
/// controls but excluded from the catalog because they are not R3
/// `StrategyStep` identities.
///
/// # Errors
///
/// Returns an error for a stale campaign, incomplete or excessive strategy
/// coverage, an unrepresentable sample count, or an invalid R3 catalog.
pub fn build_onnx_runtime_r3_empirical_bridge(
    label: &str,
    campaign: &OnnxRuntimeStrategyCampaign,
    candidates: &[OnnxRuntimeCampaignCandidate<'_>],
    pareto: &StrategyParetoSpace,
) -> Result<OnnxRuntimeR3EmpiricalBridge, OnnxRuntimeError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(OnnxRuntimeError::EmptyLabel);
    }
    audit_onnx_runtime_strategy_campaign(campaign, candidates)?;

    let expected = pareto
        .entries()
        .iter()
        .filter_map(|entry| match entry.outcome() {
            StrategyParetoOutcome::Point { step, .. } => Some(*step),
            StrategyParetoOutcome::Ineligible { .. } => None,
        })
        .collect::<BTreeSet<_>>();
    let measured = campaign
        .entries
        .iter()
        .filter_map(|entry| {
            (entry.subject_kind == OnnxRuntimeCampaignSubjectKind::FusionStrategy)
                .then_some(entry.subject)
        })
        .collect::<BTreeSet<_>>();
    let missing = expected.difference(&measured).count();
    let extra = measured.difference(&expected).count();
    if missing != 0 || extra != 0 {
        return Err(OnnxRuntimeError::R3CoverageMismatch { missing, extra });
    }

    let sample_count = u64::try_from(candidates[0].report.samples_ns.len())
        .map_err(|_| OnnxRuntimeError::R3SampleCountTooLarge)?;
    let observations = campaign
        .entries
        .iter()
        .filter(|entry| entry.subject_kind == OnnxRuntimeCampaignSubjectKind::FusionStrategy)
        .map(|entry| (entry.subject, u128::from(entry.median_upper_ns)))
        .collect::<Vec<_>>();
    let catalog = ritl_transform::define_strategy_empirical_catalog(
        &format!("{label} catalog"),
        "median-upper-nanoseconds",
        sample_count,
        campaign.id,
        observations,
    )?;
    let mut excluded_baselines = campaign
        .entries
        .iter()
        .filter_map(|entry| {
            (entry.subject_kind == OnnxRuntimeCampaignSubjectKind::BaselineExecution)
                .then_some(entry.subject)
        })
        .collect::<Vec<_>>();
    excluded_baselines.sort_unstable();
    let mut bridge = OnnxRuntimeR3EmpiricalBridge {
        schema: ONNX_RUNTIME_R3_EMPIRICAL_BRIDGE_SCHEMA,
        id: Digest::ZERO,
        label: label.to_owned(),
        campaign: campaign.id,
        pareto_space: pareto.id(),
        compatibility: campaign.compatibility,
        statistic: OnnxRuntimeR3Statistic::MedianUpperNanoseconds,
        sample_count,
        excluded_baselines,
        catalog,
        claim_scope:
            "complete-r3-point-coverage; baseline-context-only; backend-relative-measurement",
    };
    bridge.id = r3_empirical_bridge_fingerprint(&bridge);
    Ok(bridge)
}

/// Reconstructs the ONNX Runtime to R3 empirical bridge and its catalog.
///
/// # Errors
///
/// Returns an error when reconstruction fails or the supplied bridge differs
/// from its canonical form.
pub fn audit_onnx_runtime_r3_empirical_bridge(
    bridge: &OnnxRuntimeR3EmpiricalBridge,
    campaign: &OnnxRuntimeStrategyCampaign,
    candidates: &[OnnxRuntimeCampaignCandidate<'_>],
    pareto: &StrategyParetoSpace,
) -> Result<(), OnnxRuntimeError> {
    let expected =
        build_onnx_runtime_r3_empirical_bridge(&bridge.label, campaign, candidates, pareto)?;
    if bridge.schema != ONNX_RUNTIME_R3_EMPIRICAL_BRIDGE_SCHEMA || *bridge != expected {
        return Err(OnnxRuntimeError::R3BridgeNotCanonical);
    }
    ritl_transform::audit_strategy_empirical_catalog(&bridge.catalog)?;
    Ok(())
}

#[must_use]
pub fn dump_onnx_runtime_r3_empirical_bridge(bridge: &OnnxRuntimeR3EmpiricalBridge) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "ONNX RUNTIME R3 EMPIRICAL BRIDGE {}", bridge.label);
    let _ = writeln!(output, "schema: {}", bridge.schema);
    let _ = writeln!(output, "id: {}", bridge.id);
    let _ = writeln!(output, "campaign: {}", bridge.campaign);
    let _ = writeln!(output, "pareto_space: {}", bridge.pareto_space);
    let _ = writeln!(output, "compatibility: {}", bridge.compatibility);
    let _ = writeln!(output, "statistic: {:?}", bridge.statistic);
    let _ = writeln!(output, "sample_count: {}", bridge.sample_count);
    let _ = writeln!(output, "claim_scope: {}", bridge.claim_scope);
    let _ = writeln!(output, "baseline_catalog_admission: excluded");
    for (index, baseline) in bridge.excluded_baselines.iter().enumerate() {
        let _ = writeln!(output, "excluded_baseline {index}: {baseline}");
    }
    let _ = writeln!(output, "catalog: {}", bridge.catalog.id());
    let _ = writeln!(output, "catalog_unit: {}", bridge.catalog.unit());
    let _ = writeln!(
        output,
        "catalog_evidence_commitment: {}",
        bridge.catalog.evidence_commitment()
    );
    for observation in bridge.catalog.observations() {
        let _ = writeln!(
            output,
            "observation: step={},value={}",
            observation.step(),
            observation.value()
        );
    }
    let _ = writeln!(output, "global_optimality_claim: none");
    let _ = writeln!(output, "analytical_pareto_effect: none");
    output
}

fn validate_campaign_compatibility(
    first: &OnnxRuntimeBenchmarkReport,
    other: &OnnxRuntimeBenchmarkReport,
) -> Result<(), OnnxRuntimeError> {
    macro_rules! same {
        ($field:ident) => {
            if first.$field != other.$field {
                return Err(OnnxRuntimeError::IncompatibleCampaign(stringify!($field)));
            }
        };
    }
    same!(runtime_version);
    same!(execution_provider);
    same!(available_providers);
    same!(host_os);
    same!(host_arch);
    same!(cpu);
    same!(logical_processors);
    same!(model_ir_version);
    same!(opset);
    same!(numerical_lowering);
    same!(graph_optimization_level);
    same!(execution_mode);
    same!(intra_op_threads);
    same!(inter_op_threads);
    same!(enable_cpu_mem_arena);
    same!(enable_mem_pattern);
    same!(input_sha256);
    same!(harness_sha256);
    same!(timer);
    same!(warmup_iterations);
    same!(profiling_enabled);
    if first.samples_ns.len() != other.samples_ns.len() {
        return Err(OnnxRuntimeError::IncompatibleCampaign("sample_count"));
    }
    if first.output_validation.method != other.output_validation.method
        || first.output_validation.cases != other.output_validation.cases
        || first.output_validation.absolute_tolerance.to_bits()
            != other.output_validation.absolute_tolerance.to_bits()
        || first.output_validation.relative_tolerance.to_bits()
            != other.output_validation.relative_tolerance.to_bits()
    {
        return Err(OnnxRuntimeError::IncompatibleCampaign(
            "output_validation_protocol",
        ));
    }
    Ok(())
}

fn campaign_compatibility_fingerprint(report: &OnnxRuntimeBenchmarkReport) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.backend.onnx-runtime.campaign-compatibility/1");
    bytes.field_str("runtime_version", &report.runtime_version);
    bytes.field_str("execution_provider", &report.execution_provider);
    for (index, provider) in report.available_providers.iter().enumerate() {
        bytes.field_str(&format!("available_provider.{index}"), provider);
    }
    bytes.field_str("host_os", &report.host_os);
    bytes.field_str("host_arch", &report.host_arch);
    bytes.field_str("cpu", &report.cpu);
    bytes.field_u64("logical_processors", u64::from(report.logical_processors));
    bytes.field_u64("model_ir_version", report.model_ir_version);
    bytes.field_u64("opset", report.opset);
    bytes.field_str("numerical_lowering", &report.numerical_lowering);
    bytes.field_str("graph_optimization_level", &report.graph_optimization_level);
    bytes.field_str("execution_mode", &report.execution_mode);
    bytes.field_u64("intra_op_threads", u64::from(report.intra_op_threads));
    bytes.field_u64("inter_op_threads", u64::from(report.inter_op_threads));
    bytes.field_bool("enable_cpu_mem_arena", report.enable_cpu_mem_arena);
    bytes.field_bool("enable_mem_pattern", report.enable_mem_pattern);
    bytes.field_digest("input_sha256", report.input_sha256);
    bytes.field_digest("harness_sha256", report.harness_sha256);
    bytes.field_str("timer", &report.timer);
    bytes.field_u64("warmup_iterations", report.warmup_iterations);
    bytes.field_u64("sample_count", report.samples_ns.len() as u64);
    bytes.field_bool("profiling_enabled", report.profiling_enabled);
    bytes.field_str("output_validation_method", &report.output_validation.method);
    bytes.field_u64("output_validation_cases", report.output_validation.cases);
    bytes.field_u64(
        "absolute_tolerance_bits",
        report.output_validation.absolute_tolerance.to_bits(),
    );
    bytes.field_u64(
        "relative_tolerance_bits",
        report.output_validation.relative_tolerance.to_bits(),
    );
    bytes.finish()
}

#[derive(Clone, Copy)]
struct BindingExpectation {
    id: Digest,
    execution_fingerprint: Digest,
    model_sha256: Digest,
    model_byte_len: u64,
}

impl BindingExpectation {
    const fn for_execution(binding: &OnnxRuntimeBinding) -> Self {
        Self {
            id: binding.id,
            execution_fingerprint: binding.execution_fingerprint,
            model_sha256: binding.model_sha256,
            model_byte_len: binding.model_byte_len,
        }
    }

    const fn for_strategy(binding: &OnnxRuntimeStrategyBinding) -> Self {
        Self {
            id: binding.id,
            execution_fingerprint: binding.realized_execution_fingerprint,
            model_sha256: binding.model_sha256,
            model_byte_len: binding.model_byte_len,
        }
    }
}

fn validate_external_report(
    report: &ExternalBenchmarkReport,
    binding: BindingExpectation,
) -> Result<(), OnnxRuntimeError> {
    if report.schema != EXTERNAL_ONNX_RUNTIME_BENCHMARK_SCHEMA {
        return Err(OnnxRuntimeError::BenchmarkReportMismatch("schema"));
    }
    if parse_digest(&report.binding_id, "binding_id")? != binding.id {
        return Err(OnnxRuntimeError::BenchmarkReportMismatch("binding_id"));
    }
    if parse_digest(&report.execution_fingerprint, "execution_fingerprint")?
        != binding.execution_fingerprint
    {
        return Err(OnnxRuntimeError::BenchmarkReportMismatch(
            "execution_fingerprint",
        ));
    }
    if parse_digest(&report.model_sha256, "model_sha256")? != binding.model_sha256 {
        return Err(OnnxRuntimeError::BenchmarkReportMismatch("model_sha256"));
    }
    if report.model_byte_len != binding.model_byte_len {
        return Err(OnnxRuntimeError::BenchmarkReportMismatch("model_byte_len"));
    }
    if report.model_graph_name.trim().is_empty()
        || report.model_ir_version == 0
        || report.opset == 0
    {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration(
            "model version",
        ));
    }
    if report.numerical_lowering != "f64-input-f32-compute-f64-output" {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration(
            "numerical_lowering",
        ));
    }
    if report.runtime_version.trim().is_empty()
        || report.host_os.trim().is_empty()
        || report.host_arch.trim().is_empty()
        || report.cpu.trim().is_empty()
        || report.logical_processors == 0
    {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration("host"));
    }
    if report.execution_provider != "CPUExecutionProvider"
        || !report
            .available_providers
            .iter()
            .any(|provider| provider == &report.execution_provider)
    {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration(
            "execution_provider",
        ));
    }
    if !matches!(
        report.graph_optimization_level.as_str(),
        "disabled" | "basic" | "extended" | "all"
    ) {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration(
            "graph_optimization_level",
        ));
    }
    if !matches!(report.execution_mode.as_str(), "sequential" | "parallel") {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration(
            "execution_mode",
        ));
    }
    if report.timer != "perf_counter_ns" || report.warmup_iterations == 0 {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration("timing"));
    }
    if report.samples_ns.is_empty() {
        return Err(OnnxRuntimeError::EmptyBenchmarkSamples);
    }
    if report.samples_ns.contains(&0) {
        return Err(OnnxRuntimeError::InvalidBenchmarkSample);
    }
    if report.profiling_enabled != report.profile_sha256.is_some() {
        return Err(OnnxRuntimeError::InvalidRuntimeConfiguration("profiling"));
    }
    parse_digest(&report.input_sha256, "input_sha256")?;
    parse_digest(&report.harness_sha256, "harness_sha256")?;
    parse_optional_digest(
        report.optimized_model_sha256.as_deref(),
        "optimized_model_sha256",
    )?;
    parse_optional_digest(report.profile_sha256.as_deref(), "profile_sha256")?;
    Ok(())
}

fn validate_output_validation(
    validation: &ExternalOutputValidation,
) -> Result<OnnxOutputValidation, OnnxRuntimeError> {
    let numbers = [
        validation.absolute_tolerance,
        validation.relative_tolerance,
        validation.maximum_absolute_error,
        validation.maximum_relative_error,
    ];
    if validation.status != "passed"
        || validation.method.trim().is_empty()
        || validation.cases == 0
        || numbers
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(OnnxRuntimeError::InvalidOutputValidation);
    }
    Ok(OnnxOutputValidation {
        status: OnnxOutputValidationStatus::Passed,
        method: validation.method.clone(),
        cases: validation.cases,
        absolute_tolerance: validation.absolute_tolerance,
        relative_tolerance: validation.relative_tolerance,
        maximum_absolute_error: validation.maximum_absolute_error,
        maximum_relative_error: validation.maximum_relative_error,
        evidence_sha256: parse_digest(&validation.evidence_sha256, "evidence_sha256")?,
    })
}

fn parse_digest(text: &str, field: &'static str) -> Result<Digest, OnnxRuntimeError> {
    let digest = Digest::from_hex(text).map_err(|_| OnnxRuntimeError::InvalidDigest(field))?;
    if digest == Digest::ZERO {
        return Err(OnnxRuntimeError::InvalidDigest(field));
    }
    Ok(digest)
}

fn parse_optional_digest(
    text: Option<&str>,
    field: &'static str,
) -> Result<Option<Digest>, OnnxRuntimeError> {
    text.map(|value| parse_digest(value, field)).transpose()
}

fn binding_fingerprint(binding: &OnnxRuntimeBinding) -> Digest {
    let mut bytes = CanonicalBytes::new(ONNX_RUNTIME_BINDING_SCHEMA);
    bytes.field_str("label", &binding.label);
    bytes.field_str("execution_name", &binding.execution_name);
    bytes.field_digest("execution_fingerprint", binding.execution_fingerprint);
    bytes.field_digest("model_sha256", binding.model_sha256);
    bytes.field_u64("model_byte_len", binding.model_byte_len);
    bytes.field_str("translation_validation", "open");
    bytes.field_str("backend_refinement", "open");
    bytes.finish()
}

fn strategy_binding_fingerprint(binding: &OnnxRuntimeStrategyBinding) -> Digest {
    let mut bytes = CanonicalBytes::new(ONNX_RUNTIME_STRATEGY_BINDING_SCHEMA);
    bytes.field_str("label", &binding.label);
    bytes.field_digest("strategy_step", binding.strategy_step);
    bytes.field_str("strategy_kind", binding.strategy_kind);
    bytes.field_digest(
        "source_execution_fingerprint",
        binding.source_execution_fingerprint,
    );
    bytes.field_digest(
        "realized_execution_fingerprint",
        binding.realized_execution_fingerprint,
    );
    bytes.field_digest("source_dataflow", binding.source_dataflow);
    bytes.field_digest("output_dataflow", binding.output_dataflow);
    bytes.field_digest("model_sha256", binding.model_sha256);
    bytes.field_u64("model_byte_len", binding.model_byte_len);
    bytes.field_str("translation_validation", "open");
    bytes.field_str("backend_refinement", "open");
    bytes.finish()
}

fn benchmark_fingerprint(report: &OnnxRuntimeBenchmarkReport) -> Digest {
    let mut bytes = CanonicalBytes::new(ONNX_RUNTIME_BENCHMARK_SCHEMA);
    bytes.field_str("label", &report.label);
    bytes.field_digest("binding", report.binding);
    bytes.field_digest("raw_report_sha256", report.raw_report_sha256);
    bytes.field_u64("raw_report_byte_len", report.raw_report_byte_len);
    bytes.field_u64("minimum_ns", report.minimum_ns);
    bytes.field_u64("median_lower_ns", report.median_lower_ns);
    bytes.field_u64("median_upper_ns", report.median_upper_ns);
    bytes.field_u64("maximum_ns", report.maximum_ns);
    bytes.field_str("execution_evidence", "observed");
    bytes.field_str("translation_validation", "open");
    bytes.field_str("backend_refinement", "open");
    bytes.finish()
}

fn campaign_fingerprint(campaign: &OnnxRuntimeStrategyCampaign) -> Digest {
    let mut bytes = CanonicalBytes::new(ONNX_RUNTIME_STRATEGY_CAMPAIGN_SCHEMA);
    bytes.field_str("label", &campaign.label);
    bytes.field_digest("compatibility", campaign.compatibility);
    bytes.field_str("claim_scope", campaign.claim_scope);
    bytes.field_u64("entry_count", campaign.entries.len() as u64);
    for (index, entry) in campaign.entries.iter().enumerate() {
        bytes.field_str(
            &format!("entry.{index}.kind"),
            match entry.subject_kind {
                OnnxRuntimeCampaignSubjectKind::BaselineExecution => "baseline-execution",
                OnnxRuntimeCampaignSubjectKind::FusionStrategy => "fusion-strategy",
            },
        );
        bytes.field_digest(&format!("entry.{index}.subject"), entry.subject);
        bytes.field_digest(&format!("entry.{index}.binding"), entry.binding);
        bytes.field_digest(&format!("entry.{index}.report"), entry.report);
        bytes.field_u64(&format!("entry.{index}.rank"), entry.empirical_rank);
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
    }
    bytes.finish()
}

fn r3_empirical_bridge_fingerprint(bridge: &OnnxRuntimeR3EmpiricalBridge) -> Digest {
    let mut bytes = CanonicalBytes::new(ONNX_RUNTIME_R3_EMPIRICAL_BRIDGE_SCHEMA);
    bytes.field_str("label", &bridge.label);
    bytes.field_digest("campaign", bridge.campaign);
    bytes.field_digest("pareto_space", bridge.pareto_space);
    bytes.field_digest("compatibility", bridge.compatibility);
    bytes.field_str("statistic", "median-upper-nanoseconds");
    bytes.field_u64("sample_count", bridge.sample_count);
    for (index, baseline) in bridge.excluded_baselines.iter().enumerate() {
        bytes.field_digest(&format!("excluded_baseline.{index}"), *baseline);
    }
    bytes.field_digest("catalog", bridge.catalog.id());
    bytes.field_str("claim_scope", bridge.claim_scope);
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_execution() -> ExecutionGraph {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let file = ritl_syntax::parse_source(source).expect("parse fixture");
        let hir = ritl_hir::lower(&file).expect("lower HIR");
        let semantics = ritl_semantics::lower(&hir).expect("lower semantics");
        let executions = ritl_execution::lower(&hir, &semantics).expect("lower execution");
        executions
            .graphs
            .iter()
            .find(|graph| graph.name == "layer_by_layer")
            .expect("fixture execution")
            .clone()
    }

    fn fixture_fusion_step() -> (ExecutionGraph, FusionStrategyStep) {
        fixture_fusion_step_named("search-fuse-a0-a1-v3")
    }

    fn fixture_fusion_step_named(step_name: &str) -> (ExecutionGraph, FusionStrategyStep) {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let file = ritl_syntax::parse_source(source).expect("parse fixture");
        let hir = ritl_hir::lower(&file).expect("lower HIR");
        let semantics = ritl_semantics::lower(&hir).expect("lower semantics");
        let executions = ritl_execution::lower(&hir, &semantics).expect("lower execution");
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "tiny_cnn_activations")
            .expect("materialization plan");
        let execution = executions.graph(plan.execution).expect("execution").clone();
        let materialization = ritl_materialization::MaterializationIr::from_hir(plan, &execution)
            .expect("materialization");
        let declaration = hir
            .dataflows
            .iter()
            .find(|declaration| declaration.name == "tiny_cnn_feature_access")
            .expect("dataflow declaration");
        let dataflow =
            ritl_dataflow::lower_declared_geometry(&execution, &materialization, declaration)
                .expect("dataflow");
        let predecessor = dataflow
            .actions
            .iter()
            .find(|action| action.name == "FeatureConv")
            .expect("predecessor")
            .id;
        let successor = dataflow
            .actions
            .iter()
            .find(|action| action.name == "FeatureRelu")
            .expect("successor")
            .id;
        let intermediate = dataflow
            .containers
            .iter()
            .find(|container| container.name == "ex_features_linear")
            .expect("intermediate")
            .id;
        let target = semantics.graph(execution.target).expect("target");
        let transaction = ritl_transform::propose_fusion_transaction(
            step_name,
            &dataflow,
            predecessor,
            successor,
            intermediate,
        )
        .expect("transaction");
        let candidate = ritl_transform::apply_conv2d_relu_fusion(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .expect("candidate");
        let resources = ritl_transform::rebuild_fusion_machine_open_resources(
            &candidate,
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .expect("resources");
        let step = ritl_transform::compose_fusion_strategy_step(
            step_name,
            &transaction,
            &candidate,
            &resources,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .expect("step");
        (execution, step)
    }

    fn fixture_pareto_space() -> StrategyParetoSpace {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let file = ritl_syntax::parse_source(source).expect("parse fixture");
        let hir = ritl_hir::lower(&file).expect("lower HIR");
        let semantics = ritl_semantics::lower(&hir).expect("lower semantics");
        let executions = ritl_execution::lower(&hir, &semantics).expect("lower execution");
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "tiny_cnn_activations")
            .expect("materialization plan");
        let execution = executions.graph(plan.execution).expect("execution");
        let materialization = ritl_materialization::MaterializationIr::from_hir(plan, execution)
            .expect("materialization");
        let declaration = hir
            .dataflows
            .iter()
            .find(|declaration| declaration.name == "tiny_cnn_feature_access")
            .expect("dataflow declaration");
        let dataflow =
            ritl_dataflow::lower_declared_geometry(execution, &materialization, declaration)
                .expect("dataflow");
        let target = semantics.graph(execution.target).expect("target");
        let choices = ritl_transform::enumerate_initial_strategy_choice_space(
            "tiny CNN R3 proposals",
            &dataflow,
            &[2, 3],
            10_000,
        )
        .expect("choices");
        let candidates = ritl_transform::enumerate_applied_strategy_candidate_space(
            "tiny CNN R3 candidates",
            &choices,
            execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .expect("candidates");
        let feasibility_policy = ritl_transform::define_strategy_feasibility_policy(
            "tiny CNN R3 feasibility policy",
            Some(1_000_000),
        )
        .expect("feasibility policy");
        let feasibility = ritl_transform::evaluate_strategy_feasibility_space(
            "tiny CNN R3 feasibility",
            &candidates,
            &feasibility_policy,
            &choices,
            execution,
            &materialization,
            &dataflow,
            target,
        )
        .expect("feasibility");
        let io_policy = ritl_transform::define_strategy_io_policy(
            "tiny CNN R3 I/O policy",
            1024,
            1_000_000,
            1_000_000,
        )
        .expect("I/O policy");
        let io_space = ritl_transform::evaluate_strategy_io_space(
            "tiny CNN R3 I/O",
            &feasibility,
            &io_policy,
            &candidates,
            &feasibility_policy,
            &choices,
            execution,
            &materialization,
            &dataflow,
            target,
        )
        .expect("I/O space");
        let pareto_policy =
            ritl_transform::define_strategy_pareto_policy("tiny CNN R3 Pareto policy")
                .expect("Pareto policy");
        ritl_transform::evaluate_strategy_pareto_space(
            "tiny CNN R3 Pareto",
            &io_space,
            &pareto_policy,
            &feasibility,
            &io_policy,
            &candidates,
            &feasibility_policy,
            &choices,
            execution,
            &materialization,
            &dataflow,
            target,
        )
        .expect("Pareto space")
    }

    fn report_json(binding: &OnnxRuntimeBinding) -> Vec<u8> {
        format!(
            concat!(
                "{{",
                "\"schema\":\"ritl.external.onnx-runtime.benchmark/1\",",
                "\"binding_id\":\"{}\",",
                "\"execution_fingerprint\":\"{}\",",
                "\"model_sha256\":\"{}\",",
                "\"model_byte_len\":{},",
                "\"model_ir_version\":10,\"opset\":13,",
                "\"model_graph_name\":\"ritl_tiny_cnn\",",
                "\"numerical_lowering\":\"f64-input-f32-compute-f64-output\",",
                "\"runtime_version\":\"1.26.0\",",
                "\"execution_provider\":\"CPUExecutionProvider\",",
                "\"available_providers\":[\"CPUExecutionProvider\"],",
                "\"host_os\":\"Windows\",\"host_arch\":\"AMD64\",",
                "\"cpu\":\"test cpu\",\"logical_processors\":12,",
                "\"graph_optimization_level\":\"disabled\",",
                "\"optimized_model_sha256\":null,",
                "\"execution_mode\":\"sequential\",",
                "\"intra_op_threads\":1,\"inter_op_threads\":1,",
                "\"enable_cpu_mem_arena\":true,\"enable_mem_pattern\":true,",
                "\"input_sha256\":\"{}\",\"harness_sha256\":\"{}\",",
                "\"timer\":\"perf_counter_ns\",\"warmup_iterations\":3,",
                "\"samples_ns\":[30,10,20,40],",
                "\"profiling_enabled\":false,\"profile_sha256\":null,",
                "\"output_validation\":{{",
                "\"status\":\"passed\",\"method\":\"numpy-reference\",",
                "\"cases\":3,\"absolute_tolerance\":1e-9,",
                "\"relative_tolerance\":1e-9,",
                "\"maximum_absolute_error\":0.0,",
                "\"maximum_relative_error\":0.0,",
                "\"evidence_sha256\":\"{}\"}}",
                "}}"
            ),
            binding.id,
            binding.execution_fingerprint,
            binding.model_sha256,
            binding.model_byte_len,
            sha256(b"inputs"),
            sha256(b"harness"),
            sha256(b"validation"),
        )
        .into_bytes()
    }

    fn strategy_report_json(binding: &OnnxRuntimeStrategyBinding) -> Vec<u8> {
        let (execution, _) = fixture_fusion_step();
        let baseline = bind_execution_to_onnx("temporary", &execution, b"model").unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(&report_json(&baseline)).unwrap();
        value["binding_id"] = serde_json::Value::String(binding.id.to_hex());
        value["execution_fingerprint"] =
            serde_json::Value::String(binding.realized_execution_fingerprint.to_hex());
        value["model_sha256"] = serde_json::Value::String(binding.model_sha256.to_hex());
        value["model_byte_len"] = serde_json::Value::from(binding.model_byte_len);
        serde_json::to_vec(&value).unwrap()
    }

    #[test]
    fn imports_and_audits_complete_execution_measurement() {
        let execution = fixture_execution();
        let model = b"deterministic ONNX fixture";
        let binding = bind_execution_to_onnx("tiny CNN CPU", &execution, model).unwrap();
        let bytes = report_json(&binding);
        let report = import_onnx_runtime_benchmark_report("local CPU", &binding, &bytes).unwrap();
        assert_eq!(report.samples_ns(), &[30, 10, 20, 40]);
        assert_eq!(report.minimum_ns, 10);
        assert_eq!((report.median_lower_ns, report.median_upper_ns), (20, 30));
        assert_eq!(report.maximum_ns, 40);
        audit_onnx_runtime_benchmark_report(&report, &binding, &execution, model, &bytes).unwrap();
        assert_eq!(
            binding.translation_validation(),
            OnnxTranslationValidationStatus::Open
        );
    }

    #[test]
    fn rejects_a_report_for_another_model() {
        let execution = fixture_execution();
        let binding = bind_execution_to_onnx("tiny CNN CPU", &execution, b"model A").unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(&report_json(&binding)).unwrap();
        value["model_sha256"] = serde_json::Value::String(sha256(b"model B").to_hex());
        let bytes = serde_json::to_vec(&value).unwrap();
        assert_eq!(
            import_onnx_runtime_benchmark_report("local CPU", &binding, &bytes),
            Err(OnnxRuntimeError::BenchmarkReportMismatch("model_sha256"))
        );
    }

    #[test]
    fn rejects_unvalidated_outputs() {
        let execution = fixture_execution();
        let binding = bind_execution_to_onnx("tiny CNN CPU", &execution, b"model").unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(&report_json(&binding)).unwrap();
        value["output_validation"]["status"] = serde_json::Value::String("failed".to_owned());
        let bytes = serde_json::to_vec(&value).unwrap();
        assert_eq!(
            import_onnx_runtime_benchmark_report("local CPU", &binding, &bytes),
            Err(OnnxRuntimeError::InvalidOutputValidation)
        );
    }

    #[test]
    fn binds_and_audits_a_complete_fusion_strategy() {
        let (execution, step) = fixture_fusion_step();
        let model = b"model";
        let binding =
            bind_fusion_strategy_to_onnx("fused strategy", &execution, &step, model).unwrap();
        assert_eq!(binding.strategy_step(), step.id());
        assert_eq!(
            binding.realized_execution_fingerprint(),
            execution_graph_hash(step.candidate().execution())
        );
        let bytes = strategy_report_json(&binding);
        let report =
            import_onnx_runtime_strategy_benchmark_report("strategy report", &binding, &bytes)
                .unwrap();
        audit_onnx_runtime_strategy_benchmark_report(
            &report, &binding, &execution, &step, model, &bytes,
        )
        .unwrap();
    }

    #[test]
    fn campaign_orders_baseline_and_complete_strategy_without_optimality_claim() {
        let (execution, step) = fixture_fusion_step();
        let baseline_binding = bind_execution_to_onnx("baseline", &execution, b"model").unwrap();
        let baseline_bytes = report_json(&baseline_binding);
        let baseline_report = import_onnx_runtime_benchmark_report(
            "baseline report",
            &baseline_binding,
            &baseline_bytes,
        )
        .unwrap();
        let strategy_binding =
            bind_fusion_strategy_to_onnx("strategy", &execution, &step, b"model").unwrap();
        let mut strategy_value: serde_json::Value =
            serde_json::from_slice(&strategy_report_json(&strategy_binding)).unwrap();
        strategy_value["samples_ns"] = serde_json::json!([100, 110, 120, 130]);
        let strategy_bytes = serde_json::to_vec(&strategy_value).unwrap();
        let strategy_report = import_onnx_runtime_strategy_benchmark_report(
            "strategy report",
            &strategy_binding,
            &strategy_bytes,
        )
        .unwrap();
        let candidates = [
            OnnxRuntimeCampaignCandidate {
                subject: OnnxRuntimeMeasuredSubject::BaselineExecution(&baseline_binding),
                report: &baseline_report,
            },
            OnnxRuntimeCampaignCandidate {
                subject: OnnxRuntimeMeasuredSubject::FusionStrategy(&strategy_binding),
                report: &strategy_report,
            },
        ];
        let campaign = build_onnx_runtime_strategy_campaign("comparison", &candidates).unwrap();
        audit_onnx_runtime_strategy_campaign(&campaign, &candidates).unwrap();
        assert_eq!(
            campaign.entries()[0].subject_kind(),
            OnnxRuntimeCampaignSubjectKind::BaselineExecution
        );
        assert_eq!(campaign.entries()[0].empirical_rank(), 1);
        assert_eq!(campaign.entries()[1].empirical_rank(), 2);
        assert!(dump_onnx_runtime_strategy_campaign(&campaign)
            .contains("global_optimality_claim: none"));
    }

    #[test]
    fn bridge_exports_exact_r3_strategy_coverage_and_excludes_baseline() {
        let (execution, step) = fixture_fusion_step();
        let pareto = fixture_pareto_space();
        assert!(pareto.entries().iter().any(|entry| {
            matches!(
                entry.outcome(),
                StrategyParetoOutcome::Point { step: candidate, .. } if *candidate == step.id()
            )
        }));
        let baseline_binding = bind_execution_to_onnx("baseline", &execution, b"model").unwrap();
        let baseline_bytes = report_json(&baseline_binding);
        let baseline_report = import_onnx_runtime_benchmark_report(
            "baseline report",
            &baseline_binding,
            &baseline_bytes,
        )
        .unwrap();
        let strategy_binding =
            bind_fusion_strategy_to_onnx("strategy", &execution, &step, b"model").unwrap();
        let mut strategy_value: serde_json::Value =
            serde_json::from_slice(&strategy_report_json(&strategy_binding)).unwrap();
        strategy_value["samples_ns"] = serde_json::json!([100, 110, 120, 130]);
        let strategy_bytes = serde_json::to_vec(&strategy_value).unwrap();
        let strategy_report = import_onnx_runtime_strategy_benchmark_report(
            "strategy report",
            &strategy_binding,
            &strategy_bytes,
        )
        .unwrap();
        let candidates = [
            OnnxRuntimeCampaignCandidate {
                subject: OnnxRuntimeMeasuredSubject::BaselineExecution(&baseline_binding),
                report: &baseline_report,
            },
            OnnxRuntimeCampaignCandidate {
                subject: OnnxRuntimeMeasuredSubject::FusionStrategy(&strategy_binding),
                report: &strategy_report,
            },
        ];
        let campaign = build_onnx_runtime_strategy_campaign("comparison", &candidates).unwrap();
        let bridge =
            build_onnx_runtime_r3_empirical_bridge("tiny CNN R3", &campaign, &candidates, &pareto)
                .unwrap();
        audit_onnx_runtime_r3_empirical_bridge(&bridge, &campaign, &candidates, &pareto).unwrap();
        assert_eq!(bridge.catalog().sample_count(), 4);
        assert_eq!(bridge.catalog().evidence_commitment(), campaign.id());
        assert_eq!(bridge.catalog().observations().len(), 1);
        assert_eq!(bridge.catalog().observations()[0].step(), step.id());
        assert_eq!(bridge.catalog().observations()[0].value(), 120);
        assert_eq!(
            bridge.excluded_baselines(),
            &[execution_graph_hash(&execution)]
        );
        let ranking_policy = ritl_transform::define_strategy_ranking_policy(
            "tiny CNN ranking",
            [1, 1, 1, 1],
            "logical-score-unit",
        )
        .unwrap();
        let ranking = ritl_transform::evaluate_strategy_ranking_space(
            "tiny CNN measured ranking",
            &pareto,
            &ranking_policy,
            Some(bridge.catalog()),
        )
        .unwrap();
        assert_eq!(ranking.empirical_order(), Some(&[step.id()][..]));
        let dump = dump_onnx_runtime_r3_empirical_bridge(&bridge);
        assert!(dump.contains("baseline_catalog_admission: excluded"));
        assert!(dump.contains("analytical_pareto_effect: none"));
    }

    #[test]
    fn bridge_rejects_semantically_similar_but_noncanonical_step_identity() {
        let (execution, step) = fixture_fusion_step_named("fuse feature conv relu");
        let pareto = fixture_pareto_space();
        let baseline_binding = bind_execution_to_onnx("baseline", &execution, b"model").unwrap();
        let baseline_bytes = report_json(&baseline_binding);
        let baseline_report = import_onnx_runtime_benchmark_report(
            "baseline report",
            &baseline_binding,
            &baseline_bytes,
        )
        .unwrap();
        let strategy_binding =
            bind_fusion_strategy_to_onnx("strategy", &execution, &step, b"model").unwrap();
        let strategy_bytes = strategy_report_json(&strategy_binding);
        let strategy_report = import_onnx_runtime_strategy_benchmark_report(
            "strategy report",
            &strategy_binding,
            &strategy_bytes,
        )
        .unwrap();
        let candidates = [
            OnnxRuntimeCampaignCandidate {
                subject: OnnxRuntimeMeasuredSubject::BaselineExecution(&baseline_binding),
                report: &baseline_report,
            },
            OnnxRuntimeCampaignCandidate {
                subject: OnnxRuntimeMeasuredSubject::FusionStrategy(&strategy_binding),
                report: &strategy_report,
            },
        ];
        let campaign = build_onnx_runtime_strategy_campaign("comparison", &candidates).unwrap();
        assert_eq!(
            build_onnx_runtime_r3_empirical_bridge("tiny CNN R3", &campaign, &candidates, &pareto,),
            Err(OnnxRuntimeError::R3CoverageMismatch {
                missing: 1,
                extra: 1,
            })
        );
    }
}
