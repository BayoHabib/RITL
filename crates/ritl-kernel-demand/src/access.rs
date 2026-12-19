use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact};
use ritl_hash::Digest;

pub type FiniteIndexPoint = Vec<u128>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRole {
    Read,
    Write,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteOperandAccessMap {
    pub operand_slot: String,
    pub role: AccessRole,
    /// One total-map image for each point of the enclosing iteration domain.
    pub images: Vec<FiniteIndexPoint>,
}

/// Explicit finite representation of Definition 6.8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteAccessRelation {
    pub action_family: String,
    pub tensor: String,
    pub tensor_shape: Vec<u128>,
    pub iteration_domain: Vec<FiniteIndexPoint>,
    pub operand_maps: Vec<FiniteOperandAccessMap>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteAccessSummary {
    pub reference_count: u128,
    pub distinct_element_count: u128,
    pub read_reference_count: u128,
    pub write_reference_count: u128,
    pub multiplicities: BTreeMap<FiniteIndexPoint, u128>,
    pub every_access_has_one_preimage: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteAccessIdentityWitness {
    pub multiplicities_sum_to_references: bool,
    pub support_size_equals_distinct_count: bool,
    pub distinct_no_greater_than_references: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteWorkProgram {
    pub action_family: String,
    pub iteration_domain: Vec<FiniteIndexPoint>,
    /// Fixed primitive multiset for each point, in iteration-domain order.
    pub primitive_occurrences: Vec<BTreeMap<String, u128>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteWorkSummary {
    pub iteration_count: u128,
    pub typed_work: BTreeMap<String, u128>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedWorkWitness {
    pub fixed_occurrence_multiset_at_every_iteration: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogicalElementCopy {
    pub tensor: Digest,
    pub element_index: u128,
    pub width_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalEventBlock {
    pub name: String,
    pub copies: Vec<LogicalElementCopy>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalEventPartition {
    pub events: Vec<LogicalEventBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalEventPartitionSummary {
    pub payload_bytes: u128,
    pub event_count: u128,
    pub copy_multiset: BTreeMap<LogicalElementCopy, u128>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventRepartitionWitness {
    pub same_element_copy_multiset: bool,
    pub payload_unchanged: bool,
    pub original_event_count: u128,
    pub repartitioned_event_count: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BroadcastAffineLedger {
    pub batch: u128,
    pub width: u128,
    pub x_access: FiniteAccessSummary,
    pub bias_access: FiniteAccessSummary,
    pub y_access: FiniteAccessSummary,
    pub typed_work: BTreeMap<String, u128>,
    pub once_crossing_payload_bytes: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StencilCandidate {
    SlidingWindow,
    SeparateScalarLoads,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlidingStencilLedger {
    pub candidate: StencilCandidate,
    pub input_references: u128,
    pub distinct_input_elements: u128,
    pub output_writes: u128,
    pub additions: u128,
    pub boundary_payload_bytes: u128,
    pub boundary_event_count: u128,
    pub raw_working_storage_bytes: Option<u128>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessCalculusError {
    EmptyName(&'static str),
    ZeroTensorExtent,
    DuplicateIterationPoint,
    DuplicateOperandSlot(String),
    NonTotalAccessMap {
        slot: String,
        expected: usize,
        found: usize,
    },
    IndexRankMismatch,
    TensorIndexOutOfBounds,
    WorkDomainMismatch,
    EmptyPrimitiveName,
    EmptyEvent,
    EmptyEventName,
    ZeroLogicalWidth,
    InconsistentLogicalWidth,
    DifferentCopyMultiset,
    InvalidShape,
    ResourceLimit {
        requested: u128,
        maximum: u128,
    },
    ArithmeticOverflow,
}

impl fmt::Display for AccessCalculusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(kind) => write!(f, "{kind} name must not be empty"),
            Self::ZeroTensorExtent => write!(f, "finite tensor extents must be positive"),
            Self::DuplicateIterationPoint => {
                write!(f, "iteration domain contains a duplicate point")
            }
            Self::DuplicateOperandSlot(slot) => write!(f, "duplicate operand slot `{slot}`"),
            Self::NonTotalAccessMap {
                slot,
                expected,
                found,
            } => write!(
                f,
                "operand slot `{slot}` has {found} images for {expected} iteration points"
            ),
            Self::IndexRankMismatch => {
                write!(f, "access-map image rank does not match tensor rank")
            }
            Self::TensorIndexOutOfBounds => write!(
                f,
                "access-map image is outside the finite tensor index space"
            ),
            Self::WorkDomainMismatch => write!(
                f,
                "primitive multisets do not cover the fixed iteration domain"
            ),
            Self::EmptyPrimitiveName => write!(f, "typed primitive coordinate must not be empty"),
            Self::EmptyEvent => write!(f, "event repartition blocks must be nonempty"),
            Self::EmptyEventName => write!(f, "logical event name must not be empty"),
            Self::ZeroLogicalWidth => write!(f, "logical element-copy width must be positive"),
            Self::InconsistentLogicalWidth => write!(
                f,
                "one logical tensor element has inconsistent carried widths"
            ),
            Self::DifferentCopyMultiset => write!(
                f,
                "event partitions do not contain the same element-copy multiset"
            ),
            Self::InvalidShape => write!(f, "kernel shape and scalar widths must be positive"),
            Self::ResourceLimit { requested, maximum } => write!(
                f,
                "explicit finite relation size {requested} exceeds limit {maximum}"
            ),
            Self::ArithmeticOverflow => write!(f, "finite access arithmetic overflow"),
        }
    }
}

impl std::error::Error for AccessCalculusError {}

/// Proposition 6.9, evaluated on explicit total finite access maps.
pub fn analyze_finite_access_relation(
    relation: &FiniteAccessRelation,
) -> Result<Exact<FiniteAccessSummary, FiniteAccessIdentityWitness>, AccessCalculusError> {
    if relation.action_family.trim().is_empty() {
        return Err(AccessCalculusError::EmptyName("action family"));
    }
    if relation.tensor.trim().is_empty() {
        return Err(AccessCalculusError::EmptyName("tensor"));
    }
    if relation.tensor_shape.contains(&0) {
        return Err(AccessCalculusError::ZeroTensorExtent);
    }
    validate_unique_domain(&relation.iteration_domain)?;
    let mut slots = BTreeSet::new();
    let mut multiplicities = BTreeMap::<FiniteIndexPoint, u128>::new();
    let mut references = 0_u128;
    let mut reads = 0_u128;
    let mut writes = 0_u128;
    for operand in &relation.operand_maps {
        if operand.operand_slot.trim().is_empty() {
            return Err(AccessCalculusError::EmptyName("operand slot"));
        }
        if !slots.insert(operand.operand_slot.clone()) {
            return Err(AccessCalculusError::DuplicateOperandSlot(
                operand.operand_slot.clone(),
            ));
        }
        if operand.images.len() != relation.iteration_domain.len() {
            return Err(AccessCalculusError::NonTotalAccessMap {
                slot: operand.operand_slot.clone(),
                expected: relation.iteration_domain.len(),
                found: operand.images.len(),
            });
        }
        for image in &operand.images {
            validate_tensor_index(image, &relation.tensor_shape)?;
            let multiplicity = multiplicities.entry(image.clone()).or_insert(0);
            *multiplicity = multiplicity
                .checked_add(1)
                .ok_or(AccessCalculusError::ArithmeticOverflow)?;
            references = references
                .checked_add(1)
                .ok_or(AccessCalculusError::ArithmeticOverflow)?;
            match operand.role {
                AccessRole::Read => {
                    reads = reads
                        .checked_add(1)
                        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
                }
                AccessRole::Write => {
                    writes = writes
                        .checked_add(1)
                        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
                }
            }
        }
    }
    let distinct = u128::try_from(multiplicities.len())
        .map_err(|_| AccessCalculusError::ArithmeticOverflow)?;
    let multiplicity_sum = multiplicities.values().try_fold(0_u128, |sum, value| {
        sum.checked_add(*value)
            .ok_or(AccessCalculusError::ArithmeticOverflow)
    })?;
    Ok(Exact {
        value: FiniteAccessSummary {
            reference_count: references,
            distinct_element_count: distinct,
            read_reference_count: reads,
            write_reference_count: writes,
            every_access_has_one_preimage: multiplicities.values().all(|value| *value == 1),
            multiplicities,
        },
        witnesses: vec![FiniteAccessIdentityWitness {
            multiplicities_sum_to_references: multiplicity_sum == references,
            support_size_equals_distinct_count: true,
            distinct_no_greater_than_references: distinct <= references,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Equation 6.17 for a frozen finite primitive multiset at every iteration point.
pub fn aggregate_finite_typed_work(
    program: &FiniteWorkProgram,
) -> Result<Exact<FiniteWorkSummary, FixedWorkWitness>, AccessCalculusError> {
    if program.action_family.trim().is_empty() {
        return Err(AccessCalculusError::EmptyName("action family"));
    }
    validate_unique_domain(&program.iteration_domain)?;
    if program.primitive_occurrences.len() != program.iteration_domain.len() {
        return Err(AccessCalculusError::WorkDomainMismatch);
    }
    let mut typed_work = BTreeMap::<String, u128>::new();
    for occurrences in &program.primitive_occurrences {
        for (primitive, count) in occurrences {
            if primitive.trim().is_empty() {
                return Err(AccessCalculusError::EmptyPrimitiveName);
            }
            let total = typed_work.entry(primitive.clone()).or_insert(0);
            *total = total
                .checked_add(*count)
                .ok_or(AccessCalculusError::ArithmeticOverflow)?;
        }
    }
    Ok(Exact {
        value: FiniteWorkSummary {
            iteration_count: u128::try_from(program.iteration_domain.len())
                .map_err(|_| AccessCalculusError::ArithmeticOverflow)?,
            typed_work,
        },
        witnesses: vec![FixedWorkWitness {
            fixed_occurrence_multiset_at_every_iteration: true,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Proposition 6.12 for a finite multiset of logical element copies.
pub fn certify_event_repartition(
    original: &LogicalEventPartition,
    repartitioned: &LogicalEventPartition,
) -> Result<Exact<EventRepartitionWitness>, AccessCalculusError> {
    let original = summarize_event_partition(original)?;
    let repartitioned = summarize_event_partition(repartitioned)?;
    if original.copy_multiset != repartitioned.copy_multiset {
        return Err(AccessCalculusError::DifferentCopyMultiset);
    }
    Ok(Exact {
        value: EventRepartitionWitness {
            same_element_copy_multiset: true,
            payload_unchanged: original.payload_bytes == repartitioned.payload_bytes,
            original_event_count: original.event_count,
            repartitioned_event_count: repartitioned.event_count,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

pub fn summarize_event_partition(
    partition: &LogicalEventPartition,
) -> Result<LogicalEventPartitionSummary, AccessCalculusError> {
    let mut payload = 0_u128;
    let mut multiset = BTreeMap::<LogicalElementCopy, u128>::new();
    let mut widths = BTreeMap::<(Digest, u128), u128>::new();
    for event in &partition.events {
        if event.name.trim().is_empty() {
            return Err(AccessCalculusError::EmptyEventName);
        }
        if event.copies.is_empty() {
            return Err(AccessCalculusError::EmptyEvent);
        }
        for copy in &event.copies {
            if copy.width_bytes == 0 {
                return Err(AccessCalculusError::ZeroLogicalWidth);
            }
            if let Some(previous) =
                widths.insert((copy.tensor, copy.element_index), copy.width_bytes)
            {
                if previous != copy.width_bytes {
                    return Err(AccessCalculusError::InconsistentLogicalWidth);
                }
            }
            payload = payload
                .checked_add(copy.width_bytes)
                .ok_or(AccessCalculusError::ArithmeticOverflow)?;
            let count = multiset.entry(*copy).or_insert(0);
            *count = count
                .checked_add(1)
                .ok_or(AccessCalculusError::ArithmeticOverflow)?;
        }
    }
    Ok(LogicalEventPartitionSummary {
        payload_bytes: payload,
        event_count: u128::try_from(partition.events.len())
            .map_err(|_| AccessCalculusError::ArithmeticOverflow)?,
        copy_multiset: multiset,
    })
}

/// Example 6.10 with an explicit one-import/one-export residence plan.
pub fn broadcast_affine_ledger(
    batch: u128,
    width: u128,
    x_bytes: u128,
    bias_bytes: u128,
    y_bytes: u128,
) -> Result<Exact<BroadcastAffineLedger>, AccessCalculusError> {
    const EXPLICIT_POINT_LIMIT: u128 = 100_000;
    if batch == 0 || width == 0 || x_bytes == 0 || bias_bytes == 0 || y_bytes == 0 {
        return Err(AccessCalculusError::InvalidShape);
    }
    let points = batch
        .checked_mul(width)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    if points > EXPLICIT_POINT_LIMIT {
        return Err(AccessCalculusError::ResourceLimit {
            requested: points,
            maximum: EXPLICIT_POINT_LIMIT,
        });
    }
    let domain = (0..batch)
        .flat_map(|b| (0..width).map(move |h| vec![b, h]))
        .collect::<Vec<_>>();
    let analyze = |tensor: &str,
                   shape: Vec<u128>,
                   role: AccessRole,
                   images: Vec<FiniteIndexPoint>|
     -> Result<FiniteAccessSummary, AccessCalculusError> {
        Ok(analyze_finite_access_relation(&FiniteAccessRelation {
            action_family: "broadcast-affine".into(),
            tensor: tensor.into(),
            tensor_shape: shape,
            iteration_domain: domain.clone(),
            operand_maps: vec![FiniteOperandAccessMap {
                operand_slot: tensor.into(),
                role,
                images,
            }],
        })?
        .value)
    };
    let x_access = analyze("X", vec![batch, width], AccessRole::Read, domain.clone())?;
    let bias_access = analyze(
        "beta",
        vec![width],
        AccessRole::Read,
        domain.iter().map(|point| vec![point[1]]).collect(),
    )?;
    let y_access = analyze("Y", vec![batch, width], AccessRole::Write, domain.clone())?;
    let x_payload = points
        .checked_mul(x_bytes)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    let bias_payload = width
        .checked_mul(bias_bytes)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    let y_payload = points
        .checked_mul(y_bytes)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    let payload = x_payload
        .checked_add(bias_payload)
        .and_then(|value| value.checked_add(y_payload))
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    Ok(Exact {
        value: BroadcastAffineLedger {
            batch,
            width,
            x_access,
            bias_access,
            y_access,
            typed_work: BTreeMap::from([("add".into(), points)]),
            once_crossing_payload_bytes: payload,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Example 6.14 generalized to `n >= 3` under the two declared event plans.
pub fn sliding_stencil_ledgers(
    input_count: u128,
    scalar_bytes: u128,
) -> Result<Vec<Exact<SlidingStencilLedger>>, AccessCalculusError> {
    if input_count < 3 || scalar_bytes == 0 {
        return Err(AccessCalculusError::InvalidShape);
    }
    let outputs = input_count - 2;
    let input_references = outputs
        .checked_mul(3)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    let additions = outputs
        .checked_mul(2)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    let sliding_words = input_count
        .checked_add(outputs)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    let separate_words = outputs
        .checked_mul(4)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    let raw = scalar_bytes
        .checked_mul(4)
        .ok_or(AccessCalculusError::ArithmeticOverflow)?;
    Ok(vec![
        Exact {
            value: SlidingStencilLedger {
                candidate: StencilCandidate::SlidingWindow,
                input_references,
                distinct_input_elements: input_count,
                output_writes: outputs,
                additions,
                boundary_payload_bytes: sliding_words
                    .checked_mul(scalar_bytes)
                    .ok_or(AccessCalculusError::ArithmeticOverflow)?,
                boundary_event_count: 2,
                raw_working_storage_bytes: Some(raw),
            },
            witnesses: Vec::new(),
            evidence_source: EvidenceSource::DerivedProof,
        },
        Exact {
            value: SlidingStencilLedger {
                candidate: StencilCandidate::SeparateScalarLoads,
                input_references,
                distinct_input_elements: input_count,
                output_writes: outputs,
                additions,
                boundary_payload_bytes: separate_words
                    .checked_mul(scalar_bytes)
                    .ok_or(AccessCalculusError::ArithmeticOverflow)?,
                boundary_event_count: outputs
                    .checked_mul(2)
                    .ok_or(AccessCalculusError::ArithmeticOverflow)?,
                raw_working_storage_bytes: None,
            },
            witnesses: Vec::new(),
            evidence_source: EvidenceSource::DerivedProof,
        },
    ])
}

fn validate_unique_domain(domain: &[FiniteIndexPoint]) -> Result<(), AccessCalculusError> {
    let mut points = BTreeSet::new();
    for point in domain {
        if !points.insert(point.clone()) {
            return Err(AccessCalculusError::DuplicateIterationPoint);
        }
    }
    Ok(())
}

fn validate_tensor_index(
    index: &FiniteIndexPoint,
    shape: &[u128],
) -> Result<(), AccessCalculusError> {
    if index.len() != shape.len() {
        return Err(AccessCalculusError::IndexRankMismatch);
    }
    if index
        .iter()
        .zip(shape)
        .any(|(coordinate, extent)| coordinate >= extent)
    {
        return Err(AccessCalculusError::TensorIndexOutOfBounds);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    #[test]
    fn broadcast_affine_matches_example_six_ten() {
        let ledger = broadcast_affine_ledger(4, 3, 2, 2, 2)
            .expect("ledger")
            .value;
        assert_eq!(
            (
                ledger.x_access.reference_count,
                ledger.x_access.distinct_element_count
            ),
            (12, 12)
        );
        assert_eq!(
            (
                ledger.bias_access.reference_count,
                ledger.bias_access.distinct_element_count
            ),
            (12, 3)
        );
        assert!(ledger
            .bias_access
            .multiplicities
            .values()
            .all(|value| *value == 4));
        assert_eq!(
            (
                ledger.y_access.reference_count,
                ledger.y_access.distinct_element_count
            ),
            (12, 12)
        );
        assert_eq!(ledger.typed_work["add"], 12);
        assert_eq!(ledger.once_crossing_payload_bytes, 54);
    }

    #[test]
    fn finite_access_identity_counts_disjoint_operand_slots() {
        let relation = FiniteAccessRelation {
            action_family: "pair".into(),
            tensor: "x".into(),
            tensor_shape: vec![2],
            iteration_domain: vec![vec![0], vec![1]],
            operand_maps: vec![
                FiniteOperandAccessMap {
                    operand_slot: "left".into(),
                    role: AccessRole::Read,
                    images: vec![vec![0], vec![1]],
                },
                FiniteOperandAccessMap {
                    operand_slot: "right".into(),
                    role: AccessRole::Read,
                    images: vec![vec![1], vec![0]],
                },
            ],
        };
        let result = analyze_finite_access_relation(&relation).expect("identity");
        assert_eq!(result.value.reference_count, 4);
        assert_eq!(result.value.distinct_element_count, 2);
        assert_eq!(result.value.multiplicities[&vec![0]], 2);
        assert!(result.witnesses[0].multiplicities_sum_to_references);
    }

    #[test]
    fn non_total_and_out_of_range_access_maps_are_rejected() {
        let mut relation = FiniteAccessRelation {
            action_family: "bad".into(),
            tensor: "x".into(),
            tensor_shape: vec![2],
            iteration_domain: vec![vec![0], vec![1]],
            operand_maps: vec![FiniteOperandAccessMap {
                operand_slot: "x".into(),
                role: AccessRole::Read,
                images: vec![vec![0]],
            }],
        };
        assert!(matches!(
            analyze_finite_access_relation(&relation),
            Err(AccessCalculusError::NonTotalAccessMap { .. })
        ));
        relation.operand_maps[0].images.push(vec![2]);
        assert!(matches!(
            analyze_finite_access_relation(&relation),
            Err(AccessCalculusError::TensorIndexOutOfBounds)
        ));
    }

    #[test]
    fn fixed_work_program_aggregates_typed_occurrences() {
        let program = FiniteWorkProgram {
            action_family: "mixed".into(),
            iteration_domain: vec![vec![0], vec![1]],
            primitive_occurrences: vec![
                BTreeMap::from([("multiply".into(), 2), ("add".into(), 1)]),
                BTreeMap::from([("multiply".into(), 3), ("add".into(), 2)]),
            ],
        };
        let result = aggregate_finite_typed_work(&program).expect("work");
        assert_eq!(result.value.typed_work["multiply"], 5);
        assert_eq!(result.value.typed_work["add"], 3);
    }

    #[test]
    fn repartition_changes_events_not_payload() {
        let tensor = sha256(b"tensor");
        let copies = (0..4)
            .map(|element_index| LogicalElementCopy {
                tensor,
                element_index,
                width_bytes: 2,
            })
            .collect::<Vec<_>>();
        let original = LogicalEventPartition {
            events: vec![LogicalEventBlock {
                name: "all".into(),
                copies: copies.clone(),
            }],
        };
        let repartitioned = LogicalEventPartition {
            events: copies
                .iter()
                .enumerate()
                .map(|(index, copy)| LogicalEventBlock {
                    name: format!("e{index}"),
                    copies: vec![*copy],
                })
                .collect(),
        };
        let result = certify_event_repartition(&original, &repartitioned).expect("repartition");
        assert!(result.value.payload_unchanged);
        assert_eq!(
            (
                result.value.original_event_count,
                result.value.repartitioned_event_count
            ),
            (1, 4)
        );
    }

    #[test]
    fn repeated_copy_increases_payload_and_is_not_a_repartition() {
        let tensor = sha256(b"tensor");
        let copy = LogicalElementCopy {
            tensor,
            element_index: 0,
            width_bytes: 4,
        };
        let once = LogicalEventPartition {
            events: vec![LogicalEventBlock {
                name: "once".into(),
                copies: vec![copy],
            }],
        };
        let twice = LogicalEventPartition {
            events: vec![LogicalEventBlock {
                name: "twice".into(),
                copies: vec![copy, copy],
            }],
        };
        assert_eq!(
            summarize_event_partition(&once)
                .expect("once")
                .payload_bytes,
            4
        );
        assert_eq!(
            summarize_event_partition(&twice)
                .expect("twice")
                .payload_bytes,
            8
        );
        assert!(matches!(
            certify_event_repartition(&once, &twice),
            Err(AccessCalculusError::DifferentCopyMultiset)
        ));
    }

    #[test]
    fn one_logical_element_cannot_change_width_between_events() {
        let tensor = sha256(b"tensor");
        let partition = LogicalEventPartition {
            events: vec![
                LogicalEventBlock {
                    name: "first".into(),
                    copies: vec![LogicalElementCopy {
                        tensor,
                        element_index: 0,
                        width_bytes: 2,
                    }],
                },
                LogicalEventBlock {
                    name: "second".into(),
                    copies: vec![LogicalElementCopy {
                        tensor,
                        element_index: 0,
                        width_bytes: 4,
                    }],
                },
            ],
        };
        assert!(matches!(
            summarize_event_partition(&partition),
            Err(AccessCalculusError::InconsistentLogicalWidth)
        ));
    }

    #[test]
    fn stencil_matches_example_six_fourteen() {
        let ledgers = sliding_stencil_ledgers(6, 2).expect("stencil");
        assert_eq!(
            (
                ledgers[0].value.input_references,
                ledgers[0].value.distinct_input_elements,
                ledgers[0].value.additions
            ),
            (12, 6, 8)
        );
        assert_eq!(
            (
                ledgers[0].value.boundary_payload_bytes,
                ledgers[0].value.boundary_event_count,
                ledgers[0].value.raw_working_storage_bytes
            ),
            (20, 2, Some(8))
        );
        assert_eq!(
            (
                ledgers[1].value.boundary_payload_bytes,
                ledgers[1].value.boundary_event_count
            ),
            (32, 8)
        );
    }
}
