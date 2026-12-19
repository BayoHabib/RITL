use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::{
    materialization_fingerprint, Bytes, DirectedLink, FiniteMemoryHierarchy, LinkId,
    MaterializationIr, Store, StoreId, TransferAction, TransferId,
};

use crate::{
    audit_applied_placement_candidate, audit_rewrite_transaction, AppliedPlacementCandidate,
    AppliedPlacementError, PhysicalStorePlacement, RebuildComponent, RewriteObligation,
    RewriteOperation, RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_TRANSFER_SCHEMA: &str = "ritl.transfer.candidate/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedTransferCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    placement_transaction: RewriteTransaction,
    source_placement: AppliedPlacementCandidate,
    hierarchy: FiniteMemoryHierarchy,
    transfer: TransferAction,
    destination: PhysicalStorePlacement,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedTransferCandidate {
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
    pub const fn placement_transaction(&self) -> &RewriteTransaction {
        &self.placement_transaction
    }
    #[must_use]
    pub const fn source_placement(&self) -> &AppliedPlacementCandidate {
        &self.source_placement
    }
    #[must_use]
    pub const fn hierarchy(&self) -> &FiniteMemoryHierarchy {
        &self.hierarchy
    }
    #[must_use]
    pub const fn transfer(&self) -> &TransferAction {
        &self.transfer
    }
    #[must_use]
    pub const fn destination(&self) -> &PhysicalStorePlacement {
        &self.destination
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
pub enum AppliedTransferError {
    Transaction(RewriteTransactionError),
    Placement(AppliedPlacementError),
    SourceMismatch,
    PlacementIdentityMismatch,
    PlacementValueMismatch,
    UnsupportedSourceStore,
    UnsupportedUnit,
    LogicalFootprintMismatch,
    ArithmeticOverflow,
    InvalidHierarchy(String),
    StaleCandidate,
}

impl fmt::Display for AppliedTransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::Placement(error) => error.fmt(f),
            Self::SourceMismatch => {
                write!(f, "transfer source objects do not match placement output")
            }
            Self::PlacementIdentityMismatch => {
                write!(f, "transfer transaction consumes another placement")
            }
            Self::PlacementValueMismatch => {
                write!(f, "transfer value differs from source placement")
            }
            Self::UnsupportedSourceStore => {
                write!(f, "initial transfer requires source placement in store0")
            }
            Self::UnsupportedUnit => {
                write!(f, "initial transfer supports only f64-element layouts")
            }
            Self::LogicalFootprintMismatch => write!(
                f,
                "transfer byte payload differs from declared logical materialization"
            ),
            Self::ArithmeticOverflow => write!(f, "transfer byte arithmetic overflow"),
            Self::InvalidHierarchy(error) => write!(f, "invalid transfer hierarchy: {error}"),
            Self::StaleCandidate => write!(f, "transfer candidate is not canonical"),
        }
    }
}

impl std::error::Error for AppliedTransferError {}
impl From<RewriteTransactionError> for AppliedTransferError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}
impl From<AppliedPlacementError> for AppliedTransferError {
    fn from(value: AppliedPlacementError) -> Self {
        Self::Placement(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_transfer(
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedTransferCandidate, AppliedTransferError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    audit_applied_placement_candidate(
        placement,
        placement_transaction,
        placement.layout_transaction(),
        placement.source_layout(),
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if execution_graph_hash(placement.execution()) != execution_graph_hash(source_execution)
        || dataflow_graph_fingerprint(placement.dataflow())
            != dataflow_graph_fingerprint(source_dataflow)
        || materialization_fingerprint(
            placement.materialization(),
            execution_graph_hash(placement.execution()),
        ) != materialization_fingerprint(
            source_materialization,
            execution_graph_hash(source_execution),
        )
    {
        return Err(AppliedTransferError::SourceMismatch);
    }
    let RewriteOperation::TransferPlacement {
        value,
        placement: placement_id,
        destination_capacity_bytes,
        destination_offset_bytes,
    } = transaction.operation()
    else {
        return Err(AppliedTransferError::PlacementIdentityMismatch);
    };
    if placement_id != placement.id() {
        return Err(AppliedTransferError::PlacementIdentityMismatch);
    }
    if value != placement.placement().container {
        return Err(AppliedTransferError::PlacementValueMismatch);
    }
    if placement.placement().store_id != 0 || placement.placement().store_name != "store0" {
        return Err(AppliedTransferError::UnsupportedSourceStore);
    }
    if placement.source_layout().layout().addressable_unit != "f64-element" {
        return Err(AppliedTransferError::UnsupportedUnit);
    }
    let container = source_dataflow
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(AppliedTransferError::PlacementValueMismatch)?;
    let declared = container
        .materialization
        .and_then(|id| source_materialization.values.get(id.0 as usize))
        .filter(|materialization| Some(materialization.id) == container.materialization)
        .ok_or(AppliedTransferError::PlacementValueMismatch)?;
    let footprint_bytes = placement.placement().footprint_bytes;
    if declared.footprint.0 != footprint_bytes {
        return Err(AppliedTransferError::LogicalFootprintMismatch);
    }
    let end_bytes = destination_offset_bytes
        .checked_add(footprint_bytes)
        .ok_or(AppliedTransferError::ArithmeticOverflow)?;
    if !destination_offset_bytes.is_multiple_of(8) || end_bytes > destination_capacity_bytes {
        return Err(AppliedTransferError::SourceMismatch);
    }
    let hierarchy = FiniteMemoryHierarchy::new(
        vec![
            Store {
                id: StoreId(0),
                name: "store0".to_owned(),
                usable_capacity: Bytes(placement.placement().capacity_bytes),
            },
            Store {
                id: StoreId(1),
                name: "store1".to_owned(),
                usable_capacity: Bytes(destination_capacity_bytes),
            },
        ],
        vec![DirectedLink {
            id: LinkId(0),
            name: "link0".to_owned(),
            source: StoreId(0),
            destination: StoreId(1),
            affine_model: None,
        }],
    )
    .map_err(|error| AppliedTransferError::InvalidHierarchy(error.to_string()))?;
    let transfer = TransferAction {
        id: TransferId(0),
        name: "transfer0".to_owned(),
        value: declared.id,
        link: LinkId(0),
    };
    let destination = PhysicalStorePlacement {
        store_id: 1,
        store_name: "store1".to_owned(),
        capacity_bytes: destination_capacity_bytes,
        container: value,
        offset_bytes: destination_offset_bytes,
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
    let mut candidate = AppliedTransferCandidate {
        schema: APPLIED_TRANSFER_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        placement_transaction: placement_transaction.clone(),
        source_placement: placement.clone(),
        hierarchy,
        transfer,
        destination,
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
pub fn audit_applied_transfer_candidate(
    candidate: &AppliedTransferCandidate,
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), AppliedTransferError> {
    let expected = apply_transfer(
        transaction,
        placement_transaction,
        placement,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != fingerprint(candidate) {
        return Err(AppliedTransferError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_transfer_candidate(candidate: &AppliedTransferCandidate) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRANSFER CANDIDATE");
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(
        output,
        "source_placement: {}",
        candidate.source_placement.id()
    );
    let _ = writeln!(output, "stores: store0, store1");
    let _ = writeln!(output, "link: link0 (store0 -> store1)");
    let _ = writeln!(output, "transfer: {}", candidate.transfer.name);
    let _ = writeln!(
        output,
        "payload: {} bytes",
        candidate.destination.footprint_bytes
    );
    let _ = writeln!(
        output,
        "destination_interval: [{}, {}) bytes",
        candidate.destination.offset_bytes, candidate.destination.end_bytes
    );
    let _ = writeln!(output, "link_timing_model: open");
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        candidate.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", candidate.open_obligations);
    let _ = writeln!(
        output,
        "candidate_status: explicit-complete-object-transfer"
    );
    output
}

fn fingerprint(candidate: &AppliedTransferCandidate) -> Digest {
    let mut bytes = CanonicalBytes::new(APPLIED_TRANSFER_SCHEMA);
    bytes.field_digest("source_transaction", candidate.source_transaction);
    bytes.field_digest(
        "placement_transaction",
        candidate.placement_transaction.id(),
    );
    bytes.field_digest("source_placement", candidate.source_placement.id());
    for store in &candidate.hierarchy.stores {
        bytes.field_u64(&format!("store.{}.id", store.id.0), u64::from(store.id.0));
        bytes.field_str(&format!("store.{}.name", store.id.0), &store.name);
        bytes.field_u64(
            &format!("store.{}.capacity", store.id.0),
            store.usable_capacity.0,
        );
    }
    for link in &candidate.hierarchy.links {
        bytes.field_u64(&format!("link.{}.id", link.id.0), u64::from(link.id.0));
        bytes.field_str(&format!("link.{}.name", link.id.0), &link.name);
        bytes.field_u64(
            &format!("link.{}.source", link.id.0),
            u64::from(link.source.0),
        );
        bytes.field_u64(
            &format!("link.{}.destination", link.id.0),
            u64::from(link.destination.0),
        );
        bytes.field_bool(&format!("link.{}.has_model", link.id.0), false);
    }
    bytes.field_u64("transfer_id", u64::from(candidate.transfer.id.0));
    bytes.field_str("transfer_name", &candidate.transfer.name);
    bytes.field_u64("transfer_value", u64::from(candidate.transfer.value.0));
    bytes.field_u64("transfer_link", u64::from(candidate.transfer.link.0));
    bytes.field_u64(
        "destination_store",
        u64::from(candidate.destination.store_id),
    );
    bytes.field_u64("destination_capacity", candidate.destination.capacity_bytes);
    bytes.field_u64(
        "destination_container",
        u64::from(candidate.destination.container.0),
    );
    bytes.field_u64("destination_offset", candidate.destination.offset_bytes);
    bytes.field_u64(
        "destination_footprint",
        candidate.destination.footprint_bytes,
    );
    bytes.field_u64(
        "destination_alignment",
        candidate.destination.alignment_bytes,
    );
    bytes.field_u64("destination_end", candidate.destination.end_bytes);
    bytes.field_digest("execution", execution_graph_hash(&candidate.execution));
    bytes.field_digest(
        "materialization",
        materialization_fingerprint(
            &candidate.materialization,
            execution_graph_hash(&candidate.execution),
        ),
    );
    bytes.field_digest("dataflow", dataflow_graph_fingerprint(&candidate.dataflow));
    for (index, obligation) in candidate.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in candidate.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
