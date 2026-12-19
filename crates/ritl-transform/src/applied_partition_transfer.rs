use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::{
    materialization_fingerprint, Bytes, DirectedLink, FiniteMemoryHierarchy, LinkId,
    MaterializationIr, Store, StoreId,
};

use crate::{
    audit_applied_placement_candidate, audit_partition_physical_path, audit_rewrite_transaction,
    AppliedPlacementCandidate, AppliedPlacementError, PartitionPhysicalPath,
    PartitionPhysicalPathError, PhysicalStorePlacement, RebuildComponent, RewriteObligation,
    RewriteOperation, RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_PARTITION_TRANSFER_SCHEMA: &str = "ritl.partition-transfer.candidate/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalPartition {
    pub index: u64,
    pub count: u64,
    pub element_offset: u64,
    pub element_count: u64,
    pub byte_offset: u64,
    pub byte_count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartitionHopEvent {
    pub id: u32,
    pub partition_index: u64,
    pub hop_index: u32,
    pub link: LinkId,
    pub source: StoreId,
    pub destination: StoreId,
    pub payload_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedPartitionTransferCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    placement_transaction: RewriteTransaction,
    source_placement: AppliedPlacementCandidate,
    path: Option<Box<PartitionPhysicalPath>>,
    hierarchy: FiniteMemoryHierarchy,
    partitions: Vec<PhysicalPartition>,
    hop_events: Vec<PartitionHopEvent>,
    relay: PhysicalStorePlacement,
    destination: PhysicalStorePlacement,
    path_placements: Vec<PhysicalStorePlacement>,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedPartitionTransferCandidate {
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
    pub fn path(&self) -> Option<&PartitionPhysicalPath> {
        self.path.as_deref()
    }
    #[must_use]
    pub fn partitions(&self) -> &[PhysicalPartition] {
        &self.partitions
    }
    #[must_use]
    pub fn hop_events(&self) -> &[PartitionHopEvent] {
        &self.hop_events
    }
    #[must_use]
    pub const fn relay(&self) -> &PhysicalStorePlacement {
        &self.relay
    }
    #[must_use]
    pub const fn destination(&self) -> &PhysicalStorePlacement {
        &self.destination
    }
    #[must_use]
    pub fn path_placements(&self) -> &[PhysicalStorePlacement] {
        &self.path_placements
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
pub enum AppliedPartitionTransferError {
    Transaction(RewriteTransactionError),
    Placement(AppliedPlacementError),
    Path(PartitionPhysicalPathError),
    SourceMismatch,
    PlacementIdentityMismatch,
    PlacementValueMismatch,
    UnsupportedSourceStore,
    InvalidPartition,
    ArithmeticOverflow,
    InvalidHierarchy(String),
    StaleCandidate,
}

impl fmt::Display for AppliedPartitionTransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::Placement(error) => error.fmt(f),
            Self::Path(error) => error.fmt(f),
            Self::SourceMismatch => {
                write!(f, "partition source objects do not match placement output")
            }
            Self::PlacementIdentityMismatch => {
                write!(f, "partition transaction consumes another placement")
            }
            Self::PlacementValueMismatch => {
                write!(f, "partitioned value differs from source placement")
            }
            Self::UnsupportedSourceStore => {
                write!(f, "initial partition path requires source store0")
            }
            Self::InvalidPartition => {
                write!(f, "physical partitions are not an exact disjoint cover")
            }
            Self::ArithmeticOverflow => write!(f, "partition-transfer arithmetic overflow"),
            Self::InvalidHierarchy(error) => write!(f, "invalid partition hierarchy: {error}"),
            Self::StaleCandidate => write!(f, "partition-transfer candidate is not canonical"),
        }
    }
}

impl std::error::Error for AppliedPartitionTransferError {}
impl From<RewriteTransactionError> for AppliedPartitionTransferError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}
impl From<AppliedPlacementError> for AppliedPartitionTransferError {
    fn from(value: AppliedPlacementError) -> Self {
        Self::Placement(value)
    }
}
impl From<PartitionPhysicalPathError> for AppliedPartitionTransferError {
    fn from(value: PartitionPhysicalPathError) -> Self {
        Self::Path(value)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_partition_transfer(
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPartitionTransferCandidate, AppliedPartitionTransferError> {
    apply_partition_transfer_inner(
        transaction,
        None,
        placement_transaction,
        placement,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_partition_path_transfer(
    transaction: &RewriteTransaction,
    path: &PartitionPhysicalPath,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPartitionTransferCandidate, AppliedPartitionTransferError> {
    apply_partition_transfer_inner(
        transaction,
        Some(path),
        placement_transaction,
        placement,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn apply_partition_transfer_inner(
    transaction: &RewriteTransaction,
    path: Option<&PartitionPhysicalPath>,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPartitionTransferCandidate, AppliedPartitionTransferError> {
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
        return Err(AppliedPartitionTransferError::SourceMismatch);
    }
    let (value, placement_id, partition_count, destination_capacities, path) =
        match transaction.operation() {
            RewriteOperation::PartitionPlacement {
                value,
                placement,
                partition_count,
                relay_capacity_bytes,
                destination_capacity_bytes,
            } => {
                if path.is_some() {
                    return Err(AppliedPartitionTransferError::PlacementIdentityMismatch);
                }
                (
                    value,
                    placement,
                    partition_count,
                    vec![relay_capacity_bytes, destination_capacity_bytes],
                    None,
                )
            }
            RewriteOperation::PartitionPlacementPath {
                value,
                placement,
                partition_count,
                path: path_id,
            } => {
                let path = path.ok_or(AppliedPartitionTransferError::PlacementIdentityMismatch)?;
                audit_partition_physical_path(path)?;
                if path.id() != path_id {
                    return Err(AppliedPartitionTransferError::PlacementIdentityMismatch);
                }
                (
                    value,
                    placement,
                    partition_count,
                    path.destination_capacities().to_vec(),
                    Some(Box::new(path.clone())),
                )
            }
            _ => return Err(AppliedPartitionTransferError::PlacementIdentityMismatch),
        };
    if placement_id != placement.id() {
        return Err(AppliedPartitionTransferError::PlacementIdentityMismatch);
    }
    let source = placement.placement();
    if value != source.container {
        return Err(AppliedPartitionTransferError::PlacementValueMismatch);
    }
    if source.store_id != 0 || source.store_name != "store0" {
        return Err(AppliedPartitionTransferError::UnsupportedSourceStore);
    }
    let footprint = source.footprint_bytes;
    if destination_capacities
        .iter()
        .any(|capacity| *capacity < footprint)
    {
        return Err(AppliedPartitionTransferError::InvalidHierarchy(
            "partitioned value exceeds a path-store capacity".to_owned(),
        ));
    }
    if !footprint.is_multiple_of(8) || partition_count < 2 {
        return Err(AppliedPartitionTransferError::InvalidPartition);
    }
    let elements = footprint / 8;
    if !elements.is_multiple_of(partition_count) {
        return Err(AppliedPartitionTransferError::InvalidPartition);
    }
    let partition_elements = elements / partition_count;
    let partition_bytes = partition_elements
        .checked_mul(8)
        .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)?;
    let mut partitions = Vec::with_capacity(
        usize::try_from(partition_count)
            .map_err(|_| AppliedPartitionTransferError::ArithmeticOverflow)?,
    );
    let hop_count = u64::try_from(destination_capacities.len())
        .map_err(|_| AppliedPartitionTransferError::ArithmeticOverflow)?;
    let event_count = partition_count
        .checked_mul(hop_count)
        .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)?;
    let mut hop_events = Vec::with_capacity(
        usize::try_from(event_count)
            .map_err(|_| AppliedPartitionTransferError::ArithmeticOverflow)?,
    );
    for index in 0..partition_count {
        let element_offset = index
            .checked_mul(partition_elements)
            .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)?;
        let byte_offset = index
            .checked_mul(partition_bytes)
            .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)?;
        partitions.push(PhysicalPartition {
            index,
            count: partition_count,
            element_offset,
            element_count: partition_elements,
            byte_offset,
            byte_count: partition_bytes,
        });
        for hop in 0..hop_count {
            let event = index
                .checked_mul(hop_count)
                .and_then(|base| base.checked_add(hop))
                .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)?;
            let id = u32::try_from(event)
                .map_err(|_| AppliedPartitionTransferError::ArithmeticOverflow)?;
            let hop_index = u32::try_from(hop)
                .map_err(|_| AppliedPartitionTransferError::ArithmeticOverflow)?;
            let source_store = StoreId(hop_index);
            let destination_store = StoreId(
                hop_index
                    .checked_add(1)
                    .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)?,
            );
            hop_events.push(PartitionHopEvent {
                id,
                partition_index: index,
                hop_index,
                link: LinkId(hop_index),
                source: source_store,
                destination: destination_store,
                payload_bytes: partition_bytes,
            });
        }
    }
    let covered = partitions.iter().try_fold(0_u64, |expected, partition| {
        if partition.byte_offset != expected {
            return Err(AppliedPartitionTransferError::InvalidPartition);
        }
        expected
            .checked_add(partition.byte_count)
            .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)
    })?;
    if covered != footprint {
        return Err(AppliedPartitionTransferError::InvalidPartition);
    }
    let mut stores = vec![Store {
        id: StoreId(0),
        name: "store0".to_owned(),
        usable_capacity: Bytes(source.capacity_bytes),
    }];
    let mut links = Vec::with_capacity(destination_capacities.len());
    let mut path_placements = Vec::with_capacity(destination_capacities.len());
    for (index, capacity) in destination_capacities.iter().copied().enumerate() {
        let link_id =
            u32::try_from(index).map_err(|_| AppliedPartitionTransferError::ArithmeticOverflow)?;
        let store_id = link_id
            .checked_add(1)
            .ok_or(AppliedPartitionTransferError::ArithmeticOverflow)?;
        let store_name = if index + 1 == destination_capacities.len() {
            "store1".to_owned()
        } else {
            format!("relay{index}")
        };
        stores.push(Store {
            id: StoreId(store_id),
            name: store_name.clone(),
            usable_capacity: Bytes(capacity),
        });
        links.push(DirectedLink {
            id: LinkId(link_id),
            name: format!("link{index}"),
            source: StoreId(link_id),
            destination: StoreId(store_id),
            affine_model: None,
        });
        path_placements.push(PhysicalStorePlacement {
            store_id,
            store_name,
            capacity_bytes: capacity,
            container: value,
            offset_bytes: 0,
            footprint_bytes: footprint,
            alignment_bytes: 8,
            end_bytes: footprint,
        });
    }
    let hierarchy = FiniteMemoryHierarchy::new(stores, links)
        .map_err(|error| AppliedPartitionTransferError::InvalidHierarchy(error.to_string()))?;
    let relay = path_placements
        .first()
        .cloned()
        .ok_or_else(|| AppliedPartitionTransferError::InvalidHierarchy("empty path".to_owned()))?;
    let destination = path_placements
        .last()
        .cloned()
        .ok_or_else(|| AppliedPartitionTransferError::InvalidHierarchy("empty path".to_owned()))?;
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
    let mut candidate = AppliedPartitionTransferCandidate {
        schema: APPLIED_PARTITION_TRANSFER_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        placement_transaction: placement_transaction.clone(),
        source_placement: placement.clone(),
        path,
        hierarchy,
        partitions,
        hop_events,
        relay,
        destination,
        path_placements,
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
pub fn audit_applied_partition_transfer_candidate(
    candidate: &AppliedPartitionTransferCandidate,
    transaction: &RewriteTransaction,
    placement_transaction: &RewriteTransaction,
    placement: &AppliedPlacementCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), AppliedPartitionTransferError> {
    let expected = if let Some(path) = candidate.path() {
        apply_partition_path_transfer(
            transaction,
            path,
            placement_transaction,
            placement,
            source_execution,
            source_materialization,
            source_dataflow,
            target,
        )?
    } else {
        apply_partition_transfer(
            transaction,
            placement_transaction,
            placement,
            source_execution,
            source_materialization,
            source_dataflow,
            target,
        )?
    };
    if *candidate != expected || candidate.id != fingerprint(candidate) {
        return Err(AppliedPartitionTransferError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_partition_transfer_candidate(
    candidate: &AppliedPartitionTransferCandidate,
) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION TRANSFER CANDIDATE");
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(output, "partitions: {}", candidate.partitions.len());
    let path = candidate
        .hierarchy
        .stores
        .iter()
        .map(|store| store.name.as_str())
        .collect::<Vec<_>>()
        .join(" -> ");
    let _ = writeln!(output, "path: {path}");
    let _ = writeln!(output, "hop_events: {}", candidate.hop_events.len());
    let _ = writeln!(
        output,
        "partition_bytes: {}",
        candidate
            .partitions
            .first()
            .map_or(0, |part| part.byte_count)
    );
    let _ = writeln!(output, "timing_and_replica_legality: open");
    output
}

fn fingerprint(candidate: &AppliedPartitionTransferCandidate) -> Digest {
    let mut bytes = CanonicalBytes::new(APPLIED_PARTITION_TRANSFER_SCHEMA);
    bytes.field_digest("source_transaction", candidate.source_transaction);
    bytes.field_digest(
        "placement_transaction",
        candidate.placement_transaction.id(),
    );
    bytes.field_digest("source_placement", candidate.source_placement.id());
    if let Some(path) = &candidate.path {
        bytes.field_digest("physical_path", path.id());
    }
    for store in &candidate.hierarchy.stores {
        bytes.field_u64(&format!("store.{}.id", store.id.0), u64::from(store.id.0));
        bytes.field_str(&format!("store.{}.name", store.id.0), &store.name);
        bytes.field_u64(
            &format!("store.{}.capacity", store.id.0),
            store.usable_capacity.0,
        );
    }
    for link in &candidate.hierarchy.links {
        bytes.field_u64(
            &format!("link.{}.source", link.id.0),
            u64::from(link.source.0),
        );
        bytes.field_u64(
            &format!("link.{}.destination", link.id.0),
            u64::from(link.destination.0),
        );
        bytes.field_str(&format!("link.{}.name", link.id.0), &link.name);
    }
    for partition in &candidate.partitions {
        bytes.field_u64(
            &format!("partition.{}.elements.offset", partition.index),
            partition.element_offset,
        );
        bytes.field_u64(
            &format!("partition.{}.elements.count", partition.index),
            partition.element_count,
        );
        bytes.field_u64(
            &format!("partition.{}.bytes.offset", partition.index),
            partition.byte_offset,
        );
        bytes.field_u64(
            &format!("partition.{}.bytes.count", partition.index),
            partition.byte_count,
        );
    }
    for event in &candidate.hop_events {
        bytes.field_u64(
            &format!("event.{}.partition", event.id),
            event.partition_index,
        );
        bytes.field_u64(
            &format!("event.{}.hop", event.id),
            u64::from(event.hop_index),
        );
        bytes.field_u64(&format!("event.{}.link", event.id), u64::from(event.link.0));
        bytes.field_u64(&format!("event.{}.payload", event.id), event.payload_bytes);
    }
    for placement in &candidate.path_placements {
        bytes.field_u64(
            &format!("path_placement.{}.capacity", placement.store_id),
            placement.capacity_bytes,
        );
    }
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
