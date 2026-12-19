use std::collections::BTreeSet;
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact};
use ritl_hash::Digest;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhysicalLayout {
    pub offsets: Vec<u128>,
    pub addressable_unit: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutSummary {
    pub logical_elements: usize,
    pub physical_span: u128,
    pub padding_units: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutConjugacyEvidence {
    pub state_bijection: Digest,
    pub inverse_map: Digest,
    pub transformed_safety_certificate: Digest,
    pub source_execution_safe: bool,
    pub map_is_bijective: bool,
    pub inverse_checked: bool,
    pub encoder_conjugated: bool,
    pub every_action_conjugated: bool,
    pub every_producer_consumer_updated: bool,
    pub every_transfer_updated: bool,
    pub decoder_conjugated: bool,
    pub transformed_execution_safe: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutConjugacyCertificate {
    pub layout: LayoutSummary,
    pub state_bijection: Digest,
    pub inverse_map: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutConjugacyWitness {
    pub semantic_boundary_complete: bool,
    pub transformed_safety_certificate: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    EmptyAddressableUnit,
    DuplicateOffset { first: usize, second: usize },
    ArithmeticOverflow,
    MissingConjugacyArtifact,
    SourceExecutionUnsafe,
    MapNotBijective,
    InverseNotChecked,
    IncompleteSemanticBoundary,
    TransformedExecutionUnsafe,
    InvalidRowLayoutParameters,
    InvalidPackingParameters,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddressableUnit => write!(f, "layout addressable unit must not be empty"),
            Self::DuplicateOffset { first, second } => write!(
                f,
                "logical coordinates {first} and {second} share one physical offset"
            ),
            Self::ArithmeticOverflow => write!(f, "layout arithmetic overflow"),
            Self::MissingConjugacyArtifact => {
                write!(f, "layout conjugacy or inverse artifact is missing")
            }
            Self::SourceExecutionUnsafe => write!(f, "source execution is not certified safe"),
            Self::MapNotBijective => write!(
                f,
                "physical layout map is not certified bijective on represented states"
            ),
            Self::InverseNotChecked => write!(f, "layout inverse was not checked"),
            Self::IncompleteSemanticBoundary => write!(
                f,
                "encoder, actions, producers/consumers, transfers, and decoder must all be updated"
            ),
            Self::TransformedExecutionUnsafe => {
                write!(f, "transformed layout execution is not certified safe")
            }
            Self::InvalidRowLayoutParameters => write!(
                f,
                "row layout dimensions, element bytes, and alignment must be positive"
            ),
            Self::InvalidPackingParameters => write!(
                f,
                "packing element count, bit width, and alignment must be positive"
            ),
        }
    }
}

impl std::error::Error for LayoutError {}

pub fn validate_physical_layout(
    layout: &PhysicalLayout,
) -> Result<Exact<LayoutSummary>, LayoutError> {
    if layout.addressable_unit.trim().is_empty() {
        return Err(LayoutError::EmptyAddressableUnit);
    }
    let mut seen = BTreeSet::new();
    for (second, &offset) in layout.offsets.iter().enumerate() {
        if !seen.insert(offset) {
            let first = layout
                .offsets
                .iter()
                .position(|value| *value == offset)
                .unwrap_or(second);
            return Err(LayoutError::DuplicateOffset { first, second });
        }
    }
    let physical_span = layout
        .offsets
        .iter()
        .copied()
        .max()
        .map_or(Ok(0), |maximum| {
            maximum
                .checked_add(1)
                .ok_or(LayoutError::ArithmeticOverflow)
        })?;
    let logical_elements = layout.offsets.len();
    let padding_units = physical_span
        .checked_sub(logical_elements as u128)
        .ok_or(LayoutError::ArithmeticOverflow)?;
    Ok(Exact {
        value: LayoutSummary {
            logical_elements,
            physical_span,
            padding_units,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

/// Theorem 4.13: exactness by state conjugacy `H` and its checked inverse.
pub fn certify_exact_layout_conjugacy(
    layout: &PhysicalLayout,
    evidence: &LayoutConjugacyEvidence,
) -> Result<Exact<LayoutConjugacyCertificate, LayoutConjugacyWitness>, LayoutError> {
    let summary = validate_physical_layout(layout)?.value;
    if evidence.state_bijection == Digest::ZERO || evidence.inverse_map == Digest::ZERO {
        return Err(LayoutError::MissingConjugacyArtifact);
    }
    if !evidence.source_execution_safe {
        return Err(LayoutError::SourceExecutionUnsafe);
    }
    if !evidence.map_is_bijective {
        return Err(LayoutError::MapNotBijective);
    }
    if !evidence.inverse_checked {
        return Err(LayoutError::InverseNotChecked);
    }
    if !(evidence.encoder_conjugated
        && evidence.every_action_conjugated
        && evidence.every_producer_consumer_updated
        && evidence.every_transfer_updated
        && evidence.decoder_conjugated)
    {
        return Err(LayoutError::IncompleteSemanticBoundary);
    }
    if !evidence.transformed_execution_safe
        || evidence.transformed_safety_certificate == Digest::ZERO
    {
        return Err(LayoutError::TransformedExecutionUnsafe);
    }
    Ok(Exact {
        value: LayoutConjugacyCertificate {
            layout: summary,
            state_bijection: evidence.state_bijection,
            inverse_map: evidence.inverse_map,
        },
        witnesses: vec![LayoutConjugacyWitness {
            semantic_boundary_complete: true,
            transformed_safety_certificate: evidence.transformed_safety_certificate,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowPaddedLayout {
    pub row_stride_bytes: u128,
    pub footprint_bytes: u128,
    pub padding_bytes: u128,
}

/// Example 4.14: exact row padding ledger.
pub fn row_padded_layout(
    rows: u128,
    columns: u128,
    element_bytes: u128,
    alignment: u128,
) -> Result<Exact<RowPaddedLayout>, LayoutError> {
    if rows == 0 || columns == 0 || element_bytes == 0 || alignment == 0 {
        return Err(LayoutError::InvalidRowLayoutParameters);
    }
    let row_bytes = columns
        .checked_mul(element_bytes)
        .ok_or(LayoutError::ArithmeticOverflow)?;
    let row_stride_bytes = align_up(row_bytes, alignment)?;
    let footprint_bytes = rows
        .checked_mul(row_stride_bytes)
        .ok_or(LayoutError::ArithmeticOverflow)?;
    let logical_bytes = rows
        .checked_mul(row_bytes)
        .ok_or(LayoutError::ArithmeticOverflow)?;
    let padding_bytes = footprint_bytes
        .checked_sub(logical_bytes)
        .ok_or(LayoutError::ArithmeticOverflow)?;
    Ok(Exact {
        value: RowPaddedLayout {
            row_stride_bytes,
            footprint_bytes,
            padding_bytes,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackedQuantizedFootprint {
    pub packed_payload_bytes: u128,
    pub unaligned_bytes: u128,
    pub aligned_footprint_bytes: u128,
    pub alignment_padding_bytes: u128,
}

/// Equation (4.1.20): byte packing plus metadata and physical alignment.
pub fn packed_quantized_footprint(
    elements: u128,
    bits_per_element: u128,
    metadata_bytes: u128,
    alignment: u128,
) -> Result<Exact<PackedQuantizedFootprint>, LayoutError> {
    if elements == 0 || bits_per_element == 0 || alignment == 0 {
        return Err(LayoutError::InvalidPackingParameters);
    }
    let bits = elements
        .checked_mul(bits_per_element)
        .ok_or(LayoutError::ArithmeticOverflow)?;
    let packed_payload_bytes = ceil_div(bits, 8);
    let unaligned_bytes = packed_payload_bytes
        .checked_add(metadata_bytes)
        .ok_or(LayoutError::ArithmeticOverflow)?;
    let aligned_footprint_bytes = align_up(unaligned_bytes, alignment)?;
    let alignment_padding_bytes = aligned_footprint_bytes - unaligned_bytes;
    Ok(Exact {
        value: PackedQuantizedFootprint {
            packed_payload_bytes,
            unaligned_bytes,
            aligned_footprint_bytes,
            alignment_padding_bytes,
        },
        witnesses: Vec::new(),
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn align_up(value: u128, alignment: u128) -> Result<u128, LayoutError> {
    ceil_div(value, alignment)
        .checked_mul(alignment)
        .ok_or(LayoutError::ArithmeticOverflow)
}

const fn ceil_div(numerator: u128, denominator: u128) -> u128 {
    numerator / denominator
        + if numerator.is_multiple_of(denominator) {
            0
        } else {
            1
        }
}
