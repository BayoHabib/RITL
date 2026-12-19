use std::collections::BTreeSet;
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact};
use ritl_bounds::{ByteCount, ByteRate, Rational, Time};
use ritl_hash::Digest;

use crate::ModelApproximation;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteTilingCase {
    pub admitted_input: Digest,
    pub reference_output: Digest,
    pub reconstructed_output: Digest,
}

/// Finite extensional form of Definition 4.8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteTilingDeclaration {
    pub tile_names: Vec<String>,
    pub extractor_artifacts: Vec<Digest>,
    pub tile_map_artifacts: Vec<Digest>,
    pub reconstruction_artifact: Digest,
    pub numerical_contract: Digest,
    pub cases: Vec<FiniteTilingCase>,
    pub required_dependencies_present: bool,
    pub transformed_execution_safe: bool,
    pub safety_certificate: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilingCertificate {
    pub finite_tile_count: usize,
    pub checked_admitted_inputs: usize,
    pub numerical_contract: Digest,
    pub reconstruction_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilingWitness {
    pub tile_names: Vec<String>,
    pub safety_certificate: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TilingError {
    EmptyTileSet,
    EmptyTileName { tile: usize },
    DuplicateTileName { name: String },
    ExtractorCountMismatch { expected: usize, found: usize },
    TileMapCountMismatch { expected: usize, found: usize },
    MissingArtifact { kind: &'static str, index: usize },
    MissingReconstructionArtifact,
    MissingNumericalContract,
    EmptyAdmittedDomain,
    MissingDependencies,
    UnsafeTransformedExecution,
    ReconstructionMismatch { case: usize },
    InvalidStencilParameters,
    ArithmeticOverflow,
    InvalidAffineRate(String),
}

impl fmt::Display for TilingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTileSet => write!(f, "tiling certificate needs a finite nonempty tile set"),
            Self::EmptyTileName { tile } => write!(f, "tile {tile} has an empty name"),
            Self::DuplicateTileName { name } => write!(f, "tile name `{name}` is duplicated"),
            Self::ExtractorCountMismatch { expected, found } => {
                write!(f, "found {found} extractor artifacts for {expected} tiles")
            }
            Self::TileMapCountMismatch { expected, found } => {
                write!(f, "found {found} tile-map artifacts for {expected} tiles")
            }
            Self::MissingArtifact { kind, index } => {
                write!(f, "{kind} artifact {index} is missing")
            }
            Self::MissingReconstructionArtifact => {
                write!(f, "tiling reconstruction artifact is missing")
            }
            Self::MissingNumericalContract => write!(f, "tiling numerical contract is missing"),
            Self::EmptyAdmittedDomain => {
                write!(f, "finite tiling checker needs at least one admitted input")
            }
            Self::MissingDependencies => write!(f, "tiled execution omits a required dependency"),
            Self::UnsafeTransformedExecution => write!(f, "tiled execution is not certified safe"),
            Self::ReconstructionMismatch { case } => write!(
                f,
                "tiling reconstruction differs from the reference on admitted case {case}"
            ),
            Self::InvalidStencilParameters => write!(
                f,
                "stencil tiling requires N, b, and scalar bytes positive with b <= N"
            ),
            Self::ArithmeticOverflow => write!(f, "tiling arithmetic overflow"),
            Self::InvalidAffineRate(message) => {
                write!(f, "invalid affine service model: {message}")
            }
        }
    }
}

impl std::error::Error for TilingError {}

/// Theorem 4.9 on a declared finite admitted domain.
pub fn certify_finite_exact_tiling(
    declaration: &FiniteTilingDeclaration,
) -> Result<Exact<TilingCertificate, TilingWitness>, TilingError> {
    if declaration.tile_names.is_empty() {
        return Err(TilingError::EmptyTileSet);
    }
    let mut names = BTreeSet::new();
    for (index, name) in declaration.tile_names.iter().enumerate() {
        if name.trim().is_empty() {
            return Err(TilingError::EmptyTileName { tile: index });
        }
        if !names.insert(name.clone()) {
            return Err(TilingError::DuplicateTileName { name: name.clone() });
        }
    }
    let expected = declaration.tile_names.len();
    if declaration.extractor_artifacts.len() != expected {
        return Err(TilingError::ExtractorCountMismatch {
            expected,
            found: declaration.extractor_artifacts.len(),
        });
    }
    if declaration.tile_map_artifacts.len() != expected {
        return Err(TilingError::TileMapCountMismatch {
            expected,
            found: declaration.tile_map_artifacts.len(),
        });
    }
    for (index, artifact) in declaration.extractor_artifacts.iter().enumerate() {
        if *artifact == Digest::ZERO {
            return Err(TilingError::MissingArtifact {
                kind: "extractor",
                index,
            });
        }
    }
    for (index, artifact) in declaration.tile_map_artifacts.iter().enumerate() {
        if *artifact == Digest::ZERO {
            return Err(TilingError::MissingArtifact {
                kind: "tile map",
                index,
            });
        }
    }
    if declaration.reconstruction_artifact == Digest::ZERO {
        return Err(TilingError::MissingReconstructionArtifact);
    }
    if declaration.numerical_contract == Digest::ZERO {
        return Err(TilingError::MissingNumericalContract);
    }
    if declaration.cases.is_empty() {
        return Err(TilingError::EmptyAdmittedDomain);
    }
    if !declaration.required_dependencies_present {
        return Err(TilingError::MissingDependencies);
    }
    if !declaration.transformed_execution_safe || declaration.safety_certificate == Digest::ZERO {
        return Err(TilingError::UnsafeTransformedExecution);
    }
    for (index, case) in declaration.cases.iter().enumerate() {
        if case.admitted_input == Digest::ZERO || case.reference_output != case.reconstructed_output
        {
            return Err(TilingError::ReconstructionMismatch { case: index });
        }
    }
    Ok(Exact {
        value: TilingCertificate {
            finite_tile_count: expected,
            checked_admitted_inputs: declaration.cases.len(),
            numerical_contract: declaration.numerical_contract,
            reconstruction_artifact: declaration.reconstruction_artifact,
        },
        witnesses: vec![TilingWitness {
            tile_names: declaration.tile_names.clone(),
            safety_certificate: declaration.safety_certificate,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary32Association {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReductionTilingAssessment {
    ExactBitwise {
        reference_bits: u32,
    },
    ExactByDeclaredReassociation {
        reference_bits: u32,
        candidate_bits: u32,
        contract_artifact: Digest,
    },
    RequiresPositiveTolerance {
        reference_bits: u32,
        candidate_bits: u32,
        absolute_error_bits: u32,
    },
}

/// Evaluates the two three-term binary32 trees and refuses to infer exactness
/// from rectangular coverage alone.
#[must_use]
pub fn assess_binary32_reduction_tiling(
    inputs: [u32; 3],
    reference: Binary32Association,
    candidate: Binary32Association,
    reassociation_contract: Option<Digest>,
) -> ReductionTilingAssessment {
    let evaluate = |association| {
        let [a, b, c] = inputs.map(f32::from_bits);
        match association {
            Binary32Association::Left => (a + b) + c,
            Binary32Association::Right => a + (b + c),
        }
    };
    let reference_value = evaluate(reference);
    let candidate_value = evaluate(candidate);
    if reference_value.to_bits() == candidate_value.to_bits() {
        ReductionTilingAssessment::ExactBitwise {
            reference_bits: reference_value.to_bits(),
        }
    } else if let Some(contract_artifact) = reassociation_contract.filter(|id| *id != Digest::ZERO)
    {
        ReductionTilingAssessment::ExactByDeclaredReassociation {
            reference_bits: reference_value.to_bits(),
            candidate_bits: candidate_value.to_bits(),
            contract_artifact,
        }
    } else {
        ReductionTilingAssessment::RequiresPositiveTolerance {
            reference_bits: reference_value.to_bits(),
            candidate_bits: candidate_value.to_bits(),
            absolute_error_bits: (reference_value - candidate_value).abs().to_bits(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StencilTilingLedger {
    pub output_count: u128,
    pub tile_size: u128,
    pub tile_count: u128,
    pub payload_bytes: u128,
    pub message_count: u128,
    pub launch_count: u128,
    pub tile_footprint_bytes: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StencilTilingWitness {
    pub scalar_bytes: u128,
    pub retains_shared_halo: bool,
}

/// Equation (4.1.12) for the declared independent no-halo-retention plan.
pub fn stencil_tiling_exact_ledger(
    output_count: u128,
    tile_size: u128,
    scalar_bytes: u128,
) -> Result<Exact<StencilTilingLedger, StencilTilingWitness>, TilingError> {
    if output_count == 0 || tile_size == 0 || scalar_bytes == 0 || tile_size > output_count {
        return Err(TilingError::InvalidStencilParameters);
    }
    let tile_count = ceil_div(output_count, tile_size);
    let payload_scalars = output_count
        .checked_mul(2)
        .and_then(|value| value.checked_add(tile_count))
        .ok_or(TilingError::ArithmeticOverflow)?;
    let payload_bytes = scalar_bytes
        .checked_mul(payload_scalars)
        .ok_or(TilingError::ArithmeticOverflow)?;
    let message_count = tile_count
        .checked_mul(2)
        .ok_or(TilingError::ArithmeticOverflow)?;
    let tile_footprint_bytes = tile_size
        .checked_mul(2)
        .and_then(|value| value.checked_add(1))
        .and_then(|value| value.checked_mul(scalar_bytes))
        .ok_or(TilingError::ArithmeticOverflow)?;
    Ok(Exact {
        value: StencilTilingLedger {
            output_count,
            tile_size,
            tile_count,
            payload_bytes,
            message_count,
            launch_count: tile_count,
            tile_footprint_bytes,
        },
        witnesses: vec![StencilTilingWitness {
            scalar_bytes,
            retains_shared_halo: false,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StencilAffineServiceWitness {
    pub message_count: u128,
    pub occupied_startup: Time,
    pub payload_bytes: u128,
}

/// Equation (4.1.13), explicitly classified as a model approximation.
pub fn stencil_affine_service(
    ledger: &StencilTilingLedger,
    occupied_startup: Time,
    payload_rate: ByteRate,
) -> Result<ModelApproximation<Time, StencilAffineServiceWitness>, TilingError> {
    let startup_volume = occupied_startup
        .0
        .checked_mul(Rational::from_integer(ledger.message_count))
        .map_err(|_| TilingError::ArithmeticOverflow)?;
    let payload_time = payload_rate
        .service_time(ByteCount(ledger.payload_bytes))
        .map_err(|error| TilingError::InvalidAffineRate(error.to_string()))?;
    let value = Time(
        startup_volume
            .checked_add(payload_time.0)
            .map_err(|_| TilingError::ArithmeticOverflow)?,
    );
    Ok(ModelApproximation {
        value,
        witnesses: vec![StencilAffineServiceWitness {
            message_count: ledger.message_count,
            occupied_startup,
            payload_bytes: ledger.payload_bytes,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

const fn ceil_div(numerator: u128, denominator: u128) -> u128 {
    numerator / denominator
        + if numerator.is_multiple_of(denominator) {
            0
        } else {
            1
        }
}
