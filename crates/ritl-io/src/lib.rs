#![forbid(unsafe_code)]
#![allow(clippy::too_many_lines)]

//! Exact finite two-level I/O games from Chapter 3.1.
//!
//! This crate minimizes movement over all legal traces of one fixed
//! computation and materialization. It is intentionally separate from the
//! declared-plan movement audit in `ritl-materialization::hierarchy`.

mod analytical;

pub use analytical::*;

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, LowerBound};
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{ActionId, ExecutionModuleId};
use ritl_materialization::{Bytes, MaterializationId, MaterializationIr};

/// One complete value in the fixed I/O instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoValue {
    pub id: MaterializationId,
    pub name: String,
    pub size: Bytes,
    pub source: bool,
    pub observed: bool,
    pub producer: Option<ActionId>,
}

/// One atomic compute action in the fixed I/O instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoAction {
    pub id: ActionId,
    pub name: String,
    /// All strict predecessors under the transitive precedence relation.
    pub predecessors: Vec<ActionId>,
    pub inputs: Vec<MaterializationId>,
    pub outputs: Vec<MaterializationId>,
}

/// Fixed computation/materialization tuple `C=(A,V,In,Out,prec,Vsrc,Vobs,s)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoInstance {
    pub name: String,
    pub execution: ExecutionModuleId,
    pub actions: Vec<IoAction>,
    pub values: Vec<IoValue>,
    pub sources: Vec<MaterializationId>,
    pub observed: Vec<MaterializationId>,
}

/// Explicit canonical boundary conditions used by the Chapter 3.1 game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoBoundaryConditions {
    pub initial_completed: Vec<ActionId>,
    pub initial_fast: Vec<MaterializationId>,
    pub initial_backing: Vec<MaterializationId>,
    pub terminal_completed: Vec<ActionId>,
    pub terminal_fast_required: Vec<MaterializationId>,
    pub terminal_backing_required: Vec<MaterializationId>,
}

/// Public set form of a weighted state `z=(D,F,B)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoLevelState {
    pub completed: Vec<ActionId>,
    pub fast: Vec<MaterializationId>,
    pub backing: Vec<MaterializationId>,
    pub fast_payload: Bytes,
}

/// The two games have distinct public entry points and model identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoGameModel {
    NoRecomputation,
    Recomputation,
}

/// One legal state-graph edge.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IoMove {
    Load(MaterializationId),
    Store(MaterializationId),
    Drop(MaterializationId),
    Compute(ActionId),
}

/// One witnessed transition, including its exact payload weight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoStep {
    pub movement: IoMove,
    pub cost: Bytes,
}

/// A complete shortest-path witness from `z0` to a terminal state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoTraceWitness {
    pub states: Vec<TwoLevelState>,
    pub steps: Vec<IoStep>,
    pub load_payload: Bytes,
    pub store_payload: Bytes,
    pub total_payload: Bytes,
}

/// Statistics of the complete graph reachable from the initial state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateGraphStatistics {
    pub state_count: usize,
    pub edge_count: usize,
}

/// Exact finite optimum and its graph/witness evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactIoResult {
    pub model: IoGameModel,
    pub capacity: Bytes,
    pub boundary_conditions: IoBoundaryConditions,
    pub optimum: Exact<Bytes, IoTraceWitness>,
    pub graph: StateGraphStatistics,
}

/// Content-addressed downstream certificate for one finite exact optimum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactIoCertificate {
    pub core_certificate_id: Digest,
    pub materialization_fingerprint: Digest,
    pub model: IoGameModel,
    pub capacity: Bytes,
    pub boundary_conditions: IoBoundaryConditions,
    pub optimum: Bytes,
    pub graph: StateGraphStatistics,
    pub witness: IoTraceWitness,
    pub certificate_id: Digest,
}

/// Actions attaining the exact atomic-capacity threshold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtomicFootprintWitness {
    pub action: ActionId,
    pub inputs: Vec<MaterializationId>,
    pub outputs: Vec<MaterializationId>,
    pub footprint: Bytes,
}

pub type AtomicCapacityThreshold = Exact<Bytes, AtomicFootprintWitness>;

/// Exact certificate that the canonical complete-object game has no trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtomicCapacityInfeasibility {
    pub model: IoGameModel,
    pub capacity: Bytes,
    pub boundary_conditions: IoBoundaryConditions,
    pub threshold: AtomicCapacityThreshold,
}

/// Finite optimum or the exact `+infinity` case of Definition 3.3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExactIoOutcome {
    Finite(ExactIoResult),
    Infeasible(AtomicCapacityInfeasibility),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompulsoryTrafficWitness {
    pub used_sources: Vec<MaterializationId>,
    pub produced_observations: Vec<MaterializationId>,
}

pub type CompulsoryTrafficLowerBound = LowerBound<Bytes, CompulsoryTrafficWitness>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IoError {
    ExecutionMismatch,
    InvalidAction(ActionId),
    InvalidValue(MaterializationId),
    NonCanonicalAction(ActionId),
    NonCanonicalValue(MaterializationId),
    NonPositiveFootprint(MaterializationId),
    SourceHasProducer(MaterializationId),
    ProducedValueHasNoProducer(MaterializationId),
    InputOutputOverlap {
        action: ActionId,
        value: MaterializationId,
    },
    MalformedInstance(&'static str),
    PrecedenceCycle,
    InitialCapacityExceeded {
        payload: Bytes,
        capacity: Bytes,
    },
    IllegalMove(IoMove),
    IncompleteTrace,
    ResourceLimit {
        limit: usize,
    },
    ByteOverflow,
    CounterOverflow,
    NoTerminalState,
    MissingWitness,
}

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExecutionMismatch => write!(f, "I3001: I/O instance/execution mismatch"),
            Self::InvalidAction(action) => write!(f, "I3002: invalid I/O action {action:?}"),
            Self::InvalidValue(value) => write!(f, "I3003: invalid I/O value {value:?}"),
            Self::NonCanonicalAction(action) => {
                write!(f, "I3004: non-canonical I/O action identity {action:?}")
            }
            Self::NonCanonicalValue(value) => {
                write!(f, "I3005: non-canonical I/O value identity {value:?}")
            }
            Self::NonPositiveFootprint(value) => write!(
                f,
                "I3006: I/O value {value:?} must have a strictly positive payload"
            ),
            Self::SourceHasProducer(value) => {
                write!(f, "I3007: source I/O value {value:?} has a producer")
            }
            Self::ProducedValueHasNoProducer(value) => {
                write!(f, "I3008: non-source I/O value {value:?} has no producer")
            }
            Self::InputOutputOverlap { action, value } => write!(
                f,
                "I3009: action {action:?} both consumes and produces {value:?}"
            ),
            Self::MalformedInstance(reason) => {
                write!(f, "I3010: malformed I/O instance: {reason}")
            }
            Self::PrecedenceCycle => write!(f, "I3011: I/O action precedence is cyclic"),
            Self::InitialCapacityExceeded { payload, capacity } => write!(
                f,
                "I3101: initial fast payload {payload} exceeds capacity {capacity}"
            ),
            Self::IllegalMove(movement) => {
                write!(f, "I3102: illegal I/O move {movement:?}")
            }
            Self::IncompleteTrace => write!(f, "I3103: I/O trace is not terminal"),
            Self::ResourceLimit { limit } => write!(
                f,
                "I4001: exact I/O graph exceeded its {limit}-state resource limit"
            ),
            Self::ByteOverflow => write!(f, "I4002: I/O byte arithmetic overflow"),
            Self::CounterOverflow => write!(f, "I4003: I/O graph counter overflow"),
            Self::NoTerminalState => write!(f, "I4004: no terminal I/O state is reachable"),
            Self::MissingWitness => write!(f, "I4005: exact I/O result has no path witness"),
        }
    }
}

impl std::error::Error for IoError {}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StateBits {
    completed: Vec<bool>,
    fast: Vec<bool>,
    backing: Vec<bool>,
}

#[derive(Clone, Debug)]
struct Edge {
    to: usize,
    movement: IoMove,
    cost: Bytes,
}

impl IoInstance {
    /// Builds Chapter 3.1's fixed I/O tuple from explicit materialization data.
    /// Inputs and outputs come from declared consumers/producers, never from
    /// execution-value incidence.
    ///
    /// # Errors
    ///
    /// Returns an error when identities, precedence, production, or positive
    /// payload requirements are inconsistent.
    pub fn from_materialization(
        execution: &ExecutionGraph,
        materialization: &MaterializationIr,
    ) -> Result<Self, IoError> {
        if execution.id != materialization.execution {
            return Err(IoError::ExecutionMismatch);
        }
        let action_count = execution.actions.len();
        let value_count = materialization.values.len();
        if execution.transitive_precedence.len() != action_count
            || execution
                .transitive_precedence
                .iter()
                .any(|row| row.len() != action_count)
        {
            return Err(IoError::ExecutionMismatch);
        }
        for (index, action) in execution.actions.iter().enumerate() {
            if action.id.0 as usize != index {
                return Err(IoError::NonCanonicalAction(action.id));
            }
        }
        let mut actions = Vec::with_capacity(action_count);
        for action in &execution.actions {
            let mut predecessors = Vec::new();
            for predecessor in &execution.actions {
                if execution.transitive_precedence[predecessor.id.0 as usize][action.id.0 as usize]
                {
                    predecessors.push(predecessor.id);
                }
            }
            actions.push(IoAction {
                id: action.id,
                name: action.name.clone(),
                predecessors,
                inputs: Vec::new(),
                outputs: Vec::new(),
            });
        }
        let mut values = Vec::with_capacity(value_count);
        for (index, value) in materialization.values.iter().enumerate() {
            if value.id.0 as usize != index {
                return Err(IoError::NonCanonicalValue(value.id));
            }
            if value.footprint.0 == 0 {
                return Err(IoError::NonPositiveFootprint(value.id));
            }
            match (value.source, value.producer) {
                (true, Some(_)) => return Err(IoError::SourceHasProducer(value.id)),
                (false, None) => return Err(IoError::ProducedValueHasNoProducer(value.id)),
                _ => {}
            }
            if let Some(producer) = value.producer {
                let output = actions
                    .get_mut(producer.0 as usize)
                    .ok_or(IoError::InvalidAction(producer))?;
                output.outputs.push(value.id);
            }
            for &consumer in &value.consumers {
                let input = actions
                    .get_mut(consumer.0 as usize)
                    .ok_or(IoError::InvalidAction(consumer))?;
                input.inputs.push(value.id);
            }
            values.push(IoValue {
                id: value.id,
                name: value.name.clone(),
                size: value.footprint,
                source: value.source,
                observed: value.terminal_retained,
                producer: value.producer,
            });
        }
        for action in &mut actions {
            action.inputs.sort_unstable();
            action.outputs.sort_unstable();
            if let Some(value) = action
                .inputs
                .iter()
                .find(|value| action.outputs.binary_search(value).is_ok())
            {
                return Err(IoError::InputOutputOverlap {
                    action: action.id,
                    value: *value,
                });
            }
        }
        let sources = values
            .iter()
            .filter(|value| value.source)
            .map(|value| value.id)
            .collect();
        let observed = values
            .iter()
            .filter(|value| value.observed)
            .map(|value| value.id)
            .collect();
        let instance = Self {
            name: format!("{}.io", materialization.name),
            execution: execution.id,
            actions,
            values,
            sources,
            observed,
        };
        instance.validate_structure()?;
        Ok(instance)
    }

    #[must_use]
    pub fn boundary_conditions(&self) -> IoBoundaryConditions {
        IoBoundaryConditions {
            initial_completed: Vec::new(),
            initial_fast: Vec::new(),
            initial_backing: self.sources.clone(),
            terminal_completed: self.actions.iter().map(|action| action.id).collect(),
            terminal_fast_required: Vec::new(),
            terminal_backing_required: self.observed.clone(),
        }
    }

    /// Computes `K_atom=max_a ||In(a) union Out(a)||_s` exactly.
    ///
    /// # Errors
    ///
    /// Returns an error if byte addition overflows.
    pub fn atomic_capacity_threshold(&self) -> Result<AtomicCapacityThreshold, IoError> {
        self.validate_structure()?;
        let mut maximum = Bytes(0);
        let mut witnesses = Vec::new();
        for action in &self.actions {
            let footprint = self.action_footprint(action)?;
            if footprint > maximum {
                maximum = footprint;
                witnesses.clear();
            }
            if footprint == maximum {
                witnesses.push(AtomicFootprintWitness {
                    action: action.id,
                    inputs: action.inputs.clone(),
                    outputs: action.outputs.clone(),
                    footprint,
                });
            }
        }
        Ok(Exact {
            value: maximum,
            witnesses,
            evidence_source: EvidenceSource::DerivedProof,
        })
    }

    /// Compulsory source-load plus produced-observation-store traffic.
    ///
    /// # Errors
    ///
    /// Returns an error if byte addition overflows.
    pub fn compulsory_traffic_lower_bound(&self) -> Result<CompulsoryTrafficLowerBound, IoError> {
        self.validate_structure()?;
        let used_sources = self
            .values
            .iter()
            .filter(|value| {
                value.source
                    && self
                        .actions
                        .iter()
                        .any(|action| action.inputs.contains(&value.id))
            })
            .map(|value| value.id)
            .collect::<Vec<_>>();
        let produced_observations = self
            .observed
            .iter()
            .copied()
            .filter(|id| !self.sources.contains(id))
            .collect::<Vec<_>>();
        let mut total = Bytes(0);
        for id in used_sources.iter().chain(&produced_observations) {
            total = checked_add(total, self.value(*id)?.size)?;
        }
        Ok(LowerBound {
            value: total,
            witnesses: vec![CompulsoryTrafficWitness {
                used_sources,
                produced_observations,
            }],
            evidence_source: EvidenceSource::DerivedProof,
        })
    }

    /// Independently replays a proposed legal trace from the canonical start.
    ///
    /// # Errors
    ///
    /// Returns the first illegal move, overflow, or a nonterminal-trace error.
    pub fn validate_trace(
        &self,
        model: IoGameModel,
        capacity: Bytes,
        movements: &[IoMove],
    ) -> Result<IoTraceWitness, IoError> {
        self.validate_structure()?;
        let mut current = self.initial_state();
        let initial_payload = self.fast_payload(&current)?;
        if initial_payload > capacity {
            return Err(IoError::InitialCapacityExceeded {
                payload: initial_payload,
                capacity,
            });
        }
        let mut states = vec![self.public_state(&current)?];
        let mut steps = Vec::with_capacity(movements.len());
        let mut load_payload = Bytes(0);
        let mut store_payload = Bytes(0);
        for movement in movements {
            let successor = self
                .successors(&current, capacity, model)?
                .into_iter()
                .find(|(_, candidate, _)| candidate == movement)
                .ok_or_else(|| IoError::IllegalMove(movement.clone()))?;
            current = successor.0;
            match movement {
                IoMove::Load(_) => load_payload = checked_add(load_payload, successor.2)?,
                IoMove::Store(_) => store_payload = checked_add(store_payload, successor.2)?,
                IoMove::Drop(_) | IoMove::Compute(_) => {}
            }
            steps.push(IoStep {
                movement: movement.clone(),
                cost: successor.2,
            });
            states.push(self.public_state(&current)?);
        }
        if !self.is_terminal(&current) {
            return Err(IoError::IncompleteTrace);
        }
        Ok(IoTraceWitness {
            states,
            steps,
            load_payload,
            store_payload,
            total_payload: checked_add(load_payload, store_payload)?,
        })
    }

    fn value(&self, id: MaterializationId) -> Result<&IoValue, IoError> {
        self.values
            .get(id.0 as usize)
            .filter(|value| value.id == id)
            .ok_or(IoError::InvalidValue(id))
    }

    pub(crate) fn validate_structure(&self) -> Result<(), IoError> {
        for (index, action) in self.actions.iter().enumerate() {
            if action.id.0 as usize != index {
                return Err(IoError::NonCanonicalAction(action.id));
            }
        }
        for (index, value) in self.values.iter().enumerate() {
            if value.id.0 as usize != index {
                return Err(IoError::NonCanonicalValue(value.id));
            }
            if value.size.0 == 0 {
                return Err(IoError::NonPositiveFootprint(value.id));
            }
            match (value.source, value.producer) {
                (true, Some(_)) => return Err(IoError::SourceHasProducer(value.id)),
                (false, None) => return Err(IoError::ProducedValueHasNoProducer(value.id)),
                _ => {}
            }
        }
        let canonical_sources = self
            .values
            .iter()
            .filter(|value| value.source)
            .map(|value| value.id)
            .collect::<Vec<_>>();
        let canonical_observed = self
            .values
            .iter()
            .filter(|value| value.observed)
            .map(|value| value.id)
            .collect::<Vec<_>>();
        if self.sources != canonical_sources {
            return Err(IoError::MalformedInstance(
                "source boundary does not match value declarations",
            ));
        }
        if self.observed != canonical_observed {
            return Err(IoError::MalformedInstance(
                "observation boundary does not match value declarations",
            ));
        }
        let mut output_count = vec![0usize; self.values.len()];
        let mut indegree = vec![0usize; self.actions.len()];
        let mut successors = vec![Vec::new(); self.actions.len()];
        for action in &self.actions {
            if has_duplicates(&action.predecessors)
                || has_duplicates(&action.inputs)
                || has_duplicates(&action.outputs)
            {
                return Err(IoError::MalformedInstance(
                    "an action list contains duplicate identities",
                ));
            }
            for predecessor in &action.predecessors {
                let predecessor_index = predecessor.0 as usize;
                if predecessor_index >= self.actions.len() {
                    return Err(IoError::InvalidAction(*predecessor));
                }
                if *predecessor == action.id {
                    return Err(IoError::PrecedenceCycle);
                }
                indegree[action.id.0 as usize] = indegree[action.id.0 as usize]
                    .checked_add(1)
                    .ok_or(IoError::CounterOverflow)?;
                successors[predecessor_index].push(action.id.0 as usize);
            }
            for input in &action.inputs {
                self.value(*input)?;
                if action.outputs.contains(input) {
                    return Err(IoError::InputOutputOverlap {
                        action: action.id,
                        value: *input,
                    });
                }
            }
            for output in &action.outputs {
                let value = self.value(*output)?;
                if value.producer != Some(action.id) {
                    return Err(IoError::MalformedInstance(
                        "action output disagrees with its value producer",
                    ));
                }
                output_count[output.0 as usize] = output_count[output.0 as usize]
                    .checked_add(1)
                    .ok_or(IoError::CounterOverflow)?;
            }
        }
        for value in &self.values {
            let expected = usize::from(!value.source);
            if output_count[value.id.0 as usize] != expected {
                return Err(IoError::MalformedInstance(
                    "produced value is not the unique output of its producer",
                ));
            }
        }
        let mut queue = indegree
            .iter()
            .enumerate()
            .filter_map(|(index, degree)| (*degree == 0).then_some(index))
            .collect::<VecDeque<_>>();
        let mut visited = 0usize;
        while let Some(action) = queue.pop_front() {
            visited = visited.checked_add(1).ok_or(IoError::CounterOverflow)?;
            for successor in &successors[action] {
                indegree[*successor] -= 1;
                if indegree[*successor] == 0 {
                    queue.push_back(*successor);
                }
            }
        }
        if visited != self.actions.len() {
            return Err(IoError::PrecedenceCycle);
        }
        Ok(())
    }

    fn action_footprint(&self, action: &IoAction) -> Result<Bytes, IoError> {
        let mut included = vec![false; self.values.len()];
        let mut total = Bytes(0);
        for id in action.inputs.iter().chain(&action.outputs) {
            let index = id.0 as usize;
            if !included
                .get(index)
                .copied()
                .ok_or(IoError::InvalidValue(*id))?
            {
                included[index] = true;
                total = checked_add(total, self.value(*id)?.size)?;
            }
        }
        Ok(total)
    }

    fn initial_state(&self) -> StateBits {
        let mut backing = vec![false; self.values.len()];
        for source in &self.sources {
            backing[source.0 as usize] = true;
        }
        StateBits {
            completed: vec![false; self.actions.len()],
            fast: vec![false; self.values.len()],
            backing,
        }
    }

    fn is_terminal(&self, state: &StateBits) -> bool {
        state.completed.iter().all(|done| *done)
            && self.observed.iter().all(|id| state.backing[id.0 as usize])
    }

    fn fast_payload(&self, state: &StateBits) -> Result<Bytes, IoError> {
        let mut payload = Bytes(0);
        for (index, present) in state.fast.iter().copied().enumerate() {
            if present {
                payload = checked_add(payload, self.values[index].size)?;
            }
        }
        Ok(payload)
    }

    fn public_state(&self, state: &StateBits) -> Result<TwoLevelState, IoError> {
        Ok(TwoLevelState {
            completed: self
                .actions
                .iter()
                .filter(|action| state.completed[action.id.0 as usize])
                .map(|action| action.id)
                .collect(),
            fast: self
                .values
                .iter()
                .filter(|value| state.fast[value.id.0 as usize])
                .map(|value| value.id)
                .collect(),
            backing: self
                .values
                .iter()
                .filter(|value| state.backing[value.id.0 as usize])
                .map(|value| value.id)
                .collect(),
            fast_payload: self.fast_payload(state)?,
        })
    }

    fn successors(
        &self,
        state: &StateBits,
        capacity: Bytes,
        model: IoGameModel,
    ) -> Result<Vec<(StateBits, IoMove, Bytes)>, IoError> {
        let mut result = Vec::new();
        let current_payload = self.fast_payload(state)?;
        for value in &self.values {
            let index = value.id.0 as usize;
            if state.backing[index]
                && !state.fast[index]
                && checked_add(current_payload, value.size)? <= capacity
            {
                let mut next = state.clone();
                next.fast[index] = true;
                result.push((next, IoMove::Load(value.id), value.size));
            }
        }
        for value in &self.values {
            let index = value.id.0 as usize;
            if state.fast[index] && !state.backing[index] {
                let mut next = state.clone();
                next.backing[index] = true;
                result.push((next, IoMove::Store(value.id), value.size));
            }
        }
        for value in &self.values {
            let index = value.id.0 as usize;
            if state.fast[index] {
                let mut next = state.clone();
                next.fast[index] = false;
                result.push((next, IoMove::Drop(value.id), Bytes(0)));
            }
        }
        for action in &self.actions {
            let action_index = action.id.0 as usize;
            if model == IoGameModel::NoRecomputation && state.completed[action_index] {
                continue;
            }
            if !action
                .predecessors
                .iter()
                .all(|id| state.completed[id.0 as usize])
                || !action.inputs.iter().all(|id| state.fast[id.0 as usize])
            {
                continue;
            }
            let mut next_payload = current_payload;
            for output in &action.outputs {
                if !state.fast[output.0 as usize] {
                    next_payload = checked_add(next_payload, self.value(*output)?.size)?;
                }
            }
            if next_payload <= capacity {
                let mut next = state.clone();
                next.completed[action_index] = true;
                for output in &action.outputs {
                    next.fast[output.0 as usize] = true;
                }
                result.push((next, IoMove::Compute(action.id), Bytes(0)));
            }
        }
        Ok(result)
    }
}

/// Solves the exact no-recomputation game.
///
/// # Errors
///
/// Returns an explicit resource-limit or arithmetic error; it never reports a
/// guessed optimum.
pub fn exact_io_no_recomputation(
    instance: &IoInstance,
    capacity: Bytes,
    max_states: usize,
) -> Result<ExactIoOutcome, IoError> {
    solve_exact(instance, capacity, max_states, IoGameModel::NoRecomputation)
}

/// Solves the distinct recomputation game. Repeated deterministic compute
/// moves revalidate the same logical outputs and do not clear `D`.
///
/// # Errors
///
/// Returns an explicit resource-limit or arithmetic error; it never reports a
/// guessed optimum.
pub fn exact_io_with_recomputation(
    instance: &IoInstance,
    capacity: Bytes,
    max_states: usize,
) -> Result<ExactIoOutcome, IoError> {
    solve_exact(instance, capacity, max_states, IoGameModel::Recomputation)
}

/// Commits a finite exact optimum to the existing Core/materialization
/// identity chain without mutating either upstream identity.
///
/// # Errors
///
/// Returns an error if the exact result has no path witness or if a graph
/// count cannot be represented canonically.
pub fn certify_exact_io(
    core_certificate_id: Digest,
    materialization_fingerprint: Digest,
    result: &ExactIoResult,
) -> Result<ExactIoCertificate, IoError> {
    let witness = result
        .optimum
        .witnesses
        .first()
        .cloned()
        .ok_or(IoError::MissingWitness)?;
    let mut canonical = CanonicalBytes::new("ritl.exact-io-certificate.v1");
    canonical.field_digest("core_certificate", core_certificate_id);
    canonical.field_digest("materialization", materialization_fingerprint);
    canonical.field_u64("model", model_code(result.model));
    canonical.field_u64("capacity", result.capacity.0);
    hash_boundaries(&mut canonical, &result.boundary_conditions)?;
    canonical.field_u64("optimum", result.optimum.value.0);
    canonical.field_u64(
        "state_count",
        u64::try_from(result.graph.state_count).map_err(|_| IoError::CounterOverflow)?,
    );
    canonical.field_u64(
        "edge_count",
        u64::try_from(result.graph.edge_count).map_err(|_| IoError::CounterOverflow)?,
    );
    canonical.field_u64("load_payload", witness.load_payload.0);
    canonical.field_u64("store_payload", witness.store_payload.0);
    canonical.field_u64(
        "step_count",
        u64::try_from(witness.steps.len()).map_err(|_| IoError::CounterOverflow)?,
    );
    for step in &witness.steps {
        let (kind, id) = move_code(&step.movement);
        canonical.field_u64("move_kind", kind);
        canonical.field_u64("move_id", id);
        canonical.field_u64("move_cost", step.cost.0);
    }
    canonical.field_u64(
        "witness_state_count",
        u64::try_from(witness.states.len()).map_err(|_| IoError::CounterOverflow)?,
    );
    for state in &witness.states {
        hash_ids(&mut canonical, "completed", &state.completed)?;
        hash_ids(&mut canonical, "fast", &state.fast)?;
        hash_ids(&mut canonical, "backing", &state.backing)?;
        canonical.field_u64("fast_payload", state.fast_payload.0);
    }
    let certificate_id = canonical.finish();
    Ok(ExactIoCertificate {
        core_certificate_id,
        materialization_fingerprint,
        model: result.model,
        capacity: result.capacity,
        boundary_conditions: result.boundary_conditions.clone(),
        optimum: result.optimum.value,
        graph: result.graph,
        witness,
        certificate_id,
    })
}

fn solve_exact(
    instance: &IoInstance,
    capacity: Bytes,
    max_states: usize,
    model: IoGameModel,
) -> Result<ExactIoOutcome, IoError> {
    let threshold = instance.atomic_capacity_threshold()?;
    let boundary_conditions = instance.boundary_conditions();
    if capacity < threshold.value {
        return Ok(ExactIoOutcome::Infeasible(AtomicCapacityInfeasibility {
            model,
            capacity,
            boundary_conditions,
            threshold,
        }));
    }
    if max_states == 0 {
        return Err(IoError::ResourceLimit { limit: max_states });
    }

    let initial = instance.initial_state();
    let initial_payload = instance.fast_payload(&initial)?;
    if initial_payload > capacity {
        return Err(IoError::InitialCapacityExceeded {
            payload: initial_payload,
            capacity,
        });
    }
    let mut states = vec![initial.clone()];
    let mut indices = HashMap::from([(initial, 0usize)]);
    let mut adjacency = vec![Vec::<Edge>::new()];
    let mut queue = VecDeque::from([0usize]);
    let mut edge_count = 0usize;

    while let Some(from) = queue.pop_front() {
        for (next, movement, cost) in instance.successors(&states[from], capacity, model)? {
            let to = if let Some(existing) = indices.get(&next) {
                *existing
            } else {
                if states.len() >= max_states {
                    return Err(IoError::ResourceLimit { limit: max_states });
                }
                let index = states.len();
                indices.insert(next.clone(), index);
                states.push(next);
                adjacency.push(Vec::new());
                queue.push_back(index);
                index
            };
            adjacency[from].push(Edge { to, movement, cost });
            edge_count = edge_count.checked_add(1).ok_or(IoError::CounterOverflow)?;
        }
    }

    let mut distance = vec![None::<Bytes>; states.len()];
    let mut predecessor = vec![None::<(usize, IoMove, Bytes)>; states.len()];
    let mut heap = BinaryHeap::new();
    distance[0] = Some(Bytes(0));
    heap.push((Reverse(0u64), Reverse(0usize)));
    let mut terminal = None;

    while let Some((Reverse(queued_distance), Reverse(state_index))) = heap.pop() {
        if distance[state_index] != Some(Bytes(queued_distance)) {
            continue;
        }
        if instance.is_terminal(&states[state_index]) {
            terminal = Some(state_index);
            break;
        }
        for edge in &adjacency[state_index] {
            let candidate = checked_add(Bytes(queued_distance), edge.cost)?;
            if distance[edge.to].is_none_or(|current| candidate < current) {
                distance[edge.to] = Some(candidate);
                predecessor[edge.to] = Some((state_index, edge.movement.clone(), edge.cost));
                heap.push((Reverse(candidate.0), Reverse(edge.to)));
            }
        }
    }
    let terminal = terminal.ok_or(IoError::NoTerminalState)?;
    let optimum = distance[terminal].ok_or(IoError::NoTerminalState)?;
    let witness = reconstruct_witness(instance, &states, &predecessor, terminal)?;
    debug_assert_eq!(witness.total_payload, optimum);
    Ok(ExactIoOutcome::Finite(ExactIoResult {
        model,
        capacity,
        boundary_conditions,
        optimum: Exact {
            value: optimum,
            witnesses: vec![witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
        graph: StateGraphStatistics {
            state_count: states.len(),
            edge_count,
        },
    }))
}

fn reconstruct_witness(
    instance: &IoInstance,
    states: &[StateBits],
    predecessor: &[Option<(usize, IoMove, Bytes)>],
    terminal: usize,
) -> Result<IoTraceWitness, IoError> {
    let mut state_indices = vec![terminal];
    let mut steps = Vec::new();
    let mut cursor = terminal;
    while cursor != 0 {
        let (previous, movement, cost) = predecessor[cursor]
            .clone()
            .ok_or(IoError::NoTerminalState)?;
        steps.push(IoStep { movement, cost });
        state_indices.push(previous);
        cursor = previous;
    }
    steps.reverse();
    state_indices.reverse();
    let public_states = state_indices
        .into_iter()
        .map(|index| instance.public_state(&states[index]))
        .collect::<Result<Vec<_>, _>>()?;
    let mut load_payload = Bytes(0);
    let mut store_payload = Bytes(0);
    for step in &steps {
        match step.movement {
            IoMove::Load(_) => load_payload = checked_add(load_payload, step.cost)?,
            IoMove::Store(_) => store_payload = checked_add(store_payload, step.cost)?,
            IoMove::Drop(_) | IoMove::Compute(_) => {}
        }
    }
    Ok(IoTraceWitness {
        states: public_states,
        steps,
        load_payload,
        store_payload,
        total_payload: checked_add(load_payload, store_payload)?,
    })
}

fn checked_add(left: Bytes, right: Bytes) -> Result<Bytes, IoError> {
    left.0
        .checked_add(right.0)
        .map(Bytes)
        .ok_or(IoError::ByteOverflow)
}

fn model_code(model: IoGameModel) -> u64 {
    match model {
        IoGameModel::NoRecomputation => 0,
        IoGameModel::Recomputation => 1,
    }
}

fn move_code(movement: &IoMove) -> (u64, u64) {
    match movement {
        IoMove::Load(id) => (0, u64::from(id.0)),
        IoMove::Store(id) => (1, u64::from(id.0)),
        IoMove::Drop(id) => (2, u64::from(id.0)),
        IoMove::Compute(id) => (3, u64::from(id.0)),
    }
}

fn hash_boundaries(
    canonical: &mut CanonicalBytes,
    boundaries: &IoBoundaryConditions,
) -> Result<(), IoError> {
    hash_ids(
        canonical,
        "initial_completed",
        &boundaries.initial_completed,
    )?;
    hash_ids(canonical, "initial_fast", &boundaries.initial_fast)?;
    hash_ids(canonical, "initial_backing", &boundaries.initial_backing)?;
    hash_ids(
        canonical,
        "terminal_completed",
        &boundaries.terminal_completed,
    )?;
    hash_ids(
        canonical,
        "terminal_fast_required",
        &boundaries.terminal_fast_required,
    )?;
    hash_ids(
        canonical,
        "terminal_backing_required",
        &boundaries.terminal_backing_required,
    )
}

trait CanonicalId {
    fn canonical_id(self) -> u64;
}

impl CanonicalId for ActionId {
    fn canonical_id(self) -> u64 {
        u64::from(self.0)
    }
}

impl CanonicalId for MaterializationId {
    fn canonical_id(self) -> u64 {
        u64::from(self.0)
    }
}

fn hash_ids<T: CanonicalId + Copy>(
    canonical: &mut CanonicalBytes,
    name: &str,
    ids: &[T],
) -> Result<(), IoError> {
    canonical.field_u64(
        &format!("{name}_count"),
        u64::try_from(ids.len()).map_err(|_| IoError::CounterOverflow)?,
    );
    for id in ids {
        canonical.field_u64(name, id.canonical_id());
    }
    Ok(())
}

fn has_duplicates<T: Ord + Copy>(values: &[T]) -> bool {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted.windows(2).any(|pair| pair[0] == pair[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    type ValueSpec<'a> = (&'a str, u64, Option<u32>, &'a [u32], bool);

    fn instance(predecessors: &[&[u32]], values: &[ValueSpec<'_>]) -> IoInstance {
        let mut actions = predecessors
            .iter()
            .enumerate()
            .map(|(index, predecessors)| IoAction {
                id: ActionId(u32::try_from(index).expect("small test action index")),
                name: format!("a{index}"),
                predecessors: predecessors.iter().copied().map(ActionId).collect(),
                inputs: Vec::new(),
                outputs: Vec::new(),
            })
            .collect::<Vec<_>>();
        let mut io_values = Vec::new();
        for (index, (name, size, producer, consumers, observed)) in values.iter().enumerate() {
            let id = MaterializationId(u32::try_from(index).expect("small test value index"));
            if let Some(producer) = producer {
                actions[*producer as usize].outputs.push(id);
            }
            for consumer in *consumers {
                actions[*consumer as usize].inputs.push(id);
            }
            io_values.push(IoValue {
                id,
                name: (*name).to_owned(),
                size: Bytes(*size),
                source: producer.is_none(),
                observed: *observed,
                producer: producer.map(ActionId),
            });
        }
        let sources = io_values
            .iter()
            .filter(|value| value.source)
            .map(|value| value.id)
            .collect();
        let observed = io_values
            .iter()
            .filter(|value| value.observed)
            .map(|value| value.id)
            .collect();
        IoInstance {
            name: "test.io".to_owned(),
            execution: ExecutionModuleId(0),
            actions,
            values: io_values,
            sources,
            observed,
        }
    }

    fn finite(outcome: ExactIoOutcome) -> ExactIoResult {
        match outcome {
            ExactIoOutcome::Finite(result) => result,
            ExactIoOutcome::Infeasible(_) => panic!("expected finite optimum"),
        }
    }

    #[test]
    fn weighted_chain_shortest_path_is_compulsory_traffic() {
        let io = instance(
            &[&[], &[0]],
            &[
                ("x", 4, None, &[0], false),
                ("y", 6, Some(0), &[1], false),
                ("z", 3, Some(1), &[], true),
            ],
        );
        let result = finite(exact_io_no_recomputation(&io, Bytes(10), 100_000).unwrap());
        assert_eq!(result.optimum.value, Bytes(7));
        assert!(result.graph.state_count > 1);
        assert!(result.graph.edge_count >= result.optimum.witnesses[0].steps.len());
        let movements = result.optimum.witnesses[0]
            .steps
            .iter()
            .map(|step| step.movement.clone())
            .collect::<Vec<_>>();
        let replay = io
            .validate_trace(IoGameModel::NoRecomputation, Bytes(10), &movements)
            .unwrap();
        assert_eq!(replay.total_payload, Bytes(7));
        assert_eq!(replay.load_payload, Bytes(4));
        assert_eq!(replay.store_payload, Bytes(3));
        let first = certify_exact_io(Digest::ZERO, Digest([1; 32]), &result).unwrap();
        let repeated = certify_exact_io(Digest::ZERO, Digest([1; 32]), &result).unwrap();
        let changed_materialization =
            certify_exact_io(Digest::ZERO, Digest([2; 32]), &result).unwrap();
        assert_eq!(first.certificate_id, repeated.certificate_id);
        assert_ne!(first.certificate_id, changed_materialization.certificate_id);
    }

    #[test]
    fn atomic_threshold_is_exact_and_witnessed() {
        let io = instance(
            &[&[], &[0]],
            &[
                ("x", 4, None, &[0], false),
                ("y", 6, Some(0), &[1], false),
                ("z", 3, Some(1), &[], true),
            ],
        );
        let threshold = io.atomic_capacity_threshold().unwrap();
        assert_eq!(threshold.value, Bytes(10));
        assert_eq!(threshold.witnesses[0].action, ActionId(0));
        let outcome = exact_io_no_recomputation(&io, Bytes(9), 100).unwrap();
        match outcome {
            ExactIoOutcome::Infeasible(certificate) => {
                assert_eq!(certificate.capacity, Bytes(9));
                assert_eq!(certificate.threshold.value, Bytes(10));
            }
            ExactIoOutcome::Finite(_) => panic!("below-threshold game must be infeasible"),
        }
    }

    #[test]
    fn textbook_diamond_has_six_and_four_word_capacity_cases() {
        let io = instance(
            &[&[], &[], &[0, 1]],
            &[
                ("a", 1, None, &[0], false),
                ("b", 1, None, &[0, 1], false),
                ("c", 1, None, &[1], false),
                ("u", 1, Some(0), &[2], false),
                ("v", 1, Some(1), &[2], false),
                ("y", 1, Some(2), &[], true),
            ],
        );
        let at_three = finite(exact_io_no_recomputation(&io, Bytes(3), 1_000_000).unwrap());
        let at_four = finite(exact_io_no_recomputation(&io, Bytes(4), 1_000_000).unwrap());
        assert_eq!(io.atomic_capacity_threshold().unwrap().value, Bytes(3));
        assert_eq!(at_three.optimum.value, Bytes(6));
        assert_eq!(at_four.optimum.value, Bytes(4));
    }

    #[test]
    fn recomputation_is_a_distinct_game_and_can_strictly_help() {
        let io = instance(
            &[&[], &[0], &[0, 1], &[0, 1, 2]],
            &[
                ("x", 1, None, &[0], false),
                ("p", 4, Some(0), &[1, 3], false),
                ("u", 4, Some(1), &[2], false),
                ("v", 4, Some(2), &[3], false),
                ("z", 1, Some(3), &[], true),
            ],
        );
        let no_recomputation = finite(exact_io_no_recomputation(&io, Bytes(9), 1_000_000).unwrap());
        let recomputation = finite(exact_io_with_recomputation(&io, Bytes(9), 1_000_000).unwrap());
        assert_eq!(no_recomputation.optimum.value, Bytes(10));
        assert_eq!(recomputation.optimum.value, Bytes(2));
        assert_eq!(no_recomputation.model, IoGameModel::NoRecomputation);
        assert_eq!(recomputation.model, IoGameModel::Recomputation);
        let compute_a_count = recomputation.optimum.witnesses[0]
            .steps
            .iter()
            .filter(|step| step.movement == IoMove::Compute(ActionId(0)))
            .count();
        assert_eq!(compute_a_count, 2);
    }

    #[test]
    fn exact_search_reports_resource_limit_instead_of_guessing() {
        let io = instance(
            &[&[]],
            &[("x", 1, None, &[0], false), ("y", 1, Some(0), &[], true)],
        );
        assert_eq!(
            exact_io_no_recomputation(&io, Bytes(2), 1),
            Err(IoError::ResourceLimit { limit: 1 })
        );
    }

    #[test]
    fn compulsory_bound_counts_used_sources_and_produced_observations() {
        let io = instance(
            &[&[]],
            &[
                ("used", 2, None, &[0], false),
                ("unused", 7, None, &[], false),
                ("out", 3, Some(0), &[], true),
            ],
        );
        let lower = io.compulsory_traffic_lower_bound().unwrap();
        assert_eq!(lower.value, Bytes(5));
        assert_eq!(lower.evidence_source, EvidenceSource::DerivedProof);
    }

    #[test]
    fn shortest_path_is_deterministic() {
        let io = instance(
            &[&[], &[]],
            &[
                ("x", 1, None, &[0, 1], false),
                ("y", 1, Some(0), &[], true),
                ("z", 1, Some(1), &[], true),
            ],
        );
        let first = finite(exact_io_no_recomputation(&io, Bytes(3), 100_000).unwrap());
        let second = finite(exact_io_no_recomputation(&io, Bytes(3), 100_000).unwrap());
        assert_eq!(first, second);
    }

    #[test]
    fn malformed_public_instance_is_rejected_without_search() {
        let mut io = instance(
            &[&[]],
            &[("x", 1, None, &[0], false), ("y", 1, Some(0), &[], true)],
        );
        io.actions[0].predecessors.push(ActionId(0));
        assert_eq!(
            exact_io_no_recomputation(&io, Bytes(2), 100),
            Err(IoError::PrecedenceCycle)
        );
    }

    #[test]
    fn textbook_residual_optimum_is_twelve_mib_at_sixteen_mib() {
        let source = include_str!("../../../examples/io_residual_exact.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let graph = &executions.graphs[0];
        let materialization =
            MaterializationIr::from_hir(&hir.materialization_plans[0], graph).unwrap();
        let io = IoInstance::from_materialization(graph, &materialization).unwrap();
        let mib = 1_048_576;
        let result = finite(exact_io_no_recomputation(&io, Bytes(16 * mib), 1_000_000).unwrap());
        assert_eq!(
            io.atomic_capacity_threshold().unwrap().value,
            Bytes(16 * mib)
        );
        assert_eq!(result.optimum.value, Bytes(12 * mib));
        assert_eq!(result.optimum.witnesses[0].load_payload, Bytes(8 * mib));
        assert_eq!(result.optimum.witnesses[0].store_payload, Bytes(4 * mib));
    }
}
