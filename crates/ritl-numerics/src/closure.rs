use std::fmt;

use ritl_bounds::Rational;
use ritl_hash::Digest;

use crate::{NumericalCertificateStatus, SignedRational};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chapter7ClosureError {
    MissingArtifact(&'static str),
    EmptyReconstructionSet,
    InvalidDomainInterval,
    ReconstructionLevelOrder(usize),
    ReconstructionLevelOutsideDomain(usize),
    EmptyBenchmark,
    DuplicateBenchmarkPoint(usize),
    UnseenPointInsideBenchmark,
    ZeroPolynomialDenominator,
    BenchmarkLengthMismatch,
    ArithmeticOverflow,
}

impl fmt::Display for Chapter7ClosureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArtifact(name) => {
                write!(f, "Chapter 7 closure record is missing `{name}`")
            }
            Self::EmptyReconstructionSet => {
                f.write_str("nearest-level codec needs at least one reconstruction level")
            }
            Self::InvalidDomainInterval => {
                f.write_str("codec domain lower endpoint exceeds its upper endpoint")
            }
            Self::ReconstructionLevelOrder(index) => write!(
                f,
                "reconstruction levels are not strictly increasing at index {index}"
            ),
            Self::ReconstructionLevelOutsideDomain(index) => write!(
                f,
                "reconstruction level {index} lies outside the admitted interval"
            ),
            Self::EmptyBenchmark => f.write_str("finite benchmark needs at least one case"),
            Self::DuplicateBenchmarkPoint(index) => {
                write!(f, "finite benchmark repeats point {index}")
            }
            Self::UnseenPointInsideBenchmark => {
                f.write_str("counterexample point is already part of the benchmark")
            }
            Self::ZeroPolynomialDenominator => f.write_str(
                "factorized benchmark counterexample has a zero normalization denominator",
            ),
            Self::BenchmarkLengthMismatch => {
                f.write_str("benchmark cases and submitted absolute errors have different lengths")
            }
            Self::ArithmeticOverflow => f.write_str("exact Chapter 7 closure arithmetic overflow"),
        }
    }
}

impl std::error::Error for Chapter7ClosureError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NearestLevelUniformErrorCertificate {
    pub left_tail: Rational,
    pub right_tail: Rational,
    pub largest_half_gap: Rational,
    pub uniform_error: Rational,
    pub deterministic_tie_rule: Digest,
}

/// Exact uniform radius for a nearest-level codec whose strictly increasing
/// reconstruction levels lie inside the declared scalar interval.
pub fn nearest_level_uniform_error(
    domain_lower: SignedRational,
    domain_upper: SignedRational,
    levels: &[SignedRational],
    deterministic_tie_rule: Digest,
) -> Result<NearestLevelUniformErrorCertificate, Chapter7ClosureError> {
    require_artifact("nearest-level tie rule", deterministic_tie_rule)?;
    if domain_lower > domain_upper {
        return Err(Chapter7ClosureError::InvalidDomainInterval);
    }
    if levels.is_empty() {
        return Err(Chapter7ClosureError::EmptyReconstructionSet);
    }
    for (index, level) in levels.iter().enumerate() {
        if *level < domain_lower || *level > domain_upper {
            return Err(Chapter7ClosureError::ReconstructionLevelOutsideDomain(
                index,
            ));
        }
        if index > 0 && levels[index - 1] >= *level {
            return Err(Chapter7ClosureError::ReconstructionLevelOrder(index));
        }
    }
    let left_tail = absolute_signed_difference(levels[0], domain_lower)?;
    let right_tail = absolute_signed_difference(domain_upper, levels[levels.len() - 1])?;
    let two = Rational::from_integer(2);
    let mut largest_half_gap = Rational::ZERO;
    for adjacent in levels.windows(2) {
        let half_gap = absolute_signed_difference(adjacent[1], adjacent[0])?
            .checked_div(two)
            .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)?;
        largest_half_gap = largest_half_gap.max(half_gap);
    }
    let uniform_error = left_tail.max(right_tail).max(largest_half_gap);
    Ok(NearestLevelUniformErrorCertificate {
        left_tail,
        right_tail,
        largest_half_gap,
        uniform_error,
        deterministic_tie_rule,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactorizedPolynomialCounterexample {
    pub benchmark_points: Vec<SignedRational>,
    pub scale: SignedRational,
    pub target_at_unseen_point: SignedRational,
    pub unseen_point: SignedRational,
}

/// Exercise 7.2 construction:
/// `p(x) = target * product_s(x-s) / product_s(x0-s)`.
pub fn factorized_benchmark_counterexample(
    benchmark_points: &[SignedRational],
    unseen_point: SignedRational,
    target: SignedRational,
) -> Result<FactorizedPolynomialCounterexample, Chapter7ClosureError> {
    if benchmark_points.is_empty() {
        return Err(Chapter7ClosureError::EmptyBenchmark);
    }
    for index in 0..benchmark_points.len() {
        if benchmark_points[..index].contains(&benchmark_points[index]) {
            return Err(Chapter7ClosureError::DuplicateBenchmarkPoint(index));
        }
    }
    if benchmark_points.contains(&unseen_point) {
        return Err(Chapter7ClosureError::UnseenPointInsideBenchmark);
    }
    let denominator =
        benchmark_points
            .iter()
            .try_fold(SignedRational::from_integer(1), |product, point| {
                let factor = unseen_point
                    .checked_sub(*point)
                    .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)?;
                product
                    .checked_mul(factor)
                    .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)
            })?;
    if denominator.is_zero() {
        return Err(Chapter7ClosureError::ZeroPolynomialDenominator);
    }
    let scale = checked_signed_div(target, denominator)?;
    Ok(FactorizedPolynomialCounterexample {
        benchmark_points: benchmark_points.to_vec(),
        scale,
        target_at_unseen_point: target,
        unseen_point,
    })
}

impl FactorizedPolynomialCounterexample {
    pub fn evaluate(&self, value: SignedRational) -> Result<SignedRational, Chapter7ClosureError> {
        self.benchmark_points
            .iter()
            .try_fold(self.scale, |product, point| {
                let factor = value
                    .checked_sub(*point)
                    .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)?;
                product
                    .checked_mul(factor)
                    .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiniteBenchmarkAudit {
    pub empirical_mean_absolute_error: Rational,
    pub empirical_maximum_absolute_error: Rational,
    pub uniform_domain_status: NumericalCertificateStatus,
}

/// A finite benchmark is a uniform certificate only when a proof states that
/// its enumeration covers the claimed domain.
pub fn audit_finite_benchmark(
    case_count: usize,
    absolute_errors: &[Rational],
    finite_enumeration_proof: Digest,
    claimed_uniform_domain: Digest,
    uniform_domain_coverage_proof: Option<Digest>,
) -> Result<FiniteBenchmarkAudit, Chapter7ClosureError> {
    require_artifact(
        "finite benchmark enumeration proof",
        finite_enumeration_proof,
    )?;
    require_artifact("claimed uniform domain", claimed_uniform_domain)?;
    if case_count == 0 {
        return Err(Chapter7ClosureError::EmptyBenchmark);
    }
    if absolute_errors.len() != case_count {
        return Err(Chapter7ClosureError::BenchmarkLengthMismatch);
    }
    let sum = absolute_errors
        .iter()
        .try_fold(Rational::ZERO, |sum, error| {
            sum.checked_add(*error)
                .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)
        })?;
    let case_count =
        u128::try_from(case_count).map_err(|_| Chapter7ClosureError::ArithmeticOverflow)?;
    let empirical_mean_absolute_error = sum
        .checked_div(Rational::from_integer(case_count))
        .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)?;
    let empirical_maximum_absolute_error = absolute_errors
        .iter()
        .copied()
        .max()
        .unwrap_or(Rational::ZERO);
    let uniform_domain_status =
        if uniform_domain_coverage_proof.is_some_and(|proof| proof != Digest::ZERO) {
            NumericalCertificateStatus::Certified
        } else {
            NumericalCertificateStatus::Open
        };
    Ok(FiniteBenchmarkAudit {
        empirical_mean_absolute_error,
        empirical_maximum_absolute_error,
        uniform_domain_status,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmittedErrorEvidence {
    Missing,
    Exact {
        value: Rational,
        proof_artifact: Digest,
    },
    UpperBound {
        value: Rational,
        proof_artifact: Digest,
    },
}

/// Exercise 7.4 submission classification, independently restating the three
/// states of Definition 7.9 for one scalar observation error.
#[must_use]
pub fn classify_chapter7_submission(
    evidence: SubmittedErrorEvidence,
    tolerance: Rational,
    resource_rebuild_complete: bool,
) -> NumericalCertificateStatus {
    if !resource_rebuild_complete {
        return NumericalCertificateStatus::Open;
    }
    match evidence {
        SubmittedErrorEvidence::Missing => NumericalCertificateStatus::Open,
        SubmittedErrorEvidence::Exact {
            value,
            proof_artifact,
        } => {
            if proof_artifact == Digest::ZERO {
                NumericalCertificateStatus::Open
            } else if value <= tolerance {
                NumericalCertificateStatus::Certified
            } else {
                NumericalCertificateStatus::Rejected
            }
        }
        SubmittedErrorEvidence::UpperBound {
            value,
            proof_artifact,
        } => {
            if proof_artifact != Digest::ZERO && value <= tolerance {
                NumericalCertificateStatus::Certified
            } else {
                NumericalCertificateStatus::Open
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExerciseCoverageKind {
    ExactExecutable,
    StructuralAudit,
    CrossMilestoneDossier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chapter7ExerciseCoverage {
    pub exercise: u8,
    pub subject: &'static str,
    pub coverage: ExerciseCoverageKind,
    pub evidence_test: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter7ClosureAudit {
    pub manuscript_revision: &'static str,
    pub completed_milestones: Vec<&'static str>,
    pub exercises: Vec<Chapter7ExerciseCoverage>,
    pub all_eleven_exercises_covered: bool,
    pub numerical_api_ready_to_freeze: bool,
    pub external_open_boundaries: Vec<&'static str>,
}

/// Non-normative implementation audit. It records executable coverage and the
/// remaining external boundaries without turning test coverage into a proof.
#[must_use]
pub fn audit_chapter7_closure() -> Chapter7ClosureAudit {
    let exercises = vec![
        Chapter7ExerciseCoverage {
            exercise: 1,
            subject: "equal width, unequal codec error",
            coverage: ExerciseCoverageKind::ExactExecutable,
            evidence_test: "exercise_7_1_equal_width_does_not_fix_error",
        },
        Chapter7ExerciseCoverage {
            exercise: 2,
            subject: "finite benchmark versus uniform domain",
            coverage: ExerciseCoverageKind::ExactExecutable,
            evidence_test: "exercise_7_2_finite_benchmark_does_not_cover_unseen_point",
        },
        Chapter7ExerciseCoverage {
            exercise: 3,
            subject: "packed codes versus physical footprint",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_3_int4_candidates_have_unequal_footprints",
        },
        Chapter7ExerciseCoverage {
            exercise: 4,
            subject: "complete dossier and three statuses",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_4_exact_error_and_submission_statuses",
        },
        Chapter7ExerciseCoverage {
            exercise: 5,
            subject: "relative-error domain audit",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_5_binary_geometry_and_exception_branches",
        },
        Chapter7ExerciseCoverage {
            exercise: 6,
            subject: "sequential and balanced reductions",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_6_reduction_coefficients",
        },
        Chapter7ExerciseCoverage {
            exercise: 7,
            subject: "FMA and mixed precision",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_7_mixed_precision_dossier",
        },
        Chapter7ExerciseCoverage {
            exercise: 8,
            subject: "affine and block quantization",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_8_quantized_footprints",
        },
        Chapter7ExerciseCoverage {
            exercise: 9,
            subject: "conditioning and decision boundary",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_9_continuous_and_top_one_observations",
        },
        Chapter7ExerciseCoverage {
            exercise: 10,
            subject: "exact sparsity and pruning",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_10_pruning_bound_and_status",
        },
        Chapter7ExerciseCoverage {
            exercise: 11,
            subject: "finite-precision online attention",
            coverage: ExerciseCoverageKind::CrossMilestoneDossier,
            evidence_test: "exercise_7_11_online_attention_dossier",
        },
    ];
    let all_eleven_exercises_covered = exercises.len() == 11
        && exercises
            .iter()
            .enumerate()
            .all(|(index, item)| usize::from(item.exercise) == index + 1);
    Chapter7ClosureAudit {
        manuscript_revision: "2.6",
        completed_milestones: vec!["7A", "7B", "7C", "7D", "7E", "7F", "7G"],
        exercises,
        all_eleven_exercises_covered,
        numerical_api_ready_to_freeze: all_eleven_exercises_covered,
        external_open_boundaries: vec![
            "general real-domain suprema still enter through proof artifacts",
            "machine-relative legality and performance require Chapter 5 binding",
            "stateful and dynamic candidates belong to Chapter 8 and later",
        ],
    }
}

fn absolute_signed_difference(
    left: SignedRational,
    right: SignedRational,
) -> Result<Rational, Chapter7ClosureError> {
    left.checked_sub(right)
        .map(SignedRational::magnitude)
        .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)
}

fn checked_signed_div(
    numerator: SignedRational,
    denominator: SignedRational,
) -> Result<SignedRational, Chapter7ClosureError> {
    if denominator.is_zero() {
        return Err(Chapter7ClosureError::ZeroPolynomialDenominator);
    }
    let magnitude = numerator
        .magnitude()
        .checked_div(denominator.magnitude())
        .map_err(|_| Chapter7ClosureError::ArithmeticOverflow)?;
    Ok(if numerator.is_negative() ^ denominator.is_negative() {
        SignedRational::negative(magnitude)
    } else {
        SignedRational::positive(magnitude)
    })
}

fn require_artifact(name: &'static str, artifact: Digest) -> Result<(), Chapter7ClosureError> {
    if artifact == Digest::ZERO {
        Err(Chapter7ClosureError::MissingArtifact(name))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    use crate::{
        accumulated_perturbation_coefficient, assess_uniform_top_one_preservation,
        certify_exact_attention_perturbation, certify_mixed_precision_dot_product,
        certify_online_attention_algorithm_defect, certify_online_attention_observation_bound,
        exact_best_k_term_error, propagate_online_state_error, softmax_lipschitz_certificate,
        structure_of_arrays_footprint, BoundaryPreservationAssessment, DeterministicTopKPolicy,
        DivisionByZeroPolicy, ExceptionalPolicies, FewerNonzerosPolicy, FiniteBinarySystem,
        InvalidOperationPolicy, MixedPrecisionDomainEvidence, NaNPropagationPolicy, NearestTieRule,
        NumericalOutcome, OnlineBlockStabilityCertificate, OnlineNormalizationEvidence,
        OverflowPolicy, SelectedIndexOrder, SignedZeroPolicy, StructureOfArraysFootprintRequest,
        SubnormalPolicy, SupportCountBasis, TopKTieRule,
    };

    fn h(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    fn r(numerator: u128, denominator: u128) -> Rational {
        Rational::new(numerator, denominator).unwrap()
    }

    fn gradual_policies() -> ExceptionalPolicies {
        ExceptionalPolicies {
            subnormal_inputs: SubnormalPolicy::GradualUnderflow,
            subnormal_results: SubnormalPolicy::GradualUnderflow,
            overflow: OverflowPolicy::SignedInfinity,
            division_by_zero: DivisionByZeroPolicy::SignedInfinity,
            invalid_operation: InvalidOperationPolicy::NaN,
            nan_propagation: NaNPropagationPolicy::CanonicalNaN,
            signed_zero: SignedZeroPolicy::Preserve,
            exceptional_flags_observable: false,
        }
    }

    #[test]
    fn exercise_7_1_equal_width_does_not_fix_error() {
        let tie = h("fixed tie rule");
        let codec_a = nearest_level_uniform_error(
            SignedRational::from_integer(-1),
            SignedRational::from_integer(1),
            &[
                SignedRational::from_integer(-1),
                SignedRational::negative(r(1, 3)),
                SignedRational::positive(r(1, 3)),
                SignedRational::from_integer(1),
            ],
            tie,
        )
        .unwrap();
        let codec_b = nearest_level_uniform_error(
            SignedRational::from_integer(-1),
            SignedRational::from_integer(1),
            &[
                SignedRational::from_integer(-1),
                SignedRational::negative(r(9, 10)),
                SignedRational::positive(r(9, 10)),
                SignedRational::from_integer(1),
            ],
            tie,
        )
        .unwrap();
        assert_eq!(codec_a.uniform_error, r(1, 3));
        assert_eq!(codec_b.uniform_error, r(9, 10));
        let bound_a = Rational::from_integer(4)
            .checked_mul(codec_a.uniform_error)
            .unwrap();
        let bound_b = Rational::from_integer(4)
            .checked_mul(codec_b.uniform_error)
            .unwrap();
        assert!(bound_a <= r(3, 2));
        assert!(bound_b > r(3, 2));
    }

    #[test]
    fn exercise_7_2_finite_benchmark_does_not_cover_unseen_point() {
        let samples = [
            SignedRational::ZERO,
            SignedRational::positive(r(1, 4)),
            SignedRational::positive(r(1, 2)),
            SignedRational::positive(r(3, 4)),
            SignedRational::from_integer(1),
        ];
        let unseen = SignedRational::positive(r(1, 8));
        let polynomial =
            factorized_benchmark_counterexample(&samples, unseen, SignedRational::from_integer(10))
                .unwrap();
        for sample in samples {
            assert_eq!(polynomial.evaluate(sample).unwrap(), SignedRational::ZERO);
        }
        assert_eq!(
            polynomial.evaluate(unseen).unwrap(),
            SignedRational::from_integer(10)
        );
        let audit = audit_finite_benchmark(
            5,
            &[Rational::ZERO; 5],
            h("finite-enumeration"),
            h("continuum-domain"),
            None,
        )
        .unwrap();
        assert_eq!(audit.empirical_mean_absolute_error, Rational::ZERO);
        assert_eq!(audit.empirical_maximum_absolute_error, Rational::ZERO);
        assert_eq!(
            audit.uniform_domain_status,
            NumericalCertificateStatus::Open
        );
    }

    #[test]
    fn exercise_7_3_int4_candidates_have_unequal_footprints() {
        let request = |block_size| StructureOfArraysFootprintRequest {
            element_count: 8192,
            code_bits: 4,
            block_size,
            scale_bytes: 2,
            zero_point_bytes: 1,
            scale_alignment: 1,
            zero_point_alignment: 1,
            buffer_alignment: 256,
        };
        let tensor = structure_of_arrays_footprint(request(8192)).unwrap();
        let blocked = structure_of_arrays_footprint(request(64)).unwrap();
        assert_eq!(tensor.dense_code_bytes, 4096);
        assert_eq!(tensor.metadata_payload_bytes, 3);
        assert_eq!(tensor.total_bytes, 4352);
        assert_eq!(blocked.metadata_record_count, 128);
        assert_eq!(blocked.metadata_payload_bytes, 384);
        assert_eq!(blocked.total_bytes, 4608);
        assert_eq!(tensor.whole_buffer_boundary.event_count, 1);
        assert_eq!(blocked.whole_buffer_boundary.event_count, 1);
    }

    #[test]
    fn exercise_7_4_exact_error_and_submission_statuses() {
        let exact_error = r(9, 40);
        assert_eq!(32_u128 * 4, 128);
        assert_eq!((32_u128 * 2).div_ceil(8), 8);
        assert_eq!(
            classify_chapter7_submission(
                SubmittedErrorEvidence::Exact {
                    value: exact_error,
                    proof_artifact: h("exact-error"),
                },
                r(1, 4),
                true,
            ),
            NumericalCertificateStatus::Certified
        );
        assert_eq!(
            classify_chapter7_submission(
                SubmittedErrorEvidence::Exact {
                    value: exact_error,
                    proof_artifact: h("exact-error"),
                },
                r(1, 5),
                true,
            ),
            NumericalCertificateStatus::Rejected
        );
        assert_eq!(
            classify_chapter7_submission(
                SubmittedErrorEvidence::UpperBound {
                    value: r(1, 3),
                    proof_artifact: h("loose-upper-bound"),
                },
                r(1, 4),
                true,
            ),
            NumericalCertificateStatus::Open
        );
        assert_eq!(
            classify_chapter7_submission(
                SubmittedErrorEvidence::Exact {
                    value: exact_error,
                    proof_artifact: h("exact-error"),
                },
                r(1, 4),
                false,
            ),
            NumericalCertificateStatus::Open
        );
    }

    #[test]
    fn exercise_7_5_binary_geometry_and_exception_branches() {
        let system = FiniteBinarySystem::new(4, -3, 3).unwrap();
        assert_eq!(system.unit_roundoff(), r(1, 16));
        assert_eq!(system.smallest_subnormal(), r(1, 64));
        assert_eq!(system.smallest_normal(), r(1, 8));
        assert_eq!(system.largest_finite(), Rational::from_integer(15));
        assert_eq!(
            system.positive_subnormals(100).unwrap(),
            (1..=7).map(|value| r(value, 64)).collect::<Vec<_>>()
        );
        let alpha = system.smallest_subnormal();
        assert_eq!(
            crate::round_with_policy(
                system,
                SignedRational::positive(r(1, 64)),
                NearestTieRule::ToEven,
                gradual_policies(),
                100,
            )
            .unwrap(),
            NumericalOutcome::Finite(SignedRational::positive(alpha))
        );
        let alpha_squared = alpha.checked_mul(alpha).unwrap();
        assert_eq!(
            system
                .round_to_nearest(
                    SignedRational::positive(alpha_squared),
                    NearestTieRule::ToEven,
                    100,
                )
                .unwrap(),
            SignedRational::ZERO
        );
        assert_eq!(
            crate::round_with_policy(
                system,
                SignedRational::from_integer(30),
                NearestTieRule::ToEven,
                gradual_policies(),
                100,
            )
            .unwrap(),
            NumericalOutcome::PositiveInfinity
        );
        assert_eq!(
            crate::invalid_operation_outcome(InvalidOperationPolicy::NaN),
            NumericalOutcome::NaN
        );
        let mut ftz = gradual_policies();
        ftz.subnormal_results = SubnormalPolicy::FlushToZero;
        assert_eq!(
            crate::round_with_policy(
                system,
                SignedRational::positive(alpha),
                NearestTieRule::ToEven,
                ftz,
                100,
            )
            .unwrap(),
            NumericalOutcome::Finite(SignedRational::ZERO)
        );
        assert!(alpha > alpha.checked_div(Rational::from_integer(2)).unwrap());
    }

    #[test]
    fn exercise_7_6_reduction_coefficients() {
        assert_eq!(
            accumulated_perturbation_coefficient(7, r(1, 16)).unwrap(),
            r(7, 9)
        );
        assert_eq!(
            accumulated_perturbation_coefficient(3, r(1, 16)).unwrap(),
            r(3, 13)
        );
    }

    #[test]
    fn exercise_7_7_mixed_precision_dossier() {
        let tree = crate::ReductionTree::balanced(1024).unwrap();
        let evidence = MixedPrecisionDomainEvidence {
            input_conversions_normal_or_zero: h("inputs"),
            product_results_normal_or_zero: h("products"),
            product_to_accumulator_exact: h("embedding"),
            accumulator_results_normal_or_zero: h("accumulators"),
            output_conversion_normal_or_zero: h("output"),
            absolute_product_sum_identity: h("absolute-products"),
            reference_result_identity: None,
        };
        let certificate = certify_mixed_precision_dot_product(
            r(1, 2048),
            r(1, 2048),
            r(1, 16_777_216),
            r(1, 16_777_216),
            r(1, 16_777_216),
            &tree,
            Rational::from_integer(50),
            None,
            evidence,
        )
        .unwrap();
        assert_eq!(certificate.tree.rounded_height, 10);
        assert!(certificate.absolute_error_upper_bound > r(48, 1000));
        assert!(certificate.absolute_error_upper_bound < r(49, 1000));
    }

    #[test]
    fn exercise_7_8_quantized_footprints() {
        let request = |block_size| StructureOfArraysFootprintRequest {
            element_count: 10_000,
            code_bits: 4,
            block_size,
            scale_bytes: 2,
            zero_point_bytes: 1,
            scale_alignment: 16,
            zero_point_alignment: 16,
            buffer_alignment: 256,
        };
        let tensor = structure_of_arrays_footprint(request(10_000)).unwrap();
        assert_eq!(
            (
                tensor.dense_code_bytes,
                tensor.scale_offset,
                tensor.zero_point_offset,
                tensor.internal_padding_bytes,
                tensor.tail_padding_bytes,
                tensor.total_bytes,
            ),
            (5000, 5008, 5024, 22, 95, 5120)
        );
        let blocked = structure_of_arrays_footprint(request(64)).unwrap();
        assert_eq!(blocked.metadata_record_count, 157);
        assert_eq!(
            (
                blocked.scale_offset,
                blocked.zero_point_offset,
                blocked.internal_padding_bytes,
                blocked.tail_padding_bytes,
                blocked.total_bytes,
            ),
            (5008, 5328, 14, 147, 5632)
        );
        assert_eq!(blocked.three_subranges_boundary.payload_bytes, 5471);
    }

    #[test]
    fn exercise_7_9_continuous_and_top_one_observations() {
        let minimum_input = r(1, 25);
        let scale = Rational::from_integer(100);
        let representation = r(1, 100);
        let backward = r(3, 200);
        let total_input = representation.checked_add(backward).unwrap();
        let state_bound = scale.checked_mul(total_input).unwrap();
        let continuous_bound = Rational::from_integer(2).checked_mul(state_bound).unwrap();
        let minimum_margin = Rational::from_integer(2)
            .checked_mul(scale)
            .and_then(|value| value.checked_mul(minimum_input))
            .unwrap();
        assert_eq!(state_bound, r(5, 2));
        assert_eq!(continuous_bound, Rational::from_integer(5));
        assert_eq!(minimum_margin, Rational::from_integer(8));
        assert_eq!(
            classify_chapter7_submission(
                SubmittedErrorEvidence::UpperBound {
                    value: continuous_bound,
                    proof_artifact: h("continuous-bound"),
                },
                Rational::from_integer(4),
                true,
            ),
            NumericalCertificateStatus::Open
        );
        assert!(matches!(
            assess_uniform_top_one_preservation(
                state_bound,
                minimum_margin,
                h("state-bound"),
                h("margin")
            )
            .unwrap(),
            BoundaryPreservationAssessment::Preserved { .. }
        ));
    }

    #[test]
    fn exercise_7_10_pruning_bound_and_status() {
        let values = [
            SignedRational::from_integer(6),
            SignedRational::from_integer(-4),
            SignedRational::from_integer(2),
            SignedRational::from_integer(-1),
            SignedRational::positive(r(1, 2)),
            SignedRational::negative(r(1, 2)),
        ];
        let best = exact_best_k_term_error(
            &values,
            3,
            Some(2),
            DeterministicTopKPolicy {
                tie_rule: TopKTieRule::LowestIndex,
                non_real_policy: h("reject non-real"),
                fewer_nonzeros: FewerNonzerosPolicy::RetainAvailable,
                selected_index_order: SelectedIndexOrder::IncreasingIndex,
                allocation_and_event_count_basis: SupportCountBasis::Realized,
            },
        )
        .unwrap();
        assert_eq!(best.selected_indices, vec![0, 1, 2]);
        assert_eq!(
            best.exact_error,
            crate::ExactNormError::FinitePower {
                order: 2,
                power: r(3, 2)
            }
        );
        let observation_bound = r(1, 200)
            .checked_add(
                Rational::from_integer(2)
                    .checked_mul(r(1, 100).checked_add(r(3, 5)).unwrap())
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(observation_bound, r(49, 40));
        assert_eq!(
            classify_chapter7_submission(
                SubmittedErrorEvidence::UpperBound {
                    value: observation_bound,
                    proof_artifact: h("pruning-bound"),
                },
                Rational::from_integer(1),
                true,
            ),
            NumericalCertificateStatus::Open
        );
    }

    fn online_block() -> OnlineBlockStabilityCertificate {
        OnlineBlockStabilityCertificate {
            exact_transition: h("Phi"),
            realized_transition: h("Phi-hat"),
            reachable_tube: h("tube"),
            local_error: [r(1, 1000), r(2, 1000), r(4, 1000)],
            sensitivity: [
                [Rational::from_integer(1), Rational::ZERO, Rational::ZERO],
                [
                    Rational::from_integer(1),
                    Rational::from_integer(1),
                    Rational::ZERO,
                ],
                [
                    Rational::from_integer(2),
                    Rational::ZERO,
                    Rational::from_integer(1),
                ],
            ],
            tube_covers_exact_and_realized_proof: h("tube-proof"),
            finite_scores_proof: h("scores"),
            exponential_domain_proof: h("exp-domain"),
            exceptional_policy: h("exceptions"),
            underflow_policy: h("underflow"),
            local_error_proof: h("local-error"),
            sensitivity_proof: h("sensitivity"),
        }
    }

    #[test]
    fn exercise_7_11_online_attention_dossier() {
        let propagation = propagate_online_state_error(
            h("z0"),
            h("z0-hat"),
            h("initial-agreement"),
            &vec![online_block(); 3],
        )
        .unwrap();
        let online = certify_online_attention_algorithm_defect(
            &propagation,
            &OnlineNormalizationEvidence {
                realized_normalizer_lower_bound: r(4, 5),
                maximum_realized_value_norm: Rational::from_integer(2),
                final_normalization_defect: r(1, 200),
                exact_online_invariant_proof: h("invariant"),
                normalizer_lower_bound_proof: h("lambda"),
                realized_value_bound_proof: h("value-bound"),
                final_normalization_defect_proof: h("normalization"),
            },
        )
        .unwrap();
        let softmax = softmax_lipschitz_certificate(4, h("Linf"), h("L1"), h("softmax")).unwrap();
        let exact_attention = certify_exact_attention_perturbation(
            &softmax,
            r(1, 100),
            r(1, 200),
            Rational::from_integer(2),
            h("scores"),
            h("values"),
            h("max-value"),
        )
        .unwrap();
        let observation = certify_online_attention_observation_bound(
            &exact_attention,
            &online,
            Rational::from_integer(3),
            r(1, 500),
            h("observer-L"),
            h("observer-defect"),
        )
        .unwrap();
        assert_eq!(
            propagation.terminal_error,
            [r(3, 1000), r(9, 1000), r(18, 1000)]
        );
        assert_eq!(online.upper_bound, r(1, 20));
        assert_eq!(observation.upper_bound, r(227, 1000));
        assert_eq!(
            classify_chapter7_submission(
                SubmittedErrorEvidence::UpperBound {
                    value: observation.upper_bound,
                    proof_artifact: h("complete-dossier"),
                },
                r(23, 100),
                true,
            ),
            NumericalCertificateStatus::Certified
        );
    }

    #[test]
    fn closure_audit_covers_all_exercises_without_closing_external_theory() {
        let audit = audit_chapter7_closure();
        assert_eq!(audit.manuscript_revision, "2.6");
        assert!(audit.all_eleven_exercises_covered);
        assert!(audit.numerical_api_ready_to_freeze);
        assert_eq!(audit.exercises.len(), 11);
        assert_eq!(audit.external_open_boundaries.len(), 3);
    }
}
