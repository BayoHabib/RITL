#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::too_many_lines
)]

//! R1A Rust-native data-centric execution/resource graph.
//!
//! This IR describes logical containers and access geometry. It deliberately
//! contains no address, memory level, device, transfer, bandwidth, or latency
//! claim. The semantic reference remains owned by `ritl-semantics`; actions
//! remain owned by `ritl-execution`; storage incidence remains owned by
//! `ritl-materialization`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use ritl_diagnostics::Span;
use ritl_execution::{execution_graph_hash, Action, ExecutionGraph};
use ritl_hash::{sha256, Digest};
use ritl_hir::{
    ActionId, DataflowAccessKindHir, DataflowGuardHir, DataflowHir, DataflowSubsetHir, ExecValueId,
    ExecutionModuleId, HirAttrValue,
};
use ritl_materialization::{materialization_fingerprint, MaterializationId, MaterializationIr};
use serde_json::{json, Value};

pub const DATAFLOW_SCHEMA: &str = "ritl.dataflow/1";
pub const REWRITE_GRAPH_SCHEMA: &str = "ritl.dataflow.rewrite/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DataContainerId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccessRelationId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DataflowRegionId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerRole {
    Input,
    Intermediate,
    Output,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataContainer {
    pub id: DataContainerId,
    pub name: String,
    pub element: String,
    pub shape: Vec<u64>,
    pub role: ContainerRole,
    pub execution_value: ExecValueId,
    pub materialization: Option<MaterializationId>,
    pub provenance: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParallelExtent {
    Constant(u64),
    Parameter {
        name: String,
        positivity_proof: Digest,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParallelDimension {
    pub name: String,
    pub extent: ParallelExtent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParametricParallelDomain {
    pub dimensions: Vec<ParallelDimension>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AffineTerm {
    pub dimension: u32,
    pub coefficient: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffineIndexExpr {
    pub constant: i64,
    pub terms: Vec<AffineTerm>,
}

impl AffineIndexExpr {
    #[must_use]
    pub const fn constant(value: i64) -> Self {
        Self {
            constant: value,
            terms: Vec::new(),
        }
    }

    #[must_use]
    pub fn dimension(dimension: u32) -> Self {
        Self {
            constant: 0,
            terms: vec![AffineTerm {
                dimension,
                coefficient: 1,
            }],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffineIndexRange {
    pub start: AffineIndexExpr,
    pub end_exclusive: AffineIndexExpr,
    pub step: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundsEvidence {
    CheckedConstant,
    ProofArtifact(Digest),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessSubset {
    Whole,
    ReindexImage,
    Rectilinear {
        ranges: Vec<AffineIndexRange>,
        bounds: BoundsEvidence,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReindexingMap {
    pub coordinates: Vec<AffineIndexExpr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateRule {
    pub operator: String,
    pub identity: String,
    pub associative_proof: Digest,
    pub commutative_proof: Option<Digest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessKind {
    Read,
    Write,
    Update(UpdateRule),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisteredKernelGeometry {
    NchwConv2d,
    NchwConv2dRelu,
    ElementwiseIdentity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessGuard {
    Always,
    ReindexInBounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessGeometry {
    ConservativeWholeContainer,
    Declared {
        declaration: Digest,
        relation: Digest,
    },
    Registered(RegisteredKernelGeometry),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedAccessRelation {
    pub id: AccessRelationId,
    pub action: ActionId,
    pub container: DataContainerId,
    pub kind: AccessKind,
    pub geometry: AccessGeometry,
    pub guard: AccessGuard,
    pub subset: AccessSubset,
    pub reindexing: ReindexingMap,
    pub multiplicity: u64,
    pub parallel_domain: ParametricParallelDomain,
    pub provenance: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataflowRegion {
    pub id: DataflowRegionId,
    pub name: String,
    pub parent: Option<DataflowRegionId>,
    pub actions: Vec<ActionId>,
    pub provenance: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataflowAction {
    pub id: ActionId,
    pub name: String,
    pub provenance: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataflowGraph {
    pub name: String,
    pub execution: ExecutionModuleId,
    pub execution_fingerprint: Digest,
    pub materialization_fingerprint: Digest,
    pub actions: Vec<DataflowAction>,
    pub containers: Vec<DataContainer>,
    pub accesses: Vec<TypedAccessRelation>,
    pub regions: Vec<DataflowRegion>,
    pub primitive_precedence: Vec<(ActionId, ActionId)>,
}

/// Stable identities in the explicit graph used by visualization and future
/// strategy rewriting. A logical store is a data container, not a physical
/// allocation or memory location.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RewriteNodeId {
    Action(ActionId),
    LogicalStore(DataContainerId),
    Access(AccessRelationId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewriteNodeKind {
    Action,
    LogicalStore,
    ReadAccess,
    WriteAccess,
    UpdateAccess,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewriteNode {
    pub id: RewriteNodeId,
    pub kind: RewriteNodeKind,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewriteArcKind {
    StoreToRead,
    ReadToAction,
    ActionToWrite,
    WriteToStore,
    PrimitivePrecedence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewriteArc {
    pub from: RewriteNodeId,
    pub to: RewriteNodeId,
    pub kind: RewriteArcKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataflowRewriteGraph {
    pub schema: &'static str,
    pub source_fingerprint: Digest,
    pub nodes: Vec<RewriteNode>,
    pub arcs: Vec<RewriteArc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataflowDumpFormat {
    Text,
    Json,
    Dot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataflowAudit {
    pub container_count: usize,
    pub access_count: usize,
    pub region_count: usize,
    pub materialized_container_count: usize,
    pub parametric_access_count: usize,
    pub claims_physical_movement: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataflowError {
    ExecutionMismatch,
    ExecutionFingerprintMismatch,
    MaterializationFingerprintMismatch,
    InvalidDenseId(&'static str, u32),
    DuplicateName(&'static str, String),
    InvalidContainer(DataContainerId, &'static str),
    InvalidAccess(AccessRelationId, &'static str),
    InvalidRegion(DataflowRegionId, &'static str),
    MissingBoundaryAccess(ActionId, ExecValueId, &'static str),
    DuplicateMaterializationBinding(MaterializationId),
    UnsupportedRegisteredGeometry(ActionId, &'static str),
    InvalidDeclaredGeometry(&'static str),
    InvalidRewriteGraph(&'static str),
    Json(String),
}

impl fmt::Display for DataflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExecutionMismatch => write!(f, "D1001: dataflow/execution mismatch"),
            Self::ExecutionFingerprintMismatch => {
                write!(f, "D1002: stale execution fingerprint")
            }
            Self::MaterializationFingerprintMismatch => {
                write!(f, "D1003: stale materialization fingerprint")
            }
            Self::InvalidDenseId(kind, id) => {
                write!(f, "D1004: non-canonical {kind} identity {id}")
            }
            Self::DuplicateName(kind, name) => {
                write!(f, "D1005: duplicate {kind} name `{name}`")
            }
            Self::InvalidContainer(id, reason) => {
                write!(f, "D1101: invalid container {id:?}: {reason}")
            }
            Self::InvalidAccess(id, reason) => {
                write!(f, "D1201: invalid access {id:?}: {reason}")
            }
            Self::InvalidRegion(id, reason) => {
                write!(f, "D1301: invalid region {id:?}: {reason}")
            }
            Self::MissingBoundaryAccess(action, value, kind) => write!(
                f,
                "D1202: action {action:?} has no {kind} access for {value:?}"
            ),
            Self::DuplicateMaterializationBinding(id) => {
                write!(f, "D1102: materialization {id:?} is bound more than once")
            }
            Self::UnsupportedRegisteredGeometry(action, reason) => {
                write!(
                    f,
                    "D1203: unsupported registered geometry for {action:?}: {reason}"
                )
            }
            Self::InvalidDeclaredGeometry(reason) => {
                write!(f, "D1204: invalid declared geometry: {reason}")
            }
            Self::InvalidRewriteGraph(reason) => {
                write!(f, "D1501: invalid rewrite graph: {reason}")
            }
            Self::Json(message) => write!(f, "D1401: JSON serialization failed: {message}"),
        }
    }
}

impl std::error::Error for DataflowError {}

/// Builds the conservative R1A baseline: each execution value is a logical
/// container and each action boundary gets whole-container read/write access.
/// This lowering does not infer internal kernel traffic.
pub fn lower_whole_container_baseline(
    execution: &ExecutionGraph,
    materialization: &MaterializationIr,
) -> Result<DataflowGraph, DataflowError> {
    if execution.id != materialization.execution {
        return Err(DataflowError::ExecutionMismatch);
    }
    let execution_fingerprint = execution_graph_hash(execution);
    let materialization_fingerprint =
        materialization_fingerprint(materialization, execution_fingerprint);
    let mut materializations = vec![None; execution.exec_values.len()];
    for value in &materialization.values {
        if let Some(content) = value.content {
            let slot = materializations
                .get_mut(usize::try_from(content.0).map_err(|_| {
                    DataflowError::InvalidContainer(
                        DataContainerId(content.0),
                        "execution value identity does not fit this platform",
                    )
                })?)
                .ok_or(DataflowError::InvalidContainer(
                    DataContainerId(content.0),
                    "materialization references an unknown execution value",
                ))?;
            if slot.replace(value.id).is_some() {
                return Err(DataflowError::DuplicateMaterializationBinding(value.id));
            }
        }
    }
    let encoded = execution
        .encoder
        .iter()
        .map(|binding| binding.exec_value)
        .collect::<BTreeSet<_>>();
    let decoded = execution
        .decoder
        .iter()
        .map(|binding| binding.exec_value)
        .collect::<BTreeSet<_>>();
    let containers = execution
        .exec_values
        .iter()
        .map(|value| {
            let role = if decoded.contains(&value.id) {
                ContainerRole::Output
            } else if encoded.contains(&value.id) {
                ContainerRole::Input
            } else {
                ContainerRole::Intermediate
            };
            DataContainer {
                id: DataContainerId(value.id.0),
                name: value.name.clone(),
                element: value.signature.element.clone(),
                shape: value.signature.shape.clone(),
                role,
                execution_value: value.id,
                materialization: materializations[value.id.0 as usize],
                provenance: value.span,
            }
        })
        .collect::<Vec<_>>();
    let mut accesses = Vec::new();
    for action in &execution.actions {
        let mut reads = BTreeMap::<ExecValueId, u64>::new();
        for value in &action.call_args {
            let count = reads.entry(*value).or_default();
            *count = count.checked_add(1).ok_or(DataflowError::InvalidAccess(
                AccessRelationId(u32::MAX),
                "read multiplicity overflow",
            ))?;
        }
        for (value, multiplicity) in reads {
            push_baseline_access(
                &mut accesses,
                action.id,
                DataContainerId(value.0),
                AccessKind::Read,
                multiplicity,
                &containers[value.0 as usize],
                action.span,
            )?;
        }
        let mut writes = BTreeSet::new();
        for (_, value) in &action.effects {
            if writes.insert(*value) {
                push_baseline_access(
                    &mut accesses,
                    action.id,
                    DataContainerId(value.0),
                    AccessKind::Write,
                    1,
                    &containers[value.0 as usize],
                    action.span,
                )?;
            }
        }
    }
    let graph = DataflowGraph {
        name: format!("{}::whole-container", execution.name),
        execution: execution.id,
        execution_fingerprint,
        materialization_fingerprint,
        actions: execution
            .actions
            .iter()
            .map(|action| DataflowAction {
                id: action.id,
                name: action.name.clone(),
                provenance: action.span,
            })
            .collect(),
        containers,
        accesses,
        regions: vec![DataflowRegion {
            id: DataflowRegionId(0),
            name: "root".to_owned(),
            parent: None,
            actions: execution.actions.iter().map(|action| action.id).collect(),
            provenance: execution.span,
        }],
        primitive_precedence: execution.primitive_precedence.clone(),
    };
    audit_dataflow_graph(&graph, execution, materialization)?;
    Ok(graph)
}

/// Refines the conservative baseline with independently checked geometries
/// for registered kernels. R1B initially admits dense valid NCHW convolution
/// and elementwise identity-shaped maps such as `ReLU`.
pub fn lower_registered_kernel_geometry(
    execution: &ExecutionGraph,
    materialization: &MaterializationIr,
) -> Result<DataflowGraph, DataflowError> {
    let mut graph = lower_whole_container_baseline(execution, materialization)?;
    for action in &execution.actions {
        let rule = match action.callee.as_str() {
            "conv2d" => RegisteredKernelGeometry::NchwConv2d,
            "fused_conv2d_relu" => RegisteredKernelGeometry::NchwConv2dRelu,
            "relu" => RegisteredKernelGeometry::ElementwiseIdentity,
            _ => continue,
        };
        for access in graph
            .accesses
            .iter_mut()
            .filter(|access| access.action == action.id)
        {
            let container = graph.containers.get(access.container.0 as usize).ok_or(
                DataflowError::InvalidAccess(
                    access.id,
                    "unknown container during registered lowering",
                ),
            )?;
            let expected =
                expected_registered_access(execution, action, container.execution_value, rule)?;
            access.kind = expected.kind;
            access.geometry = AccessGeometry::Registered(rule);
            access.guard = expected.guard;
            access.subset = expected.subset;
            access.reindexing = expected.reindexing;
            access.multiplicity = expected.multiplicity;
            access.parallel_domain = expected.parallel_domain;
        }
    }
    graph.name = format!("{}::registered-kernels", execution.name);
    audit_dataflow_graph(&graph, execution, materialization)?;
    Ok(graph)
}

/// Refines the conservative boundary graph with affine access relations that
/// were explicitly declared and type-checked in RITL source. The stored
/// digests identify the declaration label and the normalized relation; they
/// are not proof certificates.
pub fn lower_declared_geometry(
    execution: &ExecutionGraph,
    materialization: &MaterializationIr,
    declaration: &DataflowHir,
) -> Result<DataflowGraph, DataflowError> {
    if declaration.execution != execution.id {
        return Err(DataflowError::InvalidDeclaredGeometry(
            "declaration targets another execution",
        ));
    }
    let mut graph = lower_whole_container_baseline(execution, materialization)?;
    for declared in &declaration.accesses {
        let container = graph
            .containers
            .iter()
            .find(|container| container.execution_value == declared.value)
            .ok_or(DataflowError::InvalidDeclaredGeometry(
                "declared execution value has no data container",
            ))?;
        let expected_kind = match declared.kind {
            DataflowAccessKindHir::Read => AccessKind::Read,
            DataflowAccessKindHir::Write => AccessKind::Write,
        };
        let access = graph
            .accesses
            .iter_mut()
            .find(|access| {
                access.action == declared.action
                    && access.container == container.id
                    && access.kind == expected_kind
            })
            .ok_or(DataflowError::InvalidDeclaredGeometry(
                "declared access has no matching execution boundary relation",
            ))?;
        access.guard = match declared.guard {
            DataflowGuardHir::Always => AccessGuard::Always,
            DataflowGuardHir::InBounds => AccessGuard::ReindexInBounds,
        };
        access.subset = match declared.subset {
            DataflowSubsetHir::Whole => AccessSubset::Whole,
            DataflowSubsetHir::ReindexImage => AccessSubset::ReindexImage,
        };
        access.reindexing = ReindexingMap {
            coordinates: declared
                .map
                .iter()
                .map(|expression| AffineIndexExpr {
                    constant: expression.constant,
                    terms: expression
                        .terms
                        .iter()
                        .map(|term| AffineTerm {
                            dimension: term.dimension,
                            coefficient: term.coefficient,
                        })
                        .collect(),
                })
                .collect(),
        };
        access.multiplicity = 1;
        access.parallel_domain = ParametricParallelDomain {
            dimensions: declared
                .domain
                .iter()
                .map(|dimension| ParallelDimension {
                    name: dimension.name.clone(),
                    extent: ParallelExtent::Constant(dimension.extent),
                })
                .collect(),
        };
        access.provenance = declared.span;
        let declaration_digest = sha256(declared.identity.as_bytes());
        let relation_digest = declared_relation_fingerprint(access);
        access.geometry = AccessGeometry::Declared {
            declaration: declaration_digest,
            relation: relation_digest,
        };
    }
    graph.name = format!("{}::declared:{}", execution.name, declaration.name);
    audit_dataflow_graph(&graph, execution, materialization)?;
    Ok(graph)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ExpectedAccess {
    kind: AccessKind,
    guard: AccessGuard,
    subset: AccessSubset,
    reindexing: ReindexingMap,
    multiplicity: u64,
    parallel_domain: ParametricParallelDomain,
}

fn expected_registered_access(
    execution: &ExecutionGraph,
    action: &Action,
    value: ExecValueId,
    rule: RegisteredKernelGeometry,
) -> Result<ExpectedAccess, DataflowError> {
    match rule {
        RegisteredKernelGeometry::NchwConv2d | RegisteredKernelGeometry::NchwConv2dRelu => {
            expected_nchw_conv2d_access(execution, action, value)
        }
        RegisteredKernelGeometry::ElementwiseIdentity => {
            expected_elementwise_access(execution, action, value)
        }
    }
}

fn expected_nchw_conv2d_access(
    execution: &ExecutionGraph,
    action: &Action,
    value: ExecValueId,
) -> Result<ExpectedAccess, DataflowError> {
    if !matches!(action.callee.as_str(), "conv2d" | "fused_conv2d_relu")
        || action.call_args.len() != 2
        || action.effects.len() != 1
    {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "conv2d requires exactly two inputs and one output",
        ));
    }
    let [stride_height, stride_width] = required_attr_pair(action, "stride")?;
    let [padding_height, padding_width] = required_attr_pair(action, "padding")?;
    let [dilation_height, dilation_width] = required_attr_pair(action, "dilation")?;
    let groups = attr_scalar(action, "groups").ok_or(
        DataflowError::UnsupportedRegisteredGeometry(action.id, "missing integer groups"),
    )?;
    if stride_height == 0 || stride_width == 0 || dilation_height == 0 || dilation_width == 0 {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "stride and dilation must be positive",
        ));
    }
    if groups == 0 {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "groups must be positive",
        ));
    }
    let input = execution_value_shape(execution, action.call_args[0], action.id)?;
    let weights = execution_value_shape(execution, action.call_args[1], action.id)?;
    let output_id = action.effects[0].1;
    let output = execution_value_shape(execution, output_id, action.id)?;
    let [n, input_channels, input_height, input_width] = rank_four(input, action.id)?;
    let [output_channels, weight_channels, kernel_height, kernel_width] =
        rank_four(weights, action.id)?;
    let [output_n, output_c, output_height, output_width] = rank_four(output, action.id)?;
    if input_channels % groups != 0 || output_channels % groups != 0 {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "groups must divide both input and output channels",
        ));
    }
    let input_channels_per_group = input_channels / groups;
    let output_channels_per_group = output_channels / groups;
    let expected_height = convolution_output_extent(
        input_height,
        kernel_height,
        stride_height,
        padding_height,
        dilation_height,
        action.id,
    )?;
    let expected_width = convolution_output_extent(
        input_width,
        kernel_width,
        stride_width,
        padding_width,
        dilation_width,
        action.id,
    )?;
    if input_channels_per_group != weight_channels
        || n != output_n
        || output_channels != output_c
        || output_height != expected_height
        || output_width != expected_width
    {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "NCHW/OIHW convolution signatures are inconsistent",
        ));
    }
    let full_domain = constant_parallel_domain(&[
        ("n", n),
        ("g", groups),
        ("co", output_channels_per_group),
        ("ho", output_height),
        ("wo", output_width),
        ("ci", input_channels_per_group),
        ("kh", kernel_height),
        ("kw", kernel_width),
    ]);
    let output_domain = constant_parallel_domain(&[
        ("n", n),
        ("g", groups),
        ("co", output_channels_per_group),
        ("ho", output_height),
        ("wo", output_width),
    ]);
    let global_output_channel =
        affine_expression(0, &[(1, output_channels_per_group), (2, 1)], action.id)?;
    let global_input_channel =
        affine_expression(0, &[(1, input_channels_per_group), (5, 1)], action.id)?;
    let input_row = affine_expression(
        negative_i64(padding_height, action.id)?,
        &[(3, stride_height), (6, dilation_height)],
        action.id,
    )?;
    let input_column = affine_expression(
        negative_i64(padding_width, action.id)?,
        &[(4, stride_width), (7, dilation_width)],
        action.id,
    )?;
    let (kind, guard, subset, reindexing, parallel_domain) = if value == action.call_args[0] {
        (
            AccessKind::Read,
            AccessGuard::ReindexInBounds,
            AccessSubset::ReindexImage,
            ReindexingMap {
                coordinates: vec![
                    AffineIndexExpr::dimension(0),
                    global_input_channel,
                    input_row,
                    input_column,
                ],
            },
            full_domain,
        )
    } else if value == action.call_args[1] {
        (
            AccessKind::Read,
            AccessGuard::Always,
            AccessSubset::Whole,
            ReindexingMap {
                coordinates: vec![
                    global_output_channel.clone(),
                    AffineIndexExpr::dimension(5),
                    AffineIndexExpr::dimension(6),
                    AffineIndexExpr::dimension(7),
                ],
            },
            full_domain,
        )
    } else if value == output_id {
        (
            AccessKind::Write,
            AccessGuard::Always,
            AccessSubset::Whole,
            ReindexingMap {
                coordinates: vec![
                    AffineIndexExpr::dimension(0),
                    global_output_channel,
                    AffineIndexExpr::dimension(3),
                    AffineIndexExpr::dimension(4),
                ],
            },
            output_domain,
        )
    } else {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "access is not a conv2d operand",
        ));
    };
    Ok(ExpectedAccess {
        kind,
        guard,
        subset,
        reindexing,
        multiplicity: 1,
        parallel_domain,
    })
}

fn expected_elementwise_access(
    execution: &ExecutionGraph,
    action: &Action,
    value: ExecValueId,
) -> Result<ExpectedAccess, DataflowError> {
    if action.callee != "relu" || action.call_args.len() != 1 || action.effects.len() != 1 {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "elementwise rule requires one input and one output",
        ));
    }
    let input = execution_value_shape(execution, action.call_args[0], action.id)?;
    let output_id = action.effects[0].1;
    let output = execution_value_shape(execution, output_id, action.id)?;
    if input != output {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "elementwise input and output shapes differ",
        ));
    }
    let dimensions = input
        .iter()
        .enumerate()
        .map(|(index, extent)| (format!("i{index}"), *extent))
        .collect::<Vec<_>>();
    let parallel_domain = ParametricParallelDomain {
        dimensions: dimensions
            .iter()
            .map(|(name, extent)| ParallelDimension {
                name: name.clone(),
                extent: ParallelExtent::Constant(*extent),
            })
            .collect(),
    };
    let coordinates = (0..input.len())
        .map(|index| {
            u32::try_from(index)
                .map(AffineIndexExpr::dimension)
                .map_err(|_| {
                    DataflowError::UnsupportedRegisteredGeometry(
                        action.id,
                        "elementwise rank exceeds u32",
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let kind = if value == action.call_args[0] {
        AccessKind::Read
    } else if value == output_id {
        AccessKind::Write
    } else {
        return Err(DataflowError::UnsupportedRegisteredGeometry(
            action.id,
            "access is not an elementwise operand",
        ));
    };
    Ok(ExpectedAccess {
        kind,
        guard: AccessGuard::Always,
        subset: AccessSubset::Whole,
        reindexing: ReindexingMap { coordinates },
        multiplicity: 1,
        parallel_domain,
    })
}

fn execution_value_shape(
    execution: &ExecutionGraph,
    value: ExecValueId,
    action: ActionId,
) -> Result<&[u64], DataflowError> {
    execution
        .exec_values
        .get(value.0 as usize)
        .filter(|candidate| candidate.id == value)
        .map(|candidate| candidate.signature.shape.as_slice())
        .ok_or(DataflowError::UnsupportedRegisteredGeometry(
            action,
            "unknown execution value",
        ))
}

fn rank_four(shape: &[u64], action: ActionId) -> Result<[u64; 4], DataflowError> {
    shape
        .try_into()
        .map_err(|_| DataflowError::UnsupportedRegisteredGeometry(action, "expected rank four"))
}

fn attr_pair(action: &Action, name: &str) -> Option<[u64; 2]> {
    let attribute = action
        .attrs
        .iter()
        .find(|attribute| attribute.name == name)?;
    let HirAttrValue::List(values) = &attribute.value else {
        return None;
    };
    let [left, right] = values.as_slice() else {
        return None;
    };
    Some([attr_number(left)?, attr_number(right)?])
}

fn required_attr_pair(action: &Action, name: &'static str) -> Result<[u64; 2], DataflowError> {
    attr_pair(action, name).ok_or(DataflowError::UnsupportedRegisteredGeometry(
        action.id,
        match name {
            "stride" => "missing integer stride pair",
            "padding" => "missing integer padding pair",
            "dilation" => "missing integer dilation pair",
            _ => "missing integer attribute pair",
        },
    ))
}

fn attr_scalar(action: &Action, name: &str) -> Option<u64> {
    action
        .attrs
        .iter()
        .find(|attribute| attribute.name == name)
        .and_then(|attribute| attr_number(&attribute.value))
}

fn attr_number(value: &HirAttrValue) -> Option<u64> {
    let HirAttrValue::Number(value) = value else {
        return None;
    };
    value.parse().ok()
}

fn constant_parallel_domain(dimensions: &[(&str, u64)]) -> ParametricParallelDomain {
    ParametricParallelDomain {
        dimensions: dimensions
            .iter()
            .map(|(name, extent)| ParallelDimension {
                name: (*name).to_owned(),
                extent: ParallelExtent::Constant(*extent),
            })
            .collect(),
    }
}

fn convolution_output_extent(
    input: u64,
    kernel: u64,
    stride: u64,
    padding: u64,
    dilation: u64,
    action: ActionId,
) -> Result<u64, DataflowError> {
    let effective_kernel = kernel
        .checked_sub(1)
        .and_then(|value| value.checked_mul(dilation))
        .and_then(|value| value.checked_add(1))
        .ok_or(DataflowError::UnsupportedRegisteredGeometry(
            action,
            "effective kernel extent overflow",
        ))?;
    let padded_input = padding
        .checked_mul(2)
        .and_then(|value| value.checked_add(input))
        .ok_or(DataflowError::UnsupportedRegisteredGeometry(
            action,
            "padded input extent overflow",
        ))?;
    let available = padded_input.checked_sub(effective_kernel).ok_or(
        DataflowError::UnsupportedRegisteredGeometry(
            action,
            "effective kernel exceeds padded input",
        ),
    )?;
    available
        .checked_div(stride)
        .and_then(|value| value.checked_add(1))
        .ok_or(DataflowError::UnsupportedRegisteredGeometry(
            action,
            "output extent overflow",
        ))
}

fn negative_i64(value: u64, action: ActionId) -> Result<i64, DataflowError> {
    i64::try_from(value).ok().and_then(i64::checked_neg).ok_or(
        DataflowError::UnsupportedRegisteredGeometry(
            action,
            "padding does not fit affine index arithmetic",
        ),
    )
}

fn affine_expression(
    constant: i64,
    terms: &[(u32, u64)],
    action: ActionId,
) -> Result<AffineIndexExpr, DataflowError> {
    let terms = terms
        .iter()
        .map(|(dimension, coefficient)| {
            i64::try_from(*coefficient)
                .map(|coefficient| AffineTerm {
                    dimension: *dimension,
                    coefficient,
                })
                .map_err(|_| {
                    DataflowError::UnsupportedRegisteredGeometry(
                        action,
                        "affine coefficient exceeds i64",
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(AffineIndexExpr { constant, terms })
}

fn push_baseline_access(
    accesses: &mut Vec<TypedAccessRelation>,
    action: ActionId,
    container: DataContainerId,
    kind: AccessKind,
    multiplicity: u64,
    declaration: &DataContainer,
    provenance: Span,
) -> Result<(), DataflowError> {
    let id = AccessRelationId(u32::try_from(accesses.len()).map_err(|_| {
        DataflowError::InvalidAccess(
            AccessRelationId(u32::MAX),
            "access identity space exceeds u32",
        )
    })?);
    let dimensions = declaration
        .shape
        .iter()
        .enumerate()
        .map(|(index, extent)| {
            Ok(ParallelDimension {
                name: format!("i{index}"),
                extent: ParallelExtent::Constant(*extent),
            })
        })
        .collect::<Result<Vec<_>, DataflowError>>()?;
    let coordinates = (0..declaration.shape.len())
        .map(|index| {
            u32::try_from(index)
                .map(AffineIndexExpr::dimension)
                .map_err(|_| DataflowError::InvalidAccess(id, "tensor rank exceeds u32"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    accesses.push(TypedAccessRelation {
        id,
        action,
        container,
        kind,
        geometry: AccessGeometry::ConservativeWholeContainer,
        guard: AccessGuard::Always,
        subset: AccessSubset::Whole,
        reindexing: ReindexingMap { coordinates },
        multiplicity,
        parallel_domain: ParametricParallelDomain { dimensions },
        provenance,
    });
    Ok(())
}

pub fn audit_dataflow_graph(
    graph: &DataflowGraph,
    execution: &ExecutionGraph,
    materialization: &MaterializationIr,
) -> Result<DataflowAudit, DataflowError> {
    if graph.execution != execution.id || materialization.execution != execution.id {
        return Err(DataflowError::ExecutionMismatch);
    }
    let execution_fingerprint = execution_graph_hash(execution);
    if graph.execution_fingerprint != execution_fingerprint {
        return Err(DataflowError::ExecutionFingerprintMismatch);
    }
    if graph.materialization_fingerprint
        != materialization_fingerprint(materialization, execution_fingerprint)
    {
        return Err(DataflowError::MaterializationFingerprintMismatch);
    }
    validate_actions(graph, execution)?;
    validate_containers(graph, execution, materialization)?;
    validate_accesses(graph, execution)?;
    validate_regions(graph, execution)?;
    if graph.primitive_precedence != execution.primitive_precedence {
        return Err(DataflowError::InvalidRegion(
            DataflowRegionId(0),
            "primitive precedence differs from the execution graph",
        ));
    }
    Ok(DataflowAudit {
        container_count: graph.containers.len(),
        access_count: graph.accesses.len(),
        region_count: graph.regions.len(),
        materialized_container_count: graph
            .containers
            .iter()
            .filter(|container| container.materialization.is_some())
            .count(),
        parametric_access_count: graph
            .accesses
            .iter()
            .filter(|access| {
                access
                    .parallel_domain
                    .dimensions
                    .iter()
                    .any(|dimension| matches!(dimension.extent, ParallelExtent::Parameter { .. }))
            })
            .count(),
        claims_physical_movement: false,
    })
}

fn validate_actions(
    graph: &DataflowGraph,
    execution: &ExecutionGraph,
) -> Result<(), DataflowError> {
    if graph.actions.len() != execution.actions.len() {
        return Err(DataflowError::InvalidRewriteGraph(
            "action-node count differs from execution",
        ));
    }
    for (index, (declared, source)) in graph.actions.iter().zip(&execution.actions).enumerate() {
        if usize::try_from(declared.id.0).ok() != Some(index)
            || declared.id != source.id
            || declared.name != source.name
        {
            return Err(DataflowError::InvalidRewriteGraph(
                "action nodes differ from execution identities",
            ));
        }
    }
    Ok(())
}

fn validate_containers(
    graph: &DataflowGraph,
    execution: &ExecutionGraph,
    materialization: &MaterializationIr,
) -> Result<(), DataflowError> {
    let mut names = BTreeSet::new();
    let mut bound_materializations = BTreeSet::new();
    for (index, container) in graph.containers.iter().enumerate() {
        if usize::try_from(container.id.0).ok() != Some(index) {
            return Err(DataflowError::InvalidDenseId("container", container.id.0));
        }
        if !names.insert(container.name.clone()) {
            return Err(DataflowError::DuplicateName(
                "container",
                container.name.clone(),
            ));
        }
        if container.shape.contains(&0) {
            return Err(DataflowError::InvalidContainer(
                container.id,
                "zero logical extent",
            ));
        }
        let value = execution
            .exec_values
            .get(container.execution_value.0 as usize)
            .filter(|value| value.id == container.execution_value)
            .ok_or(DataflowError::InvalidContainer(
                container.id,
                "unknown execution value",
            ))?;
        if value.name != container.name
            || value.signature.element != container.element
            || value.signature.shape != container.shape
        {
            return Err(DataflowError::InvalidContainer(
                container.id,
                "logical signature differs from the execution value",
            ));
        }
        if let Some(id) = container.materialization {
            if !bound_materializations.insert(id) {
                return Err(DataflowError::DuplicateMaterializationBinding(id));
            }
            let value = materialization.values.get(id.0 as usize).ok_or(
                DataflowError::InvalidContainer(container.id, "unknown materialization"),
            )?;
            if value.id != id || value.content != Some(container.execution_value) {
                return Err(DataflowError::InvalidContainer(
                    container.id,
                    "materialization content mismatch",
                ));
            }
        }
    }
    for value in &materialization.values {
        if value.content.is_some() && !bound_materializations.contains(&value.id) {
            return Err(DataflowError::InvalidContainer(
                DataContainerId(u32::MAX),
                "declared materialization is not connected to a container",
            ));
        }
    }
    Ok(())
}

fn validate_accesses(
    graph: &DataflowGraph,
    execution: &ExecutionGraph,
) -> Result<(), DataflowError> {
    let mut observed_reads = BTreeSet::new();
    let mut observed_writes = BTreeSet::new();
    for (index, access) in graph.accesses.iter().enumerate() {
        if usize::try_from(access.id.0).ok() != Some(index) {
            return Err(DataflowError::InvalidDenseId("access", access.id.0));
        }
        let action = execution
            .action(access.action)
            .ok_or(DataflowError::InvalidAccess(access.id, "unknown action"))?;
        let container = graph
            .containers
            .get(access.container.0 as usize)
            .filter(|container| container.id == access.container)
            .ok_or(DataflowError::InvalidAccess(access.id, "unknown container"))?;
        if access.multiplicity == 0 {
            return Err(DataflowError::InvalidAccess(access.id, "zero multiplicity"));
        }
        validate_domain(access)?;
        validate_subset(access, container)?;
        if access.reindexing.coordinates.len() != container.shape.len() {
            return Err(DataflowError::InvalidAccess(
                access.id,
                "reindexing rank mismatch",
            ));
        }
        for expression in &access.reindexing.coordinates {
            validate_affine_expression(access, expression)?;
        }
        validate_access_geometry(access, container.execution_value, action, execution)?;
        match &access.kind {
            AccessKind::Read => {
                if !action.call_args.contains(&container.execution_value) {
                    return Err(DataflowError::InvalidAccess(
                        access.id,
                        "read is absent from action arguments",
                    ));
                }
                observed_reads.insert((access.action, container.execution_value));
            }
            AccessKind::Write => {
                if !action
                    .effects
                    .iter()
                    .any(|(_, value)| *value == container.execution_value)
                {
                    return Err(DataflowError::InvalidAccess(
                        access.id,
                        "write is absent from action effects",
                    ));
                }
                observed_writes.insert((access.action, container.execution_value));
            }
            AccessKind::Update(rule) => {
                if rule.operator.is_empty()
                    || rule.identity.is_empty()
                    || rule.associative_proof == Digest::ZERO
                    || rule.commutative_proof == Some(Digest::ZERO)
                {
                    return Err(DataflowError::InvalidAccess(
                        access.id,
                        "incomplete update rule",
                    ));
                }
                if !action.call_args.contains(&container.execution_value)
                    || !action
                        .effects
                        .iter()
                        .any(|(_, value)| *value == container.execution_value)
                {
                    return Err(DataflowError::InvalidAccess(
                        access.id,
                        "update must be both read and written by the action",
                    ));
                }
                observed_reads.insert((access.action, container.execution_value));
                observed_writes.insert((access.action, container.execution_value));
            }
        }
    }
    for action in &execution.actions {
        for value in &action.call_args {
            if !observed_reads.contains(&(action.id, *value)) {
                return Err(DataflowError::MissingBoundaryAccess(
                    action.id, *value, "read",
                ));
            }
        }
        for (_, value) in &action.effects {
            if !observed_writes.contains(&(action.id, *value)) {
                return Err(DataflowError::MissingBoundaryAccess(
                    action.id, *value, "write",
                ));
            }
        }
    }
    Ok(())
}

fn validate_access_geometry(
    access: &TypedAccessRelation,
    value: ExecValueId,
    action: &Action,
    execution: &ExecutionGraph,
) -> Result<(), DataflowError> {
    match access.geometry {
        AccessGeometry::ConservativeWholeContainer => {
            if access.subset != AccessSubset::Whole || access.guard != AccessGuard::Always {
                return Err(DataflowError::InvalidAccess(
                    access.id,
                    "conservative geometry must remain unguarded whole-container",
                ));
            }
        }
        AccessGeometry::Declared {
            declaration,
            relation,
        } => {
            if declaration == Digest::ZERO || relation == Digest::ZERO {
                return Err(DataflowError::InvalidAccess(
                    access.id,
                    "declared geometry lacks a content identity",
                ));
            }
            if relation != declared_relation_fingerprint(access) {
                return Err(DataflowError::InvalidAccess(
                    access.id,
                    "declared relation no longer matches its content identity",
                ));
            }
        }
        AccessGeometry::Registered(rule) => {
            let expected = expected_registered_access(execution, action, value, rule)?;
            if access.kind != expected.kind
                || access.guard != expected.guard
                || access.subset != expected.subset
                || access.reindexing != expected.reindexing
                || access.multiplicity != expected.multiplicity
                || access.parallel_domain != expected.parallel_domain
            {
                return Err(DataflowError::InvalidAccess(
                    access.id,
                    "relation does not match its registered kernel geometry",
                ));
            }
        }
    }
    Ok(())
}

fn validate_domain(access: &TypedAccessRelation) -> Result<(), DataflowError> {
    let mut names = BTreeSet::new();
    for dimension in &access.parallel_domain.dimensions {
        if dimension.name.is_empty() || !names.insert(dimension.name.as_str()) {
            return Err(DataflowError::InvalidAccess(
                access.id,
                "parallel dimensions must have distinct non-empty names",
            ));
        }
        match &dimension.extent {
            ParallelExtent::Constant(0) => {
                return Err(DataflowError::InvalidAccess(
                    access.id,
                    "zero parallel extent",
                ));
            }
            ParallelExtent::Parameter {
                name,
                positivity_proof,
            } if name.is_empty() || *positivity_proof == Digest::ZERO => {
                return Err(DataflowError::InvalidAccess(
                    access.id,
                    "parametric extent lacks a positivity proof",
                ));
            }
            ParallelExtent::Constant(_) | ParallelExtent::Parameter { .. } => {}
        }
    }
    Ok(())
}

fn validate_subset(
    access: &TypedAccessRelation,
    container: &DataContainer,
) -> Result<(), DataflowError> {
    let AccessSubset::Rectilinear { ranges, bounds } = &access.subset else {
        return Ok(());
    };
    if ranges.len() != container.shape.len() {
        return Err(DataflowError::InvalidAccess(
            access.id,
            "subset rank mismatch",
        ));
    }
    for range in ranges {
        if range.step == 0 {
            return Err(DataflowError::InvalidAccess(access.id, "zero subset step"));
        }
        validate_affine_expression(access, &range.start)?;
        validate_affine_expression(access, &range.end_exclusive)?;
    }
    match bounds {
        BoundsEvidence::ProofArtifact(proof) if *proof == Digest::ZERO => Err(
            DataflowError::InvalidAccess(access.id, "missing subset bounds proof"),
        ),
        BoundsEvidence::CheckedConstant => {
            for (range, extent) in ranges.iter().zip(&container.shape) {
                if !range.start.terms.is_empty() || !range.end_exclusive.terms.is_empty() {
                    return Err(DataflowError::InvalidAccess(
                        access.id,
                        "symbolic range cannot use constant bounds evidence",
                    ));
                }
                let start = u64::try_from(range.start.constant).map_err(|_| {
                    DataflowError::InvalidAccess(access.id, "negative constant subset bound")
                })?;
                let end = u64::try_from(range.end_exclusive.constant).map_err(|_| {
                    DataflowError::InvalidAccess(access.id, "negative constant subset bound")
                })?;
                if start > end || end > *extent {
                    return Err(DataflowError::InvalidAccess(
                        access.id,
                        "constant subset is out of bounds",
                    ));
                }
            }
            Ok(())
        }
        BoundsEvidence::ProofArtifact(_) => Ok(()),
    }
}

fn validate_affine_expression(
    access: &TypedAccessRelation,
    expression: &AffineIndexExpr,
) -> Result<(), DataflowError> {
    let mut previous = None;
    for term in &expression.terms {
        if term.coefficient == 0
            || term.dimension as usize >= access.parallel_domain.dimensions.len()
            || previous.is_some_and(|value| value >= term.dimension)
        {
            return Err(DataflowError::InvalidAccess(
                access.id,
                "affine terms must be nonzero, ordered, unique, and in-domain",
            ));
        }
        previous = Some(term.dimension);
    }
    Ok(())
}

fn validate_regions(
    graph: &DataflowGraph,
    execution: &ExecutionGraph,
) -> Result<(), DataflowError> {
    if graph.regions.is_empty() {
        return Err(DataflowError::InvalidRegion(
            DataflowRegionId(0),
            "missing root region",
        ));
    }
    let mut names = BTreeSet::new();
    let mut covered = BTreeSet::new();
    for (index, region) in graph.regions.iter().enumerate() {
        if usize::try_from(region.id.0).ok() != Some(index) {
            return Err(DataflowError::InvalidDenseId("region", region.id.0));
        }
        if !names.insert(region.name.as_str()) {
            return Err(DataflowError::DuplicateName("region", region.name.clone()));
        }
        if index == 0 && region.parent.is_some() {
            return Err(DataflowError::InvalidRegion(
                region.id,
                "root region has a parent",
            ));
        }
        if let Some(parent) = region.parent {
            if parent.0 >= region.id.0 {
                return Err(DataflowError::InvalidRegion(
                    region.id,
                    "parent must precede child",
                ));
            }
        }
        for action in &region.actions {
            if execution.action(*action).is_none() {
                return Err(DataflowError::InvalidRegion(
                    region.id,
                    "region contains an unknown action",
                ));
            }
            covered.insert(*action);
        }
    }
    if execution
        .actions
        .iter()
        .any(|action| !covered.contains(&action.id))
    {
        return Err(DataflowError::InvalidRegion(
            DataflowRegionId(0),
            "regions do not cover every action",
        ));
    }
    Ok(())
}

#[must_use]
pub fn dataflow_graph_fingerprint(graph: &DataflowGraph) -> Digest {
    sha256(dataflow_identity_json(graph).to_string().as_bytes())
}

fn declared_relation_fingerprint(access: &TypedAccessRelation) -> Digest {
    let identity = json!({
        "action": access.action.0,
        "container": access.container.0,
        "kind": access_kind_json(&access.kind),
        "guard": access_guard_json(access.guard),
        "subset": subset_json(&access.subset),
        "reindexing": access.reindexing.coordinates.iter().map(affine_json).collect::<Vec<_>>(),
        "multiplicity": access.multiplicity,
        "parallel_domain": access.parallel_domain.dimensions.iter().map(|dimension| json!({
            "name": dimension.name,
            "extent": match &dimension.extent {
                ParallelExtent::Constant(value) => json!({"kind": "constant", "value": value}),
                ParallelExtent::Parameter { name, positivity_proof } => json!({
                    "kind": "parameter",
                    "name": name,
                    "positivity_proof": positivity_proof.to_hex(),
                }),
            }
        })).collect::<Vec<_>>(),
    });
    sha256(identity.to_string().as_bytes())
}

/// Builds a canonical graph in which access relations are first-class nodes.
/// Read paths are `store -> access -> action`; write paths are
/// `action -> access -> store`. Update relations contain both paths.
pub fn project_rewrite_graph(graph: &DataflowGraph) -> Result<DataflowRewriteGraph, DataflowError> {
    let mut actions = BTreeSet::new();
    let mut nodes = Vec::new();
    for (index, action) in graph.actions.iter().enumerate() {
        if usize::try_from(action.id.0).ok() != Some(index) || !actions.insert(action.id) {
            return Err(DataflowError::InvalidRewriteGraph(
                "action-node identities must be dense and unique",
            ));
        }
        nodes.push(RewriteNode {
            id: RewriteNodeId::Action(action.id),
            kind: RewriteNodeKind::Action,
            label: action.name.clone(),
        });
    }
    if graph
        .regions
        .iter()
        .flat_map(|region| &region.actions)
        .any(|action| !actions.contains(action))
    {
        return Err(DataflowError::InvalidRewriteGraph(
            "region references an unknown action node",
        ));
    }
    if graph
        .primitive_precedence
        .iter()
        .any(|(before, after)| !actions.contains(before) || !actions.contains(after))
    {
        return Err(DataflowError::InvalidRewriteGraph(
            "precedence references an unknown action node",
        ));
    }
    for (index, container) in graph.containers.iter().enumerate() {
        if usize::try_from(container.id.0).ok() != Some(index) {
            return Err(DataflowError::InvalidRewriteGraph(
                "logical-store identities must be dense",
            ));
        }
        nodes.push(RewriteNode {
            id: RewriteNodeId::LogicalStore(container.id),
            kind: RewriteNodeKind::LogicalStore,
            label: container.name.clone(),
        });
    }
    for (index, access) in graph.accesses.iter().enumerate() {
        if usize::try_from(access.id.0).ok() != Some(index) {
            return Err(DataflowError::InvalidRewriteGraph(
                "access-node identities must be dense",
            ));
        }
        if !actions.contains(&access.action) {
            return Err(DataflowError::InvalidRewriteGraph(
                "access node references an unknown action",
            ));
        }
        if graph
            .containers
            .get(access.container.0 as usize)
            .is_none_or(|container| container.id != access.container)
        {
            return Err(DataflowError::InvalidRewriteGraph(
                "access node references an unknown logical store",
            ));
        }
        let (kind, label) = match &access.kind {
            AccessKind::Read => (RewriteNodeKind::ReadAccess, "read"),
            AccessKind::Write => (RewriteNodeKind::WriteAccess, "write"),
            AccessKind::Update(_) => (RewriteNodeKind::UpdateAccess, "update"),
        };
        nodes.push(RewriteNode {
            id: RewriteNodeId::Access(access.id),
            kind,
            label: format!("{label} {}", access.id.0),
        });
    }

    let mut arcs = Vec::new();
    for access in &graph.accesses {
        let action = RewriteNodeId::Action(access.action);
        let store = RewriteNodeId::LogicalStore(access.container);
        let relation = RewriteNodeId::Access(access.id);
        if matches!(access.kind, AccessKind::Read | AccessKind::Update(_)) {
            arcs.push(RewriteArc {
                from: store,
                to: relation,
                kind: RewriteArcKind::StoreToRead,
            });
            arcs.push(RewriteArc {
                from: relation,
                to: action,
                kind: RewriteArcKind::ReadToAction,
            });
        }
        if matches!(access.kind, AccessKind::Write | AccessKind::Update(_)) {
            arcs.push(RewriteArc {
                from: action,
                to: relation,
                kind: RewriteArcKind::ActionToWrite,
            });
            arcs.push(RewriteArc {
                from: relation,
                to: store,
                kind: RewriteArcKind::WriteToStore,
            });
        }
    }
    for (before, after) in &graph.primitive_precedence {
        arcs.push(RewriteArc {
            from: RewriteNodeId::Action(*before),
            to: RewriteNodeId::Action(*after),
            kind: RewriteArcKind::PrimitivePrecedence,
        });
    }
    Ok(DataflowRewriteGraph {
        schema: REWRITE_GRAPH_SCHEMA,
        source_fingerprint: dataflow_graph_fingerprint(graph),
        nodes,
        arcs,
    })
}

/// Rebuilds the canonical projection and rejects any stale or structurally
/// modified adapter. This validates adapter integrity, not strategy legality.
pub fn audit_rewrite_graph(
    rewrite: &DataflowRewriteGraph,
    source: &DataflowGraph,
) -> Result<(), DataflowError> {
    if rewrite.schema != REWRITE_GRAPH_SCHEMA {
        return Err(DataflowError::InvalidRewriteGraph("schema mismatch"));
    }
    if rewrite.source_fingerprint != dataflow_graph_fingerprint(source) {
        return Err(DataflowError::InvalidRewriteGraph(
            "stale source fingerprint",
        ));
    }
    if *rewrite != project_rewrite_graph(source)? {
        return Err(DataflowError::InvalidRewriteGraph(
            "projection differs from the canonical logical graph",
        ));
    }
    Ok(())
}

pub fn dump_dataflow_graph(
    graph: &DataflowGraph,
    format: DataflowDumpFormat,
) -> Result<String, DataflowError> {
    match format {
        DataflowDumpFormat::Text => Ok(format!(
            "DATAFLOW {}\nschema: {}\nfingerprint: {}\n{}",
            graph.name,
            DATAFLOW_SCHEMA,
            dataflow_graph_fingerprint(graph),
            dataflow_text_body(graph)
        )),
        DataflowDumpFormat::Json => serde_json::to_string_pretty(&dataflow_json(graph))
            .map_err(|error| DataflowError::Json(error.to_string())),
        DataflowDumpFormat::Dot => dataflow_dot(graph),
    }
}

fn dataflow_dot(graph: &DataflowGraph) -> Result<String, DataflowError> {
    let rewrite = project_rewrite_graph(graph)?;
    let mut output = String::new();
    let _ = writeln!(output, "digraph \"{}\" {{", dot_escape(&graph.name));
    let _ = writeln!(output, "  graph [rankdir=LR];");
    let _ = writeln!(output, "  // schema: {}", rewrite.schema);
    let _ = writeln!(
        output,
        "  // source_fingerprint: {}",
        rewrite.source_fingerprint
    );
    for node in &rewrite.nodes {
        let (shape, color) = match node.kind {
            RewriteNodeKind::Action => ("box", "lightskyblue"),
            RewriteNodeKind::LogicalStore => ("cylinder", "palegreen"),
            RewriteNodeKind::ReadAccess => ("diamond", "khaki"),
            RewriteNodeKind::WriteAccess => ("diamond", "lightsalmon"),
            RewriteNodeKind::UpdateAccess => ("diamond", "plum"),
        };
        let _ = writeln!(
            output,
            "  {} [label=\"{}\", shape={}, style=filled, fillcolor={}];",
            dot_node_id(node.id),
            dot_escape(&node.label),
            shape,
            color
        );
    }
    for arc in &rewrite.arcs {
        let (label, style) = match arc.kind {
            RewriteArcKind::StoreToRead => ("read", "solid"),
            RewriteArcKind::ReadToAction | RewriteArcKind::WriteToStore => ("", "solid"),
            RewriteArcKind::ActionToWrite => ("write", "solid"),
            RewriteArcKind::PrimitivePrecedence => ("precedence", "dashed"),
        };
        let _ = writeln!(
            output,
            "  {} -> {} [label=\"{}\", style={}];",
            dot_node_id(arc.from),
            dot_node_id(arc.to),
            label,
            style
        );
    }
    output.push_str("}\n");
    Ok(output)
}

fn dot_node_id(id: RewriteNodeId) -> String {
    match id {
        RewriteNodeId::Action(id) => format!("action_{}", id.0),
        RewriteNodeId::LogicalStore(id) => format!("store_{}", id.0),
        RewriteNodeId::Access(id) => format!("access_{}", id.0),
    }
}

fn dot_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn dataflow_text_body(graph: &DataflowGraph) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "execution: {}", graph.execution.0);
    let _ = writeln!(
        output,
        "execution_fingerprint: {}",
        graph.execution_fingerprint
    );
    let _ = writeln!(
        output,
        "materialization_fingerprint: {}",
        graph.materialization_fingerprint
    );
    let _ = writeln!(output, "physical_movement: open/not-modeled");
    for action in &graph.actions {
        let _ = writeln!(output, "action {} {}", action.id.0, action.name);
    }
    for container in &graph.containers {
        let _ = writeln!(
            output,
            "container {} {} {:?} {}{:?} exec={} materialization={}",
            container.id.0,
            container.name,
            container.role,
            container.element,
            container.shape,
            container.execution_value.0,
            container
                .materialization
                .map_or_else(|| "none".to_owned(), |id| id.0.to_string())
        );
    }
    for access in &graph.accesses {
        let _ = writeln!(
            output,
            "access {} action={} container={} kind={:?} geometry={:?} guard={:?} subset={:?} reindex={:?} multiplicity={} domain={:?}",
            access.id.0,
            access.action.0,
            access.container.0,
            access.kind,
            access.geometry,
            access.guard,
            access.subset,
            access.reindexing,
            access.multiplicity,
            access.parallel_domain
        );
    }
    for region in &graph.regions {
        let actions = region
            .actions
            .iter()
            .map(|action| action.0.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let _ = writeln!(
            output,
            "region {} {} parent={} actions=[{}]",
            region.id.0,
            region.name,
            region
                .parent
                .map_or_else(|| "none".to_owned(), |id| id.0.to_string()),
            actions
        );
    }
    for (before, after) in &graph.primitive_precedence {
        let _ = writeln!(output, "precedence {} < {}", before.0, after.0);
    }
    output
}

fn dataflow_json(graph: &DataflowGraph) -> Value {
    json!({
        "schema": DATAFLOW_SCHEMA,
        "fingerprint": dataflow_graph_fingerprint(graph).to_hex(),
        "name": graph.name,
        "execution": graph.execution.0,
        "execution_fingerprint": graph.execution_fingerprint.to_hex(),
        "materialization_fingerprint": graph.materialization_fingerprint.to_hex(),
        "actions": graph.actions.iter().map(|action| json!({
            "id": action.id.0,
            "name": action.name,
            "provenance": span_json(action.provenance),
        })).collect::<Vec<_>>(),
        "containers": graph.containers.iter().map(container_json).collect::<Vec<_>>(),
        "accesses": graph.accesses.iter().map(access_json).collect::<Vec<_>>(),
        "regions": graph.regions.iter().map(|region| json!({
            "id": region.id.0,
            "name": region.name,
            "parent": region.parent.map(|id| id.0),
            "actions": region.actions.iter().map(|id| id.0).collect::<Vec<_>>(),
            "provenance": span_json(region.provenance),
        })).collect::<Vec<_>>(),
        "primitive_precedence": graph.primitive_precedence.iter().map(|(before, after)| {
            json!([before.0, after.0])
        }).collect::<Vec<_>>(),
        "claims": {
            "logical_access": "constructed",
            "physical_movement": "open/not-modeled",
            "machine_binding": "open/not-modeled"
        }
    })
}

fn dataflow_identity_json(graph: &DataflowGraph) -> Value {
    json!({
        "schema": DATAFLOW_SCHEMA,
        "execution_fingerprint": graph.execution_fingerprint.to_hex(),
        "materialization_fingerprint": graph.materialization_fingerprint.to_hex(),
        "actions": graph.actions.iter().map(|action| json!({
            "id": action.id.0,
        })).collect::<Vec<_>>(),
        "containers": graph.containers.iter().map(|container| json!({
            "id": container.id.0,
            "element": container.element,
            "shape": container.shape,
            "role": format!("{:?}", container.role).to_lowercase(),
            "execution_value": container.execution_value.0,
            "materialization": container.materialization.map(|id| id.0),
        })).collect::<Vec<_>>(),
        "accesses": graph.accesses.iter().map(|access| json!({
            "id": access.id.0,
            "action": access.action.0,
            "container": access.container.0,
            "kind": access_kind_json(&access.kind),
            "geometry": access_geometry_json(access.geometry),
            "guard": access_guard_json(access.guard),
            "subset": subset_json(&access.subset),
            "reindexing": access.reindexing.coordinates.iter().map(affine_json).collect::<Vec<_>>(),
            "multiplicity": access.multiplicity,
            "parallel_domain": access.parallel_domain.dimensions.iter().map(|dimension| json!({
                "name": dimension.name,
                "extent": match &dimension.extent {
                    ParallelExtent::Constant(value) => {
                        json!({"kind": "constant", "value": value})
                    }
                    ParallelExtent::Parameter { name, positivity_proof } => json!({
                        "kind": "parameter",
                        "name": name,
                        "positivity_proof": positivity_proof.to_hex(),
                    }),
                }
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "regions": graph.regions.iter().map(|region| json!({
            "id": region.id.0,
            "parent": region.parent.map(|id| id.0),
            "actions": region.actions.iter().map(|id| id.0).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "primitive_precedence": graph.primitive_precedence.iter().map(|(before, after)| {
            json!([before.0, after.0])
        }).collect::<Vec<_>>(),
    })
}

fn container_json(container: &DataContainer) -> Value {
    json!({
        "id": container.id.0,
        "name": container.name,
        "element": container.element,
        "shape": container.shape,
        "role": format!("{:?}", container.role).to_lowercase(),
        "execution_value": container.execution_value.0,
        "materialization": container.materialization.map(|id| id.0),
        "provenance": span_json(container.provenance),
    })
}

fn access_json(access: &TypedAccessRelation) -> Value {
    json!({
        "id": access.id.0,
        "action": access.action.0,
        "container": access.container.0,
        "kind": access_kind_json(&access.kind),
        "geometry": access_geometry_json(access.geometry),
        "guard": access_guard_json(access.guard),
        "subset": subset_json(&access.subset),
        "reindexing": access.reindexing.coordinates.iter().map(affine_json).collect::<Vec<_>>(),
        "multiplicity": access.multiplicity,
        "parallel_domain": access.parallel_domain.dimensions.iter().map(|dimension| json!({
            "name": dimension.name,
            "extent": match &dimension.extent {
                ParallelExtent::Constant(value) => json!({"kind": "constant", "value": value}),
                ParallelExtent::Parameter { name, positivity_proof } => json!({
                    "kind": "parameter",
                    "name": name,
                    "positivity_proof": positivity_proof.to_hex(),
                }),
            }
        })).collect::<Vec<_>>(),
        "provenance": span_json(access.provenance),
    })
}

fn access_kind_json(kind: &AccessKind) -> Value {
    match kind {
        AccessKind::Read => json!({"kind": "read"}),
        AccessKind::Write => json!({"kind": "write"}),
        AccessKind::Update(rule) => json!({
            "kind": "update",
            "operator": rule.operator,
            "identity": rule.identity,
            "associative_proof": rule.associative_proof.to_hex(),
            "commutative_proof": rule.commutative_proof.map(Digest::to_hex),
        }),
    }
}

fn access_geometry_json(geometry: AccessGeometry) -> Value {
    match geometry {
        AccessGeometry::ConservativeWholeContainer => {
            json!({"kind": "conservative_whole_container"})
        }
        AccessGeometry::Declared {
            declaration,
            relation,
        } => json!({
            "kind": "declared",
            "declaration": declaration.to_hex(),
            "relation": relation.to_hex(),
        }),
        AccessGeometry::Registered(rule) => json!({
            "kind": "registered",
            "rule": match rule {
                RegisteredKernelGeometry::NchwConv2d => "nchw_conv2d",
                RegisteredKernelGeometry::NchwConv2dRelu => "nchw_conv2d_relu",
                RegisteredKernelGeometry::ElementwiseIdentity => "elementwise_identity",
            }
        }),
    }
}

fn access_guard_json(guard: AccessGuard) -> Value {
    json!(match guard {
        AccessGuard::Always => "always",
        AccessGuard::ReindexInBounds => "reindex_in_bounds",
    })
}

fn subset_json(subset: &AccessSubset) -> Value {
    match subset {
        AccessSubset::Whole => json!({"kind": "whole"}),
        AccessSubset::ReindexImage => json!({"kind": "reindex_image"}),
        AccessSubset::Rectilinear { ranges, bounds } => json!({
            "kind": "rectilinear",
            "ranges": ranges.iter().map(|range| json!({
                "start": affine_json(&range.start),
                "end_exclusive": affine_json(&range.end_exclusive),
                "step": range.step,
            })).collect::<Vec<_>>(),
            "bounds": match bounds {
                BoundsEvidence::CheckedConstant => json!({"kind": "checked_constant"}),
                BoundsEvidence::ProofArtifact(proof) => {
                    json!({"kind": "proof_artifact", "digest": proof.to_hex()})
                }
            },
        }),
    }
}

fn affine_json(expression: &AffineIndexExpr) -> Value {
    json!({
        "constant": expression.constant,
        "terms": expression.terms.iter().map(|term| json!({
            "dimension": term.dimension,
            "coefficient": term.coefficient,
        })).collect::<Vec<_>>(),
    })
}

fn span_json(span: Span) -> Value {
    json!({"source": span.source.0, "start": span.start, "end": span.end})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_cnn() -> (ExecutionGraph, MaterializationIr) {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "tiny_cnn_activations")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        (execution, materialization)
    }

    fn set_pair_attribute(action: &mut Action, name: &str, values: [u64; 2]) {
        action
            .attrs
            .iter_mut()
            .find(|attribute| attribute.name == name)
            .unwrap()
            .value = HirAttrValue::List(
            values
                .into_iter()
                .map(|value| HirAttrValue::Number(value.to_string()))
                .collect(),
        );
    }

    fn set_scalar_attribute(action: &mut Action, name: &str, value: u64) {
        action
            .attrs
            .iter_mut()
            .find(|attribute| attribute.name == name)
            .unwrap()
            .value = HirAttrValue::Number(value.to_string());
    }

    #[test]
    fn tiny_cnn_baseline_connects_actions_containers_and_materializations() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        let audit = audit_dataflow_graph(&graph, &execution, &materialization).unwrap();
        assert_eq!(audit.container_count, 6);
        assert_eq!(audit.access_count, 8);
        assert_eq!(audit.region_count, 1);
        assert_eq!(audit.materialized_container_count, 3);
        assert_eq!(graph.primitive_precedence.len(), 2);
        assert!(!audit.claims_physical_movement);
    }

    #[test]
    fn declared_geometry_refines_only_named_access_and_is_reauditable() {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "tiny_cnn_activations")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap();
        let materialization = MaterializationIr::from_hir(plan, execution).unwrap();
        let declaration = &hir.dataflows[0];
        let mut graph = lower_declared_geometry(execution, &materialization, declaration).unwrap();

        assert!(matches!(
            graph.accesses[0].geometry,
            AccessGeometry::Declared { .. }
        ));
        assert_eq!(graph.accesses[0].subset, AccessSubset::ReindexImage);
        assert!(graph.accesses[1..]
            .iter()
            .all(|access| { access.geometry == AccessGeometry::ConservativeWholeContainer }));

        graph.accesses[0].reindexing.coordinates[2].terms[0].coefficient = 2;
        assert!(matches!(
            audit_dataflow_graph(&graph, execution, &materialization),
            Err(DataflowError::InvalidAccess(_, _))
        ));
    }

    #[test]
    fn baseline_accesses_are_whole_container_not_inferred_kernel_traffic() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        assert!(graph
            .accesses
            .iter()
            .all(|access| access.subset == AccessSubset::Whole));
        assert!(graph
            .accesses
            .iter()
            .all(|access| { access.geometry == AccessGeometry::ConservativeWholeContainer }));
        assert_eq!(
            graph
                .accesses
                .iter()
                .filter(|access| access.kind == AccessKind::Read)
                .count(),
            5
        );
    }

    #[test]
    fn dumps_are_deterministic_and_json_is_versioned() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        let first = dump_dataflow_graph(&graph, DataflowDumpFormat::Text).unwrap();
        let second = dump_dataflow_graph(&graph, DataflowDumpFormat::Text).unwrap();
        assert_eq!(first, second);
        assert!(first.contains("physical_movement: open/not-modeled"));
        let json = dump_dataflow_graph(&graph, DataflowDumpFormat::Json).unwrap();
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["schema"], DATAFLOW_SCHEMA);
        assert_eq!(value["containers"].as_array().unwrap().len(), 6);
        assert_eq!(value["claims"]["physical_movement"], "open/not-modeled");
    }

    #[test]
    fn rewrite_projection_makes_stores_accesses_and_actions_explicit() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        let rewrite = project_rewrite_graph(&graph).unwrap();
        assert_eq!(rewrite.schema, REWRITE_GRAPH_SCHEMA);
        assert_eq!(rewrite.nodes.len(), 17);
        assert_eq!(rewrite.arcs.len(), 18);
        assert!(rewrite.arcs.contains(&RewriteArc {
            from: RewriteNodeId::LogicalStore(DataContainerId(0)),
            to: RewriteNodeId::Access(AccessRelationId(0)),
            kind: RewriteArcKind::StoreToRead,
        }));
        assert!(rewrite.arcs.contains(&RewriteArc {
            from: RewriteNodeId::Action(ActionId(0)),
            to: RewriteNodeId::Access(AccessRelationId(2)),
            kind: RewriteArcKind::ActionToWrite,
        }));
        audit_rewrite_graph(&rewrite, &graph).unwrap();

        let mut stale = rewrite;
        stale.nodes[0].label.push_str(" changed");
        assert!(matches!(
            audit_rewrite_graph(&stale, &graph),
            Err(DataflowError::InvalidRewriteGraph(_))
        ));
    }

    #[test]
    fn dot_adapter_is_deterministic_and_preserves_logical_boundary() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        let first = dump_dataflow_graph(&graph, DataflowDumpFormat::Dot).unwrap();
        let second = dump_dataflow_graph(&graph, DataflowDumpFormat::Dot).unwrap();
        assert_eq!(first, second);
        assert!(first.contains("schema: ritl.dataflow.rewrite/1"));
        assert!(first.contains("store_0 -> access_0"));
        assert!(first.contains("access_0 -> action_0"));
        assert!(first.contains("action_0 -> access_2"));
        assert!(first.contains("access_2 -> store_3"));
        assert!(!first.contains("physical_address"));
        assert!(!first.contains("bandwidth"));
    }

    #[test]
    fn fingerprint_covers_structure_but_excludes_source_positions() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        let expected = dataflow_graph_fingerprint(&graph);
        let mut moved_source = graph.clone();
        moved_source.containers[0].provenance = Span::new(99, 100);
        moved_source.accesses[0].provenance = Span::new(101, 102);
        assert_eq!(dataflow_graph_fingerprint(&moved_source), expected);
        let mut changed_structure = graph;
        changed_structure.accesses[0].multiplicity = 2;
        assert_ne!(dataflow_graph_fingerprint(&changed_structure), expected);
    }

    #[test]
    fn stale_execution_identity_is_rejected() {
        let (execution, materialization) = tiny_cnn();
        let mut graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        graph.execution_fingerprint = Digest::ZERO;
        assert_eq!(
            audit_dataflow_graph(&graph, &execution, &materialization),
            Err(DataflowError::ExecutionFingerprintMismatch)
        );
    }

    #[test]
    fn symbolic_subset_requires_positive_extent_and_bounds_proofs() {
        let (execution, materialization) = tiny_cnn();
        let mut graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        let access = &mut graph.accesses[0];
        access.parallel_domain.dimensions[0].extent = ParallelExtent::Parameter {
            name: "N".to_owned(),
            positivity_proof: Digest::ZERO,
        };
        assert!(matches!(
            audit_dataflow_graph(&graph, &execution, &materialization),
            Err(DataflowError::InvalidAccess(_, _))
        ));
    }

    #[test]
    fn materialization_cannot_be_silently_disconnected() {
        let (execution, materialization) = tiny_cnn();
        let mut graph = lower_whole_container_baseline(&execution, &materialization).unwrap();
        graph.containers[3].materialization = None;
        assert!(matches!(
            audit_dataflow_graph(&graph, &execution, &materialization),
            Err(DataflowError::InvalidContainer(_, _))
        ));
    }

    #[test]
    fn registered_cnn_geometry_exposes_conv_fibres_and_elementwise_identity() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        assert!(graph
            .accesses
            .iter()
            .all(|access| matches!(access.geometry, AccessGeometry::Registered(_))));
        let image_read = &graph.accesses[0];
        assert_eq!(
            image_read.geometry,
            AccessGeometry::Registered(RegisteredKernelGeometry::NchwConv2d)
        );
        assert_eq!(image_read.guard, AccessGuard::ReindexInBounds);
        assert_eq!(image_read.subset, AccessSubset::ReindexImage);
        assert_eq!(image_read.parallel_domain.dimensions.len(), 8);
        assert_eq!(
            image_read.reindexing.coordinates[2],
            affine_expression(0, &[(3, 1), (6, 1)], ActionId(0)).unwrap()
        );
        assert_eq!(
            image_read.reindexing.coordinates[3],
            affine_expression(0, &[(4, 1), (7, 1)], ActionId(0)).unwrap()
        );
        assert_eq!(
            graph.accesses[3].geometry,
            AccessGeometry::Registered(RegisteredKernelGeometry::ElementwiseIdentity)
        );
    }

    #[test]
    fn registered_geometry_is_rederived_during_audit() {
        let (execution, materialization) = tiny_cnn();
        let mut graph = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        graph.accesses[0].reindexing.coordinates[2].terms[0].coefficient = 2;
        assert!(matches!(
            audit_dataflow_graph(&graph, &execution, &materialization),
            Err(DataflowError::InvalidAccess(_, _))
        ));
    }

    #[test]
    fn grouped_strided_dilated_padded_convolution_has_guarded_affine_fibres() {
        let (mut execution, _) = tiny_cnn();
        execution.exec_values[0].signature.shape = vec![1, 4, 7, 7];
        execution.exec_values[1].signature.shape = vec![6, 2, 3, 3];
        execution.exec_values[3].signature.shape = vec![1, 6, 3, 3];
        {
            let action = &mut execution.actions[0];
            set_pair_attribute(action, "stride", [2, 2]);
            set_pair_attribute(action, "padding", [1, 1]);
            set_pair_attribute(action, "dilation", [2, 2]);
            set_scalar_attribute(action, "groups", 2);
        }

        let action = &execution.actions[0];
        let input = expected_nchw_conv2d_access(&execution, action, ExecValueId(0)).unwrap();
        assert_eq!(input.guard, AccessGuard::ReindexInBounds);
        assert_eq!(input.subset, AccessSubset::ReindexImage);
        assert_eq!(
            input
                .parallel_domain
                .dimensions
                .iter()
                .map(|dimension| match dimension.extent {
                    ParallelExtent::Constant(value) => value,
                    ParallelExtent::Parameter { .. } => 0,
                })
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 3, 3, 2, 3, 3]
        );
        assert_eq!(
            input.reindexing.coordinates[1],
            affine_expression(0, &[(1, 2), (5, 1)], action.id).unwrap()
        );
        assert_eq!(
            input.reindexing.coordinates[2],
            affine_expression(-1, &[(3, 2), (6, 2)], action.id).unwrap()
        );
        assert_eq!(
            input.reindexing.coordinates[3],
            affine_expression(-1, &[(4, 2), (7, 2)], action.id).unwrap()
        );
        let weights = expected_nchw_conv2d_access(&execution, action, ExecValueId(1)).unwrap();
        assert_eq!(weights.guard, AccessGuard::Always);
        assert_eq!(
            weights.reindexing.coordinates[0],
            affine_expression(0, &[(1, 3), (2, 1)], action.id).unwrap()
        );
    }

    #[test]
    fn inconsistent_convolution_geometry_is_not_approximated() {
        let (mut execution, materialization) = tiny_cnn();
        let stride = execution.actions[0]
            .attrs
            .iter_mut()
            .find(|attribute| attribute.name == "stride")
            .unwrap();
        stride.value = HirAttrValue::List(vec![
            HirAttrValue::Number("2".to_owned()),
            HirAttrValue::Number("1".to_owned()),
        ]);
        assert!(matches!(
            lower_registered_kernel_geometry(&execution, &materialization),
            Err(DataflowError::UnsupportedRegisteredGeometry(_, _))
        ));
    }

    #[test]
    fn registered_geometry_is_structured_in_json() {
        let (execution, materialization) = tiny_cnn();
        let graph = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let dump = dump_dataflow_graph(&graph, DataflowDumpFormat::Json).unwrap();
        let value: Value = serde_json::from_str(&dump).unwrap();
        assert_eq!(value["accesses"][0]["geometry"]["kind"], "registered");
        assert_eq!(value["accesses"][0]["geometry"]["rule"], "nchw_conv2d");
        assert_eq!(
            value["accesses"][0]["reindexing"][2]["terms"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
}
