use std::cmp::Ordering;
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, LowerBound};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DenseContractionShape {
    pub rows: u128,
    pub reduction: u128,
    pub columns: u128,
    pub scalar_bytes: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DenseContractionWork {
    pub multiplications: u128,
    pub additions: u128,
    pub total_primitives: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TensorAccessCount {
    pub references: u128,
    pub distinct_elements: u128,
    pub multiplicity_per_element: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DenseContractionAccesses {
    pub input: TensorAccessCount,
    pub weights: TensorAccessCount,
    pub output: TensorAccessCount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompulsoryPayloadWitness {
    pub immutable_complete_copy: bool,
    pub no_boundary_recomputation: bool,
    pub three_tensors_begin_on_declared_sides: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DenseContractionDemand {
    pub shape: DenseContractionShape,
    pub work: DenseContractionWork,
    pub accesses: DenseContractionAccesses,
    pub compulsory_payload_bytes: LowerBound<u128, CompulsoryPayloadWitness>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractionTiles {
    pub row_tile: u128,
    pub reduction_tile: u128,
    pub column_tile: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationaryCandidate {
    OutputStationary,
    WeightStationaryGroups,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactMovementLedger {
    pub candidate: StationaryCandidate,
    pub payload_bytes: u128,
    pub event_count: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadDifference {
    OutputStationaryLowerBy(u128),
    Equal,
    WeightStationaryLowerBy(u128),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovementParetoRelation {
    OutputStationaryDominates,
    WeightStationaryDominates,
    Equal,
    Crossed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TiledContractionLedgers {
    pub shape: DenseContractionShape,
    pub tiles: ContractionTiles,
    pub row_tile_count: u128,
    pub column_tile_count: u128,
    pub reduction_tile_count: u128,
    pub work: DenseContractionWork,
    pub accesses: DenseContractionAccesses,
    pub raw_working_storage_bytes: u128,
    pub output_stationary: ExactMovementLedger,
    pub weight_stationary: ExactMovementLedger,
    pub payload_difference: PayloadDifference,
    pub movement_pareto_relation: MovementParetoRelation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiledContractionHypothesis {
    ExactDivisibility,
    CommonWordWidth,
    OneEventPerCompleteTileCrossing,
    NoDoubleBuffering,
    IncreasingReductionOrder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TiledContractionWitness {
    pub hypotheses: Vec<TiledContractionHypothesis>,
    pub machine_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractionError {
    ZeroShapeOrWidth,
    ZeroTile,
    NonDivisibleTile {
        dimension: &'static str,
        extent: u128,
        tile: u128,
    },
    ArithmeticOverflow,
}

impl fmt::Display for ContractionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroShapeOrWidth => write!(
                f,
                "dense contraction dimensions and scalar width must be positive"
            ),
            Self::ZeroTile => write!(f, "contraction tile dimensions must be positive"),
            Self::NonDivisibleTile {
                dimension,
                extent,
                tile,
            } => write!(
                f,
                "{dimension} extent {extent} is not divisible by tile {tile}"
            ),
            Self::ArithmeticOverflow => write!(f, "dense contraction demand arithmetic overflow"),
        }
    }
}

impl std::error::Error for ContractionError {}

/// Equations 6.32-6.33 and their exact finite access identities.
pub fn dense_contraction_demand(
    shape: DenseContractionShape,
) -> Result<Exact<DenseContractionDemand>, ContractionError> {
    validate_shape(shape)?;
    let work = contraction_work(shape)?;
    let accesses = contraction_accesses(shape)?;
    let compulsory_elements = accesses
        .input
        .distinct_elements
        .checked_add(accesses.weights.distinct_elements)
        .and_then(|value| value.checked_add(accesses.output.distinct_elements))
        .ok_or(ContractionError::ArithmeticOverflow)?;
    let compulsory_bytes = compulsory_elements
        .checked_mul(shape.scalar_bytes)
        .ok_or(ContractionError::ArithmeticOverflow)?;
    Ok(Exact {
        value: DenseContractionDemand {
            shape,
            work,
            accesses,
            compulsory_payload_bytes: LowerBound {
                value: compulsory_bytes,
                witnesses: vec![CompulsoryPayloadWitness {
                    immutable_complete_copy: true,
                    no_boundary_recomputation: true,
                    three_tensors_begin_on_declared_sides: true,
                }],
                evidence_source: EvidenceSource::DerivedProof,
            },
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Proposition 6.15 and Equations 6.34-6.40.
pub fn tiled_contraction_ledgers(
    shape: DenseContractionShape,
    tiles: ContractionTiles,
) -> Result<Exact<TiledContractionLedgers, TiledContractionWitness>, ContractionError> {
    validate_shape(shape)?;
    validate_tiles(shape, tiles)?;
    let p = shape.rows / tiles.row_tile;
    let q = shape.columns / tiles.column_tile;
    let s = shape.reduction / tiles.reduction_tile;
    let work = contraction_work(shape)?;
    let accesses = contraction_accesses(shape)?;

    let input_tile = checked_mul(tiles.row_tile, tiles.reduction_tile)?;
    let weight_tile = checked_mul(tiles.reduction_tile, tiles.column_tile)?;
    let accumulator_tile = checked_mul(tiles.row_tile, tiles.column_tile)?;
    let raw_words = checked_add(checked_add(input_tile, weight_tile)?, accumulator_tile)?;
    let raw_bytes = checked_mul(raw_words, shape.scalar_bytes)?;

    let rd = checked_mul(shape.rows, shape.reduction)?;
    let dh = checked_mul(shape.reduction, shape.columns)?;
    let rh = checked_mul(shape.rows, shape.columns)?;
    let pq = checked_mul(p, q)?;
    let pqs = checked_mul(pq, s)?;
    let two_s_minus_one = checked_sub(checked_mul(2, s)?, 1)?;

    let output_words = checked_add(checked_add(checked_mul(rd, q)?, checked_mul(dh, p)?)?, rh)?;
    let output_events = checked_add(checked_mul(2, pqs)?, pq)?;

    let weight_words = checked_add(
        checked_add(dh, checked_mul(rd, q)?)?,
        checked_mul(two_s_minus_one, rh)?,
    )?;
    let weight_events = checked_add(
        checked_add(checked_mul(q, s)?, pqs)?,
        checked_mul(pq, two_s_minus_one)?,
    )?;

    let output = ExactMovementLedger {
        candidate: StationaryCandidate::OutputStationary,
        payload_bytes: checked_mul(output_words, shape.scalar_bytes)?,
        event_count: output_events,
    };
    let weight = ExactMovementLedger {
        candidate: StationaryCandidate::WeightStationaryGroups,
        payload_bytes: checked_mul(weight_words, shape.scalar_bytes)?,
        event_count: weight_events,
    };
    let payload_difference = match output.payload_bytes.cmp(&weight.payload_bytes) {
        Ordering::Less => {
            PayloadDifference::OutputStationaryLowerBy(weight.payload_bytes - output.payload_bytes)
        }
        Ordering::Equal => PayloadDifference::Equal,
        Ordering::Greater => {
            PayloadDifference::WeightStationaryLowerBy(output.payload_bytes - weight.payload_bytes)
        }
    };
    let movement_pareto_relation = pareto_relation(output, weight);

    Ok(Exact {
        value: TiledContractionLedgers {
            shape,
            tiles,
            row_tile_count: p,
            column_tile_count: q,
            reduction_tile_count: s,
            work,
            accesses,
            raw_working_storage_bytes: raw_bytes,
            output_stationary: output,
            weight_stationary: weight,
            payload_difference,
            movement_pareto_relation,
        },
        witnesses: vec![TiledContractionWitness {
            hypotheses: vec![
                TiledContractionHypothesis::ExactDivisibility,
                TiledContractionHypothesis::CommonWordWidth,
                TiledContractionHypothesis::OneEventPerCompleteTileCrossing,
                TiledContractionHypothesis::NoDoubleBuffering,
                TiledContractionHypothesis::IncreasingReductionOrder,
            ],
            machine_open: true,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn contraction_work(
    shape: DenseContractionShape,
) -> Result<DenseContractionWork, ContractionError> {
    let outputs = checked_mul(shape.rows, shape.columns)?;
    let multiplications = checked_mul(outputs, shape.reduction)?;
    let additions = checked_mul(outputs, shape.reduction - 1)?;
    Ok(DenseContractionWork {
        multiplications,
        additions,
        total_primitives: checked_add(multiplications, additions)?,
    })
}

fn contraction_accesses(
    shape: DenseContractionShape,
) -> Result<DenseContractionAccesses, ContractionError> {
    let references = checked_mul(checked_mul(shape.rows, shape.reduction)?, shape.columns)?;
    Ok(DenseContractionAccesses {
        input: TensorAccessCount {
            references,
            distinct_elements: checked_mul(shape.rows, shape.reduction)?,
            multiplicity_per_element: shape.columns,
        },
        weights: TensorAccessCount {
            references,
            distinct_elements: checked_mul(shape.reduction, shape.columns)?,
            multiplicity_per_element: shape.rows,
        },
        output: TensorAccessCount {
            references: checked_mul(shape.rows, shape.columns)?,
            distinct_elements: checked_mul(shape.rows, shape.columns)?,
            multiplicity_per_element: 1,
        },
    })
}

fn pareto_relation(
    output: ExactMovementLedger,
    weight: ExactMovementLedger,
) -> MovementParetoRelation {
    let output_no_worse =
        output.payload_bytes <= weight.payload_bytes && output.event_count <= weight.event_count;
    let weight_no_worse =
        weight.payload_bytes <= output.payload_bytes && weight.event_count <= output.event_count;
    match (output_no_worse, weight_no_worse) {
        (true, true) => MovementParetoRelation::Equal,
        (true, false) => MovementParetoRelation::OutputStationaryDominates,
        (false, true) => MovementParetoRelation::WeightStationaryDominates,
        (false, false) => MovementParetoRelation::Crossed,
    }
}

fn validate_shape(shape: DenseContractionShape) -> Result<(), ContractionError> {
    if shape.rows == 0 || shape.reduction == 0 || shape.columns == 0 || shape.scalar_bytes == 0 {
        return Err(ContractionError::ZeroShapeOrWidth);
    }
    Ok(())
}

fn validate_tiles(
    shape: DenseContractionShape,
    tiles: ContractionTiles,
) -> Result<(), ContractionError> {
    if tiles.row_tile == 0 || tiles.reduction_tile == 0 || tiles.column_tile == 0 {
        return Err(ContractionError::ZeroTile);
    }
    for (dimension, extent, tile) in [
        ("row", shape.rows, tiles.row_tile),
        ("reduction", shape.reduction, tiles.reduction_tile),
        ("column", shape.columns, tiles.column_tile),
    ] {
        if extent % tile != 0 {
            return Err(ContractionError::NonDivisibleTile {
                dimension,
                extent,
                tile,
            });
        }
    }
    Ok(())
}

fn checked_mul(left: u128, right: u128) -> Result<u128, ContractionError> {
    left.checked_mul(right)
        .ok_or(ContractionError::ArithmeticOverflow)
}

fn checked_add(left: u128, right: u128) -> Result<u128, ContractionError> {
    left.checked_add(right)
        .ok_or(ContractionError::ArithmeticOverflow)
}

fn checked_sub(left: u128, right: u128) -> Result<u128, ContractionError> {
    left.checked_sub(right)
        .ok_or(ContractionError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_shape() -> DenseContractionShape {
        DenseContractionShape {
            rows: 256,
            reduction: 256,
            columns: 512,
            scalar_bytes: 2,
        }
    }

    fn example_tiles() -> ContractionTiles {
        ContractionTiles {
            row_tile: 32,
            reduction_tile: 64,
            column_tile: 64,
        }
    }

    #[test]
    fn dense_work_and_accesses_match_equations_six_thirty_two_and_table() {
        let demand = dense_contraction_demand(example_shape())
            .expect("demand")
            .value;
        assert_eq!(demand.work.multiplications, 33_554_432);
        assert_eq!(demand.work.additions, 33_423_360);
        assert_eq!(demand.accesses.input.references, 33_554_432);
        assert_eq!(demand.accesses.input.distinct_elements, 65_536);
        assert_eq!(demand.accesses.input.multiplicity_per_element, 512);
        assert_eq!(demand.accesses.weights.distinct_elements, 131_072);
        assert_eq!(demand.accesses.weights.multiplicity_per_element, 256);
        assert_eq!(demand.accesses.output.distinct_elements, 131_072);
        assert_eq!(demand.compulsory_payload_bytes.value, 655_360);
    }

    #[test]
    fn example_six_sixteen_has_crossed_payload_event_tradeoff() {
        let result = tiled_contraction_ledgers(example_shape(), example_tiles()).expect("ledgers");
        let ledger = result.value;
        assert_eq!(
            (
                ledger.row_tile_count,
                ledger.column_tile_count,
                ledger.reduction_tile_count
            ),
            (8, 8, 4)
        );
        assert_eq!(ledger.raw_working_storage_bytes, 16 * 1024);
        assert_eq!(
            (
                ledger.output_stationary.payload_bytes,
                ledger.output_stationary.event_count
            ),
            (3_407_872, 576)
        );
        assert_eq!(
            (
                ledger.weight_stationary.payload_bytes,
                ledger.weight_stationary.event_count
            ),
            (3_145_728, 736)
        );
        assert_eq!(
            ledger.payload_difference,
            PayloadDifference::WeightStationaryLowerBy(256 * 1024)
        );
        assert_eq!(
            ledger.movement_pareto_relation,
            MovementParetoRelation::Crossed
        );
        assert!(result.witnesses[0].machine_open);
    }

    #[test]
    fn payload_difference_matches_equation_six_forty() {
        let ledger = tiled_contraction_ledgers(example_shape(), example_tiles())
            .expect("ledgers")
            .value;
        let shape = ledger.shape;
        let p = ledger.row_tile_count;
        let s = ledger.reduction_tile_count;
        let dh = shape.reduction * shape.columns;
        let rh = shape.rows * shape.columns;
        let signed_words = i128::try_from(dh).expect("small")
            * (1 - i128::try_from(p).expect("small"))
            + 2 * (i128::try_from(s).expect("small") - 1) * i128::try_from(rh).expect("small");
        let observed = i128::try_from(ledger.weight_stationary.payload_bytes).expect("small")
            - i128::try_from(ledger.output_stationary.payload_bytes).expect("small");
        assert_eq!(
            observed,
            signed_words * i128::try_from(shape.scalar_bytes).expect("small")
        );
    }

    #[test]
    fn nondivisible_tiles_and_overflow_are_explicit() {
        let mut tiles = example_tiles();
        tiles.row_tile = 30;
        assert!(matches!(
            tiled_contraction_ledgers(example_shape(), tiles),
            Err(ContractionError::NonDivisibleTile {
                dimension: "row",
                ..
            })
        ));
        let huge = DenseContractionShape {
            rows: u128::MAX,
            reduction: 2,
            columns: 2,
            scalar_bytes: 1,
        };
        assert!(matches!(
            dense_contraction_demand(huge),
            Err(ContractionError::ArithmeticOverflow)
        ));
    }

    #[test]
    fn equal_payload_and_events_are_not_mislabeled_as_dominance() {
        let shape = DenseContractionShape {
            rows: 4,
            reduction: 4,
            columns: 4,
            scalar_bytes: 2,
        };
        let tiles = ContractionTiles {
            row_tile: 4,
            reduction_tile: 4,
            column_tile: 4,
        };
        let ledger = tiled_contraction_ledgers(shape, tiles)
            .expect("ledger")
            .value;
        assert_eq!(ledger.payload_difference, PayloadDifference::Equal);
        assert_eq!(
            ledger.movement_pareto_relation,
            MovementParetoRelation::Equal
        );
    }
}
