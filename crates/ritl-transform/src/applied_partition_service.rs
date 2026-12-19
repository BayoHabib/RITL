use std::collections::BTreeSet;
use std::fmt::{self, Write as _};
use std::num::NonZeroU64;

use ritl_analysis::EvidenceSource;
use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::{
    AffineIsolatedLinkModel, Bytes, LinkId, MaterializationId, MaterializationIr, RationalTime,
    StoreId,
};

use crate::{
    audit_applied_partition_schedule_candidate, audit_partition_service_calibration,
    audit_rewrite_transaction, AppliedPartitionScheduleCandidate, AppliedPartitionScheduleError,
    FragmentReplicaOrigin, FragmentResidenceSubject, PartitionServiceCalibration,
    PartitionServiceCalibrationError, RebuildComponent, RewriteArtifact, RewriteObligation,
    RewriteOperation, RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_PARTITION_SERVICE_SCHEMA: &str = "ritl.partition-transfer.service.candidate/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionLinkService {
    pub link: LinkId,
    pub model: AffineIsolatedLinkModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeledPartitionHop {
    pub event: u32,
    pub link: LinkId,
    pub start: RationalTime,
    pub completion: RationalTime,
    pub duration: RationalTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeledComputeInterval {
    pub action: ritl_hir::ActionId,
    pub start: RationalTime,
    pub completion: RationalTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeledResidenceEnd {
    Finite(RationalTime),
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeledFragmentReplicaEpisode {
    pub id: u32,
    pub subject: FragmentResidenceSubject,
    pub store: StoreId,
    pub payload_bytes: u64,
    pub reserved_from: RationalTime,
    pub valid_from: RationalTime,
    pub released_at: ModeledResidenceEnd,
    pub origin: FragmentReplicaOrigin,
}

impl ModeledFragmentReplicaEpisode {
    fn covers(self, start: RationalTime, completion: RationalTime) -> bool {
        self.valid_from <= start
            && match self.released_at {
                ModeledResidenceEnd::Finite(end) => end >= completion,
                ModeledResidenceEnd::Retained => true,
            }
    }

    fn reserved_at(self, time: RationalTime) -> bool {
        self.reserved_from <= time
            && match self.released_at {
                ModeledResidenceEnd::Finite(end) => time < end,
                ModeledResidenceEnd::Retained => true,
            }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeledFragmentStorePeak {
    pub store: StoreId,
    pub peak_bytes: u64,
    pub capacity_bytes: u64,
    pub peak_times: Vec<RationalTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedPartitionServiceCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    schedule_transaction: RewriteTransaction,
    source_schedule: AppliedPartitionScheduleCandidate,
    calibration: Option<Box<PartitionServiceCalibration>>,
    services: Vec<PartitionLinkService>,
    modeled_hops: Vec<ModeledPartitionHop>,
    modeled_compute: Vec<ModeledComputeInterval>,
    modeled_makespan: RationalTime,
    modeled_episodes: Vec<ModeledFragmentReplicaEpisode>,
    modeled_store_peaks: Vec<ModeledFragmentStorePeak>,
    modeled_capacity_feasible: bool,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedPartitionServiceCandidate {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn source_transaction(&self) -> Digest {
        self.source_transaction
    }
    #[must_use]
    pub const fn schedule_transaction(&self) -> &RewriteTransaction {
        &self.schedule_transaction
    }
    #[must_use]
    pub const fn source_schedule(&self) -> &AppliedPartitionScheduleCandidate {
        &self.source_schedule
    }
    #[must_use]
    pub fn calibration(&self) -> Option<&PartitionServiceCalibration> {
        self.calibration.as_deref()
    }
    #[must_use]
    pub fn services(&self) -> &[PartitionLinkService] {
        &self.services
    }
    #[must_use]
    pub fn modeled_hops(&self) -> &[ModeledPartitionHop] {
        &self.modeled_hops
    }
    #[must_use]
    pub fn modeled_compute(&self) -> &[ModeledComputeInterval] {
        &self.modeled_compute
    }
    #[must_use]
    pub const fn modeled_makespan(&self) -> RationalTime {
        self.modeled_makespan
    }
    #[must_use]
    pub fn modeled_episodes(&self) -> &[ModeledFragmentReplicaEpisode] {
        &self.modeled_episodes
    }
    #[must_use]
    pub fn modeled_store_peaks(&self) -> &[ModeledFragmentStorePeak] {
        &self.modeled_store_peaks
    }
    #[must_use]
    pub const fn modeled_capacity_feasible(&self) -> bool {
        self.modeled_capacity_feasible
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
pub enum AppliedPartitionServiceError {
    Transaction(RewriteTransactionError),
    Schedule(AppliedPartitionScheduleError),
    Calibration(PartitionServiceCalibrationError),
    ScheduleIdentityMismatch,
    ValueMismatch,
    SourceMismatch,
    InvalidModel(String),
    StaleCandidate,
}
impl fmt::Display for AppliedPartitionServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::Schedule(error) => error.fmt(f),
            Self::Calibration(error) => error.fmt(f),
            Self::ScheduleIdentityMismatch => {
                write!(f, "service model consumes another fragment schedule")
            }
            Self::ValueMismatch => write!(
                f,
                "service model value differs from scheduled partition value"
            ),
            Self::SourceMismatch => write!(
                f,
                "service-model source objects do not match schedule output"
            ),
            Self::InvalidModel(error) => write!(f, "invalid partition service model: {error}"),
            Self::StaleCandidate => write!(f, "partition service candidate is not canonical"),
        }
    }
}
impl std::error::Error for AppliedPartitionServiceError {}
impl From<RewriteTransactionError> for AppliedPartitionServiceError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}
impl From<AppliedPartitionScheduleError> for AppliedPartitionServiceError {
    fn from(value: AppliedPartitionScheduleError) -> Self {
        Self::Schedule(value)
    }
}
impl From<PartitionServiceCalibrationError> for AppliedPartitionServiceError {
    fn from(value: PartitionServiceCalibrationError) -> Self {
        Self::Calibration(value)
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn apply_partition_service_model(
    transaction: &RewriteTransaction,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPartitionServiceCandidate, AppliedPartitionServiceError> {
    apply_partition_service_model_inner(
        transaction,
        None,
        schedule_transaction,
        schedule,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_calibrated_partition_service_model(
    transaction: &RewriteTransaction,
    calibration: &PartitionServiceCalibration,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPartitionServiceCandidate, AppliedPartitionServiceError> {
    apply_partition_service_model_inner(
        transaction,
        Some(calibration),
        schedule_transaction,
        schedule,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn apply_partition_service_model_inner(
    transaction: &RewriteTransaction,
    calibration: Option<&PartitionServiceCalibration>,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedPartitionServiceCandidate, AppliedPartitionServiceError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    audit_applied_partition_schedule_candidate(
        schedule,
        schedule_transaction,
        schedule.partition_transaction(),
        schedule.source_partition(),
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if execution_graph_hash(schedule.execution()) != execution_graph_hash(source_execution)
        || dataflow_graph_fingerprint(schedule.dataflow())
            != dataflow_graph_fingerprint(source_dataflow)
    {
        return Err(AppliedPartitionServiceError::SourceMismatch);
    }
    let (value, schedule_id, services, calibration) = match transaction.operation() {
        RewriteOperation::ModelPartitionService {
            value,
            schedule: operation_schedule,
            startup_numerator,
            startup_denominator,
            payload_bytes,
            time_units,
            exclusive,
        } => {
            if calibration.is_some() {
                return Err(AppliedPartitionServiceError::ScheduleIdentityMismatch);
            }
            let startup = RationalTime::new(startup_numerator, startup_denominator)
                .map_err(|error| AppliedPartitionServiceError::InvalidModel(error.to_string()))?;
            let payload_bytes = NonZeroU64::new(payload_bytes).ok_or_else(|| {
                AppliedPartitionServiceError::InvalidModel(
                    "zero payload-rate denominator".to_owned(),
                )
            })?;
            let time_units = NonZeroU64::new(time_units).ok_or_else(|| {
                AppliedPartitionServiceError::InvalidModel("zero time-rate numerator".to_owned())
            })?;
            let services = schedule
                .source_partition()
                .hierarchy()
                .links
                .iter()
                .map(|link| PartitionLinkService {
                    link: link.id,
                    model: AffineIsolatedLinkModel {
                        startup,
                        payload_bytes,
                        time_units,
                        exclusive,
                        evidence_source: EvidenceSource::Assumption,
                    },
                })
                .collect::<Vec<_>>();
            (value, operation_schedule, services, None)
        }
        RewriteOperation::ModelCalibratedPartitionService {
            value,
            schedule: operation_schedule,
            calibration: calibration_id,
        } => {
            let calibration =
                calibration.ok_or(AppliedPartitionServiceError::ScheduleIdentityMismatch)?;
            audit_partition_service_calibration(calibration)?;
            if calibration.id() != calibration_id {
                return Err(AppliedPartitionServiceError::ScheduleIdentityMismatch);
            }
            let links = &schedule.source_partition().hierarchy().links;
            if calibration.services().len() != links.len()
                || calibration
                    .services()
                    .iter()
                    .zip(links)
                    .any(|(service, link)| service.link != link.id)
            {
                return Err(AppliedPartitionServiceError::InvalidModel(
                    "calibration link set differs from the scheduled hierarchy".to_owned(),
                ));
            }
            let services = calibration
                .services()
                .iter()
                .map(|service| PartitionLinkService {
                    link: service.link,
                    model: service.model.clone(),
                })
                .collect::<Vec<_>>();
            (
                value,
                operation_schedule,
                services,
                Some(Box::new(calibration.clone())),
            )
        }
        _ => return Err(AppliedPartitionServiceError::ScheduleIdentityMismatch),
    };
    if schedule_id != schedule.id() {
        return Err(AppliedPartitionServiceError::ScheduleIdentityMismatch);
    }
    if value
        != schedule
            .source_partition()
            .source_placement()
            .placement()
            .container
    {
        return Err(AppliedPartitionServiceError::ValueMismatch);
    }
    let moved_id = source_dataflow.containers[value.0 as usize]
        .materialization
        .ok_or(AppliedPartitionServiceError::ValueMismatch)?;
    let moved = &source_materialization.values[moved_id.0 as usize];
    let producer = moved
        .producer
        .ok_or(AppliedPartitionServiceError::ValueMismatch)?;
    let producer_completion = RationalTime::from(
        schedule
            .compute_schedule()
            .completion(producer)
            .ok_or(AppliedPartitionServiceError::ValueMismatch)?,
    );
    let modeled_hops = build_modeled_hops(schedule, &services, producer_completion)?;
    validate_modeled_hops(schedule, &services, &modeled_hops)?;
    let final_link = services
        .last()
        .ok_or_else(|| AppliedPartitionServiceError::InvalidModel("empty link path".to_owned()))?
        .link;
    let gate = modeled_hops
        .iter()
        .filter(|hop| hop.link == final_link)
        .map(|hop| hop.completion)
        .max()
        .unwrap_or(producer_completion);
    let modeled_compute = build_modeled_compute(source_execution, moved, gate)?;
    let modeled_makespan = modeled_compute
        .iter()
        .map(|action| action.completion)
        .chain(modeled_hops.iter().map(|hop| hop.completion))
        .max()
        .unwrap_or_else(|| RationalTime::from_units(0));
    let modeled_episodes = build_modeled_episodes(
        source_materialization,
        schedule,
        moved_id,
        &modeled_hops,
        &modeled_compute,
        modeled_makespan,
    )?;
    validate_modeled_residence(
        source_materialization,
        schedule,
        moved_id,
        &modeled_hops,
        &modeled_compute,
        &modeled_episodes,
        modeled_makespan,
    )?;
    let modeled_store_peaks = sweep_modeled_capacity(
        schedule.source_partition().hierarchy(),
        &modeled_episodes,
        modeled_makespan,
    )?;
    let modeled_capacity_feasible = modeled_store_peaks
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
    let mut candidate = AppliedPartitionServiceCandidate {
        schema: APPLIED_PARTITION_SERVICE_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        schedule_transaction: schedule_transaction.clone(),
        source_schedule: schedule.clone(),
        calibration,
        services,
        modeled_hops,
        modeled_compute,
        modeled_makespan,
        modeled_episodes,
        modeled_store_peaks,
        modeled_capacity_feasible,
        execution: source_execution.clone(),
        materialization: source_materialization.clone(),
        dataflow: source_dataflow.clone(),
        closed_obligations,
        open_obligations,
    };
    candidate.id = fingerprint(&candidate);
    Ok(candidate)
}

fn build_modeled_hops(
    schedule: &AppliedPartitionScheduleCandidate,
    services: &[PartitionLinkService],
    producer_completion: RationalTime,
) -> Result<Vec<ModeledPartitionHop>, AppliedPartitionServiceError> {
    let mut previous = vec![producer_completion; services.len()];
    let mut modeled = Vec::with_capacity(schedule.source_partition().hop_events().len());
    for fragment in schedule.source_partition().partitions() {
        let mut preceding = producer_completion;
        for event in schedule
            .source_partition()
            .hop_events()
            .iter()
            .filter(|event| event.partition_index == fragment.index)
        {
            let service = services
                .get(event.link.0 as usize)
                .filter(|service| service.link == event.link)
                .ok_or_else(|| {
                    AppliedPartitionServiceError::InvalidModel("missing link service".to_owned())
                })?;
            let start = preceding.max(previous[event.link.0 as usize]);
            let duration = service
                .model
                .duration(Bytes(event.payload_bytes))
                .map_err(|error| AppliedPartitionServiceError::InvalidModel(error.to_string()))?;
            let completion = start
                .checked_add(duration)
                .map_err(|error| AppliedPartitionServiceError::InvalidModel(error.to_string()))?;
            modeled.push(ModeledPartitionHop {
                event: event.id,
                link: event.link,
                start,
                completion,
                duration,
            });
            previous[event.link.0 as usize] = completion;
            preceding = completion;
        }
    }
    modeled.sort_unstable_by_key(|hop| hop.event);
    Ok(modeled)
}

fn validate_modeled_hops(
    schedule: &AppliedPartitionScheduleCandidate,
    services: &[PartitionLinkService],
    modeled: &[ModeledPartitionHop],
) -> Result<(), AppliedPartitionServiceError> {
    for (index, hop) in modeled.iter().enumerate() {
        let event = schedule
            .source_partition()
            .hop_events()
            .get(index)
            .filter(|event| {
                event.id as usize == index && hop.event == event.id && hop.link == event.link
            })
            .ok_or_else(|| {
                AppliedPartitionServiceError::InvalidModel("non-dense modeled hops".to_owned())
            })?;
        let service = &services[event.link.0 as usize];
        let expected_duration = service
            .model
            .duration(Bytes(event.payload_bytes))
            .map_err(|error| AppliedPartitionServiceError::InvalidModel(error.to_string()))?;
        let expected_completion = hop
            .start
            .checked_add(expected_duration)
            .map_err(|error| AppliedPartitionServiceError::InvalidModel(error.to_string()))?;
        if hop.duration != expected_duration || hop.completion != expected_completion {
            return Err(AppliedPartitionServiceError::InvalidModel(format!(
                "duration mismatch for hop {}",
                event.id
            )));
        }
        if event.hop_index > 0 {
            let prior = &modeled[index - 1];
            if prior.completion > hop.start {
                return Err(AppliedPartitionServiceError::InvalidModel(format!(
                    "fragment {} violates store-and-forward precedence",
                    event.partition_index
                )));
            }
        }
        if service.model.exclusive {
            for other in modeled
                .iter()
                .skip(index + 1)
                .filter(|other| other.link == hop.link)
            {
                if hop.start < other.completion && other.start < hop.completion {
                    return Err(AppliedPartitionServiceError::InvalidModel(format!(
                        "exclusive link {:?} overlaps hops {} and {}",
                        hop.link, hop.event, other.event
                    )));
                }
            }
        }
    }
    Ok(())
}

fn build_modeled_compute(
    graph: &ExecutionGraph,
    moved: &ritl_materialization::DeclaredMaterializedValue,
    gate: RationalTime,
) -> Result<Vec<ModeledComputeInterval>, AppliedPartitionServiceError> {
    let mut intervals = vec![None; graph.actions.len()];
    for _ in 0..graph.actions.len() {
        let mut progress = false;
        for action in &graph.actions {
            let index = action.id.0 as usize;
            if intervals[index].is_some()
                || graph.predecessors[index]
                    .iter()
                    .any(|p| intervals[p.0 as usize].is_none())
            {
                continue;
            }
            let mut start = graph.predecessors[index]
                .iter()
                .filter_map(|p| {
                    intervals[p.0 as usize].map(|timed: ModeledComputeInterval| timed.completion)
                })
                .max()
                .unwrap_or_else(|| RationalTime::from_units(0));
            if moved.consumers.contains(&action.id) {
                start = start.max(gate);
            }
            let completion = start
                .checked_add(RationalTime::from_units(1))
                .map_err(|error| AppliedPartitionServiceError::InvalidModel(error.to_string()))?;
            intervals[index] = Some(ModeledComputeInterval {
                action: action.id,
                start,
                completion,
            });
            progress = true;
        }
        if intervals.iter().all(Option::is_some) {
            break;
        }
        if !progress {
            return Err(AppliedPartitionServiceError::InvalidModel(
                "cannot schedule modeled compute".to_owned(),
            ));
        }
    }
    Ok(intervals
        .into_iter()
        .map(|timed| timed.expect("all actions modeled"))
        .collect())
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn build_modeled_episodes(
    materialization: &MaterializationIr,
    schedule: &AppliedPartitionScheduleCandidate,
    moved: MaterializationId,
    hops: &[ModeledPartitionHop],
    compute: &[ModeledComputeInterval],
    observation_time: RationalTime,
) -> Result<Vec<ModeledFragmentReplicaEpisode>, AppliedPartitionServiceError> {
    let placements = schedule.compute_placements();
    let mut episodes = Vec::new();
    let mut push =
        |subject, store, payload_bytes, reserved_from, valid_from, released_at, origin| {
            let id = u32::try_from(episodes.len()).map_err(|_| {
                AppliedPartitionServiceError::InvalidModel(
                    "too many modeled residence episodes".to_owned(),
                )
            })?;
            episodes.push(ModeledFragmentReplicaEpisode {
                id,
                subject,
                store,
                payload_bytes,
                reserved_from,
                valid_from,
                released_at,
                origin,
            });
            Ok::<(), AppliedPartitionServiceError>(())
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
            push(
                FragmentResidenceSubject::Whole(*source),
                store,
                value.footprint.0,
                RationalTime::from_units(0),
                RationalTime::from_units(0),
                modeled_whole_end(value, store, placements, compute, observation_time),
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
            .ok_or(AppliedPartitionServiceError::ValueMismatch)?;
        let timed = modeled_compute_interval(compute, producer)?;
        let store = placements[producer.0 as usize];
        push(
            FragmentResidenceSubject::Whole(value.id),
            store,
            value.footprint.0,
            timed.start,
            timed.completion,
            modeled_whole_end(value, store, placements, compute, observation_time),
            FragmentReplicaOrigin::Compute(producer),
        )?;
    }
    let moved_value = &materialization.values[moved.0 as usize];
    let producer = moved_value
        .producer
        .ok_or(AppliedPartitionServiceError::ValueMismatch)?;
    let producer_timed = modeled_compute_interval(compute, producer)?;
    let consumer_end = moved_value
        .consumers
        .iter()
        .map(|action| modeled_compute_interval(compute, *action).map(|timed| timed.completion))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .max()
        .unwrap_or(observation_time);
    for fragment in schedule.source_partition().partitions() {
        let events = schedule
            .source_partition()
            .hop_events()
            .iter()
            .filter(|event| event.partition_index == fragment.index)
            .collect::<Vec<_>>();
        if events.is_empty() {
            return Err(AppliedPartitionServiceError::InvalidModel(
                "modeled fragment has no path hops".to_owned(),
            ));
        }
        let subject = FragmentResidenceSubject::Fragment {
            value: moved,
            partition: fragment.index,
        };
        let first = hops
            .get(events[0].id as usize)
            .filter(|hop| hop.event == events[0].id)
            .ok_or_else(|| {
                AppliedPartitionServiceError::InvalidModel(
                    "missing first modeled fragment hop".to_owned(),
                )
            })?;
        push(
            subject,
            StoreId(0),
            fragment.byte_count,
            producer_timed.start,
            producer_timed.completion,
            ModeledResidenceEnd::Finite(first.completion),
            FragmentReplicaOrigin::Compute(producer),
        )?;
        for (index, event) in events.iter().enumerate() {
            let timed = hops
                .get(event.id as usize)
                .filter(|hop| hop.event == event.id)
                .ok_or_else(|| {
                    AppliedPartitionServiceError::InvalidModel(
                        "missing modeled fragment hop".to_owned(),
                    )
                })?;
            let release = if let Some(next) = events.get(index + 1) {
                hops.get(next.id as usize)
                    .filter(|hop| hop.event == next.id)
                    .ok_or_else(|| {
                        AppliedPartitionServiceError::InvalidModel(
                            "missing next modeled fragment hop".to_owned(),
                        )
                    })?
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
                ModeledResidenceEnd::Finite(release),
                FragmentReplicaOrigin::Hop(timed.event),
            )?;
        }
    }
    Ok(episodes)
}

fn modeled_compute_interval(
    compute: &[ModeledComputeInterval],
    action: ritl_hir::ActionId,
) -> Result<ModeledComputeInterval, AppliedPartitionServiceError> {
    compute
        .get(action.0 as usize)
        .filter(|timed| timed.action == action)
        .copied()
        .ok_or_else(|| {
            AppliedPartitionServiceError::InvalidModel(
                "missing dense modeled compute interval".to_owned(),
            )
        })
}

fn modeled_whole_end(
    value: &ritl_materialization::DeclaredMaterializedValue,
    store: StoreId,
    placements: &[StoreId],
    compute: &[ModeledComputeInterval],
    observation_time: RationalTime,
) -> ModeledResidenceEnd {
    if value.terminal_retained {
        return ModeledResidenceEnd::Retained;
    }
    let end = value
        .consumers
        .iter()
        .filter(|action| placements[action.0 as usize] == store)
        .filter_map(|action| modeled_compute_interval(compute, *action).ok())
        .map(|timed| timed.completion)
        .max()
        .unwrap_or(observation_time);
    ModeledResidenceEnd::Finite(end)
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn validate_modeled_residence(
    materialization: &MaterializationIr,
    schedule: &AppliedPartitionScheduleCandidate,
    moved: MaterializationId,
    hops: &[ModeledPartitionHop],
    compute: &[ModeledComputeInterval],
    episodes: &[ModeledFragmentReplicaEpisode],
    observation_time: RationalTime,
) -> Result<(), AppliedPartitionServiceError> {
    let placements = schedule.compute_placements();
    for (index, episode) in episodes.iter().enumerate() {
        if episode.id as usize != index
            || episode.payload_bytes == 0
            || episode.reserved_from > episode.valid_from
            || matches!(episode.released_at, ModeledResidenceEnd::Finite(end) if end <= episode.valid_from)
        {
            return Err(AppliedPartitionServiceError::InvalidModel(
                "malformed or non-dense modeled residence episode".to_owned(),
            ));
        }
    }
    for event in schedule.source_partition().hop_events() {
        let timed = hops
            .get(event.id as usize)
            .filter(|timed| timed.event == event.id && timed.link == event.link)
            .ok_or_else(|| {
                AppliedPartitionServiceError::InvalidModel(
                    "non-dense modeled hop residence".to_owned(),
                )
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
            return Err(AppliedPartitionServiceError::InvalidModel(format!(
                "modeled hop {} lacks a source fragment",
                event.id
            )));
        }
    }
    for timed in compute {
        let store = placements[timed.action.0 as usize];
        for value in materialization
            .values
            .iter()
            .filter(|value| value.consumers.contains(&timed.action))
        {
            if value.id == moved {
                for fragment in schedule.source_partition().partitions() {
                    let subject = FragmentResidenceSubject::Fragment {
                        value: moved,
                        partition: fragment.index,
                    };
                    if !episodes.iter().any(|episode| {
                        episode.subject == subject
                            && episode.store == store
                            && episode.covers(timed.start, timed.completion)
                    }) {
                        return Err(AppliedPartitionServiceError::InvalidModel(format!(
                            "modeled consumer {:?} lacks fragment {} in store{}",
                            timed.action, fragment.index, store.0
                        )));
                    }
                }
            } else if !episodes.iter().any(|episode| {
                episode.subject == FragmentResidenceSubject::Whole(value.id)
                    && episode.store == store
                    && episode.covers(timed.start, timed.completion)
            }) {
                return Err(AppliedPartitionServiceError::InvalidModel(format!(
                    "modeled consumer {:?} lacks {:?} in store{}",
                    timed.action, value.id, store.0
                )));
            }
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
            return Err(AppliedPartitionServiceError::InvalidModel(format!(
                "modeled retained value {retained:?} is unavailable"
            )));
        }
    }
    Ok(())
}

fn sweep_modeled_capacity(
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    episodes: &[ModeledFragmentReplicaEpisode],
    observation_time: RationalTime,
) -> Result<Vec<ModeledFragmentStorePeak>, AppliedPartitionServiceError> {
    let mut times = BTreeSet::from([RationalTime::from_units(0), observation_time]);
    for episode in episodes {
        times.insert(episode.reserved_from);
        times.insert(episode.valid_from);
        if let ModeledResidenceEnd::Finite(end) = episode.released_at {
            times.insert(end);
        }
    }
    hierarchy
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
                                AppliedPartitionServiceError::InvalidModel(
                                    "modeled capacity sum overflow".to_owned(),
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
            Ok(ModeledFragmentStorePeak {
                store: store.id,
                peak_bytes,
                capacity_bytes: store.usable_capacity.0,
                peak_times,
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn audit_applied_partition_service_candidate(
    candidate: &AppliedPartitionServiceCandidate,
    transaction: &RewriteTransaction,
    schedule_transaction: &RewriteTransaction,
    schedule: &AppliedPartitionScheduleCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), AppliedPartitionServiceError> {
    let expected = if let Some(calibration) = candidate.calibration() {
        apply_calibrated_partition_service_model(
            transaction,
            calibration,
            schedule_transaction,
            schedule,
            source_execution,
            source_materialization,
            source_dataflow,
            target,
        )?
    } else {
        apply_partition_service_model(
            transaction,
            schedule_transaction,
            schedule,
            source_execution,
            source_materialization,
            source_dataflow,
            target,
        )?
    };
    if *candidate != expected || candidate.id != fingerprint(candidate) {
        return Err(AppliedPartitionServiceError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_partition_service_candidate(
    candidate: &AppliedPartitionServiceCandidate,
) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION SERVICE MODEL CANDIDATE");
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    for service in &candidate.services {
        let _ = writeln!(
            output,
            "link{}: startup={} + payload*{}/{}, exclusive={}",
            service.link.0,
            service.model.startup,
            service.model.time_units,
            service.model.payload_bytes,
            service.model.exclusive
        );
    }
    let _ = writeln!(output, "modeled_hops: {}", candidate.modeled_hops.len());
    let _ = writeln!(
        output,
        "modeled_episodes: {}",
        candidate.modeled_episodes.len()
    );
    let _ = writeln!(output, "modeled_makespan: {}", candidate.modeled_makespan);
    for peak in &candidate.modeled_store_peaks {
        let _ = writeln!(
            output,
            "store{} modeled_peak: {}/{} bytes at {:?}",
            peak.store.0, peak.peak_bytes, peak.capacity_bytes, peak.peak_times
        );
    }
    let _ = writeln!(
        output,
        "modeled_capacity_feasible: {}",
        candidate.modeled_capacity_feasible
    );
    let evidence = if candidate.calibration.is_some() {
        "calibration"
    } else {
        "assumption"
    };
    let _ = writeln!(output, "evidence_source: {evidence}");
    if let Some(calibration) = &candidate.calibration {
        let _ = writeln!(output, "calibration: {}", calibration.id());
        let _ = writeln!(
            output,
            "evidence_commitment: {}",
            calibration.evidence_commitment()
        );
    }
    let _ = writeln!(output, "candidate_status: affine-modeled-not-measured");
    output
}

fn fingerprint(candidate: &AppliedPartitionServiceCandidate) -> Digest {
    let mut bytes = CanonicalBytes::new(APPLIED_PARTITION_SERVICE_SCHEMA);
    bytes.field_digest("transaction", candidate.source_transaction);
    bytes.field_digest("source_schedule", candidate.source_schedule.id());
    if let Some(calibration) = &candidate.calibration {
        bytes.field_digest("calibration", calibration.id());
    }
    for service in &candidate.services {
        bytes.field_u64(
            &format!("service.{}.startup.n", service.link.0),
            service.model.startup.numerator(),
        );
        bytes.field_u64(
            &format!("service.{}.startup.d", service.link.0),
            service.model.startup.denominator(),
        );
        bytes.field_u64(
            &format!("service.{}.payload", service.link.0),
            service.model.payload_bytes.get(),
        );
        bytes.field_u64(
            &format!("service.{}.time", service.link.0),
            service.model.time_units.get(),
        );
        bytes.field_bool(
            &format!("service.{}.exclusive", service.link.0),
            service.model.exclusive,
        );
        bytes.field_str(
            &format!("service.{}.evidence", service.link.0),
            &format!("{:?}", service.model.evidence_source),
        );
    }
    for hop in &candidate.modeled_hops {
        bytes.field_str(&format!("hop.{}.start", hop.event), &hop.start.to_string());
        bytes.field_str(
            &format!("hop.{}.completion", hop.event),
            &hop.completion.to_string(),
        );
        bytes.field_str(
            &format!("hop.{}.duration", hop.event),
            &hop.duration.to_string(),
        );
    }
    for action in &candidate.modeled_compute {
        bytes.field_str(
            &format!("compute.{}.start", action.action.0),
            &action.start.to_string(),
        );
        bytes.field_str(
            &format!("compute.{}.completion", action.action.0),
            &action.completion.to_string(),
        );
    }
    for episode in &candidate.modeled_episodes {
        bytes.field_str(&format!("episode.{}", episode.id), &format!("{episode:?}"));
    }
    for peak in &candidate.modeled_store_peaks {
        bytes.field_u64(&format!("peak.{}.bytes", peak.store.0), peak.peak_bytes);
        bytes.field_u64(
            &format!("peak.{}.capacity", peak.store.0),
            peak.capacity_bytes,
        );
        for (index, time) in peak.peak_times.iter().enumerate() {
            bytes.field_str(
                &format!("peak.{}.time.{index}", peak.store.0),
                &time.to_string(),
            );
        }
    }
    bytes.field_bool(
        "modeled_capacity_feasible",
        candidate.modeled_capacity_feasible,
    );
    bytes.field_str("makespan", &candidate.modeled_makespan.to_string());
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

#[cfg(test)]
mod rational_residence_tests {
    use super::*;
    use ritl_materialization::{FiniteMemoryHierarchy, Store};

    #[test]
    fn rational_sweep_detects_slow_downstream_accumulation() {
        let hierarchy = FiniteMemoryHierarchy::new(
            vec![
                Store {
                    id: StoreId(0),
                    name: "source".to_owned(),
                    usable_capacity: Bytes(128),
                },
                Store {
                    id: StoreId(1),
                    name: "relay".to_owned(),
                    usable_capacity: Bytes(36),
                },
                Store {
                    id: StoreId(2),
                    name: "destination".to_owned(),
                    usable_capacity: Bytes(128),
                },
            ],
            Vec::new(),
        )
        .unwrap();
        let episodes = (0_u32..4)
            .map(|index| ModeledFragmentReplicaEpisode {
                id: index,
                subject: FragmentResidenceSubject::Fragment {
                    value: MaterializationId(0),
                    partition: u64::from(index),
                },
                store: StoreId(1),
                payload_bytes: 12,
                reserved_from: RationalTime::from_units(u64::from(index) + 2),
                valid_from: RationalTime::from_units(u64::from(index) + 3),
                released_at: ModeledResidenceEnd::Finite(RationalTime::from_units(
                    u64::from(index) * 4 + 7,
                )),
                origin: FragmentReplicaOrigin::Hop(index * 2),
            })
            .collect::<Vec<_>>();
        let peaks =
            sweep_modeled_capacity(&hierarchy, &episodes, RationalTime::from_units(20)).unwrap();
        assert_eq!(peaks[1].peak_bytes, 48);
        assert_eq!(peaks[1].capacity_bytes, 36);
        assert!(peaks[1].peak_times.contains(&RationalTime::from_units(5)));
    }
}
