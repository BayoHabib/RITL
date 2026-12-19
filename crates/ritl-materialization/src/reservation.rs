use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use ritl_analysis::{ActionDuration, EvidenceSource, MathematicalStatus};
use ritl_execution::ExecutionGraph;
use ritl_hir::{ActionId, ExecutionModuleId};

use crate::{
    Bytes, ExactLiveSet, LogicalMemoryError, MaterializationId, MaterializationIr, ValidatedTrace,
};

/// Nonnegative abstract time in a precedence-feasible schedule.
///
/// Book reference: Chapter 1, Definition 1.33 and Chapter 2, Definition 2.9.
/// This has no machine-time interpretation until a later binding supplies one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AbstractTime(pub u64);

/// Start and completion time of one execute-once action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedAction {
    pub action: ActionId,
    pub start: AbstractTime,
    pub completion: AbstractTime,
}

/// Precedence-feasible timed schedule, distinct from a structural trace.
///
/// Book reference: Chapter 1, Definition 1.33.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedSchedule {
    pub execution: ExecutionModuleId,
    pub actions: Vec<TimedAction>,
    pub makespan: AbstractTime,
}

impl TimedSchedule {
    /// Builds and validates a schedule from dense action-indexed start times
    /// and strictly positive abstract durations.
    ///
    /// # Errors
    ///
    /// Returns an error for a count mismatch, overflow, malformed execution
    /// identifiers, or a violated precedence constraint.
    pub fn from_starts_and_durations(
        graph: &ExecutionGraph,
        starts: &[AbstractTime],
        durations: &[ActionDuration],
    ) -> Result<Self, ReservationError> {
        if starts.len() != graph.actions.len() || durations.len() != graph.actions.len() {
            return Err(ReservationError::ScheduleLengthMismatch {
                expected: graph.actions.len(),
                starts: starts.len(),
                durations: durations.len(),
            });
        }
        if graph
            .actions
            .iter()
            .enumerate()
            .any(|(index, action)| action.id.0 as usize != index)
        {
            return Err(ReservationError::InvalidExecutionActionIds);
        }

        let mut actions = Vec::with_capacity(graph.actions.len());
        for (index, action) in graph.actions.iter().enumerate() {
            let completion = starts[index]
                .0
                .checked_add(durations[index].units())
                .map(AbstractTime)
                .ok_or(ReservationError::TimeOverflow)?;
            actions.push(TimedAction {
                action: action.id,
                start: starts[index],
                completion,
            });
        }
        for (after_index, predecessors) in graph.predecessors.iter().enumerate() {
            for predecessor in predecessors {
                let before_index = predecessor.0 as usize;
                if before_index >= actions.len() {
                    return Err(ReservationError::InvalidExecutionActionIds);
                }
                if actions[before_index].completion > actions[after_index].start {
                    return Err(ReservationError::PrecedenceViolation {
                        before: *predecessor,
                        before_completion: actions[before_index].completion,
                        after: graph.actions[after_index].id,
                        after_start: actions[after_index].start,
                    });
                }
            }
        }
        let makespan = actions
            .iter()
            .map(|action| action.completion)
            .max()
            .unwrap_or_default();
        Ok(Self {
            execution: graph.id,
            actions,
            makespan,
        })
    }

    #[must_use]
    pub fn start(&self, action: ActionId) -> Option<AbstractTime> {
        self.actions
            .get(action.0 as usize)
            .filter(|timed| timed.action == action)
            .map(|timed| timed.start)
    }

    #[must_use]
    pub fn completion(&self, action: ActionId) -> Option<AbstractTime> {
        self.actions
            .get(action.0 as usize)
            .filter(|timed| timed.action == action)
            .map(|timed| timed.completion)
    }
}

/// One atomic completion event in a timed logical-liveness profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedLogicalEvent {
    pub time: AbstractTime,
    pub completed: Vec<ActionId>,
    pub live: ExactLiveSet,
}

/// Exact timed logical profile in the completion-cut model.
///
/// Book reference: Chapter 2, Definition 2.9 and Example 2.10.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedLogicalProfile {
    pub events: Vec<TimedLogicalEvent>,
    pub logical_peak: Bytes,
    pub baseline: Bytes,
    pub total_declared_peak: Bytes,
    pub peak_times: Vec<AbstractTime>,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

/// Producer-local prompt-release reservation choice.
///
/// Book reference: Chapter 2, Definition 2.11.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReservationPolicy {
    /// Idealized reservation at producer completion.
    CompletionTime,
    /// Reservation at producer launch.
    LaunchTime,
    /// One materialization-ID-indexed start per declared value.
    Explicit(Vec<AbstractTime>),
}

/// Release endpoint of a half-open residence interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResidenceEnd {
    Finite(AbstractTime),
    Retained,
}

/// Value or workspace identity in a fixed-address arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReservationLabel {
    Materialization(MaterializationId),
    Workspace(ActionId),
}

/// Half-open reserved residence interval and declared footprint.
///
/// Book reference: Chapter 2, Definitions 2.11 and 2.14.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidenceInterval {
    pub label: ReservationLabel,
    pub start: AbstractTime,
    pub end: ResidenceEnd,
    pub footprint: Bytes,
}

impl ResidenceInterval {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!(self.end, ResidenceEnd::Finite(end) if self.start >= end)
    }

    #[must_use]
    pub fn contains(&self, time: AbstractTime) -> bool {
        !self.is_empty()
            && self.start <= time
            && match self.end {
                ResidenceEnd::Finite(end) => time < end,
                ResidenceEnd::Retained => true,
            }
    }
}

/// Declared physical workspace for one action.
///
/// Book reference: Chapter 2, Section 2.1.5. Workspace is never inserted into
/// a logical live set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkspaceRequirement {
    pub action: ActionId,
    pub footprint: Bytes,
}

/// Exact reserved load immediately after releases and reservations at an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReservedLoadEvent {
    pub time: AbstractTime,
    pub reserved_values: Vec<MaterializationId>,
    pub active_workspaces: Vec<ActionId>,
    pub reserved_payload: Bytes,
    pub workspace_payload: Bytes,
    pub augmented_payload: Bytes,
    pub baseline: Bytes,
    pub total_declared: Bytes,
}

/// Exact finite-event reservation sweep for one schedule and policy.
///
/// Book reference: Chapter 2, Propositions 2.12 and 2.13.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReservationProfile {
    pub execution: ExecutionModuleId,
    pub policy: ReservationPolicy,
    pub value_intervals: Vec<ResidenceInterval>,
    pub workspace_intervals: Vec<ResidenceInterval>,
    pub events: Vec<ReservedLoadEvent>,
    pub logical_peak: Bytes,
    pub reserved_payload_peak: Bytes,
    pub augmented_reserved_peak: Bytes,
    pub baseline: Bytes,
    pub total_declared_peak: Bytes,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

/// Alignment requirement for one arena label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlignmentRequirement {
    pub label: ReservationLabel,
    pub bytes: u64,
}

/// Requested fixed offset for one arena label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestedPlacement {
    pub label: ReservationLabel,
    pub offset: Bytes,
    pub alignment: u64,
}

/// Checked placement of one nonempty residence interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedPlacement {
    pub label: ReservationLabel,
    pub offset: Bytes,
    pub footprint: Bytes,
    pub alignment: u64,
}

/// Legal fixed-address arena allocation.
///
/// Book reference: Chapter 2, Definition 2.14, Proposition 2.15 and Theorem
/// 2.16. `UpperBound` means a constructed allocation, not an optimum claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedAddressAllocation {
    policy: ReservationPolicy,
    intervals: Vec<ResidenceInterval>,
    pub placements: Vec<FixedPlacement>,
    pub arena_footprint: Bytes,
    pub reserved_peak_lower_bound: Bytes,
    pub baseline: Bytes,
    pub total_declared_capacity: Bytes,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

impl FixedAddressAllocation {
    #[must_use]
    pub fn placement(&self, label: ReservationLabel) -> Option<&FixedPlacement> {
        self.placements
            .iter()
            .find(|placement| placement.label == label)
    }
}

/// Evidence required for the representation and action-correctness premises of
/// conditional in-place reuse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InPlaceReuseEvidence {
    pub layout_compatibility_rule: String,
    pub alias_correct_action_rule: String,
    pub evidence_source: EvidenceSource,
}

/// Checked conditional last-use reuse certificate.
///
/// Book reference: Chapter 2, Proposition 2.17.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InPlaceReuseCertificate {
    pub action: ActionId,
    pub input: MaterializationId,
    pub output: MaterializationId,
    pub shared_offset: Bytes,
    pub reused_capacity: Bytes,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReservationError {
    Logical(LogicalMemoryError),
    ExecutionMismatch,
    ScheduleLengthMismatch {
        expected: usize,
        starts: usize,
        durations: usize,
    },
    InvalidExecutionActionIds,
    InvalidAction(ActionId),
    InvalidMaterialization(MaterializationId),
    TimeOverflow,
    ByteOverflow,
    PrecedenceViolation {
        before: ActionId,
        before_completion: AbstractTime,
        after: ActionId,
        after_start: AbstractTime,
    },
    ReservationStartCountMismatch {
        expected: usize,
        found: usize,
    },
    ReservationOutsideProducerInterval {
        value: MaterializationId,
        producer_start: AbstractTime,
        reservation: AbstractTime,
        birth: AbstractTime,
    },
    SourceReservationMustStartAtZero(MaterializationId),
    DuplicateWorkspace(ActionId),
    LogicalValueNotReserved {
        time: AbstractTime,
        value: MaterializationId,
    },
    ReservationPeakBelowLogical {
        logical_peak: Bytes,
        reserved_peak: Bytes,
    },
    InvalidAlignment {
        label: ReservationLabel,
        alignment: u64,
    },
    UnknownAlignmentLabel(ReservationLabel),
    DuplicateAlignment(ReservationLabel),
    PlacementSetMismatch,
    DuplicatePlacement(ReservationLabel),
    MisalignedPlacement {
        label: ReservationLabel,
        offset: Bytes,
        alignment: u64,
    },
    OverlappingPlacements {
        left: ReservationLabel,
        right: ReservationLabel,
    },
    ArenaBelowReservedPeak {
        arena: Bytes,
        reserved_peak: Bytes,
    },
    ReuseRequiresCompletionTimePolicy,
    ReuseActionDoesNotConsumeInput,
    ReuseActionDoesNotProduceOutput,
    ReuseInputHasLaterConsumer(ActionId),
    ReuseOutputTooLarge {
        input: Bytes,
        output: Bytes,
    },
    ReuseEvidenceMissing,
    ReuseEvidenceIsNotProof(EvidenceSource),
    ReusePlacementMissing(ReservationLabel),
    ReuseOffsetsDiffer {
        input: Bytes,
        output: Bytes,
    },
    ReuseInterferesWith(ReservationLabel),
}

impl fmt::Display for ReservationError {
    #[allow(clippy::too_many_lines)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Logical(error) => error.fmt(f),
            Self::ExecutionMismatch => {
                write!(f, "M5001: schedule/materialization execution mismatch")
            }
            Self::ScheduleLengthMismatch {
                expected,
                starts,
                durations,
            } => write!(
                f,
                "M5002: expected {expected} starts and durations, found {starts} and {durations}"
            ),
            Self::InvalidExecutionActionIds => {
                write!(f, "M5003: execution action IDs are not dense")
            }
            Self::InvalidAction(action) => write!(f, "M5004: invalid action {action:?}"),
            Self::InvalidMaterialization(value) => {
                write!(f, "M5005: invalid materialization {value:?}")
            }
            Self::TimeOverflow => write!(f, "M5006: abstract-time arithmetic overflow"),
            Self::ByteOverflow => write!(f, "M5007: byte arithmetic overflow"),
            Self::PrecedenceViolation {
                before,
                before_completion,
                after,
                after_start,
            } => write!(
                f,
                "M5008: {before:?} completes at {} after {after:?} starts at {}",
                before_completion.0, after_start.0
            ),
            Self::ReservationStartCountMismatch { expected, found } => write!(
                f,
                "M5101: expected {expected} explicit reservation starts, found {found}"
            ),
            Self::ReservationOutsideProducerInterval { value, .. } => write!(
                f,
                "M5102: reservation start for {value:?} is outside producer launch/completion"
            ),
            Self::SourceReservationMustStartAtZero(value) => {
                write!(f, "M5103: source {value:?} must be reserved at time zero")
            }
            Self::DuplicateWorkspace(action) => {
                write!(f, "M5201: duplicate workspace for action {action:?}")
            }
            Self::LogicalValueNotReserved { time, value } => write!(
                f,
                "M5202: logically live {value:?} is not reserved at time {}",
                time.0
            ),
            Self::ReservationPeakBelowLogical {
                logical_peak,
                reserved_peak,
            } => write!(
                f,
                "M5203: reserved peak {} B is below logical peak {} B",
                reserved_peak.0, logical_peak.0
            ),
            Self::InvalidAlignment { label, alignment } => {
                write!(f, "M5301: invalid alignment {alignment} for {label:?}")
            }
            Self::UnknownAlignmentLabel(label) => {
                write!(f, "M5302: alignment names unknown label {label:?}")
            }
            Self::DuplicateAlignment(label) => {
                write!(f, "M5303: duplicate alignment for {label:?}")
            }
            Self::PlacementSetMismatch => {
                write!(f, "M5304: placement set does not match nonempty intervals")
            }
            Self::DuplicatePlacement(label) => {
                write!(f, "M5305: duplicate placement for {label:?}")
            }
            Self::MisalignedPlacement {
                label,
                offset,
                alignment,
            } => write!(
                f,
                "M5306: offset {} for {label:?} is not aligned to {alignment}",
                offset.0
            ),
            Self::OverlappingPlacements { left, right } => write!(
                f,
                "M5307: temporally overlapping {left:?} and {right:?} overlap in address space"
            ),
            Self::ArenaBelowReservedPeak {
                arena,
                reserved_peak,
            } => write!(
                f,
                "M5308: arena {} is below reserved-payload lower bound {}",
                arena.0, reserved_peak.0
            ),
            Self::ReuseRequiresCompletionTimePolicy => write!(
                f,
                "M5401: base last-use reuse checker requires completion-time reservation"
            ),
            Self::ReuseActionDoesNotConsumeInput => {
                write!(f, "M5402: reuse action does not consume the input object")
            }
            Self::ReuseActionDoesNotProduceOutput => {
                write!(f, "M5403: reuse action does not produce the output object")
            }
            Self::ReuseInputHasLaterConsumer(action) => {
                write!(f, "M5404: input has later consumer {action:?}")
            }
            Self::ReuseOutputTooLarge { input, output } => write!(
                f,
                "M5405: output footprint {} exceeds input footprint {}",
                output.0, input.0
            ),
            Self::ReuseEvidenceMissing => {
                write!(f, "M5406: layout or alias-correctness evidence is missing")
            }
            Self::ReuseEvidenceIsNotProof(source) => write!(
                f,
                "M5407: evidence source {source:?} is not correctness proof"
            ),
            Self::ReusePlacementMissing(label) => {
                write!(f, "M5408: reuse placement missing for {label:?}")
            }
            Self::ReuseOffsetsDiffer { input, output } => write!(
                f,
                "M5409: input offset {} differs from output offset {}",
                input.0, output.0
            ),
            Self::ReuseInterferesWith(label) => {
                write!(f, "M5410: reused bytes interfere with {label:?}")
            }
        }
    }
}

impl std::error::Error for ReservationError {}

impl From<LogicalMemoryError> for ReservationError {
    fn from(value: LogicalMemoryError) -> Self {
        Self::Logical(value)
    }
}

/// Computes timed logical liveness at all atomic completion events.
///
/// Book reference: Chapter 2, Definition 2.9.
///
/// # Errors
///
/// Returns an error for an execution mismatch, malformed schedule cut, or
/// byte overflow.
pub fn timed_logical_profile(
    materialization: &MaterializationIr,
    schedule: &TimedSchedule,
) -> Result<TimedLogicalProfile, ReservationError> {
    require_execution(materialization, schedule)?;
    let mut event_times = BTreeSet::new();
    event_times.insert(AbstractTime(0));
    event_times.extend(schedule.actions.iter().map(|action| action.completion));
    let mut events = Vec::with_capacity(event_times.len());
    for time in event_times {
        let completed = completed_at(schedule, time);
        let action_set = materialization.action_set(&completed)?;
        let live = materialization.exact_live_set(&action_set)?;
        events.push(TimedLogicalEvent {
            time,
            completed,
            live,
        });
    }
    let logical_peak = events
        .iter()
        .map(|event| event.live.logical_payload)
        .max()
        .unwrap_or_default();
    let peak_times = events
        .iter()
        .filter_map(|event| (event.live.logical_payload == logical_peak).then_some(event.time))
        .collect();
    Ok(TimedLogicalProfile {
        events,
        logical_peak,
        baseline: materialization.baseline,
        total_declared_peak: materialization.baseline.checked_add(logical_peak)?,
        peak_times,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Builds the exact finite-event reservation and workspace profile.
///
/// Book reference: Chapter 2, Definitions 2.11 and Propositions 2.12–2.13.
///
/// # Errors
///
/// Returns an error for an invalid policy, workspace declaration, liveness
/// containment failure, or arithmetic overflow.
#[allow(clippy::too_many_lines)]
pub fn reservation_profile(
    materialization: &MaterializationIr,
    schedule: &TimedSchedule,
    policy: ReservationPolicy,
    workspaces: &[WorkspaceRequirement],
) -> Result<ReservationProfile, ReservationError> {
    require_execution(materialization, schedule)?;
    if let ReservationPolicy::Explicit(starts) = &policy {
        if starts.len() != materialization.values.len() {
            return Err(ReservationError::ReservationStartCountMismatch {
                expected: materialization.values.len(),
                found: starts.len(),
            });
        }
    }

    let mut value_intervals = Vec::with_capacity(materialization.values.len());
    for value in &materialization.values {
        let birth = value.producer.map_or(Ok(AbstractTime(0)), |producer| {
            schedule
                .completion(producer)
                .ok_or(ReservationError::InvalidAction(producer))
        })?;
        let reservation = match &policy {
            ReservationPolicy::CompletionTime => birth,
            ReservationPolicy::LaunchTime => {
                value.producer.map_or(Ok(AbstractTime(0)), |producer| {
                    schedule
                        .start(producer)
                        .ok_or(ReservationError::InvalidAction(producer))
                })?
            }
            ReservationPolicy::Explicit(starts) => starts[value.id.0 as usize],
        };
        if value.source {
            if reservation != AbstractTime(0) {
                return Err(ReservationError::SourceReservationMustStartAtZero(value.id));
            }
        } else if let Some(producer) = value.producer {
            let producer_start = schedule
                .start(producer)
                .ok_or(ReservationError::InvalidAction(producer))?;
            if reservation < producer_start || reservation > birth {
                return Err(ReservationError::ReservationOutsideProducerInterval {
                    value: value.id,
                    producer_start,
                    reservation,
                    birth,
                });
            }
        }
        let end = if value.terminal_retained {
            ResidenceEnd::Retained
        } else {
            let mut release = birth;
            for consumer in &value.consumers {
                release = release.max(
                    schedule
                        .completion(*consumer)
                        .ok_or(ReservationError::InvalidAction(*consumer))?,
                );
            }
            ResidenceEnd::Finite(release)
        };
        value_intervals.push(ResidenceInterval {
            label: ReservationLabel::Materialization(value.id),
            start: reservation,
            end,
            footprint: value.footprint,
        });
    }

    let mut seen_workspaces = HashSet::new();
    let mut workspace_intervals = Vec::new();
    for workspace in workspaces {
        if !seen_workspaces.insert(workspace.action) {
            return Err(ReservationError::DuplicateWorkspace(workspace.action));
        }
        let start = schedule
            .start(workspace.action)
            .ok_or(ReservationError::InvalidAction(workspace.action))?;
        let completion = schedule
            .completion(workspace.action)
            .ok_or(ReservationError::InvalidAction(workspace.action))?;
        workspace_intervals.push(ResidenceInterval {
            label: ReservationLabel::Workspace(workspace.action),
            start,
            end: ResidenceEnd::Finite(completion),
            footprint: workspace.footprint,
        });
    }

    let timed = timed_logical_profile(materialization, schedule)?;
    let mut event_times = BTreeSet::new();
    event_times.insert(AbstractTime(0));
    event_times.extend(schedule.actions.iter().map(|action| action.completion));
    event_times.extend(
        value_intervals
            .iter()
            .chain(&workspace_intervals)
            .filter(|interval| !interval.is_empty())
            .map(|interval| interval.start),
    );
    let mut events = Vec::with_capacity(event_times.len());
    for time in event_times {
        let mut reserved_values = Vec::new();
        let mut reserved_payload = Bytes(0);
        for interval in &value_intervals {
            if interval.contains(time) {
                if let ReservationLabel::Materialization(value) = interval.label {
                    reserved_values.push(value);
                }
                reserved_payload = reserved_payload.checked_add(interval.footprint)?;
            }
        }
        let mut active_workspaces = Vec::new();
        let mut workspace_payload = Bytes(0);
        for interval in &workspace_intervals {
            if interval.contains(time) {
                if let ReservationLabel::Workspace(action) = interval.label {
                    active_workspaces.push(action);
                }
                workspace_payload = workspace_payload.checked_add(interval.footprint)?;
            }
        }
        reserved_values.sort_unstable();
        active_workspaces.sort_unstable();
        let completed = completed_at(schedule, time);
        let live = materialization.exact_live_set(&materialization.action_set(&completed)?)?;
        for value in &live.values {
            if reserved_values.binary_search(value).is_err() {
                return Err(ReservationError::LogicalValueNotReserved {
                    time,
                    value: *value,
                });
            }
        }
        let augmented_payload = reserved_payload.checked_add(workspace_payload)?;
        events.push(ReservedLoadEvent {
            time,
            reserved_values,
            active_workspaces,
            reserved_payload,
            workspace_payload,
            augmented_payload,
            baseline: materialization.baseline,
            total_declared: materialization.baseline.checked_add(augmented_payload)?,
        });
    }
    let reserved_payload_peak = events
        .iter()
        .map(|event| event.reserved_payload)
        .max()
        .unwrap_or_default();
    let augmented_reserved_peak = events
        .iter()
        .map(|event| event.augmented_payload)
        .max()
        .unwrap_or_default();
    if timed.logical_peak > reserved_payload_peak {
        return Err(ReservationError::ReservationPeakBelowLogical {
            logical_peak: timed.logical_peak,
            reserved_peak: reserved_payload_peak,
        });
    }
    Ok(ReservationProfile {
        execution: materialization.execution,
        policy,
        value_intervals,
        workspace_intervals,
        events,
        logical_peak: timed.logical_peak,
        reserved_payload_peak,
        augmented_reserved_peak,
        baseline: materialization.baseline,
        total_declared_peak: materialization
            .baseline
            .checked_add(augmented_reserved_peak)?,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Constructs a deterministic legal fixed-address allocation by aligned
/// first-fit. For unequal footprints this is a constructive upper bound only.
///
/// Book reference: Chapter 2, Definition 2.14 and Theorem 2.16.
///
/// # Errors
///
/// Returns an error for invalid alignment declarations or arithmetic overflow.
pub fn construct_fixed_address_allocation(
    profile: &ReservationProfile,
    alignments: &[AlignmentRequirement],
) -> Result<FixedAddressAllocation, ReservationError> {
    let intervals = allocatable_intervals(profile);
    let alignment_map = alignment_map(&intervals, alignments)?;
    let mut ordered = intervals.clone();
    ordered.sort_by_key(|interval| (interval.start, interval.label));
    let mut requested: Vec<RequestedPlacement> = Vec::with_capacity(ordered.len());
    for interval in &ordered {
        let alignment = *alignment_map.get(&interval.label).unwrap_or(&1);
        let mut candidates = vec![0_u64];
        for placed in &requested {
            let Some(other_interval) = interval_by_label(&intervals, placed.label) else {
                return Err(ReservationError::PlacementSetMismatch);
            };
            if temporal_overlap(interval, other_interval) {
                candidates.push(
                    placed
                        .offset
                        .0
                        .checked_add(other_interval.footprint.0)
                        .ok_or(ReservationError::ByteOverflow)?,
                );
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        let mut chosen = None;
        for candidate in candidates {
            let offset = round_up(candidate, alignment)?;
            let mut fits = true;
            for placed in &requested {
                let other_interval = interval_by_label(&intervals, placed.label)
                    .ok_or(ReservationError::PlacementSetMismatch)?;
                if temporal_overlap(interval, other_interval)
                    && address_overlap(
                        Bytes(offset),
                        interval.footprint,
                        placed.offset,
                        other_interval.footprint,
                    )
                {
                    fits = false;
                    break;
                }
            }
            if fits {
                chosen = Some(offset);
                break;
            }
        }
        let offset = chosen.ok_or(ReservationError::ByteOverflow)?;
        requested.push(RequestedPlacement {
            label: interval.label,
            offset: Bytes(offset),
            alignment,
        });
    }
    validate_fixed_address_allocation(profile, &requested)
}

/// Validates caller-supplied immutable offsets for every nonempty residence
/// interval and classifies the resulting capacity statement.
///
/// Book reference: Chapter 2, Definition 2.14 and Proposition 2.15.
///
/// # Errors
///
/// Returns an error for missing, duplicate, misaligned, or overlapping
/// placements, or arithmetic overflow.
pub fn validate_fixed_address_allocation(
    profile: &ReservationProfile,
    requested: &[RequestedPlacement],
) -> Result<FixedAddressAllocation, ReservationError> {
    let intervals = allocatable_intervals(profile);
    if requested.len() != intervals.len() {
        return Err(ReservationError::PlacementSetMismatch);
    }
    let known: HashSet<_> = intervals.iter().map(|interval| interval.label).collect();
    let mut seen = HashSet::new();
    let mut placements = Vec::with_capacity(requested.len());
    let mut arena_footprint = Bytes(0);
    for request in requested {
        if !known.contains(&request.label) {
            return Err(ReservationError::PlacementSetMismatch);
        }
        if !seen.insert(request.label) {
            return Err(ReservationError::DuplicatePlacement(request.label));
        }
        if request.alignment == 0 || !request.alignment.is_power_of_two() {
            return Err(ReservationError::InvalidAlignment {
                label: request.label,
                alignment: request.alignment,
            });
        }
        if request.offset.0 % request.alignment != 0 {
            return Err(ReservationError::MisalignedPlacement {
                label: request.label,
                offset: request.offset,
                alignment: request.alignment,
            });
        }
        let interval = interval_by_label(&intervals, request.label)
            .ok_or(ReservationError::PlacementSetMismatch)?;
        let end = request
            .offset
            .checked_add(interval.footprint)
            .map_err(|_| ReservationError::ByteOverflow)?;
        arena_footprint = arena_footprint.max(end);
        placements.push(FixedPlacement {
            label: request.label,
            offset: request.offset,
            footprint: interval.footprint,
            alignment: request.alignment,
        });
    }
    placements.sort_by_key(|placement| placement.label);
    for left_index in 0..placements.len() {
        for right_index in (left_index + 1)..placements.len() {
            let left = &placements[left_index];
            let right = &placements[right_index];
            let left_interval = interval_by_label(&intervals, left.label)
                .ok_or(ReservationError::PlacementSetMismatch)?;
            let right_interval = interval_by_label(&intervals, right.label)
                .ok_or(ReservationError::PlacementSetMismatch)?;
            if temporal_overlap(left_interval, right_interval)
                && address_overlap(left.offset, left.footprint, right.offset, right.footprint)
            {
                return Err(ReservationError::OverlappingPlacements {
                    left: left.label,
                    right: right.label,
                });
            }
        }
    }
    if arena_footprint < profile.augmented_reserved_peak {
        return Err(ReservationError::ArenaBelowReservedPeak {
            arena: arena_footprint,
            reserved_peak: profile.augmented_reserved_peak,
        });
    }
    let equal_positive_unaligned = !intervals.is_empty()
        && profile.workspace_intervals.is_empty()
        && intervals[0].footprint.0 > 0
        && intervals
            .iter()
            .all(|interval| interval.footprint == intervals[0].footprint)
        && placements.iter().all(|placement| placement.alignment == 1);
    let mathematical_status =
        if equal_positive_unaligned && arena_footprint == profile.augmented_reserved_peak {
            MathematicalStatus::Exact
        } else {
            MathematicalStatus::UpperBound
        };
    Ok(FixedAddressAllocation {
        policy: profile.policy.clone(),
        intervals,
        placements,
        arena_footprint,
        reserved_peak_lower_bound: profile.augmented_reserved_peak,
        baseline: profile.baseline,
        total_declared_capacity: profile.baseline.checked_add(arena_footprint)?,
        mathematical_status,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Checks all four premises of conditional in-place reuse at last use.
///
/// Book reference: Chapter 2, Proposition 2.17.
///
/// # Errors
///
/// Returns an explicit failed premise if the action is not the final consumer,
/// sizes or placements are incompatible, proof evidence is absent, or another
/// live/input object intersects the reused bytes.
#[allow(clippy::too_many_lines)]
pub fn certify_last_use_reuse(
    materialization: &MaterializationIr,
    trace: &ValidatedTrace,
    action: ActionId,
    input: MaterializationId,
    output: MaterializationId,
    allocation: &FixedAddressAllocation,
    evidence: &InPlaceReuseEvidence,
) -> Result<InPlaceReuseCertificate, ReservationError> {
    if !matches!(allocation.policy, ReservationPolicy::CompletionTime) {
        return Err(ReservationError::ReuseRequiresCompletionTimePolicy);
    }
    let trace = materialization.validate_trace(&trace.actions)?;
    let action_position = trace
        .actions
        .iter()
        .position(|candidate| *candidate == action)
        .ok_or(ReservationError::InvalidAction(action))?;
    let input_value = materialization
        .values
        .get(input.0 as usize)
        .filter(|value| value.id == input)
        .ok_or(ReservationError::InvalidMaterialization(input))?;
    let output_value = materialization
        .values
        .get(output.0 as usize)
        .filter(|value| value.id == output)
        .ok_or(ReservationError::InvalidMaterialization(output))?;
    if input_value.consumers.binary_search(&action).is_err() {
        return Err(ReservationError::ReuseActionDoesNotConsumeInput);
    }
    if output_value.producer != Some(action) {
        return Err(ReservationError::ReuseActionDoesNotProduceOutput);
    }
    for consumer in &input_value.consumers {
        let position = trace
            .actions
            .iter()
            .position(|candidate| candidate == consumer)
            .ok_or(ReservationError::InvalidAction(*consumer))?;
        if position > action_position {
            return Err(ReservationError::ReuseInputHasLaterConsumer(*consumer));
        }
    }
    if output_value.footprint > input_value.footprint {
        return Err(ReservationError::ReuseOutputTooLarge {
            input: input_value.footprint,
            output: output_value.footprint,
        });
    }
    if evidence.layout_compatibility_rule.trim().is_empty()
        || evidence.alias_correct_action_rule.trim().is_empty()
    {
        return Err(ReservationError::ReuseEvidenceMissing);
    }
    if !matches!(
        evidence.evidence_source,
        EvidenceSource::TrustedDefinition
            | EvidenceSource::DerivedProof
            | EvidenceSource::ExternalProof
    ) {
        return Err(ReservationError::ReuseEvidenceIsNotProof(
            evidence.evidence_source,
        ));
    }
    let input_label = ReservationLabel::Materialization(input);
    let output_label = ReservationLabel::Materialization(output);
    let input_placement = allocation
        .placement(input_label)
        .ok_or(ReservationError::ReusePlacementMissing(input_label))?;
    let output_placement = allocation
        .placement(output_label)
        .ok_or(ReservationError::ReusePlacementMissing(output_label))?;
    if input_placement.offset != output_placement.offset {
        return Err(ReservationError::ReuseOffsetsDiffer {
            input: input_placement.offset,
            output: output_placement.offset,
        });
    }

    let completed = &trace.actions[..=action_position];
    let live_after = materialization.exact_live_set(&materialization.action_set(completed)?)?;
    let relevant: HashSet<_> = materialization
        .values
        .iter()
        .filter(|value| {
            value.consumers.binary_search(&action).is_ok() || live_after.values.contains(&value.id)
        })
        .map(|value| value.id)
        .collect();
    for other in relevant {
        if other == input || other == output {
            continue;
        }
        let other_label = ReservationLabel::Materialization(other);
        if let Some(other_placement) = allocation.placement(other_label) {
            if address_overlap(
                input_placement.offset,
                input_value.footprint,
                other_placement.offset,
                other_placement.footprint,
            ) {
                return Err(ReservationError::ReuseInterferesWith(other_label));
            }
        }
    }
    Ok(InPlaceReuseCertificate {
        action,
        input,
        output,
        shared_offset: input_placement.offset,
        reused_capacity: output_value.footprint,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn require_execution(
    materialization: &MaterializationIr,
    schedule: &TimedSchedule,
) -> Result<(), ReservationError> {
    if materialization.execution == schedule.execution {
        Ok(())
    } else {
        Err(ReservationError::ExecutionMismatch)
    }
}

fn completed_at(schedule: &TimedSchedule, time: AbstractTime) -> Vec<ActionId> {
    schedule
        .actions
        .iter()
        .filter_map(|action| (action.completion <= time).then_some(action.action))
        .collect()
}

fn allocatable_intervals(profile: &ReservationProfile) -> Vec<ResidenceInterval> {
    profile
        .value_intervals
        .iter()
        .chain(&profile.workspace_intervals)
        .filter(|interval| !interval.is_empty())
        .cloned()
        .collect()
}

fn alignment_map(
    intervals: &[ResidenceInterval],
    requirements: &[AlignmentRequirement],
) -> Result<HashMap<ReservationLabel, u64>, ReservationError> {
    let known: HashSet<_> = intervals.iter().map(|interval| interval.label).collect();
    let mut result = HashMap::new();
    for requirement in requirements {
        if !known.contains(&requirement.label) {
            return Err(ReservationError::UnknownAlignmentLabel(requirement.label));
        }
        if requirement.bytes == 0 || !requirement.bytes.is_power_of_two() {
            return Err(ReservationError::InvalidAlignment {
                label: requirement.label,
                alignment: requirement.bytes,
            });
        }
        if result
            .insert(requirement.label, requirement.bytes)
            .is_some()
        {
            return Err(ReservationError::DuplicateAlignment(requirement.label));
        }
    }
    Ok(result)
}

fn interval_by_label(
    intervals: &[ResidenceInterval],
    label: ReservationLabel,
) -> Option<&ResidenceInterval> {
    intervals.iter().find(|interval| interval.label == label)
}

fn temporal_overlap(left: &ResidenceInterval, right: &ResidenceInterval) -> bool {
    endpoint_after(left.end, right.start) && endpoint_after(right.end, left.start)
}

fn endpoint_after(end: ResidenceEnd, start: AbstractTime) -> bool {
    match end {
        ResidenceEnd::Finite(end) => end > start,
        ResidenceEnd::Retained => true,
    }
}

fn address_overlap(
    left_offset: Bytes,
    left_size: Bytes,
    right_offset: Bytes,
    right_size: Bytes,
) -> bool {
    let left_end = left_offset.0.saturating_add(left_size.0);
    let right_end = right_offset.0.saturating_add(right_size.0);
    left_offset.0 < right_end && right_offset.0 < left_end
}

fn round_up(value: u64, alignment: u64) -> Result<u64, ReservationError> {
    debug_assert!(alignment.is_power_of_two());
    let mask = alignment - 1;
    value
        .checked_add(mask)
        .map(|sum| sum & !mask)
        .ok_or(ReservationError::ByteOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeclaredMaterializedValue;

    fn build(source: &str) -> (ExecutionGraph, MaterializationIr) {
        let ast = ritl_syntax::parse_source(source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let semantics = ritl_semantics::lower(&hir).expect("semantic IR builds");
        let executions = ritl_execution::lower(&hir, &semantics).expect("execution IR builds");
        let graph = executions.graphs[0].clone();
        let materialization = MaterializationIr::from_hir(&hir.materialization_plans[0], &graph)
            .expect("materialization builds");
        (graph, materialization)
    }

    fn durations(values: &[u64]) -> Vec<ActionDuration> {
        values
            .iter()
            .map(|value| ActionDuration::new(*value).expect("positive duration"))
            .collect()
    }

    fn chain_source() -> &'static str {
        include_str!("../../../examples/reservation_chain.ritl")
    }

    #[test]
    fn projected_residual_timed_liveness_uses_slack_exactly_as_in_book() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let (graph, materialization) = build(source);
        let action_durations = durations(&[4, 1, 5, 3, 1, 1]);
        let early = TimedSchedule::from_starts_and_durations(
            &graph,
            &[0, 4, 5, 0, 10, 11].map(AbstractTime),
            &action_durations,
        )
        .expect("earliest schedule");
        let late = TimedSchedule::from_starts_and_durations(
            &graph,
            &[0, 4, 5, 7, 10, 11].map(AbstractTime),
            &action_durations,
        )
        .expect("slack-shifted schedule");

        let early_logical =
            timed_logical_profile(&materialization, &early).expect("timed liveness");
        let late_logical = timed_logical_profile(&materialization, &late).expect("timed liveness");
        assert_eq!(early.makespan, AbstractTime(12));
        assert_eq!(late.makespan, AbstractTime(12));
        assert_eq!(early_logical.logical_peak, Bytes(16 * 1024 * 1024));
        assert_eq!(late_logical.logical_peak, Bytes(12 * 1024 * 1024));

        let early_completion = reservation_profile(
            &materialization,
            &early,
            ReservationPolicy::CompletionTime,
            &[],
        )
        .expect("completion reservation");
        let early_launch =
            reservation_profile(&materialization, &early, ReservationPolicy::LaunchTime, &[])
                .expect("launch reservation");
        let late_launch =
            reservation_profile(&materialization, &late, ReservationPolicy::LaunchTime, &[])
                .expect("launch reservation");
        assert_eq!(
            early_completion.reserved_payload_peak,
            early_logical.logical_peak
        );
        assert_eq!(early_launch.reserved_payload_peak, Bytes(24 * 1024 * 1024));
        assert_eq!(late_launch.reserved_payload_peak, Bytes(20 * 1024 * 1024));
        assert!(early_launch.reserved_payload_peak >= early_launch.logical_peak);
        assert!(late_launch.reserved_payload_peak >= late_launch.logical_peak);
    }

    #[test]
    fn launch_reservation_and_workspace_reproduce_strict_eight_vs_fourteen_gap() {
        let (graph, materialization) = build(chain_source());
        let schedule = TimedSchedule::from_starts_and_durations(
            &graph,
            &[AbstractTime(0), AbstractTime(1)],
            &durations(&[1, 1]),
        )
        .expect("chain schedule");
        let completion = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::CompletionTime,
            &[],
        )
        .expect("completion policy");
        let launch = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::LaunchTime,
            &[],
        )
        .expect("launch policy");
        let with_workspace = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::LaunchTime,
            &[WorkspaceRequirement {
                action: ActionId(1),
                footprint: Bytes(3),
            }],
        )
        .expect("workspace profile");

        assert_eq!(completion.logical_peak, Bytes(8));
        assert_eq!(completion.reserved_payload_peak, Bytes(8));
        assert_eq!(launch.reserved_payload_peak, Bytes(14));
        assert_eq!(with_workspace.reserved_payload_peak, Bytes(14));
        assert_eq!(with_workspace.augmented_reserved_peak, Bytes(17));
        assert!(with_workspace.events.iter().any(|event| {
            event.time == AbstractTime(1)
                && event.workspace_payload == Bytes(3)
                && event.augmented_payload == Bytes(17)
        }));
    }

    #[test]
    fn fixed_address_allocation_is_checked_and_not_overclaimed() {
        let (graph, materialization) = build(chain_source());
        let schedule = TimedSchedule::from_starts_and_durations(
            &graph,
            &[AbstractTime(0), AbstractTime(1)],
            &durations(&[1, 1]),
        )
        .expect("chain schedule");
        let completion = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::CompletionTime,
            &[],
        )
        .expect("completion policy");
        let launch = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::LaunchTime,
            &[],
        )
        .expect("launch policy");

        let completion_allocation =
            construct_fixed_address_allocation(&completion, &[]).expect("allocation");
        let launch_allocation =
            construct_fixed_address_allocation(&launch, &[]).expect("allocation");
        assert_eq!(completion_allocation.arena_footprint, Bytes(8));
        assert_eq!(
            completion_allocation.mathematical_status,
            MathematicalStatus::UpperBound
        );
        assert_eq!(launch_allocation.arena_footprint, Bytes(14));
        assert_eq!(launch_allocation.reserved_peak_lower_bound, Bytes(14));

        let overlap = validate_fixed_address_allocation(
            &launch,
            &[
                RequestedPlacement {
                    label: ReservationLabel::Materialization(MaterializationId(0)),
                    offset: Bytes(0),
                    alignment: 1,
                },
                RequestedPlacement {
                    label: ReservationLabel::Materialization(MaterializationId(1)),
                    offset: Bytes(0),
                    alignment: 1,
                },
            ],
        )
        .expect_err("overlap is illegal");
        assert!(matches!(
            overlap,
            ReservationError::OverlappingPlacements { .. }
        ));
    }

    #[test]
    fn equal_footprint_allocation_and_conditional_last_use_reuse_are_exact() {
        let equal = chain_source().replace("size 6 B", "size 8 B");
        let (graph, materialization) = build(&equal);
        let schedule = TimedSchedule::from_starts_and_durations(
            &graph,
            &[AbstractTime(0), AbstractTime(1)],
            &durations(&[1, 1]),
        )
        .expect("chain schedule");
        let profile = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::CompletionTime,
            &[],
        )
        .expect("completion policy");
        let allocation =
            construct_fixed_address_allocation(&profile, &[]).expect("equal-size allocation");
        assert_eq!(allocation.arena_footprint, Bytes(8));
        assert_eq!(allocation.mathematical_status, MathematicalStatus::Exact);
        assert_eq!(
            allocation
                .placement(ReservationLabel::Materialization(MaterializationId(0)))
                .expect("input placement")
                .offset,
            allocation
                .placement(ReservationLabel::Materialization(MaterializationId(1)))
                .expect("output placement")
                .offset
        );

        let trace = materialization
            .validate_trace(&[ActionId(0), ActionId(1)])
            .expect("serial trace");
        let certificate = certify_last_use_reuse(
            &materialization,
            &trace,
            ActionId(1),
            MaterializationId(0),
            MaterializationId(1),
            &allocation,
            &InPlaceReuseEvidence {
                layout_compatibility_rule: "same scalar layout".to_owned(),
                alias_correct_action_rule: "registered in-place relu".to_owned(),
                evidence_source: EvidenceSource::ExternalProof,
            },
        )
        .expect("all Proposition 2.17 premises hold");
        assert_eq!(certificate.shared_offset, Bytes(0));
        assert_eq!(certificate.reused_capacity, Bytes(8));
    }

    #[test]
    fn last_consumer_is_necessary_but_not_sufficient() {
        let (graph, _) = build(chain_source());
        let materialization = MaterializationIr::new_uncertified_for_debug(
            "negative-reuse",
            graph.id,
            vec![vec![], vec![ActionId(0)]],
            vec![
                DeclaredMaterializedValue {
                    id: MaterializationId(99),
                    name: "shared_input".to_owned(),
                    content: None,
                    producer: None,
                    consumers: vec![ActionId(0), ActionId(1)],
                    footprint: Bytes(8),
                    source: true,
                    terminal_retained: false,
                },
                DeclaredMaterializedValue {
                    id: MaterializationId(99),
                    name: "output".to_owned(),
                    content: None,
                    producer: Some(ActionId(0)),
                    consumers: vec![],
                    footprint: Bytes(8),
                    source: false,
                    terminal_retained: true,
                },
            ],
            Bytes(0),
        )
        .expect("debug materialization");
        let schedule = TimedSchedule::from_starts_and_durations(
            &graph,
            &[AbstractTime(0), AbstractTime(1)],
            &durations(&[1, 1]),
        )
        .expect("chain schedule");
        let profile = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::CompletionTime,
            &[],
        )
        .expect("completion policy");
        let allocation =
            construct_fixed_address_allocation(&profile, &[]).expect("legal allocation");
        let trace = materialization
            .validate_trace(&[ActionId(0), ActionId(1)])
            .expect("serial trace");
        let error = certify_last_use_reuse(
            &materialization,
            &trace,
            ActionId(0),
            MaterializationId(0),
            MaterializationId(1),
            &allocation,
            &InPlaceReuseEvidence {
                layout_compatibility_rule: "compatible".to_owned(),
                alias_correct_action_rule: "proved".to_owned(),
                evidence_source: EvidenceSource::DerivedProof,
            },
        )
        .expect_err("later consumer blocks reuse");
        assert_eq!(
            error,
            ReservationError::ReuseInputHasLaterConsumer(ActionId(1))
        );
    }

    #[test]
    fn schedule_and_policy_preconditions_have_witnesses() {
        let (graph, materialization) = build(chain_source());
        let precedence_error = TimedSchedule::from_starts_and_durations(
            &graph,
            &[AbstractTime(0), AbstractTime(0)],
            &durations(&[1, 1]),
        )
        .expect_err("overlapping chain violates precedence");
        assert!(matches!(
            precedence_error,
            ReservationError::PrecedenceViolation {
                before: ActionId(0),
                after: ActionId(1),
                ..
            }
        ));

        let schedule = TimedSchedule::from_starts_and_durations(
            &graph,
            &[AbstractTime(0), AbstractTime(1)],
            &durations(&[1, 1]),
        )
        .expect("valid schedule");
        let policy_error = reservation_profile(
            &materialization,
            &schedule,
            ReservationPolicy::Explicit(vec![AbstractTime(2), AbstractTime(2)]),
            &[],
        )
        .expect_err("reservation after birth is invalid");
        assert!(matches!(
            policy_error,
            ReservationError::ReservationOutsideProducerInterval {
                value: MaterializationId(0),
                ..
            }
        ));
    }
}
