use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, UpperBound};
use ritl_bounds::Rational;
use ritl_hash::Digest;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteObservableCase {
    pub input: Digest,
    pub transformed_outputs: Vec<Digest>,
    pub reference_outputs: Vec<Digest>,
    /// Row-major exact distances: transformed output, then reference output.
    pub distances: Vec<Rational>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteDirectedDiscrepancyDeclaration {
    pub domain: Digest,
    pub observable_space: Digest,
    pub transformed_execution: Digest,
    pub reference_execution: Digest,
    pub transformed_safe_on_domain: bool,
    pub reference_safe_on_domain: bool,
    pub exact_finite_enumeration_artifact: Digest,
    pub cases: Vec<FiniteObservableCase>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectedDiscrepancyWitness {
    pub input_index: usize,
    pub transformed_output_index: usize,
    pub nearest_reference_output_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiscrepancyError {
    MissingArtifact(&'static str),
    UnsafeExecution,
    EmptyDomain,
    EmptyObservableSet {
        case: usize,
        side: &'static str,
    },
    DistanceMatrixSize {
        case: usize,
        expected: usize,
        found: usize,
    },
    DuplicateInput {
        first: usize,
        second: usize,
    },
    EmptyComposition,
    MissingPseudometricCertificate,
    PseudometricNotCertified,
    UnsafeCompositionStage {
        stage: usize,
    },
    CompositionDomainMismatch {
        stage: usize,
    },
    BrokenCompositionChain {
        stage: usize,
    },
    MissingRelativeCertificate {
        stage: usize,
    },
    ArithmeticOverflow,
}

impl fmt::Display for DiscrepancyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArtifact(kind) => write!(f, "directed discrepancy is missing {kind}"),
            Self::UnsafeExecution => {
                write!(f, "both executions must be safe on the declared domain")
            }
            Self::EmptyDomain => write!(f, "finite directed discrepancy needs at least one input"),
            Self::EmptyObservableSet { case, side } => {
                write!(f, "case {case} has an empty {side} observable set")
            }
            Self::DistanceMatrixSize {
                case,
                expected,
                found,
            } => write!(
                f,
                "case {case} distance matrix has {found} entries, expected {expected}"
            ),
            Self::DuplicateInput { first, second } => {
                write!(f, "finite domain input {second} duplicates input {first}")
            }
            Self::EmptyComposition => write!(
                f,
                "error composition needs at least one transformation step"
            ),
            Self::MissingPseudometricCertificate => {
                write!(f, "error composition is missing a pseudometric certificate")
            }
            Self::PseudometricNotCertified => write!(
                f,
                "the declared discrepancy is not certified as a pseudometric"
            ),
            Self::UnsafeCompositionStage { stage } => {
                write!(f, "composition stage {stage} is not certified safe")
            }
            Self::CompositionDomainMismatch { stage } => {
                write!(f, "composition stage {stage} uses another input domain")
            }
            Self::BrokenCompositionChain { stage } => write!(
                f,
                "composition stage {stage} does not start at the previous execution"
            ),
            Self::MissingRelativeCertificate { stage } => write!(
                f,
                "composition stage {stage} has no relative discrepancy artifact"
            ),
            Self::ArithmeticOverflow => write!(f, "error composition arithmetic overflow"),
        }
    }
}

impl std::error::Error for DiscrepancyError {}

/// Definition 4.3 evaluated exactly over declared finite observable sets.
pub fn finite_directed_observational_discrepancy(
    declaration: &FiniteDirectedDiscrepancyDeclaration,
) -> Result<Exact<Rational, DirectedDiscrepancyWitness>, DiscrepancyError> {
    for (kind, artifact) in [
        ("domain artifact", declaration.domain),
        ("observable-space artifact", declaration.observable_space),
        (
            "transformed execution artifact",
            declaration.transformed_execution,
        ),
        (
            "reference execution artifact",
            declaration.reference_execution,
        ),
        (
            "finite enumeration artifact",
            declaration.exact_finite_enumeration_artifact,
        ),
    ] {
        if artifact == Digest::ZERO {
            return Err(DiscrepancyError::MissingArtifact(kind));
        }
    }
    if !declaration.transformed_safe_on_domain || !declaration.reference_safe_on_domain {
        return Err(DiscrepancyError::UnsafeExecution);
    }
    if declaration.cases.is_empty() {
        return Err(DiscrepancyError::EmptyDomain);
    }
    for second in 0..declaration.cases.len() {
        if let Some(first) = declaration.cases[..second]
            .iter()
            .position(|case| case.input == declaration.cases[second].input)
        {
            return Err(DiscrepancyError::DuplicateInput { first, second });
        }
    }
    let mut maximum = Rational::ZERO;
    let mut witnesses = Vec::new();
    for (case_index, case) in declaration.cases.iter().enumerate() {
        if case.transformed_outputs.is_empty() {
            return Err(DiscrepancyError::EmptyObservableSet {
                case: case_index,
                side: "transformed",
            });
        }
        if case.reference_outputs.is_empty() {
            return Err(DiscrepancyError::EmptyObservableSet {
                case: case_index,
                side: "reference",
            });
        }
        let expected = case
            .transformed_outputs
            .len()
            .checked_mul(case.reference_outputs.len())
            .ok_or(DiscrepancyError::ArithmeticOverflow)?;
        if case.distances.len() != expected {
            return Err(DiscrepancyError::DistanceMatrixSize {
                case: case_index,
                expected,
                found: case.distances.len(),
            });
        }
        for transformed_index in 0..case.transformed_outputs.len() {
            let row_start = transformed_index * case.reference_outputs.len();
            let row = &case.distances[row_start..row_start + case.reference_outputs.len()];
            let (nearest_index, nearest) = row
                .iter()
                .enumerate()
                .min_by_key(|(_, value)| **value)
                .ok_or(DiscrepancyError::EmptyObservableSet {
                    case: case_index,
                    side: "reference",
                })?;
            if *nearest > maximum {
                maximum = *nearest;
                witnesses.clear();
            }
            if *nearest == maximum {
                witnesses.push(DirectedDiscrepancyWitness {
                    input_index: case_index,
                    transformed_output_index: transformed_index,
                    nearest_reference_output_index: nearest_index,
                });
            }
        }
    }
    Ok(Exact {
        value: maximum,
        witnesses,
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelativeDiscrepancyCertificate {
    pub reference_execution: Digest,
    pub transformed_execution: Digest,
    pub domain: Digest,
    pub transformed_safe_on_domain: bool,
    pub upper_bound: Rational,
    pub certificate_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PseudometricEvidence {
    pub observable_space: Digest,
    pub triangle_inequality_certified: bool,
    pub certificate_artifact: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorCompositionWitness {
    pub initial_refinement_bound: Rational,
    pub relative_bounds: Vec<Rational>,
    pub pseudometric_certificate: Digest,
}

/// Theorem 4.4. The sum is an upper bound, never an exact error identity.
pub fn compose_transformation_error(
    initial_execution: Digest,
    domain: Digest,
    initial_refinement_bound: Rational,
    initial_execution_safe: bool,
    steps: &[RelativeDiscrepancyCertificate],
    pseudometric: &PseudometricEvidence,
) -> Result<UpperBound<Rational, ErrorCompositionWitness>, DiscrepancyError> {
    if steps.is_empty() {
        return Err(DiscrepancyError::EmptyComposition);
    }
    if pseudometric.observable_space == Digest::ZERO
        || pseudometric.certificate_artifact == Digest::ZERO
    {
        return Err(DiscrepancyError::MissingPseudometricCertificate);
    }
    if !pseudometric.triangle_inequality_certified {
        return Err(DiscrepancyError::PseudometricNotCertified);
    }
    if !initial_execution_safe {
        return Err(DiscrepancyError::UnsafeCompositionStage { stage: 0 });
    }
    let mut previous = initial_execution;
    let mut bound = initial_refinement_bound;
    let mut relative_bounds = Vec::with_capacity(steps.len());
    for (index, step) in steps.iter().enumerate() {
        let stage = index + 1;
        if step.domain != domain {
            return Err(DiscrepancyError::CompositionDomainMismatch { stage });
        }
        if step.reference_execution != previous {
            return Err(DiscrepancyError::BrokenCompositionChain { stage });
        }
        if !step.transformed_safe_on_domain {
            return Err(DiscrepancyError::UnsafeCompositionStage { stage });
        }
        if step.certificate_artifact == Digest::ZERO {
            return Err(DiscrepancyError::MissingRelativeCertificate { stage });
        }
        bound = bound
            .checked_add(step.upper_bound)
            .map_err(|_| DiscrepancyError::ArithmeticOverflow)?;
        relative_bounds.push(step.upper_bound);
        previous = step.transformed_execution;
    }
    Ok(UpperBound {
        value: bound,
        witnesses: vec![ErrorCompositionWitness {
            initial_refinement_bound,
            relative_bounds,
            pseudometric_certificate: pseudometric.certificate_artifact,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}
