use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, OpenResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbeddingCandidate {
    DirectGather,
    RetainReferencedRows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmbeddingCandidateLedger {
    pub candidate: EmbeddingCandidate,
    pub table_boundary_payload_bytes: u128,
    pub table_boundary_event_count: u128,
    pub retained_row_storage_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddingLookupDemand {
    pub table_rows: u128,
    pub embedding_width: u128,
    pub scalar_bytes: u128,
    pub frozen_indices: Vec<u128>,
    pub unique_referenced_rows: u128,
    pub reference_count: u128,
    pub distinct_element_count: u128,
    pub row_occurrence_multiplicities: BTreeMap<u128, u128>,
    pub direct_gather: EmbeddingCandidateLedger,
    pub retain_all: EmbeddingCandidateLedger,
    pub shape_only_unique_row_bounds: (u128, u128),
    pub runtime_deduplication_actions_included: bool,
    pub contains_machine_binding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConvolutionShape {
    pub batch: u128,
    pub input_channels: u128,
    pub input_height: u128,
    pub input_width: u128,
    pub output_channels: u128,
    pub output_height: u128,
    pub output_width: u128,
    pub kernel_height: u128,
    pub kernel_width: u128,
    pub stride_height: u128,
    pub stride_width: u128,
    pub dilation_height: u128,
    pub dilation_width: u128,
    pub input_scalar_bytes: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvolutionLoweringCandidate {
    IndexedView,
    MaterializedIm2Col,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConvolutionLoweringLedger {
    pub candidate: ConvolutionLoweringCandidate,
    pub lowering_boundary_payload_bytes: u128,
    pub lowering_boundary_event_count: u128,
    pub raw_lowering_allocation_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexedConvolutionDemand {
    pub shape: ConvolutionShape,
    pub reduction_width: u128,
    pub output_element_count: u128,
    pub multiplications: u128,
    pub additions: u128,
    pub weight_references: u128,
    pub weight_distinct_elements: u128,
    pub weight_multiplicity: u128,
    /// Multiplicity of one `(batch, channel, h, w)` element, shared across batch/channel.
    pub spatial_input_multiplicity: BTreeMap<(u128, u128), u128>,
    pub input_references: u128,
    pub input_distinct_elements: u128,
    pub indexed_view: ConvolutionLoweringLedger,
    pub materialized_im2col: ConvolutionLoweringLedger,
    pub materialized_padding_assumed: bool,
    pub contains_machine_binding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedRoute {
    pub token: u128,
    pub expert: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedRoutingShape {
    pub token_count: u128,
    pub expert_count: u128,
    pub input_width: u128,
    pub output_width: u128,
    pub input_scalar_bytes: u128,
    pub output_scalar_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpertPackedRecordObligation {
    pub exact_event_count: u128,
    pub missing_components: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedRoutingDemand {
    pub token_count: u128,
    pub expert_count: u128,
    pub input_width: u128,
    pub output_width: u128,
    pub frozen_routes: Vec<FixedRoute>,
    pub route_edge_count: u128,
    pub active_token_count: u128,
    pub active_expert_count: u128,
    pub token_degrees: Vec<u128>,
    pub expert_loads: Vec<u128>,
    pub multiplications: u128,
    pub additions: u128,
    pub input_references: u128,
    pub input_distinct_elements: u128,
    pub weight_references: u128,
    pub weight_distinct_elements: u128,
    pub input_multiplicity_by_token: Vec<u128>,
    pub weight_multiplicity_by_expert: Vec<u128>,
    pub dispatch_payload_bytes: u128,
    pub return_payload_bytes: u128,
    pub tokenwise_event_count: u128,
    pub expert_packed_record: OpenResult<ExpertPackedRecordObligation>,
    pub topology_claimed: bool,
    pub elapsed_time_claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecializationError {
    ZeroDimensionOrWidth,
    EmptyIndexRealization,
    EmbeddingIndexOutOfRange {
        position: usize,
        index: u128,
        rows: u128,
    },
    InvalidConvolutionExtent {
        axis: &'static str,
        required: u128,
        available: u128,
    },
    FiberDerivationResourceLimit {
        required: u128,
        limit: u128,
    },
    RoutingDegreeResourceLimit {
        required: u128,
        limit: u128,
    },
    RouteOutOfRange {
        position: usize,
        token: u128,
        expert: u128,
        token_count: u128,
        expert_count: u128,
    },
    DuplicateRoute {
        token: u128,
        expert: u128,
    },
    ArithmeticOverflow,
}

impl fmt::Display for SpecializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDimensionOrWidth => write!(f, "specialization dimensions and scalar widths must be positive"),
            Self::EmptyIndexRealization => write!(f, "embedding lookup requires a nonempty frozen index realization"),
            Self::EmbeddingIndexOutOfRange { position, index, rows } => write!(f, "embedding index {index} at position {position} is outside [0,{rows})"),
            Self::InvalidConvolutionExtent { axis, required, available } => write!(f, "convolution requires {required} input positions on {axis}, but only {available} are available"),
            Self::FiberDerivationResourceLimit { required, limit } => write!(f, "convolution fiber derivation needs {required} spatial visits, exceeding limit {limit}"),
            Self::RoutingDegreeResourceLimit { required, limit } => write!(f, "routing degree vectors need {required} entries, exceeding limit {limit}"),
            Self::RouteOutOfRange { position, token, expert, token_count, expert_count } => write!(f, "route {position}=({token},{expert}) is outside token/expert extents ({token_count},{expert_count})"),
            Self::DuplicateRoute { token, expert } => write!(f, "fixed routing relation contains duplicate edge ({token},{expert})"),
            Self::ArithmeticOverflow => write!(f, "controlled-specialization arithmetic overflow"),
        }
    }
}

impl std::error::Error for SpecializationError {}

/// Equations 6.68-6.72 for one frozen, zero-based index realization.
pub fn embedding_lookup_demand(
    table_rows: u128,
    embedding_width: u128,
    scalar_bytes: u128,
    frozen_indices: Vec<u128>,
) -> Result<Exact<EmbeddingLookupDemand>, SpecializationError> {
    if table_rows == 0 || embedding_width == 0 || scalar_bytes == 0 {
        return Err(SpecializationError::ZeroDimensionOrWidth);
    }
    if frozen_indices.is_empty() {
        return Err(SpecializationError::EmptyIndexRealization);
    }
    let mut row_occurrence_multiplicities = BTreeMap::new();
    for (position, index) in frozen_indices.iter().copied().enumerate() {
        if index >= table_rows {
            return Err(SpecializationError::EmbeddingIndexOutOfRange {
                position,
                index,
                rows: table_rows,
            });
        }
        let count = row_occurrence_multiplicities.entry(index).or_insert(0_u128);
        *count = checked_add(*count, 1)?;
    }
    let length = u128::try_from(frozen_indices.len())
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let unique_referenced_rows = u128::try_from(row_occurrence_multiplicities.len())
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let reference_count = checked_mul(length, embedding_width)?;
    let distinct_element_count = checked_mul(unique_referenced_rows, embedding_width)?;
    let direct_payload = checked_mul(reference_count, scalar_bytes)?;
    let retain_payload = checked_mul(distinct_element_count, scalar_bytes)?;
    Ok(Exact {
        value: EmbeddingLookupDemand {
            table_rows,
            embedding_width,
            scalar_bytes,
            frozen_indices,
            unique_referenced_rows,
            reference_count,
            distinct_element_count,
            row_occurrence_multiplicities,
            direct_gather: EmbeddingCandidateLedger {
                candidate: EmbeddingCandidate::DirectGather,
                table_boundary_payload_bytes: direct_payload,
                table_boundary_event_count: length,
                retained_row_storage_bytes: 0,
            },
            retain_all: EmbeddingCandidateLedger {
                candidate: EmbeddingCandidate::RetainReferencedRows,
                table_boundary_payload_bytes: retain_payload,
                table_boundary_event_count: unique_referenced_rows,
                retained_row_storage_bytes: retain_payload,
            },
            shape_only_unique_row_bounds: (1, length.min(table_rows)),
            runtime_deduplication_actions_included: false,
            contains_machine_binding: false,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Equations 6.73-6.78 with exact spatial fibers and an explicit work limit.
pub fn indexed_convolution_demand(
    shape: ConvolutionShape,
    max_fiber_visits: u128,
) -> Result<Exact<IndexedConvolutionDemand>, SpecializationError> {
    validate_convolution_shape(shape)?;
    let required_height = checked_add(
        1,
        checked_add(
            checked_mul(shape.output_height - 1, shape.stride_height)?,
            checked_mul(shape.kernel_height - 1, shape.dilation_height)?,
        )?,
    )?;
    let required_width = checked_add(
        1,
        checked_add(
            checked_mul(shape.output_width - 1, shape.stride_width)?,
            checked_mul(shape.kernel_width - 1, shape.dilation_width)?,
        )?,
    )?;
    if required_height > shape.input_height {
        return Err(SpecializationError::InvalidConvolutionExtent {
            axis: "height",
            required: required_height,
            available: shape.input_height,
        });
    }
    if required_width > shape.input_width {
        return Err(SpecializationError::InvalidConvolutionExtent {
            axis: "width",
            required: required_width,
            available: shape.input_width,
        });
    }
    let spatial_visits = checked_mul(
        checked_mul(shape.output_height, shape.output_width)?,
        checked_mul(shape.kernel_height, shape.kernel_width)?,
    )?;
    if spatial_visits > max_fiber_visits {
        return Err(SpecializationError::FiberDerivationResourceLimit {
            required: spatial_visits,
            limit: max_fiber_visits,
        });
    }

    let reduction_width = checked_mul(
        shape.input_channels,
        checked_mul(shape.kernel_height, shape.kernel_width)?,
    )?;
    let output_element_count = checked_mul(
        checked_mul(shape.batch, shape.output_channels)?,
        checked_mul(shape.output_height, shape.output_width)?,
    )?;
    let multiplications = checked_mul(output_element_count, reduction_width)?;
    let additions = checked_mul(output_element_count, reduction_width - 1)?;
    let weight_distinct_elements = checked_mul(shape.output_channels, reduction_width)?;
    let weight_multiplicity = checked_mul(
        shape.batch,
        checked_mul(shape.output_height, shape.output_width)?,
    )?;

    let mut spatial_input_multiplicity = BTreeMap::new();
    for output_h in 0..shape.output_height {
        for output_w in 0..shape.output_width {
            for kernel_h in 0..shape.kernel_height {
                for kernel_w in 0..shape.kernel_width {
                    let input_h = checked_add(
                        checked_mul(output_h, shape.stride_height)?,
                        checked_mul(kernel_h, shape.dilation_height)?,
                    )?;
                    let input_w = checked_add(
                        checked_mul(output_w, shape.stride_width)?,
                        checked_mul(kernel_w, shape.dilation_width)?,
                    )?;
                    let count = spatial_input_multiplicity
                        .entry((input_h, input_w))
                        .or_insert(0_u128);
                    *count = checked_add(*count, shape.output_channels)?;
                }
            }
        }
    }
    let spatial_reference_sum = spatial_input_multiplicity
        .values()
        .try_fold(0_u128, |sum, count| checked_add(sum, *count))?;
    let batch_channels = checked_mul(shape.batch, shape.input_channels)?;
    let input_references = checked_mul(spatial_reference_sum, batch_channels)?;
    debug_assert_eq!(input_references, multiplications);
    let referenced_spatial_positions = u128::try_from(spatial_input_multiplicity.len())
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let input_distinct_elements = checked_mul(referenced_spatial_positions, batch_channels)?;

    let im2col_elements = checked_mul(
        checked_mul(
            shape.batch,
            checked_mul(shape.output_height, shape.output_width)?,
        )?,
        reduction_width,
    )?;
    let im2col_raw = checked_mul(im2col_elements, shape.input_scalar_bytes)?;
    let materialized_im2col = ConvolutionLoweringLedger {
        candidate: ConvolutionLoweringCandidate::MaterializedIm2Col,
        lowering_boundary_payload_bytes: checked_mul(2, im2col_raw)?,
        lowering_boundary_event_count: 2,
        raw_lowering_allocation_bytes: im2col_raw,
    };
    Ok(Exact {
        value: IndexedConvolutionDemand {
            shape,
            reduction_width,
            output_element_count,
            multiplications,
            additions,
            weight_references: multiplications,
            weight_distinct_elements,
            weight_multiplicity,
            spatial_input_multiplicity,
            input_references,
            input_distinct_elements,
            indexed_view: ConvolutionLoweringLedger {
                candidate: ConvolutionLoweringCandidate::IndexedView,
                lowering_boundary_payload_bytes: 0,
                lowering_boundary_event_count: 0,
                raw_lowering_allocation_bytes: 0,
            },
            materialized_im2col,
            materialized_padding_assumed: false,
            contains_machine_binding: false,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Equations 6.79-6.85 for one frozen, zero-based routing relation.
pub fn fixed_routing_demand(
    shape: FixedRoutingShape,
    max_degree_entries: u128,
    frozen_routes: Vec<FixedRoute>,
) -> Result<Exact<FixedRoutingDemand>, SpecializationError> {
    if [
        shape.token_count,
        shape.expert_count,
        shape.input_width,
        shape.output_width,
        shape.input_scalar_bytes,
        shape.output_scalar_bytes,
    ]
    .contains(&0)
    {
        return Err(SpecializationError::ZeroDimensionOrWidth);
    }
    let required_degree_entries = checked_add(shape.token_count, shape.expert_count)?;
    if required_degree_entries > max_degree_entries {
        return Err(SpecializationError::RoutingDegreeResourceLimit {
            required: required_degree_entries,
            limit: max_degree_entries,
        });
    }
    let token_len =
        usize::try_from(shape.token_count).map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let expert_len =
        usize::try_from(shape.expert_count).map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let mut token_degrees = vec![0_u128; token_len];
    let mut expert_loads = vec![0_u128; expert_len];
    let mut seen = BTreeSet::new();
    for (position, route) in frozen_routes.iter().copied().enumerate() {
        if route.token >= shape.token_count || route.expert >= shape.expert_count {
            return Err(SpecializationError::RouteOutOfRange {
                position,
                token: route.token,
                expert: route.expert,
                token_count: shape.token_count,
                expert_count: shape.expert_count,
            });
        }
        if !seen.insert((route.token, route.expert)) {
            return Err(SpecializationError::DuplicateRoute {
                token: route.token,
                expert: route.expert,
            });
        }
        let token =
            usize::try_from(route.token).map_err(|_| SpecializationError::ArithmeticOverflow)?;
        let expert =
            usize::try_from(route.expert).map_err(|_| SpecializationError::ArithmeticOverflow)?;
        token_degrees[token] = checked_add(token_degrees[token], 1)?;
        expert_loads[expert] = checked_add(expert_loads[expert], 1)?;
    }
    let route_edge_count =
        u128::try_from(frozen_routes.len()).map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let active_token_count = count_positive(&token_degrees)?;
    let active_expert_count = count_positive(&expert_loads)?;
    let route_products = checked_mul(
        checked_mul(route_edge_count, shape.input_width)?,
        shape.output_width,
    )?;
    let dot_additions = checked_mul(
        checked_mul(route_edge_count, shape.output_width)?,
        shape.input_width - 1,
    )?;
    let combination_additions =
        checked_mul(route_edge_count - active_token_count, shape.output_width)?;
    let additions = checked_add(dot_additions, combination_additions)?;
    let input_multiplicity_by_token = token_degrees
        .iter()
        .map(|degree| checked_mul(*degree, shape.output_width))
        .collect::<Result<Vec<_>, _>>()?;
    let input_distinct_elements = checked_mul(active_token_count, shape.input_width)?;
    let weight_distinct_elements = checked_mul(
        checked_mul(active_expert_count, shape.input_width)?,
        shape.output_width,
    )?;
    let dispatch_payload_bytes = checked_mul(
        checked_mul(route_edge_count, shape.input_width)?,
        shape.input_scalar_bytes,
    )?;
    let return_payload_bytes = checked_mul(
        checked_mul(route_edge_count, shape.output_width)?,
        shape.output_scalar_bytes,
    )?;
    let packed_events = checked_mul(2, active_expert_count)?;
    Ok(Exact {
        value: FixedRoutingDemand {
            token_count: shape.token_count,
            expert_count: shape.expert_count,
            input_width: shape.input_width,
            output_width: shape.output_width,
            frozen_routes,
            route_edge_count,
            active_token_count,
            active_expert_count,
            token_degrees,
            expert_loads: expert_loads.clone(),
            multiplications: route_products,
            additions,
            input_references: route_products,
            input_distinct_elements,
            weight_references: route_products,
            weight_distinct_elements,
            input_multiplicity_by_token,
            weight_multiplicity_by_expert: expert_loads,
            dispatch_payload_bytes,
            return_payload_bytes,
            tokenwise_event_count: checked_mul(2, route_edge_count)?,
            expert_packed_record: OpenResult {
                reason: "event projection is exact, but an expert-packed full record needs packing actions and storage".to_owned(),
                witnesses: vec![ExpertPackedRecordObligation {
                    exact_event_count: packed_events,
                    missing_components: vec![
                        "permutation actions",
                        "metadata",
                        "packed buffers",
                        "token-order restoration",
                    ],
                }],
                evidence_source: EvidenceSource::TrustedDefinition,
            },
            topology_claimed: false,
            elapsed_time_claimed: false,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn validate_convolution_shape(shape: ConvolutionShape) -> Result<(), SpecializationError> {
    if [
        shape.batch,
        shape.input_channels,
        shape.input_height,
        shape.input_width,
        shape.output_channels,
        shape.output_height,
        shape.output_width,
        shape.kernel_height,
        shape.kernel_width,
        shape.stride_height,
        shape.stride_width,
        shape.dilation_height,
        shape.dilation_width,
        shape.input_scalar_bytes,
    ]
    .contains(&0)
    {
        return Err(SpecializationError::ZeroDimensionOrWidth);
    }
    Ok(())
}

fn count_positive(values: &[u128]) -> Result<u128, SpecializationError> {
    u128::try_from(values.iter().filter(|value| **value > 0).count())
        .map_err(|_| SpecializationError::ArithmeticOverflow)
}

fn checked_add(left: u128, right: u128) -> Result<u128, SpecializationError> {
    left.checked_add(right)
        .ok_or(SpecializationError::ArithmeticOverflow)
}

fn checked_mul(left: u128, right: u128) -> Result<u128, SpecializationError> {
    left.checked_mul(right)
        .ok_or(SpecializationError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedding_realization_preserves_repetition_multiplicities() {
        let demand = embedding_lookup_demand(8, 4, 2, vec![2, 5, 2, 2, 7])
            .unwrap()
            .value;
        assert_eq!(demand.unique_referenced_rows, 3);
        assert_eq!(demand.reference_count, 20);
        assert_eq!(demand.distinct_element_count, 12);
        assert_eq!(demand.row_occurrence_multiplicities[&2], 3);
        assert_eq!(demand.row_occurrence_multiplicities[&5], 1);
        assert_eq!(demand.direct_gather.table_boundary_payload_bytes, 40);
        assert_eq!(demand.direct_gather.table_boundary_event_count, 5);
        assert_eq!(demand.retain_all.table_boundary_payload_bytes, 24);
        assert_eq!(demand.retain_all.table_boundary_event_count, 3);
        assert_eq!(demand.retain_all.retained_row_storage_bytes, 24);
        assert_eq!(demand.shape_only_unique_row_bounds, (1, 5));
    }

    #[test]
    fn embedding_requires_a_frozen_valid_realization() {
        assert_eq!(
            embedding_lookup_demand(8, 4, 2, Vec::new()).unwrap_err(),
            SpecializationError::EmptyIndexRealization
        );
        assert!(matches!(
            embedding_lookup_demand(8, 4, 2, vec![0, 8]),
            Err(SpecializationError::EmbeddingIndexOutOfRange {
                position: 1,
                index: 8,
                rows: 8
            })
        ));
    }

    fn convolution_shape() -> ConvolutionShape {
        ConvolutionShape {
            batch: 1,
            input_channels: 1,
            input_height: 4,
            input_width: 4,
            output_channels: 2,
            output_height: 2,
            output_width: 2,
            kernel_height: 2,
            kernel_width: 2,
            stride_height: 2,
            stride_width: 2,
            dilation_height: 1,
            dilation_width: 1,
            input_scalar_bytes: 2,
        }
    }

    #[test]
    fn indexed_convolution_work_weights_and_lowering_are_exact() {
        let demand = indexed_convolution_demand(convolution_shape(), 1_000)
            .unwrap()
            .value;
        assert_eq!(demand.reduction_width, 4);
        assert_eq!(demand.output_element_count, 8);
        assert_eq!(demand.multiplications, 32);
        assert_eq!(demand.additions, 24);
        assert_eq!(demand.weight_references, 32);
        assert_eq!(demand.weight_distinct_elements, 8);
        assert_eq!(demand.weight_multiplicity, 4);
        assert_eq!(demand.input_references, 32);
        assert_eq!(demand.input_distinct_elements, 16);
        assert_eq!(demand.indexed_view.lowering_boundary_payload_bytes, 0);
        assert_eq!(demand.materialized_im2col.raw_lowering_allocation_bytes, 32);
        assert_eq!(
            demand.materialized_im2col.lowering_boundary_payload_bytes,
            64
        );
        assert_eq!(demand.materialized_im2col.lowering_boundary_event_count, 2);
    }

    #[test]
    fn convolution_fibers_preserve_overlap_edge_effects_and_dilation() {
        let mut shape = convolution_shape();
        shape.input_height = 5;
        shape.input_width = 5;
        shape.output_height = 3;
        shape.output_width = 3;
        shape.stride_height = 1;
        shape.stride_width = 1;
        shape.dilation_height = 2;
        shape.dilation_width = 2;
        let demand = indexed_convolution_demand(shape, 1_000).unwrap().value;
        assert_eq!(demand.spatial_input_multiplicity[&(0, 0)], 2);
        assert_eq!(demand.spatial_input_multiplicity[&(2, 2)], 8);
        assert_eq!(demand.spatial_input_multiplicity[&(4, 4)], 2);
        assert_eq!(demand.input_references, demand.multiplications);
    }

    #[test]
    fn convolution_extent_limit_and_overflow_are_explicit() {
        let mut shape = convolution_shape();
        shape.output_height = 3;
        assert!(matches!(
            indexed_convolution_demand(shape, 1_000),
            Err(SpecializationError::InvalidConvolutionExtent { axis: "height", .. })
        ));
        shape = convolution_shape();
        assert_eq!(
            indexed_convolution_demand(shape, 15).unwrap_err(),
            SpecializationError::FiberDerivationResourceLimit {
                required: 16,
                limit: 15
            }
        );
        shape.batch = u128::MAX;
        assert_eq!(
            indexed_convolution_demand(shape, 1_000).unwrap_err(),
            SpecializationError::ArithmeticOverflow
        );
    }

    fn routes() -> Vec<FixedRoute> {
        vec![
            FixedRoute {
                token: 0,
                expert: 0,
            },
            FixedRoute {
                token: 0,
                expert: 1,
            },
            FixedRoute {
                token: 1,
                expert: 1,
            },
            FixedRoute {
                token: 3,
                expert: 1,
            },
        ]
    }

    fn routing_shape() -> FixedRoutingShape {
        FixedRoutingShape {
            token_count: 4,
            expert_count: 3,
            input_width: 2,
            output_width: 3,
            input_scalar_bytes: 2,
            output_scalar_bytes: 4,
        }
    }

    #[test]
    fn fixed_routing_work_accesses_and_payloads_are_exact() {
        let demand = fixed_routing_demand(routing_shape(), 100, routes())
            .unwrap()
            .value;
        assert_eq!(demand.route_edge_count, 4);
        assert_eq!(demand.active_token_count, 3);
        assert_eq!(demand.active_expert_count, 2);
        assert_eq!(demand.token_degrees, vec![2, 1, 0, 1]);
        assert_eq!(demand.expert_loads, vec![1, 3, 0]);
        assert_eq!(demand.multiplications, 24);
        assert_eq!(demand.additions, 15);
        assert_eq!(demand.input_references, 24);
        assert_eq!(demand.input_distinct_elements, 6);
        assert_eq!(demand.weight_references, 24);
        assert_eq!(demand.weight_distinct_elements, 12);
        assert_eq!(demand.input_multiplicity_by_token, vec![6, 3, 0, 3]);
        assert_eq!(demand.weight_multiplicity_by_expert, vec![1, 3, 0]);
        assert_eq!(demand.dispatch_payload_bytes, 16);
        assert_eq!(demand.return_payload_bytes, 48);
        assert_eq!(demand.tokenwise_event_count, 8);
        assert!(!demand.topology_claimed);
        assert!(!demand.elapsed_time_claimed);
    }

    #[test]
    fn expert_packing_event_projection_does_not_complete_the_record() {
        let demand = fixed_routing_demand(routing_shape(), 100, routes())
            .unwrap()
            .value;
        let obligation = demand.expert_packed_record.witnesses.first().unwrap();
        assert_eq!(obligation.exact_event_count, 4);
        assert_eq!(obligation.missing_components.len(), 4);
        assert!(demand
            .expert_packed_record
            .reason
            .contains("needs packing actions"));
    }

    #[test]
    fn routing_relation_rejects_duplicates_and_out_of_range_edges() {
        assert_eq!(
            fixed_routing_demand(routing_shape(), 6, routes()).unwrap_err(),
            SpecializationError::RoutingDegreeResourceLimit {
                required: 7,
                limit: 6
            }
        );
        assert_eq!(
            fixed_routing_demand(
                FixedRoutingShape {
                    token_count: 2,
                    expert_count: 2,
                    input_width: 1,
                    output_width: 1,
                    input_scalar_bytes: 1,
                    output_scalar_bytes: 1,
                },
                100,
                vec![
                    FixedRoute {
                        token: 0,
                        expert: 1
                    },
                    FixedRoute {
                        token: 0,
                        expert: 1
                    }
                ]
            )
            .unwrap_err(),
            SpecializationError::DuplicateRoute {
                token: 0,
                expert: 1
            }
        );
        assert!(matches!(
            fixed_routing_demand(
                FixedRoutingShape {
                    token_count: 2,
                    expert_count: 2,
                    input_width: 1,
                    output_width: 1,
                    input_scalar_bytes: 1,
                    output_scalar_bytes: 1,
                },
                100,
                vec![FixedRoute {
                    token: 2,
                    expert: 0
                }]
            ),
            Err(SpecializationError::RouteOutOfRange { position: 0, .. })
        ));
    }

    #[test]
    fn empty_routing_relation_has_zero_demand_without_underflow() {
        let demand = fixed_routing_demand(
            FixedRoutingShape {
                token_count: 2,
                expert_count: 2,
                input_width: 3,
                output_width: 4,
                input_scalar_bytes: 2,
                output_scalar_bytes: 2,
            },
            100,
            Vec::new(),
        )
        .unwrap()
        .value;
        assert_eq!(demand.multiplications, 0);
        assert_eq!(demand.additions, 0);
        assert_eq!(demand.tokenwise_event_count, 0);
        assert_eq!(
            demand.expert_packed_record.witnesses[0].exact_event_count,
            0
        );
    }
}
