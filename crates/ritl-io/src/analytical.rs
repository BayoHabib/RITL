use std::collections::VecDeque;
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, LowerBound, UpperBound};
use ritl_hir::ActionId;
use ritl_materialization::{Bytes, MaterializationId};

use crate::{IoError, IoInstance};

/// Proof role of an analytical Chapter 3.1 result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalyticalProofRole {
    LowerBound,
    ConstructedUpperBound,
}

/// Explicit hypotheses of Theorem 3.8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeightedPartitionHypotheses {
    pub complete_objects: bool,
    pub no_recomputation: bool,
    pub free_packing: bool,
}

impl WeightedPartitionHypotheses {
    pub const THEOREM_3_8: Self = Self {
        complete_objects: true,
        no_recomputation: true,
        free_packing: true,
    };
}

/// Incoming and outgoing materialized boundaries of one action block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedBlockBoundary {
    pub actions: Vec<ActionId>,
    pub incoming: Vec<MaterializationId>,
    pub outgoing: Vec<MaterializationId>,
    pub incoming_payload: Bytes,
    pub outgoing_payload: Bytes,
}

/// One block contribution to `Phi_K(P)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedPartitionBlockWitness {
    pub boundary: WeightedBlockBoundary,
    pub incoming_excess: Bytes,
    pub outgoing_excess: Bytes,
    pub contribution: Bytes,
}

/// Witness for one fixed linear extension and contiguous partition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedPartitionWitness {
    pub compute_order: Vec<ActionId>,
    pub block_ends: Vec<usize>,
    pub blocks: Vec<WeightedPartitionBlockWitness>,
    pub phi: Bytes,
}

/// Theorem 3.8 lower bound for one declared compute order/partition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedOrderPartitionBound {
    pub role: AnalyticalProofRole,
    pub hypotheses: WeightedPartitionHypotheses,
    pub capacity: Bytes,
    pub lower_bound: LowerBound<Bytes, WeightedPartitionWitness>,
}

/// Witness attaining the maximum partition bound for one minimizing order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalWeightedPartitionWitness {
    pub minimizing_compute_order: Vec<ActionId>,
    pub maximizing_partition: WeightedPartitionWitness,
}

/// Exact evaluation of the right side of Equation 3.1.3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalWeightedPartitionBound {
    pub role: AnalyticalProofRole,
    pub hypotheses: WeightedPartitionHypotheses,
    pub capacity: Bytes,
    pub lower_bound: LowerBound<Bytes, GlobalWeightedPartitionWitness>,
    pub evaluated_linear_extensions: usize,
    pub evaluated_action_blocks: usize,
}

/// Maximum of compulsory and structural bounds. The components overlap and
/// are therefore never added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombinedIoLowerBound {
    pub role: AnalyticalProofRole,
    pub compulsory: Bytes,
    pub weighted_partition: Bytes,
    pub lower_bound: LowerBound<Bytes, CombinedIoLowerBoundWitness>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CombinedIoLowerBoundWitness {
    Compulsory,
    WeightedPartition(GlobalWeightedPartitionWitness),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnalyticalIoError {
    Instance(IoError),
    InvalidComputeOrder,
    InvalidPartition,
    LinearExtensionLimit { limit: usize },
    ArithmeticOverflow,
    InvalidMatrixOrder,
    InvalidWordCapacity,
    InvalidBlockSize { block_size: u64, capacity: u64 },
}

impl fmt::Display for AnalyticalIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Instance(error) => error.fmt(f),
            Self::InvalidComputeOrder => {
                write!(f, "I5001: compute order is not a complete linear extension")
            }
            Self::InvalidPartition => write!(
                f,
                "I5002: partition ends must be increasing, nonempty, and cover the order"
            ),
            Self::LinearExtensionLimit { limit } => write!(
                f,
                "I5003: analytical partition search exceeded its {limit}-order resource limit"
            ),
            Self::ArithmeticOverflow => {
                write!(f, "I5004: analytical I/O arithmetic overflow")
            }
            Self::InvalidMatrixOrder => {
                write!(f, "I5101: matrix order must be strictly positive")
            }
            Self::InvalidWordCapacity => {
                write!(
                    f,
                    "I5102: fast capacity must contain at least one scalar word"
                )
            }
            Self::InvalidBlockSize {
                block_size,
                capacity,
            } => write!(
                f,
                "I5103: block size {block_size} does not satisfy r^2 + 2r <= {capacity} words"
            ),
        }
    }
}

impl std::error::Error for AnalyticalIoError {}

impl From<IoError> for AnalyticalIoError {
    fn from(value: IoError) -> Self {
        Self::Instance(value)
    }
}

/// Computes the exact weighted boundary of an arbitrary nonempty action set.
///
/// # Errors
///
/// Returns an error for unknown/duplicate actions, an invalid instance, or
/// byte overflow.
pub fn weighted_block_boundary(
    instance: &IoInstance,
    actions: &[ActionId],
) -> Result<WeightedBlockBoundary, AnalyticalIoError> {
    instance.validate_structure()?;
    if actions.is_empty() {
        return Err(AnalyticalIoError::InvalidPartition);
    }
    let mut in_block = vec![false; instance.actions.len()];
    for action in actions {
        let index = action.0 as usize;
        let present = in_block
            .get_mut(index)
            .ok_or(AnalyticalIoError::InvalidComputeOrder)?;
        if *present {
            return Err(AnalyticalIoError::InvalidComputeOrder);
        }
        *present = true;
    }
    let mut produced = vec![false; instance.values.len()];
    for action in actions {
        for output in &instance.actions[action.0 as usize].outputs {
            produced[output.0 as usize] = true;
        }
    }
    let mut incoming = Vec::new();
    let mut outgoing = Vec::new();
    let mut incoming_payload = Bytes(0);
    let mut outgoing_payload = Bytes(0);
    for value in &instance.values {
        let consumers = instance
            .actions
            .iter()
            .filter(|action| action.inputs.contains(&value.id))
            .map(|action| action.id)
            .collect::<Vec<_>>();
        let consumed_in_block = consumers.iter().any(|action| in_block[action.0 as usize]);
        if !produced[value.id.0 as usize] && consumed_in_block {
            incoming.push(value.id);
            incoming_payload = add_bytes(incoming_payload, value.size)?;
        }
        let has_consumer_outside = consumers.iter().any(|action| !in_block[action.0 as usize]);
        if produced[value.id.0 as usize] && (value.observed || has_consumer_outside) {
            outgoing.push(value.id);
            outgoing_payload = add_bytes(outgoing_payload, value.size)?;
        }
    }
    Ok(WeightedBlockBoundary {
        actions: actions.to_vec(),
        incoming,
        outgoing,
        incoming_payload,
        outgoing_payload,
    })
}

/// Evaluates `Phi_K(P)` for one complete linear extension and contiguous
/// partition.
///
/// # Errors
///
/// Returns an error for an invalid order/partition or arithmetic overflow.
pub fn weighted_partition_bound(
    instance: &IoInstance,
    capacity: Bytes,
    compute_order: &[ActionId],
    block_ends: &[usize],
) -> Result<FixedOrderPartitionBound, AnalyticalIoError> {
    validate_linear_extension(instance, compute_order)?;
    let witness = partition_witness(instance, capacity, compute_order, block_ends)?;
    Ok(FixedOrderPartitionBound {
        role: AnalyticalProofRole::LowerBound,
        hypotheses: WeightedPartitionHypotheses::THEOREM_3_8,
        capacity,
        lower_bound: LowerBound {
            value: witness.phi,
            witnesses: vec![witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

/// Exhaustively evaluates `min_order max_partition Phi_K(P)` without
/// relabeling a truncated search as a theorem.
///
/// # Errors
///
/// Returns an explicit order-limit, instance, partition, or arithmetic error.
pub fn global_weighted_partition_lower_bound(
    instance: &IoInstance,
    capacity: Bytes,
    max_linear_extensions: usize,
) -> Result<GlobalWeightedPartitionBound, AnalyticalIoError> {
    instance.validate_structure()?;
    if max_linear_extensions == 0 {
        return Err(AnalyticalIoError::LinearExtensionLimit { limit: 0 });
    }
    if instance.actions.is_empty() {
        return Ok(GlobalWeightedPartitionBound {
            role: AnalyticalProofRole::LowerBound,
            hypotheses: WeightedPartitionHypotheses::THEOREM_3_8,
            capacity,
            lower_bound: LowerBound {
                value: Bytes(0),
                witnesses: Vec::new(),
                evidence_source: EvidenceSource::DerivedProof,
            },
            evaluated_linear_extensions: 1,
            evaluated_action_blocks: 0,
        });
    }
    let mut search = PartitionSearch {
        instance,
        capacity,
        max_linear_extensions,
        completed: vec![false; instance.actions.len()],
        order: Vec::with_capacity(instance.actions.len()),
        evaluated_linear_extensions: 0,
        evaluated_action_blocks: 0,
        best: None,
    };
    search.enumerate()?;
    let best = search.best.ok_or(AnalyticalIoError::InvalidComputeOrder)?;
    Ok(GlobalWeightedPartitionBound {
        role: AnalyticalProofRole::LowerBound,
        hypotheses: WeightedPartitionHypotheses::THEOREM_3_8,
        capacity,
        lower_bound: LowerBound {
            value: best.maximizing_partition.phi,
            witnesses: vec![best],
            evidence_source: EvidenceSource::DerivedProof,
        },
        evaluated_linear_extensions: search.evaluated_linear_extensions,
        evaluated_action_blocks: search.evaluated_action_blocks,
    })
}

/// Combines the compulsory and structural results by maximum.
///
/// # Errors
///
/// Returns any error from the exact analytical order search.
pub fn combined_io_lower_bound(
    instance: &IoInstance,
    capacity: Bytes,
    max_linear_extensions: usize,
) -> Result<CombinedIoLowerBound, AnalyticalIoError> {
    let compulsory = instance.compulsory_traffic_lower_bound()?;
    let partition =
        global_weighted_partition_lower_bound(instance, capacity, max_linear_extensions)?;
    let value = compulsory.value.max(partition.lower_bound.value);
    let mut witnesses = Vec::new();
    if compulsory.value == value {
        witnesses.push(CombinedIoLowerBoundWitness::Compulsory);
    }
    if partition.lower_bound.value == value {
        if let Some(witness) = partition.lower_bound.witnesses.first() {
            witnesses.push(CombinedIoLowerBoundWitness::WeightedPartition(
                witness.clone(),
            ));
        }
    }
    Ok(CombinedIoLowerBound {
        role: AnalyticalProofRole::LowerBound,
        compulsory: compulsory.value,
        weighted_partition: partition.lower_bound.value,
        lower_bound: LowerBound {
            value,
            witnesses,
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

struct PartitionSearch<'a> {
    instance: &'a IoInstance,
    capacity: Bytes,
    max_linear_extensions: usize,
    completed: Vec<bool>,
    order: Vec<ActionId>,
    evaluated_linear_extensions: usize,
    evaluated_action_blocks: usize,
    best: Option<GlobalWeightedPartitionWitness>,
}

impl PartitionSearch<'_> {
    fn enumerate(&mut self) -> Result<(), AnalyticalIoError> {
        if self.order.len() == self.instance.actions.len() {
            if self.evaluated_linear_extensions >= self.max_linear_extensions {
                return Err(AnalyticalIoError::LinearExtensionLimit {
                    limit: self.max_linear_extensions,
                });
            }
            self.evaluated_linear_extensions += 1;
            let maximizing_partition = maximum_partition_for_order(
                self.instance,
                self.capacity,
                &self.order,
                &mut self.evaluated_action_blocks,
            )?;
            let candidate = GlobalWeightedPartitionWitness {
                minimizing_compute_order: self.order.clone(),
                maximizing_partition,
            };
            if self.best.as_ref().is_none_or(|current| {
                candidate.maximizing_partition.phi < current.maximizing_partition.phi
            }) {
                self.best = Some(candidate);
            }
            return Ok(());
        }
        let enabled = self
            .instance
            .actions
            .iter()
            .filter(|action| {
                !self.completed[action.id.0 as usize]
                    && action
                        .predecessors
                        .iter()
                        .all(|predecessor| self.completed[predecessor.0 as usize])
            })
            .map(|action| action.id)
            .collect::<Vec<_>>();
        if enabled.is_empty() {
            return Err(AnalyticalIoError::InvalidComputeOrder);
        }
        for action in enabled {
            self.completed[action.0 as usize] = true;
            self.order.push(action);
            self.enumerate()?;
            self.order.pop();
            self.completed[action.0 as usize] = false;
        }
        Ok(())
    }
}

fn maximum_partition_for_order(
    instance: &IoInstance,
    capacity: Bytes,
    order: &[ActionId],
    evaluated_blocks: &mut usize,
) -> Result<WeightedPartitionWitness, AnalyticalIoError> {
    let length = order.len();
    let mut block_values = vec![vec![Bytes(0); length + 1]; length];
    let mut block_witnesses = vec![vec![None; length + 1]; length];
    for start in 0..length {
        for end in (start + 1)..=length {
            let block = block_witness(instance, capacity, &order[start..end])?;
            block_values[start][end] = block.contribution;
            block_witnesses[start][end] = Some(block);
            *evaluated_blocks = evaluated_blocks
                .checked_add(1)
                .ok_or(AnalyticalIoError::ArithmeticOverflow)?;
        }
    }
    let mut best = vec![None::<Bytes>; length + 1];
    let mut previous = vec![None::<usize>; length + 1];
    best[0] = Some(Bytes(0));
    for end in 1..=length {
        for start in 0..end {
            let prefix = best[start].ok_or(AnalyticalIoError::InvalidPartition)?;
            let candidate = add_bytes(prefix, block_values[start][end])?;
            if best[end].is_none_or(|current| candidate > current) {
                best[end] = Some(candidate);
                previous[end] = Some(start);
            }
        }
    }
    let phi = best[length].ok_or(AnalyticalIoError::InvalidPartition)?;
    let mut ranges = VecDeque::new();
    let mut end = length;
    while end > 0 {
        let start = previous[end].ok_or(AnalyticalIoError::InvalidPartition)?;
        ranges.push_front((start, end));
        end = start;
    }
    let mut block_ends = Vec::new();
    let mut blocks = Vec::new();
    for (start, end) in ranges {
        block_ends.push(end);
        blocks.push(
            block_witnesses[start][end]
                .clone()
                .ok_or(AnalyticalIoError::InvalidPartition)?,
        );
    }
    Ok(WeightedPartitionWitness {
        compute_order: order.to_vec(),
        block_ends,
        blocks,
        phi,
    })
}

fn validate_linear_extension(
    instance: &IoInstance,
    order: &[ActionId],
) -> Result<(), AnalyticalIoError> {
    instance.validate_structure()?;
    if order.len() != instance.actions.len() {
        return Err(AnalyticalIoError::InvalidComputeOrder);
    }
    let mut position = vec![None::<usize>; instance.actions.len()];
    for (index, action) in order.iter().copied().enumerate() {
        let slot = position
            .get_mut(action.0 as usize)
            .ok_or(AnalyticalIoError::InvalidComputeOrder)?;
        if slot.is_some() {
            return Err(AnalyticalIoError::InvalidComputeOrder);
        }
        *slot = Some(index);
    }
    for action in &instance.actions {
        let action_position =
            position[action.id.0 as usize].ok_or(AnalyticalIoError::InvalidComputeOrder)?;
        if action.predecessors.iter().any(|predecessor| {
            position[predecessor.0 as usize].is_none_or(|index| index >= action_position)
        }) {
            return Err(AnalyticalIoError::InvalidComputeOrder);
        }
    }
    Ok(())
}

fn partition_witness(
    instance: &IoInstance,
    capacity: Bytes,
    compute_order: &[ActionId],
    block_ends: &[usize],
) -> Result<WeightedPartitionWitness, AnalyticalIoError> {
    if compute_order.is_empty() {
        if block_ends.is_empty() {
            return Ok(WeightedPartitionWitness {
                compute_order: Vec::new(),
                block_ends: Vec::new(),
                blocks: Vec::new(),
                phi: Bytes(0),
            });
        }
        return Err(AnalyticalIoError::InvalidPartition);
    }
    if block_ends.is_empty()
        || block_ends.last().copied() != Some(compute_order.len())
        || block_ends.windows(2).any(|pair| pair[0] >= pair[1])
        || block_ends[0] == 0
    {
        return Err(AnalyticalIoError::InvalidPartition);
    }
    let mut start = 0usize;
    let mut blocks = Vec::new();
    let mut phi = Bytes(0);
    for end in block_ends {
        if *end > compute_order.len() || *end <= start {
            return Err(AnalyticalIoError::InvalidPartition);
        }
        let block = block_witness(instance, capacity, &compute_order[start..*end])?;
        phi = add_bytes(phi, block.contribution)?;
        blocks.push(block);
        start = *end;
    }
    Ok(WeightedPartitionWitness {
        compute_order: compute_order.to_vec(),
        block_ends: block_ends.to_vec(),
        blocks,
        phi,
    })
}

fn block_witness(
    instance: &IoInstance,
    capacity: Bytes,
    actions: &[ActionId],
) -> Result<WeightedPartitionBlockWitness, AnalyticalIoError> {
    let boundary = weighted_block_boundary(instance, actions)?;
    let incoming_excess = Bytes(boundary.incoming_payload.0.saturating_sub(capacity.0));
    let outgoing_excess = Bytes(boundary.outgoing_payload.0.saturating_sub(capacity.0));
    let contribution = add_bytes(incoming_excess, outgoing_excess)?;
    Ok(WeightedPartitionBlockWitness {
        boundary,
        incoming_excess,
        outgoing_excess,
        contribution,
    })
}

fn add_bytes(left: Bytes, right: Bytes) -> Result<Bytes, AnalyticalIoError> {
    left.0
        .checked_add(right.0)
        .map(Bytes)
        .ok_or(AnalyticalIoError::ArithmeticOverflow)
}

/// Scalar-word unit used by the matrix-product theorems. It is intentionally
/// distinct from bytes and elapsed time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Words(pub u128);

impl fmt::Display for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} words", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GemmAlgorithmClass {
    ClassicalScalarMacNoRecomputation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GemmBoundaryConvention {
    EmptyFastInputsBackingOutputBacking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GemmAccumulatorPolicy {
    PersistentSpillReloadNoDiscard,
}

/// Assumption 3.11, including its boundary convention and scalar-word unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassicalGemmAssumptions {
    pub algorithm: GemmAlgorithmClass,
    pub order: u64,
    pub fast_capacity_words: u64,
    pub boundary: GemmBoundaryConvention,
    pub accumulator_policy: GemmAccumulatorPolicy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GemmLowerBoundWitness {
    CompulsoryBoundary,
    LoomisWhitneyPhases,
}

/// Theorem 3.13 with both finite terms preserved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassicalGemmLowerBound {
    pub role: AnalyticalProofRole,
    pub assumptions: ClassicalGemmAssumptions,
    pub compulsory_term: Words,
    pub geometric_term: Words,
    pub lower_bound: LowerBound<Words, GemmLowerBoundWitness>,
}

/// Rectangular `X_(Bxd) W_(dxh)` specialization stated after Proposition
/// 3.14. No matching rectangular upper bound is claimed by this record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectangularGemmAssumptions {
    pub algorithm: GemmAlgorithmClass,
    pub batch: u64,
    pub inner: u64,
    pub output: u64,
    pub fast_capacity_words: u64,
    pub boundary: GemmBoundaryConvention,
    pub accumulator_policy: GemmAccumulatorPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RectangularGemmLowerBound {
    pub role: AnalyticalProofRole,
    pub assumptions: RectangularGemmAssumptions,
    pub compulsory_term: Words,
    pub geometric_term: Words,
    pub lower_bound: LowerBound<Words, GemmLowerBoundWitness>,
}

/// Exact traffic audit of Proposition 3.14's constructed blocked schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedGemmWitness {
    pub order: u64,
    pub fast_capacity_words: u64,
    pub block_size: u64,
    pub tile_count: u64,
    pub peak_fast_words: Words,
    pub a_load_words: Words,
    pub b_load_words: Words,
    pub c_store_words: Words,
    pub total_words: Words,
}

/// Exact declared construction plus its distinct upper-bound proof role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedGemmUpperBound {
    pub role: AnalyticalProofRole,
    pub assumptions: ClassicalGemmAssumptions,
    pub declared_traffic: Exact<Words, BlockedGemmWitness>,
    pub optimum_upper_bound: UpperBound<Words, BlockedGemmWitness>,
}

/// Computes the exact finite-word lower bound
/// `max(3n^2, ceil(n^3/sqrt(M) - M))`.
///
/// # Errors
///
/// Returns an error for zero dimensions/capacity or checked arithmetic
/// overflow. No floating-point approximation is used.
pub fn classical_gemm_io_lower_bound(
    order: u64,
    fast_capacity_words: u64,
) -> Result<ClassicalGemmLowerBound, AnalyticalIoError> {
    let assumptions = gemm_assumptions(order, fast_capacity_words)?;
    let n = u128::from(order);
    let m = u128::from(fast_capacity_words);
    let n2 = checked_mul(n, n)?;
    let n3 = checked_mul(n2, n)?;
    let compulsory_term = Words(checked_mul(3, n2)?);
    let radical_ceil = ceil_div_sqrt(n3, m)?;
    let geometric_term = Words(radical_ceil.saturating_sub(m));
    let value = compulsory_term.max(geometric_term);
    let mut witnesses = Vec::new();
    if compulsory_term == value {
        witnesses.push(GemmLowerBoundWitness::CompulsoryBoundary);
    }
    if geometric_term == value {
        witnesses.push(GemmLowerBoundWitness::LoomisWhitneyPhases);
    }
    Ok(ClassicalGemmLowerBound {
        role: AnalyticalProofRole::LowerBound,
        assumptions,
        compulsory_term,
        geometric_term,
        lower_bound: LowerBound {
            value,
            witnesses,
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

/// Computes the rectangular lower bound
/// `max(Bd + dh + Bh, ceil(Bdh/sqrt(M) - M))` in scalar words.
///
/// # Errors
///
/// Returns an error for zero extents/capacity or checked arithmetic overflow.
pub fn rectangular_gemm_io_lower_bound(
    batch: u64,
    inner: u64,
    output: u64,
    fast_capacity_words: u64,
) -> Result<RectangularGemmLowerBound, AnalyticalIoError> {
    if batch == 0 || inner == 0 || output == 0 {
        return Err(AnalyticalIoError::InvalidMatrixOrder);
    }
    if fast_capacity_words == 0 {
        return Err(AnalyticalIoError::InvalidWordCapacity);
    }
    let b = u128::from(batch);
    let d = u128::from(inner);
    let h = u128::from(output);
    let m = u128::from(fast_capacity_words);
    let bd = checked_mul(b, d)?;
    let dh = checked_mul(d, h)?;
    let bh = checked_mul(b, h)?;
    let compulsory_term = Words(checked_add_words(checked_add_words(bd, dh)?, bh)?);
    let updates = checked_mul(bd, h)?;
    let geometric_term = Words(ceil_div_sqrt(updates, m)?.saturating_sub(m));
    let value = compulsory_term.max(geometric_term);
    let mut witnesses = Vec::new();
    if compulsory_term == value {
        witnesses.push(GemmLowerBoundWitness::CompulsoryBoundary);
    }
    if geometric_term == value {
        witnesses.push(GemmLowerBoundWitness::LoomisWhitneyPhases);
    }
    Ok(RectangularGemmLowerBound {
        role: AnalyticalProofRole::LowerBound,
        assumptions: RectangularGemmAssumptions {
            algorithm: GemmAlgorithmClass::ClassicalScalarMacNoRecomputation,
            batch,
            inner,
            output,
            fast_capacity_words,
            boundary: GemmBoundaryConvention::EmptyFastInputsBackingOutputBacking,
            accumulator_policy: GemmAccumulatorPolicy::PersistentSpillReloadNoDiscard,
        },
        compulsory_term,
        geometric_term,
        lower_bound: LowerBound {
            value,
            witnesses,
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

/// Audits Proposition 3.14 for a declared output-stationary block size.
///
/// # Errors
///
/// Returns an error unless `r>=1` and `r^2+2r<=M`, or if arithmetic overflows.
pub fn blocked_gemm_io_upper_bound(
    order: u64,
    fast_capacity_words: u64,
    block_size: u64,
) -> Result<BlockedGemmUpperBound, AnalyticalIoError> {
    let assumptions = gemm_assumptions(order, fast_capacity_words)?;
    if block_size == 0 {
        return Err(AnalyticalIoError::InvalidBlockSize {
            block_size,
            capacity: fast_capacity_words,
        });
    }
    let r = u128::from(block_size);
    let peak = checked_add_words(checked_mul(r, r)?, checked_mul(2, r)?)?;
    if peak > u128::from(fast_capacity_words) {
        return Err(AnalyticalIoError::InvalidBlockSize {
            block_size,
            capacity: fast_capacity_words,
        });
    }
    let n = u128::from(order);
    let n2 = checked_mul(n, n)?;
    let tile_count = order.div_ceil(block_size);
    let per_input = checked_mul(n2, u128::from(tile_count))?;
    let total = checked_add_words(checked_mul(2, per_input)?, n2)?;
    let witness = BlockedGemmWitness {
        order,
        fast_capacity_words,
        block_size,
        tile_count,
        peak_fast_words: Words(peak),
        a_load_words: Words(per_input),
        b_load_words: Words(per_input),
        c_store_words: Words(n2),
        total_words: Words(total),
    };
    Ok(BlockedGemmUpperBound {
        role: AnalyticalProofRole::ConstructedUpperBound,
        assumptions,
        declared_traffic: Exact {
            value: Words(total),
            witnesses: vec![witness.clone()],
            evidence_source: EvidenceSource::DerivedProof,
        },
        optimum_upper_bound: UpperBound {
            value: Words(total),
            witnesses: vec![witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

/// Chooses `min(n, floor(sqrt(M+1))-1)` from Proposition 3.14.
///
/// # Errors
///
/// Returns an error when `n=0` or `M<3`.
pub fn recommended_gemm_block_size(
    order: u64,
    fast_capacity_words: u64,
) -> Result<u64, AnalyticalIoError> {
    if order == 0 {
        return Err(AnalyticalIoError::InvalidMatrixOrder);
    }
    if fast_capacity_words < 3 {
        return Err(AnalyticalIoError::InvalidWordCapacity);
    }
    let root = integer_sqrt(u128::from(fast_capacity_words) + 1);
    let candidate = root.saturating_sub(1).min(u128::from(order));
    u64::try_from(candidate).map_err(|_| AnalyticalIoError::ArithmeticOverflow)
}

fn gemm_assumptions(
    order: u64,
    fast_capacity_words: u64,
) -> Result<ClassicalGemmAssumptions, AnalyticalIoError> {
    if order == 0 {
        return Err(AnalyticalIoError::InvalidMatrixOrder);
    }
    if fast_capacity_words == 0 {
        return Err(AnalyticalIoError::InvalidWordCapacity);
    }
    Ok(ClassicalGemmAssumptions {
        algorithm: GemmAlgorithmClass::ClassicalScalarMacNoRecomputation,
        order,
        fast_capacity_words,
        boundary: GemmBoundaryConvention::EmptyFastInputsBackingOutputBacking,
        accumulator_policy: GemmAccumulatorPolicy::PersistentSpillReloadNoDiscard,
    })
}

fn ceil_div_sqrt(numerator: u128, radicand: u128) -> Result<u128, AnalyticalIoError> {
    let target = checked_mul(numerator, numerator)?;
    let required_square = target / radicand + u128::from(!target.is_multiple_of(radicand));
    let mut low = 0u128;
    let mut high = numerator;
    while low < high {
        let middle = low + (high - low) / 2;
        let square = checked_mul(middle, middle)?;
        if square >= required_square {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Ok(low)
}

fn integer_sqrt(value: u128) -> u128 {
    if value < 2 {
        return value;
    }
    let mut low = 1u128;
    let mut high = value / 2 + 1;
    let mut result = 1u128;
    while low <= high {
        let middle = low + (high - low) / 2;
        if middle <= value / middle {
            result = middle;
            low = middle + 1;
        } else {
            high = middle - 1;
        }
    }
    result
}

fn checked_mul(left: u128, right: u128) -> Result<u128, AnalyticalIoError> {
    left.checked_mul(right)
        .ok_or(AnalyticalIoError::ArithmeticOverflow)
}

fn checked_add_words(left: u128, right: u128) -> Result<u128, AnalyticalIoError> {
    left.checked_add(right)
        .ok_or(AnalyticalIoError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hir::ExecutionModuleId;

    use crate::{IoAction, IoValue};

    fn spill_example() -> IoInstance {
        let mut actions = Vec::new();
        for index in 0..6u32 {
            let pair = index % 3;
            let is_consumer = index >= 3;
            actions.push(IoAction {
                id: ActionId(index),
                name: if is_consumer {
                    format!("b{}", pair + 1)
                } else {
                    format!("a{}", pair + 1)
                },
                predecessors: if is_consumer {
                    vec![ActionId(pair)]
                } else {
                    Vec::new()
                },
                inputs: if is_consumer {
                    vec![MaterializationId(3 + pair)]
                } else {
                    vec![MaterializationId(pair)]
                },
                outputs: if is_consumer {
                    vec![MaterializationId(6 + pair)]
                } else {
                    vec![MaterializationId(3 + pair)]
                },
            });
        }
        let mut values = Vec::new();
        for index in 0..9u32 {
            values.push(IoValue {
                id: MaterializationId(index),
                name: match index {
                    0..=2 => format!("x{}", index + 1),
                    3..=5 => format!("u{}", index - 2),
                    _ => format!("y{}", index - 5),
                },
                size: Bytes(2),
                source: index < 3,
                observed: index >= 6,
                producer: match index {
                    0..=2 => None,
                    _ => Some(ActionId(index - 3)),
                },
            });
        }
        IoInstance {
            name: "spill.io".to_owned(),
            execution: ExecutionModuleId(0),
            actions,
            values,
            sources: (0..3).map(MaterializationId).collect(),
            observed: (6..9).map(MaterializationId).collect(),
        }
    }

    #[test]
    fn producer_first_partition_reproduces_eight_byte_bound() {
        let io = spill_example();
        let producer_first = (0..6).map(ActionId).collect::<Vec<_>>();
        let bound = weighted_partition_bound(&io, Bytes(4), &producer_first, &[3, 6]).unwrap();
        assert_eq!(bound.lower_bound.value, Bytes(8));
        let witness = &bound.lower_bound.witnesses[0];
        assert_eq!(witness.blocks[0].boundary.incoming_payload, Bytes(6));
        assert_eq!(witness.blocks[0].boundary.outgoing_payload, Bytes(6));
        assert_eq!(witness.blocks[1].boundary.incoming_payload, Bytes(6));
        assert_eq!(witness.blocks[1].boundary.outgoing_payload, Bytes(6));
    }

    #[test]
    fn global_partition_bound_minimizes_over_all_ninety_orders() {
        let io = spill_example();
        let result = global_weighted_partition_lower_bound(&io, Bytes(4), 100).unwrap();
        assert_eq!(result.evaluated_linear_extensions, 90);
        assert_eq!(result.lower_bound.value, Bytes(4));
        let combined = combined_io_lower_bound(&io, Bytes(4), 100).unwrap();
        assert_eq!(combined.compulsory, Bytes(12));
        assert_eq!(combined.weighted_partition, Bytes(4));
        assert_eq!(combined.lower_bound.value, Bytes(12));
    }

    #[test]
    fn partition_search_limit_is_not_a_bound() {
        let io = spill_example();
        assert_eq!(
            global_weighted_partition_lower_bound(&io, Bytes(4), 1),
            Err(AnalyticalIoError::LinearExtensionLimit { limit: 1 })
        );
    }

    #[test]
    fn gemm_lower_and_blocked_upper_preserve_proof_roles() {
        let lower = classical_gemm_io_lower_bound(16, 64).unwrap();
        assert_eq!(lower.compulsory_term, Words(768));
        assert_eq!(lower.geometric_term, Words(448));
        assert_eq!(lower.lower_bound.value, Words(768));
        assert_eq!(lower.role, AnalyticalProofRole::LowerBound);

        let upper = blocked_gemm_io_upper_bound(16, 64, 7).unwrap();
        assert_eq!(upper.declared_traffic.value, Words(1_792));
        assert_eq!(
            upper.declared_traffic.witnesses[0].peak_fast_words,
            Words(63)
        );
        assert_eq!(upper.role, AnalyticalProofRole::ConstructedUpperBound);
        assert_eq!(upper.optimum_upper_bound.value, Words(1_792));
    }

    #[test]
    fn divisible_block_formula_and_recommended_tile_match_book() {
        assert_eq!(recommended_gemm_block_size(16, 80).unwrap(), 8);
        let upper = blocked_gemm_io_upper_bound(16, 80, 8).unwrap();
        assert_eq!(upper.declared_traffic.value, Words(1_280));
        assert_eq!(upper.declared_traffic.witnesses[0].tile_count, 2);
        assert_eq!(
            upper.declared_traffic.witnesses[0].peak_fast_words,
            Words(80)
        );
    }

    #[test]
    fn rectangular_projection_bound_keeps_its_separate_hypotheses() {
        let lower = rectangular_gemm_io_lower_bound(64, 64, 64, 64).unwrap();
        assert_eq!(lower.compulsory_term, Words(12_288));
        assert_eq!(lower.geometric_term, Words(32_704));
        assert_eq!(lower.lower_bound.value, Words(32_704));
        assert_eq!(lower.assumptions.batch, 64);
        assert_eq!(lower.role, AnalyticalProofRole::LowerBound);
    }

    #[test]
    fn illegal_block_and_overflow_are_explicit() {
        assert_eq!(
            blocked_gemm_io_upper_bound(16, 64, 8),
            Err(AnalyticalIoError::InvalidBlockSize {
                block_size: 8,
                capacity: 64
            })
        );
        assert_eq!(
            classical_gemm_io_lower_bound(u64::MAX, 3),
            Err(AnalyticalIoError::ArithmeticOverflow)
        );
    }
}
