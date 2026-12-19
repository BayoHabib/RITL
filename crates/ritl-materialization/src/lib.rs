#![forbid(unsafe_code)]

mod hierarchy;
mod reservation;

pub use hierarchy::*;
pub use reservation::*;

use std::collections::HashMap;
use std::fmt;

use ritl_analysis::{ActionPoset, ActionPosetError, EvidenceSource, LowerBound};
use ritl_diagnostics::Diagnostic;
use ritl_execution::ExecutionGraph;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{ActionId, ExecValueId, ExecutionModuleId, MaterializationPlanHir, TensorSignature};

/// Debug-only identity used by the legacy, auto-derived incidence model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UncertifiedMaterializedValueId(pub u32);

/// Debug-only object inferred from execution incidence. This is not a declared
/// materialization and cannot support a certified resource result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UncertifiedMaterializedValue {
    pub id: UncertifiedMaterializedValueId,
    pub execution_value: ExecValueId,
    pub footprint_bytes: u128,
    pub source: bool,
    pub terminally_retained: bool,
    pub producer: Option<ActionId>,
    pub consumers: Vec<ActionId>,
}

/// Legacy auto-derived debug model.
///
/// It is deliberately named `Uncertified`: only [`MaterializationIr`] built
/// from an explicit source declaration represents the normative 2A tuple.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UncertifiedExecutionIncidenceModel {
    pub execution: ExecutionModuleId,
    pub values: Vec<UncertifiedMaterializedValue>,
    action_count: usize,
    action_ids: Vec<ActionId>,
    predecessors: Vec<Vec<ActionId>>,
    by_execution_value: Vec<Option<UncertifiedMaterializedValueId>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaterializationError {
    FootprintCountMismatch {
        expected: usize,
        found: usize,
    },
    InvalidExecutionIndex,
    UnsupportedDenseElement {
        value: ExecValueId,
        element: String,
    },
    DenseFootprintOverflow {
        value: ExecValueId,
    },
    MultipleProducers {
        value: ExecValueId,
        first: ActionId,
        second: ActionId,
    },
    SourceIsProduced {
        value: ExecValueId,
        producer: ActionId,
    },
    MissingProducer {
        value: ExecValueId,
    },
    ImplicitActionInput {
        action: ActionId,
        value: ExecValueId,
    },
    ProducerDoesNotPrecedeConsumer {
        value: ExecValueId,
        producer: ActionId,
        consumer: ActionId,
    },
    CompletedVectorLengthMismatch {
        expected: usize,
        found: usize,
    },
    NotAnOrderIdeal {
        action: ActionId,
        missing_predecessor: ActionId,
    },
    TraceLengthMismatch {
        expected: usize,
        found: usize,
    },
    TraceRepeatsAction {
        action: ActionId,
    },
    TraceActionNotEnabled {
        action: ActionId,
    },
    PayloadOverflow,
}

impl fmt::Display for MaterializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FootprintCountMismatch { expected, found } => write!(
                f,
                "declared footprint count is {found}, expected {expected} execution values"
            ),
            Self::InvalidExecutionIndex => {
                write!(f, "execution graph contains inconsistent local identifiers")
            }
            Self::UnsupportedDenseElement { value, element } => write!(
                f,
                "execution value {value:?} has unsupported dense element type `{element}`"
            ),
            Self::DenseFootprintOverflow { value } => write!(
                f,
                "dense unpadded footprint overflows u128 for execution value {value:?}"
            ),
            Self::MultipleProducers {
                value,
                first,
                second,
            } => write!(
                f,
                "execution value {value:?} is produced by both {first:?} and {second:?}"
            ),
            Self::SourceIsProduced { value, producer } => write!(
                f,
                "source execution value {value:?} is also produced by action {producer:?}"
            ),
            Self::MissingProducer { value } => {
                write!(f, "non-source execution value {value:?} has no producing action")
            }
            Self::ImplicitActionInput { action, value } => write!(
                f,
                "action {action:?} passes execution value {value:?} without a declared read"
            ),
            Self::ProducerDoesNotPrecedeConsumer {
                value,
                producer,
                consumer,
            } => write!(
                f,
                "producer {producer:?} of execution value {value:?} does not precede consumer {consumer:?}"
            ),
            Self::CompletedVectorLengthMismatch { expected, found } => write!(
                f,
                "completed-action vector has length {found}, expected {expected}"
            ),
            Self::NotAnOrderIdeal {
                action,
                missing_predecessor,
            } => write!(
                f,
                "completed set contains {action:?} without predecessor {missing_predecessor:?}"
            ),
            Self::TraceLengthMismatch { expected, found } => {
                write!(f, "trace has length {found}, expected {expected}")
            }
            Self::TraceRepeatsAction { action } => {
                write!(f, "trace executes action {action:?} more than once")
            }
            Self::TraceActionNotEnabled { action } => {
                write!(f, "trace selects structurally disabled action {action:?}")
            }
            Self::PayloadOverflow => write!(f, "logical live payload overflows u128"),
        }
    }
}

impl std::error::Error for MaterializationError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveSet {
    pub values: Vec<UncertifiedMaterializedValueId>,
    pub payload_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceLivenessReport {
    pub trace: Vec<ActionId>,
    pub live_payload_by_cut: Vec<u128>,
    pub peak_live_payload_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinimumSequentialPeak {
    pub peak_live_payload_bytes: u128,
    pub local_lower_bound_bytes: u128,
    pub optimal_trace: Vec<ActionId>,
    pub live_payload_by_cut: Vec<u128>,
    pub visited_ideals: usize,
}

impl UncertifiedExecutionIncidenceModel {
    /// Build a materialization instance from one explicit footprint per
    /// execution value. Unused declarations are omitted from the incidence
    /// layer, while every read, produced, encoded, or decoded value is kept.
    ///
    /// # Errors
    ///
    /// Returns an error when identifiers or footprint counts are inconsistent,
    /// incidence is incomplete, production is not unique, or a producer does
    /// not precede every consumer.
    #[allow(clippy::too_many_lines)]
    pub fn uncertified_from_execution_incidence(
        graph: &ExecutionGraph,
        footprints: &[u128],
    ) -> Result<Self, MaterializationError> {
        validate_execution_indices(graph)?;
        if footprints.len() != graph.exec_values.len() {
            return Err(MaterializationError::FootprintCountMismatch {
                expected: graph.exec_values.len(),
                found: footprints.len(),
            });
        }

        let value_count = graph.exec_values.len();
        let mut included = vec![false; value_count];
        let mut source = vec![false; value_count];
        let mut terminal = vec![false; value_count];
        let mut producer = vec![None; value_count];
        let mut consumers = vec![Vec::<ActionId>::new(); value_count];

        for binding in &graph.encoder {
            let index = binding.exec_value.0 as usize;
            included[index] = true;
            source[index] = true;
        }
        for decoder in &graph.decoder {
            let index = decoder.exec_value.0 as usize;
            included[index] = true;
            terminal[index] = true;
        }

        for action in &graph.actions {
            for &argument in &action.call_args {
                if !action
                    .preconditions
                    .iter()
                    .any(|(_, value)| *value == argument)
                {
                    return Err(MaterializationError::ImplicitActionInput {
                        action: action.id,
                        value: argument,
                    });
                }
            }
            for &(_, value) in &action.preconditions {
                let index = value.0 as usize;
                included[index] = true;
                if !consumers[index].contains(&action.id) {
                    consumers[index].push(action.id);
                }
            }
            for &(_, value) in &action.effects {
                let index = value.0 as usize;
                included[index] = true;
                if let Some(first) = producer[index] {
                    return Err(MaterializationError::MultipleProducers {
                        value,
                        first,
                        second: action.id,
                    });
                }
                producer[index] = Some(action.id);
            }
        }

        for (index, is_included) in included.iter().copied().enumerate() {
            if !is_included {
                continue;
            }
            let value = graph.exec_values[index].id;
            if source[index] {
                if let Some(producing_action) = producer[index] {
                    return Err(MaterializationError::SourceIsProduced {
                        value,
                        producer: producing_action,
                    });
                }
            } else if producer[index].is_none() {
                return Err(MaterializationError::MissingProducer { value });
            }

            consumers[index].sort_unstable();
            if let Some(producing_action) = producer[index] {
                for &consumer in &consumers[index] {
                    if !graph.transitive_precedence[producing_action.0 as usize]
                        [consumer.0 as usize]
                    {
                        return Err(MaterializationError::ProducerDoesNotPrecedeConsumer {
                            value,
                            producer: producing_action,
                            consumer,
                        });
                    }
                }
            }
        }

        let mut values = Vec::new();
        let mut by_execution_value = vec![None; value_count];
        for (index, is_included) in included.into_iter().enumerate() {
            if !is_included {
                continue;
            }
            let id = UncertifiedMaterializedValueId(
                u32::try_from(values.len())
                    .map_err(|_| MaterializationError::InvalidExecutionIndex)?,
            );
            by_execution_value[index] = Some(id);
            values.push(UncertifiedMaterializedValue {
                id,
                execution_value: graph.exec_values[index].id,
                footprint_bytes: footprints[index],
                source: source[index],
                terminally_retained: terminal[index],
                producer: producer[index],
                consumers: consumers[index].clone(),
            });
        }

        Ok(Self {
            execution: graph.id,
            values,
            action_count: graph.actions.len(),
            action_ids: graph.actions.iter().map(|action| action.id).collect(),
            predecessors: graph.predecessors.clone(),
            by_execution_value,
        })
    }

    /// Declare the nominal dense, unpadded footprint determined by each
    /// execution tensor signature. This excludes alignment, workspace,
    /// allocator metadata, fragmentation, and any external baseline.
    ///
    /// # Errors
    ///
    /// Returns an error for an unsupported element type, footprint overflow,
    /// or an invalid materialization incidence relation.
    pub fn uncertified_dense_unpadded(
        graph: &ExecutionGraph,
    ) -> Result<Self, MaterializationError> {
        let footprints = graph
            .exec_values
            .iter()
            .map(|value| dense_unpadded_bytes(value.id, &value.signature))
            .collect::<Result<Vec<_>, _>>()?;
        Self::uncertified_from_execution_incidence(graph, &footprints)
    }

    #[must_use]
    pub fn value_for_execution(&self, value: ExecValueId) -> Option<&UncertifiedMaterializedValue> {
        self.by_execution_value
            .get(value.0 as usize)
            .and_then(|id| *id)
            .and_then(|id| self.values.get(id.0 as usize))
    }

    /// Compute the exact logical live set at one completion cut.
    ///
    /// # Errors
    ///
    /// Returns an error if `completed` has the wrong length, is not an order
    /// ideal, or the declared payload sum overflows `u128`.
    pub fn live_set(&self, completed: &[bool]) -> Result<LiveSet, MaterializationError> {
        self.validate_ideal(completed)?;
        let mut values = Vec::new();
        let mut payload_bytes = 0u128;
        for value in &self.values {
            let available = value.source
                || value
                    .producer
                    .is_some_and(|action| completed[action.0 as usize]);
            let has_incomplete_consumer = value
                .consumers
                .iter()
                .any(|action| !completed[action.0 as usize]);
            if available && (value.terminally_retained || has_incomplete_consumer) {
                values.push(value.id);
                payload_bytes = payload_bytes
                    .checked_add(value.footprint_bytes)
                    .ok_or(MaterializationError::PayloadOverflow)?;
            }
        }
        Ok(LiveSet {
            values,
            payload_bytes,
        })
    }

    /// Compute the completion-cut live-payload profile of a complete trace.
    ///
    /// # Errors
    ///
    /// Returns an error if the trace is incomplete, repeats or misorders an
    /// action, contains an invalid identifier, or a payload sum overflows.
    pub fn trace_liveness(
        &self,
        trace: &[ActionId],
    ) -> Result<TraceLivenessReport, MaterializationError> {
        if trace.len() != self.action_count {
            return Err(MaterializationError::TraceLengthMismatch {
                expected: self.action_count,
                found: trace.len(),
            });
        }
        let mut completed = vec![false; self.action_count];
        let mut live_payload_by_cut = vec![self.live_set(&completed)?.payload_bytes];
        for &action in trace {
            let index = action.0 as usize;
            if index >= self.action_count {
                return Err(MaterializationError::InvalidExecutionIndex);
            }
            if completed[index] {
                return Err(MaterializationError::TraceRepeatsAction { action });
            }
            if !self.predecessors[index]
                .iter()
                .all(|before| completed[before.0 as usize])
            {
                return Err(MaterializationError::TraceActionNotEnabled { action });
            }
            completed[index] = true;
            live_payload_by_cut.push(self.live_set(&completed)?.payload_bytes);
        }
        let peak_live_payload_bytes = live_payload_by_cut.iter().copied().max().unwrap_or(0);
        Ok(TraceLivenessReport {
            trace: trace.to_vec(),
            live_payload_by_cut,
            peak_live_payload_bytes,
        })
    }

    /// Solve the exact minimum sequential peak recurrence over order ideals.
    ///
    /// # Errors
    ///
    /// Returns an error if a payload sum overflows or the stored execution
    /// incidence is inconsistent.
    pub fn minimum_sequential_peak(&self) -> Result<MinimumSequentialPeak, MaterializationError> {
        let initial = vec![false; self.action_count];
        let mut memo = HashMap::<Vec<bool>, (u128, Vec<ActionId>)>::new();
        let (peak_live_payload_bytes, optimal_trace) = self.solve_peak(&initial, &mut memo)?;
        let trace_report = self.trace_liveness(&optimal_trace)?;
        Ok(MinimumSequentialPeak {
            peak_live_payload_bytes,
            local_lower_bound_bytes: self.local_lower_bound()?,
            optimal_trace,
            live_payload_by_cut: trace_report.live_payload_by_cut,
            visited_ideals: memo.len(),
        })
    }

    /// Decide whether some complete sequential trace fits the logical capacity.
    ///
    /// # Errors
    ///
    /// Returns an error under the same conditions as
    /// [`Self::minimum_sequential_peak`].
    pub fn is_sequentially_feasible(
        &self,
        capacity_bytes: u128,
    ) -> Result<bool, MaterializationError> {
        Ok(self.minimum_sequential_peak()?.peak_live_payload_bytes <= capacity_bytes)
    }

    /// Compute the initial/output/action-input local payload lower bound.
    ///
    /// # Errors
    ///
    /// Returns an error if a declared payload sum overflows `u128`.
    pub fn local_lower_bound(&self) -> Result<u128, MaterializationError> {
        let initial = self
            .live_set(&vec![false; self.action_count])?
            .payload_bytes;
        let terminal = self.live_set(&vec![true; self.action_count])?.payload_bytes;
        let mut bound = initial.max(terminal);
        for action_index in 0..self.action_count {
            let mut action_inputs = 0u128;
            for value in &self.values {
                if value.consumers.contains(&self.action_ids[action_index]) {
                    action_inputs = action_inputs
                        .checked_add(value.footprint_bytes)
                        .ok_or(MaterializationError::PayloadOverflow)?;
                }
            }
            bound = bound.max(action_inputs);
        }
        Ok(bound)
    }

    fn solve_peak(
        &self,
        completed: &[bool],
        memo: &mut HashMap<Vec<bool>, (u128, Vec<ActionId>)>,
    ) -> Result<(u128, Vec<ActionId>), MaterializationError> {
        if let Some(cached) = memo.get(completed) {
            return Ok(cached.clone());
        }
        let current_payload = self.live_set(completed)?.payload_bytes;
        let result = if completed.iter().all(|done| *done) {
            (current_payload, Vec::new())
        } else {
            let mut best: Option<(u128, Vec<ActionId>)> = None;
            for action in self.structural_frontier(completed) {
                let mut next = completed.to_vec();
                next[action.0 as usize] = true;
                let (suffix_peak, suffix_trace) = self.solve_peak(&next, memo)?;
                let candidate_peak = current_payload.max(suffix_peak);
                let mut candidate_trace = Vec::with_capacity(suffix_trace.len() + 1);
                candidate_trace.push(action);
                candidate_trace.extend(suffix_trace);
                let replace = best
                    .as_ref()
                    .is_none_or(|(best_peak, _)| candidate_peak < *best_peak);
                if replace {
                    best = Some((candidate_peak, candidate_trace));
                }
            }
            best.ok_or(MaterializationError::InvalidExecutionIndex)?
        };
        memo.insert(completed.to_vec(), result.clone());
        Ok(result)
    }

    fn structural_frontier(&self, completed: &[bool]) -> Vec<ActionId> {
        (0..self.action_count)
            .filter(|&index| {
                !completed[index]
                    && self.predecessors[index]
                        .iter()
                        .all(|before| completed[before.0 as usize])
            })
            .map(|index| self.action_ids[index])
            .collect()
    }

    fn validate_ideal(&self, completed: &[bool]) -> Result<(), MaterializationError> {
        if completed.len() != self.action_count {
            return Err(MaterializationError::CompletedVectorLengthMismatch {
                expected: self.action_count,
                found: completed.len(),
            });
        }
        for (index, done) in completed.iter().copied().enumerate() {
            if !done {
                continue;
            }
            if let Some(missing_predecessor) = self.predecessors[index]
                .iter()
                .find(|before| !completed[before.0 as usize])
            {
                return Err(MaterializationError::NotAnOrderIdeal {
                    action: self.action_ids[index],
                    missing_predecessor: *missing_predecessor,
                });
            }
        }
        Ok(())
    }
}

fn dense_unpadded_bytes(
    value: ExecValueId,
    signature: &TensorSignature,
) -> Result<u128, MaterializationError> {
    let element_bytes = match signature.element.as_str() {
        "f64" | "i64" | "u64" => 8u128,
        "f32" | "i32" | "u32" => 4,
        "f16" | "bf16" | "i16" | "u16" => 2,
        "i8" | "u8" | "bool" => 1,
        element => {
            return Err(MaterializationError::UnsupportedDenseElement {
                value,
                element: element.to_owned(),
            });
        }
    };
    signature
        .shape
        .iter()
        .try_fold(element_bytes, |bytes, dimension| {
            bytes.checked_mul(u128::from(*dimension))
        })
        .ok_or(MaterializationError::DenseFootprintOverflow { value })
}

fn validate_execution_indices(graph: &ExecutionGraph) -> Result<(), MaterializationError> {
    let action_count = graph.actions.len();
    let value_count = graph.exec_values.len();
    let valid = graph.predecessors.len() == action_count
        && graph.transitive_precedence.len() == action_count
        && graph
            .transitive_precedence
            .iter()
            .all(|row| row.len() == action_count)
        && graph.actions.iter().enumerate().all(|(index, action)| {
            action.id.0 as usize == index
                && action
                    .preconditions
                    .iter()
                    .all(|(_, value)| (value.0 as usize) < value_count)
                && action
                    .call_args
                    .iter()
                    .all(|value| (value.0 as usize) < value_count)
                && action
                    .effects
                    .iter()
                    .all(|(_, value)| (value.0 as usize) < value_count)
        })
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
            .encoder
            .iter()
            .all(|binding| (binding.exec_value.0 as usize) < value_count)
        && graph
            .decoder
            .iter()
            .all(|binding| (binding.exec_value.0 as usize) < value_count);
    if valid {
        Ok(())
    } else {
        Err(MaterializationError::InvalidExecutionIndex)
    }
}

/// Exact byte count used by the declared logical model.
///
/// Book reference: Chapter 2, Definition 2.1 (`s(v)`) and Definition 2.4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bytes(pub u64);

impl Bytes {
    /// Adds byte counts without wrapping.
    ///
    /// # Errors
    ///
    /// Returns [`LogicalMemoryError::ByteOverflow`] if the sum exceeds `u64`.
    pub fn checked_add(self, other: Self) -> Result<Self, LogicalMemoryError> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(LogicalMemoryError::ByteOverflow)
    }

    /// Multiplies a byte count without wrapping.
    ///
    /// # Errors
    ///
    /// Returns [`LogicalMemoryError::ByteOverflow`] if the product exceeds `u64`.
    pub fn checked_mul(self, factor: u64) -> Result<Self, LogicalMemoryError> {
        self.0
            .checked_mul(factor)
            .map(Self)
            .ok_or(LogicalMemoryError::ByteOverflow)
    }
}

impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} B", self.0)
    }
}

/// Identity of a declared materialization, intentionally distinct from every
/// semantic, execution-value, action, and slot identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MaterializationId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredMaterializedValue {
    pub id: MaterializationId,
    pub name: String,
    pub content: Option<ExecValueId>,
    pub producer: Option<ActionId>,
    pub consumers: Vec<ActionId>,
    pub footprint: Bytes,
    pub source: bool,
    pub terminal_retained: bool,
}

/// Book reference: Chapter 2, Definition 2.1 — materialization instance.
///
/// Represents `M=(V,Vsrc,Vout,prod,Cons,s)` for one execution candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterializationIr {
    pub name: String,
    pub execution: ExecutionModuleId,
    pub values: Vec<DeclaredMaterializedValue>,
    pub sources: Vec<MaterializationId>,
    pub retained: Vec<MaterializationId>,
    pub baseline: Bytes,
    poset: ActionPoset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogicalMemoryError {
    ExecutionMismatch,
    InvalidAction(ActionId),
    InvalidMaterialization(MaterializationId),
    ProducerDoesNotPrecedeConsumer {
        materialization: MaterializationId,
        producer: ActionId,
        consumer: ActionId,
    },
    CompletedSetLengthMismatch {
        expected: usize,
        found: usize,
    },
    NotOrderIdeal {
        action: ActionId,
        predecessor: ActionId,
    },
    TraceLengthMismatch {
        expected: usize,
        found: usize,
    },
    TraceRepeatsAction(ActionId),
    TraceActionNotEnabled(ActionId),
    ByteOverflow,
    ResourceLimit {
        limit: usize,
    },
    NoCompleteTrace,
}

impl fmt::Display for LogicalMemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExecutionMismatch => write!(f, "M2006: materialization/execution mismatch"),
            Self::InvalidAction(action) => {
                write!(f, "M2003: unknown execution action {action:?}")
            }
            Self::InvalidMaterialization(value) => {
                write!(f, "M2103: invalid materialization identity or declaration {value:?}")
            }
            Self::ProducerDoesNotPrecedeConsumer {
                materialization,
                producer,
                consumer,
            } => write!(
                f,
                "M2002: producer {producer:?} of {materialization:?} does not precede consumer {consumer:?}"
            ),
            Self::CompletedSetLengthMismatch { expected, found } => write!(
                f,
                "M3001: completed-action set length is {found}, expected {expected}"
            ),
            Self::NotOrderIdeal {
                action,
                predecessor,
            } => write!(
                f,
                "M3002: completed action {action:?} is missing predecessor {predecessor:?}"
            ),
            Self::TraceLengthMismatch { expected, found } => {
                write!(f, "M3003: trace length is {found}, expected {expected}")
            }
            Self::TraceRepeatsAction(action) => {
                write!(f, "M3004: trace repeats action {action:?}")
            }
            Self::TraceActionNotEnabled(action) => {
                write!(f, "M3005: trace action {action:?} is not enabled")
            }
            Self::ByteOverflow => write!(f, "M3201: logical byte arithmetic overflow"),
            Self::ResourceLimit { limit } => write!(
                f,
                "M4001: exact memory search exceeded its {limit}-state resource limit"
            ),
            Self::NoCompleteTrace => {
                write!(f, "M4002: no complete execution trace exists")
            }
        }
    }
}

impl std::error::Error for LogicalMemoryError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaterializationBuildError {
    Diagnostic(Diagnostic),
    Structural(LogicalMemoryError),
}

impl fmt::Display for MaterializationBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Diagnostic(diagnostic) => diagnostic.fmt(f),
            Self::Structural(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for MaterializationBuildError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionSet {
    completed: Vec<bool>,
}

/// Exact live set and payload at one order ideal.
///
/// Book reference: Chapter 2, Definitions 2.2 and 2.4.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactLiveSet {
    pub values: Vec<MaterializationId>,
    pub logical_payload: Bytes,
    pub baseline: Bytes,
    pub total_declared: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedTrace {
    pub actions: Vec<ActionId>,
}

/// Exact completion-cut liveness profile of one validated trace.
///
/// Book reference: Chapter 2, Definition 2.4.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceLiveProfile {
    pub trace: Vec<ActionId>,
    pub cuts: Vec<ExactLiveSet>,
    pub logical_peak: Bytes,
    pub baseline: Bytes,
    pub total_declared_peak: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalBoundWitness {
    Initial,
    TerminalRetained,
    ActionInputs(ActionId),
}

/// Book reference: Chapter 2, Proposition 2.5.
///
/// Typed separately from exact optima and machine-time predictions.
pub type LocalPayloadLowerBound = LowerBound<Bytes, LocalBoundWitness>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryPeakWitness {
    pub completed: Vec<ActionId>,
    pub live: Vec<MaterializationId>,
    pub logical_payload: Bytes,
}

/// Exact minimum sequential logical payload with an optimal trace witness.
///
/// Book reference: Chapter 2, Definition 2.6 and Theorem 2.7.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SequentialMemoryOptimum {
    pub optimum: Bytes,
    pub baseline: Bytes,
    pub total_declared: Bytes,
    pub optimal_trace: Vec<ActionId>,
    pub optimal_first_actions: Vec<ActionId>,
    pub dp_states: usize,
    pub transition_evaluations: usize,
    pub witnesses: Vec<MemoryPeakWitness>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SequentialCapacityResult {
    Feasible {
        capacity: Bytes,
        witness_trace: Vec<ActionId>,
        certified_peak: Bytes,
    },
    Infeasible {
        capacity: Bytes,
        required_minimum: Bytes,
        lower_witness: MemoryPeakWitness,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryFrontier {
    pub completed: Vec<ActionId>,
    pub capacity: Bytes,
    pub structurally_enabled: Vec<ActionId>,
    pub locally_permitted: Vec<ActionId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicalMemoryModelId {
    OneStoreCompletionCutExecuteOnce,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SequentialLogicalMemoryCertificate {
    pub core_certificate_id: Digest,
    pub materialization_fingerprint: Digest,
    pub model: LogicalMemoryModelId,
    pub local_lower_bound: Bytes,
    pub exact_optimum: Bytes,
    pub optimal_trace: Vec<ActionId>,
    pub peak_witness: MemoryPeakWitness,
    pub explored_states: usize,
    pub certificate_id: Digest,
}

#[derive(Clone, Debug)]
struct DpState {
    best: Bytes,
    argmin: Vec<ActionId>,
    trace: Vec<ActionId>,
}

impl MaterializationIr {
    /// Constructs an explicitly uncertified model for algorithm tests and
    /// interactive diagnostics. Certified results must use [`Self::from_hir`].
    ///
    /// # Errors
    ///
    /// Returns an error if identifiers, production, or precedence are invalid.
    pub fn new_uncertified_for_debug(
        name: impl Into<String>,
        execution: ExecutionModuleId,
        predecessors: Vec<Vec<ActionId>>,
        mut values: Vec<DeclaredMaterializedValue>,
        baseline: Bytes,
    ) -> Result<Self, LogicalMemoryError> {
        let poset = ActionPoset::from_predecessors(predecessors)
            .map_err(|error| map_poset_error(&error))?;
        for (index, value) in values.iter_mut().enumerate() {
            value.id = MaterializationId(u32::try_from(index).map_err(|_| {
                LogicalMemoryError::ResourceLimit {
                    limit: u32::MAX as usize,
                }
            })?);
            value.consumers.sort_unstable();
            if value.consumers.windows(2).any(|pair| pair[0] == pair[1]) {
                return Err(LogicalMemoryError::InvalidMaterialization(value.id));
            }
            if value.source != value.producer.is_none() {
                return Err(LogicalMemoryError::InvalidMaterialization(value.id));
            }
            for consumer in &value.consumers {
                if consumer.0 as usize >= poset.len() {
                    return Err(LogicalMemoryError::InvalidAction(*consumer));
                }
                if let Some(producer) = value.producer {
                    if producer.0 as usize >= poset.len() || !poset.precedes(producer, *consumer) {
                        return Err(LogicalMemoryError::ProducerDoesNotPrecedeConsumer {
                            materialization: value.id,
                            producer,
                            consumer: *consumer,
                        });
                    }
                }
            }
        }
        let sources = values
            .iter()
            .filter(|value| value.source)
            .map(|value| value.id)
            .collect();
        let retained = values
            .iter()
            .filter(|value| value.terminal_retained)
            .map(|value| value.id)
            .collect();
        Ok(Self {
            name: name.into(),
            execution,
            values,
            sources,
            retained,
            baseline,
            poset,
        })
    }

    /// Builds the explicit materialization IR without inferring consumers from
    /// execution-value incidence.
    ///
    /// # Errors
    ///
    /// Returns an error for an execution mismatch, invalid local identifier,
    /// or producer-consumer pair inconsistent with execution precedence.
    #[allow(clippy::too_many_lines)]
    pub fn from_hir(
        plan: &MaterializationPlanHir,
        execution: &ExecutionGraph,
    ) -> Result<Self, MaterializationBuildError> {
        if plan.execution != execution.id {
            return Err(MaterializationBuildError::Diagnostic(Diagnostic::new(
                "M2006",
                "materialization plan targets a different execution",
                plan.span,
            )));
        }
        validate_execution_indices(execution).map_err(|_| {
            MaterializationBuildError::Diagnostic(Diagnostic::new(
                "M2006",
                "execution graph contains invalid local identifiers",
                plan.span,
            ))
        })?;
        let poset = ActionPoset::from_execution(execution)
            .map_err(|error| map_poset_error(&error))
            .map_err(MaterializationBuildError::Structural)?;
        let mut values = Vec::with_capacity(plan.values.len());
        let mut names = HashMap::new();
        for (index, value) in plan.values.iter().enumerate() {
            let id = MaterializationId(u32::try_from(index).map_err(|_| {
                MaterializationBuildError::Diagnostic(Diagnostic::new(
                    "M4001",
                    "materialization identity space exceeds u32",
                    value.span,
                ))
            })?);
            if value.id.0 as usize != index {
                return Err(MaterializationBuildError::Diagnostic(Diagnostic::new(
                    "M2103",
                    format!(
                        "non-canonical materialization identity for `{}`",
                        value.name
                    ),
                    value.span,
                )));
            }
            if let Some(previous) = names.insert(value.name.as_str(), value.span) {
                return Err(MaterializationBuildError::Diagnostic(
                    Diagnostic::new(
                        "M2101",
                        format!("duplicate materialization name `{}`", value.name),
                        value.span,
                    )
                    .with_secondary(previous, "first declaration is here"),
                ));
            }
            if value.source != value.producer.is_none() {
                return Err(MaterializationBuildError::Diagnostic(Diagnostic::new(
                    if value.source { "M2004" } else { "M2001" },
                    format!("invalid producer declaration for `{}`", value.name),
                    value.span,
                )));
            }
            if value.content.0 as usize >= execution.exec_values.len() {
                return Err(MaterializationBuildError::Diagnostic(Diagnostic::new(
                    "M1003",
                    format!("invalid execution-value audit binding for `{}`", value.name),
                    value.span,
                )));
            }
            if let Some(producer) = value.producer {
                if producer.0 as usize >= execution.actions.len() {
                    return Err(MaterializationBuildError::Diagnostic(Diagnostic::new(
                        "M2005",
                        format!("unknown producer action for `{}`", value.name),
                        value.span,
                    )));
                }
            }
            let mut consumers = value.consumers.clone();
            consumers.sort_unstable();
            if consumers.windows(2).any(|pair| pair[0] == pair[1]) {
                return Err(MaterializationBuildError::Diagnostic(Diagnostic::new(
                    "M2102",
                    format!("duplicate consumer for `{}`", value.name),
                    value.span,
                )));
            }
            for &consumer in &consumers {
                let consumer_index = consumer.0 as usize;
                if consumer_index >= execution.actions.len() {
                    return Err(MaterializationBuildError::Diagnostic(Diagnostic::new(
                        "M2003",
                        format!("unknown consumer action for `{}`", value.name),
                        value.span,
                    )));
                }
                if let Some(producer) = value.producer {
                    let producer_index = producer.0 as usize;
                    if producer_index >= execution.actions.len()
                        || !execution.transitive_precedence[producer_index][consumer_index]
                    {
                        let diagnostic = Diagnostic::new(
                            "M2002",
                            format!("producer of `{}` does not precede its consumer", value.name),
                            value.span,
                        )
                        .with_secondary(
                            execution.actions[producer_index].span,
                            "producer action is declared here",
                        )
                        .with_secondary(
                            execution.actions[consumer_index].span,
                            "consumer action is declared here",
                        );
                        return Err(MaterializationBuildError::Diagnostic(diagnostic));
                    }
                }
            }
            values.push(DeclaredMaterializedValue {
                id,
                name: value.name.clone(),
                content: Some(value.content),
                producer: value.producer,
                consumers,
                footprint: Bytes(value.footprint_bytes),
                source: value.source,
                terminal_retained: value.terminal_retained,
            });
        }
        let sources = values.iter().filter(|v| v.source).map(|v| v.id).collect();
        let retained = values
            .iter()
            .filter(|v| v.terminal_retained)
            .map(|v| v.id)
            .collect();
        Ok(Self {
            name: plan.name.clone(),
            execution: plan.execution,
            values,
            sources,
            retained,
            baseline: Bytes(plan.baseline_bytes),
            poset,
        })
    }

    #[must_use]
    pub fn empty_action_set(&self) -> ActionSet {
        ActionSet {
            completed: vec![false; self.poset.len()],
        }
    }

    /// Validates and canonicalizes a completed action set.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid action IDs or a non-ideal set.
    pub fn action_set(&self, actions: &[ActionId]) -> Result<ActionSet, LogicalMemoryError> {
        let mut completed = vec![false; self.poset.len()];
        for &action in actions {
            let index = action.0 as usize;
            if index >= completed.len() {
                return Err(LogicalMemoryError::InvalidAction(action));
            }
            completed[index] = true;
        }
        self.validate_ideal(&completed)?;
        Ok(ActionSet { completed })
    }

    /// Computes exact availability, liveness, logical payload and disjoint total.
    ///
    /// # Errors
    ///
    /// Returns an error for a malformed cut or byte overflow.
    pub fn exact_live_set(
        &self,
        completed: &ActionSet,
    ) -> Result<ExactLiveSet, LogicalMemoryError> {
        self.validate_ideal(&completed.completed)?;
        let mut values = Vec::new();
        let mut logical_payload = Bytes(0);
        for value in &self.values {
            let available = value.source
                || value.producer.is_some_and(|producer| {
                    completed.completed.get(producer.0 as usize).copied() == Some(true)
                });
            let incomplete_consumer = value.consumers.iter().any(|consumer| {
                completed.completed.get(consumer.0 as usize).copied() == Some(false)
            });
            if available && (value.terminal_retained || incomplete_consumer) {
                values.push(value.id);
                logical_payload = logical_payload.checked_add(value.footprint)?;
            }
        }
        values.sort_unstable();
        Ok(ExactLiveSet {
            values,
            logical_payload,
            baseline: self.baseline,
            total_declared: self.baseline.checked_add(logical_payload)?,
        })
    }

    /// Validates a complete linear extension.
    ///
    /// # Errors
    ///
    /// Returns an error if the trace is incomplete, repeated, or not enabled.
    pub fn validate_trace(&self, trace: &[ActionId]) -> Result<ValidatedTrace, LogicalMemoryError> {
        if trace.len() != self.poset.len() {
            return Err(LogicalMemoryError::TraceLengthMismatch {
                expected: self.poset.len(),
                found: trace.len(),
            });
        }
        let mut completed = vec![false; self.poset.len()];
        for &action in trace {
            let index = action.0 as usize;
            if index >= completed.len() {
                return Err(LogicalMemoryError::InvalidAction(action));
            }
            if completed[index] {
                return Err(LogicalMemoryError::TraceRepeatsAction(action));
            }
            if !self.frontier(&completed)?.contains(&action) {
                return Err(LogicalMemoryError::TraceActionNotEnabled(action));
            }
            completed[index] = true;
        }
        Ok(ValidatedTrace {
            actions: trace.to_vec(),
        })
    }

    /// Computes the exact completion-cut profile of a validated trace.
    ///
    /// # Errors
    ///
    /// Returns an error for inconsistent trace data or byte overflow.
    pub fn trace_live_profile(
        &self,
        trace: &ValidatedTrace,
    ) -> Result<TraceLiveProfile, LogicalMemoryError> {
        let validated = self.validate_trace(&trace.actions)?;
        let mut completed = self.empty_action_set();
        let mut cuts = vec![self.exact_live_set(&completed)?];
        for action in &validated.actions {
            completed.completed[action.0 as usize] = true;
            cuts.push(self.exact_live_set(&completed)?);
        }
        let logical_peak = cuts
            .iter()
            .map(|cut| cut.logical_payload)
            .max()
            .unwrap_or_default();
        Ok(TraceLiveProfile {
            trace: validated.actions,
            cuts,
            logical_peak,
            baseline: self.baseline,
            total_declared_peak: self.baseline.checked_add(logical_peak)?,
        })
    }

    /// Computes the theorem-level local lower bound with all maximizing witnesses.
    ///
    /// # Errors
    ///
    /// Returns an error on byte overflow.
    pub fn local_payload_lower_bound(&self) -> Result<LocalPayloadLowerBound, LogicalMemoryError> {
        let initial = self
            .exact_live_set(&self.empty_action_set())?
            .logical_payload;
        let terminal = self
            .exact_live_set(&ActionSet {
                completed: vec![true; self.poset.len()],
            })?
            .logical_payload;
        let mut candidates = vec![
            (initial, LocalBoundWitness::Initial),
            (terminal, LocalBoundWitness::TerminalRetained),
        ];
        for &action in self.poset.action_ids() {
            let mut total = Bytes(0);
            for value in &self.values {
                if value.consumers.binary_search(&action).is_ok() {
                    total = total.checked_add(value.footprint)?;
                }
            }
            candidates.push((total, LocalBoundWitness::ActionInputs(action)));
        }
        let value = candidates
            .iter()
            .map(|item| item.0)
            .max()
            .unwrap_or_default();
        let witnesses = candidates
            .into_iter()
            .filter_map(|(candidate, witness)| (candidate == value).then_some(witness))
            .collect();
        Ok(LocalPayloadLowerBound {
            value,
            witnesses,
            evidence_source: EvidenceSource::DerivedProof,
        })
    }

    /// Solves the exact recurrence over order ideals with memoization.
    ///
    /// # Errors
    ///
    /// Returns `ResourceLimit` rather than a guessed optimum if `max_states` is exceeded.
    pub fn exact_sequential_optimum(
        &self,
        max_states: usize,
    ) -> Result<SequentialMemoryOptimum, LogicalMemoryError> {
        let initial = vec![false; self.poset.len()];
        let mut memo = HashMap::new();
        let mut explored = 0usize;
        let mut transitions = 0usize;
        let state = self.solve_exact(
            &initial,
            &mut memo,
            &mut explored,
            &mut transitions,
            max_states,
        )?;
        let validated = self.validate_trace(&state.trace)?;
        let profile = self.trace_live_profile(&validated)?;
        let witnesses = profile
            .cuts
            .iter()
            .enumerate()
            .filter(|(_, cut)| cut.logical_payload == state.best)
            .map(|(index, cut)| MemoryPeakWitness {
                completed: state.trace[..index].to_vec(),
                live: cut.values.clone(),
                logical_payload: cut.logical_payload,
            })
            .collect();
        Ok(SequentialMemoryOptimum {
            optimum: state.best,
            baseline: self.baseline,
            total_declared: self.baseline.checked_add(state.best)?,
            optimal_trace: state.trace,
            optimal_first_actions: state.argmin,
            dp_states: explored,
            transition_evaluations: transitions,
            witnesses,
        })
    }

    /// Decides global sequential logical capacity feasibility.
    ///
    /// # Errors
    ///
    /// Returns an exact-search error or byte overflow.
    pub fn check_sequential_capacity(
        &self,
        capacity: Bytes,
        max_states: usize,
    ) -> Result<SequentialCapacityResult, LogicalMemoryError> {
        let optimum = self.exact_sequential_optimum(max_states)?;
        if optimum.optimum <= capacity {
            Ok(SequentialCapacityResult::Feasible {
                capacity,
                witness_trace: optimum.optimal_trace,
                certified_peak: optimum.optimum,
            })
        } else {
            let lower_witness = optimum
                .witnesses
                .into_iter()
                .next()
                .ok_or(LogicalMemoryError::NoCompleteTrace)?;
            Ok(SequentialCapacityResult::Infeasible {
                capacity,
                required_minimum: optimum.optimum,
                lower_witness,
            })
        }
    }

    /// Returns a local diagnostic frontier. This is not a global certificate.
    ///
    /// # Errors
    ///
    /// Returns an error for a malformed cut or byte overflow.
    pub fn memory_frontier(
        &self,
        completed: &ActionSet,
        capacity: Bytes,
    ) -> Result<MemoryFrontier, LogicalMemoryError> {
        self.validate_ideal(&completed.completed)?;
        let structurally_enabled = self.frontier(&completed.completed)?;
        let mut locally_permitted = Vec::new();
        if self.exact_live_set(completed)?.logical_payload <= capacity {
            for action in &structurally_enabled {
                let mut next = completed.clone();
                next.completed[action.0 as usize] = true;
                if self.exact_live_set(&next)?.logical_payload <= capacity {
                    locally_permitted.push(*action);
                }
            }
        }
        Ok(MemoryFrontier {
            completed: self.completed_ids(&completed.completed),
            capacity,
            structurally_enabled,
            locally_permitted,
        })
    }

    fn solve_exact(
        &self,
        completed: &[bool],
        memo: &mut HashMap<Vec<bool>, DpState>,
        explored: &mut usize,
        transitions: &mut usize,
        max_states: usize,
    ) -> Result<DpState, LogicalMemoryError> {
        if let Some(cached) = memo.get(completed) {
            return Ok(cached.clone());
        }
        if *explored >= max_states {
            return Err(LogicalMemoryError::ResourceLimit { limit: max_states });
        }
        *explored += 1;
        let current = self
            .exact_live_set(&ActionSet {
                completed: completed.to_vec(),
            })?
            .logical_payload;
        let enabled = self.frontier(completed)?;
        let result = if enabled.is_empty() {
            if completed.iter().all(|done| *done) {
                DpState {
                    best: current,
                    argmin: Vec::new(),
                    trace: Vec::new(),
                }
            } else {
                return Err(LogicalMemoryError::NoCompleteTrace);
            }
        } else {
            let mut best: Option<DpState> = None;
            for action in enabled {
                *transitions += 1;
                let mut next = completed.to_vec();
                next[action.0 as usize] = true;
                let suffix = self.solve_exact(&next, memo, explored, transitions, max_states)?;
                let candidate_value = current.max(suffix.best);
                let mut candidate_trace = vec![action];
                candidate_trace.extend(suffix.trace);
                match &mut best {
                    None => {
                        best = Some(DpState {
                            best: candidate_value,
                            argmin: vec![action],
                            trace: candidate_trace,
                        });
                    }
                    Some(existing) if candidate_value < existing.best => {
                        *existing = DpState {
                            best: candidate_value,
                            argmin: vec![action],
                            trace: candidate_trace,
                        };
                    }
                    Some(existing) if candidate_value == existing.best => {
                        existing.argmin.push(action);
                    }
                    Some(_) => {}
                }
            }
            best.ok_or(LogicalMemoryError::NoCompleteTrace)?
        };
        memo.insert(completed.to_vec(), result.clone());
        Ok(result)
    }

    fn frontier(&self, completed: &[bool]) -> Result<Vec<ActionId>, LogicalMemoryError> {
        self.poset
            .frontier(completed)
            .map_err(|error| map_poset_error(&error))
    }

    fn validate_ideal(&self, completed: &[bool]) -> Result<(), LogicalMemoryError> {
        self.poset
            .validate_ideal(completed)
            .map_err(|error| map_poset_error(&error))
    }

    fn completed_ids(&self, completed: &[bool]) -> Vec<ActionId> {
        self.poset
            .action_ids()
            .iter()
            .copied()
            .filter(|action| completed[action.0 as usize])
            .collect()
    }
}

fn map_poset_error(error: &ActionPosetError) -> LogicalMemoryError {
    match error {
        ActionPosetError::InvalidActionIndex => LogicalMemoryError::ExecutionMismatch,
        ActionPosetError::CompletedSetLengthMismatch { expected, found } => {
            LogicalMemoryError::CompletedSetLengthMismatch {
                expected: *expected,
                found: *found,
            }
        }
        ActionPosetError::NotOrderIdeal {
            action,
            predecessor,
        } => LogicalMemoryError::NotOrderIdeal {
            action: *action,
            predecessor: *predecessor,
        },
        ActionPosetError::PrecedenceCycle => LogicalMemoryError::NoCompleteTrace,
    }
}

#[must_use]
pub fn materialization_fingerprint(
    ir: &MaterializationIr,
    execution_candidate_fingerprint: Digest,
) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.materialization-plan.v1");
    canonical.field_digest("execution_candidate", execution_candidate_fingerprint);
    canonical.field_u64("baseline", ir.baseline.0);
    canonical.field_u64("value_count", ir.values.len() as u64);
    for value in &ir.values {
        canonical.field_u64("materialization_id", u64::from(value.id.0));
        canonical.field_str("name", &value.name);
        canonical.field_bool("source", value.source);
        canonical.field_bool("retained", value.terminal_retained);
        canonical.field_u64("footprint", value.footprint.0);
        canonical.field_u64(
            "content",
            value.content.map_or(u64::MAX, |id| u64::from(id.0)),
        );
        canonical.field_u64(
            "producer",
            value.producer.map_or(u64::MAX, |id| u64::from(id.0)),
        );
        canonical.field_u64("consumer_count", value.consumers.len() as u64);
        for consumer in &value.consumers {
            canonical.field_u64("consumer", u64::from(consumer.0));
        }
    }
    canonical.finish()
}

/// Builds a downstream certificate that references, but never mutates, Core evidence.
///
/// # Errors
///
/// Returns an error if the optimum has no peak witness.
pub fn certify_sequential_logical_memory(
    core_certificate_id: Digest,
    materialization_fingerprint: Digest,
    lower: &LocalPayloadLowerBound,
    optimum: &SequentialMemoryOptimum,
) -> Result<SequentialLogicalMemoryCertificate, LogicalMemoryError> {
    let peak_witness = optimum
        .witnesses
        .first()
        .cloned()
        .ok_or(LogicalMemoryError::NoCompleteTrace)?;
    let mut canonical = CanonicalBytes::new("ritl.sequential-logical-memory-certificate.v1");
    canonical.field_digest("core_certificate", core_certificate_id);
    canonical.field_digest("materialization", materialization_fingerprint);
    canonical.field_u64("local_lower_bound", lower.value.0);
    canonical.field_u64("exact_optimum", optimum.optimum.0);
    canonical.field_u64("trace_len", optimum.optimal_trace.len() as u64);
    for action in &optimum.optimal_trace {
        canonical.field_u64("action", u64::from(action.0));
    }
    canonical.field_u64("explored_states", optimum.dp_states as u64);
    let certificate_id = canonical.finish();
    Ok(SequentialLogicalMemoryCertificate {
        core_certificate_id,
        materialization_fingerprint,
        model: LogicalMemoryModelId::OneStoreCompletionCutExecuteOnce,
        local_lower_bound: lower.value,
        exact_optimum: optimum.optimum,
        optimal_trace: optimum.optimal_trace.clone(),
        peak_witness,
        explored_states: optimum.dp_states,
        certificate_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projected_residual() -> ExecutionGraph {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let ast = ritl_syntax::parse_source(source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let semantics = ritl_semantics::lower(&hir).expect("Semantic IR builds");
        ritl_execution::lower(&hir, &semantics)
            .expect("Execution IR builds")
            .graphs
            .remove(0)
    }

    fn textbook_footprints(graph: &ExecutionGraph) -> Vec<u128> {
        graph
            .exec_values
            .iter()
            .map(|value| match value.name.as_str() {
                "ex_z1" | "ex_z2" | "ex_q" => 8,
                "ex_z3" | "ex_z4" | "ex_y" => 4,
                _ => 0,
            })
            .collect()
    }

    fn action(graph: &ExecutionGraph, name: &str) -> ActionId {
        graph
            .actions
            .iter()
            .find(|action| action.name == name)
            .expect("action exists")
            .id
    }

    fn declared(
        name: &str,
        producer: Option<u32>,
        consumers: &[u32],
        size: u64,
        retained: bool,
    ) -> DeclaredMaterializedValue {
        DeclaredMaterializedValue {
            id: MaterializationId(0),
            name: name.to_owned(),
            content: None,
            producer: producer.map(ActionId),
            consumers: consumers.iter().copied().map(ActionId).collect(),
            footprint: Bytes(size),
            source: producer.is_none(),
            terminal_retained: retained,
        }
    }

    fn base_ir(baseline: Bytes) -> MaterializationIr {
        MaterializationIr::new_uncertified_for_debug(
            "base",
            ExecutionModuleId(0),
            vec![
                vec![],
                vec![],
                vec![ActionId(0), ActionId(1)],
                vec![ActionId(2)],
            ],
            vec![
                declared("x", None, &[0, 1], 3, false),
                declared("u", Some(0), &[2], 5, false),
                declared("v", Some(1), &[2], 7, false),
                declared("z", Some(2), &[3], 4, false),
                declared("y", Some(3), &[], 2, true),
            ],
            baseline,
        )
        .expect("base model")
    }

    fn memory_dp_ir() -> MaterializationIr {
        MaterializationIr::new_uncertified_for_debug(
            "memory_dp",
            ExecutionModuleId(0),
            vec![
                vec![],
                vec![ActionId(0)],
                vec![],
                vec![ActionId(1), ActionId(2)],
            ],
            vec![
                declared("u", Some(0), &[1], 9, false),
                declared("p", Some(1), &[3], 2, false),
                declared("q", Some(2), &[3], 7, false),
                declared("y", Some(3), &[], 1, true),
            ],
            Bytes(0),
        )
        .expect("DP model")
    }

    fn exhaustive_optimum(ir: &MaterializationIr) -> Bytes {
        fn visit(
            ir: &MaterializationIr,
            completed: &mut Vec<bool>,
            trace: &mut Vec<ActionId>,
            best: &mut Option<Bytes>,
        ) {
            if completed.iter().all(|done| *done) {
                let validated = ir.validate_trace(trace).expect("enumerated trace");
                let peak = ir
                    .trace_live_profile(&validated)
                    .expect("profile")
                    .logical_peak;
                if best.is_none_or(|current| peak < current) {
                    *best = Some(peak);
                }
                return;
            }
            for action in ir.frontier(completed).expect("valid ideal") {
                completed[action.0 as usize] = true;
                trace.push(action);
                visit(ir, completed, trace, best);
                trace.pop();
                completed[action.0 as usize] = false;
            }
        }
        let mut completed = vec![false; ir.poset.len()];
        let mut best = None;
        visit(ir, &mut completed, &mut Vec::new(), &mut best);
        best.expect("at least one trace")
    }

    #[test]
    fn projected_residual_reproduces_textbook_trace_profiles() {
        let graph = projected_residual();
        let instance = UncertifiedExecutionIncidenceModel::uncertified_from_execution_incidence(
            &graph,
            &textbook_footprints(&graph),
        )
        .expect("materialization is valid");

        let early = ["Cs", "C1", "R1", "C2", "J", "R2"].map(|name| action(&graph, name));
        let late = ["C1", "R1", "C2", "Cs", "J", "R2"].map(|name| action(&graph, name));
        let early_report = instance
            .trace_liveness(&early)
            .expect("early trace is valid");
        let late_report = instance.trace_liveness(&late).expect("late trace is valid");

        assert_eq!(early_report.live_payload_by_cut, [0, 8, 16, 16, 12, 4, 4]);
        assert_eq!(early_report.peak_live_payload_bytes, 16);
        assert_eq!(late_report.live_payload_by_cut, [0, 8, 8, 4, 12, 4, 4]);
        assert_eq!(late_report.peak_live_payload_bytes, 12);
    }

    #[test]
    fn exact_recurrence_finds_the_twelve_unit_optimum() {
        let graph = projected_residual();
        let instance = UncertifiedExecutionIncidenceModel::uncertified_from_execution_incidence(
            &graph,
            &textbook_footprints(&graph),
        )
        .expect("materialization is valid");
        let optimum = instance.minimum_sequential_peak().expect("DP succeeds");

        assert_eq!(optimum.peak_live_payload_bytes, 12);
        assert_eq!(optimum.local_lower_bound_bytes, 12);
        assert_eq!(optimum.visited_ideals, 10);
        assert_eq!(optimum.live_payload_by_cut, [0, 8, 8, 4, 12, 4, 4]);
        assert!(instance
            .is_sequentially_feasible(12)
            .expect("capacity check"));
        assert!(!instance
            .is_sequentially_feasible(11)
            .expect("capacity check"));
    }

    #[test]
    fn dense_unpadded_plan_uses_tensor_signature_sizes() {
        let graph = projected_residual();
        let instance = UncertifiedExecutionIncidenceModel::uncertified_dense_unpadded(&graph)
            .expect("dense plan builds");
        let z1 = graph
            .exec_values
            .iter()
            .find(|value| value.name == "ex_z1")
            .expect("z1 exists");
        let object = instance
            .value_for_execution(z1.id)
            .expect("z1 is materialized");
        assert_eq!(object.footprint_bytes, 8 * 128 * 28 * 28);
    }

    #[test]
    fn non_ideal_cut_is_rejected() {
        let graph = projected_residual();
        let instance = UncertifiedExecutionIncidenceModel::uncertified_from_execution_incidence(
            &graph,
            &textbook_footprints(&graph),
        )
        .expect("materialization is valid");
        let mut completed = vec![false; graph.actions.len()];
        completed[action(&graph, "R1").0 as usize] = true;
        assert!(matches!(
            instance.live_set(&completed),
            Err(MaterializationError::NotAnOrderIdeal { .. })
        ));
    }

    #[test]
    fn precedence_inconsistent_incidence_is_rejected() {
        let mut graph = projected_residual();
        let c1 = action(&graph, "C1");
        let r1 = action(&graph, "R1");
        graph.transitive_precedence[c1.0 as usize][r1.0 as usize] = false;
        assert!(matches!(
            UncertifiedExecutionIncidenceModel::uncertified_from_execution_incidence(
                &graph,
                &textbook_footprints(&graph),
            ),
            Err(MaterializationError::ProducerDoesNotPrecedeConsumer { .. })
        ));
    }

    #[test]
    fn explicit_base_instance_has_normative_live_sets_and_profiles() {
        let ir = base_ir(Bytes(0));
        let expected = [
            (vec![MaterializationId(0)], Bytes(3)),
            (vec![MaterializationId(0), MaterializationId(1)], Bytes(8)),
            (vec![MaterializationId(0), MaterializationId(2)], Bytes(10)),
            (vec![MaterializationId(1), MaterializationId(2)], Bytes(12)),
            (vec![MaterializationId(3)], Bytes(4)),
            (vec![MaterializationId(4)], Bytes(2)),
        ];
        let cuts = [
            vec![],
            vec![ActionId(0)],
            vec![ActionId(1)],
            vec![ActionId(0), ActionId(1)],
            vec![ActionId(0), ActionId(1), ActionId(2)],
            vec![ActionId(0), ActionId(1), ActionId(2), ActionId(3)],
        ];
        for (actions, (values, payload)) in cuts.iter().zip(expected) {
            let live = ir
                .exact_live_set(&ir.action_set(actions).expect("ideal"))
                .expect("live set");
            assert_eq!(live.values, values);
            assert_eq!(live.logical_payload, payload);
        }
        let first = ir
            .validate_trace(&[ActionId(0), ActionId(1), ActionId(2), ActionId(3)])
            .expect("trace");
        let second = ir
            .validate_trace(&[ActionId(1), ActionId(0), ActionId(2), ActionId(3)])
            .expect("trace");
        assert_eq!(
            ir.trace_live_profile(&first)
                .expect("profile")
                .cuts
                .iter()
                .map(|cut| cut.logical_payload.0)
                .collect::<Vec<_>>(),
            [3, 8, 12, 4, 2]
        );
        assert_eq!(
            ir.trace_live_profile(&second)
                .expect("profile")
                .cuts
                .iter()
                .map(|cut| cut.logical_payload.0)
                .collect::<Vec<_>>(),
            [3, 10, 12, 4, 2]
        );
        assert_eq!(
            ir.local_payload_lower_bound().expect("lower").value,
            Bytes(12)
        );
        let optimum = ir.exact_sequential_optimum(100).expect("optimum");
        assert_eq!(optimum.optimum, Bytes(12));
        assert_eq!(optimum.dp_states, 6);
        assert_eq!(optimum.transition_evaluations, 6);
    }

    #[test]
    fn exact_dp_reconstructs_unique_nine_byte_optimum_and_frontier_dead_end() {
        let ir = memory_dp_ir();
        let optimum = ir.exact_sequential_optimum(100).expect("optimum");
        assert_eq!(optimum.optimum, Bytes(9));
        assert_eq!(optimum.dp_states, 7);
        assert_eq!(optimum.transition_evaluations, 8);
        assert_eq!(
            optimum.optimal_trace,
            [ActionId(0), ActionId(1), ActionId(2), ActionId(3)]
        );
        for trace in [
            [ActionId(0), ActionId(2), ActionId(1), ActionId(3)],
            [ActionId(2), ActionId(0), ActionId(1), ActionId(3)],
        ] {
            let trace = ir.validate_trace(&trace).expect("trace");
            assert_eq!(
                ir.trace_live_profile(&trace).expect("profile").logical_peak,
                Bytes(16)
            );
        }
        assert!(matches!(
            ir.check_sequential_capacity(Bytes(9), 100)
                .expect("capacity"),
            SequentialCapacityResult::Feasible { .. }
        ));
        assert!(matches!(
            ir.check_sequential_capacity(Bytes(8), 100)
                .expect("capacity"),
            SequentialCapacityResult::Infeasible { .. }
        ));
        let initial = ir.empty_action_set();
        assert!(!ir
            .memory_frontier(&initial, Bytes(8))
            .expect("frontier")
            .locally_permitted
            .is_empty());
        let after_b = ir.action_set(&[ActionId(2)]).expect("ideal");
        assert!(ir
            .memory_frontier(&after_b, Bytes(9))
            .expect("frontier")
            .locally_permitted
            .is_empty());
    }

    #[test]
    fn baseline_translates_totals_without_changing_live_sets() {
        let zero = base_ir(Bytes(0));
        let shifted = base_ir(Bytes(100));
        let cut = zero.action_set(&[ActionId(0)]).expect("ideal");
        let a = zero.exact_live_set(&cut).expect("live");
        let b = shifted.exact_live_set(&cut).expect("live");
        assert_eq!(a.values, b.values);
        assert_eq!(a.logical_payload, b.logical_payload);
        assert_eq!(b.total_declared, Bytes(a.total_declared.0 + 100));
    }

    #[test]
    fn declared_projected_residual_has_four_peaks_and_twelve_mib_optimum() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let ast = ritl_syntax::parse_source(source).expect("parse");
        let hir = ritl_hir::lower(&ast).expect("HIR");
        let semantics = ritl_semantics::lower(&hir).expect("semantics");
        let executions = ritl_execution::lower(&hir, &semantics).expect("execution");
        let graph = &executions.graphs[0];
        let ir = MaterializationIr::from_hir(&hir.materialization_plans[0], graph).expect("plan");
        let traces = [
            ["Cs", "C1", "R1", "C2", "J", "R2"],
            ["C1", "Cs", "R1", "C2", "J", "R2"],
            ["C1", "R1", "Cs", "C2", "J", "R2"],
            ["C1", "R1", "C2", "Cs", "J", "R2"],
        ];
        let peaks = traces.map(|trace| {
            let ids = trace.map(|name| action(graph, name));
            let validated = ir.validate_trace(&ids).expect("trace");
            ir.trace_live_profile(&validated)
                .expect("profile")
                .logical_peak
        });
        let mib = 1_048_576;
        assert_eq!(
            peaks,
            [
                Bytes(16 * mib),
                Bytes(16 * mib),
                Bytes(16 * mib),
                Bytes(12 * mib)
            ]
        );
        assert_eq!(
            ir.local_payload_lower_bound().expect("lower").value,
            Bytes(12 * mib)
        );
        let optimum = ir.exact_sequential_optimum(100).expect("optimum");
        assert_eq!(optimum.optimum, Bytes(12 * mib));
        assert_eq!(optimum.dp_states, 10);
    }

    #[test]
    fn exact_dp_matches_exhaustive_small_dags_and_capacity_is_monotone() {
        for ir in [base_ir(Bytes(0)), memory_dp_ir()] {
            let optimum = ir.exact_sequential_optimum(100).expect("DP");
            assert_eq!(optimum.optimum, exhaustive_optimum(&ir));
            for capacity in 0..=20 {
                let feasible = matches!(
                    ir.check_sequential_capacity(Bytes(capacity), 100)
                        .expect("capacity"),
                    SequentialCapacityResult::Feasible { .. }
                );
                assert_eq!(feasible, capacity >= optimum.optimum.0);
            }
        }
    }

    #[test]
    fn source_declaration_order_does_not_change_payload_results() {
        let build = |reverse: bool| {
            let mut values = vec![
                declared("left", None, &[0], 3, false),
                declared("right", None, &[1], 4, false),
                declared("out", Some(2), &[], 1, true),
            ];
            if reverse {
                values.swap(0, 1);
            }
            MaterializationIr::new_uncertified_for_debug(
                "sources",
                ExecutionModuleId(0),
                vec![vec![], vec![], vec![ActionId(0), ActionId(1)]],
                values,
                Bytes(0),
            )
            .expect("model")
        };
        let left = build(false);
        let right = build(true);
        let left_opt = left.exact_sequential_optimum(100).expect("left");
        let right_opt = right.exact_sequential_optimum(100).expect("right");
        assert_eq!(left_opt.optimum, right_opt.optimum);
        assert!(left
            .exact_live_set(&left.empty_action_set())
            .expect("live")
            .values
            .windows(2)
            .all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn materialization_does_not_change_core_candidate_identity() {
        let base = include_str!("../../../examples/fork_join_exact.ritl");
        let plan = r"
            materialization fork_values for baseline {
                baseline 0 B;
                source ex_x as mx consumed_by [F,G] size 0 B;
                value ex_u as mu produced_by F consumed_by [H] size 5 B;
                value ex_v as mv produced_by G consumed_by [H] size 7 B;
                value ex_y as my produced_by H consumed_by [] size 2 B retain;
            }
        ";
        let build = |source: &str| {
            let ast = ritl_syntax::parse_source(source).expect("parse");
            let hir = ritl_hir::lower(&ast).expect("HIR");
            let semantics = ritl_semantics::lower(&hir).expect("semantics");
            ritl_execution::lower(&hir, &semantics)
                .expect("execution")
                .graphs
                .remove(0)
        };
        let without = build(base);
        let with = build(&format!("{base}\n{plan}"));
        assert_eq!(
            ritl_execution::execution_graph_hash(&without),
            ritl_execution::execution_graph_hash(&with)
        );
    }

    #[test]
    fn strict_builder_rejects_precedence_mismatch_and_search_limit_is_explicit() {
        let bad = MaterializationIr::new_uncertified_for_debug(
            "bad",
            ExecutionModuleId(0),
            vec![vec![], vec![]],
            vec![declared("bad", Some(0), &[1], 1, false)],
            Bytes(0),
        );
        assert!(matches!(
            bad,
            Err(LogicalMemoryError::ProducerDoesNotPrecedeConsumer { .. })
        ));
        assert!(matches!(
            base_ir(Bytes(0)).exact_sequential_optimum(0),
            Err(LogicalMemoryError::ResourceLimit { limit: 0 })
        ));
    }

    #[test]
    fn source_declared_parallel_producer_consumer_is_rejected_by_execution_closure() {
        let base = include_str!("../../../examples/fork_join_exact.ritl");
        let plan = r"
            materialization invalid_precedence for baseline {
                baseline 0 B;
                value ex_u as mu produced_by F consumed_by [G] size 1 B;
            }
        ";
        let source = format!("{base}\n{plan}");
        let ast = ritl_syntax::parse_source(&source).expect("syntax");
        let hir = ritl_hir::lower(&ast).expect("HIR resolution");
        let semantics = ritl_semantics::lower(&hir).expect("semantics");
        let executions = ritl_execution::lower(&hir, &semantics).expect("execution");
        let error =
            MaterializationIr::from_hir(&hir.materialization_plans[0], &executions.graphs[0])
                .expect_err("parallel producer/consumer must fail");
        assert!(matches!(
            &error,
            MaterializationBuildError::Diagnostic(diagnostic) if diagnostic.code == "M2002"
        ));
        assert!(error.to_string().starts_with("M2002:"));
    }
}
