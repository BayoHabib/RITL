#![forbid(unsafe_code)]
#![allow(
    clippy::match_wildcard_for_single_variants,
    clippy::missing_panics_doc,
    clippy::struct_excessive_bools
)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::num::NonZeroU64;

use ritl_execution::ExecutionGraph;
use ritl_hir::{ActionId, ExecValueId, SlotId};

/// Four-way proof outcome used where a counterexample can disprove a claim.
///
/// Book reference: Chapter 1, Definition 1.11 and Theorem 1.25. `Open` is
/// deliberately distinct from a witnessed counterexample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofStatus<T, C> {
    Proved(T),
    DisprovedWithCounterexample(C),
    Open,
    IllFormed,
}

/// Logical strength of a reported mathematical result.
///
/// Book reference: Chapter 3, Section 3.2 and Chapter 4's decision sandwich.
/// This axis is independent of [`EvidenceSource`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathematicalStatus {
    Exact,
    LowerBound,
    UpperBound,
    Interval,
    Open,
}

/// Provenance of the evidence supporting a mathematical result.
///
/// Book reference: Chapters 4 and 5 (proof ledgers and provenance). Evidence
/// provenance never changes the logical strength of a result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceSource {
    TrustedDefinition,
    DerivedProof,
    ExternalProof,
    Assumption,
    Calibration,
    Measurement,
}

/// Typed exact result with an explicit evidence source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exact<T, W = ()> {
    pub value: T,
    pub witnesses: Vec<W>,
    pub evidence_source: EvidenceSource,
}

/// Typed mathematical lower bound with witnesses and evidence provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LowerBound<T, W = ()> {
    pub value: T,
    pub witnesses: Vec<W>,
    pub evidence_source: EvidenceSource,
}

/// Typed constructed or proved upper bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpperBound<T, W = ()> {
    pub value: T,
    pub witnesses: Vec<W>,
    pub evidence_source: EvidenceSource,
}

/// Typed two-sided result when exactness has not closed the gap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interval<T, W = ()> {
    pub lower: T,
    pub upper: T,
    pub witnesses: Vec<W>,
    pub evidence_source: EvidenceSource,
}

/// Explicitly open result; absence of proof is not falsehood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenResult<W = ()> {
    pub reason: String,
    pub witnesses: Vec<W>,
    pub evidence_source: EvidenceSource,
}

/// Positive abstract action duration used by precedence-only timing.
///
/// Book reference: Chapter 1, Definition 1.36 (weighted critical path).
/// The unit is deliberately abstract and carries no machine interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActionDuration(NonZeroU64);

impl ActionDuration {
    #[must_use]
    pub const fn new(units: u64) -> Option<Self> {
        match NonZeroU64::new(units) {
            Some(units) => Some(Self(units)),
            None => None,
        }
    }

    #[must_use]
    pub const fn units(self) -> u64 {
        self.0.get()
    }
}

/// A maximum-weight precedence chain.
///
/// Book reference: Chapter 1, Definition 1.36.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CriticalPathWitness {
    pub actions: Vec<ActionId>,
    pub total: u64,
}

/// Earliest-start precedence analysis with unlimited overlap and no conflicts.
///
/// Book reference: Chapter 1, Theorem 1.37. This is not a hardware-time
/// prediction and does not represent a general timed schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrecedenceTiming {
    pub earliest_start: Vec<u64>,
    pub earliest_completion: Vec<u64>,
    pub critical_path: CriticalPathWitness,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

/// Latest starts and scheduling slack at a declared target makespan.
///
/// Book reference: Chapter 1, Definition 1.38.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulingSlack {
    pub target: u64,
    pub latest_start: Vec<u64>,
    pub slack: Vec<u64>,
    pub critical_path: CriticalPathWitness,
    pub mathematical_status: MathematicalStatus,
    pub evidence_source: EvidenceSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrecedenceTimingError {
    InvalidPoset(ActionPosetError),
    EmptyActionSet,
    DurationCountMismatch { expected: usize, found: usize },
    ArithmeticOverflow,
    TargetBelowCriticalPath { target: u64, critical_path: u64 },
}

impl fmt::Display for PrecedenceTimingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPoset(error) => write!(f, "invalid action poset: {error:?}"),
            Self::EmptyActionSet => write!(f, "critical path is undefined for an empty action set"),
            Self::DurationCountMismatch { expected, found } => {
                write!(f, "received {found} action durations, expected {expected}")
            }
            Self::ArithmeticOverflow => write!(f, "precedence-time arithmetic overflow"),
            Self::TargetBelowCriticalPath {
                target,
                critical_path,
            } => write!(
                f,
                "target makespan {target} is below critical path {critical_path}"
            ),
        }
    }
}

impl std::error::Error for PrecedenceTimingError {}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AbstractConfiguration {
    pub completed: Vec<bool>,
    pub slots: Vec<Option<ExecValueId>>,
}

impl AbstractConfiguration {
    #[must_use]
    pub fn completed_count(&self) -> usize {
        self.completed.iter().filter(|done| **done).count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafetyCertificate {
    pub explored_configurations: usize,
    pub terminal_configurations: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SafetyFailure {
    MissingActionPrecondition {
        action: ActionId,
        slot: SlotId,
        expected: ExecValueId,
        found: Option<ExecValueId>,
    },
    UndefinedDecoder {
        slot: SlotId,
        expected: ExecValueId,
        found: Option<ExecValueId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafetyCounterexample {
    pub trace_prefix: Vec<ActionId>,
    pub configuration: AbstractConfiguration,
    pub structural_frontier: Vec<ActionId>,
    pub operational_frontier: Vec<ActionId>,
    pub failure: SafetyFailure,
}

/// A checked proof that every reachable local peak is covered by the
/// read/write-independence rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfluenceCertificate {
    pub explored_configurations: usize,
    pub checked_joint_pairs: usize,
}

/// The accesses which make one slot fail the syntactic independence rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndependenceConflict {
    pub slot: SlotId,
    pub left_reads: bool,
    pub left_writes: bool,
    pub right_reads: bool,
    pub right_writes: bool,
}

/// A reachable local peak for which syntactic independence is insufficient.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfluenceOpenWitness {
    pub trace_prefix: Vec<ActionId>,
    pub configuration: AbstractConfiguration,
    pub left: ActionId,
    pub right: ActionId,
    pub conflicts: Vec<IndependenceConflict>,
}

/// Result of the sufficient read/write-independence confluence checker.
///
/// Book reference: Chapter 1, Definition 1.28 and Theorem 1.30. A syntactic
/// conflict yields `Open`, not a claim of non-confluence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfluenceResult {
    Proved(ConfluenceCertificate),
    Unsafe(SafetyCounterexample),
    Open(ConfluenceOpenWitness),
    IllFormed,
}

// Keep descriptive aliases for callers which name the proof boundary rather
// than the particular implementation rule.
pub type ConfluenceConflict = IndependenceConflict;
pub type SlotAccessConflict = IndependenceConflict;
pub type ConfluenceWitness = ConfluenceOpenWitness;
pub type IndependenceWitness = ConfluenceOpenWitness;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TraceCount {
    Exact(u128),
    Overflow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceCountReport {
    pub count: TraceCount,
    pub visited_ideals: usize,
}

/// Canonical execute-once action poset shared by structural analyses.
///
/// Book reference: Chapter 1, Definitions 1.15, 1.18 and 1.24.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionPoset {
    action_ids: Vec<ActionId>,
    predecessors: Vec<Vec<ActionId>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionPosetError {
    InvalidActionIndex,
    CompletedSetLengthMismatch {
        expected: usize,
        found: usize,
    },
    NotOrderIdeal {
        action: ActionId,
        predecessor: ActionId,
    },
    PrecedenceCycle,
}

impl ActionPoset {
    /// Copies the already-validated precedence relation from Execution IR.
    ///
    /// # Errors
    ///
    /// Returns an error if local action IDs or predecessor references are invalid.
    pub fn from_execution(graph: &ExecutionGraph) -> Result<Self, ActionPosetError> {
        let action_ids: Vec<_> = graph.actions.iter().map(|action| action.id).collect();
        if action_ids
            .iter()
            .enumerate()
            .any(|(index, action)| action.0 as usize != index)
        {
            return Err(ActionPosetError::InvalidActionIndex);
        }
        Self::from_parts(action_ids, graph.predecessors.clone())
    }

    /// Constructs a small explicit poset for independent algorithm tests.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid references or a precedence cycle.
    pub fn from_predecessors(predecessors: Vec<Vec<ActionId>>) -> Result<Self, ActionPosetError> {
        let action_ids = (0..predecessors.len())
            .map(|index| {
                u32::try_from(index)
                    .map(ActionId)
                    .map_err(|_| ActionPosetError::InvalidActionIndex)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_parts(action_ids, predecessors)
    }

    fn from_parts(
        action_ids: Vec<ActionId>,
        predecessors: Vec<Vec<ActionId>>,
    ) -> Result<Self, ActionPosetError> {
        if predecessors.len() != action_ids.len()
            || predecessors
                .iter()
                .flatten()
                .any(|action| action.0 as usize >= action_ids.len())
        {
            return Err(ActionPosetError::InvalidActionIndex);
        }
        let candidate = Self {
            action_ids,
            predecessors,
        };
        let mut completed = vec![false; candidate.len()];
        loop {
            let enabled = candidate.frontier_unchecked(&completed);
            if enabled.is_empty() {
                break;
            }
            for action in enabled {
                completed[action.0 as usize] = true;
            }
        }
        if completed.iter().all(|done| *done) {
            Ok(candidate)
        } else {
            Err(ActionPosetError::PrecedenceCycle)
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.action_ids.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.action_ids.is_empty()
    }

    #[must_use]
    pub fn action_ids(&self) -> &[ActionId] {
        &self.action_ids
    }

    #[must_use]
    pub fn predecessors(&self, action: ActionId) -> Option<&[ActionId]> {
        self.predecessors.get(action.0 as usize).map(Vec::as_slice)
    }

    #[must_use]
    pub fn precedes(&self, before: ActionId, after: ActionId) -> bool {
        let mut seen = vec![false; self.len()];
        let mut stack = self
            .predecessors
            .get(after.0 as usize)
            .cloned()
            .unwrap_or_default();
        while let Some(current) = stack.pop() {
            if current == before {
                return true;
            }
            let index = current.0 as usize;
            if index < seen.len() && !seen[index] {
                seen[index] = true;
                if let Some(more) = self.predecessors.get(index) {
                    stack.extend(more.iter().copied());
                }
            }
        }
        false
    }

    /// Validates an order ideal and returns its structural frontier.
    ///
    /// # Errors
    ///
    /// Returns an error for a malformed or non-ideal completed set.
    pub fn frontier(&self, completed: &[bool]) -> Result<Vec<ActionId>, ActionPosetError> {
        self.validate_ideal(completed)?;
        Ok(self.frontier_unchecked(completed))
    }

    /// Validates that a completed bit-vector denotes an order ideal.
    ///
    /// # Errors
    ///
    /// Returns an error for a length mismatch or missing predecessor.
    pub fn validate_ideal(&self, completed: &[bool]) -> Result<(), ActionPosetError> {
        if completed.len() != self.len() {
            return Err(ActionPosetError::CompletedSetLengthMismatch {
                expected: self.len(),
                found: completed.len(),
            });
        }
        for (index, done) in completed.iter().copied().enumerate() {
            if done {
                if let Some(predecessor) = self.predecessors[index]
                    .iter()
                    .find(|pred| !completed[pred.0 as usize])
                {
                    return Err(ActionPosetError::NotOrderIdeal {
                        action: self.action_ids[index],
                        predecessor: *predecessor,
                    });
                }
            }
        }
        Ok(())
    }

    fn frontier_unchecked(&self, completed: &[bool]) -> Vec<ActionId> {
        self.action_ids
            .iter()
            .copied()
            .filter(|action| {
                let index = action.0 as usize;
                !completed[index]
                    && self.predecessors[index]
                        .iter()
                        .all(|pred| completed[pred.0 as usize])
            })
            .collect()
    }
}

/// Computes the exact maximum-weight chain and earliest-start realization of
/// the declared precedence relation.
///
/// Book reference: Chapter 1, Definition 1.36 and Theorem 1.37.
///
/// # Errors
///
/// Returns an error for an invalid execution poset, an empty action set, a
/// duration-count mismatch, or arithmetic overflow.
pub fn precedence_critical_path(
    graph: &ExecutionGraph,
    durations: &[ActionDuration],
) -> Result<PrecedenceTiming, PrecedenceTimingError> {
    let poset = ActionPoset::from_execution(graph).map_err(PrecedenceTimingError::InvalidPoset)?;
    critical_path_on_poset(&poset, durations)
}

/// Computes latest starts and slack for a target makespan no smaller than the
/// precedence-only critical path.
///
/// Book reference: Chapter 1, Definition 1.38.
///
/// # Errors
///
/// Returns an error if critical-path analysis fails or the target is smaller
/// than the critical-path lower bound.
pub fn precedence_scheduling_slack(
    graph: &ExecutionGraph,
    durations: &[ActionDuration],
    target: u64,
) -> Result<SchedulingSlack, PrecedenceTimingError> {
    let poset = ActionPoset::from_execution(graph).map_err(PrecedenceTimingError::InvalidPoset)?;
    scheduling_slack_on_poset(&poset, durations, target)
}

fn critical_path_on_poset(
    poset: &ActionPoset,
    durations: &[ActionDuration],
) -> Result<PrecedenceTiming, PrecedenceTimingError> {
    if poset.is_empty() {
        return Err(PrecedenceTimingError::EmptyActionSet);
    }
    if durations.len() != poset.len() {
        return Err(PrecedenceTimingError::DurationCountMismatch {
            expected: poset.len(),
            found: durations.len(),
        });
    }

    let order = topological_order(poset);
    let mut earliest_start = vec![0_u64; poset.len()];
    let mut earliest_completion = vec![0_u64; poset.len()];
    let mut chain_predecessor = vec![None; poset.len()];

    for action in order {
        let index = action.0 as usize;
        let predecessors =
            poset
                .predecessors(action)
                .ok_or(PrecedenceTimingError::InvalidPoset(
                    ActionPosetError::InvalidActionIndex,
                ))?;
        for predecessor in predecessors {
            let predecessor_completion = earliest_completion[predecessor.0 as usize];
            if predecessor_completion > earliest_start[index] {
                earliest_start[index] = predecessor_completion;
                chain_predecessor[index] = Some(*predecessor);
            }
        }
        earliest_completion[index] = earliest_start[index]
            .checked_add(durations[index].units())
            .ok_or(PrecedenceTimingError::ArithmeticOverflow)?;
    }

    let terminal = poset
        .action_ids()
        .iter()
        .copied()
        .max_by_key(|action| earliest_completion[action.0 as usize])
        .ok_or(PrecedenceTimingError::EmptyActionSet)?;
    let total = earliest_completion[terminal.0 as usize];
    let mut actions = Vec::new();
    let mut cursor = Some(terminal);
    while let Some(action) = cursor {
        actions.push(action);
        cursor = chain_predecessor[action.0 as usize];
    }
    actions.reverse();

    Ok(PrecedenceTiming {
        earliest_start,
        earliest_completion,
        critical_path: CriticalPathWitness { actions, total },
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn scheduling_slack_on_poset(
    poset: &ActionPoset,
    durations: &[ActionDuration],
    target: u64,
) -> Result<SchedulingSlack, PrecedenceTimingError> {
    let timing = critical_path_on_poset(poset, durations)?;
    if target < timing.critical_path.total {
        return Err(PrecedenceTimingError::TargetBelowCriticalPath {
            target,
            critical_path: timing.critical_path.total,
        });
    }

    let mut successors = vec![Vec::new(); poset.len()];
    for action in poset.action_ids() {
        for predecessor in
            poset
                .predecessors(*action)
                .ok_or(PrecedenceTimingError::InvalidPoset(
                    ActionPosetError::InvalidActionIndex,
                ))?
        {
            successors[predecessor.0 as usize].push(*action);
        }
    }

    let order = topological_order(poset);
    let mut latest_start = vec![0_u64; poset.len()];
    for action in order.into_iter().rev() {
        let index = action.0 as usize;
        let latest_completion = successors[index]
            .iter()
            .map(|successor| latest_start[successor.0 as usize])
            .min()
            .unwrap_or(target);
        latest_start[index] = latest_completion
            .checked_sub(durations[index].units())
            .ok_or(PrecedenceTimingError::TargetBelowCriticalPath {
                target,
                critical_path: timing.critical_path.total,
            })?;
    }
    let slack = latest_start
        .iter()
        .zip(&timing.earliest_start)
        .map(|(latest, earliest)| {
            latest
                .checked_sub(*earliest)
                .ok_or(PrecedenceTimingError::TargetBelowCriticalPath {
                    target,
                    critical_path: timing.critical_path.total,
                })
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SchedulingSlack {
        target,
        latest_start,
        slack,
        critical_path: timing.critical_path,
        mathematical_status: MathematicalStatus::Exact,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn topological_order(poset: &ActionPoset) -> Vec<ActionId> {
    let mut completed = vec![false; poset.len()];
    let mut order = Vec::with_capacity(poset.len());
    while order.len() < poset.len() {
        let frontier = poset.frontier_unchecked(&completed);
        if frontier.is_empty() {
            break;
        }
        for action in frontier {
            completed[action.0 as usize] = true;
            order.push(action);
        }
    }
    order
}

/// Returns the structurally enabled frontier of an execution ideal.
///
/// Book reference: Chapter 1, Definition 1.18.
#[must_use]
pub fn structural_frontier(graph: &ExecutionGraph, completed: &[bool]) -> Vec<ActionId> {
    graph
        .actions
        .iter()
        .filter(|action| {
            let index = action.id.0 as usize;
            !completed[index]
                && graph.predecessors[index]
                    .iter()
                    .all(|pred| completed[pred.0 as usize])
        })
        .map(|action| action.id)
        .collect()
}

#[must_use]
pub fn operational_frontier(
    graph: &ExecutionGraph,
    completed: &[bool],
    slots: &[Option<ExecValueId>],
) -> Vec<ActionId> {
    structural_frontier(graph, completed)
        .into_iter()
        .filter(|action_id| action_enabled(graph, *action_id, slots))
        .collect()
}

/// Checks exact local safety over every reachable configuration.
///
/// Book reference: Chapter 1, Theorem 1.25.
#[must_use]
pub fn check_safety(
    graph: &ExecutionGraph,
) -> ProofStatus<SafetyCertificate, SafetyCounterexample> {
    let initial = AbstractConfiguration {
        completed: vec![false; graph.actions.len()],
        slots: graph.initial_tags.clone(),
    };

    let mut queue = VecDeque::new();
    queue.push_back((initial.clone(), Vec::<ActionId>::new()));

    let mut visited = HashSet::new();
    visited.insert(initial);
    let mut terminal_configurations = 0usize;

    while let Some((config, trace)) = queue.pop_front() {
        if config.completed.iter().all(|done| *done) {
            terminal_configurations += 1;
            for requirement in &graph.decoder {
                let found = config.slots[requirement.slot.0 as usize];
                if found != Some(requirement.exec_value) {
                    return ProofStatus::DisprovedWithCounterexample(SafetyCounterexample {
                        trace_prefix: trace,
                        configuration: config,
                        structural_frontier: Vec::new(),
                        operational_frontier: Vec::new(),
                        failure: SafetyFailure::UndefinedDecoder {
                            slot: requirement.slot,
                            expected: requirement.exec_value,
                            found,
                        },
                    });
                }
            }
            continue;
        }

        let structural = structural_frontier(graph, &config.completed);
        let operational = operational_frontier(graph, &config.completed, &config.slots);
        let operational_set: HashSet<_> = operational.iter().copied().collect();

        for action_id in &structural {
            if !operational_set.contains(action_id) {
                let failing_action = *action_id;
                let action = graph
                    .action(failing_action)
                    .expect("frontier action exists");
                let &(slot, expected) = action
                    .preconditions
                    .iter()
                    .find(|(slot, expected)| config.slots[slot.0 as usize] != Some(*expected))
                    .expect("disabled action has a failed precondition");
                let found = config.slots[slot.0 as usize];
                return ProofStatus::DisprovedWithCounterexample(SafetyCounterexample {
                    trace_prefix: trace,
                    configuration: config,
                    structural_frontier: structural,
                    operational_frontier: operational,
                    failure: SafetyFailure::MissingActionPrecondition {
                        action: failing_action,
                        slot,
                        expected,
                        found,
                    },
                });
            }
        }

        for action_id in structural {
            let next = apply_abstract(graph, &config, action_id);
            if visited.insert(next.clone()) {
                let mut next_trace = trace.clone();
                next_trace.push(action_id);
                queue.push_back((next, next_trace));
            }
        }
    }

    ProofStatus::Proved(SafetyCertificate {
        explored_configurations: visited.len(),
        terminal_configurations,
    })
}

fn action_enabled(
    graph: &ExecutionGraph,
    action_id: ActionId,
    slots: &[Option<ExecValueId>],
) -> bool {
    graph
        .action(action_id)
        .expect("action id exists")
        .preconditions
        .iter()
        .all(|(slot, expected)| slots[slot.0 as usize] == Some(*expected))
}

fn apply_abstract(
    graph: &ExecutionGraph,
    config: &AbstractConfiguration,
    action_id: ActionId,
) -> AbstractConfiguration {
    let action = graph.action(action_id).expect("action id exists");
    let mut next = config.clone();
    next.completed[action_id.0 as usize] = true;
    for &(slot, value) in &action.effects {
        next.slots[slot.0 as usize] = Some(value);
    }
    next
}

/// Prove state confluence using the sufficient Core 0.1 read/write
/// independence rule.
///
/// Book reference: Chapter 1, Definition 1.28 and Theorem 1.30.
///
/// Exact slot safety is checked first. A syntactic access conflict leaves the
/// proof open: it is not a counterexample to semantic commutation.
#[must_use]
pub fn check_confluence_by_independence(graph: &ExecutionGraph) -> ConfluenceResult {
    if !graph_has_valid_analysis_indices(graph) {
        return ConfluenceResult::IllFormed;
    }

    let safety_certificate = match check_safety(graph) {
        ProofStatus::Proved(certificate) => certificate,
        ProofStatus::DisprovedWithCounterexample(witness) => {
            return ConfluenceResult::Unsafe(witness);
        }
        ProofStatus::Open | ProofStatus::IllFormed => return ConfluenceResult::IllFormed,
    };

    // A non-empty cyclic precedence graph has no terminal ideal. Lowering
    // rejects such graphs, but keep the public analysis API total for manually
    // constructed ExecutionGraph values as well.
    if !graph.actions.is_empty() && safety_certificate.terminal_configurations == 0 {
        return ConfluenceResult::IllFormed;
    }

    let initial = AbstractConfiguration {
        completed: vec![false; graph.actions.len()],
        slots: graph.initial_tags.clone(),
    };
    let mut queue = VecDeque::new();
    queue.push_back((initial.clone(), Vec::<ActionId>::new()));

    let mut visited = HashSet::new();
    visited.insert(initial);
    let mut checked_joint_pairs = 0usize;

    while let Some((configuration, trace)) = queue.pop_front() {
        let frontier = structural_frontier(graph, &configuration.completed);

        for (left_index, &left) in frontier.iter().enumerate() {
            for &right in &frontier[left_index + 1..] {
                checked_joint_pairs += 1;
                let conflicts = independence_conflicts(graph, left, right);
                if !conflicts.is_empty() {
                    return ConfluenceResult::Open(ConfluenceOpenWitness {
                        trace_prefix: trace,
                        configuration,
                        left,
                        right,
                        conflicts,
                    });
                }
            }
        }

        for action_id in frontier {
            let next = apply_abstract(graph, &configuration, action_id);
            if visited.insert(next.clone()) {
                let mut next_trace = trace.clone();
                next_trace.push(action_id);
                queue.push_back((next, next_trace));
            }
        }
    }

    debug_assert_eq!(visited.len(), safety_certificate.explored_configurations);
    ConfluenceResult::Proved(ConfluenceCertificate {
        explored_configurations: visited.len(),
        checked_joint_pairs,
    })
}

fn independence_conflicts(
    graph: &ExecutionGraph,
    left_id: ActionId,
    right_id: ActionId,
) -> Vec<IndependenceConflict> {
    let left = graph.action(left_id).expect("checked action id exists");
    let right = graph.action(right_id).expect("checked action id exists");
    let left_reads: HashSet<_> = left.preconditions.iter().map(|(slot, _)| *slot).collect();
    let left_writes: HashSet<_> = left.effects.iter().map(|(slot, _)| *slot).collect();
    let right_reads: HashSet<_> = right.preconditions.iter().map(|(slot, _)| *slot).collect();
    let right_writes: HashSet<_> = right.effects.iter().map(|(slot, _)| *slot).collect();

    graph
        .slots
        .iter()
        .filter_map(|slot| {
            let left_reads_slot = left_reads.contains(&slot.id);
            let left_writes_slot = left_writes.contains(&slot.id);
            let right_reads_slot = right_reads.contains(&slot.id);
            let right_writes_slot = right_writes.contains(&slot.id);
            let conflicts = (left_writes_slot && (right_reads_slot || right_writes_slot))
                || (right_writes_slot && (left_reads_slot || left_writes_slot));

            conflicts.then_some(IndependenceConflict {
                slot: slot.id,
                left_reads: left_reads_slot,
                left_writes: left_writes_slot,
                right_reads: right_reads_slot,
                right_writes: right_writes_slot,
            })
        })
        .collect()
}

fn graph_has_valid_analysis_indices(graph: &ExecutionGraph) -> bool {
    let action_count = graph.actions.len();
    let slot_count = graph.slots.len();
    let value_count = graph.exec_values.len();

    graph.initial_tags.len() == slot_count
        && graph.predecessors.len() == action_count
        && graph.actions.iter().enumerate().all(|(index, action)| {
            action.id.0 as usize == index
                && action.preconditions.iter().all(|(slot, value)| {
                    (slot.0 as usize) < slot_count && (value.0 as usize) < value_count
                })
                && action.effects.iter().all(|(slot, value)| {
                    (slot.0 as usize) < slot_count && (value.0 as usize) < value_count
                })
        })
        && graph
            .slots
            .iter()
            .enumerate()
            .all(|(index, slot)| slot.id.0 as usize == index)
        && graph
            .exec_values
            .iter()
            .enumerate()
            .all(|(index, value)| value.id.0 as usize == index)
        && graph
            .predecessors
            .iter()
            .flatten()
            .all(|action| (action.0 as usize) < action_count)
        && graph
            .initial_tags
            .iter()
            .flatten()
            .all(|value| (value.0 as usize) < value_count)
        && graph.decoder.iter().all(|requirement| {
            (requirement.slot.0 as usize) < slot_count
                && (requirement.exec_value.0 as usize) < value_count
        })
}

/// Counts structural traces exactly by memoized recursion over order ideals.
///
/// Book reference: Chapter 1, Proposition 1.23.
#[must_use]
pub fn count_structural_traces(graph: &ExecutionGraph) -> TraceCountReport {
    let initial = vec![false; graph.actions.len()];
    let mut memo: HashMap<Vec<bool>, Option<u128>> = HashMap::new();
    let value = count_from(graph, &initial, &mut memo);
    TraceCountReport {
        count: value.map_or(TraceCount::Overflow, TraceCount::Exact),
        visited_ideals: memo.len(),
    }
}

fn count_from(
    graph: &ExecutionGraph,
    completed: &[bool],
    memo: &mut HashMap<Vec<bool>, Option<u128>>,
) -> Option<u128> {
    if let Some(cached) = memo.get(completed) {
        return *cached;
    }

    let result = if completed.iter().all(|done| *done) {
        Some(1)
    } else {
        let frontier = structural_frontier(graph, completed);
        let mut total = 0u128;
        for action in frontier {
            let mut next = completed.to_vec();
            next[action.0 as usize] = true;
            let count = count_from(graph, &next, memo)?;
            total = total.checked_add(count)?;
        }
        Some(total)
    };

    memo.insert(completed.to_vec(), result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(source: &str) -> ExecutionGraph {
        let ast = ritl_syntax::parse_source(source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let sem = ritl_semantics::lower(&hir).expect("Semantic IR builds");
        let exec = ritl_execution::lower(&hir, &sem).expect("Execution IR builds");
        exec.graphs.into_iter().next().expect("one execution")
    }

    #[test]
    fn projected_residual_is_safe_and_has_four_structural_traces() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let graph = build(source);

        match check_safety(&graph) {
            ProofStatus::Proved(certificate) => {
                assert!(certificate.explored_configurations > 0);
                assert!(certificate.terminal_configurations > 0);
            }
            other => panic!("expected safety proof, got {other:?}"),
        }

        let count = count_structural_traces(&graph);
        assert_eq!(count.count, TraceCount::Exact(4));
    }

    #[test]
    fn projected_residual_matches_book_critical_path_and_slack() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let graph = build(source);
        let durations = [4, 1, 5, 3, 1, 1]
            .map(|units| ActionDuration::new(units).expect("book example durations are positive"));

        let timing = precedence_critical_path(&graph, &durations).expect("valid timing instance");
        assert_eq!(timing.mathematical_status, MathematicalStatus::Exact);
        assert_eq!(timing.evidence_source, EvidenceSource::DerivedProof);
        assert_eq!(timing.critical_path.total, 12);
        assert_eq!(
            timing.critical_path.actions,
            vec![
                ActionId(0),
                ActionId(1),
                ActionId(2),
                ActionId(4),
                ActionId(5)
            ]
        );
        assert_eq!(timing.earliest_start, vec![0, 4, 5, 0, 10, 11]);

        let slack = precedence_scheduling_slack(&graph, &durations, 12).expect("feasible target");
        assert_eq!(slack.latest_start, vec![0, 4, 5, 7, 10, 11]);
        assert_eq!(slack.slack, vec![0, 0, 0, 7, 0, 0]);
        assert_eq!(ActionDuration::new(0), None);
        assert_eq!(
            precedence_scheduling_slack(&graph, &durations, 11),
            Err(PrecedenceTimingError::TargetBelowCriticalPath {
                target: 11,
                critical_path: 12,
            })
        );
    }

    #[test]
    fn projected_residual_is_confluent_by_independence() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let graph = build(source);

        match check_confluence_by_independence(&graph) {
            ConfluenceResult::Proved(certificate) => {
                assert_eq!(certificate.explored_configurations, 10);
                assert_eq!(certificate.checked_joint_pairs, 3);
            }
            other => panic!("expected confluence certificate, got {other:?}"),
        }
    }

    #[test]
    fn write_conflict_leaves_confluence_open() {
        let source = r"
            numerics exact { scalar = real; rounding = exact; fma = allowed; reassociation = allowed; }
            semantic S using exact {
                input x : tensor<f64, [4]>;
                value u : tensor<f64, [4]>;
                value v : tensor<f64, [4]>;
                op f = relu(x) -> u;
                op g = scale(x; alpha = 1.0) -> v;
                observe u;
            }
            execution E for S {
                exec_value ex_x : tensor<f64, [4]>;
                exec_value ex_u : tensor<f64, [4]>;
                exec_value ex_v : tensor<f64, [4]>;
                slot sx : tensor<f64, [4]>;
                slot scratch : tensor<f64, [4]>;
                encode { input x -> sx as ex_x using identity_f64; }
                action F using exact_f64 {
                    read sx as ex_x;
                    call relu(ex_x) -> (scratch as ex_u);
                    implements [f];
                }
                action G using exact_f64 {
                    read sx as ex_x;
                    call scale(ex_x; alpha = 1.0) -> (scratch as ex_v);
                    implements [g];
                }
                decode { sx as ex_x -> output u using identity_f64; }
            }
        ";
        let graph = build(source);

        match check_confluence_by_independence(&graph) {
            ConfluenceResult::Open(witness) => {
                assert!(witness.trace_prefix.is_empty());
                assert_eq!(witness.conflicts.len(), 1);
                let conflict = &witness.conflicts[0];
                assert!(!conflict.left_reads);
                assert!(conflict.left_writes);
                assert!(!conflict.right_reads);
                assert!(conflict.right_writes);
                assert_eq!(graph.slot_name(conflict.slot), "scratch");
            }
            other => panic!("expected open confluence result, got {other:?}"),
        }
    }

    #[test]
    fn unsafe_execution_does_not_apply_confluence_theorem() {
        let source = include_str!("../../../examples/projected_residual_missing_join.ritl");
        let graph = build(source);

        match check_confluence_by_independence(&graph) {
            ConfluenceResult::Unsafe(witness) => {
                assert!(matches!(
                    witness.failure,
                    SafetyFailure::MissingActionPrecondition { .. }
                ));
            }
            other => panic!("expected unsafe confluence prerequisite, got {other:?}"),
        }
    }

    #[test]
    fn missing_join_precedence_is_unsafe() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl")
            .replace("    precedence Cs < J;\n", "");
        let graph = build(&source);

        match check_safety(&graph) {
            ProofStatus::DisprovedWithCounterexample(witness) => {
                assert!(matches!(
                    witness.failure,
                    SafetyFailure::MissingActionPrecondition { .. }
                ));
            }
            other => panic!("expected unsafe witness, got {other:?}"),
        }
    }

    #[test]
    fn destructive_aliasing_is_unsafe() {
        let source = r"
            numerics exact { scalar = real; rounding = exact; fma = allowed; reassociation = allowed; }
            semantic S using exact {
                input x : tensor<f64, [4]>;
                value z : tensor<f64, [4]>;
                value q : tensor<f64, [4]>;
                value y : tensor<f64, [4]>;
                op a = relu(x) -> z;
                op b = scale(x; alpha = 1.0) -> q;
                op j = add(z, q) -> y;
                observe y;
            }
            execution E for S {
                exec_value ex_x : tensor<f64, [4]>;
                exec_value ex_z : tensor<f64, [4]>;
                exec_value ex_q : tensor<f64, [4]>;
                exec_value ex_y : tensor<f64, [4]>;
                slot sx : tensor<f64, [4]>;
                slot sq : tensor<f64, [4]>;
                slot sy : tensor<f64, [4]>;
                encode { input x -> sx as ex_x using identity_f64; }
                action A using exact_f64 {
                    read sx as ex_x;
                    call relu(ex_x) -> (sx as ex_z);
                    implements [a];
                }
                action B using exact_f64 {
                    read sx as ex_x;
                    call scale(ex_x; alpha = 1.0) -> (sq as ex_q);
                    implements [b];
                }
                action J using exact_f64 {
                    read sx as ex_z;
                    read sq as ex_q;
                    call add(ex_z, ex_q) -> (sy as ex_y);
                    implements [j];
                }
                precedence A < J;
                precedence B < J;
                decode { sy as ex_y -> output y using identity_f64; }
            }
        ";
        let graph = build(source);

        match check_safety(&graph) {
            ProofStatus::DisprovedWithCounterexample(witness) => match witness.failure {
                SafetyFailure::MissingActionPrecondition {
                    expected, found, ..
                } => {
                    assert_ne!(found, Some(expected));
                }
                other => panic!("unexpected failure: {other:?}"),
            },
            other => panic!("expected unsafe alias witness, got {other:?}"),
        }
    }
}
