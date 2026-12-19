use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataContainerId, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::{materialization_fingerprint, MaterializationIr};

use crate::{
    audit_applied_layout_candidate, audit_rewrite_transaction, AppliedLayoutCandidate,
    AppliedLayoutError, RebuildComponent, RewriteObligation, RewriteOperation, RewriteTransaction,
    RewriteTransactionError,
};

pub const APPLIED_PLACEMENT_SCHEMA: &str = "ritl.placement.candidate/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhysicalStorePlacement {
    pub store_id: u32,
    pub store_name: String,
    pub capacity_bytes: u64,
    pub container: DataContainerId,
    pub offset_bytes: u64,
    pub footprint_bytes: u64,
    pub alignment_bytes: u64,
    pub end_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedPlacementCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    layout_transaction: RewriteTransaction,
    source_layout: AppliedLayoutCandidate,
    placement: PhysicalStorePlacement,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedPlacementCandidate {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn source_transaction(&self) -> Digest {
        self.source_transaction
    }
    #[must_use]
    pub const fn layout_transaction(&self) -> &RewriteTransaction {
        &self.layout_transaction
    }
    #[must_use]
    pub const fn source_layout(&self) -> &AppliedLayoutCandidate {
        &self.source_layout
    }
    #[must_use]
    pub const fn placement(&self) -> &PhysicalStorePlacement {
        &self.placement
    }
    #[must_use]
    pub const fn execution(&self) -> &ExecutionGraph {
        &self.execution
    }
    #[must_use]
    pub const fn materialization(&self) -> &MaterializationIr {
        &self.materialization
    }
    #[must_use]
    pub const fn dataflow(&self) -> &DataflowGraph {
        &self.dataflow
    }
    #[must_use]
    pub const fn closed_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.closed_obligations
    }
    #[must_use]
    pub const fn open_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.open_obligations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppliedPlacementError {
    Transaction(RewriteTransactionError),
    Layout(AppliedLayoutError),
    SourceMismatch,
    LayoutIdentityMismatch,
    LayoutValueMismatch,
    UnsupportedUnit,
    LogicalFootprintMismatch,
    ArithmeticOverflow,
    StaleCandidate,
}

impl fmt::Display for AppliedPlacementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::Layout(error) => error.fmt(f),
            Self::SourceMismatch => {
                write!(f, "placement source objects do not match layout source")
            }
            Self::LayoutIdentityMismatch => {
                write!(f, "placement transaction consumes another layout")
            }
            Self::LayoutValueMismatch => write!(f, "placement value differs from layout value"),
            Self::UnsupportedUnit => write!(
                f,
                "initial placement supports only f64-element layout units"
            ),
            Self::LogicalFootprintMismatch => write!(
                f,
                "layout byte footprint differs from the declared logical materialization"
            ),
            Self::ArithmeticOverflow => write!(f, "placement byte arithmetic overflow"),
            Self::StaleCandidate => write!(f, "placement candidate is not canonical"),
        }
    }
}

impl std::error::Error for AppliedPlacementError {}
impl From<RewriteTransactionError> for AppliedPlacementError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}
impl From<AppliedLayoutError> for AppliedPlacementError {
    fn from(value: AppliedLayoutError) -> Self {
        Self::Layout(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_placement(
    transaction: &RewriteTransaction,
    layout_transaction: &RewriteTransaction,
    layout: &AppliedLayoutCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPlacementCandidate, AppliedPlacementError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    audit_applied_layout_candidate(
        layout,
        layout_transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if execution_graph_hash(layout.execution()) != execution_graph_hash(source_execution)
        || dataflow_graph_fingerprint(layout.dataflow())
            != dataflow_graph_fingerprint(source_dataflow)
        || materialization_fingerprint(
            layout.materialization(),
            execution_graph_hash(layout.execution()),
        ) != materialization_fingerprint(
            source_materialization,
            execution_graph_hash(source_execution),
        )
    {
        return Err(AppliedPlacementError::SourceMismatch);
    }
    let RewriteOperation::PlaceLayout {
        value,
        layout: layout_id,
        store_capacity_bytes,
        offset_bytes,
    } = transaction.operation()
    else {
        return Err(AppliedPlacementError::LayoutIdentityMismatch);
    };
    if layout_id != layout.id() {
        return Err(AppliedPlacementError::LayoutIdentityMismatch);
    }
    if value != layout.container() {
        return Err(AppliedPlacementError::LayoutValueMismatch);
    }
    if layout.layout().addressable_unit != "f64-element" {
        return Err(AppliedPlacementError::UnsupportedUnit);
    }
    let footprint_bytes = u64::try_from(layout.conjugacy().layout.physical_span)
        .ok()
        .and_then(|units| units.checked_mul(8))
        .ok_or(AppliedPlacementError::ArithmeticOverflow)?;
    let container = source_dataflow
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(AppliedPlacementError::LayoutValueMismatch)?;
    let declared = container
        .materialization
        .and_then(|id| source_materialization.values.get(id.0 as usize))
        .filter(|materialization| Some(materialization.id) == container.materialization)
        .ok_or(AppliedPlacementError::LayoutValueMismatch)?;
    if declared.footprint.0 != footprint_bytes {
        return Err(AppliedPlacementError::LogicalFootprintMismatch);
    }
    let end_bytes = offset_bytes
        .checked_add(footprint_bytes)
        .ok_or(AppliedPlacementError::ArithmeticOverflow)?;
    if !offset_bytes.is_multiple_of(8) || end_bytes > store_capacity_bytes {
        return Err(AppliedPlacementError::SourceMismatch);
    }
    let placement = PhysicalStorePlacement {
        store_id: 0,
        store_name: "store0".to_owned(),
        capacity_bytes: store_capacity_bytes,
        container: value,
        offset_bytes,
        footprint_bytes,
        alignment_bytes: 8,
        end_bytes,
    };
    let closed_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
        RewriteObligation::RebuildComponent(RebuildComponent::Placement),
    ]);
    let open_obligations = transaction
        .open_obligations()
        .difference(&closed_obligations)
        .copied()
        .collect();
    let mut candidate = AppliedPlacementCandidate {
        schema: APPLIED_PLACEMENT_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        layout_transaction: layout_transaction.clone(),
        source_layout: layout.clone(),
        placement,
        execution: source_execution.clone(),
        materialization: source_materialization.clone(),
        dataflow: source_dataflow.clone(),
        closed_obligations,
        open_obligations,
    };
    candidate.id = fingerprint(&candidate);
    Ok(candidate)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_applied_placement_candidate(
    candidate: &AppliedPlacementCandidate,
    transaction: &RewriteTransaction,
    layout_transaction: &RewriteTransaction,
    layout: &AppliedLayoutCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), AppliedPlacementError> {
    let expected = apply_placement(
        transaction,
        layout_transaction,
        layout,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != fingerprint(candidate) {
        return Err(AppliedPlacementError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_placement_candidate(candidate: &AppliedPlacementCandidate) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PLACEMENT CANDIDATE");
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(output, "source_layout: {}", candidate.source_layout.id());
    let _ = writeln!(output, "store: {}", candidate.placement.store_name);
    let _ = writeln!(
        output,
        "capacity: {} bytes",
        candidate.placement.capacity_bytes
    );
    let _ = writeln!(output, "offset: {} bytes", candidate.placement.offset_bytes);
    let _ = writeln!(
        output,
        "footprint: {} bytes",
        candidate.placement.footprint_bytes
    );
    let _ = writeln!(output, "end: {} bytes", candidate.placement.end_bytes);
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        candidate.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", candidate.open_obligations);
    let _ = writeln!(output, "candidate_status: capacity-and-alignment-checked");
    output
}

fn fingerprint(candidate: &AppliedPlacementCandidate) -> Digest {
    let mut bytes = CanonicalBytes::new(APPLIED_PLACEMENT_SCHEMA);
    bytes.field_digest("source_transaction", candidate.source_transaction);
    bytes.field_digest("layout_transaction", candidate.layout_transaction.id());
    bytes.field_digest("source_layout", candidate.source_layout.id());
    bytes.field_u64("store_id", u64::from(candidate.placement.store_id));
    bytes.field_str("store_name", &candidate.placement.store_name);
    bytes.field_u64("capacity", candidate.placement.capacity_bytes);
    bytes.field_u64("container", u64::from(candidate.placement.container.0));
    bytes.field_u64("offset", candidate.placement.offset_bytes);
    bytes.field_u64("footprint", candidate.placement.footprint_bytes);
    bytes.field_u64("alignment", candidate.placement.alignment_bytes);
    bytes.field_u64("end", candidate.placement.end_bytes);
    bytes.field_digest("dataflow", dataflow_graph_fingerprint(&candidate.dataflow));
    for (index, obligation) in candidate.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in candidate.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
