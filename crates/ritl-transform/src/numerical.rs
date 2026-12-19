use std::fmt;

use ritl_analysis::{EvidenceSource, UpperBound};
use ritl_bounds::Rational;
use ritl_hash::Digest;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReachableDomainEvidence {
    pub exact_reachable_domain: Digest,
    pub transformed_reachable_domain: Digest,
    pub local_error_certificates: Vec<Digest>,
    pub lipschitz_certificates: Vec<Digest>,
    pub domains_cover_both_executions: bool,
    pub norm_chain_compatible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericalErrorWitness {
    pub local_errors: Vec<Rational>,
    pub lipschitz_constants: Vec<Rational>,
    pub exact_reachable_domain: Digest,
    pub transformed_reachable_domain: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumericalError {
    EmptyPipeline,
    LengthMismatch,
    MissingDomainArtifact,
    IncompleteLocalCertificates,
    IncompleteLipschitzCertificates,
    DomainCoverageNotProved,
    IncompatibleNormChain,
    ArithmeticOverflow,
}

impl fmt::Display for NumericalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPipeline => write!(f, "numerical error pipeline must not be empty"),
            Self::LengthMismatch => write!(
                f,
                "local errors, Lipschitz constants, and their certificates must have equal lengths"
            ),
            Self::MissingDomainArtifact => write!(
                f,
                "exact or transformed reachable-domain artifact is missing"
            ),
            Self::IncompleteLocalCertificates => {
                write!(f, "a local numerical error certificate is missing")
            }
            Self::IncompleteLipschitzCertificates => {
                write!(f, "a Lipschitz certificate is missing")
            }
            Self::DomainCoverageNotProved => write!(
                f,
                "certified domains do not cover both reachable executions"
            ),
            Self::IncompatibleNormChain => write!(
                f,
                "adjacent error bounds do not use a compatible norm chain"
            ),
            Self::ArithmeticOverflow => write!(f, "numerical error-bound arithmetic overflow"),
        }
    }
}

impl std::error::Error for NumericalError {}

/// Theorem 4.15: `sum_i eta_i product_{j=i+1}^m L_j`.
pub fn propagate_numerical_error(
    local_errors: &[Rational],
    lipschitz_constants: &[Rational],
    evidence: &ReachableDomainEvidence,
) -> Result<UpperBound<Rational, NumericalErrorWitness>, NumericalError> {
    if local_errors.is_empty() {
        return Err(NumericalError::EmptyPipeline);
    }
    let length = local_errors.len();
    if lipschitz_constants.len() != length
        || evidence.local_error_certificates.len() != length
        || evidence.lipschitz_certificates.len() != length
    {
        return Err(NumericalError::LengthMismatch);
    }
    if evidence.exact_reachable_domain == Digest::ZERO
        || evidence.transformed_reachable_domain == Digest::ZERO
    {
        return Err(NumericalError::MissingDomainArtifact);
    }
    if evidence.local_error_certificates.contains(&Digest::ZERO) {
        return Err(NumericalError::IncompleteLocalCertificates);
    }
    if evidence.lipschitz_certificates.contains(&Digest::ZERO) {
        return Err(NumericalError::IncompleteLipschitzCertificates);
    }
    if !evidence.domains_cover_both_executions {
        return Err(NumericalError::DomainCoverageNotProved);
    }
    if !evidence.norm_chain_compatible {
        return Err(NumericalError::IncompatibleNormChain);
    }
    let mut amplification = Rational::from_integer(1);
    let mut bound = Rational::ZERO;
    for index in (0..length).rev() {
        let contribution = local_errors[index]
            .checked_mul(amplification)
            .map_err(|_| NumericalError::ArithmeticOverflow)?;
        bound = bound
            .checked_add(contribution)
            .map_err(|_| NumericalError::ArithmeticOverflow)?;
        amplification = amplification
            .checked_mul(lipschitz_constants[index])
            .map_err(|_| NumericalError::ArithmeticOverflow)?;
    }
    Ok(UpperBound {
        value: bound,
        witnesses: vec![NumericalErrorWitness {
            local_errors: local_errors.to_vec(),
            lipschitz_constants: lipschitz_constants.to_vec(),
            exact_reachable_domain: evidence.exact_reachable_domain,
            transformed_reachable_domain: evidence.transformed_reachable_domain,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumericalBudgetAssessment {
    Certified { bound: Rational, budget: Rational },
    InsufficientCertificate { bound: Rational, budget: Rational },
}

/// A bound above budget is an insufficient certificate, not an observed violation.
#[must_use]
pub fn assess_numerical_budget(bound: Rational, budget: Rational) -> NumericalBudgetAssessment {
    if bound <= budget {
        NumericalBudgetAssessment::Certified { bound, budget }
    } else {
        NumericalBudgetAssessment::InsufficientCertificate { bound, budget }
    }
}
