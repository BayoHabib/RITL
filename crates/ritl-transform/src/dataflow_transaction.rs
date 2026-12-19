use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_dataflow::{
    dataflow_graph_fingerprint, project_rewrite_graph, AccessKind, ContainerRole, DataContainerId,
    DataflowGraph, RewriteNodeId,
};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::ActionId;

use crate::{required_rebuild_components, RebuildComponent, TransformationClass};

pub const REWRITE_TRANSACTION_SCHEMA: &str = "ritl.rewrite.transaction/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RewriteArtifact {
    SemanticTarget,
    InputDomain,
    ParameterSet,
    NumericalContract,
    ExecutionGraph,
    DataflowGraph,
    RewriteProjection,
    MaterializationPlan,
    SafetyCertificate,
    SemanticRefinementCertificate,
    LayoutPlan,
    ResourceLedger,
    Schedule,
    CalibrationRecord,
    PhysicalPath,
    MachineBinding,
    BackendArtifact,
    MeasurementRecord,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RebuildManifest {
    retained: BTreeSet<RewriteArtifact>,
    invalidated: BTreeSet<RewriteArtifact>,
    components: BTreeSet<RebuildComponent>,
}

impl RebuildManifest {
    #[must_use]
    pub const fn retained(&self) -> &BTreeSet<RewriteArtifact> {
        &self.retained
    }

    #[must_use]
    pub const fn invalidated(&self) -> &BTreeSet<RewriteArtifact> {
        &self.invalidated
    }

    #[must_use]
    pub const fn components(&self) -> &BTreeSet<RebuildComponent> {
        &self.components
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FusionPreconditionKind {
    DistinctActions,
    PrimitivePrecedence,
    IntermediateProducedByPredecessor,
    IntermediateConsumedBySuccessor,
    SingleProducer,
    SingleConsumer,
    IntermediateNotObservableOutput,
    TileCountNontrivial,
    TileActionHasTwoInputs,
    TileActionHasSingleOutput,
    TileOutputExtentDivisible,
    RematerializedValueHasSingleProducer,
    RematerializedValueHasTwoConsumers,
    RematerializationProducerPrecedesConsumers,
    RematerializationSerializationAcyclic,
    RematerializedValueNotObservable,
    LayoutValueRankTwo,
    LayoutValueMaterialized,
    LayoutValueIntermediate,
    LayoutBoundaryNonempty,
    LayoutTransposeBijective,
    PlacementConsumesLayout,
    PlacementValueMatchesLayout,
    PlacementAligned,
    PlacementFitsStore,
    TransferConsumesPlacement,
    TransferValueMatchesPlacement,
    TransferDestinationAligned,
    TransferDestinationFitsStore,
    PartitionConsumesPlacement,
    PartitionCountNontrivial,
    PartitionExtentDivisible,
    PartitionRelayFitsStore,
    PartitionDestinationFitsStore,
    PartitionConsumesPath,
    ScheduleConsumesMovement,
    ScheduleValueHasProducer,
    ScheduleValueHasConsumer,
    ModelConsumesSchedule,
    ModelValidStartup,
    ModelPositiveRate,
    ModelConsumesCalibration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedRewritePrecondition {
    pub kind: FusionPreconditionKind,
    pub witness: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RewriteObligation {
    ComposeSemantics,
    CheckNumericalEquivalence,
    RebuildArtifact(RewriteArtifact),
    RebuildComponent(RebuildComponent),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewriteOperation {
    FuseActions {
        predecessor: ActionId,
        successor: ActionId,
        intermediate: DataContainerId,
    },
    TileAdd {
        action: ActionId,
        count: u64,
    },
    RematerializeValue {
        producer: ActionId,
        retained_consumer: ActionId,
        rematerialized_consumer: ActionId,
        value: DataContainerId,
    },
    TransposeLayout {
        value: DataContainerId,
    },
    PlaceLayout {
        value: DataContainerId,
        layout: Digest,
        store_capacity_bytes: u64,
        offset_bytes: u64,
    },
    TransferPlacement {
        value: DataContainerId,
        placement: Digest,
        destination_capacity_bytes: u64,
        destination_offset_bytes: u64,
    },
    PartitionPlacement {
        value: DataContainerId,
        placement: Digest,
        partition_count: u64,
        relay_capacity_bytes: u64,
        destination_capacity_bytes: u64,
    },
    PartitionPlacementPath {
        value: DataContainerId,
        placement: Digest,
        partition_count: u64,
        path: Digest,
    },
    ScheduleTransfer {
        value: DataContainerId,
        movement: Digest,
    },
    SchedulePartitionTransfer {
        value: DataContainerId,
        movement: Digest,
    },
    ModelPartitionService {
        value: DataContainerId,
        schedule: Digest,
        startup_numerator: u64,
        startup_denominator: u64,
        payload_bytes: u64,
        time_units: u64,
        exclusive: bool,
    },
    ModelCalibratedPartitionService {
        value: DataContainerId,
        schedule: Digest,
        calibration: Digest,
    },
}

/// An immutable, content-addressed proposal. Construction checks source-local
/// structural preconditions, but never applies the edit or closes its semantic,
/// numerical, resource, or backend obligations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewriteTransaction {
    schema: &'static str,
    id: Digest,
    name: String,
    source_dataflow: Digest,
    operation: RewriteOperation,
    selection: BTreeSet<RewriteNodeId>,
    preconditions: Vec<CheckedRewritePrecondition>,
    classes: BTreeSet<TransformationClass>,
    manifest: RebuildManifest,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl RewriteTransaction {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }

    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn source_dataflow(&self) -> Digest {
        self.source_dataflow
    }

    #[must_use]
    pub const fn operation(&self) -> RewriteOperation {
        self.operation
    }

    #[must_use]
    pub const fn selection(&self) -> &BTreeSet<RewriteNodeId> {
        &self.selection
    }

    #[must_use]
    pub fn preconditions(&self) -> &[CheckedRewritePrecondition] {
        &self.preconditions
    }

    #[must_use]
    pub const fn classes(&self) -> &BTreeSet<TransformationClass> {
        &self.classes
    }

    #[must_use]
    pub const fn manifest(&self) -> &RebuildManifest {
        &self.manifest
    }

    #[must_use]
    pub const fn open_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.open_obligations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RewriteTransactionError {
    EmptyName,
    UnknownAction(ActionId),
    SameAction,
    MissingPrimitivePrecedence,
    UnknownIntermediate(DataContainerId),
    IntermediateIsOutput,
    MissingProducerAccess,
    MissingConsumerAccess,
    MultipleProducers,
    MultipleConsumers,
    InvalidSourceProjection,
    StaleSource,
    NonCanonicalTransaction,
    InvalidTileCount,
    TileInputArity,
    TileOutputArity,
    TileOutputExtentOverflow,
    TileOutputNotDivisible,
    RematerializedValueIsOutput,
    RematerializationProducerMismatch,
    RematerializationNeedsTwoConsumers,
    RematerializationConsumerMismatch,
    RematerializationWouldCycle,
    LayoutValueNotRankTwo,
    LayoutValueNotMaterialized,
    LayoutValueNotIntermediate,
    LayoutBoundaryEmpty,
    LayoutExtentOverflow,
    LayoutExtentTooLarge,
    MissingLayoutIdentity,
    PlacementValueUnsupported,
    PlacementCapacityZero,
    PlacementMisaligned,
    PlacementOutOfCapacity,
    MissingPlacementIdentity,
    TransferValueUnsupported,
    TransferCapacityZero,
    TransferMisaligned,
    TransferOutOfCapacity,
    InvalidPartitionCount,
    PartitionExtentNotDivisible,
    PartitionCapacityZero,
    PartitionRelayOutOfCapacity,
    PartitionDestinationOutOfCapacity,
    MissingMovementIdentity,
    ScheduleValueMissingProducer,
    ScheduleValueMissingConsumer,
    MissingScheduleIdentity,
    InvalidServiceTime,
    InvalidServiceRate,
    MissingCalibrationIdentity,
    MissingPathIdentity,
}

impl fmt::Display for RewriteTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "rewrite transaction name must not be empty"),
            Self::UnknownAction(action) => write!(f, "unknown rewrite action {action:?}"),
            Self::SameAction => write!(f, "fusion requires two distinct actions"),
            Self::MissingPrimitivePrecedence => {
                write!(f, "fusion pair is not a primitive precedence edge")
            }
            Self::UnknownIntermediate(container) => {
                write!(f, "unknown fusion intermediate {container:?}")
            }
            Self::IntermediateIsOutput => {
                write!(f, "fusion intermediate is an observable output")
            }
            Self::MissingProducerAccess => {
                write!(f, "predecessor does not write the fusion intermediate")
            }
            Self::MissingConsumerAccess => {
                write!(f, "successor does not read the fusion intermediate")
            }
            Self::MultipleProducers => write!(f, "fusion intermediate has multiple producers"),
            Self::MultipleConsumers => write!(f, "fusion intermediate has multiple consumers"),
            Self::InvalidSourceProjection => write!(f, "source rewrite projection is invalid"),
            Self::StaleSource => write!(f, "rewrite transaction targets a stale dataflow graph"),
            Self::NonCanonicalTransaction => {
                write!(f, "rewrite transaction differs from its canonical proposal")
            }
            Self::InvalidTileCount => write!(f, "tiling requires at least two tiles"),
            Self::TileInputArity => write!(f, "add tiling requires exactly two input accesses"),
            Self::TileOutputArity => write!(f, "add tiling requires exactly one output access"),
            Self::TileOutputExtentOverflow => {
                write!(f, "tiling output element count overflows u128")
            }
            Self::TileOutputNotDivisible => {
                write!(
                    f,
                    "tiling output element count is not divisible by tile count"
                )
            }
            Self::RematerializedValueIsOutput => {
                write!(
                    f,
                    "an observable output cannot be rematerialized internally"
                )
            }
            Self::RematerializationProducerMismatch => write!(
                f,
                "selected action is not the unique producer of the rematerialized value"
            ),
            Self::RematerializationNeedsTwoConsumers => {
                write!(
                    f,
                    "initial rematerialization rule requires exactly two consumers"
                )
            }
            Self::RematerializationConsumerMismatch => write!(
                f,
                "selected rematerialization consumers do not match value incidence"
            ),
            Self::RematerializationWouldCycle => write!(
                f,
                "serializing the repeated action after the retained consumer would cycle"
            ),
            Self::LayoutValueNotRankTwo => write!(f, "layout transpose requires a rank-2 value"),
            Self::LayoutValueNotMaterialized => {
                write!(f, "layout transpose requires a declared materialization")
            }
            Self::LayoutValueNotIntermediate => {
                write!(f, "initial layout transpose requires an intermediate value")
            }
            Self::LayoutBoundaryEmpty => write!(
                f,
                "layout transpose requires at least one producer or consumer access"
            ),
            Self::LayoutExtentOverflow => write!(f, "layout coordinate extent overflow"),
            Self::LayoutExtentTooLarge => write!(
                f,
                "layout coordinate domain exceeds the initial one-million-element limit"
            ),
            Self::MissingLayoutIdentity => write!(f, "placement requires a layout identity"),
            Self::PlacementValueUnsupported => write!(
                f,
                "initial placement requires a materialized rank-2 f64 intermediate"
            ),
            Self::PlacementCapacityZero => write!(f, "placement store capacity must be positive"),
            Self::PlacementMisaligned => write!(f, "placement offset is not f64-aligned"),
            Self::PlacementOutOfCapacity => write!(
                f,
                "placed layout footprint exceeds the declared store capacity"
            ),
            Self::MissingPlacementIdentity => {
                write!(f, "physical transfer requires a source placement identity")
            }
            Self::TransferValueUnsupported => write!(
                f,
                "initial transfer requires a materialized rank-2 f64 intermediate"
            ),
            Self::TransferCapacityZero => {
                write!(f, "transfer destination capacity must be positive")
            }
            Self::TransferMisaligned => {
                write!(f, "transfer destination offset is not f64-aligned")
            }
            Self::TransferOutOfCapacity => write!(
                f,
                "transferred layout footprint exceeds destination capacity"
            ),
            Self::InvalidPartitionCount => {
                write!(f, "partitioned transfer requires at least two partitions")
            }
            Self::PartitionExtentNotDivisible => write!(
                f,
                "physical element extent is not divisible by partition count"
            ),
            Self::PartitionCapacityZero => {
                write!(
                    f,
                    "partition relay and destination capacities must be positive"
                )
            }
            Self::PartitionRelayOutOfCapacity => {
                write!(f, "partitioned value exceeds relay-store capacity")
            }
            Self::PartitionDestinationOutOfCapacity => {
                write!(f, "partitioned value exceeds destination-store capacity")
            }
            Self::MissingMovementIdentity => {
                write!(f, "transfer scheduling requires a movement identity")
            }
            Self::ScheduleValueMissingProducer => {
                write!(f, "scheduled transfer value has no declared producer")
            }
            Self::ScheduleValueMissingConsumer => {
                write!(f, "scheduled transfer value has no declared consumer")
            }
            Self::MissingScheduleIdentity => {
                write!(f, "partition service model requires a schedule identity")
            }
            Self::InvalidServiceTime => {
                write!(f, "partition service startup denominator must be positive")
            }
            Self::InvalidServiceRate => {
                write!(
                    f,
                    "partition service payload and time units must be positive"
                )
            }
            Self::MissingCalibrationIdentity => {
                write!(f, "calibrated service requires a calibration identity")
            }
            Self::MissingPathIdentity => {
                write!(f, "partitioned transfer requires a physical path identity")
            }
        }
    }
}

impl std::error::Error for RewriteTransactionError {}

pub fn propose_fusion_transaction(
    name: &str,
    source: &DataflowGraph,
    predecessor: ActionId,
    successor: ActionId,
    intermediate: DataContainerId,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    if !source.actions.iter().any(|action| action.id == predecessor) {
        return Err(RewriteTransactionError::UnknownAction(predecessor));
    }
    if !source.actions.iter().any(|action| action.id == successor) {
        return Err(RewriteTransactionError::UnknownAction(successor));
    }
    if predecessor == successor {
        return Err(RewriteTransactionError::SameAction);
    }
    if !source
        .primitive_precedence
        .contains(&(predecessor, successor))
    {
        return Err(RewriteTransactionError::MissingPrimitivePrecedence);
    }
    let container = source
        .containers
        .get(intermediate.0 as usize)
        .filter(|container| container.id == intermediate)
        .ok_or(RewriteTransactionError::UnknownIntermediate(intermediate))?;
    if container.role == ContainerRole::Output {
        return Err(RewriteTransactionError::IntermediateIsOutput);
    }
    let producers = source
        .accesses
        .iter()
        .filter(|access| {
            access.container == intermediate
                && matches!(access.kind, AccessKind::Write | AccessKind::Update(_))
        })
        .collect::<Vec<_>>();
    let consumers = source
        .accesses
        .iter()
        .filter(|access| {
            access.container == intermediate
                && matches!(access.kind, AccessKind::Read | AccessKind::Update(_))
        })
        .collect::<Vec<_>>();
    if producers.len() > 1 {
        return Err(RewriteTransactionError::MultipleProducers);
    }
    if consumers.len() > 1 {
        return Err(RewriteTransactionError::MultipleConsumers);
    }
    let producer = producers
        .first()
        .filter(|access| access.action == predecessor)
        .ok_or(RewriteTransactionError::MissingProducerAccess)?;
    let consumer = consumers
        .first()
        .filter(|access| access.action == successor)
        .ok_or(RewriteTransactionError::MissingConsumerAccess)?;

    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = vec![
        checked_precondition(FusionPreconditionKind::DistinctActions, source_dataflow),
        checked_precondition(FusionPreconditionKind::PrimitivePrecedence, source_dataflow),
        checked_precondition(
            FusionPreconditionKind::IntermediateProducedByPredecessor,
            source_dataflow,
        ),
        checked_precondition(
            FusionPreconditionKind::IntermediateConsumedBySuccessor,
            source_dataflow,
        ),
        checked_precondition(FusionPreconditionKind::SingleProducer, source_dataflow),
        checked_precondition(FusionPreconditionKind::SingleConsumer, source_dataflow),
        checked_precondition(
            FusionPreconditionKind::IntermediateNotObservableOutput,
            source_dataflow,
        ),
    ];
    let classes = BTreeSet::from([
        TransformationClass::Scheduling,
        TransformationClass::Structural,
        TransformationClass::Storage,
    ]);
    let manifest = fusion_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let selection = BTreeSet::from([
        RewriteNodeId::Action(predecessor),
        RewriteNodeId::Action(successor),
        RewriteNodeId::LogicalStore(intermediate),
        RewriteNodeId::Access(producer.id),
        RewriteNodeId::Access(consumer.id),
    ]);
    let operation = RewriteOperation::FuseActions {
        predecessor,
        successor,
        intermediate,
    };
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation,
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

pub fn propose_add_tiling_transaction(
    name: &str,
    source: &DataflowGraph,
    action: ActionId,
    count: u64,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    if !source
        .actions
        .iter()
        .any(|candidate| candidate.id == action)
    {
        return Err(RewriteTransactionError::UnknownAction(action));
    }
    if count < 2 {
        return Err(RewriteTransactionError::InvalidTileCount);
    }
    let reads = source
        .accesses
        .iter()
        .filter(|access| {
            access.action == action
                && matches!(access.kind, AccessKind::Read | AccessKind::Update(_))
        })
        .collect::<Vec<_>>();
    if reads.len() != 2 {
        return Err(RewriteTransactionError::TileInputArity);
    }
    let writes = source
        .accesses
        .iter()
        .filter(|access| {
            access.action == action
                && matches!(access.kind, AccessKind::Write | AccessKind::Update(_))
        })
        .collect::<Vec<_>>();
    let [output_access] = writes.as_slice() else {
        return Err(RewriteTransactionError::TileOutputArity);
    };
    let output = source
        .containers
        .get(output_access.container.0 as usize)
        .filter(|container| container.id == output_access.container)
        .ok_or(RewriteTransactionError::UnknownIntermediate(
            output_access.container,
        ))?;
    let output_elements = output.shape.iter().try_fold(1_u128, |product, extent| {
        product.checked_mul(u128::from(*extent))
    });
    let output_elements =
        output_elements.ok_or(RewriteTransactionError::TileOutputExtentOverflow)?;
    if !output_elements.is_multiple_of(u128::from(count)) {
        return Err(RewriteTransactionError::TileOutputNotDivisible);
    }

    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = vec![
        checked_tiling_precondition(
            FusionPreconditionKind::TileCountNontrivial,
            source_dataflow,
            count,
        ),
        checked_tiling_precondition(
            FusionPreconditionKind::TileActionHasTwoInputs,
            source_dataflow,
            count,
        ),
        checked_tiling_precondition(
            FusionPreconditionKind::TileActionHasSingleOutput,
            source_dataflow,
            count,
        ),
        checked_tiling_precondition(
            FusionPreconditionKind::TileOutputExtentDivisible,
            source_dataflow,
            count,
        ),
    ];
    let classes = BTreeSet::from([
        TransformationClass::Scheduling,
        TransformationClass::Structural,
        TransformationClass::Storage,
    ]);
    let manifest = fusion_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let mut selection = BTreeSet::from([RewriteNodeId::Action(action)]);
    for access in source
        .accesses
        .iter()
        .filter(|access| access.action == action)
    {
        selection.insert(RewriteNodeId::Access(access.id));
        selection.insert(RewriteNodeId::LogicalStore(access.container));
    }
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation: RewriteOperation::TileAdd { action, count },
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

#[allow(clippy::too_many_arguments)]
pub fn propose_rematerialization_transaction(
    name: &str,
    source: &DataflowGraph,
    producer: ActionId,
    retained_consumer: ActionId,
    rematerialized_consumer: ActionId,
    value: DataContainerId,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    for action in [producer, retained_consumer, rematerialized_consumer] {
        if !source
            .actions
            .iter()
            .any(|candidate| candidate.id == action)
        {
            return Err(RewriteTransactionError::UnknownAction(action));
        }
    }
    if retained_consumer == rematerialized_consumer
        || producer == retained_consumer
        || producer == rematerialized_consumer
    {
        return Err(RewriteTransactionError::RematerializationConsumerMismatch);
    }
    let container = source
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(RewriteTransactionError::UnknownIntermediate(value))?;
    if container.role == ContainerRole::Output {
        return Err(RewriteTransactionError::RematerializedValueIsOutput);
    }
    let producers = source
        .accesses
        .iter()
        .filter(|access| {
            access.container == value
                && matches!(access.kind, AccessKind::Write | AccessKind::Update(_))
        })
        .collect::<Vec<_>>();
    let [producer_access] = producers.as_slice() else {
        return Err(RewriteTransactionError::RematerializationProducerMismatch);
    };
    if producer_access.action != producer {
        return Err(RewriteTransactionError::RematerializationProducerMismatch);
    }
    let consumers = source
        .accesses
        .iter()
        .filter(|access| {
            access.container == value
                && matches!(access.kind, AccessKind::Read | AccessKind::Update(_))
        })
        .collect::<Vec<_>>();
    if consumers.len() != 2 {
        return Err(RewriteTransactionError::RematerializationNeedsTwoConsumers);
    }
    if !consumers
        .iter()
        .any(|access| access.action == retained_consumer)
        || !consumers
            .iter()
            .any(|access| access.action == rematerialized_consumer)
    {
        return Err(RewriteTransactionError::RematerializationConsumerMismatch);
    }
    let closure = precedence_closure(source.actions.len(), &source.primitive_precedence);
    let producer_index = producer.0 as usize;
    let retained_index = retained_consumer.0 as usize;
    let rematerialized_index = rematerialized_consumer.0 as usize;
    if producer_index >= closure.len()
        || retained_index >= closure.len()
        || rematerialized_index >= closure.len()
        || !closure[producer_index][retained_index]
        || !closure[producer_index][rematerialized_index]
    {
        return Err(RewriteTransactionError::MissingPrimitivePrecedence);
    }
    if closure[rematerialized_index][retained_index] {
        return Err(RewriteTransactionError::RematerializationWouldCycle);
    }

    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = [
        FusionPreconditionKind::RematerializedValueHasSingleProducer,
        FusionPreconditionKind::RematerializedValueHasTwoConsumers,
        FusionPreconditionKind::RematerializationProducerPrecedesConsumers,
        FusionPreconditionKind::RematerializationSerializationAcyclic,
        FusionPreconditionKind::RematerializedValueNotObservable,
    ]
    .into_iter()
    .map(|kind| checked_precondition(kind, source_dataflow))
    .collect();
    let classes = BTreeSet::from([
        TransformationClass::Scheduling,
        TransformationClass::Structural,
        TransformationClass::Storage,
    ]);
    let manifest = fusion_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let mut selection = BTreeSet::from([
        RewriteNodeId::Action(producer),
        RewriteNodeId::Action(retained_consumer),
        RewriteNodeId::Action(rematerialized_consumer),
        RewriteNodeId::LogicalStore(value),
        RewriteNodeId::Access(producer_access.id),
    ]);
    for access in consumers {
        selection.insert(RewriteNodeId::Access(access.id));
    }
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation: RewriteOperation::RematerializeValue {
            producer,
            retained_consumer,
            rematerialized_consumer,
            value,
        },
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

pub fn propose_transpose_layout_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    let container = source
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(RewriteTransactionError::UnknownIntermediate(value))?;
    let [rows, columns] = container.shape.as_slice() else {
        return Err(RewriteTransactionError::LayoutValueNotRankTwo);
    };
    if container.materialization.is_none() {
        return Err(RewriteTransactionError::LayoutValueNotMaterialized);
    }
    if container.role != ContainerRole::Intermediate {
        return Err(RewriteTransactionError::LayoutValueNotIntermediate);
    }
    let elements = rows
        .checked_mul(*columns)
        .ok_or(RewriteTransactionError::LayoutExtentOverflow)?;
    if elements > 1_000_000 {
        return Err(RewriteTransactionError::LayoutExtentTooLarge);
    }
    let boundary = source
        .accesses
        .iter()
        .filter(|access| access.container == value)
        .collect::<Vec<_>>();
    if boundary.is_empty() {
        return Err(RewriteTransactionError::LayoutBoundaryEmpty);
    }

    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = [
        FusionPreconditionKind::LayoutValueRankTwo,
        FusionPreconditionKind::LayoutValueMaterialized,
        FusionPreconditionKind::LayoutValueIntermediate,
        FusionPreconditionKind::LayoutBoundaryNonempty,
        FusionPreconditionKind::LayoutTransposeBijective,
    ]
    .into_iter()
    .map(|kind| checked_layout_precondition(kind, source_dataflow, value))
    .collect();
    let classes = BTreeSet::from([TransformationClass::PlacementAndLayout]);
    let manifest = layout_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let mut selection = BTreeSet::from([RewriteNodeId::LogicalStore(value)]);
    for access in boundary {
        selection.insert(RewriteNodeId::Access(access.id));
        selection.insert(RewriteNodeId::Action(access.action));
    }
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation: RewriteOperation::TransposeLayout { value },
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

#[allow(clippy::too_many_arguments)]
pub fn propose_placement_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    layout: Digest,
    store_capacity_bytes: u64,
    offset_bytes: u64,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    if layout == Digest::ZERO {
        return Err(RewriteTransactionError::MissingLayoutIdentity);
    }
    if store_capacity_bytes == 0 {
        return Err(RewriteTransactionError::PlacementCapacityZero);
    }
    let container = source
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(RewriteTransactionError::UnknownIntermediate(value))?;
    let [rows, columns] = container.shape.as_slice() else {
        return Err(RewriteTransactionError::PlacementValueUnsupported);
    };
    if container.role != ContainerRole::Intermediate
        || container.materialization.is_none()
        || container.element != "f64"
    {
        return Err(RewriteTransactionError::PlacementValueUnsupported);
    }
    if !offset_bytes.is_multiple_of(8) {
        return Err(RewriteTransactionError::PlacementMisaligned);
    }
    let footprint = rows
        .checked_mul(*columns)
        .and_then(|elements| elements.checked_mul(8))
        .ok_or(RewriteTransactionError::LayoutExtentOverflow)?;
    let end = offset_bytes
        .checked_add(footprint)
        .ok_or(RewriteTransactionError::LayoutExtentOverflow)?;
    if end > store_capacity_bytes {
        return Err(RewriteTransactionError::PlacementOutOfCapacity);
    }
    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = [
        FusionPreconditionKind::PlacementConsumesLayout,
        FusionPreconditionKind::PlacementValueMatchesLayout,
        FusionPreconditionKind::PlacementAligned,
        FusionPreconditionKind::PlacementFitsStore,
    ]
    .into_iter()
    .map(|kind| {
        checked_placement_precondition(
            kind,
            source_dataflow,
            value,
            layout,
            store_capacity_bytes,
            offset_bytes,
        )
    })
    .collect();
    let classes = BTreeSet::from([TransformationClass::PlacementAndLayout]);
    let manifest = placement_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let mut selection = BTreeSet::from([RewriteNodeId::LogicalStore(value)]);
    for access in source
        .accesses
        .iter()
        .filter(|access| access.container == value)
    {
        selection.insert(RewriteNodeId::Access(access.id));
        selection.insert(RewriteNodeId::Action(access.action));
    }
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation: RewriteOperation::PlaceLayout {
            value,
            layout,
            store_capacity_bytes,
            offset_bytes,
        },
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

#[allow(clippy::too_many_arguments)]
pub fn propose_transfer_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    placement: Digest,
    destination_capacity_bytes: u64,
    destination_offset_bytes: u64,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    if placement == Digest::ZERO {
        return Err(RewriteTransactionError::MissingPlacementIdentity);
    }
    if destination_capacity_bytes == 0 {
        return Err(RewriteTransactionError::TransferCapacityZero);
    }
    let container = source
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(RewriteTransactionError::UnknownIntermediate(value))?;
    let [rows, columns] = container.shape.as_slice() else {
        return Err(RewriteTransactionError::TransferValueUnsupported);
    };
    if container.role != ContainerRole::Intermediate
        || container.materialization.is_none()
        || container.element != "f64"
    {
        return Err(RewriteTransactionError::TransferValueUnsupported);
    }
    if !destination_offset_bytes.is_multiple_of(8) {
        return Err(RewriteTransactionError::TransferMisaligned);
    }
    let footprint = rows
        .checked_mul(*columns)
        .and_then(|elements| elements.checked_mul(8))
        .ok_or(RewriteTransactionError::LayoutExtentOverflow)?;
    let end = destination_offset_bytes
        .checked_add(footprint)
        .ok_or(RewriteTransactionError::LayoutExtentOverflow)?;
    if end > destination_capacity_bytes {
        return Err(RewriteTransactionError::TransferOutOfCapacity);
    }
    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = [
        FusionPreconditionKind::TransferConsumesPlacement,
        FusionPreconditionKind::TransferValueMatchesPlacement,
        FusionPreconditionKind::TransferDestinationAligned,
        FusionPreconditionKind::TransferDestinationFitsStore,
    ]
    .into_iter()
    .map(|kind| {
        checked_transfer_precondition(
            kind,
            source_dataflow,
            value,
            placement,
            destination_capacity_bytes,
            destination_offset_bytes,
        )
    })
    .collect();
    let classes = BTreeSet::from([TransformationClass::PlacementAndLayout]);
    let manifest = transfer_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let mut selection = BTreeSet::from([RewriteNodeId::LogicalStore(value)]);
    for access in source
        .accesses
        .iter()
        .filter(|access| access.container == value)
    {
        selection.insert(RewriteNodeId::Access(access.id));
        selection.insert(RewriteNodeId::Action(access.action));
    }
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation: RewriteOperation::TransferPlacement {
            value,
            placement,
            destination_capacity_bytes,
            destination_offset_bytes,
        },
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

#[allow(clippy::too_many_arguments)]
pub fn propose_partition_transfer_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    placement: Digest,
    partition_count: u64,
    relay_capacity_bytes: u64,
    destination_capacity_bytes: u64,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    if placement == Digest::ZERO {
        return Err(RewriteTransactionError::MissingPlacementIdentity);
    }
    if partition_count < 2 {
        return Err(RewriteTransactionError::InvalidPartitionCount);
    }
    if relay_capacity_bytes == 0 || destination_capacity_bytes == 0 {
        return Err(RewriteTransactionError::PartitionCapacityZero);
    }
    let container = source
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(RewriteTransactionError::UnknownIntermediate(value))?;
    let [rows, columns] = container.shape.as_slice() else {
        return Err(RewriteTransactionError::TransferValueUnsupported);
    };
    if container.role != ContainerRole::Intermediate
        || container.materialization.is_none()
        || container.element != "f64"
    {
        return Err(RewriteTransactionError::TransferValueUnsupported);
    }
    let elements = rows
        .checked_mul(*columns)
        .ok_or(RewriteTransactionError::LayoutExtentOverflow)?;
    if elements % partition_count != 0 {
        return Err(RewriteTransactionError::PartitionExtentNotDivisible);
    }
    let footprint = elements
        .checked_mul(8)
        .ok_or(RewriteTransactionError::LayoutExtentOverflow)?;
    if footprint > relay_capacity_bytes {
        return Err(RewriteTransactionError::PartitionRelayOutOfCapacity);
    }
    if footprint > destination_capacity_bytes {
        return Err(RewriteTransactionError::PartitionDestinationOutOfCapacity);
    }
    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = [
        FusionPreconditionKind::PartitionConsumesPlacement,
        FusionPreconditionKind::PartitionCountNontrivial,
        FusionPreconditionKind::PartitionExtentDivisible,
        FusionPreconditionKind::PartitionRelayFitsStore,
        FusionPreconditionKind::PartitionDestinationFitsStore,
    ]
    .into_iter()
    .map(|kind| {
        checked_partition_precondition(
            kind,
            source_dataflow,
            value,
            placement,
            partition_count,
            relay_capacity_bytes,
            destination_capacity_bytes,
        )
    })
    .collect();
    let classes = BTreeSet::from([TransformationClass::PlacementAndLayout]);
    let manifest = transfer_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let mut selection = BTreeSet::from([RewriteNodeId::LogicalStore(value)]);
    for access in source
        .accesses
        .iter()
        .filter(|access| access.container == value)
    {
        selection.insert(RewriteNodeId::Access(access.id));
        selection.insert(RewriteNodeId::Action(access.action));
    }
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation: RewriteOperation::PartitionPlacement {
            value,
            placement,
            partition_count,
            relay_capacity_bytes,
            destination_capacity_bytes,
        },
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

pub fn propose_partition_path_transfer_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    placement: Digest,
    partition_count: u64,
    path: Digest,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if path == Digest::ZERO {
        return Err(RewriteTransactionError::MissingPathIdentity);
    }
    let base = propose_partition_transfer_transaction(
        name,
        source,
        value,
        placement,
        partition_count,
        u64::MAX,
        u64::MAX,
    )?;
    let source_dataflow = base.source_dataflow;
    let preconditions = [
        FusionPreconditionKind::PartitionConsumesPlacement,
        FusionPreconditionKind::PartitionCountNontrivial,
        FusionPreconditionKind::PartitionExtentDivisible,
        FusionPreconditionKind::PartitionConsumesPath,
    ]
    .into_iter()
    .map(|kind| {
        checked_partition_path_precondition(
            kind,
            source_dataflow,
            value,
            placement,
            partition_count,
            path,
        )
    })
    .collect();
    let mut manifest = base.manifest;
    manifest.retained.insert(RewriteArtifact::PhysicalPath);
    let mut transaction = RewriteTransaction {
        schema: base.schema,
        id: Digest::ZERO,
        name: base.name,
        source_dataflow,
        operation: RewriteOperation::PartitionPlacementPath {
            value,
            placement,
            partition_count,
            path,
        },
        selection: base.selection,
        preconditions,
        classes: base.classes,
        manifest,
        open_obligations: base.open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

pub fn propose_transfer_schedule_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    movement: Digest,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if name.trim().is_empty() {
        return Err(RewriteTransactionError::EmptyName);
    }
    project_rewrite_graph(source).map_err(|_| RewriteTransactionError::InvalidSourceProjection)?;
    if movement == Digest::ZERO {
        return Err(RewriteTransactionError::MissingMovementIdentity);
    }
    let container = source
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value && container.materialization.is_some())
        .ok_or(RewriteTransactionError::TransferValueUnsupported)?;
    if container.role != ContainerRole::Intermediate {
        return Err(RewriteTransactionError::TransferValueUnsupported);
    }
    let producer_count = source
        .accesses
        .iter()
        .filter(|access| {
            access.container == value
                && matches!(access.kind, AccessKind::Write | AccessKind::Update(_))
        })
        .count();
    if producer_count == 0 {
        return Err(RewriteTransactionError::ScheduleValueMissingProducer);
    }
    let consumer_count = source
        .accesses
        .iter()
        .filter(|access| access.container == value && access.kind == AccessKind::Read)
        .count();
    if consumer_count == 0 {
        return Err(RewriteTransactionError::ScheduleValueMissingConsumer);
    }
    let source_dataflow = dataflow_graph_fingerprint(source);
    let preconditions = [
        FusionPreconditionKind::ScheduleConsumesMovement,
        FusionPreconditionKind::ScheduleValueHasProducer,
        FusionPreconditionKind::ScheduleValueHasConsumer,
    ]
    .into_iter()
    .map(|kind| checked_schedule_precondition(kind, source_dataflow, value, movement))
    .collect();
    let classes = BTreeSet::from([TransformationClass::Scheduling]);
    let manifest = scheduling_manifest(&classes);
    let mut open_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
    ]);
    open_obligations.extend(
        manifest
            .invalidated
            .iter()
            .copied()
            .map(RewriteObligation::RebuildArtifact),
    );
    open_obligations.extend(
        manifest
            .components
            .iter()
            .copied()
            .map(RewriteObligation::RebuildComponent),
    );
    let mut selection = BTreeSet::from([RewriteNodeId::LogicalStore(value)]);
    for access in source
        .accesses
        .iter()
        .filter(|access| access.container == value)
    {
        selection.insert(RewriteNodeId::Access(access.id));
        selection.insert(RewriteNodeId::Action(access.action));
    }
    let mut transaction = RewriteTransaction {
        schema: REWRITE_TRANSACTION_SCHEMA,
        id: Digest::ZERO,
        name: name.to_owned(),
        source_dataflow,
        operation: RewriteOperation::ScheduleTransfer { value, movement },
        selection,
        preconditions,
        classes,
        manifest,
        open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

pub fn propose_partition_transfer_schedule_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    movement: Digest,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    let base = propose_transfer_schedule_transaction(name, source, value, movement)?;
    let mut transaction = RewriteTransaction {
        schema: base.schema,
        id: Digest::ZERO,
        name: base.name,
        source_dataflow: base.source_dataflow,
        operation: RewriteOperation::SchedulePartitionTransfer { value, movement },
        selection: base.selection,
        preconditions: base.preconditions,
        classes: base.classes,
        manifest: base.manifest,
        open_obligations: base.open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

#[allow(clippy::too_many_arguments)]
pub fn propose_partition_service_model_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    schedule: Digest,
    startup_numerator: u64,
    startup_denominator: u64,
    payload_bytes: u64,
    time_units: u64,
    exclusive: bool,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if schedule == Digest::ZERO {
        return Err(RewriteTransactionError::MissingScheduleIdentity);
    }
    if startup_denominator == 0 {
        return Err(RewriteTransactionError::InvalidServiceTime);
    }
    if payload_bytes == 0 || time_units == 0 {
        return Err(RewriteTransactionError::InvalidServiceRate);
    }
    let base = propose_transfer_schedule_transaction(name, source, value, schedule)?;
    let source_dataflow = base.source_dataflow;
    let preconditions = [
        FusionPreconditionKind::ModelConsumesSchedule,
        FusionPreconditionKind::ModelValidStartup,
        FusionPreconditionKind::ModelPositiveRate,
    ]
    .into_iter()
    .map(|kind| {
        checked_service_precondition(
            kind,
            source_dataflow,
            value,
            schedule,
            startup_numerator,
            startup_denominator,
            payload_bytes,
            time_units,
            exclusive,
        )
    })
    .collect();
    let mut transaction = RewriteTransaction {
        schema: base.schema,
        id: Digest::ZERO,
        name: base.name,
        source_dataflow,
        operation: RewriteOperation::ModelPartitionService {
            value,
            schedule,
            startup_numerator,
            startup_denominator,
            payload_bytes,
            time_units,
            exclusive,
        },
        selection: base.selection,
        preconditions,
        classes: base.classes,
        manifest: base.manifest,
        open_obligations: base.open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

pub fn propose_calibrated_partition_service_model_transaction(
    name: &str,
    source: &DataflowGraph,
    value: DataContainerId,
    schedule: Digest,
    calibration: Digest,
) -> Result<RewriteTransaction, RewriteTransactionError> {
    if schedule == Digest::ZERO {
        return Err(RewriteTransactionError::MissingScheduleIdentity);
    }
    if calibration == Digest::ZERO {
        return Err(RewriteTransactionError::MissingCalibrationIdentity);
    }
    let base = propose_transfer_schedule_transaction(name, source, value, schedule)?;
    let source_dataflow = base.source_dataflow;
    let preconditions = [
        FusionPreconditionKind::ModelConsumesSchedule,
        FusionPreconditionKind::ModelConsumesCalibration,
    ]
    .into_iter()
    .map(|kind| {
        checked_calibrated_service_precondition(kind, source_dataflow, value, schedule, calibration)
    })
    .collect();
    let mut manifest = base.manifest;
    manifest.retained.insert(RewriteArtifact::CalibrationRecord);
    let mut transaction = RewriteTransaction {
        schema: base.schema,
        id: Digest::ZERO,
        name: base.name,
        source_dataflow,
        operation: RewriteOperation::ModelCalibratedPartitionService {
            value,
            schedule,
            calibration,
        },
        selection: base.selection,
        preconditions,
        classes: base.classes,
        manifest,
        open_obligations: base.open_obligations,
    };
    transaction.id = rewrite_transaction_fingerprint(&transaction);
    Ok(transaction)
}

pub fn audit_rewrite_transaction(
    transaction: &RewriteTransaction,
    source: &DataflowGraph,
) -> Result<(), RewriteTransactionError> {
    if transaction.source_dataflow != dataflow_graph_fingerprint(source) {
        return Err(RewriteTransactionError::StaleSource);
    }
    let expected = match transaction.operation {
        RewriteOperation::FuseActions {
            predecessor,
            successor,
            intermediate,
        } => propose_fusion_transaction(
            &transaction.name,
            source,
            predecessor,
            successor,
            intermediate,
        )?,
        RewriteOperation::TileAdd { action, count } => {
            propose_add_tiling_transaction(&transaction.name, source, action, count)?
        }
        RewriteOperation::RematerializeValue {
            producer,
            retained_consumer,
            rematerialized_consumer,
            value,
        } => propose_rematerialization_transaction(
            &transaction.name,
            source,
            producer,
            retained_consumer,
            rematerialized_consumer,
            value,
        )?,
        RewriteOperation::TransposeLayout { value } => {
            propose_transpose_layout_transaction(&transaction.name, source, value)?
        }
        RewriteOperation::PlaceLayout {
            value,
            layout,
            store_capacity_bytes,
            offset_bytes,
        } => propose_placement_transaction(
            &transaction.name,
            source,
            value,
            layout,
            store_capacity_bytes,
            offset_bytes,
        )?,
        RewriteOperation::TransferPlacement {
            value,
            placement,
            destination_capacity_bytes,
            destination_offset_bytes,
        } => propose_transfer_transaction(
            &transaction.name,
            source,
            value,
            placement,
            destination_capacity_bytes,
            destination_offset_bytes,
        )?,
        RewriteOperation::PartitionPlacement {
            value,
            placement,
            partition_count,
            relay_capacity_bytes,
            destination_capacity_bytes,
        } => propose_partition_transfer_transaction(
            &transaction.name,
            source,
            value,
            placement,
            partition_count,
            relay_capacity_bytes,
            destination_capacity_bytes,
        )?,
        RewriteOperation::PartitionPlacementPath {
            value,
            placement,
            partition_count,
            path,
        } => propose_partition_path_transfer_transaction(
            &transaction.name,
            source,
            value,
            placement,
            partition_count,
            path,
        )?,
        RewriteOperation::ScheduleTransfer { value, movement } => {
            propose_transfer_schedule_transaction(&transaction.name, source, value, movement)?
        }
        RewriteOperation::SchedulePartitionTransfer { value, movement } => {
            propose_partition_transfer_schedule_transaction(
                &transaction.name,
                source,
                value,
                movement,
            )?
        }
        RewriteOperation::ModelPartitionService {
            value,
            schedule,
            startup_numerator,
            startup_denominator,
            payload_bytes,
            time_units,
            exclusive,
        } => propose_partition_service_model_transaction(
            &transaction.name,
            source,
            value,
            schedule,
            startup_numerator,
            startup_denominator,
            payload_bytes,
            time_units,
            exclusive,
        )?,
        RewriteOperation::ModelCalibratedPartitionService {
            value,
            schedule,
            calibration,
        } => propose_calibrated_partition_service_model_transaction(
            &transaction.name,
            source,
            value,
            schedule,
            calibration,
        )?,
    };
    if *transaction != expected || transaction.id != rewrite_transaction_fingerprint(transaction) {
        return Err(RewriteTransactionError::NonCanonicalTransaction);
    }
    Ok(())
}

#[must_use]
pub fn dump_rewrite_transaction(transaction: &RewriteTransaction) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "REWRITE TRANSACTION {}", transaction.name);
    let _ = writeln!(output, "schema: {}", transaction.schema);
    let _ = writeln!(output, "id: {}", transaction.id);
    let _ = writeln!(output, "source_dataflow: {}", transaction.source_dataflow);
    let _ = writeln!(output, "operation: {:?}", transaction.operation);
    let _ = writeln!(output, "selection: {:?}", transaction.selection);
    let _ = writeln!(output, "classes: {:?}", transaction.classes);
    let _ = writeln!(output, "retained: {:?}", transaction.manifest.retained);
    let _ = writeln!(
        output,
        "invalidated: {:?}",
        transaction.manifest.invalidated
    );
    let _ = writeln!(
        output,
        "rebuild_components: {:?}",
        transaction.manifest.components
    );
    let _ = writeln!(
        output,
        "checked_preconditions: {}",
        transaction.preconditions.len()
    );
    let _ = writeln!(
        output,
        "open_obligations: {:?}",
        transaction.open_obligations
    );
    let _ = writeln!(output, "application_status: not-applied");
    output
}

fn checked_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

fn checked_tiling_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    count: u64,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("tile_count", count);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

fn checked_layout_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("layout_value", u64::from(value.0));
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

#[allow(clippy::too_many_arguments)]
fn checked_placement_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
    layout: Digest,
    capacity: u64,
    offset: u64,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("value", u64::from(value.0));
    bytes.field_digest("layout", layout);
    bytes.field_u64("capacity", capacity);
    bytes.field_u64("offset", offset);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

#[allow(clippy::too_many_arguments)]
fn checked_transfer_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
    placement: Digest,
    capacity: u64,
    offset: u64,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("value", u64::from(value.0));
    bytes.field_digest("placement", placement);
    bytes.field_u64("destination_capacity", capacity);
    bytes.field_u64("destination_offset", offset);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

#[allow(clippy::too_many_arguments)]
fn checked_partition_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
    placement: Digest,
    partition_count: u64,
    relay_capacity: u64,
    destination_capacity: u64,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("value", u64::from(value.0));
    bytes.field_digest("placement", placement);
    bytes.field_u64("partition_count", partition_count);
    bytes.field_u64("relay_capacity", relay_capacity);
    bytes.field_u64("destination_capacity", destination_capacity);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

fn checked_partition_path_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
    placement: Digest,
    partition_count: u64,
    path: Digest,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("value", u64::from(value.0));
    bytes.field_digest("placement", placement);
    bytes.field_u64("partition_count", partition_count);
    bytes.field_digest("path", path);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

fn checked_schedule_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
    movement: Digest,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("value", u64::from(value.0));
    bytes.field_digest("movement", movement);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

#[allow(clippy::too_many_arguments)]
fn checked_service_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
    schedule: Digest,
    startup_numerator: u64,
    startup_denominator: u64,
    payload_bytes: u64,
    time_units: u64,
    exclusive: bool,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("value", u64::from(value.0));
    bytes.field_digest("schedule", schedule);
    bytes.field_u64("startup_numerator", startup_numerator);
    bytes.field_u64("startup_denominator", startup_denominator);
    bytes.field_u64("payload_bytes", payload_bytes);
    bytes.field_u64("time_units", time_units);
    bytes.field_bool("exclusive", exclusive);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

fn checked_calibrated_service_precondition(
    kind: FusionPreconditionKind,
    source: Digest,
    value: DataContainerId,
    schedule: Digest,
    calibration: Digest,
) -> CheckedRewritePrecondition {
    let mut bytes = CanonicalBytes::new("ritl.rewrite.precondition/1");
    bytes.field_str("kind", fusion_precondition_name(kind));
    bytes.field_digest("source", source);
    bytes.field_u64("value", u64::from(value.0));
    bytes.field_digest("schedule", schedule);
    bytes.field_digest("calibration", calibration);
    CheckedRewritePrecondition {
        kind,
        witness: bytes.finish(),
    }
}

fn fusion_manifest(classes: &BTreeSet<TransformationClass>) -> RebuildManifest {
    RebuildManifest {
        retained: BTreeSet::from([
            RewriteArtifact::SemanticTarget,
            RewriteArtifact::InputDomain,
            RewriteArtifact::ParameterSet,
            RewriteArtifact::NumericalContract,
        ]),
        invalidated: BTreeSet::from([
            RewriteArtifact::ExecutionGraph,
            RewriteArtifact::DataflowGraph,
            RewriteArtifact::RewriteProjection,
            RewriteArtifact::MaterializationPlan,
            RewriteArtifact::SafetyCertificate,
            RewriteArtifact::SemanticRefinementCertificate,
            RewriteArtifact::ResourceLedger,
            RewriteArtifact::Schedule,
            RewriteArtifact::MachineBinding,
            RewriteArtifact::BackendArtifact,
            RewriteArtifact::MeasurementRecord,
        ]),
        components: required_rebuild_components(classes),
    }
}

fn layout_manifest(classes: &BTreeSet<TransformationClass>) -> RebuildManifest {
    RebuildManifest {
        retained: BTreeSet::from([
            RewriteArtifact::SemanticTarget,
            RewriteArtifact::InputDomain,
            RewriteArtifact::ParameterSet,
            RewriteArtifact::NumericalContract,
            RewriteArtifact::ExecutionGraph,
            RewriteArtifact::DataflowGraph,
            RewriteArtifact::RewriteProjection,
            RewriteArtifact::MaterializationPlan,
            RewriteArtifact::SafetyCertificate,
            RewriteArtifact::SemanticRefinementCertificate,
        ]),
        invalidated: BTreeSet::from([
            RewriteArtifact::LayoutPlan,
            RewriteArtifact::ResourceLedger,
            RewriteArtifact::Schedule,
            RewriteArtifact::MachineBinding,
            RewriteArtifact::BackendArtifact,
            RewriteArtifact::MeasurementRecord,
        ]),
        components: required_rebuild_components(classes),
    }
}

fn placement_manifest(classes: &BTreeSet<TransformationClass>) -> RebuildManifest {
    RebuildManifest {
        retained: BTreeSet::from([
            RewriteArtifact::SemanticTarget,
            RewriteArtifact::InputDomain,
            RewriteArtifact::ParameterSet,
            RewriteArtifact::NumericalContract,
            RewriteArtifact::ExecutionGraph,
            RewriteArtifact::DataflowGraph,
            RewriteArtifact::RewriteProjection,
            RewriteArtifact::MaterializationPlan,
            RewriteArtifact::SafetyCertificate,
            RewriteArtifact::SemanticRefinementCertificate,
            RewriteArtifact::LayoutPlan,
        ]),
        invalidated: BTreeSet::from([
            RewriteArtifact::ResourceLedger,
            RewriteArtifact::Schedule,
            RewriteArtifact::MachineBinding,
            RewriteArtifact::BackendArtifact,
            RewriteArtifact::MeasurementRecord,
        ]),
        components: required_rebuild_components(classes),
    }
}

fn transfer_manifest(classes: &BTreeSet<TransformationClass>) -> RebuildManifest {
    placement_manifest(classes)
}

fn scheduling_manifest(classes: &BTreeSet<TransformationClass>) -> RebuildManifest {
    RebuildManifest {
        retained: BTreeSet::from([
            RewriteArtifact::SemanticTarget,
            RewriteArtifact::InputDomain,
            RewriteArtifact::ParameterSet,
            RewriteArtifact::NumericalContract,
            RewriteArtifact::ExecutionGraph,
            RewriteArtifact::DataflowGraph,
            RewriteArtifact::RewriteProjection,
            RewriteArtifact::MaterializationPlan,
            RewriteArtifact::SafetyCertificate,
            RewriteArtifact::SemanticRefinementCertificate,
            RewriteArtifact::LayoutPlan,
        ]),
        invalidated: BTreeSet::from([
            RewriteArtifact::ResourceLedger,
            RewriteArtifact::Schedule,
            RewriteArtifact::MachineBinding,
            RewriteArtifact::BackendArtifact,
            RewriteArtifact::MeasurementRecord,
        ]),
        components: required_rebuild_components(classes),
    }
}

fn rewrite_transaction_fingerprint(transaction: &RewriteTransaction) -> Digest {
    let mut bytes = CanonicalBytes::new(REWRITE_TRANSACTION_SCHEMA);
    bytes.field_str("name", &transaction.name);
    bytes.field_digest("source_dataflow", transaction.source_dataflow);
    match transaction.operation {
        RewriteOperation::FuseActions {
            predecessor,
            successor,
            intermediate,
        } => {
            bytes.field_str("operation", "fuse-actions");
            bytes.field_u64("predecessor", u64::from(predecessor.0));
            bytes.field_u64("successor", u64::from(successor.0));
            bytes.field_u64("intermediate", u64::from(intermediate.0));
        }
        RewriteOperation::TileAdd { action, count } => {
            bytes.field_str("operation", "tile-add");
            bytes.field_u64("action", u64::from(action.0));
            bytes.field_u64("tile_count", count);
        }
        RewriteOperation::RematerializeValue {
            producer,
            retained_consumer,
            rematerialized_consumer,
            value,
        } => {
            bytes.field_str("operation", "rematerialize-value");
            bytes.field_u64("producer", u64::from(producer.0));
            bytes.field_u64("retained_consumer", u64::from(retained_consumer.0));
            bytes.field_u64(
                "rematerialized_consumer",
                u64::from(rematerialized_consumer.0),
            );
            bytes.field_u64("value", u64::from(value.0));
        }
        RewriteOperation::TransposeLayout { value } => {
            bytes.field_str("operation", "transpose-layout");
            bytes.field_u64("value", u64::from(value.0));
        }
        RewriteOperation::PlaceLayout {
            value,
            layout,
            store_capacity_bytes,
            offset_bytes,
        } => {
            bytes.field_str("operation", "place-layout");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("layout", layout);
            bytes.field_u64("store_capacity_bytes", store_capacity_bytes);
            bytes.field_u64("offset_bytes", offset_bytes);
        }
        RewriteOperation::TransferPlacement {
            value,
            placement,
            destination_capacity_bytes,
            destination_offset_bytes,
        } => {
            bytes.field_str("operation", "transfer-placement");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("placement", placement);
            bytes.field_u64("destination_capacity_bytes", destination_capacity_bytes);
            bytes.field_u64("destination_offset_bytes", destination_offset_bytes);
        }
        RewriteOperation::PartitionPlacement {
            value,
            placement,
            partition_count,
            relay_capacity_bytes,
            destination_capacity_bytes,
        } => {
            bytes.field_str("operation", "partition-placement");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("placement", placement);
            bytes.field_u64("partition_count", partition_count);
            bytes.field_u64("relay_capacity_bytes", relay_capacity_bytes);
            bytes.field_u64("destination_capacity_bytes", destination_capacity_bytes);
        }
        RewriteOperation::PartitionPlacementPath {
            value,
            placement,
            partition_count,
            path,
        } => {
            bytes.field_str("operation", "partition-placement-path");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("placement", placement);
            bytes.field_u64("partition_count", partition_count);
            bytes.field_digest("path", path);
        }
        RewriteOperation::ScheduleTransfer { value, movement } => {
            bytes.field_str("operation", "schedule-transfer");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("movement", movement);
        }
        RewriteOperation::SchedulePartitionTransfer { value, movement } => {
            bytes.field_str("operation", "schedule-partition-transfer");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("movement", movement);
        }
        RewriteOperation::ModelPartitionService {
            value,
            schedule,
            startup_numerator,
            startup_denominator,
            payload_bytes,
            time_units,
            exclusive,
        } => {
            bytes.field_str("operation", "model-partition-service");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("schedule", schedule);
            bytes.field_u64("startup_numerator", startup_numerator);
            bytes.field_u64("startup_denominator", startup_denominator);
            bytes.field_u64("payload_bytes", payload_bytes);
            bytes.field_u64("time_units", time_units);
            bytes.field_bool("exclusive", exclusive);
        }
        RewriteOperation::ModelCalibratedPartitionService {
            value,
            schedule,
            calibration,
        } => {
            bytes.field_str("operation", "model-calibrated-partition-service");
            bytes.field_u64("value", u64::from(value.0));
            bytes.field_digest("schedule", schedule);
            bytes.field_digest("calibration", calibration);
        }
    }
    for (index, node) in transaction.selection.iter().enumerate() {
        bytes.field_str(&format!("selection.{index}"), &format!("{node:?}"));
    }
    for (index, precondition) in transaction.preconditions.iter().enumerate() {
        bytes.field_str(
            &format!("precondition.{index}.kind"),
            fusion_precondition_name(precondition.kind),
        );
        bytes.field_digest(
            &format!("precondition.{index}.witness"),
            precondition.witness,
        );
    }
    for (index, class) in transaction.classes.iter().enumerate() {
        bytes.field_str(&format!("class.{index}"), &class.to_string());
    }
    for (index, artifact) in transaction.manifest.retained.iter().enumerate() {
        bytes.field_str(
            &format!("retained.{index}"),
            rewrite_artifact_name(*artifact),
        );
    }
    for (index, artifact) in transaction.manifest.invalidated.iter().enumerate() {
        bytes.field_str(
            &format!("invalidated.{index}"),
            rewrite_artifact_name(*artifact),
        );
    }
    for (index, component) in transaction.manifest.components.iter().enumerate() {
        bytes.field_str(&format!("component.{index}"), &component.to_string());
    }
    for (index, obligation) in transaction.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("obligation.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}

const fn fusion_precondition_name(kind: FusionPreconditionKind) -> &'static str {
    match kind {
        FusionPreconditionKind::DistinctActions => "distinct-actions",
        FusionPreconditionKind::PrimitivePrecedence => "primitive-precedence",
        FusionPreconditionKind::IntermediateProducedByPredecessor => {
            "intermediate-produced-by-predecessor"
        }
        FusionPreconditionKind::IntermediateConsumedBySuccessor => {
            "intermediate-consumed-by-successor"
        }
        FusionPreconditionKind::SingleProducer => "single-producer",
        FusionPreconditionKind::SingleConsumer => "single-consumer",
        FusionPreconditionKind::IntermediateNotObservableOutput => "intermediate-not-output",
        FusionPreconditionKind::TileCountNontrivial => "tile-count-nontrivial",
        FusionPreconditionKind::TileActionHasTwoInputs => "tile-action-has-two-inputs",
        FusionPreconditionKind::TileActionHasSingleOutput => "tile-action-has-single-output",
        FusionPreconditionKind::TileOutputExtentDivisible => "tile-output-extent-divisible",
        FusionPreconditionKind::RematerializedValueHasSingleProducer => {
            "rematerialized-value-has-single-producer"
        }
        FusionPreconditionKind::RematerializedValueHasTwoConsumers => {
            "rematerialized-value-has-two-consumers"
        }
        FusionPreconditionKind::RematerializationProducerPrecedesConsumers => {
            "rematerialization-producer-precedes-consumers"
        }
        FusionPreconditionKind::RematerializationSerializationAcyclic => {
            "rematerialization-serialization-acyclic"
        }
        FusionPreconditionKind::RematerializedValueNotObservable => {
            "rematerialized-value-not-observable"
        }
        FusionPreconditionKind::LayoutValueRankTwo => "layout-value-rank-two",
        FusionPreconditionKind::LayoutValueMaterialized => "layout-value-materialized",
        FusionPreconditionKind::LayoutValueIntermediate => "layout-value-intermediate",
        FusionPreconditionKind::LayoutBoundaryNonempty => "layout-boundary-nonempty",
        FusionPreconditionKind::LayoutTransposeBijective => "layout-transpose-bijective",
        FusionPreconditionKind::PlacementConsumesLayout => "placement-consumes-layout",
        FusionPreconditionKind::PlacementValueMatchesLayout => "placement-value-matches-layout",
        FusionPreconditionKind::PlacementAligned => "placement-aligned",
        FusionPreconditionKind::PlacementFitsStore => "placement-fits-store",
        FusionPreconditionKind::TransferConsumesPlacement => "transfer-consumes-placement",
        FusionPreconditionKind::TransferValueMatchesPlacement => "transfer-value-matches-placement",
        FusionPreconditionKind::TransferDestinationAligned => "transfer-destination-aligned",
        FusionPreconditionKind::TransferDestinationFitsStore => "transfer-destination-fits-store",
        FusionPreconditionKind::PartitionConsumesPlacement => "partition-consumes-placement",
        FusionPreconditionKind::PartitionCountNontrivial => "partition-count-nontrivial",
        FusionPreconditionKind::PartitionExtentDivisible => "partition-extent-divisible",
        FusionPreconditionKind::PartitionRelayFitsStore => "partition-relay-fits-store",
        FusionPreconditionKind::PartitionDestinationFitsStore => "partition-destination-fits-store",
        FusionPreconditionKind::PartitionConsumesPath => "partition-consumes-path",
        FusionPreconditionKind::ScheduleConsumesMovement => "schedule-consumes-movement",
        FusionPreconditionKind::ScheduleValueHasProducer => "schedule-value-has-producer",
        FusionPreconditionKind::ScheduleValueHasConsumer => "schedule-value-has-consumer",
        FusionPreconditionKind::ModelConsumesSchedule => "model-consumes-schedule",
        FusionPreconditionKind::ModelValidStartup => "model-valid-startup",
        FusionPreconditionKind::ModelPositiveRate => "model-positive-rate",
        FusionPreconditionKind::ModelConsumesCalibration => "model-consumes-calibration",
    }
}

fn precedence_closure(action_count: usize, edges: &[(ActionId, ActionId)]) -> Vec<Vec<bool>> {
    let mut closure = vec![vec![false; action_count]; action_count];
    for (before, after) in edges {
        if (before.0 as usize) < action_count && (after.0 as usize) < action_count {
            closure[before.0 as usize][after.0 as usize] = true;
        }
    }
    for middle in 0..action_count {
        for before in 0..action_count {
            for after in 0..action_count {
                closure[before][after] |= closure[before][middle] && closure[middle][after];
            }
        }
    }
    closure
}

const fn rewrite_artifact_name(artifact: RewriteArtifact) -> &'static str {
    match artifact {
        RewriteArtifact::SemanticTarget => "semantic-target",
        RewriteArtifact::InputDomain => "input-domain",
        RewriteArtifact::ParameterSet => "parameter-set",
        RewriteArtifact::NumericalContract => "numerical-contract",
        RewriteArtifact::ExecutionGraph => "execution-graph",
        RewriteArtifact::DataflowGraph => "dataflow-graph",
        RewriteArtifact::RewriteProjection => "rewrite-projection",
        RewriteArtifact::MaterializationPlan => "materialization-plan",
        RewriteArtifact::SafetyCertificate => "safety-certificate",
        RewriteArtifact::SemanticRefinementCertificate => "semantic-refinement-certificate",
        RewriteArtifact::LayoutPlan => "layout-plan",
        RewriteArtifact::ResourceLedger => "resource-ledger",
        RewriteArtifact::Schedule => "schedule",
        RewriteArtifact::CalibrationRecord => "calibration-record",
        RewriteArtifact::PhysicalPath => "physical-path",
        RewriteArtifact::MachineBinding => "machine-binding",
        RewriteArtifact::BackendArtifact => "backend-artifact",
        RewriteArtifact::MeasurementRecord => "measurement-record",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_dataflow::{lower_declared_geometry, AccessRelationId};
    use ritl_materialization::MaterializationIr;

    fn tiny_cnn() -> DataflowGraph {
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
        lower_declared_geometry(execution, &materialization, &hir.dataflows[0]).unwrap()
    }

    fn fusion_tiling() -> DataflowGraph {
        let source = include_str!("../../../examples/fusion_tiling_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "fusion_tiling_values")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap();
        let materialization = MaterializationIr::from_hir(plan, execution).unwrap();
        ritl_dataflow::lower_registered_kernel_geometry(execution, &materialization).unwrap()
    }

    #[test]
    fn fusion_proposal_is_immutable_complete_and_auditable() {
        let source = tiny_cnn();
        let transaction = propose_fusion_transaction(
            "fuse feature conv and relu",
            &source,
            ActionId(0),
            ActionId(1),
            DataContainerId(3),
        )
        .unwrap();
        assert_ne!(transaction.id(), Digest::ZERO);
        assert_eq!(transaction.schema(), REWRITE_TRANSACTION_SCHEMA);
        assert_eq!(transaction.selection().len(), 5);
        assert_eq!(transaction.preconditions().len(), 7);
        assert!(transaction
            .manifest()
            .retained()
            .contains(&RewriteArtifact::SemanticTarget));
        assert!(transaction
            .manifest()
            .invalidated()
            .contains(&RewriteArtifact::DataflowGraph));
        assert!(transaction
            .manifest()
            .components()
            .contains(&RebuildComponent::Materializations));
        assert!(transaction
            .open_obligations()
            .contains(&RewriteObligation::ComposeSemantics));
        assert!(dump_rewrite_transaction(&transaction).contains("application_status: not-applied"));
        audit_rewrite_transaction(&transaction, &source).unwrap();

        let mut tampered = transaction.clone();
        tampered.id = Digest::ZERO;
        assert_eq!(
            audit_rewrite_transaction(&tampered, &source),
            Err(RewriteTransactionError::NonCanonicalTransaction)
        );

        let mut changed_source = tiny_cnn();
        changed_source.accesses[0].multiplicity = 2;
        assert_eq!(
            audit_rewrite_transaction(&transaction, &changed_source),
            Err(RewriteTransactionError::StaleSource)
        );
    }

    #[test]
    fn fusion_proposal_rejects_wrong_or_shared_intermediate() {
        let source = tiny_cnn();
        assert_eq!(
            propose_fusion_transaction(
                "wrong edge",
                &source,
                ActionId(0),
                ActionId(2),
                DataContainerId(3),
            ),
            Err(RewriteTransactionError::MissingPrimitivePrecedence)
        );
        assert_eq!(
            propose_fusion_transaction(
                "wrong value",
                &source,
                ActionId(0),
                ActionId(1),
                DataContainerId(0),
            ),
            Err(RewriteTransactionError::MissingProducerAccess)
        );

        let mut shared = source;
        let mut duplicate = shared.accesses[3].clone();
        duplicate.id = AccessRelationId(u32::try_from(shared.accesses.len()).unwrap());
        duplicate.action = ActionId(2);
        shared.accesses.push(duplicate);
        assert_eq!(
            propose_fusion_transaction(
                "shared value",
                &shared,
                ActionId(0),
                ActionId(1),
                DataContainerId(3),
            ),
            Err(RewriteTransactionError::MultipleConsumers)
        );
    }

    #[test]
    fn tiling_transaction_checks_equal_nonempty_coordinate_tiles() {
        let source = fusion_tiling();
        let add = source
            .actions
            .iter()
            .find(|action| action.name == "Add")
            .unwrap()
            .id;
        let transaction = propose_add_tiling_transaction("tile add", &source, add, 2).unwrap();
        assert_eq!(
            transaction.operation(),
            RewriteOperation::TileAdd {
                action: add,
                count: 2
            }
        );
        assert_eq!(transaction.preconditions().len(), 4);
        audit_rewrite_transaction(&transaction, &source).unwrap();
        assert_eq!(
            propose_add_tiling_transaction("one tile", &source, add, 1),
            Err(RewriteTransactionError::InvalidTileCount)
        );
        assert_eq!(
            propose_add_tiling_transaction("five tiles", &source, add, 5),
            Err(RewriteTransactionError::TileOutputNotDivisible)
        );
        let mut tampered = transaction;
        tampered.id = Digest::ZERO;
        assert_eq!(
            audit_rewrite_transaction(&tampered, &source),
            Err(RewriteTransactionError::NonCanonicalTransaction)
        );
    }
}
