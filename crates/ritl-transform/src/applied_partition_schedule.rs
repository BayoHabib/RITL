use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_analysis::ActionDuration;
use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::ActionId;
use ritl_materialization::{
    materialization_fingerprint, AbstractTime, MaterializationId, MaterializationIr, StoreId,
    TimedSchedule,
};

use crate::{
    audit_applied_partition_transfer_candidate, audit_rewrite_transaction,
    AppliedPartitionTransferCandidate, AppliedPartitionTransferError, RebuildComponent,
    RewriteArtifact, RewriteObligation, RewriteOperation, RewriteTransaction,
    RewriteTransactionError,
};

pub const APPLIED_PARTITION_SCHEDULE_SCHEMA: &str = "ritl.partition-transfer.schedule.candidate/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FragmentResidenceSubject {
    Whole(MaterializationId),
    Fragment {
        value: MaterializationId,
        partition: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentReplicaOrigin {
    Initial,
    Compute(ActionId),
    Hop(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentResidenceEnd {
    Finite(u64),
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedPartitionHop {
    pub event: u32,
    pub start: u64,
    pub completion: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FragmentReplicaEpisode {
    pub id: u32,
    pub subject: FragmentResidenceSubject,
    pub store: StoreId,
    pub payload_bytes: u64,
    pub reserved_from: u64,
    pub valid_from: u64,
    pub released_at: FragmentResidenceEnd,
    pub origin: FragmentReplicaOrigin,
}

impl FragmentReplicaEpisode {
    fn covers(&self, start: u64, completion: u64) -> bool {
        self.valid_from <= start
            && match self.released_at {
                FragmentResidenceEnd::Finite(end) => end >= completion,
                FragmentResidenceEnd::Retained => true,
            }
    }

    fn reserved_at(&self, time: u64) -> bool {
        self.reserved_from <= time
            && match self.released_at {
                FragmentResidenceEnd::Finite(end) => time < end,
                FragmentResidenceEnd::Retained => true,
            }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FragmentNoTeleportationPath {
    pub partition: u64,
    pub stores: Vec<StoreId>,
    pub hop_events: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FragmentStorePeak {
    pub store: StoreId,
    pub peak_bytes: u64,
    pub capacity_bytes: u64,
    pub peak_times: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedPartitionScheduleCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    partition_transaction: RewriteTransaction,
    source_partition: AppliedPartitionTransferCandidate,
    compute_placements: Vec<StoreId>,
    compute_schedule: TimedSchedule,
    hop_schedule: Vec<TimedPartitionHop>,
    observation_time: u64,
    episodes: Vec<FragmentReplicaEpisode>,
    no_teleportation_paths: Vec<FragmentNoTeleportationPath>,
    store_peaks: Vec<FragmentStorePeak>,
    capacity_feasible: bool,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedPartitionScheduleCandidate {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn source_transaction(&self) -> Digest {
        self.source_transaction
    }
    #[must_use]
    pub const fn partition_transaction(&self) -> &RewriteTransaction {
        &self.partition_transaction
    }
    #[must_use]
    pub const fn source_partition(&self) -> &AppliedPartitionTransferCandidate {
        &self.source_partition
    }
    #[must_use]
    pub fn compute_placements(&self) -> &[StoreId] {
        &self.compute_placements
    }
    #[must_use]
    pub const fn compute_schedule(&self) -> &TimedSchedule {
        &self.compute_schedule
    }
    #[must_use]
    pub fn hop_schedule(&self) -> &[TimedPartitionHop] {
        &self.hop_schedule
    }
    #[must_use]
    pub const fn observation_time(&self) -> u64 {
        self.observation_time
    }
    #[must_use]
    pub fn episodes(&self) -> &[FragmentReplicaEpisode] {
        &self.episodes
    }
    #[must_use]
    pub fn no_teleportation_paths(&self) -> &[FragmentNoTeleportationPath] {
        &self.no_teleportation_paths
    }
    #[must_use]
    pub fn store_peaks(&self) -> &[FragmentStorePeak] {
        &self.store_peaks
    }
    #[must_use]
    pub const fn capacity_feasible(&self) -> bool {
        self.capacity_feasible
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
pub enum AppliedPartitionScheduleError {
    Transaction(RewriteTransactionError),
    Partition(AppliedPartitionTransferError),
    MovementIdentityMismatch,
    ValueMismatch,
    SourceMismatch,
    UnsupportedCrossStoreValue(MaterializationId),
    InvalidSchedule(String),
    StaleCandidate,
}

impl fmt::Display for AppliedPartitionScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::Partition(error) => error.fmt(f),
            Self::MovementIdentityMismatch => {
                write!(f, "fragment schedule consumes another movement")
            }
            Self::ValueMismatch => {
                write!(f, "fragment schedule value differs from partitioned value")
            }
            Self::SourceMismatch => write!(
                f,
                "fragment schedule source objects do not match partition output"
            ),
            Self::UnsupportedCrossStoreValue(value) => write!(
                f,
                "fragment scheduler would require an undeclared transfer for {value:?}"
            ),
            Self::InvalidSchedule(error) => write!(f, "invalid fragment schedule: {error}"),
            Self::StaleCandidate => write!(f, "fragment schedule candidate is not canonical"),
        }
    }
}
impl std::error::Error for AppliedPartitionScheduleError {}
impl From<RewriteTransactionError> for AppliedPartitionScheduleError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}
impl From<AppliedPartitionTransferError> for AppliedPartitionScheduleError {
    fn from(value: AppliedPartitionTransferError) -> Self {
        Self::Partition(value)
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn apply_partition_transfer_schedule(
    transaction: &RewriteTransaction,
    partition_transaction: &RewriteTransaction,
    partition: &AppliedPartitionTransferCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPartitionScheduleCandidate, AppliedPartitionScheduleError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    audit_applied_partition_transfer_candidate(
        partition,
        partition_transaction,
        partition.placement_transaction(),
        partition.source_placement(),
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if execution_graph_hash(partition.execution()) != execution_graph_hash(source_execution)
        || dataflow_graph_fingerprint(partition.dataflow())
            != dataflow_graph_fingerprint(source_dataflow)
        || materialization_fingerprint(
            partition.materialization(),
            execution_graph_hash(partition.execution()),
        ) != materialization_fingerprint(
            source_materialization,
            execution_graph_hash(source_execution),
        )
    {
        return Err(AppliedPartitionScheduleError::SourceMismatch);
    }
    let RewriteOperation::SchedulePartitionTransfer { value, movement } = transaction.operation()
    else {
        return Err(AppliedPartitionScheduleError::MovementIdentityMismatch);
    };
    if movement != partition.id() {
        return Err(AppliedPartitionScheduleError::MovementIdentityMismatch);
    }
    let container = source_dataflow
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
    let moved_id = container
        .materialization
        .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
    let moved = source_materialization
        .values
        .get(moved_id.0 as usize)
        .filter(|declared| declared.id == moved_id)
        .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
    let producer = moved
        .producer
        .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
    let final_store = partition
        .hierarchy()
        .stores
        .last()
        .ok_or_else(|| {
            AppliedPartitionScheduleError::InvalidSchedule("empty partition path".to_owned())
        })?
        .id;

    let compute_placements = source_execution
        .actions
        .iter()
        .map(|action| {
            let follows_consumer = moved.consumers.iter().any(|consumer| {
                *consumer == action.id
                    || source_execution.transitive_precedence[consumer.0 as usize]
                        [action.id.0 as usize]
            });
            if follows_consumer {
                final_store
            } else {
                StoreId(0)
            }
        })
        .collect::<Vec<_>>();
    for declared in &source_materialization.values {
        let Some(value_producer) = declared.producer else {
            continue;
        };
        for consumer in &declared.consumers {
            if compute_placements[value_producer.0 as usize]
                != compute_placements[consumer.0 as usize]
                && declared.id != moved_id
            {
                return Err(AppliedPartitionScheduleError::UnsupportedCrossStoreValue(
                    declared.id,
                ));
            }
        }
    }

    let producer_completion = earliest_completion(source_execution, producer, None)?;
    let hop_schedule = build_hop_schedule(partition, producer_completion)?;
    let last_hop = hop_schedule
        .iter()
        .map(|hop| hop.completion)
        .max()
        .unwrap_or(producer_completion);
    let compute_schedule = build_compute_schedule(source_execution, moved, last_hop)?;
    let observation_time = compute_schedule.makespan.0.max(last_hop);
    let episodes = build_fragment_episodes(
        source_materialization,
        partition,
        moved_id,
        &compute_placements,
        &compute_schedule,
        &hop_schedule,
        observation_time,
    )?;
    validate_fragment_schedule(
        source_materialization,
        partition,
        moved_id,
        &compute_placements,
        &compute_schedule,
        &hop_schedule,
        &episodes,
        observation_time,
    )?;
    let no_teleportation_paths =
        derive_fragment_paths(partition, moved_id, &hop_schedule, &episodes)?;
    let store_peaks = sweep_fragment_capacity(partition, &episodes, observation_time)?;
    let capacity_feasible = store_peaks
        .iter()
        .all(|peak| peak.peak_bytes <= peak.capacity_bytes);

    let closed_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
        RewriteObligation::RebuildArtifact(RewriteArtifact::Schedule),
        RewriteObligation::RebuildComponent(RebuildComponent::Dependencies),
        RewriteObligation::RebuildComponent(RebuildComponent::Span),
        RewriteObligation::RebuildComponent(RebuildComponent::Overlap),
        RewriteObligation::RebuildComponent(RebuildComponent::Makespan),
    ]);
    let open_obligations = transaction
        .open_obligations()
        .difference(&closed_obligations)
        .copied()
        .collect();
    let mut candidate = AppliedPartitionScheduleCandidate {
        schema: APPLIED_PARTITION_SCHEDULE_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        partition_transaction: partition_transaction.clone(),
        source_partition: partition.clone(),
        compute_placements,
        compute_schedule,
        hop_schedule,
        observation_time,
        episodes,
        no_teleportation_paths,
        store_peaks,
        capacity_feasible,
        execution: source_execution.clone(),
        materialization: source_materialization.clone(),
        dataflow: source_dataflow.clone(),
        closed_obligations,
        open_obligations,
    };
    candidate.id = fingerprint(&candidate);
    Ok(candidate)
}

fn earliest_completion(
    graph: &ExecutionGraph,
    target: ActionId,
    consumer_gate: Option<(&[ActionId], u64)>,
) -> Result<u64, AppliedPartitionScheduleError> {
    Ok(build_starts(graph, consumer_gate)?.1[target.0 as usize])
}

fn build_starts(
    graph: &ExecutionGraph,
    consumer_gate: Option<(&[ActionId], u64)>,
) -> Result<(Vec<u64>, Vec<u64>), AppliedPartitionScheduleError> {
    let mut starts = vec![None; graph.actions.len()];
    let mut completions = vec![None; graph.actions.len()];
    for _ in 0..graph.actions.len() {
        let mut progress = false;
        for action in &graph.actions {
            let index = action.id.0 as usize;
            if starts[index].is_some()
                || graph.predecessors[index]
                    .iter()
                    .any(|p| completions[p.0 as usize].is_none())
            {
                continue;
            }
            let mut start: u64 = graph.predecessors[index]
                .iter()
                .filter_map(|p| completions[p.0 as usize])
                .max()
                .unwrap_or(0);
            if let Some((consumers, gate)) = consumer_gate {
                if consumers.contains(&action.id) {
                    start = start.max(gate);
                }
            }
            let completion = start.checked_add(1).ok_or_else(|| {
                AppliedPartitionScheduleError::InvalidSchedule("abstract time overflow".to_owned())
            })?;
            starts[index] = Some(start);
            completions[index] = Some(completion);
            progress = true;
        }
        if starts.iter().all(Option::is_some) {
            break;
        }
        if !progress {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(
                "cannot topologically schedule execution".to_owned(),
            ));
        }
    }
    Ok((
        starts
            .into_iter()
            .map(|time| time.expect("all actions scheduled"))
            .collect(),
        completions
            .into_iter()
            .map(|time| time.expect("all actions scheduled"))
            .collect(),
    ))
}

fn build_compute_schedule(
    graph: &ExecutionGraph,
    moved: &ritl_materialization::DeclaredMaterializedValue,
    gate: u64,
) -> Result<TimedSchedule, AppliedPartitionScheduleError> {
    let (starts, _) = build_starts(graph, Some((&moved.consumers, gate)))?;
    let starts = starts.into_iter().map(AbstractTime).collect::<Vec<_>>();
    let durations = vec![ActionDuration::new(1).expect("positive"); graph.actions.len()];
    TimedSchedule::from_starts_and_durations(graph, &starts, &durations)
        .map_err(|error| AppliedPartitionScheduleError::InvalidSchedule(error.to_string()))
}

fn build_hop_schedule(
    partition: &AppliedPartitionTransferCandidate,
    producer_completion: u64,
) -> Result<Vec<TimedPartitionHop>, AppliedPartitionScheduleError> {
    let mut timed = Vec::with_capacity(partition.hop_events().len());
    for event in partition.hop_events() {
        let start = producer_completion
            .checked_add(event.partition_index)
            .and_then(|time| time.checked_add(u64::from(event.hop_index)))
            .ok_or_else(|| {
                AppliedPartitionScheduleError::InvalidSchedule("hop time overflow".to_owned())
            })?;
        timed.push(TimedPartitionHop {
            event: event.id,
            start,
            completion: start + 1,
        });
    }
    Ok(timed)
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn build_fragment_episodes(
    materialization: &MaterializationIr,
    partition: &AppliedPartitionTransferCandidate,
    moved: MaterializationId,
    placements: &[StoreId],
    compute: &TimedSchedule,
    hops: &[TimedPartitionHop],
    observation_time: u64,
) -> Result<Vec<FragmentReplicaEpisode>, AppliedPartitionScheduleError> {
    let mut episodes = Vec::new();
    let mut push =
        |subject, store, payload_bytes, reserved_from, valid_from, released_at, origin| {
            let id = u32::try_from(episodes.len()).map_err(|_| {
                AppliedPartitionScheduleError::InvalidSchedule(
                    "too many replica episodes".to_owned(),
                )
            })?;
            episodes.push(FragmentReplicaEpisode {
                id,
                subject,
                store,
                payload_bytes,
                reserved_from,
                valid_from,
                released_at,
                origin,
            });
            Ok::<(), AppliedPartitionScheduleError>(())
        };
    for source in &materialization.sources {
        let value = &materialization.values[source.0 as usize];
        let mut stores = value
            .consumers
            .iter()
            .map(|action| placements[action.0 as usize])
            .collect::<Vec<_>>();
        stores.sort_unstable();
        stores.dedup();
        if stores.is_empty() {
            stores.push(StoreId(0));
        }
        for store in stores {
            let end = whole_end(value, store, placements, compute, observation_time);
            push(
                FragmentResidenceSubject::Whole(*source),
                store,
                value.footprint.0,
                0,
                0,
                end,
                FragmentReplicaOrigin::Initial,
            )?;
        }
    }
    for value in materialization
        .values
        .iter()
        .filter(|value| !value.source && value.id != moved)
    {
        let producer = value
            .producer
            .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
        let start = compute
            .start(producer)
            .ok_or(AppliedPartitionScheduleError::ValueMismatch)?
            .0;
        let completion = compute
            .completion(producer)
            .ok_or(AppliedPartitionScheduleError::ValueMismatch)?
            .0;
        let store = placements[producer.0 as usize];
        let end = whole_end(value, store, placements, compute, observation_time);
        push(
            FragmentResidenceSubject::Whole(value.id),
            store,
            value.footprint.0,
            start,
            completion,
            end,
            FragmentReplicaOrigin::Compute(producer),
        )?;
    }
    let moved_value = &materialization.values[moved.0 as usize];
    let producer = moved_value
        .producer
        .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
    let producer_start = compute
        .start(producer)
        .ok_or(AppliedPartitionScheduleError::ValueMismatch)?
        .0;
    let producer_completion = compute
        .completion(producer)
        .ok_or(AppliedPartitionScheduleError::ValueMismatch)?
        .0;
    for fragment in partition.partitions() {
        let events = partition
            .hop_events()
            .iter()
            .filter(|event| event.partition_index == fragment.index)
            .collect::<Vec<_>>();
        if events.is_empty() {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(
                "fragment has no path hops".to_owned(),
            ));
        }
        let subject = FragmentResidenceSubject::Fragment {
            value: moved,
            partition: fragment.index,
        };
        let first = hops
            .get(events[0].id as usize)
            .filter(|timed| timed.event == events[0].id)
            .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
        push(
            subject,
            StoreId(0),
            fragment.byte_count,
            producer_start,
            producer_completion,
            FragmentResidenceEnd::Finite(first.completion),
            FragmentReplicaOrigin::Compute(producer),
        )?;
        let consumer_end = moved_value
            .consumers
            .iter()
            .filter_map(|action| compute.completion(*action))
            .map(|time| time.0)
            .max()
            .unwrap_or(observation_time);
        for (index, event) in events.iter().enumerate() {
            let timed = hops
                .get(event.id as usize)
                .filter(|timed| timed.event == event.id)
                .ok_or(AppliedPartitionScheduleError::ValueMismatch)?;
            let release = if let Some(next) = events.get(index + 1) {
                hops.get(next.id as usize)
                    .filter(|next_timed| next_timed.event == next.id)
                    .ok_or(AppliedPartitionScheduleError::ValueMismatch)?
                    .completion
            } else {
                consumer_end
            };
            push(
                subject,
                event.destination,
                fragment.byte_count,
                timed.start,
                timed.completion,
                FragmentResidenceEnd::Finite(release),
                FragmentReplicaOrigin::Hop(timed.event),
            )?;
        }
    }
    Ok(episodes)
}

fn whole_end(
    value: &ritl_materialization::DeclaredMaterializedValue,
    store: StoreId,
    placements: &[StoreId],
    compute: &TimedSchedule,
    observation_time: u64,
) -> FragmentResidenceEnd {
    if value.terminal_retained {
        return FragmentResidenceEnd::Retained;
    }
    let end = value
        .consumers
        .iter()
        .filter(|action| placements[action.0 as usize] == store)
        .filter_map(|action| compute.completion(*action))
        .map(|time| time.0)
        .max()
        .unwrap_or(observation_time);
    FragmentResidenceEnd::Finite(end)
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn validate_fragment_schedule(
    materialization: &MaterializationIr,
    partition: &AppliedPartitionTransferCandidate,
    moved: MaterializationId,
    placements: &[StoreId],
    compute: &TimedSchedule,
    hops: &[TimedPartitionHop],
    episodes: &[FragmentReplicaEpisode],
    observation_time: u64,
) -> Result<(), AppliedPartitionScheduleError> {
    for (index, episode) in episodes.iter().enumerate() {
        if episode.id as usize != index
            || episode.payload_bytes == 0
            || episode.reserved_from > episode.valid_from
            || matches!(episode.released_at, FragmentResidenceEnd::Finite(end) if end <= episode.valid_from)
        {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(
                "malformed or non-dense fragment episode".to_owned(),
            ));
        }
    }
    for (index, timed) in hops.iter().enumerate() {
        let event = partition
            .hop_events()
            .get(index)
            .filter(|event| event.id as usize == index && timed.event == event.id)
            .ok_or_else(|| {
                AppliedPartitionScheduleError::InvalidSchedule(
                    "malformed or non-dense timed hop".to_owned(),
                )
            })?;
        if timed.completion != timed.start + 1 {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                "hop {} is not one abstract unit",
                event.id
            )));
        }
        for (other_index, other) in hops.iter().enumerate().skip(index + 1) {
            let other_event = &partition.hop_events()[other_index];
            if event.link == other_event.link
                && timed.start < other.completion
                && other.start < timed.completion
            {
                return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                    "link {:?} overlaps hops {} and {}",
                    event.link, event.id, other_event.id
                )));
            }
        }
    }
    for action in &compute.actions {
        let store = placements[action.action.0 as usize];
        for value in materialization
            .values
            .iter()
            .filter(|value| value.consumers.contains(&action.action))
        {
            if value.id == moved {
                for fragment in partition.partitions() {
                    let subject = FragmentResidenceSubject::Fragment {
                        value: moved,
                        partition: fragment.index,
                    };
                    if !episodes.iter().any(|episode| {
                        episode.subject == subject
                            && episode.store == store
                            && episode.covers(action.start.0, action.completion.0)
                    }) {
                        return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                            "consumer {:?} lacks fragment {} in store{}",
                            action.action, fragment.index, store.0
                        )));
                    }
                }
            } else if !episodes.iter().any(|episode| {
                episode.subject == FragmentResidenceSubject::Whole(value.id)
                    && episode.store == store
                    && episode.covers(action.start.0, action.completion.0)
            }) {
                return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                    "consumer {:?} lacks {:?} in store{}",
                    action.action, value.id, store.0
                )));
            }
        }
    }
    for event in partition.hop_events() {
        let timed = hops
            .get(event.id as usize)
            .filter(|timed| timed.event == event.id)
            .ok_or_else(|| {
                AppliedPartitionScheduleError::InvalidSchedule("non-dense hop schedule".to_owned())
            })?;
        let subject = FragmentResidenceSubject::Fragment {
            value: moved,
            partition: event.partition_index,
        };
        if !episodes.iter().any(|episode| {
            episode.subject == subject
                && episode.store == event.source
                && episode.covers(timed.start, timed.completion)
        }) {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                "hop {} lacks its source fragment",
                event.id
            )));
        }
    }
    for retained in &materialization.retained {
        let value = &materialization.values[retained.0 as usize];
        let store = value
            .producer
            .map_or(StoreId(0), |action| placements[action.0 as usize]);
        if !episodes.iter().any(|episode| {
            episode.subject == FragmentResidenceSubject::Whole(*retained)
                && episode.store == store
                && episode.covers(observation_time, observation_time)
        }) {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                "retained value {retained:?} is unavailable"
            )));
        }
    }
    Ok(())
}

fn derive_fragment_paths(
    partition: &AppliedPartitionTransferCandidate,
    moved: MaterializationId,
    hops: &[TimedPartitionHop],
    episodes: &[FragmentReplicaEpisode],
) -> Result<Vec<FragmentNoTeleportationPath>, AppliedPartitionScheduleError> {
    let mut paths = Vec::new();
    let expected_hops = partition.hierarchy().links.len();
    for fragment in partition.partitions() {
        let events = partition
            .hop_events()
            .iter()
            .filter(|event| event.partition_index == fragment.index)
            .collect::<Vec<_>>();
        if events.len() != expected_hops
            || events.windows(2).any(|pair| {
                pair[0].destination != pair[1].source
                    || hops[pair[0].id as usize].completion > hops[pair[1].id as usize].start
            })
        {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                "broken genealogy for fragment {}",
                fragment.index
            )));
        }
        let subject = FragmentResidenceSubject::Fragment {
            value: moved,
            partition: fragment.index,
        };
        let stores = partition
            .hierarchy()
            .stores
            .iter()
            .map(|store| store.id)
            .collect::<Vec<_>>();
        if stores.iter().any(|store| {
            !episodes
                .iter()
                .any(|episode| episode.subject == subject && episode.store == *store)
        }) {
            return Err(AppliedPartitionScheduleError::InvalidSchedule(format!(
                "fragment {} skips a store",
                fragment.index
            )));
        }
        paths.push(FragmentNoTeleportationPath {
            partition: fragment.index,
            stores,
            hop_events: events.iter().map(|event| event.id).collect(),
        });
    }
    Ok(paths)
}

fn sweep_fragment_capacity(
    partition: &AppliedPartitionTransferCandidate,
    episodes: &[FragmentReplicaEpisode],
    observation_time: u64,
) -> Result<Vec<FragmentStorePeak>, AppliedPartitionScheduleError> {
    let mut times = BTreeSet::from([0, observation_time]);
    for episode in episodes {
        times.insert(episode.reserved_from);
        times.insert(episode.valid_from);
        if let FragmentResidenceEnd::Finite(end) = episode.released_at {
            times.insert(end);
        }
    }
    partition
        .hierarchy()
        .stores
        .iter()
        .map(|store| {
            let loads = times
                .iter()
                .map(|time| {
                    episodes
                        .iter()
                        .filter(|episode| episode.store == store.id && episode.reserved_at(*time))
                        .try_fold(0_u64, |sum, episode| {
                            sum.checked_add(episode.payload_bytes).ok_or_else(|| {
                                AppliedPartitionScheduleError::InvalidSchedule(
                                    "capacity sum overflow".to_owned(),
                                )
                            })
                        })
                        .map(|load| (*time, load))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let peak_bytes = loads.iter().map(|(_, load)| *load).max().unwrap_or(0);
            let peak_times = loads
                .iter()
                .filter(|(_, load)| *load == peak_bytes)
                .map(|(time, _)| *time)
                .collect();
            Ok(FragmentStorePeak {
                store: store.id,
                peak_bytes,
                capacity_bytes: store.usable_capacity.0,
                peak_times,
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn audit_applied_partition_schedule_candidate(
    candidate: &AppliedPartitionScheduleCandidate,
    transaction: &RewriteTransaction,
    partition_transaction: &RewriteTransaction,
    partition: &AppliedPartitionTransferCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), AppliedPartitionScheduleError> {
    let expected = apply_partition_transfer_schedule(
        transaction,
        partition_transaction,
        partition,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != fingerprint(candidate) {
        return Err(AppliedPartitionScheduleError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_partition_schedule_candidate(
    candidate: &AppliedPartitionScheduleCandidate,
) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION TRANSFER SCHEDULE CANDIDATE");
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(
        output,
        "partitions: {}",
        candidate.source_partition.partitions().len()
    );
    let _ = writeln!(output, "timed_hops: {}", candidate.hop_schedule.len());
    let _ = writeln!(output, "replica_episodes: {}", candidate.episodes.len());
    let _ = writeln!(
        output,
        "no_teleportation_paths: {}",
        candidate.no_teleportation_paths.len()
    );
    for peak in &candidate.store_peaks {
        let _ = writeln!(
            output,
            "store{}: peak={} / {} bytes",
            peak.store.0, peak.peak_bytes, peak.capacity_bytes
        );
    }
    let _ = writeln!(output, "capacity_feasible: {}", candidate.capacity_feasible);
    let _ = writeln!(
        output,
        "makespan: {} abstract units",
        candidate.observation_time
    );
    let _ = writeln!(
        output,
        "candidate_status: fragment-locally-legal-machine-open"
    );
    output
}

fn fingerprint(candidate: &AppliedPartitionScheduleCandidate) -> Digest {
    let mut bytes = CanonicalBytes::new(APPLIED_PARTITION_SCHEDULE_SCHEMA);
    bytes.field_digest("transaction", candidate.source_transaction);
    bytes.field_digest("source_partition", candidate.source_partition.id());
    bytes.field_u64("observation", candidate.observation_time);
    bytes.field_bool("capacity_feasible", candidate.capacity_feasible);
    for (index, store) in candidate.compute_placements.iter().enumerate() {
        bytes.field_u64(&format!("compute.{index}.store"), u64::from(store.0));
    }
    for hop in &candidate.hop_schedule {
        bytes.field_u64(&format!("hop.{}.start", hop.event), hop.start);
        bytes.field_u64(&format!("hop.{}.completion", hop.event), hop.completion);
    }
    for episode in &candidate.episodes {
        bytes.field_str(
            &format!("episode.{}.subject", episode.id),
            &format!("{:?}", episode.subject),
        );
        bytes.field_u64(
            &format!("episode.{}.store", episode.id),
            u64::from(episode.store.0),
        );
        bytes.field_u64(
            &format!("episode.{}.payload", episode.id),
            episode.payload_bytes,
        );
        bytes.field_u64(
            &format!("episode.{}.reserved", episode.id),
            episode.reserved_from,
        );
        bytes.field_u64(&format!("episode.{}.valid", episode.id), episode.valid_from);
        bytes.field_str(
            &format!("episode.{}.end", episode.id),
            &format!("{:?}", episode.released_at),
        );
        bytes.field_str(
            &format!("episode.{}.origin", episode.id),
            &format!("{:?}", episode.origin),
        );
    }
    for path in &candidate.no_teleportation_paths {
        bytes.field_str(
            &format!("path.{}", path.partition),
            &format!("{:?}:{:?}", path.stores, path.hop_events),
        );
    }
    for peak in &candidate.store_peaks {
        bytes.field_u64(&format!("peak.{}", peak.store.0), peak.peak_bytes);
    }
    bytes.field_digest("execution", execution_graph_hash(&candidate.execution));
    bytes.field_digest("dataflow", dataflow_graph_fingerprint(&candidate.dataflow));
    for (index, obligation) in candidate.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in candidate.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}
