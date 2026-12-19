use std::fmt;

use ritl_analysis::{EvidenceSource, Exact};
use ritl_hash::Digest;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionShape {
    pub batch: u128,
    pub heads: u128,
    pub query_rows: u128,
    pub key_rows: u128,
    pub query_key_width: u128,
    pub value_width: u128,
    pub scalar_bytes: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionWork {
    pub multiplications: u128,
    pub additions: u128,
    pub subtractions: u128,
    pub maxima: u128,
    pub exponentials: u128,
    pub reciprocals: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionAccesses {
    pub query_references: u128,
    pub query_distinct_elements: u128,
    pub key_references: u128,
    pub key_distinct_elements: u128,
    pub probability_references: u128,
    pub probability_distinct_elements: u128,
    pub value_references: u128,
    pub value_distinct_elements: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttentionBoundary {
    ExternalTensors,
    ScoreProbabilityIntermediate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionBoundaryLedger {
    pub boundary: AttentionBoundary,
    pub payload_bytes: u128,
    pub event_count: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionStorePeaks {
    pub compute_side_bytes: u128,
    pub intermediate_side_bytes: u128,
    pub common_external_backing_allocations_excluded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttentionCandidate {
    Materialized,
    RowStreaming,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionCandidateLedger {
    pub candidate: AttentionCandidate,
    pub external: AttentionBoundaryLedger,
    pub score_probability: AttentionBoundaryLedger,
    pub raw_peaks: AttentionStorePeaks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionChainDemand {
    pub primitive_depth: u128,
    pub multiplications: u128,
    pub additions: u128,
    pub maxima: u128,
    pub subtractions: u128,
    pub exponentials: u128,
    pub reciprocals: u128,
    pub elapsed_time_claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedShapeAttentionDemand {
    pub shape: AttentionShape,
    pub attention_rows: u128,
    pub scores: u128,
    pub work: AttentionWork,
    pub accesses: AttentionAccesses,
    pub materialized: AttentionCandidateLedger,
    pub row_streaming: AttentionCandidateLedger,
    pub row_minus_materialized_external_payload_bytes: u128,
    pub local_left_fold_chain: AttentionChainDemand,
    pub scale_constant_is_immediate_with_zero_demand: bool,
    pub reciprocal_and_scalar_division_are_distinct_primitives: bool,
    pub contains_machine_binding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnlineSoftmaxInvariantWitness {
    pub finite_scores_assumption_artifact: Digest,
    pub exact_real_arithmetic_contract: Digest,
    pub blocks_are_nonempty_and_partition_all_keys: bool,
    pub running_normalizer_strictly_positive: bool,
    pub finite_precision_equivalence_claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineAttentionLedger {
    pub shape: AttentionShape,
    pub block_sizes: Vec<u128>,
    pub block_count: u128,
    pub largest_block: u128,
    pub work: AttentionWork,
    pub external: AttentionBoundaryLedger,
    pub score_probability: AttentionBoundaryLedger,
    pub raw_peaks: AttentionStorePeaks,
    pub same_external_payload_as_row_streaming: bool,
    pub reuses_blocks_in_increasing_order: bool,
    pub contains_machine_binding: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttentionError {
    ZeroDimensionOrWidth,
    EmptyBlockPartition,
    ZeroBlock,
    BlockPartitionDoesNotCoverKeys { covered: u128, keys: u128 },
    MissingArtifact(&'static str),
    ArithmeticOverflow,
}

impl fmt::Display for AttentionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDimensionOrWidth => {
                write!(f, "attention dimensions and scalar width must be positive")
            }
            Self::EmptyBlockPartition => {
                write!(f, "online attention needs a nonempty block partition")
            }
            Self::ZeroBlock => write!(f, "online attention blocks must be nonempty"),
            Self::BlockPartitionDoesNotCoverKeys { covered, keys } => write!(
                f,
                "online attention blocks cover {covered} keys, expected exactly {keys}"
            ),
            Self::MissingArtifact(kind) => {
                write!(f, "online attention is missing its {kind} artifact")
            }
            Self::ArithmeticOverflow => write!(f, "attention demand arithmetic overflow"),
        }
    }
}

impl std::error::Error for AttentionError {}

/// Proposition 6.18 and Equations 6.52-6.58 under the fixed accounting convention.
pub fn fixed_shape_attention_demand(
    shape: AttentionShape,
) -> Result<Exact<FixedShapeAttentionDemand>, AttentionError> {
    validate_shape(shape)?;
    let bh = checked_mul(shape.batch, shape.heads)?;
    let attention_rows = checked_mul(bh, shape.query_rows)?;
    let scores = checked_mul(attention_rows, shape.key_rows)?;
    let d_plus_dv_plus_two =
        checked_add(checked_add(shape.query_key_width, shape.value_width)?, 2)?;
    let multiplications = checked_mul(scores, d_plus_dv_plus_two)?;
    let score_additions = checked_mul(scores, shape.query_key_width - 1)?;
    let softmax_additions = checked_mul(attention_rows, shape.key_rows - 1)?;
    let output_additions = checked_mul(
        checked_mul(attention_rows, shape.value_width)?,
        shape.key_rows - 1,
    )?;
    let additions = checked_add(
        checked_add(score_additions, softmax_additions)?,
        output_additions,
    )?;
    let work = AttentionWork {
        multiplications,
        additions,
        subtractions: scores,
        maxima: softmax_additions,
        exponentials: scores,
        reciprocals: attention_rows,
    };

    let score_operand_references = checked_mul(scores, shape.query_key_width)?;
    let value_operand_references = checked_mul(scores, shape.value_width)?;
    let query_distinct = checked_mul(attention_rows, shape.query_key_width)?;
    let key_distinct = checked_mul(checked_mul(bh, shape.key_rows)?, shape.query_key_width)?;
    let value_distinct = checked_mul(checked_mul(bh, shape.key_rows)?, shape.value_width)?;
    let accesses = AttentionAccesses {
        query_references: score_operand_references,
        query_distinct_elements: query_distinct,
        key_references: score_operand_references,
        key_distinct_elements: key_distinct,
        probability_references: value_operand_references,
        probability_distinct_elements: scores,
        value_references: value_operand_references,
        value_distinct_elements: value_distinct,
    };

    let query_words = checked_mul(shape.query_rows, shape.query_key_width)?;
    let key_words = checked_mul(shape.key_rows, shape.query_key_width)?;
    let value_words = checked_mul(shape.key_rows, shape.value_width)?;
    let output_words = checked_mul(shape.query_rows, shape.value_width)?;
    let common_tensor_words = checked_mul(
        bh,
        checked_add(
            checked_add(query_words, key_words)?,
            checked_add(value_words, output_words)?,
        )?,
    )?;
    let materialized_external_payload = checked_mul(common_tensor_words, shape.scalar_bytes)?;
    let materialized_intermediate_payload =
        checked_mul(checked_mul(4, scores)?, shape.scalar_bytes)?;
    let materialized_compute_words =
        checked_add(common_tensor_words, checked_add(shape.key_rows, 2)?)?;
    let materialized = AttentionCandidateLedger {
        candidate: AttentionCandidate::Materialized,
        external: AttentionBoundaryLedger {
            boundary: AttentionBoundary::ExternalTensors,
            payload_bytes: materialized_external_payload,
            event_count: 4,
        },
        score_probability: AttentionBoundaryLedger {
            boundary: AttentionBoundary::ScoreProbabilityIntermediate,
            payload_bytes: materialized_intermediate_payload,
            event_count: checked_mul(4, attention_rows)?,
        },
        raw_peaks: AttentionStorePeaks {
            compute_side_bytes: checked_mul(materialized_compute_words, shape.scalar_bytes)?,
            intermediate_side_bytes: checked_mul(checked_mul(2, scores)?, shape.scalar_bytes)?,
            common_external_backing_allocations_excluded: true,
        },
    };

    let repeated_key_words = checked_mul(shape.query_rows, key_words)?;
    let repeated_value_words = checked_mul(shape.query_rows, value_words)?;
    let row_external_words = checked_mul(
        bh,
        checked_add(
            checked_add(query_words, repeated_key_words)?,
            checked_add(repeated_value_words, output_words)?,
        )?,
    )?;
    let row_external_payload = checked_mul(row_external_words, shape.scalar_bytes)?;
    let row_peak_words = checked_add(
        checked_add(shape.query_key_width, shape.key_rows)?,
        checked_add(shape.value_width, 2)?,
    )?;
    let row_streaming = AttentionCandidateLedger {
        candidate: AttentionCandidate::RowStreaming,
        external: AttentionBoundaryLedger {
            boundary: AttentionBoundary::ExternalTensors,
            payload_bytes: row_external_payload,
            event_count: checked_mul(4, attention_rows)?,
        },
        score_probability: AttentionBoundaryLedger {
            boundary: AttentionBoundary::ScoreProbabilityIntermediate,
            payload_bytes: 0,
            event_count: 0,
        },
        raw_peaks: AttentionStorePeaks {
            compute_side_bytes: checked_mul(row_peak_words, shape.scalar_bytes)?,
            intermediate_side_bytes: 0,
            common_external_backing_allocations_excluded: true,
        },
    };
    let repeated_scan_difference = checked_mul(
        checked_mul(
            checked_mul(
                checked_mul(bh, shape.key_rows)?,
                checked_add(shape.query_key_width, shape.value_width)?,
            )?,
            shape.query_rows - 1,
        )?,
        shape.scalar_bytes,
    )?;
    debug_assert_eq!(
        row_external_payload - materialized_external_payload,
        repeated_scan_difference
    );

    let chain_additions = checked_add(shape.query_key_width, checked_mul(2, shape.key_rows)?)?
        .checked_sub(3)
        .ok_or(AttentionError::ArithmeticOverflow)?;
    let local_left_fold_chain = AttentionChainDemand {
        primitive_depth: checked_add(
            checked_add(shape.query_key_width, checked_mul(3, shape.key_rows)?)?,
            3,
        )?,
        multiplications: 4,
        additions: chain_additions,
        maxima: shape.key_rows - 1,
        subtractions: 1,
        exponentials: 1,
        reciprocals: 1,
        elapsed_time_claimed: false,
    };

    Ok(Exact {
        value: FixedShapeAttentionDemand {
            shape,
            attention_rows,
            scores,
            work,
            accesses,
            materialized,
            row_streaming,
            row_minus_materialized_external_payload_bytes: repeated_scan_difference,
            local_left_fold_chain,
            scale_constant_is_immediate_with_zero_demand: true,
            reciprocal_and_scalar_division_are_distinct_primitives: true,
            contains_machine_binding: false,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Equations 6.63-6.66 and the hypotheses of Proposition 6.19.
pub fn online_attention_demand(
    shape: AttentionShape,
    block_sizes: Vec<u128>,
    finite_scores_assumption_artifact: Digest,
    exact_real_arithmetic_contract: Digest,
) -> Result<Exact<OnlineAttentionLedger, OnlineSoftmaxInvariantWitness>, AttentionError> {
    validate_shape(shape)?;
    if block_sizes.is_empty() {
        return Err(AttentionError::EmptyBlockPartition);
    }
    if block_sizes.contains(&0) {
        return Err(AttentionError::ZeroBlock);
    }
    let covered = block_sizes
        .iter()
        .try_fold(0_u128, |sum, size| checked_add(sum, *size))?;
    if covered != shape.key_rows {
        return Err(AttentionError::BlockPartitionDoesNotCoverKeys {
            covered,
            keys: shape.key_rows,
        });
    }
    for (kind, artifact) in [
        (
            "finite-scores assumption",
            finite_scores_assumption_artifact,
        ),
        (
            "exact-real arithmetic contract",
            exact_real_arithmetic_contract,
        ),
    ] {
        if artifact == Digest::ZERO {
            return Err(AttentionError::MissingArtifact(kind));
        }
    }
    let block_count =
        u128::try_from(block_sizes.len()).map_err(|_| AttentionError::ArithmeticOverflow)?;
    let largest_block = block_sizes.iter().copied().max().unwrap_or(0);
    let bh = checked_mul(shape.batch, shape.heads)?;
    let attention_rows = checked_mul(bh, shape.query_rows)?;
    let scores = checked_mul(attention_rows, shape.key_rows)?;
    let block_transitions = block_count - 1;

    let score_multiplications = checked_mul(scores, checked_add(shape.query_key_width, 1)?)?;
    let per_row_value_and_rescale_multiplications = checked_add(
        checked_add(
            checked_mul(shape.key_rows, shape.value_width)?,
            checked_mul(block_transitions, checked_add(shape.value_width, 1)?)?,
        )?,
        shape.value_width,
    )?;
    let multiplications = checked_add(
        score_multiplications,
        checked_mul(attention_rows, per_row_value_and_rescale_multiplications)?,
    )?;
    let additions = checked_add(
        checked_mul(scores, shape.query_key_width - 1)?,
        checked_mul(
            attention_rows,
            checked_add(
                shape.key_rows - 1,
                checked_mul(shape.value_width, shape.key_rows - 1)?,
            )?,
        )?,
    )?;
    let subtraction_and_exp = checked_mul(
        attention_rows,
        checked_add(shape.key_rows, block_transitions)?,
    )?;
    let work = AttentionWork {
        multiplications,
        additions,
        subtractions: subtraction_and_exp,
        maxima: checked_mul(attention_rows, shape.key_rows - 1)?,
        exponentials: subtraction_and_exp,
        reciprocals: attention_rows,
    };

    let row = fixed_shape_attention_demand(shape)?.value.row_streaming;
    let online_peak_words = checked_add(
        checked_add(shape.query_key_width, largest_block)?,
        checked_add(shape.value_width, 2)?,
    )?;
    let ledger = OnlineAttentionLedger {
        shape,
        block_sizes,
        block_count,
        largest_block,
        work,
        external: AttentionBoundaryLedger {
            boundary: AttentionBoundary::ExternalTensors,
            payload_bytes: row.external.payload_bytes,
            event_count: checked_mul(
                attention_rows,
                checked_add(checked_mul(2, block_count)?, 2)?,
            )?,
        },
        score_probability: AttentionBoundaryLedger {
            boundary: AttentionBoundary::ScoreProbabilityIntermediate,
            payload_bytes: 0,
            event_count: 0,
        },
        raw_peaks: AttentionStorePeaks {
            compute_side_bytes: checked_mul(online_peak_words, shape.scalar_bytes)?,
            intermediate_side_bytes: 0,
            common_external_backing_allocations_excluded: true,
        },
        same_external_payload_as_row_streaming: true,
        reuses_blocks_in_increasing_order: true,
        contains_machine_binding: false,
    };
    Ok(Exact {
        value: ledger,
        witnesses: vec![OnlineSoftmaxInvariantWitness {
            finite_scores_assumption_artifact,
            exact_real_arithmetic_contract,
            blocks_are_nonempty_and_partition_all_keys: true,
            running_normalizer_strictly_positive: true,
            finite_precision_equivalence_claimed: false,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn validate_shape(shape: AttentionShape) -> Result<(), AttentionError> {
    if [
        shape.batch,
        shape.heads,
        shape.query_rows,
        shape.key_rows,
        shape.query_key_width,
        shape.value_width,
        shape.scalar_bytes,
    ]
    .contains(&0)
    {
        return Err(AttentionError::ZeroDimensionOrWidth);
    }
    Ok(())
}

fn checked_add(left: u128, right: u128) -> Result<u128, AttentionError> {
    left.checked_add(right)
        .ok_or(AttentionError::ArithmeticOverflow)
}

fn checked_mul(left: u128, right: u128) -> Result<u128, AttentionError> {
    left.checked_mul(right)
        .ok_or(AttentionError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn small_shape() -> AttentionShape {
        AttentionShape {
            batch: 1,
            heads: 2,
            query_rows: 3,
            key_rows: 4,
            query_key_width: 5,
            value_width: 6,
            scalar_bytes: 2,
        }
    }

    #[test]
    fn proposition_six_eighteen_work_and_accesses_are_exact() {
        let demand = fixed_shape_attention_demand(small_shape()).unwrap().value;
        assert_eq!(demand.attention_rows, 6);
        assert_eq!(demand.scores, 24);
        assert_eq!(demand.work.multiplications, 312);
        assert_eq!(demand.work.additions, 222);
        assert_eq!(demand.work.subtractions, 24);
        assert_eq!(demand.work.maxima, 18);
        assert_eq!(demand.work.exponentials, 24);
        assert_eq!(demand.work.reciprocals, 6);
        assert_eq!(demand.accesses.query_references, 120);
        assert_eq!(demand.accesses.query_distinct_elements, 30);
        assert_eq!(demand.accesses.key_distinct_elements, 40);
        assert_eq!(demand.accesses.probability_references, 144);
        assert_eq!(demand.accesses.probability_distinct_elements, 24);
        assert_eq!(demand.accesses.value_distinct_elements, 48);
    }

    #[test]
    fn materialized_and_row_ledgers_keep_boundaries_separate() {
        let demand = fixed_shape_attention_demand(small_shape()).unwrap().value;
        assert_eq!(demand.materialized.external.payload_bytes, 308);
        assert_eq!(demand.materialized.external.event_count, 4);
        assert_eq!(demand.materialized.score_probability.payload_bytes, 192);
        assert_eq!(demand.materialized.score_probability.event_count, 24);
        assert_eq!(demand.row_streaming.external.payload_bytes, 660);
        assert_eq!(demand.row_streaming.external.event_count, 24);
        assert_eq!(demand.row_streaming.score_probability.payload_bytes, 0);
        assert_eq!(demand.row_minus_materialized_external_payload_bytes, 352);
        assert_eq!(demand.materialized.raw_peaks.compute_side_bytes, 320);
        assert_eq!(demand.materialized.raw_peaks.intermediate_side_bytes, 96);
        assert_eq!(demand.row_streaming.raw_peaks.compute_side_bytes, 34);
    }

    #[test]
    fn left_fold_chain_matches_equations_six_fifty_seven_and_eight() {
        let chain = fixed_shape_attention_demand(small_shape())
            .unwrap()
            .value
            .local_left_fold_chain;
        assert_eq!(chain.primitive_depth, 20);
        assert_eq!(chain.multiplications, 4);
        assert_eq!(chain.additions, 10);
        assert_eq!(chain.maxima, 3);
        assert_eq!(chain.subtractions, 1);
        assert_eq!(chain.exponentials, 1);
        assert_eq!(chain.reciprocals, 1);
        assert!(!chain.elapsed_time_claimed);
    }

    #[test]
    fn online_block_ledger_matches_equations_six_sixty_three_to_six() {
        let result = online_attention_demand(
            small_shape(),
            vec![1, 3],
            sha256(b"finite-scores"),
            sha256(b"exact-real"),
        )
        .unwrap();
        let ledger = result.value;
        assert_eq!(ledger.block_count, 2);
        assert_eq!(ledger.largest_block, 3);
        assert_eq!(ledger.external.payload_bytes, 660);
        assert_eq!(ledger.external.event_count, 36);
        assert_eq!(ledger.raw_peaks.compute_side_bytes, 32);
        assert_eq!(ledger.work.multiplications, 366);
        assert_eq!(ledger.work.additions, 222);
        assert_eq!(ledger.work.subtractions, 30);
        assert_eq!(ledger.work.maxima, 18);
        assert_eq!(ledger.work.exponentials, 30);
        assert_eq!(ledger.work.reciprocals, 6);
    }

    #[test]
    fn online_invariant_is_exact_real_not_finite_precision_equivalence() {
        let result = online_attention_demand(
            small_shape(),
            vec![2, 2],
            sha256(b"finite-scores"),
            sha256(b"exact-real"),
        )
        .unwrap();
        let witness = result.witnesses.first().unwrap();
        assert!(witness.blocks_are_nonempty_and_partition_all_keys);
        assert!(witness.running_normalizer_strictly_positive);
        assert!(!witness.finite_precision_equivalence_claimed);
        assert!(!result.value.contains_machine_binding);
    }

    #[test]
    fn online_partition_and_artifacts_are_mandatory() {
        assert_eq!(
            online_attention_demand(
                small_shape(),
                vec![1, 2],
                sha256(b"finite-scores"),
                sha256(b"exact-real"),
            )
            .unwrap_err(),
            AttentionError::BlockPartitionDoesNotCoverKeys {
                covered: 3,
                keys: 4
            }
        );
        assert_eq!(
            online_attention_demand(
                small_shape(),
                vec![1, 0, 3],
                sha256(b"finite-scores"),
                sha256(b"exact-real"),
            )
            .unwrap_err(),
            AttentionError::ZeroBlock
        );
        assert!(matches!(
            online_attention_demand(small_shape(), vec![4], Digest::ZERO, sha256(b"exact-real"),),
            Err(AttentionError::MissingArtifact("finite-scores assumption"))
        ));
    }

    #[test]
    fn example_six_twenty_matches_transformer_counts() {
        let demand = fixed_shape_attention_demand(AttentionShape {
            batch: 1,
            heads: 32,
            query_rows: 2048,
            key_rows: 2048,
            query_key_width: 128,
            value_width: 128,
            scalar_bytes: 2,
        })
        .unwrap()
        .value;
        assert_eq!(demand.scores, 134_217_728);
        assert_eq!(
            demand.materialized.raw_peaks.intermediate_side_bytes,
            512 * 1024 * 1024
        );
        assert_eq!(
            demand.materialized.score_probability.payload_bytes,
            1024 * 1024 * 1024
        );
        assert_eq!(demand.materialized.score_probability.event_count, 262_144);
        assert_eq!(demand.materialized.external.payload_bytes, 64 * 1024 * 1024);
        assert_eq!(demand.row_streaming.raw_peaks.compute_side_bytes, 4_612);
        assert_eq!(demand.row_streaming.external.payload_bytes, 68_753_031_168);
    }

    #[test]
    fn zero_dimensions_and_overflow_are_explicit() {
        let mut shape = small_shape();
        shape.heads = 0;
        assert_eq!(
            fixed_shape_attention_demand(shape).unwrap_err(),
            AttentionError::ZeroDimensionOrWidth
        );
        shape = small_shape();
        shape.batch = u128::MAX;
        assert_eq!(
            fixed_shape_attention_demand(shape).unwrap_err(),
            AttentionError::ArithmeticOverflow
        );
    }
}
