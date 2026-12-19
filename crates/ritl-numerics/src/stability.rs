use std::fmt;

use ritl_bounds::Rational;
use ritl_hash::{CanonicalBytes, Digest};

use crate::SignedRational;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtendedNonnegative {
    Finite(Rational),
    Infinite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbsoluteConditionModulusCertificate {
    pub exact_problem: Digest,
    pub region: Digest,
    pub input_norm: Digest,
    pub output_norm: Digest,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UniformForwardDefectCertificate {
    pub algorithm: Digest,
    pub exact_problem: Digest,
    pub domain: Digest,
    pub output_norm: Digest,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UniformBackwardErrorCertificate {
    pub algorithm: Digest,
    pub exact_problem: Digest,
    pub domain: Digest,
    pub witness_region: Digest,
    pub input_norm: Digest,
    pub radius: ExtendedNonnegative,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepresentationEnvelopeCertificate {
    pub codec: Digest,
    pub input_domain: Digest,
    pub decoded_domain: Digest,
    pub input_norm: Digest,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObserverLipschitzCertificate {
    pub reference_observer: Digest,
    pub output_tube: Digest,
    pub state_norm: Digest,
    pub observation_metric: Digest,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObserverRealizationDefectCertificate {
    pub realized_observer: Digest,
    pub reference_observer: Digest,
    pub realized_state_domain: Digest,
    pub observation_metric: Digest,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

/// Reachable-set obligations of Theorem 7.35. Each image is named separately
/// so constants proved on incompatible sets cannot be silently composed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationReachabilityEvidence {
    pub input_domain: Digest,
    pub decoded_domain: Digest,
    pub witness_region: Digest,
    pub output_tube: Digest,
    pub exact_input_image: Digest,
    pub exact_decoded_image: Digest,
    pub algorithm_decoded_image: Digest,
    pub decoded_image_identity_proof: Digest,
    pub exact_input_image_identity_proof: Digest,
    pub exact_decoded_image_identity_proof: Digest,
    pub algorithm_decoded_image_identity_proof: Digest,
    pub input_in_witness_region_proof: Digest,
    pub decoded_in_witness_region_proof: Digest,
    pub exact_input_in_tube_proof: Digest,
    pub exact_decoded_in_tube_proof: Digest,
    pub algorithm_decoded_in_tube_proof: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationBoundCertificate {
    pub representation_contribution: Rational,
    pub algorithm_contribution: Rational,
    pub observer_realization_contribution: Rational,
    pub upper_bound: Rational,
    pub input_domain: Digest,
    pub output_tube: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StabilityError {
    MissingArtifact(&'static str),
    EmptyFiniteConditionSample,
    ZeroInputDistance(usize),
    IncompatibleExactProblem,
    IncompatibleAlgorithm,
    IncompatibleDomain(&'static str),
    IncompatibleNorm(&'static str),
    InfiniteBackwardRadius,
    EmptyMatrix,
    MatrixShape,
    EmptyTopOneState,
    TopOneNeedsCompetitor,
    NonUniqueTopOneWinner,
    ZeroMargin,
    ArithmeticOverflow,
}

impl fmt::Display for StabilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArtifact(name) => write!(f, "stability certificate is missing `{name}`"),
            Self::EmptyFiniteConditionSample => {
                f.write_str("a finite condition modulus needs at least one distinct input pair")
            }
            Self::ZeroInputDistance(index) => write!(
                f,
                "condition sample {index} does not contain two distinct inputs"
            ),
            Self::IncompatibleExactProblem => {
                f.write_str("certificates refer to different exact problems")
            }
            Self::IncompatibleAlgorithm => {
                f.write_str("certificates refer to different realized algorithms")
            }
            Self::IncompatibleDomain(name) => write!(f, "incompatible reachable domain: {name}"),
            Self::IncompatibleNorm(name) => write!(f, "incompatible norm or metric: {name}"),
            Self::InfiniteBackwardRadius => {
                f.write_str("Theorem 7.33 requires a finite backward-error radius")
            }
            Self::EmptyMatrix => {
                f.write_str("componentwise propagation requires a nonempty matrix")
            }
            Self::MatrixShape => {
                f.write_str("matrix shape and coordinate envelope lengths do not agree")
            }
            Self::EmptyTopOneState => {
                f.write_str("top-one observation requires at least one logit")
            }
            Self::TopOneNeedsCompetitor => {
                f.write_str("a finite top-one decision boundary requires at least two classes")
            }
            Self::NonUniqueTopOneWinner => {
                f.write_str("Proposition 7.40 requires a unique top-one winner")
            }
            Self::ZeroMargin => {
                f.write_str("top-one preservation requires a positive certified margin")
            }
            Self::ArithmeticOverflow => {
                f.write_str("exact stability-certificate arithmetic overflow")
            }
        }
    }
}

impl std::error::Error for StabilityError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiniteConditionSample {
    pub first_input: Digest,
    pub second_input: Digest,
    pub input_distance: Rational,
    pub output_distance: Rational,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteConditionModulus {
    pub certificate: AbsoluteConditionModulusCertificate,
    pub maximizing_pairs: Vec<usize>,
}

/// Definition 7.31 evaluated exactly over an explicitly enumerated finite set.
pub fn exact_finite_condition_modulus(
    exact_problem: Digest,
    region: Digest,
    input_norm: Digest,
    output_norm: Digest,
    samples: &[FiniteConditionSample],
    enumeration_proof: Digest,
) -> Result<FiniteConditionModulus, StabilityError> {
    require_artifacts(&[
        ("exact problem", exact_problem),
        ("condition region", region),
        ("input norm", input_norm),
        ("output norm", output_norm),
        ("finite enumeration proof", enumeration_proof),
    ])?;
    if samples.is_empty() {
        return Err(StabilityError::EmptyFiniteConditionSample);
    }
    let mut maximum = Rational::ZERO;
    let mut maximizing_pairs = Vec::new();
    for (index, sample) in samples.iter().enumerate() {
        require_artifacts(&[
            ("first finite input", sample.first_input),
            ("second finite input", sample.second_input),
        ])?;
        if sample.input_distance.is_zero() {
            return Err(StabilityError::ZeroInputDistance(index));
        }
        let ratio = sample
            .output_distance
            .checked_div(sample.input_distance)
            .map_err(|_| StabilityError::ArithmeticOverflow)?;
        if ratio > maximum {
            maximum = ratio;
            maximizing_pairs.clear();
        }
        if ratio == maximum {
            maximizing_pairs.push(index);
        }
    }
    Ok(FiniteConditionModulus {
        certificate: AbsoluteConditionModulusCertificate {
            exact_problem,
            region,
            input_norm,
            output_norm,
            upper_bound: maximum,
            proof_artifact: enumeration_proof,
        },
        maximizing_pairs,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConditionedBackwardForwardBound {
    pub condition_modulus: Rational,
    pub backward_radius: Rational,
    pub forward_defect_upper_bound: Rational,
}

/// Theorem 7.33: a finite backward radius becomes a forward bound only after
/// multiplication by the exact problem's condition modulus.
pub fn condition_backward_error(
    condition: &AbsoluteConditionModulusCertificate,
    backward: &UniformBackwardErrorCertificate,
) -> Result<ConditionedBackwardForwardBound, StabilityError> {
    validate_condition(condition)?;
    validate_backward(backward)?;
    if condition.exact_problem != backward.exact_problem {
        return Err(StabilityError::IncompatibleExactProblem);
    }
    if condition.region != backward.witness_region {
        return Err(StabilityError::IncompatibleDomain(
            "backward witness region R",
        ));
    }
    if condition.input_norm != backward.input_norm {
        return Err(StabilityError::IncompatibleNorm("backward/input norm X"));
    }
    let ExtendedNonnegative::Finite(backward_radius) = backward.radius else {
        return Err(StabilityError::InfiniteBackwardRadius);
    };
    let forward_defect_upper_bound = condition
        .upper_bound
        .checked_mul(backward_radius)
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    Ok(ConditionedBackwardForwardBound {
        condition_modulus: condition.upper_bound,
        backward_radius,
        forward_defect_upper_bound,
    })
}

/// Theorem 7.35 in its forward-defect form:
/// `eta_obs + L_obs (alpha + K eta_q)`.
pub fn certify_forward_observation_bound(
    representation: &RepresentationEnvelopeCertificate,
    condition: &AbsoluteConditionModulusCertificate,
    forward: &UniformForwardDefectCertificate,
    observer: &ObserverLipschitzCertificate,
    observer_realization: &ObserverRealizationDefectCertificate,
    reachability: &ObservationReachabilityEvidence,
) -> Result<ObservationBoundCertificate, StabilityError> {
    validate_common_observation_inputs(
        representation,
        condition,
        observer,
        observer_realization,
        reachability,
    )?;
    validate_forward(forward)?;
    if forward.exact_problem != condition.exact_problem {
        return Err(StabilityError::IncompatibleExactProblem);
    }
    if forward.domain != representation.decoded_domain {
        return Err(StabilityError::IncompatibleDomain("forward defect on q(D)"));
    }
    if forward.output_norm != condition.output_norm {
        return Err(StabilityError::IncompatibleNorm("forward/output norm Z"));
    }
    if observer_realization.realized_state_domain != reachability.algorithm_decoded_image {
        return Err(StabilityError::IncompatibleDomain(
            "realized observer on A(q(D))",
        ));
    }
    let representation_contribution = condition
        .upper_bound
        .checked_mul(representation.upper_bound)
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    compose_observation_bound(
        representation_contribution,
        forward.upper_bound,
        observer,
        observer_realization,
        reachability,
    )
}

/// Corollary 7.36 in backward-stability form:
/// `eta_obs + L_obs K (eta_q + beta)`.
pub fn certify_backward_observation_bound(
    representation: &RepresentationEnvelopeCertificate,
    condition: &AbsoluteConditionModulusCertificate,
    backward: &UniformBackwardErrorCertificate,
    observer: &ObserverLipschitzCertificate,
    observer_realization: &ObserverRealizationDefectCertificate,
    reachability: &ObservationReachabilityEvidence,
) -> Result<ObservationBoundCertificate, StabilityError> {
    validate_common_observation_inputs(
        representation,
        condition,
        observer,
        observer_realization,
        reachability,
    )?;
    validate_backward(backward)?;
    if backward.exact_problem != condition.exact_problem {
        return Err(StabilityError::IncompatibleExactProblem);
    }
    if backward.domain != representation.decoded_domain {
        return Err(StabilityError::IncompatibleDomain(
            "backward defect on q(D)",
        ));
    }
    if backward.witness_region != condition.region {
        return Err(StabilityError::IncompatibleDomain(
            "backward witness region R",
        ));
    }
    if backward.input_norm != condition.input_norm {
        return Err(StabilityError::IncompatibleNorm("backward/input norm X"));
    }
    let ExtendedNonnegative::Finite(radius) = backward.radius else {
        return Err(StabilityError::InfiniteBackwardRadius);
    };
    let total_input_radius = representation
        .upper_bound
        .checked_add(radius)
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    let conditioned_radius = condition
        .upper_bound
        .checked_mul(total_input_radius)
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    compose_observation_bound(
        conditioned_radius,
        Rational::ZERO,
        observer,
        observer_realization,
        reachability,
    )
}

/// Componentwise matrix propagation used by Example 7.37. `absolute_matrix`
/// is row-major and represents `|W|`.
pub fn componentwise_linear_error_bound(
    row_count: usize,
    column_count: usize,
    absolute_matrix: &[Rational],
    coordinate_envelope: &[Rational],
) -> Result<Vec<Rational>, StabilityError> {
    if row_count == 0 || column_count == 0 {
        return Err(StabilityError::EmptyMatrix);
    }
    if absolute_matrix.len()
        != row_count
            .checked_mul(column_count)
            .ok_or(StabilityError::ArithmeticOverflow)?
        || coordinate_envelope.len() != column_count
    {
        return Err(StabilityError::MatrixShape);
    }
    absolute_matrix
        .chunks_exact(column_count)
        .map(|row| {
            row.iter().zip(coordinate_envelope).try_fold(
                Rational::ZERO,
                |sum, (weight, envelope)| {
                    let term = weight
                        .checked_mul(*envelope)
                        .map_err(|_| StabilityError::ArithmeticOverflow)?;
                    sum.checked_add(term)
                        .map_err(|_| StabilityError::ArithmeticOverflow)
                },
            )
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationRobustnessRadiusCertificate {
    pub observer: Digest,
    pub state: Digest,
    pub output_tube: Digest,
    pub state_norm: Digest,
    pub radius: ExtendedNonnegative,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryPreservationAssessment {
    Preserved {
        state_error_upper_bound: Rational,
        robustness_radius_lower_bound: Rational,
    },
    Open {
        state_error_upper_bound: Rational,
        robustness_radius_lower_bound: Rational,
    },
}

/// Proposition 7.39. Failure of the strict sufficient inequality is `Open`,
/// not evidence that an observation changed.
pub fn assess_observation_boundary(
    state_error_upper_bound: Rational,
    robustness_radius_lower_bound: Rational,
    exact_and_realized_in_tube_proof: Digest,
    state_error_proof: Digest,
    radius_lower_bound_proof: Digest,
) -> Result<BoundaryPreservationAssessment, StabilityError> {
    require_artifacts(&[
        (
            "exact/realized tube inclusion proof",
            exact_and_realized_in_tube_proof,
        ),
        ("uniform state-error proof", state_error_proof),
        (
            "robustness-radius lower-bound proof",
            radius_lower_bound_proof,
        ),
    ])?;
    if state_error_upper_bound < robustness_radius_lower_bound {
        Ok(BoundaryPreservationAssessment::Preserved {
            state_error_upper_bound,
            robustness_radius_lower_bound,
        })
    } else {
        Ok(BoundaryPreservationAssessment::Open {
            state_error_upper_bound,
            robustness_radius_lower_bound,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopOneTieRule {
    LowestIndex,
    HighestIndex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactTopOneRadiusCertificate {
    pub state_fingerprint: Digest,
    pub tie_rule: TopOneTieRule,
    pub winner: usize,
    pub closest_competitor: usize,
    pub margin: Rational,
    pub linfinity_radius: Rational,
}

/// Proposition 7.40 for an exact rational logit vector with a unique winner.
pub fn exact_top_one_radius(
    logits: &[SignedRational],
    tie_rule: TopOneTieRule,
) -> Result<ExactTopOneRadiusCertificate, StabilityError> {
    if logits.is_empty() {
        return Err(StabilityError::EmptyTopOneState);
    }
    if logits.len() < 2 {
        return Err(StabilityError::TopOneNeedsCompetitor);
    }
    let maximum = logits
        .iter()
        .copied()
        .max()
        .ok_or(StabilityError::EmptyTopOneState)?;
    let winners = logits
        .iter()
        .enumerate()
        .filter_map(|(index, value)| (*value == maximum).then_some(index))
        .collect::<Vec<_>>();
    if winners.len() != 1 {
        return Err(StabilityError::NonUniqueTopOneWinner);
    }
    let winner = winners[0];
    let (closest_competitor, competitor_value) = logits
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, _)| *index != winner)
        .max_by(|(left_index, left), (right_index, right)| {
            left.cmp(right).then_with(|| match tie_rule {
                TopOneTieRule::LowestIndex => right_index.cmp(left_index),
                TopOneTieRule::HighestIndex => left_index.cmp(right_index),
            })
        })
        .ok_or(StabilityError::TopOneNeedsCompetitor)?;
    let margin = maximum
        .checked_sub(competitor_value)
        .map_err(|_| StabilityError::ArithmeticOverflow)?
        .magnitude();
    if margin.is_zero() {
        return Err(StabilityError::ZeroMargin);
    }
    let linfinity_radius = margin
        .checked_div(Rational::from_integer(2))
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    let mut canonical = CanonicalBytes::new("ritl.exact-top-one-state.v1");
    canonical.field_u64("count", usize_to_u64(logits.len()));
    canonical.field_str(
        "tie_rule",
        match tie_rule {
            TopOneTieRule::LowestIndex => "lowest-index",
            TopOneTieRule::HighestIndex => "highest-index",
        },
    );
    for (index, value) in logits.iter().enumerate() {
        canonical.field_bool(&format!("logit_{index}_negative"), value.is_negative());
        canonical.field_bytes(
            &format!("logit_{index}_numerator"),
            &value.magnitude().numerator().to_be_bytes(),
        );
        canonical.field_bytes(
            &format!("logit_{index}_denominator"),
            &value.magnitude().denominator().to_be_bytes(),
        );
    }
    Ok(ExactTopOneRadiusCertificate {
        state_fingerprint: canonical.finish(),
        tie_rule,
        winner,
        closest_competitor,
        margin,
        linfinity_radius,
    })
}

/// Equation 7.107 from a certified uniform margin lower bound.
pub fn assess_uniform_top_one_preservation(
    uniform_logit_error: Rational,
    uniform_margin_lower_bound: Rational,
    logit_error_proof: Digest,
    margin_proof: Digest,
) -> Result<BoundaryPreservationAssessment, StabilityError> {
    require_artifacts(&[
        ("uniform logit-error proof", logit_error_proof),
        ("uniform top-one margin proof", margin_proof),
    ])?;
    if uniform_margin_lower_bound.is_zero() {
        return Err(StabilityError::ZeroMargin);
    }
    let radius = uniform_margin_lower_bound
        .checked_div(Rational::from_integer(2))
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    if uniform_logit_error < radius {
        Ok(BoundaryPreservationAssessment::Preserved {
            state_error_upper_bound: uniform_logit_error,
            robustness_radius_lower_bound: radius,
        })
    } else {
        Ok(BoundaryPreservationAssessment::Open {
            state_error_upper_bound: uniform_logit_error,
            robustness_radius_lower_bound: radius,
        })
    }
}

fn validate_common_observation_inputs(
    representation: &RepresentationEnvelopeCertificate,
    condition: &AbsoluteConditionModulusCertificate,
    observer: &ObserverLipschitzCertificate,
    observer_realization: &ObserverRealizationDefectCertificate,
    reachability: &ObservationReachabilityEvidence,
) -> Result<(), StabilityError> {
    validate_representation(representation)?;
    validate_condition(condition)?;
    validate_observer(observer)?;
    validate_observer_realization(observer_realization)?;
    validate_reachability(reachability)?;
    if representation.input_domain != reachability.input_domain {
        return Err(StabilityError::IncompatibleDomain("input domain D"));
    }
    if representation.decoded_domain != reachability.decoded_domain {
        return Err(StabilityError::IncompatibleDomain("decoded image q(D)"));
    }
    if condition.region != reachability.witness_region {
        return Err(StabilityError::IncompatibleDomain("condition region R"));
    }
    if observer.output_tube != reachability.output_tube {
        return Err(StabilityError::IncompatibleDomain("observer output tube T"));
    }
    if representation.input_norm != condition.input_norm {
        return Err(StabilityError::IncompatibleNorm(
            "representation/input norm X",
        ));
    }
    if condition.output_norm != observer.state_norm {
        return Err(StabilityError::IncompatibleNorm(
            "problem/observer state norm Z",
        ));
    }
    if observer.reference_observer != observer_realization.reference_observer {
        return Err(StabilityError::IncompatibleAlgorithm);
    }
    if observer.observation_metric != observer_realization.observation_metric {
        return Err(StabilityError::IncompatibleNorm("observation metric Y"));
    }
    Ok(())
}

fn compose_observation_bound(
    representation_contribution: Rational,
    algorithm_contribution: Rational,
    observer: &ObserverLipschitzCertificate,
    observer_realization: &ObserverRealizationDefectCertificate,
    reachability: &ObservationReachabilityEvidence,
) -> Result<ObservationBoundCertificate, StabilityError> {
    let state_error = representation_contribution
        .checked_add(algorithm_contribution)
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    let observed_state_error = observer
        .upper_bound
        .checked_mul(state_error)
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    let upper_bound = observer_realization
        .upper_bound
        .checked_add(observed_state_error)
        .map_err(|_| StabilityError::ArithmeticOverflow)?;
    Ok(ObservationBoundCertificate {
        representation_contribution,
        algorithm_contribution,
        observer_realization_contribution: observer_realization.upper_bound,
        upper_bound,
        input_domain: reachability.input_domain,
        output_tube: reachability.output_tube,
    })
}

fn validate_condition(value: &AbsoluteConditionModulusCertificate) -> Result<(), StabilityError> {
    require_artifacts(&[
        ("exact problem", value.exact_problem),
        ("condition region", value.region),
        ("condition input norm", value.input_norm),
        ("condition output norm", value.output_norm),
        ("condition-modulus proof", value.proof_artifact),
    ])
}

fn validate_forward(value: &UniformForwardDefectCertificate) -> Result<(), StabilityError> {
    require_artifacts(&[
        ("forward algorithm", value.algorithm),
        ("forward exact problem", value.exact_problem),
        ("forward domain", value.domain),
        ("forward output norm", value.output_norm),
        ("forward-defect proof", value.proof_artifact),
    ])
}

fn validate_backward(value: &UniformBackwardErrorCertificate) -> Result<(), StabilityError> {
    require_artifacts(&[
        ("backward algorithm", value.algorithm),
        ("backward exact problem", value.exact_problem),
        ("backward domain", value.domain),
        ("backward witness region", value.witness_region),
        ("backward input norm", value.input_norm),
        ("backward-error proof", value.proof_artifact),
    ])
}

fn validate_representation(
    value: &RepresentationEnvelopeCertificate,
) -> Result<(), StabilityError> {
    require_artifacts(&[
        ("codec", value.codec),
        ("representation input domain", value.input_domain),
        ("decoded domain", value.decoded_domain),
        ("representation input norm", value.input_norm),
        ("representation-envelope proof", value.proof_artifact),
    ])
}

fn validate_observer(value: &ObserverLipschitzCertificate) -> Result<(), StabilityError> {
    require_artifacts(&[
        ("reference observer", value.reference_observer),
        ("observer output tube", value.output_tube),
        ("observer state norm", value.state_norm),
        ("observation metric", value.observation_metric),
        ("observer Lipschitz proof", value.proof_artifact),
    ])
}

fn validate_observer_realization(
    value: &ObserverRealizationDefectCertificate,
) -> Result<(), StabilityError> {
    require_artifacts(&[
        ("realized observer", value.realized_observer),
        ("realization reference observer", value.reference_observer),
        (
            "realized observer state domain",
            value.realized_state_domain,
        ),
        ("realized observation metric", value.observation_metric),
        ("observer-realization proof", value.proof_artifact),
    ])
}

fn validate_reachability(value: &ObservationReachabilityEvidence) -> Result<(), StabilityError> {
    require_artifacts(&[
        ("input domain D", value.input_domain),
        ("decoded domain q(D)", value.decoded_domain),
        ("witness region R", value.witness_region),
        ("output tube T", value.output_tube),
        ("exact input image F(D)", value.exact_input_image),
        ("exact decoded image F(q(D))", value.exact_decoded_image),
        (
            "algorithm decoded image A(q(D))",
            value.algorithm_decoded_image,
        ),
        (
            "decoded image identity proof",
            value.decoded_image_identity_proof,
        ),
        (
            "exact input image identity proof",
            value.exact_input_image_identity_proof,
        ),
        (
            "exact decoded image identity proof",
            value.exact_decoded_image_identity_proof,
        ),
        (
            "algorithm decoded image identity proof",
            value.algorithm_decoded_image_identity_proof,
        ),
        ("D subset R proof", value.input_in_witness_region_proof),
        ("q(D) subset R proof", value.decoded_in_witness_region_proof),
        ("F(D) subset T proof", value.exact_input_in_tube_proof),
        ("F(q(D)) subset T proof", value.exact_decoded_in_tube_proof),
        (
            "A(q(D)) subset T proof",
            value.algorithm_decoded_in_tube_proof,
        ),
    ])
}

fn require_artifacts(values: &[(&'static str, Digest)]) -> Result<(), StabilityError> {
    if let Some((name, _)) = values
        .iter()
        .find(|(_, artifact)| *artifact == Digest::ZERO)
    {
        Err(StabilityError::MissingArtifact(name))
    } else {
        Ok(())
    }
}

fn usize_to_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn h(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    fn r(numerator: u128, denominator: u128) -> Rational {
        Rational::new(numerator, denominator).unwrap()
    }

    fn fixtures() -> (
        RepresentationEnvelopeCertificate,
        AbsoluteConditionModulusCertificate,
        UniformForwardDefectCertificate,
        UniformBackwardErrorCertificate,
        ObserverLipschitzCertificate,
        ObserverRealizationDefectCertificate,
        ObservationReachabilityEvidence,
    ) {
        let problem = h("F");
        let algorithm = h("A");
        let input_domain = h("D");
        let decoded_domain = h("q(D)");
        let region = h("R");
        let tube = h("T");
        let input_norm = h("X-norm");
        let output_norm = h("Z-norm");
        let metric = h("Y-metric");
        let observer = h("Obs");
        let algorithm_image = h("A(q(D))");
        (
            RepresentationEnvelopeCertificate {
                codec: h("q"),
                input_domain,
                decoded_domain,
                input_norm,
                upper_bound: r(1, 10),
                proof_artifact: h("eta-q-proof"),
            },
            AbsoluteConditionModulusCertificate {
                exact_problem: problem,
                region,
                input_norm,
                output_norm,
                upper_bound: Rational::from_integer(3),
                proof_artifact: h("condition-proof"),
            },
            UniformForwardDefectCertificate {
                algorithm,
                exact_problem: problem,
                domain: decoded_domain,
                output_norm,
                upper_bound: r(1, 20),
                proof_artifact: h("forward-proof"),
            },
            UniformBackwardErrorCertificate {
                algorithm,
                exact_problem: problem,
                domain: decoded_domain,
                witness_region: region,
                input_norm,
                radius: ExtendedNonnegative::Finite(r(1, 30)),
                proof_artifact: h("backward-proof"),
            },
            ObserverLipschitzCertificate {
                reference_observer: observer,
                output_tube: tube,
                state_norm: output_norm,
                observation_metric: metric,
                upper_bound: Rational::from_integer(2),
                proof_artifact: h("observer-lipschitz-proof"),
            },
            ObserverRealizationDefectCertificate {
                realized_observer: h("realized-observer"),
                reference_observer: observer,
                realized_state_domain: algorithm_image,
                observation_metric: metric,
                upper_bound: r(1, 100),
                proof_artifact: h("observer-realization-proof"),
            },
            ObservationReachabilityEvidence {
                input_domain,
                decoded_domain,
                witness_region: region,
                output_tube: tube,
                exact_input_image: h("F(D)"),
                exact_decoded_image: h("F(q(D))"),
                algorithm_decoded_image: algorithm_image,
                decoded_image_identity_proof: h("decoded-image-proof"),
                exact_input_image_identity_proof: h("exact-input-image-proof"),
                exact_decoded_image_identity_proof: h("exact-decoded-image-proof"),
                algorithm_decoded_image_identity_proof: h("algorithm-image-proof"),
                input_in_witness_region_proof: h("D-in-R-proof"),
                decoded_in_witness_region_proof: h("qD-in-R-proof"),
                exact_input_in_tube_proof: h("FD-in-T-proof"),
                exact_decoded_in_tube_proof: h("FqD-in-T-proof"),
                algorithm_decoded_in_tube_proof: h("AqD-in-T-proof"),
            },
        )
    }

    #[test]
    fn finite_condition_modulus_keeps_problem_and_algorithm_separate() {
        let result = exact_finite_condition_modulus(
            h("F"),
            h("R"),
            h("X"),
            h("Z"),
            &[
                FiniteConditionSample {
                    first_input: h("u0"),
                    second_input: h("u1"),
                    input_distance: Rational::from_integer(2),
                    output_distance: Rational::from_integer(6),
                },
                FiniteConditionSample {
                    first_input: h("u1"),
                    second_input: h("u2"),
                    input_distance: Rational::from_integer(4),
                    output_distance: Rational::from_integer(8),
                },
            ],
            h("finite-enumeration"),
        )
        .unwrap();
        assert_eq!(result.certificate.upper_bound, Rational::from_integer(3));
        assert_eq!(result.maximizing_pairs, vec![0]);
    }

    #[test]
    fn backward_stability_is_amplified_by_conditioning_as_in_example_7_34() {
        let (_, mut condition, _, mut backward, _, _, _) = fixtures();
        condition.upper_bound = Rational::from_integer(100);
        backward.radius = ExtendedNonnegative::Finite(r(1, 10));
        let result = condition_backward_error(&condition, &backward).unwrap();
        assert_eq!(result.backward_radius, r(1, 10));
        assert_eq!(
            result.forward_defect_upper_bound,
            Rational::from_integer(10)
        );
    }

    #[test]
    fn infinite_backward_radius_cannot_enter_theorem_7_33() {
        let (_, condition, _, mut backward, _, _, _) = fixtures();
        backward.radius = ExtendedNonnegative::Infinite;
        assert_eq!(
            condition_backward_error(&condition, &backward).unwrap_err(),
            StabilityError::InfiniteBackwardRadius
        );
    }

    #[test]
    fn forward_and_backward_observation_forms_keep_distinct_terms() {
        let (representation, condition, forward, backward, observer, realization, reachability) =
            fixtures();
        let forward_result = certify_forward_observation_bound(
            &representation,
            &condition,
            &forward,
            &observer,
            &realization,
            &reachability,
        )
        .unwrap();
        assert_eq!(forward_result.representation_contribution, r(3, 10));
        assert_eq!(forward_result.algorithm_contribution, r(1, 20));
        assert_eq!(forward_result.upper_bound, r(71, 100));

        let backward_result = certify_backward_observation_bound(
            &representation,
            &condition,
            &backward,
            &observer,
            &realization,
            &reachability,
        )
        .unwrap();
        assert_eq!(backward_result.representation_contribution, r(2, 5));
        assert_eq!(backward_result.algorithm_contribution, Rational::ZERO);
        assert_eq!(backward_result.upper_bound, r(81, 100));
    }

    #[test]
    fn incompatible_reachable_tube_is_rejected() {
        let (representation, condition, forward, _, observer, realization, mut reachability) =
            fixtures();
        reachability.output_tube = h("another tube");
        assert!(matches!(
            certify_forward_observation_bound(
                &representation,
                &condition,
                &forward,
                &observer,
                &realization,
                &reachability
            ),
            Err(StabilityError::IncompatibleDomain("observer output tube T"))
        ));
    }

    #[test]
    fn every_reachable_image_needs_an_identity_proof() {
        let (representation, condition, forward, _, observer, realization, mut reachability) =
            fixtures();
        reachability.algorithm_decoded_image_identity_proof = Digest::ZERO;
        assert!(matches!(
            certify_forward_observation_bound(
                &representation,
                &condition,
                &forward,
                &observer,
                &realization,
                &reachability
            ),
            Err(StabilityError::MissingArtifact(
                "algorithm decoded image identity proof"
            ))
        ));
    }

    #[test]
    fn componentwise_example_7_37_beats_the_tensor_norm_shortcut() {
        let componentwise = componentwise_linear_error_bound(
            2,
            2,
            &[Rational::from_integer(1); 4],
            &[r(1, 15), r(4, 15)],
        )
        .unwrap();
        assert_eq!(componentwise, vec![r(1, 3), r(1, 3)]);
        let observed = componentwise[0].checked_add(r(1, 30)).unwrap();
        assert_eq!(observed, r(11, 30));
        let coarse = Rational::from_integer(2)
            .checked_mul(r(4, 15))
            .and_then(|value| value.checked_add(r(1, 30)))
            .unwrap();
        assert_eq!(coarse, r(17, 30));
        assert!(observed < coarse);
    }

    #[test]
    fn exact_top_one_radius_is_half_the_unique_margin() {
        let certificate = exact_top_one_radius(
            &[
                SignedRational::from_integer(3),
                SignedRational::from_integer(1),
                SignedRational::from_integer(2),
            ],
            TopOneTieRule::LowestIndex,
        )
        .unwrap();
        assert_eq!(certificate.winner, 0);
        assert_eq!(certificate.closest_competitor, 2);
        assert_eq!(certificate.margin, Rational::from_integer(1));
        assert_eq!(certificate.linfinity_radius, r(1, 2));
        assert_ne!(certificate.state_fingerprint, Digest::ZERO);
    }

    #[test]
    fn top_one_preservation_requires_a_strict_margin_inequality() {
        let preserved = assess_uniform_top_one_preservation(
            r(49, 100),
            Rational::from_integer(1),
            h("error-proof"),
            h("margin-proof"),
        )
        .unwrap();
        assert!(matches!(
            preserved,
            BoundaryPreservationAssessment::Preserved { .. }
        ));
        let equality = assess_uniform_top_one_preservation(
            r(1, 2),
            Rational::from_integer(1),
            h("error-proof"),
            h("margin-proof"),
        )
        .unwrap();
        assert!(matches!(
            equality,
            BoundaryPreservationAssessment::Open { .. }
        ));
    }

    #[test]
    fn missing_boundary_proof_does_not_preserve_an_observation() {
        assert!(matches!(
            assess_observation_boundary(
                r(1, 10),
                r(1, 2),
                Digest::ZERO,
                h("state-error"),
                h("radius")
            ),
            Err(StabilityError::MissingArtifact(_))
        ));
    }
}
