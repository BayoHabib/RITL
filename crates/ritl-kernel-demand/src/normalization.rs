use std::collections::BTreeMap;
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointwiseWorkLedger {
    pub output_points: u128,
    pub per_point: BTreeMap<String, u128>,
    pub aggregate: BTreeMap<String, u128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReductionAssociation {
    IncreasingLeftFold,
    OrderPreservingBalancedTree,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowReductionDemand {
    pub rows: u128,
    pub width: u128,
    pub association: ReductionAssociation,
    pub operation_count: u128,
    pub local_primitive_depth: u128,
    pub association_permitted_by_numerical_contract: bool,
    pub elapsed_time_claimed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerNormalizationWork {
    pub additions: u128,
    pub subtractions: u128,
    pub multiplications: u128,
    pub reciprocal_square_roots: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerNormalizationAccesses {
    pub input_references: u128,
    pub input_distinct_elements: u128,
    pub gamma_references: u128,
    pub gamma_distinct_elements: u128,
    pub beta_references: u128,
    pub beta_distinct_elements: u128,
    pub output_writes: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerNormalizationInputCandidate {
    RetainRow,
    StreamThreePasses,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerNormalizationInputLedger {
    pub candidate: LayerNormalizationInputCandidate,
    pub input_payload_bytes: u128,
    pub input_event_count: u128,
    /// Input-row storage only. Scalar statistic storage remains a separate open term.
    pub retained_input_row_bytes: Option<u128>,
    pub scalar_statistics_storage_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerNormalizationDemand {
    pub rows: u128,
    pub width: u128,
    pub scalar_bytes: u128,
    pub work: LayerNormalizationWork,
    pub accesses: LayerNormalizationAccesses,
    pub input_candidates: Vec<LayerNormalizationInputLedger>,
    pub parameter_and_output_crossings_are_common_excluded_terms: bool,
    pub sums_use_increasing_left_folds: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NormalizationError {
    ZeroExtentOrWidth,
    EmptyPrimitiveName,
    BalancedReassociationNotPermitted,
    ArithmeticOverflow,
}

impl fmt::Display for NormalizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroExtentOrWidth => write!(
                f,
                "point count, row width, and scalar width must be positive"
            ),
            Self::EmptyPrimitiveName => {
                write!(f, "pointwise primitive coordinate must not be empty")
            }
            Self::BalancedReassociationNotPermitted => write!(
                f,
                "balanced reduction requires permission from the candidate and numerical contract"
            ),
            Self::ArithmeticOverflow => write!(f, "normalization demand arithmetic overflow"),
        }
    }
}

impl std::error::Error for NormalizationError {}

/// Equation 6.41 for a uniform fixed primitive vector at every output point.
pub fn pointwise_typed_work(
    output_points: u128,
    per_point: BTreeMap<String, u128>,
) -> Result<Exact<PointwiseWorkLedger>, NormalizationError> {
    if output_points == 0 {
        return Err(NormalizationError::ZeroExtentOrWidth);
    }
    let mut aggregate = BTreeMap::new();
    for (primitive, count) in &per_point {
        if primitive.trim().is_empty() {
            return Err(NormalizationError::EmptyPrimitiveName);
        }
        aggregate.insert(
            primitive.clone(),
            count
                .checked_mul(output_points)
                .ok_or(NormalizationError::ArithmeticOverflow)?,
        );
    }
    Ok(Exact {
        value: PointwiseWorkLedger {
            output_points,
            per_point,
            aggregate,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Equation 6.42. Primitive depth is symbolic precedence, never elapsed time.
pub fn row_reduction_demand(
    rows: u128,
    width: u128,
    association: ReductionAssociation,
    balanced_reassociation_permitted: bool,
) -> Result<Exact<RowReductionDemand>, NormalizationError> {
    if rows == 0 || width == 0 {
        return Err(NormalizationError::ZeroExtentOrWidth);
    }
    if association == ReductionAssociation::OrderPreservingBalancedTree
        && !balanced_reassociation_permitted
    {
        return Err(NormalizationError::BalancedReassociationNotPermitted);
    }
    let per_row = width - 1;
    let operation_count = rows
        .checked_mul(per_row)
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    let local_primitive_depth = match association {
        ReductionAssociation::IncreasingLeftFold => per_row,
        ReductionAssociation::OrderPreservingBalancedTree => ceil_log_two(width),
    };
    Ok(Exact {
        value: RowReductionDemand {
            rows,
            width,
            association,
            operation_count,
            local_primitive_depth,
            association_permitted_by_numerical_contract: association
                == ReductionAssociation::IncreasingLeftFold
                || balanced_reassociation_permitted,
            elapsed_time_claimed: false,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Equations 6.43-6.45 and the two exact input-residence ledgers.
pub fn two_pass_layer_normalization_demand(
    rows: u128,
    width: u128,
    scalar_bytes: u128,
) -> Result<Exact<LayerNormalizationDemand>, NormalizationError> {
    if rows == 0 || width == 0 || scalar_bytes == 0 {
        return Err(NormalizationError::ZeroExtentOrWidth);
    }
    let rd = rows
        .checked_mul(width)
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    let three_d_minus_one = width
        .checked_mul(3)
        .and_then(|value| value.checked_sub(1))
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    let three_d_plus_two = width
        .checked_mul(3)
        .and_then(|value| value.checked_add(2))
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    let work = LayerNormalizationWork {
        additions: rows
            .checked_mul(three_d_minus_one)
            .ok_or(NormalizationError::ArithmeticOverflow)?,
        subtractions: rd
            .checked_mul(2)
            .ok_or(NormalizationError::ArithmeticOverflow)?,
        multiplications: rows
            .checked_mul(three_d_plus_two)
            .ok_or(NormalizationError::ArithmeticOverflow)?,
        reciprocal_square_roots: rows,
    };
    let three_rd = rd
        .checked_mul(3)
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    let row_payload = rd
        .checked_mul(scalar_bytes)
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    let stream_payload = three_rd
        .checked_mul(scalar_bytes)
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    let retained_row = width
        .checked_mul(scalar_bytes)
        .ok_or(NormalizationError::ArithmeticOverflow)?;
    Ok(Exact {
        value: LayerNormalizationDemand {
            rows,
            width,
            scalar_bytes,
            work,
            accesses: LayerNormalizationAccesses {
                input_references: three_rd,
                input_distinct_elements: rd,
                gamma_references: rd,
                gamma_distinct_elements: width,
                beta_references: rd,
                beta_distinct_elements: width,
                output_writes: rd,
            },
            input_candidates: vec![
                LayerNormalizationInputLedger {
                    candidate: LayerNormalizationInputCandidate::RetainRow,
                    input_payload_bytes: row_payload,
                    input_event_count: rows,
                    retained_input_row_bytes: Some(retained_row),
                    scalar_statistics_storage_open: true,
                },
                LayerNormalizationInputLedger {
                    candidate: LayerNormalizationInputCandidate::StreamThreePasses,
                    input_payload_bytes: stream_payload,
                    input_event_count: rows
                        .checked_mul(3)
                        .ok_or(NormalizationError::ArithmeticOverflow)?,
                    retained_input_row_bytes: None,
                    scalar_statistics_storage_open: true,
                },
            ],
            parameter_and_output_crossings_are_common_excluded_terms: true,
            sums_use_increasing_left_folds: true,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn ceil_log_two(value: u128) -> u128 {
    if value <= 1 {
        0
    } else {
        u128::from(u128::BITS - (value - 1).leading_zeros())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointwise_work_scales_every_typed_coordinate() {
        let ledger = pointwise_typed_work(
            12,
            BTreeMap::from([("add".into(), 1), ("multiply".into(), 2)]),
        )
        .expect("pointwise")
        .value;
        assert_eq!(ledger.aggregate["add"], 12);
        assert_eq!(ledger.aggregate["multiply"], 24);
    }

    #[test]
    fn row_reduction_preserves_work_but_changes_depth() {
        let left = row_reduction_demand(3, 5, ReductionAssociation::IncreasingLeftFold, false)
            .expect("left")
            .value;
        let balanced = row_reduction_demand(
            3,
            5,
            ReductionAssociation::OrderPreservingBalancedTree,
            true,
        )
        .expect("balanced")
        .value;
        assert_eq!(left.operation_count, 12);
        assert_eq!(left.operation_count, balanced.operation_count);
        assert_eq!(left.local_primitive_depth, 4);
        assert_eq!(balanced.local_primitive_depth, 3);
        assert!(!left.elapsed_time_claimed);
    }

    #[test]
    fn balanced_tree_without_numerical_permission_is_rejected() {
        assert!(matches!(
            row_reduction_demand(
                2,
                8,
                ReductionAssociation::OrderPreservingBalancedTree,
                false
            ),
            Err(NormalizationError::BalancedReassociationNotPermitted)
        ));
    }

    #[test]
    fn layer_normalization_matches_equation_six_forty_five() {
        let demand = two_pass_layer_normalization_demand(2, 4, 2)
            .expect("layernorm")
            .value;
        assert_eq!(demand.work.additions, 22);
        assert_eq!(demand.work.subtractions, 16);
        assert_eq!(demand.work.multiplications, 28);
        assert_eq!(demand.work.reciprocal_square_roots, 2);
        assert_eq!(demand.accesses.input_references, 24);
        assert_eq!(demand.accesses.input_distinct_elements, 8);
        assert_eq!(demand.accesses.gamma_references, 8);
        assert_eq!(demand.accesses.gamma_distinct_elements, 4);
    }

    #[test]
    fn layer_normalization_input_plans_match_book_table() {
        let demand = two_pass_layer_normalization_demand(2, 4, 2)
            .expect("layernorm")
            .value;
        let row = &demand.input_candidates[0];
        let stream = &demand.input_candidates[1];
        assert_eq!((row.input_payload_bytes, row.input_event_count), (16, 2));
        assert_eq!(row.retained_input_row_bytes, Some(8));
        assert_eq!(
            (stream.input_payload_bytes, stream.input_event_count),
            (48, 6)
        );
        assert_eq!(stream.retained_input_row_bytes, None);
        assert!(row.scalar_statistics_storage_open);
        assert!(demand.parameter_and_output_crossings_are_common_excluded_terms);
    }

    #[test]
    fn singleton_reduction_has_zero_work_and_depth() {
        for association in [
            ReductionAssociation::IncreasingLeftFold,
            ReductionAssociation::OrderPreservingBalancedTree,
        ] {
            let demand = row_reduction_demand(7, 1, association, true)
                .expect("singleton")
                .value;
            assert_eq!(demand.operation_count, 0);
            assert_eq!(demand.local_primitive_depth, 0);
        }
    }
}
