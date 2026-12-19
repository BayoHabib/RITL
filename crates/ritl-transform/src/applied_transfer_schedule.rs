use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_analysis::ActionDuration;
use ritl_dataflow::{dataflow_graph_fingerprint, DataflowGraph};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::ActionId;
use ritl_materialization::{
    hierarchy_plan_fingerprint, materialization_fingerprint, validate_residence_plan, AbstractTime,
    AugmentedActionId, AugmentedPrecedenceEdge, AugmentedTimedSchedule, InitialReplicaPlacement,
    LocallyLegalResidencePlan, MaterializationId, MaterializationIr, ObservationPlacement,
    PlacedAugmentedExecution, RationalTime, ReplicaEpisode, ReplicaEpisodeId, ReplicaOrigin,
    ReplicaResidenceEnd, StoreId, TimedSchedule, TimedTransfer, TransferId,
};

use crate::{
    audit_applied_transfer_candidate, audit_rewrite_transaction, AppliedTransferCandidate,
    AppliedTransferError, RebuildComponent, RewriteArtifact, RewriteObligation, RewriteOperation,
    RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_TRANSFER_SCHEDULE_SCHEMA: &str = "ritl.transfer.schedule.candidate/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedTransferScheduleCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    transfer_transaction: RewriteTransaction,
    source_transfer: AppliedTransferCandidate,
    placed: PlacedAugmentedExecution,
    schedule: AugmentedTimedSchedule,
    residence: LocallyLegalResidencePlan,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedTransferScheduleCandidate {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub const fn source_transaction(&self) -> Digest {
        self.source_transaction
    }
    #[must_use]
    pub const fn source_transfer(&self) -> &AppliedTransferCandidate {
        &self.source_transfer
    }
    #[must_use]
    pub const fn transfer_transaction(&self) -> &RewriteTransaction {
        &self.transfer_transaction
    }
    #[must_use]
    pub const fn placed(&self) -> &PlacedAugmentedExecution {
        &self.placed
    }
    #[must_use]
    pub const fn schedule(&self) -> &AugmentedTimedSchedule {
        &self.schedule
    }
    #[must_use]
    pub const fn residence(&self) -> &LocallyLegalResidencePlan {
        &self.residence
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
pub enum AppliedTransferScheduleError {
    Transaction(RewriteTransactionError),
    Transfer(AppliedTransferError),
    MovementIdentityMismatch,
    ValueMismatch,
    SourceMismatch,
    UnsupportedCrossStoreValue(MaterializationId),
    InvalidSchedule(String),
    StaleCandidate,
}

impl fmt::Display for AppliedTransferScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::Transfer(error) => error.fmt(f),
            Self::MovementIdentityMismatch => write!(f, "schedule consumes another movement"),
            Self::ValueMismatch => write!(f, "scheduled value differs from transferred value"),
            Self::SourceMismatch => {
                write!(f, "schedule source objects do not match transfer output")
            }
            Self::UnsupportedCrossStoreValue(value) => write!(
                f,
                "initial scheduler would require an undeclared transfer for {value:?}"
            ),
            Self::InvalidSchedule(error) => {
                write!(f, "invalid augmented transfer schedule: {error}")
            }
            Self::StaleCandidate => write!(f, "transfer schedule candidate is not canonical"),
        }
    }
}

impl std::error::Error for AppliedTransferScheduleError {}
impl From<RewriteTransactionError> for AppliedTransferScheduleError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}
impl From<AppliedTransferError> for AppliedTransferScheduleError {
    fn from(value: AppliedTransferError) -> Self {
        Self::Transfer(value)
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn apply_transfer_schedule(
    transaction: &RewriteTransaction,
    transfer_transaction: &RewriteTransaction,
    transfer: &AppliedTransferCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<AppliedTransferScheduleCandidate, AppliedTransferScheduleError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    audit_applied_transfer_candidate(
        transfer,
        transfer_transaction,
        transfer.placement_transaction(),
        transfer.source_placement(),
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if execution_graph_hash(transfer.execution()) != execution_graph_hash(source_execution)
        || dataflow_graph_fingerprint(transfer.dataflow())
            != dataflow_graph_fingerprint(source_dataflow)
        || materialization_fingerprint(
            transfer.materialization(),
            execution_graph_hash(transfer.execution()),
        ) != materialization_fingerprint(
            source_materialization,
            execution_graph_hash(source_execution),
        )
    {
        return Err(AppliedTransferScheduleError::SourceMismatch);
    }
    let RewriteOperation::ScheduleTransfer { value, movement } = transaction.operation() else {
        return Err(AppliedTransferScheduleError::MovementIdentityMismatch);
    };
    if movement != transfer.id() {
        return Err(AppliedTransferScheduleError::MovementIdentityMismatch);
    }
    let container = source_dataflow
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
    if container.materialization != Some(transfer.transfer().value) {
        return Err(AppliedTransferScheduleError::ValueMismatch);
    }
    let moved = source_materialization
        .values
        .get(transfer.transfer().value.0 as usize)
        .filter(|candidate| candidate.id == transfer.transfer().value)
        .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
    let producer = moved
        .producer
        .ok_or(AppliedTransferScheduleError::ValueMismatch)?;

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
                StoreId(1)
            } else {
                StoreId(0)
            }
        })
        .collect::<Vec<_>>();
    for declared in &source_materialization.values {
        let Some(value_producer) = declared.producer else {
            continue;
        };
        let producer_store = compute_placements[value_producer.0 as usize];
        for consumer in &declared.consumers {
            if compute_placements[consumer.0 as usize] != producer_store && declared.id != moved.id
            {
                return Err(AppliedTransferScheduleError::UnsupportedCrossStoreValue(
                    declared.id,
                ));
            }
        }
    }

    let initial_replicas = source_materialization
        .sources
        .iter()
        .map(|value| {
            let declared = &source_materialization.values[value.0 as usize];
            let mut stores = declared
                .consumers
                .iter()
                .map(|action| compute_placements[action.0 as usize])
                .collect::<Vec<_>>();
            stores.sort_unstable();
            stores.dedup();
            if stores.is_empty() {
                stores.push(StoreId(0));
            }
            InitialReplicaPlacement {
                value: *value,
                stores,
            }
        })
        .collect::<Vec<_>>();
    let observations = source_materialization
        .retained
        .iter()
        .map(|value| {
            let declared = &source_materialization.values[value.0 as usize];
            let store = declared.producer.map_or_else(
                || {
                    initial_replicas
                        .iter()
                        .find(|placement| placement.value == *value)
                        .and_then(|placement| placement.stores.first().copied())
                        .unwrap_or(StoreId(0))
                },
                |action| compute_placements[action.0 as usize],
            );
            ObservationPlacement {
                value: *value,
                store,
            }
        })
        .collect::<Vec<_>>();
    let mut extra_precedence = vec![AugmentedPrecedenceEdge {
        before: AugmentedActionId::Compute(producer),
        after: AugmentedActionId::Transfer(TransferId(0)),
    }];
    extra_precedence.extend(
        moved
            .consumers
            .iter()
            .map(|consumer| AugmentedPrecedenceEdge {
                before: AugmentedActionId::Transfer(TransferId(0)),
                after: AugmentedActionId::Compute(*consumer),
            }),
    );
    let placed = PlacedAugmentedExecution::new(
        format!("{}-scheduled", transfer.execution().name),
        source_execution,
        source_materialization,
        transfer.hierarchy().clone(),
        compute_placements,
        vec![transfer.transfer().clone()],
        extra_precedence,
        initial_replicas,
        observations,
    )
    .map_err(|error| AppliedTransferScheduleError::InvalidSchedule(error.to_string()))?;

    let (compute, timed_transfer) = build_schedule(source_execution, moved, producer)?;
    let observation_units = compute
        .makespan
        .0
        .max(timed_transfer.completion.numerator());
    let schedule = AugmentedTimedSchedule::new(
        &placed,
        compute,
        vec![timed_transfer],
        RationalTime::from_units(observation_units),
    )
    .map_err(|error| AppliedTransferScheduleError::InvalidSchedule(error.to_string()))?;
    let episodes = build_episodes(source_materialization, &placed, &schedule)?;
    let residence = validate_residence_plan(
        source_materialization,
        source_execution,
        &placed,
        &schedule,
        &episodes,
    )
    .map_err(|error| AppliedTransferScheduleError::InvalidSchedule(error.to_string()))?;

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
    let mut candidate = AppliedTransferScheduleCandidate {
        schema: APPLIED_TRANSFER_SCHEDULE_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        transfer_transaction: transfer_transaction.clone(),
        source_transfer: transfer.clone(),
        placed,
        schedule,
        residence,
        execution: source_execution.clone(),
        materialization: source_materialization.clone(),
        dataflow: source_dataflow.clone(),
        closed_obligations,
        open_obligations,
    };
    candidate.id = fingerprint(&candidate);
    Ok(candidate)
}

fn build_schedule(
    graph: &ExecutionGraph,
    moved: &ritl_materialization::DeclaredMaterializedValue,
    producer: ActionId,
) -> Result<(TimedSchedule, TimedTransfer), AppliedTransferScheduleError> {
    let mut starts = vec![None; graph.actions.len()];
    let mut completions = vec![None; graph.actions.len()];
    let mut transfer_interval = None;
    for _ in 0..graph.actions.len() {
        let mut progress = false;
        for action in &graph.actions {
            let index = action.id.0 as usize;
            if starts[index].is_some()
                || graph.predecessors[index]
                    .iter()
                    .any(|predecessor| completions[predecessor.0 as usize].is_none())
            {
                continue;
            }
            let mut start: u64 = graph.predecessors[index]
                .iter()
                .filter_map(|predecessor| completions[predecessor.0 as usize])
                .max()
                .unwrap_or(0);
            if moved.consumers.contains(&action.id) {
                let (_, transfer_completion) = transfer_interval.ok_or_else(|| {
                    AppliedTransferScheduleError::InvalidSchedule(
                        "consumer became ready before transfer producer".to_owned(),
                    )
                })?;
                start = start.max(transfer_completion);
            }
            let completion = start.checked_add(1).ok_or_else(|| {
                AppliedTransferScheduleError::InvalidSchedule("abstract time overflow".to_owned())
            })?;
            starts[index] = Some(start);
            completions[index] = Some(completion);
            if action.id == producer {
                transfer_interval = Some((
                    completion,
                    completion.checked_add(1).ok_or_else(|| {
                        AppliedTransferScheduleError::InvalidSchedule(
                            "abstract time overflow".to_owned(),
                        )
                    })?,
                ));
            }
            progress = true;
        }
        if starts.iter().all(Option::is_some) {
            break;
        }
        if !progress {
            return Err(AppliedTransferScheduleError::InvalidSchedule(
                "cannot topologically schedule execution".to_owned(),
            ));
        }
    }
    let starts = starts
        .into_iter()
        .map(|time| AbstractTime(time.expect("all actions scheduled")))
        .collect::<Vec<_>>();
    let durations = vec![ActionDuration::new(1).expect("positive duration"); graph.actions.len()];
    let compute = TimedSchedule::from_starts_and_durations(graph, &starts, &durations)
        .map_err(|error| AppliedTransferScheduleError::InvalidSchedule(error.to_string()))?;
    let (start, completion) =
        transfer_interval.ok_or(AppliedTransferScheduleError::ValueMismatch)?;
    Ok((
        compute,
        TimedTransfer {
            transfer: TransferId(0),
            start: RationalTime::from_units(start),
            completion: RationalTime::from_units(completion),
        },
    ))
}

fn build_episodes(
    materialization: &MaterializationIr,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
) -> Result<Vec<ReplicaEpisode>, AppliedTransferScheduleError> {
    let transfer = &placed.transfers[0];
    let timed_transfer = schedule
        .transfer(transfer.id)
        .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
    let mut episodes = Vec::new();
    for initial in &placed.initial_replicas {
        let declared = &materialization.values[initial.value.0 as usize];
        for store in &initial.stores {
            let released_at = residence_end(declared, *store, placed, schedule, None);
            episodes.push(ReplicaEpisode {
                id: ReplicaEpisodeId(
                    u32::try_from(episodes.len())
                        .map_err(|_| AppliedTransferScheduleError::ValueMismatch)?,
                ),
                value: declared.id,
                store: *store,
                reserved_from: RationalTime::from_units(0),
                valid_from: RationalTime::from_units(0),
                released_at,
                origin: ReplicaOrigin::Initial,
            });
        }
    }
    for declared in materialization.values.iter().filter(|value| !value.source) {
        let producer = declared
            .producer
            .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
        let store = placed
            .compute_store(producer)
            .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
        let start = schedule
            .compute
            .start(producer)
            .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
        let completion = schedule
            .compute
            .completion(producer)
            .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
        let extra_end = (declared.id == transfer.value).then_some(timed_transfer.completion);
        episodes.push(ReplicaEpisode {
            id: ReplicaEpisodeId(
                u32::try_from(episodes.len())
                    .map_err(|_| AppliedTransferScheduleError::ValueMismatch)?,
            ),
            value: declared.id,
            store,
            reserved_from: start.into(),
            valid_from: completion.into(),
            released_at: residence_end(declared, store, placed, schedule, extra_end),
            origin: ReplicaOrigin::Compute(producer),
        });
    }
    let link = placed
        .hierarchy
        .link(transfer.link)
        .ok_or(AppliedTransferScheduleError::ValueMismatch)?;
    let declared = &materialization.values[transfer.value.0 as usize];
    episodes.push(ReplicaEpisode {
        id: ReplicaEpisodeId(
            u32::try_from(episodes.len())
                .map_err(|_| AppliedTransferScheduleError::ValueMismatch)?,
        ),
        value: transfer.value,
        store: link.destination,
        reserved_from: timed_transfer.start,
        valid_from: timed_transfer.completion,
        released_at: residence_end(declared, link.destination, placed, schedule, None),
        origin: ReplicaOrigin::Copy(transfer.id),
    });
    Ok(episodes)
}

fn residence_end(
    value: &ritl_materialization::DeclaredMaterializedValue,
    store: StoreId,
    placed: &PlacedAugmentedExecution,
    schedule: &AugmentedTimedSchedule,
    extra_end: Option<RationalTime>,
) -> ReplicaResidenceEnd {
    if value.terminal_retained && placed.observation_store(value.id) == Some(store) {
        return ReplicaResidenceEnd::Retained;
    }
    let mut end = extra_end.unwrap_or_else(|| RationalTime::from_units(0));
    for consumer in &value.consumers {
        if placed.compute_store(*consumer) == Some(store) {
            if let Some(completion) = schedule.compute.completion(*consumer) {
                end = end.max(completion.into());
            }
        }
    }
    if end == RationalTime::from_units(0) {
        end = RationalTime::from_units(1);
    }
    ReplicaResidenceEnd::Finite(end)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_applied_transfer_schedule_candidate(
    candidate: &AppliedTransferScheduleCandidate,
    transaction: &RewriteTransaction,
    transfer_transaction: &RewriteTransaction,
    transfer: &AppliedTransferCandidate,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<(), AppliedTransferScheduleError> {
    let expected = apply_transfer_schedule(
        transaction,
        transfer_transaction,
        transfer,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != fingerprint(candidate) {
        return Err(AppliedTransferScheduleError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_transfer_schedule_candidate(
    candidate: &AppliedTransferScheduleCandidate,
) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TRANSFER SCHEDULE CANDIDATE");
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(
        output,
        "source_transfer: {}",
        candidate.source_transfer.id()
    );
    for action in &candidate.schedule.compute.actions {
        let store = candidate
            .placed
            .compute_store(action.action)
            .map_or(u32::MAX, |store| store.0);
        let name = &candidate.execution.actions[action.action.0 as usize].name;
        let _ = writeln!(
            output,
            "compute {name} @ store{store}: [{} , {})",
            action.start.0, action.completion.0
        );
    }
    for transfer in &candidate.schedule.transfers {
        let _ = writeln!(
            output,
            "transfer transfer{}: [{} , {})",
            transfer.transfer.0, transfer.start, transfer.completion
        );
    }
    let _ = writeln!(
        output,
        "replica_episodes: {}",
        candidate.residence.episodes.len()
    );
    let _ = writeln!(
        output,
        "no_teleportation_paths: {}",
        candidate.residence.no_teleportation.paths.len()
    );
    let _ = writeln!(
        output,
        "observation_time: {}",
        candidate.schedule.observation_time
    );
    let _ = writeln!(
        output,
        "makespan: {} abstract units",
        candidate.schedule.makespan
    );
    let _ = writeln!(output, "timing_model: abstract-unit / machine-open");
    let _ = writeln!(output, "candidate_status: locally-legal-augmented-schedule");
    output
}

fn fingerprint(candidate: &AppliedTransferScheduleCandidate) -> Digest {
    let hierarchy = hierarchy_plan_fingerprint(
        candidate.source_transfer.id(),
        &candidate.placed,
        &candidate.schedule,
        &candidate.residence,
        &[],
        &[],
    );
    let mut bytes = CanonicalBytes::new(APPLIED_TRANSFER_SCHEDULE_SCHEMA);
    bytes.field_digest("source_transaction", candidate.source_transaction);
    bytes.field_digest("transfer_transaction", candidate.transfer_transaction.id());
    bytes.field_digest("source_transfer", candidate.source_transfer.id());
    bytes.field_digest("hierarchy_plan", hierarchy);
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
