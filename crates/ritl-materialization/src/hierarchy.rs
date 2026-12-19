use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::num::NonZeroU64;

use ritl_analysis::{EvidenceSource, Exact, LowerBound, MathematicalStatus};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{ActionId, ExecutionModuleId};

use crate::{
    AbstractTime, Bytes, MaterializationId, MaterializationIr, TimedSchedule, WorkspaceRequirement,
};

/// Exact nonnegative rational abstract time.
///
/// Integer Core schedule times embed with denominator one. Rational time is
/// used here so the affine `startup + payload/rate` law is not rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RationalTime {
    numerator: u64,
    denominator: NonZeroU64,
}

impl RationalTime {
    #[must_use]
    pub const fn from_units(units: u64) -> Self {
        Self {
            numerator: units,
            denominator: NonZeroU64::MIN,
        }
    }

    /// Builds a reduced rational time.
    ///
    /// # Errors
    ///
    /// Returns an error when `denominator` is zero.
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, HierarchyError> {
        let denominator =
            NonZeroU64::new(denominator).ok_or(HierarchyError::ZeroTimeDenominator)?;
        let divisor = gcd(numerator, denominator.get());
        Ok(Self {
            numerator: numerator / divisor,
            denominator: NonZeroU64::new(denominator.get() / divisor)
                .ok_or(HierarchyError::ZeroTimeDenominator)?,
        })
    }

    #[must_use]
    pub const fn numerator(self) -> u64 {
        self.numerator
    }

    #[must_use]
    pub const fn denominator(self) -> u64 {
        self.denominator.get()
    }

    /// Adds exact rational times without rounding.
    ///
    /// # Errors
    ///
    /// Returns an error when the reduced result cannot be represented.
    pub fn checked_add(self, other: Self) -> Result<Self, HierarchyError> {
        let common = gcd(self.denominator(), other.denominator());
        let left_factor = other.denominator() / common;
        let right_factor = self.denominator() / common;
        let numerator = u128::from(self.numerator)
            .checked_mul(u128::from(left_factor))
            .and_then(|left| {
                u128::from(other.numerator)
                    .checked_mul(u128::from(right_factor))
                    .and_then(|right| left.checked_add(right))
            })
            .ok_or(HierarchyError::TimeOverflow)?;
        let denominator = u128::from(self.denominator())
            .checked_mul(u128::from(left_factor))
            .ok_or(HierarchyError::TimeOverflow)?;
        reduce_u128_time(numerator, denominator)
    }

    fn checked_sub(self, other: Self) -> Result<Self, HierarchyError> {
        let common = gcd(self.denominator(), other.denominator());
        let left_factor = other.denominator() / common;
        let right_factor = self.denominator() / common;
        let left = u128::from(self.numerator)
            .checked_mul(u128::from(left_factor))
            .ok_or(HierarchyError::TimeOverflow)?;
        let right = u128::from(other.numerator)
            .checked_mul(u128::from(right_factor))
            .ok_or(HierarchyError::TimeOverflow)?;
        let numerator = left
            .checked_sub(right)
            .ok_or(HierarchyError::TimeUnderflow)?;
        let denominator = u128::from(self.denominator())
            .checked_mul(u128::from(left_factor))
            .ok_or(HierarchyError::TimeOverflow)?;
        reduce_u128_time(numerator, denominator)
    }
}

impl From<AbstractTime> for RationalTime {
    fn from(value: AbstractTime) -> Self {
        Self::from_units(value.0)
    }
}

impl PartialOrd for RationalTime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RationalTime {
    fn cmp(&self, other: &Self) -> Ordering {
        (u128::from(self.numerator) * u128::from(other.denominator()))
            .cmp(&(u128::from(other.numerator) * u128::from(self.denominator())))
    }
}

impl fmt::Display for RationalTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.denominator() == 1 {
            write!(f, "{}", self.numerator)
        } else {
            write!(f, "{}/{}", self.numerator, self.denominator())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StoreId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TransferId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReplicaEpisodeId(pub u32);

/// Explicit isolated complete-object transfer service assumption.
///
/// The payload rate is `payload_bytes / time_units`. Transfer intervals are
/// nonpreemptive by construction. `exclusive` additionally forbids overlap on
/// this directed link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffineIsolatedLinkModel {
    pub startup: RationalTime,
    pub payload_bytes: NonZeroU64,
    pub time_units: NonZeroU64,
    pub exclusive: bool,
    pub evidence_source: EvidenceSource,
}

impl AffineIsolatedLinkModel {
    /// Returns the exact rational duration inside the declared affine model.
    ///
    /// # Errors
    ///
    /// Returns an error when rational arithmetic overflows.
    pub fn duration(&self, payload: Bytes) -> Result<RationalTime, HierarchyError> {
        let payload_numerator = payload
            .0
            .checked_mul(self.time_units.get())
            .ok_or(HierarchyError::TimeOverflow)?;
        let payload_time = RationalTime::new(payload_numerator, self.payload_bytes.get())?;
        self.startup.checked_add(payload_time)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    pub id: StoreId,
    pub name: String,
    pub usable_capacity: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectedLink {
    pub id: LinkId,
    pub name: String,
    pub source: StoreId,
    pub destination: StoreId,
    pub affine_model: Option<AffineIsolatedLinkModel>,
}

/// Chapter 2, Definition 2.18. Stores are independent capacity domains and
/// opposite directions are distinct links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteMemoryHierarchy {
    pub stores: Vec<Store>,
    pub links: Vec<DirectedLink>,
}

impl FiniteMemoryHierarchy {
    /// Validates dense identities, positive capacities, directed endpoints,
    /// and set-like names/edges.
    ///
    /// # Errors
    ///
    /// Returns an explicit hierarchy well-formedness diagnostic.
    pub fn new(stores: Vec<Store>, links: Vec<DirectedLink>) -> Result<Self, HierarchyError> {
        let mut store_names = HashSet::new();
        for (index, store) in stores.iter().enumerate() {
            if store.id.0 as usize != index {
                return Err(HierarchyError::NonDenseStoreIds);
            }
            if store.name.trim().is_empty() || !store_names.insert(store.name.clone()) {
                return Err(HierarchyError::DuplicateStoreName(store.name.clone()));
            }
            if store.usable_capacity.0 == 0 {
                return Err(HierarchyError::ZeroStoreCapacity(store.id));
            }
        }
        let mut link_names = HashSet::new();
        let mut endpoints = HashSet::new();
        for (index, link) in links.iter().enumerate() {
            if link.id.0 as usize != index {
                return Err(HierarchyError::NonDenseLinkIds);
            }
            if link.name.trim().is_empty() || !link_names.insert(link.name.clone()) {
                return Err(HierarchyError::DuplicateLinkName(link.name.clone()));
            }
            validate_store_id(&stores, link.source)?;
            validate_store_id(&stores, link.destination)?;
            if link.source == link.destination {
                return Err(HierarchyError::SelfLink(link.id));
            }
            if !endpoints.insert((link.source, link.destination)) {
                return Err(HierarchyError::DuplicateDirectedLink {
                    source: link.source,
                    destination: link.destination,
                });
            }
        }
        Ok(Self { stores, links })
    }

    #[must_use]
    pub fn store(&self, id: StoreId) -> Option<&Store> {
        self.stores
            .get(id.0 as usize)
            .filter(|store| store.id == id)
    }

    #[must_use]
    pub fn link(&self, id: LinkId) -> Option<&DirectedLink> {
        self.links.get(id.0 as usize).filter(|link| link.id == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AugmentedActionId {
    Compute(ActionId),
    Transfer(TransferId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AugmentedPrecedenceEdge {
    pub before: AugmentedActionId,
    pub after: AugmentedActionId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferAction {
    pub id: TransferId,
    pub name: String,
    pub value: MaterializationId,
    pub link: LinkId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitialReplicaPlacement {
    pub value: MaterializationId,
    pub stores: Vec<StoreId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationPlacement {
    pub value: MaterializationId,
    pub store: StoreId,
}

/// Chapter 2, Definition 2.19. Transfer actions are disjoint from Core
/// compute actions; the augmented relation extends Core precedence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedAugmentedExecution {
    pub name: String,
    pub execution: ExecutionModuleId,
    pub hierarchy: FiniteMemoryHierarchy,
    pub compute_placements: Vec<StoreId>,
    pub transfers: Vec<TransferAction>,
    pub primitive_precedence: Vec<AugmentedPrecedenceEdge>,
    pub initial_replicas: Vec<InitialReplicaPlacement>,
    pub observations: Vec<ObservationPlacement>,
    transitive_precedence: Vec<Vec<bool>>,
}

impl PlacedAugmentedExecution {
    /// Constructs the placed augmented graph and checks every namespace,
    /// placement, boundary condition, and precedence edge.
    ///
    /// Original Core precedence edges are inserted automatically.
    ///
    /// # Errors
    ///
    /// Returns a witnessed well-formedness or acyclicity failure.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub fn new(
        name: impl Into<String>,
        graph: &ExecutionGraph,
        materialization: &MaterializationIr,
        hierarchy: FiniteMemoryHierarchy,
        compute_placements: Vec<StoreId>,
        transfers: Vec<TransferAction>,
        extra_precedence: Vec<AugmentedPrecedenceEdge>,
        initial_replicas: Vec<InitialReplicaPlacement>,
        observations: Vec<ObservationPlacement>,
    ) -> Result<Self, HierarchyError> {
        if materialization.execution != graph.id {
            return Err(HierarchyError::ExecutionMismatch);
        }
        if compute_placements.len() != graph.actions.len() {
            return Err(HierarchyError::ComputePlacementCountMismatch {
                expected: graph.actions.len(),
                found: compute_placements.len(),
            });
        }
        for store in &compute_placements {
            validate_store_id(&hierarchy.stores, *store)?;
        }
        let mut transfer_names = HashSet::new();
        for (index, transfer) in transfers.iter().enumerate() {
            if transfer.id.0 as usize != index {
                return Err(HierarchyError::NonDenseTransferIds);
            }
            if transfer.name.trim().is_empty() || !transfer_names.insert(transfer.name.clone()) {
                return Err(HierarchyError::DuplicateTransferName(transfer.name.clone()));
            }
            validate_value(materialization, transfer.value)?;
            hierarchy
                .link(transfer.link)
                .ok_or(HierarchyError::InvalidLink(transfer.link))?;
        }

        let mut initial_by_value = HashMap::new();
        for declaration in &initial_replicas {
            let value = validate_value(materialization, declaration.value)?;
            if !value.source {
                return Err(HierarchyError::InitialReplicaForNonSource(
                    declaration.value,
                ));
            }
            if declaration.stores.is_empty() {
                return Err(HierarchyError::EmptyInitialStoreSet(declaration.value));
            }
            if initial_by_value
                .insert(declaration.value, declaration.stores.clone())
                .is_some()
            {
                return Err(HierarchyError::DuplicateInitialPlacement(declaration.value));
            }
            let mut seen = HashSet::new();
            for store in &declaration.stores {
                validate_store_id(&hierarchy.stores, *store)?;
                if !seen.insert(*store) {
                    return Err(HierarchyError::DuplicateInitialStore {
                        value: declaration.value,
                        store: *store,
                    });
                }
            }
        }
        for source in &materialization.sources {
            if !initial_by_value.contains_key(source) {
                return Err(HierarchyError::MissingInitialPlacement(*source));
            }
        }

        let mut observation_by_value = HashMap::new();
        for observation in &observations {
            validate_value(materialization, observation.value)?;
            validate_store_id(&hierarchy.stores, observation.store)?;
            if !materialization.retained.contains(&observation.value) {
                return Err(HierarchyError::ObservationForNonRetained(observation.value));
            }
            if observation_by_value
                .insert(observation.value, observation.store)
                .is_some()
            {
                return Err(HierarchyError::DuplicateObservation(observation.value));
            }
        }
        for retained in &materialization.retained {
            if !observation_by_value.contains_key(retained) {
                return Err(HierarchyError::MissingObservation(*retained));
            }
        }

        let action_count = graph.actions.len() + transfers.len();
        let mut edge_set = HashSet::new();
        for (before, after) in &graph.primitive_precedence {
            edge_set.insert(AugmentedPrecedenceEdge {
                before: AugmentedActionId::Compute(*before),
                after: AugmentedActionId::Compute(*after),
            });
        }
        for edge in extra_precedence {
            validate_augmented_action(graph, &transfers, edge.before)?;
            validate_augmented_action(graph, &transfers, edge.after)?;
            if edge.before == edge.after {
                return Err(HierarchyError::SelfPrecedence(edge.before));
            }
            edge_set.insert(edge);
        }
        let mut primitive_precedence: Vec<_> = edge_set.into_iter().collect();
        primitive_precedence.sort_unstable();
        let mut closure = vec![vec![false; action_count]; action_count];
        for edge in &primitive_precedence {
            let before = augmented_index(graph.actions.len(), edge.before);
            let after = augmented_index(graph.actions.len(), edge.after);
            closure[before][after] = true;
        }
        for middle in 0..action_count {
            let middle_row = closure[middle].clone();
            for row in &mut closure {
                if row[middle] {
                    for (after, reachable) in middle_row.iter().enumerate() {
                        row[after] |= *reachable;
                    }
                }
            }
        }
        if let Some(index) = (0..action_count).find(|index| closure[*index][*index]) {
            return Err(HierarchyError::AugmentedPrecedenceCycle(action_from_index(
                graph.actions.len(),
                index,
            )));
        }
        Ok(Self {
            name: name.into(),
            execution: graph.id,
            hierarchy,
            compute_placements,
            transfers,
            primitive_precedence,
            initial_replicas,
            observations,
            transitive_precedence: closure,
        })
    }

    #[must_use]
    pub fn compute_store(&self, action: ActionId) -> Option<StoreId> {
        self.compute_placements.get(action.0 as usize).copied()
    }

    #[must_use]
    pub fn transfer(&self, transfer: TransferId) -> Option<&TransferAction> {
        self.transfers
            .get(transfer.0 as usize)
            .filter(|candidate| candidate.id == transfer)
    }

    #[must_use]
    pub fn initial_stores(&self, value: MaterializationId) -> Option<&[StoreId]> {
        self.initial_replicas
            .iter()
            .find(|placement| placement.value == value)
            .map(|placement| placement.stores.as_slice())
    }

    #[must_use]
    pub fn observation_store(&self, value: MaterializationId) -> Option<StoreId> {
        self.observations
            .iter()
            .find(|placement| placement.value == value)
            .map(|placement| placement.store)
    }

    #[must_use]
    pub fn precedes(&self, before: AugmentedActionId, after: AugmentedActionId) -> bool {
        let compute_count = self.compute_placements.len();
        self.transitive_precedence
            .get(augmented_index(compute_count, before))
            .and_then(|row| row.get(augmented_index(compute_count, after)))
            .copied()
            .unwrap_or(false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedTransfer {
    pub transfer: TransferId,
    pub start: RationalTime,
    pub completion: RationalTime,
}

/// One precedence-feasible schedule over compute and transfer actions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AugmentedTimedSchedule {
    pub execution: ExecutionModuleId,
    pub compute: TimedSchedule,
    pub transfers: Vec<TimedTransfer>,
    pub observation_time: RationalTime,
    pub makespan: RationalTime,
}

impl AugmentedTimedSchedule {
    /// Checks transfer intervals, augmented precedence, and the terminal
    /// observation boundary.
    ///
    /// # Errors
    ///
    /// Returns a schedule witness for every failed condition.
    pub fn new(
        plan: &PlacedAugmentedExecution,
        compute: TimedSchedule,
        transfers: Vec<TimedTransfer>,
        observation_time: RationalTime,
    ) -> Result<Self, HierarchyError> {
        if compute.execution != plan.execution {
            return Err(HierarchyError::ExecutionMismatch);
        }
        if compute.actions.len() != plan.compute_placements.len()
            || compute.actions.iter().enumerate().any(|(index, action)| {
                action.action.0 as usize != index || action.start >= action.completion
            })
        {
            return Err(HierarchyError::InvalidComputeSchedule);
        }
        if transfers.len() != plan.transfers.len() {
            return Err(HierarchyError::TransferScheduleCountMismatch {
                expected: plan.transfers.len(),
                found: transfers.len(),
            });
        }
        let mut dense = vec![None; transfers.len()];
        for timed in transfers {
            let slot = dense
                .get_mut(timed.transfer.0 as usize)
                .ok_or(HierarchyError::InvalidTransfer(timed.transfer))?;
            if slot.replace(timed).is_some() {
                return Err(HierarchyError::DuplicateTimedTransfer(timed.transfer));
            }
            if timed.start >= timed.completion {
                return Err(HierarchyError::InvalidTransferInterval(timed.transfer));
            }
        }
        let transfers = dense
            .into_iter()
            .enumerate()
            .map(|(index, timed)| {
                timed.ok_or(HierarchyError::InvalidTransfer(TransferId(
                    u32::try_from(index).unwrap_or(u32::MAX),
                )))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for edge in &plan.primitive_precedence {
            let before_completion = action_completion(&compute, &transfers, edge.before)?;
            let after_start = action_start(&compute, &transfers, edge.after)?;
            if before_completion > after_start {
                return Err(HierarchyError::AugmentedPrecedenceViolation {
                    before: edge.before,
                    before_completion,
                    after: edge.after,
                    after_start,
                });
            }
        }
        let last_completion = compute
            .actions
            .iter()
            .map(|action| RationalTime::from(action.completion))
            .chain(transfers.iter().map(|transfer| transfer.completion))
            .max()
            .unwrap_or_else(|| RationalTime::from_units(0));
        if observation_time < last_completion {
            return Err(HierarchyError::ObservationBeforeCompletion {
                observation: observation_time,
                last_completion,
            });
        }
        Ok(Self {
            execution: plan.execution,
            compute,
            transfers,
            observation_time,
            makespan: observation_time.max(last_completion),
        })
    }

    #[must_use]
    pub fn transfer(&self, id: TransferId) -> Option<&TimedTransfer> {
        self.transfers
            .get(id.0 as usize)
            .filter(|transfer| transfer.transfer == id)
    }

    fn compute_interval(
        &self,
        action: ActionId,
    ) -> Result<(RationalTime, RationalTime), HierarchyError> {
        let start = self
            .compute
            .start(action)
            .ok_or(HierarchyError::InvalidComputeAction(action))?;
        let completion = self
            .compute
            .completion(action)
            .ok_or(HierarchyError::InvalidComputeAction(action))?;
        Ok((start.into(), completion.into()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplicaResidenceEnd {
    Finite(RationalTime),
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplicaOrigin {
    Initial,
    Compute(ActionId),
    Copy(TransferId),
}

/// Chapter 2, Definition 2.21. Reservation and validity are intentionally
/// different intervals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplicaEpisode {
    pub id: ReplicaEpisodeId,
    pub value: MaterializationId,
    pub store: StoreId,
    pub reserved_from: RationalTime,
    pub valid_from: RationalTime,
    pub released_at: ReplicaResidenceEnd,
    pub origin: ReplicaOrigin,
}

impl ReplicaEpisode {
    #[must_use]
    pub fn is_reserved_at(&self, time: RationalTime) -> bool {
        self.reserved_from <= time && end_after(self.released_at, time)
    }

    #[must_use]
    pub fn is_valid_at(&self, time: RationalTime) -> bool {
        self.valid_from <= time && end_after(self.released_at, time)
    }

    fn valid_through(&self, start: RationalTime, completion: RationalTime) -> bool {
        self.valid_from <= start && end_at_least(self.released_at, completion)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoTeleportationPath {
    pub consumer: ActionId,
    pub value: MaterializationId,
    pub origin_store: StoreId,
    pub destination_store: StoreId,
    pub stores: Vec<StoreId>,
    pub transfers: Vec<TransferId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoTeleportationCertificate {
    pub paths: Vec<NoTeleportationPath>,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplicaCountEvent {
    pub time: RationalTime,
    pub value: MaterializationId,
    pub before: usize,
    pub born: usize,
    pub released: usize,
    pub after: usize,
}

/// Checked Chapter 2, Definition 2.22 residence plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocallyLegalResidencePlan {
    pub execution: ExecutionModuleId,
    pub episodes: Vec<ReplicaEpisode>,
    pub no_teleportation: NoTeleportationCertificate,
    pub replica_count_events: Vec<ReplicaCountEvent>,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreBaseline {
    pub store: StoreId,
    pub footprint: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreLoadEvent {
    pub time: RationalTime,
    pub reserved_replicas: Vec<ReplicaEpisodeId>,
    pub active_workspaces: Vec<ActionId>,
    pub replica_payload: Bytes,
    pub workspace_payload: Bytes,
    pub baseline: Bytes,
    pub total: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreLoadProfile {
    pub store: StoreId,
    pub capacity: Bytes,
    pub baseline: Bytes,
    pub events: Vec<StoreLoadEvent>,
    pub peak: Bytes,
    pub peak_times: Vec<RationalTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreOverflowWitness {
    pub store: StoreId,
    pub time: RationalTime,
    pub load: Bytes,
    pub capacity: Bytes,
    pub excess: Bytes,
}

/// Exact free-packing capacity result for the declared residence plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorewiseCapacityCheck {
    pub profiles: Vec<StoreLoadProfile>,
    pub overflows: Vec<StoreOverflowWitness>,
    pub aggregate_peak: Bytes,
    pub aggregate_capacity: Bytes,
    pub feasible: bool,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkTraffic {
    pub link: LinkId,
    pub payload: Bytes,
    pub transfers: Vec<TransferId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredTrafficProfile {
    pub per_link: Vec<LinkTraffic>,
    pub total_payload: Bytes,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

/// Explicit hypotheses of Chapter 2, Theorem 2.28.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompleteObjectCutAssumptions {
    pub immutable_complete_object_copies: bool,
    pub no_in_flight_representation_change: bool,
    pub no_internal_recomputation: bool,
    pub evidence_source: EvidenceSource,
}

impl CompleteObjectCutAssumptions {
    #[must_use]
    pub const fn declared(evidence_source: EvidenceSource) -> Self {
        Self {
            immutable_complete_object_copies: true,
            no_in_flight_representation_change: true,
            no_internal_recomputation: true,
            evidence_source,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreCutTrafficBound {
    pub stores: Vec<StoreId>,
    pub entering_links: Vec<LinkId>,
    pub demanded_values: Vec<MaterializationId>,
    pub assumptions: CompleteObjectCutAssumptions,
    pub declared_traffic: Exact<Bytes, TransferId>,
    pub lower_bound: LowerBound<Bytes, MaterializationId>,
    pub gap: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffineTransferWitness {
    pub transfer: TransferId,
    pub duration: RationalTime,
    pub model_evidence: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExclusiveLinkWorkload {
    pub link: LinkId,
    pub duration: RationalTime,
    pub transfers: Vec<TransferId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffineScheduleCertificate {
    pub transfers: Vec<AffineTransferWitness>,
    pub exclusive_workloads: Vec<ExclusiveLinkWorkload>,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreAndForwardDistance {
    pub source: StoreId,
    pub destination: StoreId,
    pub payload: Bytes,
    /// `None` denotes the exact value `+infinity` when no directed route exists.
    pub distance: Option<RationalTime>,
    pub route: Vec<LinkId>,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AugmentedTimingWitness {
    CriticalChain(Vec<AugmentedActionId>),
    ExclusiveLink {
        link: LinkId,
        transfers: Vec<TransferId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AugmentedTimingLowerBound {
    pub value: RationalTime,
    pub critical_path: RationalTime,
    pub critical_chain: Vec<AugmentedActionId>,
    pub maximum_exclusive_workload: RationalTime,
    pub witnesses: Vec<AugmentedTimingWitness>,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

/// Explicit isolation hypotheses for Proposition 2.33.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SingleTransferIsolationAssumptions {
    pub no_other_precedence_constraint: bool,
    pub no_other_resource_constraint: bool,
    pub fixed_suffix: bool,
    pub evidence_source: EvidenceSource,
}

impl SingleTransferIsolationAssumptions {
    #[must_use]
    pub const fn declared(evidence_source: EvidenceSource) -> Self {
        Self {
            no_other_precedence_constraint: true,
            no_other_resource_constraint: true,
            fixed_suffix: true,
            evidence_source,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenTransferAnalysis {
    pub source_ready: RationalTime,
    pub transfer_duration: RationalTime,
    pub independent_ready: RationalTime,
    pub suffix_duration: RationalTime,
    pub minimum_makespan: RationalTime,
    pub no_transfer_readiness: RationalTime,
    pub zero_latency_penalty: bool,
    pub latest_zero_penalty_start: Option<RationalTime>,
    pub assumptions: SingleTransferIsolationAssumptions,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HierarchyError {
    ExecutionMismatch,
    NonDenseStoreIds,
    NonDenseLinkIds,
    NonDenseTransferIds,
    NonDenseEpisodeIds,
    DuplicateStoreName(String),
    DuplicateLinkName(String),
    DuplicateTransferName(String),
    ZeroStoreCapacity(StoreId),
    InvalidStore(StoreId),
    InvalidLink(LinkId),
    InvalidTransfer(TransferId),
    InvalidComputeAction(ActionId),
    InvalidComputeSchedule,
    InvalidMaterialization(MaterializationId),
    SelfLink(LinkId),
    DuplicateDirectedLink {
        source: StoreId,
        destination: StoreId,
    },
    ComputePlacementCountMismatch {
        expected: usize,
        found: usize,
    },
    InitialReplicaForNonSource(MaterializationId),
    EmptyInitialStoreSet(MaterializationId),
    DuplicateInitialPlacement(MaterializationId),
    DuplicateInitialStore {
        value: MaterializationId,
        store: StoreId,
    },
    MissingInitialPlacement(MaterializationId),
    ObservationForNonRetained(MaterializationId),
    DuplicateObservation(MaterializationId),
    MissingObservation(MaterializationId),
    InvalidAugmentedAction(AugmentedActionId),
    SelfPrecedence(AugmentedActionId),
    AugmentedPrecedenceCycle(AugmentedActionId),
    TransferScheduleCountMismatch {
        expected: usize,
        found: usize,
    },
    DuplicateTimedTransfer(TransferId),
    InvalidTransferInterval(TransferId),
    AugmentedPrecedenceViolation {
        before: AugmentedActionId,
        before_completion: RationalTime,
        after: AugmentedActionId,
        after_start: RationalTime,
    },
    ObservationBeforeCompletion {
        observation: RationalTime,
        last_completion: RationalTime,
    },
    ZeroTimeDenominator,
    TimeOverflow,
    TimeUnderflow,
    ByteOverflow,
    InvalidEpisodeInterval(ReplicaEpisodeId),
    InvalidEpisodeOrigin(ReplicaEpisodeId),
    DuplicateOriginEpisode(ReplicaOrigin),
    MissingOriginEpisode(ReplicaOrigin),
    MissingLocalInputReplica {
        action: ActionId,
        value: MaterializationId,
        store: StoreId,
    },
    MissingTransferSourceReplica {
        transfer: TransferId,
        value: MaterializationId,
        store: StoreId,
    },
    MissingObservedReplica {
        value: MaterializationId,
        store: StoreId,
    },
    TeleportationGenealogyBroken(ReplicaEpisodeId),
    DuplicateBaseline(StoreId),
    DuplicateWorkspace(ActionId),
    CutAssumptionsMissing,
    EmptyStoreCut,
    DuplicateCutStore(StoreId),
    CutTrafficBelowProvedBound {
        actual: Bytes,
        lower: Bytes,
    },
    AffineModelMissing(LinkId),
    AffineDurationMismatch {
        transfer: TransferId,
        expected_completion: RationalTime,
        actual_completion: RationalTime,
    },
    ExclusiveLinkOverlap {
        link: LinkId,
        left: TransferId,
        right: TransferId,
    },
    NoDirectedRoute {
        source: StoreId,
        destination: StoreId,
    },
    LatencyHidingAssumptionsMissing,
}

impl fmt::Display for HierarchyError {
    #[allow(clippy::too_many_lines)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExecutionMismatch => write!(f, "M6001: hierarchy/execution mismatch"),
            Self::NonDenseStoreIds => write!(f, "M6002: store IDs are not dense"),
            Self::NonDenseLinkIds => write!(f, "M6003: link IDs are not dense"),
            Self::NonDenseTransferIds => write!(f, "M6004: transfer IDs are not dense"),
            Self::NonDenseEpisodeIds => write!(f, "M6005: replica episode IDs are not dense"),
            Self::DuplicateStoreName(name) => write!(f, "M6006: duplicate store name `{name}`"),
            Self::DuplicateLinkName(name) => write!(f, "M6007: duplicate link name `{name}`"),
            Self::DuplicateTransferName(name) => write!(f, "M6008: duplicate transfer name `{name}`"),
            Self::ZeroStoreCapacity(store) => write!(f, "M6009: store {store:?} has zero usable capacity"),
            Self::InvalidStore(store) => write!(f, "M6010: invalid store {store:?}"),
            Self::InvalidLink(link) => write!(f, "M6011: invalid link {link:?}"),
            Self::InvalidTransfer(transfer) => write!(f, "M6012: invalid transfer {transfer:?}"),
            Self::InvalidComputeAction(action) => write!(f, "M6013: invalid compute action {action:?}"),
            Self::InvalidComputeSchedule => write!(f, "M6014: malformed dense compute schedule"),
            Self::InvalidMaterialization(value) => write!(f, "M6015: invalid materialization {value:?}"),
            Self::SelfLink(link) => write!(f, "M6016: link {link:?} has identical endpoints"),
            Self::DuplicateDirectedLink { source, destination } => write!(f, "M6017: duplicate directed link {source:?}->{destination:?}"),
            Self::ComputePlacementCountMismatch { expected, found } => write!(f, "M6101: expected {expected} compute placements, found {found}"),
            Self::InitialReplicaForNonSource(value) => write!(f, "M6102: {value:?} is not a declared source object"),
            Self::EmptyInitialStoreSet(value) => write!(f, "M6103: source {value:?} has no initial store"),
            Self::DuplicateInitialPlacement(value) => write!(f, "M6104: duplicate initial placement for {value:?}"),
            Self::DuplicateInitialStore { value, store } => write!(f, "M6105: duplicate initial store {store:?} for {value:?}"),
            Self::MissingInitialPlacement(value) => write!(f, "M6106: source {value:?} has no initial placement"),
            Self::ObservationForNonRetained(value) => write!(f, "M6107: {value:?} is not a retained output"),
            Self::DuplicateObservation(value) => write!(f, "M6108: duplicate observation placement for {value:?}"),
            Self::MissingObservation(value) => write!(f, "M6109: retained output {value:?} has no observation placement"),
            Self::InvalidAugmentedAction(action) => write!(f, "M6110: invalid augmented action {action:?}"),
            Self::SelfPrecedence(action) => write!(f, "M6111: self precedence on {action:?}"),
            Self::AugmentedPrecedenceCycle(action) => write!(f, "M6112: augmented precedence cycle through {action:?}"),
            Self::TransferScheduleCountMismatch { expected, found } => write!(f, "M6201: expected {expected} timed transfers, found {found}"),
            Self::DuplicateTimedTransfer(transfer) => write!(f, "M6202: duplicate schedule interval for {transfer:?}"),
            Self::InvalidTransferInterval(transfer) => write!(f, "M6203: transfer {transfer:?} has a nonpositive interval"),
            Self::AugmentedPrecedenceViolation { before, before_completion, after, after_start } => write!(f, "M6204: {before:?} completes at {before_completion} after {after:?} starts at {after_start}"),
            Self::ObservationBeforeCompletion { observation, last_completion } => write!(f, "M6205: observation at {observation} precedes last completion {last_completion}"),
            Self::ZeroTimeDenominator => write!(f, "M6206: rational time denominator is zero"),
            Self::TimeOverflow => write!(f, "M6207: rational-time arithmetic overflow"),
            Self::TimeUnderflow => write!(f, "M6208: rational-time subtraction underflow"),
            Self::ByteOverflow => write!(f, "M6209: byte arithmetic overflow"),
            Self::InvalidEpisodeInterval(episode) => write!(f, "M6301: invalid reservation/validity interval for {episode:?}"),
            Self::InvalidEpisodeOrigin(episode) => write!(f, "M6302: invalid origin event for {episode:?}"),
            Self::DuplicateOriginEpisode(origin) => write!(f, "M6303: duplicate episode for origin {origin:?}"),
            Self::MissingOriginEpisode(origin) => write!(f, "M6304: missing episode for origin {origin:?}"),
            Self::MissingLocalInputReplica { action, value, store } => write!(f, "M6305: {action:?} lacks a valid local replica of {value:?} in {store:?}"),
            Self::MissingTransferSourceReplica { transfer, value, store } => write!(f, "M6306: {transfer:?} lacks a valid source replica of {value:?} in {store:?}"),
            Self::MissingObservedReplica { value, store } => write!(f, "M6307: observed {value:?} is not valid through observation in {store:?}"),
            Self::TeleportationGenealogyBroken(episode) => write!(f, "M6308: copy genealogy is broken at {episode:?}"),
            Self::DuplicateBaseline(store) => write!(f, "M6401: duplicate baseline for {store:?}"),
            Self::DuplicateWorkspace(action) => write!(f, "M6402: duplicate workspace for {action:?}"),
            Self::CutAssumptionsMissing => write!(f, "M6501: complete-object cut-bound hypotheses are not all declared"),
            Self::EmptyStoreCut => write!(f, "M6502: store cut must be nonempty"),
            Self::DuplicateCutStore(store) => write!(f, "M6503: duplicate store {store:?} in cut"),
            Self::CutTrafficBelowProvedBound { actual, lower } => write!(f, "M6504: declared cut traffic {} B is below proved lower bound {} B", actual.0, lower.0),
            Self::AffineModelMissing(link) => write!(f, "M6601: link {link:?} has no declared affine isolated-transfer model"),
            Self::AffineDurationMismatch { transfer, expected_completion, actual_completion } => write!(f, "M6602: {transfer:?} should complete at {expected_completion}, not {actual_completion}"),
            Self::ExclusiveLinkOverlap { link, left, right } => write!(f, "M6603: exclusive link {link:?} overlaps {left:?} and {right:?}"),
            Self::NoDirectedRoute { source, destination } => write!(f, "M6604: no directed store-and-forward route from {source:?} to {destination:?}"),
            Self::LatencyHidingAssumptionsMissing => write!(f, "M6605: isolated hidden-transfer hypotheses are not all declared"),
        }
    }
}

impl std::error::Error for HierarchyError {}

/// Checks Chapter 2, Definition 2.22 and derives the no-teleportation and
/// replica-count certificates.
///
/// # Errors
///
/// Returns the first malformed episode, uncovered access, missing origin, or
/// broken copy genealogy with stable object identities.
#[allow(clippy::too_many_lines)]
pub fn validate_residence_plan(
    materialization: &MaterializationIr,
    graph: &ExecutionGraph,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
    episodes: &[ReplicaEpisode],
) -> Result<LocallyLegalResidencePlan, HierarchyError> {
    require_common_execution(materialization, graph, placed, schedule)?;
    for (index, episode) in episodes.iter().enumerate() {
        if episode.id.0 as usize != index {
            return Err(HierarchyError::NonDenseEpisodeIds);
        }
        validate_value(materialization, episode.value)?;
        validate_store_id(&placed.hierarchy.stores, episode.store)?;
        if episode.reserved_from > episode.valid_from
            || !end_after(episode.released_at, episode.valid_from)
        {
            return Err(HierarchyError::InvalidEpisodeInterval(episode.id));
        }
        match episode.origin {
            ReplicaOrigin::Initial => {
                if episode.valid_from != RationalTime::from_units(0)
                    || !placed
                        .initial_stores(episode.value)
                        .is_some_and(|stores| stores.contains(&episode.store))
                {
                    return Err(HierarchyError::InvalidEpisodeOrigin(episode.id));
                }
            }
            ReplicaOrigin::Compute(action) => {
                let value = validate_value(materialization, episode.value)?;
                let (_, completion) = schedule.compute_interval(action)?;
                if value.producer != Some(action)
                    || placed.compute_store(action) != Some(episode.store)
                    || episode.valid_from != completion
                {
                    return Err(HierarchyError::InvalidEpisodeOrigin(episode.id));
                }
            }
            ReplicaOrigin::Copy(transfer_id) => {
                let transfer = placed
                    .transfer(transfer_id)
                    .ok_or(HierarchyError::InvalidTransfer(transfer_id))?;
                let link = placed
                    .hierarchy
                    .link(transfer.link)
                    .ok_or(HierarchyError::InvalidLink(transfer.link))?;
                let timed = schedule
                    .transfer(transfer_id)
                    .ok_or(HierarchyError::InvalidTransfer(transfer_id))?;
                if transfer.value != episode.value
                    || link.destination != episode.store
                    || timed.completion != episode.valid_from
                {
                    return Err(HierarchyError::InvalidEpisodeOrigin(episode.id));
                }
            }
        }
    }

    for declaration in &placed.initial_replicas {
        for store in &declaration.stores {
            let matching = episodes
                .iter()
                .filter(|episode| {
                    episode.origin == ReplicaOrigin::Initial
                        && episode.value == declaration.value
                        && episode.store == *store
                })
                .count();
            if matching == 0 {
                return Err(HierarchyError::MissingOriginEpisode(ReplicaOrigin::Initial));
            }
            if matching > 1 {
                return Err(HierarchyError::DuplicateOriginEpisode(
                    ReplicaOrigin::Initial,
                ));
            }
        }
    }
    for value in &materialization.values {
        if let Some(action) = value.producer {
            require_unique_origin(episodes, ReplicaOrigin::Compute(action), value.id)?;
        }
    }
    for transfer in &placed.transfers {
        require_unique_origin(episodes, ReplicaOrigin::Copy(transfer.id), transfer.value)?;
    }

    for action in &graph.actions {
        let store = placed
            .compute_store(action.id)
            .ok_or(HierarchyError::InvalidComputeAction(action.id))?;
        let (start, completion) = schedule.compute_interval(action.id)?;
        for value in materialization
            .values
            .iter()
            .filter(|value| value.consumers.binary_search(&action.id).is_ok())
        {
            if find_covering_episode(episodes, value.id, store, start, completion).is_none() {
                return Err(HierarchyError::MissingLocalInputReplica {
                    action: action.id,
                    value: value.id,
                    store,
                });
            }
        }
    }
    for transfer in &placed.transfers {
        let link = placed
            .hierarchy
            .link(transfer.link)
            .ok_or(HierarchyError::InvalidLink(transfer.link))?;
        let timed = schedule
            .transfer(transfer.id)
            .ok_or(HierarchyError::InvalidTransfer(transfer.id))?;
        if find_covering_episode(
            episodes,
            transfer.value,
            link.source,
            timed.start,
            timed.completion,
        )
        .is_none()
        {
            return Err(HierarchyError::MissingTransferSourceReplica {
                transfer: transfer.id,
                value: transfer.value,
                store: link.source,
            });
        }
    }
    for value in &materialization.retained {
        let store = placed
            .observation_store(*value)
            .ok_or(HierarchyError::MissingObservation(*value))?;
        if !episodes.iter().any(|episode| {
            episode.value == *value
                && episode.store == store
                && episode.is_valid_at(schedule.observation_time)
        }) {
            return Err(HierarchyError::MissingObservedReplica {
                value: *value,
                store,
            });
        }
    }

    let no_teleportation =
        derive_no_teleportation(materialization, graph, placed, schedule, episodes)?;
    let replica_count_events = derive_replica_count_events(materialization, episodes);
    Ok(LocallyLegalResidencePlan {
        execution: placed.execution,
        episodes: episodes.to_vec(),
        no_teleportation,
        replica_count_events,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Computes the exact Chapter 2, Definition 2.24 per-store event sweep and
/// applies Proposition 2.25's free-packing capacity test.
///
/// # Errors
///
/// Returns an error for duplicate/unknown baselines or workspaces and byte
/// overflow.
#[allow(clippy::too_many_lines)]
pub fn check_storewise_capacity(
    materialization: &MaterializationIr,
    graph: &ExecutionGraph,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
    residence: &LocallyLegalResidencePlan,
    baselines: &[StoreBaseline],
    workspaces: &[WorkspaceRequirement],
) -> Result<StorewiseCapacityCheck, HierarchyError> {
    require_common_execution(materialization, graph, placed, schedule)?;
    if residence.execution != placed.execution {
        return Err(HierarchyError::ExecutionMismatch);
    }
    let mut baseline_map = HashMap::new();
    for baseline in baselines {
        validate_store_id(&placed.hierarchy.stores, baseline.store)?;
        if baseline_map
            .insert(baseline.store, baseline.footprint)
            .is_some()
        {
            return Err(HierarchyError::DuplicateBaseline(baseline.store));
        }
    }
    let mut workspace_map = HashMap::new();
    for workspace in workspaces {
        if graph.action(workspace.action).is_none() {
            return Err(HierarchyError::InvalidComputeAction(workspace.action));
        }
        if workspace_map
            .insert(workspace.action, workspace.footprint)
            .is_some()
        {
            return Err(HierarchyError::DuplicateWorkspace(workspace.action));
        }
    }
    let mut event_times = BTreeSet::new();
    event_times.insert(RationalTime::from_units(0));
    event_times.insert(schedule.observation_time);
    for episode in &residence.episodes {
        event_times.insert(episode.reserved_from);
        event_times.insert(episode.valid_from);
        if let ReplicaResidenceEnd::Finite(end) = episode.released_at {
            event_times.insert(end);
        }
    }
    for action in workspace_map.keys() {
        let (start, completion) = schedule.compute_interval(*action)?;
        event_times.insert(start);
        event_times.insert(completion);
    }

    let mut profiles = Vec::with_capacity(placed.hierarchy.stores.len());
    let mut aggregate_at_time: HashMap<RationalTime, Bytes> = HashMap::new();
    for store in &placed.hierarchy.stores {
        let baseline = baseline_map.get(&store.id).copied().unwrap_or_default();
        let mut events = Vec::with_capacity(event_times.len());
        for time in &event_times {
            let mut reserved_replicas = Vec::new();
            let mut replica_payload = Bytes(0);
            for episode in &residence.episodes {
                if episode.store == store.id && episode.is_reserved_at(*time) {
                    reserved_replicas.push(episode.id);
                    replica_payload = checked_add_bytes(
                        replica_payload,
                        value_footprint(materialization, episode.value)?,
                    )?;
                }
            }
            let mut active_workspaces = Vec::new();
            let mut workspace_payload = Bytes(0);
            for (action, footprint) in &workspace_map {
                let action_store = placed
                    .compute_store(*action)
                    .ok_or(HierarchyError::InvalidComputeAction(*action))?;
                let (start, completion) = schedule.compute_interval(*action)?;
                if action_store == store.id && start <= *time && *time < completion {
                    active_workspaces.push(*action);
                    workspace_payload = checked_add_bytes(workspace_payload, *footprint)?;
                }
            }
            reserved_replicas.sort_unstable();
            active_workspaces.sort_unstable();
            let total = checked_add_bytes(
                checked_add_bytes(baseline, replica_payload)?,
                workspace_payload,
            )?;
            let aggregate = aggregate_at_time.entry(*time).or_default();
            *aggregate = checked_add_bytes(*aggregate, total)?;
            events.push(StoreLoadEvent {
                time: *time,
                reserved_replicas,
                active_workspaces,
                replica_payload,
                workspace_payload,
                baseline,
                total,
            });
        }
        let peak = events
            .iter()
            .map(|event| event.total)
            .max()
            .unwrap_or(baseline);
        let peak_times = events
            .iter()
            .filter_map(|event| (event.total == peak).then_some(event.time))
            .collect();
        profiles.push(StoreLoadProfile {
            store: store.id,
            capacity: store.usable_capacity,
            baseline,
            events,
            peak,
            peak_times,
        });
    }
    let mut overflows = Vec::new();
    for profile in &profiles {
        for event in &profile.events {
            if event.total > profile.capacity {
                overflows.push(StoreOverflowWitness {
                    store: profile.store,
                    time: event.time,
                    load: event.total,
                    capacity: profile.capacity,
                    excess: Bytes(event.total.0 - profile.capacity.0),
                });
            }
        }
    }
    let aggregate_peak = aggregate_at_time
        .values()
        .copied()
        .max()
        .unwrap_or_default();
    let aggregate_capacity = placed
        .hierarchy
        .stores
        .iter()
        .try_fold(Bytes(0), |total, store| {
            checked_add_bytes(total, store.usable_capacity)
        })?;
    Ok(StorewiseCapacityCheck {
        profiles,
        feasible: overflows.is_empty(),
        overflows,
        aggregate_peak,
        aggregate_capacity,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Exact payload identity for every declared directed link (Definition 2.27).
///
/// # Errors
///
/// Returns an error on invalid references or byte overflow.
pub fn declared_link_traffic(
    materialization: &MaterializationIr,
    placed: &PlacedAugmentedExecution,
) -> Result<DeclaredTrafficProfile, HierarchyError> {
    if materialization.execution != placed.execution {
        return Err(HierarchyError::ExecutionMismatch);
    }
    let mut per_link = Vec::with_capacity(placed.hierarchy.links.len());
    let mut total_payload = Bytes(0);
    for link in &placed.hierarchy.links {
        let mut payload = Bytes(0);
        let mut transfers = Vec::new();
        for transfer in &placed.transfers {
            if transfer.link == link.id {
                payload =
                    checked_add_bytes(payload, value_footprint(materialization, transfer.value)?)?;
                transfers.push(transfer.id);
            }
        }
        total_payload = checked_add_bytes(total_payload, payload)?;
        per_link.push(LinkTraffic {
            link: link.id,
            payload,
            transfers,
        });
    }
    Ok(DeclaredTrafficProfile {
        per_link,
        total_payload,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Applies the Chapter 2, Theorem 2.28 entering-cut lower bound to a checked
/// residence plan.
///
/// # Errors
///
/// Requires all theorem hypotheses explicitly and rejects malformed cuts or
/// any contradiction with the already checked local-legality certificate.
pub fn store_cut_traffic_bound(
    materialization: &MaterializationIr,
    placed: &PlacedAugmentedExecution,
    residence: &LocallyLegalResidencePlan,
    stores: &[StoreId],
    assumptions: CompleteObjectCutAssumptions,
) -> Result<StoreCutTrafficBound, HierarchyError> {
    if materialization.execution != placed.execution || residence.execution != placed.execution {
        return Err(HierarchyError::ExecutionMismatch);
    }
    if !assumptions.immutable_complete_object_copies
        || !assumptions.no_in_flight_representation_change
        || !assumptions.no_internal_recomputation
    {
        return Err(HierarchyError::CutAssumptionsMissing);
    }
    if stores.is_empty() {
        return Err(HierarchyError::EmptyStoreCut);
    }
    let mut inside = HashSet::new();
    for store in stores {
        validate_store_id(&placed.hierarchy.stores, *store)?;
        if !inside.insert(*store) {
            return Err(HierarchyError::DuplicateCutStore(*store));
        }
    }
    let mut entering_links = Vec::new();
    for link in &placed.hierarchy.links {
        if !inside.contains(&link.source) && inside.contains(&link.destination) {
            entering_links.push(link.id);
        }
    }
    let mut demanded_values = Vec::new();
    for value in &materialization.values {
        let origins = origin_stores(materialization, placed, value.id)?;
        let origin_outside = origins.iter().all(|store| !inside.contains(store));
        let demanded_inside = value.consumers.iter().any(|action| {
            placed
                .compute_store(*action)
                .is_some_and(|store| inside.contains(&store))
        });
        if origin_outside && demanded_inside {
            demanded_values.push(value.id);
        }
    }
    demanded_values.sort_unstable();
    let traffic = declared_link_traffic(materialization, placed)?;
    let mut actual = Bytes(0);
    let mut transfer_witnesses = Vec::new();
    for link in &traffic.per_link {
        if entering_links.contains(&link.link) {
            actual = checked_add_bytes(actual, link.payload)?;
            transfer_witnesses.extend(&link.transfers);
        }
    }
    let lower = demanded_values.iter().try_fold(Bytes(0), |total, value| {
        checked_add_bytes(total, value_footprint(materialization, *value)?)
    })?;
    if actual < lower {
        return Err(HierarchyError::CutTrafficBelowProvedBound { actual, lower });
    }
    let mut canonical_stores = stores.to_vec();
    canonical_stores.sort_unstable();
    entering_links.sort_unstable();
    transfer_witnesses.sort_unstable();
    Ok(StoreCutTrafficBound {
        stores: canonical_stores,
        entering_links,
        demanded_values: demanded_values.clone(),
        assumptions,
        declared_traffic: Exact {
            value: actual,
            witnesses: transfer_witnesses,
            evidence_source: EvidenceSource::DerivedProof,
        },
        lower_bound: LowerBound {
            value: lower,
            witnesses: demanded_values,
            evidence_source: EvidenceSource::DerivedProof,
        },
        gap: Bytes(actual.0 - lower.0),
    })
}

/// Validates every transfer duration against a declared affine model and
/// checks nonoverlap on links declared exclusive.
///
/// # Errors
///
/// Returns an error for a missing model, duration mismatch, or exclusive-link
/// overlap.
pub fn validate_affine_transfer_schedule(
    materialization: &MaterializationIr,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
) -> Result<AffineScheduleCertificate, HierarchyError> {
    if materialization.execution != placed.execution || schedule.execution != placed.execution {
        return Err(HierarchyError::ExecutionMismatch);
    }
    let mut witnesses = Vec::with_capacity(placed.transfers.len());
    for transfer in &placed.transfers {
        let link = placed
            .hierarchy
            .link(transfer.link)
            .ok_or(HierarchyError::InvalidLink(transfer.link))?;
        let model = link
            .affine_model
            .as_ref()
            .ok_or(HierarchyError::AffineModelMissing(link.id))?;
        let payload = value_footprint(materialization, transfer.value)?;
        let duration = model.duration(payload)?;
        let timed = schedule
            .transfer(transfer.id)
            .ok_or(HierarchyError::InvalidTransfer(transfer.id))?;
        let expected_completion = timed.start.checked_add(duration)?;
        if timed.completion != expected_completion {
            return Err(HierarchyError::AffineDurationMismatch {
                transfer: transfer.id,
                expected_completion,
                actual_completion: timed.completion,
            });
        }
        witnesses.push(AffineTransferWitness {
            transfer: transfer.id,
            duration,
            model_evidence: model.evidence_source,
        });
    }
    let mut exclusive_workloads = Vec::new();
    for link in &placed.hierarchy.links {
        let Some(model) = &link.affine_model else {
            continue;
        };
        if !model.exclusive {
            continue;
        }
        let link_transfers: Vec<_> = placed
            .transfers
            .iter()
            .filter(|transfer| transfer.link == link.id)
            .collect();
        for left_index in 0..link_transfers.len() {
            for right_index in (left_index + 1)..link_transfers.len() {
                let left = schedule.transfer(link_transfers[left_index].id).ok_or(
                    HierarchyError::InvalidTransfer(link_transfers[left_index].id),
                )?;
                let right = schedule.transfer(link_transfers[right_index].id).ok_or(
                    HierarchyError::InvalidTransfer(link_transfers[right_index].id),
                )?;
                if intervals_overlap(left.start, left.completion, right.start, right.completion) {
                    return Err(HierarchyError::ExclusiveLinkOverlap {
                        link: link.id,
                        left: left.transfer,
                        right: right.transfer,
                    });
                }
            }
        }
        let mut duration = RationalTime::from_units(0);
        let mut transfers = Vec::new();
        for transfer in link_transfers {
            let witness = witnesses
                .iter()
                .find(|witness| witness.transfer == transfer.id)
                .ok_or(HierarchyError::InvalidTransfer(transfer.id))?;
            duration = duration.checked_add(witness.duration)?;
            transfers.push(transfer.id);
        }
        exclusive_workloads.push(ExclusiveLinkWorkload {
            link: link.id,
            duration,
            transfers,
        });
    }
    Ok(AffineScheduleCertificate {
        transfers: witnesses,
        exclusive_workloads,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Computes the exact complete-object store-and-forward distance used by
/// Chapter 2, Proposition 2.31. `None` is the exact value `+infinity`.
///
/// # Errors
///
/// Returns an error for invalid stores, a missing affine link model, or time
/// arithmetic overflow.
pub fn store_and_forward_distance(
    hierarchy: &FiniteMemoryHierarchy,
    payload: Bytes,
    source: StoreId,
    destination: StoreId,
) -> Result<StoreAndForwardDistance, HierarchyError> {
    validate_store_id(&hierarchy.stores, source)?;
    validate_store_id(&hierarchy.stores, destination)?;
    for link in &hierarchy.links {
        if link.affine_model.is_none() {
            return Err(HierarchyError::AffineModelMissing(link.id));
        }
    }
    let count = hierarchy.stores.len();
    let mut distances = vec![None; count];
    let mut previous = vec![None; count];
    let mut visited = vec![false; count];
    distances[source.0 as usize] = Some(RationalTime::from_units(0));
    for _ in 0..count {
        let current = (0..count)
            .filter(|index| !visited[*index] && distances[*index].is_some())
            .min_by_key(|index| distances[*index]);
        let Some(current) = current else {
            break;
        };
        visited[current] = true;
        let current_store = StoreId(u32::try_from(current).unwrap_or(u32::MAX));
        let current_distance = distances[current].ok_or(HierarchyError::TimeOverflow)?;
        for link in &hierarchy.links {
            if link.source != current_store {
                continue;
            }
            let model = link
                .affine_model
                .as_ref()
                .ok_or(HierarchyError::AffineModelMissing(link.id))?;
            let candidate = current_distance.checked_add(model.duration(payload)?)?;
            let target = link.destination.0 as usize;
            if distances[target].is_none_or(|distance| candidate < distance) {
                distances[target] = Some(candidate);
                previous[target] = Some(link.id);
            }
        }
    }
    let distance = distances[destination.0 as usize];
    let mut route = Vec::new();
    if distance.is_some() {
        let mut cursor = destination;
        while cursor != source {
            let link_id = previous[cursor.0 as usize].ok_or(HierarchyError::NoDirectedRoute {
                source,
                destination,
            })?;
            let link = hierarchy
                .link(link_id)
                .ok_or(HierarchyError::InvalidLink(link_id))?;
            route.push(link_id);
            cursor = link.source;
        }
        route.reverse();
    }
    Ok(StoreAndForwardDistance {
        source,
        destination,
        payload,
        distance,
        route,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Returns Proposition 2.31's earliest validity lower bound from a sole
/// origin episode and the exact store-and-forward distance.
///
/// # Errors
///
/// Returns an error when no directed route exists or arithmetic overflows.
pub fn store_and_forward_propagation_bound(
    hierarchy: &FiniteMemoryHierarchy,
    payload: Bytes,
    source: StoreId,
    destination: StoreId,
    origin_valid_at: RationalTime,
) -> Result<LowerBound<RationalTime, Vec<LinkId>>, HierarchyError> {
    let distance = store_and_forward_distance(hierarchy, payload, source, destination)?;
    let finite = distance.distance.ok_or(HierarchyError::NoDirectedRoute {
        source,
        destination,
    })?;
    Ok(LowerBound {
        value: origin_valid_at.checked_add(finite)?,
        witnesses: vec![distance.route],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Computes Proposition 2.32's maximum of augmented critical path and
/// exclusive-link workload. This is a lower bound, never a latency prediction.
///
/// # Errors
///
/// Returns an error for a missing affine model or invalid schedule/model
/// relation.
#[allow(clippy::too_many_lines)]
pub fn augmented_timing_lower_bound(
    materialization: &MaterializationIr,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
) -> Result<AugmentedTimingLowerBound, HierarchyError> {
    let affine = validate_affine_transfer_schedule(materialization, placed, schedule)?;
    let compute_count = placed.compute_placements.len();
    let action_count = compute_count + placed.transfers.len();
    let mut weights = vec![RationalTime::from_units(0); action_count];
    for action in &schedule.compute.actions {
        weights[action.action.0 as usize] = RationalTime::from_units(
            action
                .completion
                .0
                .checked_sub(action.start.0)
                .ok_or(HierarchyError::TimeUnderflow)?,
        );
    }
    for witness in &affine.transfers {
        weights[compute_count + witness.transfer.0 as usize] = witness.duration;
    }
    let mut predecessors = vec![Vec::new(); action_count];
    let mut successors = vec![Vec::new(); action_count];
    let mut indegree = vec![0_usize; action_count];
    for edge in &placed.primitive_precedence {
        let before = augmented_index(compute_count, edge.before);
        let after = augmented_index(compute_count, edge.after);
        predecessors[after].push(before);
        successors[before].push(after);
        indegree[after] += 1;
    }
    let mut frontier = BTreeSet::new();
    for (index, degree) in indegree.iter().enumerate() {
        if *degree == 0 {
            frontier.insert(index);
        }
    }
    let mut longest = vec![RationalTime::from_units(0); action_count];
    let mut previous = vec![None; action_count];
    let mut visited = 0_usize;
    while let Some(index) = frontier.pop_first() {
        visited += 1;
        let best_predecessor = predecessors[index]
            .iter()
            .copied()
            .max_by_key(|predecessor| longest[*predecessor]);
        let prefix = best_predecessor.map_or_else(
            || RationalTime::from_units(0),
            |predecessor| longest[predecessor],
        );
        longest[index] = prefix.checked_add(weights[index])?;
        previous[index] = best_predecessor;
        for successor in &successors[index] {
            indegree[*successor] -= 1;
            if indegree[*successor] == 0 {
                frontier.insert(*successor);
            }
        }
    }
    if visited != action_count {
        return Err(HierarchyError::AugmentedPrecedenceCycle(
            AugmentedActionId::Compute(ActionId(0)),
        ));
    }
    let critical_end = (0..action_count)
        .max_by_key(|index| longest[*index])
        .unwrap_or(0);
    let critical_path = longest
        .get(critical_end)
        .copied()
        .unwrap_or_else(|| RationalTime::from_units(0));
    let mut critical_indices = Vec::new();
    if action_count > 0 {
        let mut cursor = Some(critical_end);
        while let Some(index) = cursor {
            critical_indices.push(index);
            cursor = previous[index];
        }
        critical_indices.reverse();
    }
    let critical_chain = critical_indices
        .into_iter()
        .map(|index| action_from_index(compute_count, index))
        .collect::<Vec<_>>();
    let maximum_exclusive_workload = affine
        .exclusive_workloads
        .iter()
        .map(|workload| workload.duration)
        .max()
        .unwrap_or_else(|| RationalTime::from_units(0));
    let value = critical_path.max(maximum_exclusive_workload);
    let mut witnesses = Vec::new();
    if critical_path == value {
        witnesses.push(AugmentedTimingWitness::CriticalChain(
            critical_chain.clone(),
        ));
    }
    for workload in &affine.exclusive_workloads {
        if workload.duration == value {
            witnesses.push(AugmentedTimingWitness::ExclusiveLink {
                link: workload.link,
                transfers: workload.transfers.clone(),
            });
        }
    }
    Ok(AugmentedTimingLowerBound {
        value,
        critical_path,
        critical_chain,
        maximum_exclusive_workload,
        witnesses,
        mathematical_status: MathematicalStatus::LowerBound,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Applies Proposition 2.33 under explicit single-transfer isolation
/// hypotheses.
///
/// # Errors
///
/// Returns an error if any hypothesis is absent or rational arithmetic fails.
pub fn analyze_hidden_transfer(
    source_ready: RationalTime,
    transfer_duration: RationalTime,
    independent_ready: RationalTime,
    suffix_duration: RationalTime,
    assumptions: SingleTransferIsolationAssumptions,
) -> Result<HiddenTransferAnalysis, HierarchyError> {
    if !assumptions.no_other_precedence_constraint
        || !assumptions.no_other_resource_constraint
        || !assumptions.fixed_suffix
    {
        return Err(HierarchyError::LatencyHidingAssumptionsMissing);
    }
    let transfer_ready = source_ready.checked_add(transfer_duration)?;
    let minimum_makespan = transfer_ready
        .max(independent_ready)
        .checked_add(suffix_duration)?;
    let no_transfer_readiness = independent_ready.checked_add(suffix_duration)?;
    let zero_latency_penalty = transfer_ready <= independent_ready;
    let latest_zero_penalty_start = zero_latency_penalty
        .then(|| independent_ready.checked_sub(transfer_duration))
        .transpose()?;
    Ok(HiddenTransferAnalysis {
        source_ready,
        transfer_duration,
        independent_ready,
        suffix_duration,
        minimum_makespan,
        no_transfer_readiness,
        zero_latency_penalty,
        latest_zero_penalty_start,
        assumptions,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Content identity of the complete declared hierarchy/movement plan.
///
/// The identity is downstream from the materialization fingerprint. It does
/// not alter Core target, candidate, claim, or certificate identities.
#[must_use]
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn hierarchy_plan_fingerprint(
    materialization_fingerprint: Digest,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
    residence: &LocallyLegalResidencePlan,
    baselines: &[StoreBaseline],
    workspaces: &[WorkspaceRequirement],
) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.hierarchy-movement-plan.v1");
    canonical.field_digest("materialization", materialization_fingerprint);
    canonical.field_str("name", &placed.name);
    canonical.field_u64("store_count", placed.hierarchy.stores.len() as u64);
    for store in &placed.hierarchy.stores {
        canonical.field_u64("store_id", u64::from(store.id.0));
        canonical.field_str("store_name", &store.name);
        canonical.field_u64("usable_capacity", store.usable_capacity.0);
    }
    canonical.field_u64("link_count", placed.hierarchy.links.len() as u64);
    for link in &placed.hierarchy.links {
        canonical.field_u64("link_id", u64::from(link.id.0));
        canonical.field_str("link_name", &link.name);
        canonical.field_u64("link_source", u64::from(link.source.0));
        canonical.field_u64("link_destination", u64::from(link.destination.0));
        canonical.field_bool("has_affine_model", link.affine_model.is_some());
        if let Some(model) = &link.affine_model {
            canonical_time(&mut canonical, "startup", model.startup);
            canonical.field_u64("rate_payload_bytes", model.payload_bytes.get());
            canonical.field_u64("rate_time_units", model.time_units.get());
            canonical.field_bool("exclusive", model.exclusive);
        }
    }
    canonical.field_u64(
        "compute_placement_count",
        placed.compute_placements.len() as u64,
    );
    for (index, store) in placed.compute_placements.iter().enumerate() {
        canonical.field_u64("compute_action", index as u64);
        canonical.field_u64("compute_store", u64::from(store.0));
    }
    canonical.field_u64("transfer_count", placed.transfers.len() as u64);
    for transfer in &placed.transfers {
        canonical.field_u64("transfer_id", u64::from(transfer.id.0));
        canonical.field_str("transfer_name", &transfer.name);
        canonical.field_u64("transfer_value", u64::from(transfer.value.0));
        canonical.field_u64("transfer_link", u64::from(transfer.link.0));
    }
    canonical.field_u64("precedence_count", placed.primitive_precedence.len() as u64);
    for edge in &placed.primitive_precedence {
        canonical_augmented_action(&mut canonical, "before", edge.before);
        canonical_augmented_action(&mut canonical, "after", edge.after);
    }
    let mut initial = placed.initial_replicas.clone();
    initial.sort_by_key(|placement| placement.value);
    canonical.field_u64("initial_count", initial.len() as u64);
    for placement in initial {
        canonical.field_u64("initial_value", u64::from(placement.value.0));
        let mut stores = placement.stores;
        stores.sort_unstable();
        canonical.field_u64("initial_store_count", stores.len() as u64);
        for store in stores {
            canonical.field_u64("initial_store", u64::from(store.0));
        }
    }
    let mut observations = placed.observations.clone();
    observations.sort_by_key(|placement| placement.value);
    canonical.field_u64("observation_count", observations.len() as u64);
    for observation in observations {
        canonical.field_u64("observed_value", u64::from(observation.value.0));
        canonical.field_u64("observation_store", u64::from(observation.store.0));
    }
    canonical.field_u64(
        "compute_schedule_count",
        schedule.compute.actions.len() as u64,
    );
    for action in &schedule.compute.actions {
        canonical.field_u64("scheduled_compute", u64::from(action.action.0));
        canonical.field_u64("compute_start", action.start.0);
        canonical.field_u64("compute_completion", action.completion.0);
    }
    canonical.field_u64("transfer_schedule_count", schedule.transfers.len() as u64);
    for transfer in &schedule.transfers {
        canonical.field_u64("scheduled_transfer", u64::from(transfer.transfer.0));
        canonical_time(&mut canonical, "transfer_start", transfer.start);
        canonical_time(&mut canonical, "transfer_completion", transfer.completion);
    }
    canonical_time(
        &mut canonical,
        "observation_time",
        schedule.observation_time,
    );
    canonical.field_u64("episode_count", residence.episodes.len() as u64);
    for episode in &residence.episodes {
        canonical.field_u64("episode_id", u64::from(episode.id.0));
        canonical.field_u64("episode_value", u64::from(episode.value.0));
        canonical.field_u64("episode_store", u64::from(episode.store.0));
        canonical_time(&mut canonical, "reserved_from", episode.reserved_from);
        canonical_time(&mut canonical, "valid_from", episode.valid_from);
        match episode.released_at {
            ReplicaResidenceEnd::Finite(end) => {
                canonical.field_bool("retained_episode", false);
                canonical_time(&mut canonical, "released_at", end);
            }
            ReplicaResidenceEnd::Retained => {
                canonical.field_bool("retained_episode", true);
            }
        }
        match episode.origin {
            ReplicaOrigin::Initial => {
                canonical.field_str("origin_kind", "initial");
            }
            ReplicaOrigin::Compute(action) => {
                canonical.field_str("origin_kind", "compute");
                canonical.field_u64("origin_id", u64::from(action.0));
            }
            ReplicaOrigin::Copy(transfer) => {
                canonical.field_str("origin_kind", "copy");
                canonical.field_u64("origin_id", u64::from(transfer.0));
            }
        }
    }
    let mut baselines = baselines.to_vec();
    baselines.sort_by_key(|baseline| baseline.store);
    canonical.field_u64("baseline_count", baselines.len() as u64);
    for baseline in baselines {
        canonical.field_u64("baseline_store", u64::from(baseline.store.0));
        canonical.field_u64("baseline_bytes", baseline.footprint.0);
    }
    let mut workspaces = workspaces.to_vec();
    workspaces.sort_by_key(|workspace| workspace.action);
    canonical.field_u64("workspace_count", workspaces.len() as u64);
    for workspace in workspaces {
        canonical.field_u64("workspace_action", u64::from(workspace.action.0));
        canonical.field_u64("workspace_bytes", workspace.footprint.0);
    }
    canonical.finish()
}

fn canonical_time(canonical: &mut CanonicalBytes, name: &str, time: RationalTime) {
    canonical.field_u64(&format!("{name}_numerator"), time.numerator());
    canonical.field_u64(&format!("{name}_denominator"), time.denominator());
}

fn canonical_augmented_action(
    canonical: &mut CanonicalBytes,
    name: &str,
    action: AugmentedActionId,
) {
    match action {
        AugmentedActionId::Compute(id) => {
            canonical.field_str(&format!("{name}_kind"), "compute");
            canonical.field_u64(&format!("{name}_id"), u64::from(id.0));
        }
        AugmentedActionId::Transfer(id) => {
            canonical.field_str(&format!("{name}_kind"), "transfer");
            canonical.field_u64(&format!("{name}_id"), u64::from(id.0));
        }
    }
}

fn require_common_execution(
    materialization: &MaterializationIr,
    graph: &ExecutionGraph,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
) -> Result<(), HierarchyError> {
    if materialization.execution == graph.id
        && placed.execution == graph.id
        && schedule.execution == graph.id
    {
        Ok(())
    } else {
        Err(HierarchyError::ExecutionMismatch)
    }
}

fn validate_store_id(stores: &[Store], id: StoreId) -> Result<(), HierarchyError> {
    if stores
        .get(id.0 as usize)
        .is_some_and(|store| store.id == id)
    {
        Ok(())
    } else {
        Err(HierarchyError::InvalidStore(id))
    }
}

fn validate_value(
    materialization: &MaterializationIr,
    id: MaterializationId,
) -> Result<&crate::DeclaredMaterializedValue, HierarchyError> {
    materialization
        .values
        .get(id.0 as usize)
        .filter(|value| value.id == id)
        .ok_or(HierarchyError::InvalidMaterialization(id))
}

fn value_footprint(
    materialization: &MaterializationIr,
    id: MaterializationId,
) -> Result<Bytes, HierarchyError> {
    Ok(validate_value(materialization, id)?.footprint)
}

fn checked_add_bytes(left: Bytes, right: Bytes) -> Result<Bytes, HierarchyError> {
    left.0
        .checked_add(right.0)
        .map(Bytes)
        .ok_or(HierarchyError::ByteOverflow)
}

fn validate_augmented_action(
    graph: &ExecutionGraph,
    transfers: &[TransferAction],
    action: AugmentedActionId,
) -> Result<(), HierarchyError> {
    let valid = match action {
        AugmentedActionId::Compute(id) => graph.action(id).is_some(),
        AugmentedActionId::Transfer(id) => transfers
            .get(id.0 as usize)
            .is_some_and(|transfer| transfer.id == id),
    };
    if valid {
        Ok(())
    } else {
        Err(HierarchyError::InvalidAugmentedAction(action))
    }
}

fn augmented_index(compute_count: usize, action: AugmentedActionId) -> usize {
    match action {
        AugmentedActionId::Compute(id) => id.0 as usize,
        AugmentedActionId::Transfer(id) => compute_count + id.0 as usize,
    }
}

fn action_from_index(compute_count: usize, index: usize) -> AugmentedActionId {
    if index < compute_count {
        AugmentedActionId::Compute(ActionId(u32::try_from(index).unwrap_or(u32::MAX)))
    } else {
        AugmentedActionId::Transfer(TransferId(
            u32::try_from(index - compute_count).unwrap_or(u32::MAX),
        ))
    }
}

fn action_start(
    compute: &TimedSchedule,
    transfers: &[TimedTransfer],
    action: AugmentedActionId,
) -> Result<RationalTime, HierarchyError> {
    match action {
        AugmentedActionId::Compute(id) => compute
            .start(id)
            .map(RationalTime::from)
            .ok_or(HierarchyError::InvalidComputeAction(id)),
        AugmentedActionId::Transfer(id) => transfers
            .get(id.0 as usize)
            .filter(|transfer| transfer.transfer == id)
            .map(|transfer| transfer.start)
            .ok_or(HierarchyError::InvalidTransfer(id)),
    }
}

fn action_completion(
    compute: &TimedSchedule,
    transfers: &[TimedTransfer],
    action: AugmentedActionId,
) -> Result<RationalTime, HierarchyError> {
    match action {
        AugmentedActionId::Compute(id) => compute
            .completion(id)
            .map(RationalTime::from)
            .ok_or(HierarchyError::InvalidComputeAction(id)),
        AugmentedActionId::Transfer(id) => transfers
            .get(id.0 as usize)
            .filter(|transfer| transfer.transfer == id)
            .map(|transfer| transfer.completion)
            .ok_or(HierarchyError::InvalidTransfer(id)),
    }
}

fn require_unique_origin(
    episodes: &[ReplicaEpisode],
    origin: ReplicaOrigin,
    value: MaterializationId,
) -> Result<(), HierarchyError> {
    let count = episodes
        .iter()
        .filter(|episode| episode.origin == origin && episode.value == value)
        .count();
    match count {
        0 => Err(HierarchyError::MissingOriginEpisode(origin)),
        1 => Ok(()),
        _ => Err(HierarchyError::DuplicateOriginEpisode(origin)),
    }
}

fn find_covering_episode(
    episodes: &[ReplicaEpisode],
    value: MaterializationId,
    store: StoreId,
    start: RationalTime,
    completion: RationalTime,
) -> Option<&ReplicaEpisode> {
    episodes.iter().find(|episode| {
        episode.value == value && episode.store == store && episode.valid_through(start, completion)
    })
}

fn derive_no_teleportation(
    materialization: &MaterializationIr,
    graph: &ExecutionGraph,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
    episodes: &[ReplicaEpisode],
) -> Result<NoTeleportationCertificate, HierarchyError> {
    let mut paths = Vec::new();
    for action in &graph.actions {
        let destination = placed
            .compute_store(action.id)
            .ok_or(HierarchyError::InvalidComputeAction(action.id))?;
        let (start, completion) = schedule.compute_interval(action.id)?;
        for value in materialization
            .values
            .iter()
            .filter(|value| value.consumers.binary_search(&action.id).is_ok())
        {
            let origins = origin_stores(materialization, placed, value.id)?;
            if origins.contains(&destination) {
                continue;
            }
            let local = find_covering_episode(episodes, value.id, destination, start, completion)
                .ok_or(HierarchyError::MissingLocalInputReplica {
                action: action.id,
                value: value.id,
                store: destination,
            })?;
            let (origin, stores, transfers) =
                trace_episode_genealogy(placed, schedule, episodes, local, &mut HashSet::new())?;
            if !origins.contains(&origin) {
                return Err(HierarchyError::TeleportationGenealogyBroken(local.id));
            }
            paths.push(NoTeleportationPath {
                consumer: action.id,
                value: value.id,
                origin_store: origin,
                destination_store: destination,
                stores,
                transfers,
            });
        }
    }
    Ok(NoTeleportationCertificate {
        paths,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn trace_episode_genealogy(
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
    episodes: &[ReplicaEpisode],
    episode: &ReplicaEpisode,
    visiting: &mut HashSet<ReplicaEpisodeId>,
) -> Result<(StoreId, Vec<StoreId>, Vec<TransferId>), HierarchyError> {
    if !visiting.insert(episode.id) {
        return Err(HierarchyError::TeleportationGenealogyBroken(episode.id));
    }
    let result = match episode.origin {
        ReplicaOrigin::Initial | ReplicaOrigin::Compute(_) => {
            (episode.store, vec![episode.store], Vec::new())
        }
        ReplicaOrigin::Copy(transfer_id) => {
            let transfer = placed
                .transfer(transfer_id)
                .ok_or(HierarchyError::InvalidTransfer(transfer_id))?;
            let link = placed
                .hierarchy
                .link(transfer.link)
                .ok_or(HierarchyError::InvalidLink(transfer.link))?;
            let timed = schedule
                .transfer(transfer_id)
                .ok_or(HierarchyError::InvalidTransfer(transfer_id))?;
            let source = find_covering_episode(
                episodes,
                transfer.value,
                link.source,
                timed.start,
                timed.completion,
            )
            .ok_or(HierarchyError::MissingTransferSourceReplica {
                transfer: transfer_id,
                value: transfer.value,
                store: link.source,
            })?;
            let (origin, mut stores, mut transfers) =
                trace_episode_genealogy(placed, schedule, episodes, source, visiting)?;
            stores.push(episode.store);
            transfers.push(transfer_id);
            (origin, stores, transfers)
        }
    };
    visiting.remove(&episode.id);
    Ok(result)
}

fn origin_stores(
    materialization: &MaterializationIr,
    placed: &PlacedAugmentedExecution,
    value: MaterializationId,
) -> Result<Vec<StoreId>, HierarchyError> {
    if let Some(stores) = placed.initial_stores(value) {
        return Ok(stores.to_vec());
    }
    let producer = validate_value(materialization, value)?
        .producer
        .ok_or(HierarchyError::InvalidMaterialization(value))?;
    placed
        .compute_store(producer)
        .map(|store| vec![store])
        .ok_or(HierarchyError::InvalidComputeAction(producer))
}

fn derive_replica_count_events(
    materialization: &MaterializationIr,
    episodes: &[ReplicaEpisode],
) -> Vec<ReplicaCountEvent> {
    let mut event_times = BTreeSet::new();
    for episode in episodes {
        event_times.insert(episode.valid_from);
        if let ReplicaResidenceEnd::Finite(end) = episode.released_at {
            event_times.insert(end);
        }
    }
    let mut events = Vec::new();
    for value in &materialization.values {
        for time in &event_times {
            let born = episodes
                .iter()
                .filter(|episode| episode.value == value.id && episode.valid_from == *time)
                .count();
            let released = episodes
                .iter()
                .filter(|episode| {
                    episode.value == value.id
                        && episode.released_at == ReplicaResidenceEnd::Finite(*time)
                })
                .count();
            if born == 0 && released == 0 {
                continue;
            }
            let before = episodes
                .iter()
                .filter(|episode| {
                    episode.value == value.id
                        && episode.valid_from < *time
                        && end_at_least(episode.released_at, *time)
                })
                .count();
            let after = episodes
                .iter()
                .filter(|episode| episode.value == value.id && episode.is_valid_at(*time))
                .count();
            events.push(ReplicaCountEvent {
                time: *time,
                value: value.id,
                before,
                born,
                released,
                after,
            });
        }
    }
    events
}

fn end_after(end: ReplicaResidenceEnd, time: RationalTime) -> bool {
    match end {
        ReplicaResidenceEnd::Finite(end) => end > time,
        ReplicaResidenceEnd::Retained => true,
    }
}

fn end_at_least(end: ReplicaResidenceEnd, time: RationalTime) -> bool {
    match end {
        ReplicaResidenceEnd::Finite(end) => end >= time,
        ReplicaResidenceEnd::Retained => true,
    }
}

fn intervals_overlap(
    left_start: RationalTime,
    left_end: RationalTime,
    right_start: RationalTime,
    right_end: RationalTime,
) -> bool {
    left_start < right_end && right_start < left_end
}

fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

fn gcd_u128(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

fn reduce_u128_time(numerator: u128, denominator: u128) -> Result<RationalTime, HierarchyError> {
    let divisor = gcd_u128(numerator, denominator);
    let numerator = u64::try_from(numerator / divisor).map_err(|_| HierarchyError::TimeOverflow)?;
    let denominator =
        u64::try_from(denominator / divisor).map_err(|_| HierarchyError::TimeOverflow)?;
    RationalTime::new(numerator, denominator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_analysis::ActionDuration;

    fn build_chain() -> (ExecutionGraph, MaterializationIr) {
        let source = include_str!("../../../examples/reservation_chain.ritl");
        let ast = ritl_syntax::parse_source(source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let semantics = ritl_semantics::lower(&hir).expect("semantic IR builds");
        let executions = ritl_execution::lower(&hir, &semantics).expect("execution IR builds");
        let graph = executions.graphs[0].clone();
        let materialization = MaterializationIr::from_hir(&hir.materialization_plans[0], &graph)
            .expect("materialization builds");
        (graph, materialization)
    }

    fn hierarchy(exclusive: bool) -> FiniteMemoryHierarchy {
        FiniteMemoryHierarchy::new(
            vec![
                Store {
                    id: StoreId(0),
                    name: "H".to_owned(),
                    usable_capacity: Bytes(20),
                },
                Store {
                    id: StoreId(1),
                    name: "G".to_owned(),
                    usable_capacity: Bytes(13),
                },
            ],
            vec![DirectedLink {
                id: LinkId(0),
                name: "H_to_G".to_owned(),
                source: StoreId(0),
                destination: StoreId(1),
                affine_model: Some(AffineIsolatedLinkModel {
                    startup: RationalTime::from_units(1),
                    payload_bytes: NonZeroU64::new(3).expect("positive rate"),
                    time_units: NonZeroU64::MIN,
                    exclusive,
                    evidence_source: EvidenceSource::Assumption,
                }),
            }],
        )
        .expect("hierarchy")
    }

    fn placed(
        graph: &ExecutionGraph,
        materialization: &MaterializationIr,
        exclusive: bool,
    ) -> PlacedAugmentedExecution {
        PlacedAugmentedExecution::new(
            "host-device",
            graph,
            materialization,
            hierarchy(exclusive),
            vec![StoreId(0), StoreId(1)],
            vec![TransferAction {
                id: TransferId(0),
                name: "X_mu".to_owned(),
                value: MaterializationId(0),
                link: LinkId(0),
            }],
            vec![AugmentedPrecedenceEdge {
                before: AugmentedActionId::Compute(ActionId(0)),
                after: AugmentedActionId::Transfer(TransferId(0)),
            }],
            vec![],
            vec![ObservationPlacement {
                value: MaterializationId(1),
                store: StoreId(1),
            }],
        )
        .expect("placed execution")
    }

    fn compute_schedule(graph: &ExecutionGraph, second_start: u64) -> TimedSchedule {
        TimedSchedule::from_starts_and_durations(
            graph,
            &[AbstractTime(0), AbstractTime(second_start)],
            &[
                ActionDuration::new(2).expect("positive"),
                ActionDuration::new(3).expect("positive"),
            ],
        )
        .expect("compute schedule")
    }

    fn schedule(
        graph: &ExecutionGraph,
        placed: &PlacedAugmentedExecution,
        second_start: u64,
    ) -> AugmentedTimedSchedule {
        AugmentedTimedSchedule::new(
            placed,
            compute_schedule(graph, second_start),
            vec![TimedTransfer {
                transfer: TransferId(0),
                start: RationalTime::from_units(2),
                completion: RationalTime::from_units(5),
            }],
            RationalTime::from_units(second_start + 3),
        )
        .expect("augmented schedule")
    }

    fn episodes() -> Vec<ReplicaEpisode> {
        vec![
            ReplicaEpisode {
                id: ReplicaEpisodeId(0),
                value: MaterializationId(0),
                store: StoreId(0),
                reserved_from: RationalTime::from_units(0),
                valid_from: RationalTime::from_units(2),
                released_at: ReplicaResidenceEnd::Finite(RationalTime::from_units(5)),
                origin: ReplicaOrigin::Compute(ActionId(0)),
            },
            ReplicaEpisode {
                id: ReplicaEpisodeId(1),
                value: MaterializationId(0),
                store: StoreId(1),
                reserved_from: RationalTime::from_units(2),
                valid_from: RationalTime::from_units(5),
                released_at: ReplicaResidenceEnd::Finite(RationalTime::from_units(8)),
                origin: ReplicaOrigin::Copy(TransferId(0)),
            },
            ReplicaEpisode {
                id: ReplicaEpisodeId(2),
                value: MaterializationId(1),
                store: StoreId(1),
                reserved_from: RationalTime::from_units(5),
                valid_from: RationalTime::from_units(8),
                released_at: ReplicaResidenceEnd::Retained,
                origin: ReplicaOrigin::Compute(ActionId(1)),
            },
        ]
    }

    #[test]
    fn complete_object_copy_is_locally_legal_and_cannot_teleport() {
        let (graph, materialization) = build_chain();
        let placed = placed(&graph, &materialization, true);
        let schedule = schedule(&graph, &placed, 5);
        let legal =
            validate_residence_plan(&materialization, &graph, &placed, &schedule, &episodes())
                .expect("locally legal residence plan");

        assert_eq!(legal.no_teleportation.paths.len(), 1);
        let path = &legal.no_teleportation.paths[0];
        assert_eq!(path.stores, vec![StoreId(0), StoreId(1)]);
        assert_eq!(path.transfers, vec![TransferId(0)]);
        let at_five = legal
            .replica_count_events
            .iter()
            .find(|event| {
                event.value == MaterializationId(0) && event.time == RationalTime::from_units(5)
            })
            .expect("copy completion event");
        assert_eq!(
            (
                at_five.before,
                at_five.born,
                at_five.released,
                at_five.after
            ),
            (1, 1, 1, 1)
        );

        let traffic = declared_link_traffic(&materialization, &placed).expect("traffic");
        assert_eq!(traffic.total_payload, Bytes(6));
        let cut = store_cut_traffic_bound(
            &materialization,
            &placed,
            &legal,
            &[StoreId(1)],
            CompleteObjectCutAssumptions::declared(EvidenceSource::TrustedDefinition),
        )
        .expect("cut theorem");
        assert_eq!(cut.declared_traffic.value, Bytes(6));
        assert_eq!(cut.lower_bound.value, Bytes(6));
        assert_eq!(cut.gap, Bytes(0));

        let affine = validate_affine_transfer_schedule(&materialization, &placed, &schedule)
            .expect("affine schedule");
        assert_eq!(affine.transfers[0].duration, RationalTime::from_units(3));
        let propagation = store_and_forward_propagation_bound(
            &placed.hierarchy,
            Bytes(6),
            StoreId(0),
            StoreId(1),
            RationalTime::from_units(2),
        )
        .expect("store-and-forward bound");
        assert_eq!(propagation.value, RationalTime::from_units(5));
        assert_eq!(propagation.witnesses, vec![vec![LinkId(0)]]);
        let timing = augmented_timing_lower_bound(&materialization, &placed, &schedule)
            .expect("augmented timing lower bound");
        assert_eq!(timing.critical_path, RationalTime::from_units(5));
        assert_eq!(
            timing.maximum_exclusive_workload,
            RationalTime::from_units(3)
        );
        assert_eq!(timing.value, RationalTime::from_units(5));
        let hidden = analyze_hidden_transfer(
            RationalTime::from_units(2),
            RationalTime::from_units(3),
            RationalTime::from_units(5),
            RationalTime::from_units(3),
            SingleTransferIsolationAssumptions::declared(EvidenceSource::Assumption),
        )
        .expect("hidden-transfer identity");
        assert!(hidden.zero_latency_penalty);
        assert_eq!(hidden.minimum_makespan, RationalTime::from_units(8));
        assert_eq!(
            hidden.latest_zero_penalty_start,
            Some(RationalTime::from_units(2))
        );
        let fingerprint =
            hierarchy_plan_fingerprint(Digest::ZERO, &placed, &schedule, &legal, &[], &[]);
        assert_eq!(
            fingerprint,
            hierarchy_plan_fingerprint(Digest::ZERO, &placed, &schedule, &legal, &[], &[])
        );
        assert_ne!(
            fingerprint,
            hierarchy_plan_fingerprint(
                Digest::ZERO,
                &placed,
                &schedule,
                &legal,
                &[StoreBaseline {
                    store: StoreId(0),
                    footprint: Bytes(1),
                }],
                &[]
            )
        );
    }

    #[test]
    fn reservation_before_copy_completion_is_not_valid_content() {
        let (graph, materialization) = build_chain();
        let placed = placed(&graph, &materialization, false);
        let schedule = schedule(&graph, &placed, 4);
        let mut early_episodes = episodes();
        early_episodes[2].reserved_from = RationalTime::from_units(4);
        early_episodes[2].valid_from = RationalTime::from_units(7);
        let error = validate_residence_plan(
            &materialization,
            &graph,
            &placed,
            &schedule,
            &early_episodes,
        )
        .expect_err("B starts before the destination becomes valid");
        assert_eq!(
            error,
            HierarchyError::MissingLocalInputReplica {
                action: ActionId(1),
                value: MaterializationId(0),
                store: StoreId(1),
            }
        );
    }

    #[test]
    fn aggregate_capacity_can_pass_while_one_store_overflows() {
        let (graph, materialization) = build_chain();
        let placed = placed(&graph, &materialization, false);
        let schedule = schedule(&graph, &placed, 5);
        let legal =
            validate_residence_plan(&materialization, &graph, &placed, &schedule, &episodes())
                .expect("legal plan");
        let capacity = check_storewise_capacity(
            &materialization,
            &graph,
            &placed,
            &schedule,
            &legal,
            &[StoreBaseline {
                store: StoreId(0),
                footprint: Bytes(8),
            }],
            &[WorkspaceRequirement {
                action: ActionId(1),
                footprint: Bytes(3),
            }],
        )
        .expect("capacity sweep");
        assert!(capacity.aggregate_peak <= capacity.aggregate_capacity);
        assert!(!capacity.feasible);
        assert!(capacity
            .overflows
            .iter()
            .any(|overflow| overflow.store == StoreId(1) && overflow.excess == Bytes(4)));
    }

    #[test]
    fn omitting_the_copy_produces_a_local_access_witness() {
        let (graph, materialization) = build_chain();
        let placed = PlacedAugmentedExecution::new(
            "teleport",
            &graph,
            &materialization,
            hierarchy(false),
            vec![StoreId(0), StoreId(1)],
            vec![],
            vec![],
            vec![],
            vec![ObservationPlacement {
                value: MaterializationId(1),
                store: StoreId(1),
            }],
        )
        .expect("placed execution");
        let schedule = AugmentedTimedSchedule::new(
            &placed,
            compute_schedule(&graph, 5),
            vec![],
            RationalTime::from_units(8),
        )
        .expect("schedule");
        let without_copy = vec![
            episodes()[0].clone(),
            ReplicaEpisode {
                id: ReplicaEpisodeId(1),
                ..episodes()[2].clone()
            },
        ];
        let error =
            validate_residence_plan(&materialization, &graph, &placed, &schedule, &without_copy)
                .expect_err("remote value cannot teleport");
        assert!(matches!(
            error,
            HierarchyError::MissingLocalInputReplica {
                action: ActionId(1),
                value: MaterializationId(0),
                store: StoreId(1)
            }
        ));
    }

    #[test]
    fn cut_hypotheses_and_affine_duration_are_not_implicit() {
        let (graph, materialization) = build_chain();
        let placed = placed(&graph, &materialization, false);
        let schedule = schedule(&graph, &placed, 5);
        let legal =
            validate_residence_plan(&materialization, &graph, &placed, &schedule, &episodes())
                .expect("legal plan");
        let missing = store_cut_traffic_bound(
            &materialization,
            &placed,
            &legal,
            &[StoreId(1)],
            CompleteObjectCutAssumptions {
                immutable_complete_object_copies: true,
                no_in_flight_representation_change: true,
                no_internal_recomputation: false,
                evidence_source: EvidenceSource::Assumption,
            },
        )
        .expect_err("cut theorem needs every hypothesis");
        assert_eq!(missing, HierarchyError::CutAssumptionsMissing);

        let wrong_schedule = AugmentedTimedSchedule::new(
            &placed,
            compute_schedule(&graph, 6),
            vec![TimedTransfer {
                transfer: TransferId(0),
                start: RationalTime::from_units(2),
                completion: RationalTime::from_units(6),
            }],
            RationalTime::from_units(9),
        )
        .expect("structurally legal schedule");
        let mismatch =
            validate_affine_transfer_schedule(&materialization, &placed, &wrong_schedule)
                .expect_err("affine duration is checked");
        assert!(matches!(
            mismatch,
            HierarchyError::AffineDurationMismatch {
                transfer: TransferId(0),
                ..
            }
        ));
    }
}
