use std::fmt;

use ritl_bounds::Rational;
use ritl_hash::Digest;

use crate::SignedRational;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructuralReconstructionDeclaration {
    pub encoder: Digest,
    pub decoder: Digest,
    pub admitted_domain: Digest,
    pub code_space: Digest,
    pub decoded_space: Digest,
    pub input_norm: Digest,
    pub malformed_code_policy: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconstructionEvidence {
    Lossless {
        decoder_identity_proof: Digest,
    },
    Lossy {
        distortion_upper_bound: Rational,
        distortion_proof: Digest,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructuralReconstructionCertificate {
    pub decoded_distortion_upper_bound: Rational,
    pub lossless_on_admitted_domain: bool,
    pub representation_term_vanishes: bool,
    /// Proposition 7.42: value identity does not preserve the resource record.
    pub resource_rebuild_required: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecializationError {
    MissingArtifact(&'static str),
    ZeroLossyDistortion,
    EmptyVector,
    EmptyFiniteDomain,
    DomainVectorLength { expected: usize, found: usize },
    DuplicateMaskIndex(usize),
    MaskIndexOutOfRange(usize),
    ZeroNormOrder,
    InvalidBestK { k: usize, dimension: usize },
    EmptyAttentionRow,
    InvalidSoftmaxCertificate,
    EmptyOnlineRecurrence,
    IncompleteOnlineDerivation,
    ZeroNormalizerLowerBound,
    ArithmeticOverflow,
}

impl fmt::Display for SpecializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArtifact(name) => write!(f, "specialization certificate is missing `{name}`"),
            Self::ZeroLossyDistortion => f.write_str("a lossy reconstruction branch needs a positive distortion envelope; use the lossless identity branch for zero"),
            Self::EmptyVector => f.write_str("masking and k-term approximation require a nonempty vector"),
            Self::EmptyFiniteDomain => f.write_str("finite losslessness checking requires at least one admitted vector"),
            Self::DomainVectorLength { expected, found } => write!(f, "finite-domain vector has length {found}, expected {expected}"),
            Self::DuplicateMaskIndex(index) => write!(f, "fixed mask repeats coordinate {index}"),
            Self::MaskIndexOutOfRange(index) => write!(f, "fixed mask coordinate {index} is outside the vector"),
            Self::ZeroNormOrder => f.write_str("finite Lp pruning error requires an integer p >= 1"),
            Self::InvalidBestK { k, dimension } => write!(f, "Theorem 7.44 requires 0 <= k < n; found k={k}, n={dimension}"),
            Self::EmptyAttentionRow => f.write_str("softmax attention requires at least one score/value pair"),
            Self::InvalidSoftmaxCertificate => f.write_str("attention perturbation requires the certified Linfinity-to-L1 softmax constant 1"),
            Self::EmptyOnlineRecurrence => f.write_str("online-state propagation requires at least one block"),
            Self::IncompleteOnlineDerivation => f.write_str("online-state propagation has incomplete recurrence evidence"),
            Self::ZeroNormalizerLowerBound => f.write_str("online normalization requires a strict positive lower bound lambda"),
            Self::ArithmeticOverflow => f.write_str("exact specialization-certificate arithmetic overflow"),
        }
    }
}

impl std::error::Error for SpecializationError {}

/// Definition 7.41 and Proposition 7.42.
pub fn certify_structural_reconstruction(
    declaration: &StructuralReconstructionDeclaration,
    evidence: ReconstructionEvidence,
) -> Result<StructuralReconstructionCertificate, SpecializationError> {
    require_artifacts(&[
        ("encoder", declaration.encoder),
        ("decoder", declaration.decoder),
        ("admitted domain", declaration.admitted_domain),
        ("code space", declaration.code_space),
        ("decoded space", declaration.decoded_space),
        ("input norm", declaration.input_norm),
        ("malformed-code policy", declaration.malformed_code_policy),
    ])?;
    match evidence {
        ReconstructionEvidence::Lossless {
            decoder_identity_proof,
        } => {
            require_artifacts(&[("decoder identity proof", decoder_identity_proof)])?;
            Ok(StructuralReconstructionCertificate {
                decoded_distortion_upper_bound: Rational::ZERO,
                lossless_on_admitted_domain: true,
                representation_term_vanishes: true,
                resource_rebuild_required: true,
            })
        }
        ReconstructionEvidence::Lossy {
            distortion_upper_bound,
            distortion_proof,
        } => {
            require_artifacts(&[("distortion proof", distortion_proof)])?;
            if distortion_upper_bound.is_zero() {
                return Err(SpecializationError::ZeroLossyDistortion);
            }
            Ok(StructuralReconstructionCertificate {
                decoded_distortion_upper_bound: distortion_upper_bound,
                lossless_on_admitted_domain: false,
                representation_term_vanishes: false,
                resource_rebuild_required: true,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExactNormError {
    /// Exact statement `||e||_p^p = power`.
    FinitePower {
        order: u32,
        power: Rational,
    },
    Infinity {
        value: Rational,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedMaskPruningError {
    pub retained_indices: Vec<usize>,
    pub omitted_indices: Vec<usize>,
    pub exact_error: ExactNormError,
}

/// Proposition 7.43 for one exact rational vector.
pub fn fixed_mask_pruning_error(
    values: &[SignedRational],
    retained_indices: &[usize],
    finite_order: Option<u32>,
) -> Result<FixedMaskPruningError, SpecializationError> {
    if values.is_empty() {
        return Err(SpecializationError::EmptyVector);
    }
    let retained = validate_mask(values.len(), retained_indices)?;
    let omitted_indices = (0..values.len())
        .filter(|index| !retained[*index])
        .collect::<Vec<_>>();
    let exact_error = match finite_order {
        Some(0) => return Err(SpecializationError::ZeroNormOrder),
        Some(order) => ExactNormError::FinitePower {
            order,
            power: sum_magnitude_powers(values, &omitted_indices, order)?,
        },
        None => ExactNormError::Infinity {
            value: omitted_indices
                .iter()
                .map(|index| values[*index].magnitude())
                .max()
                .unwrap_or(Rational::ZERO),
        },
    };
    Ok(FixedMaskPruningError {
        retained_indices: retained_indices.to_vec(),
        omitted_indices,
        exact_error,
    })
}

/// Exact finite-domain instance of the losslessness criterion in Proposition
/// 7.43: every omitted coordinate must be zero for every admitted vector.
pub fn fixed_mask_is_lossless_on_finite_domain(
    domain: &[Vec<SignedRational>],
    dimension: usize,
    retained_indices: &[usize],
    finite_domain_proof: Digest,
) -> Result<bool, SpecializationError> {
    require_artifacts(&[("finite-domain enumeration proof", finite_domain_proof)])?;
    if dimension == 0 {
        return Err(SpecializationError::EmptyVector);
    }
    if domain.is_empty() {
        return Err(SpecializationError::EmptyFiniteDomain);
    }
    let retained = validate_mask(dimension, retained_indices)?;
    for vector in domain {
        if vector.len() != dimension {
            return Err(SpecializationError::DomainVectorLength {
                expected: dimension,
                found: vector.len(),
            });
        }
    }
    Ok(domain.iter().all(|vector| {
        vector
            .iter()
            .enumerate()
            .all(|(index, value)| retained[index] || value.is_zero())
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopKTieRule {
    LowestIndex,
    HighestIndex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FewerNonzerosPolicy {
    RetainAvailable,
    PadSupportToK,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectedIndexOrder {
    IncreasingIndex,
    DecreasingMagnitude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportCountBasis {
    Realized,
    MaximumK,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeterministicTopKPolicy {
    pub tie_rule: TopKTieRule,
    /// Exact rational inputs contain no NaN; the artifact declares how the
    /// external realization rejects or handles non-real inputs.
    pub non_real_policy: Digest,
    pub fewer_nonzeros: FewerNonzerosPolicy,
    pub selected_index_order: SelectedIndexOrder,
    pub allocation_and_event_count_basis: SupportCountBasis,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BestKTermCertificate {
    pub selected_indices: Vec<usize>,
    pub omitted_indices: Vec<usize>,
    pub exact_error: ExactNormError,
    pub realized_support_count: usize,
    pub accounted_support_count: usize,
}

/// Theorem 7.44 with deterministic ties, support order, and count policy.
pub fn exact_best_k_term_error(
    values: &[SignedRational],
    k: usize,
    finite_order: Option<u32>,
    policy: DeterministicTopKPolicy,
) -> Result<BestKTermCertificate, SpecializationError> {
    require_artifacts(&[("top-k non-real policy", policy.non_real_policy)])?;
    if values.is_empty() {
        return Err(SpecializationError::EmptyVector);
    }
    if k >= values.len() {
        return Err(SpecializationError::InvalidBestK {
            k,
            dimension: values.len(),
        });
    }
    if finite_order == Some(0) {
        return Err(SpecializationError::ZeroNormOrder);
    }
    let mut ranked = (0..values.len()).collect::<Vec<_>>();
    ranked.sort_by(|left, right| {
        values[*right]
            .magnitude()
            .cmp(&values[*left].magnitude())
            .then_with(|| match policy.tie_rule {
                TopKTieRule::LowestIndex => left.cmp(right),
                TopKTieRule::HighestIndex => right.cmp(left),
            })
    });
    let candidate_indices = match policy.fewer_nonzeros {
        FewerNonzerosPolicy::RetainAvailable => ranked
            .iter()
            .copied()
            .filter(|index| !values[*index].is_zero())
            .take(k)
            .collect::<Vec<_>>(),
        FewerNonzerosPolicy::PadSupportToK => ranked.iter().copied().take(k).collect(),
    };
    let mut selected_indices = candidate_indices;
    if policy.selected_index_order == SelectedIndexOrder::IncreasingIndex {
        selected_indices.sort_unstable();
    }
    let selected_set = selected_indices
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let omitted_indices = (0..values.len())
        .filter(|index| !selected_set.contains(index))
        .collect::<Vec<_>>();
    let exact_error = match finite_order {
        Some(order) => ExactNormError::FinitePower {
            order,
            power: sum_magnitude_powers(values, &omitted_indices, order)?,
        },
        None => ExactNormError::Infinity {
            value: omitted_indices
                .iter()
                .map(|index| values[*index].magnitude())
                .max()
                .unwrap_or(Rational::ZERO),
        },
    };
    let realized_support_count = selected_indices.len();
    let accounted_support_count = match policy.allocation_and_event_count_basis {
        SupportCountBasis::Realized => realized_support_count,
        SupportCountBasis::MaximumK => k,
    };
    Ok(BestKTermCertificate {
        selected_indices,
        omitted_indices,
        exact_error,
        realized_support_count,
        accounted_support_count,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoftmaxLipschitzCertificate {
    pub row_length: usize,
    pub score_norm: Digest,
    pub probability_norm: Digest,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

/// Equation 7.113: softmax is 1-Lipschitz from Linfinity to L1.
pub fn softmax_lipschitz_certificate(
    row_length: usize,
    score_linfinity_norm: Digest,
    probability_l1_norm: Digest,
    jacobian_proof: Digest,
) -> Result<SoftmaxLipschitzCertificate, SpecializationError> {
    if row_length == 0 {
        return Err(SpecializationError::EmptyAttentionRow);
    }
    require_artifacts(&[
        ("score Linfinity norm", score_linfinity_norm),
        ("probability L1 norm", probability_l1_norm),
        ("softmax Jacobian proof", jacobian_proof),
    ])?;
    Ok(SoftmaxLipschitzCertificate {
        row_length,
        score_norm: score_linfinity_norm,
        probability_norm: probability_l1_norm,
        upper_bound: Rational::from_integer(1),
        proof_artifact: jacobian_proof,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionPerturbationCertificate {
    pub value_error_contribution: Rational,
    pub score_error_contribution: Rational,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

/// Proposition 7.45: `eta_v + V_star eta_s` for the exact attention row map.
pub fn certify_exact_attention_perturbation(
    softmax: &SoftmaxLipschitzCertificate,
    score_error: Rational,
    value_error: Rational,
    maximum_exact_value_norm: Rational,
    score_envelope_proof: Digest,
    value_envelope_proof: Digest,
    maximum_value_proof: Digest,
) -> Result<AttentionPerturbationCertificate, SpecializationError> {
    if softmax.row_length == 0 || softmax.upper_bound != Rational::from_integer(1) {
        return Err(SpecializationError::InvalidSoftmaxCertificate);
    }
    require_artifacts(&[
        ("softmax score norm", softmax.score_norm),
        ("softmax probability norm", softmax.probability_norm),
        ("softmax proof", softmax.proof_artifact),
        ("score envelope proof", score_envelope_proof),
        ("value envelope proof", value_envelope_proof),
        ("maximum exact-value proof", maximum_value_proof),
    ])?;
    let score_error_contribution = maximum_exact_value_norm
        .checked_mul(score_error)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let upper_bound = value_error
        .checked_add(score_error_contribution)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    Ok(AttentionPerturbationCertificate {
        value_error_contribution: value_error,
        score_error_contribution,
        upper_bound,
        proof_artifact: maximum_value_proof,
    })
}

pub type ComponentErrorVector = [Rational; 3];
pub type ComponentSensitivityMatrix = [[Rational; 3]; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnlineBlockStabilityCertificate {
    pub exact_transition: Digest,
    pub realized_transition: Digest,
    pub reachable_tube: Digest,
    pub local_error: ComponentErrorVector,
    pub sensitivity: ComponentSensitivityMatrix,
    pub tube_covers_exact_and_realized_proof: Digest,
    pub finite_scores_proof: Digest,
    pub exponential_domain_proof: Digest,
    pub exceptional_policy: Digest,
    pub underflow_policy: Digest,
    pub local_error_proof: Digest,
    pub sensitivity_proof: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineStatePropagationCertificate {
    pub error_after_each_block: Vec<ComponentErrorVector>,
    pub terminal_error: ComponentErrorVector,
    pub exact_initial_state: Digest,
    pub realized_initial_state: Digest,
    pub derivation_proof_artifacts: Vec<Digest>,
}

/// Theorem 7.46, Equations 7.118-7.119.
pub fn propagate_online_state_error(
    exact_initial_state: Digest,
    realized_initial_state: Digest,
    initial_states_agree_proof: Digest,
    blocks: &[OnlineBlockStabilityCertificate],
) -> Result<OnlineStatePropagationCertificate, SpecializationError> {
    require_artifacts(&[
        ("exact initial online state", exact_initial_state),
        ("realized initial online state", realized_initial_state),
        ("initial-state agreement proof", initial_states_agree_proof),
    ])?;
    if blocks.is_empty() {
        return Err(SpecializationError::EmptyOnlineRecurrence);
    }
    let mut previous = [Rational::ZERO; 3];
    let mut error_after_each_block = Vec::with_capacity(blocks.len());
    let mut derivation_proof_artifacts = vec![initial_states_agree_proof];
    for block in blocks {
        require_artifacts(&[
            ("exact online transition", block.exact_transition),
            ("realized online transition", block.realized_transition),
            ("online reachable tube", block.reachable_tube),
            (
                "joint tube-coverage proof",
                block.tube_covers_exact_and_realized_proof,
            ),
            ("finite-score proof", block.finite_scores_proof),
            ("exponential-domain proof", block.exponential_domain_proof),
            ("online exceptional policy", block.exceptional_policy),
            ("online underflow policy", block.underflow_policy),
            ("online local-error proof", block.local_error_proof),
            ("online sensitivity proof", block.sensitivity_proof),
        ])?;
        let amplified = matrix_vector_product(&block.sensitivity, &previous)?;
        let mut next = [Rational::ZERO; 3];
        for index in 0..3 {
            next[index] = block.local_error[index]
                .checked_add(amplified[index])
                .map_err(|_| SpecializationError::ArithmeticOverflow)?;
        }
        error_after_each_block.push(next);
        derivation_proof_artifacts.extend([
            block.tube_covers_exact_and_realized_proof,
            block.local_error_proof,
            block.sensitivity_proof,
        ]);
        previous = next;
    }
    Ok(OnlineStatePropagationCertificate {
        error_after_each_block,
        terminal_error: previous,
        exact_initial_state,
        realized_initial_state,
        derivation_proof_artifacts,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnlineNormalizationEvidence {
    pub realized_normalizer_lower_bound: Rational,
    pub maximum_realized_value_norm: Rational,
    pub final_normalization_defect: Rational,
    pub exact_online_invariant_proof: Digest,
    pub normalizer_lower_bound_proof: Digest,
    pub realized_value_bound_proof: Digest,
    pub final_normalization_defect_proof: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnlineAttentionAlgorithmDefect {
    pub normalizer_error_bound: Rational,
    pub numerator_error_bound: Rational,
    pub recurrence_contribution: Rational,
    pub final_normalization_contribution: Rational,
    pub upper_bound: Rational,
    pub proof_artifact: Digest,
}

/// Equation 7.121.
pub fn certify_online_attention_algorithm_defect(
    propagation: &OnlineStatePropagationCertificate,
    normalization: &OnlineNormalizationEvidence,
) -> Result<OnlineAttentionAlgorithmDefect, SpecializationError> {
    if propagation.derivation_proof_artifacts.is_empty()
        || propagation
            .derivation_proof_artifacts
            .contains(&Digest::ZERO)
    {
        return Err(SpecializationError::IncompleteOnlineDerivation);
    }
    require_artifacts(&[
        (
            "exact online invariant proof",
            normalization.exact_online_invariant_proof,
        ),
        (
            "normalizer lower-bound proof",
            normalization.normalizer_lower_bound_proof,
        ),
        (
            "realized value-norm proof",
            normalization.realized_value_bound_proof,
        ),
        (
            "final-normalization defect proof",
            normalization.final_normalization_defect_proof,
        ),
    ])?;
    if normalization.realized_normalizer_lower_bound.is_zero() {
        return Err(SpecializationError::ZeroNormalizerLowerBound);
    }
    let normalizer_error_bound = propagation.terminal_error[1];
    let numerator_error_bound = propagation.terminal_error[2];
    let scaled_normalizer_error = normalization
        .maximum_realized_value_norm
        .checked_mul(normalizer_error_bound)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let numerator = numerator_error_bound
        .checked_add(scaled_normalizer_error)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let recurrence_contribution = numerator
        .checked_div(normalization.realized_normalizer_lower_bound)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let upper_bound = normalization
        .final_normalization_defect
        .checked_add(recurrence_contribution)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    Ok(OnlineAttentionAlgorithmDefect {
        normalizer_error_bound,
        numerator_error_bound,
        recurrence_contribution,
        final_normalization_contribution: normalization.final_normalization_defect,
        upper_bound,
        proof_artifact: normalization.final_normalization_defect_proof,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnlineAttentionObservationCertificate {
    pub exact_attention_contribution: Rational,
    pub online_algorithm_contribution: Rational,
    pub observer_realization_contribution: Rational,
    pub observer_lipschitz: Rational,
    pub upper_bound: Rational,
}

/// Equation 7.122.
pub fn certify_online_attention_observation_bound(
    exact_attention: &AttentionPerturbationCertificate,
    online_algorithm: &OnlineAttentionAlgorithmDefect,
    observer_lipschitz: Rational,
    observer_realization_defect: Rational,
    observer_lipschitz_proof: Digest,
    observer_realization_proof: Digest,
) -> Result<OnlineAttentionObservationCertificate, SpecializationError> {
    require_artifacts(&[
        (
            "exact attention perturbation proof",
            exact_attention.proof_artifact,
        ),
        (
            "online algorithmic-defect proof",
            online_algorithm.proof_artifact,
        ),
        ("observer Lipschitz proof", observer_lipschitz_proof),
        ("observer realization proof", observer_realization_proof),
    ])?;
    let state_error = exact_attention
        .upper_bound
        .checked_add(online_algorithm.upper_bound)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let observed_state_error = observer_lipschitz
        .checked_mul(state_error)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    let upper_bound = observer_realization_defect
        .checked_add(observed_state_error)
        .map_err(|_| SpecializationError::ArithmeticOverflow)?;
    Ok(OnlineAttentionObservationCertificate {
        exact_attention_contribution: exact_attention.upper_bound,
        online_algorithm_contribution: online_algorithm.upper_bound,
        observer_realization_contribution: observer_realization_defect,
        observer_lipschitz,
        upper_bound,
    })
}

fn validate_mask(
    dimension: usize,
    retained_indices: &[usize],
) -> Result<Vec<bool>, SpecializationError> {
    let mut retained = vec![false; dimension];
    for index in retained_indices {
        if *index >= dimension {
            return Err(SpecializationError::MaskIndexOutOfRange(*index));
        }
        if retained[*index] {
            return Err(SpecializationError::DuplicateMaskIndex(*index));
        }
        retained[*index] = true;
    }
    Ok(retained)
}

fn sum_magnitude_powers(
    values: &[SignedRational],
    indices: &[usize],
    order: u32,
) -> Result<Rational, SpecializationError> {
    indices.iter().try_fold(Rational::ZERO, |sum, index| {
        let mut power = Rational::from_integer(1);
        for _ in 0..order {
            power = power
                .checked_mul(values[*index].magnitude())
                .map_err(|_| SpecializationError::ArithmeticOverflow)?;
        }
        sum.checked_add(power)
            .map_err(|_| SpecializationError::ArithmeticOverflow)
    })
}

fn matrix_vector_product(
    matrix: &ComponentSensitivityMatrix,
    vector: &ComponentErrorVector,
) -> Result<ComponentErrorVector, SpecializationError> {
    let mut result = [Rational::ZERO; 3];
    for row in 0..3 {
        for column in 0..3 {
            let term = matrix[row][column]
                .checked_mul(vector[column])
                .map_err(|_| SpecializationError::ArithmeticOverflow)?;
            result[row] = result[row]
                .checked_add(term)
                .map_err(|_| SpecializationError::ArithmeticOverflow)?;
        }
    }
    Ok(result)
}

fn require_artifacts(values: &[(&'static str, Digest)]) -> Result<(), SpecializationError> {
    if let Some((name, _)) = values
        .iter()
        .find(|(_, artifact)| *artifact == Digest::ZERO)
    {
        Err(SpecializationError::MissingArtifact(name))
    } else {
        Ok(())
    }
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

    fn reconstruction() -> StructuralReconstructionDeclaration {
        StructuralReconstructionDeclaration {
            encoder: h("encoder"),
            decoder: h("decoder"),
            admitted_domain: h("D"),
            code_space: h("C"),
            decoded_space: h("X"),
            input_norm: h("X-norm"),
            malformed_code_policy: h("reject malformed codes"),
        }
    }

    fn top_k_policy() -> DeterministicTopKPolicy {
        DeterministicTopKPolicy {
            tie_rule: TopKTieRule::LowestIndex,
            non_real_policy: h("reject NaN"),
            fewer_nonzeros: FewerNonzerosPolicy::RetainAvailable,
            selected_index_order: SelectedIndexOrder::IncreasingIndex,
            allocation_and_event_count_basis: SupportCountBasis::MaximumK,
        }
    }

    fn online_block() -> OnlineBlockStabilityCertificate {
        OnlineBlockStabilityCertificate {
            exact_transition: h("Phi"),
            realized_transition: h("Phi-hat"),
            reachable_tube: h("online-tube"),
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
            tube_covers_exact_and_realized_proof: h("tube-coverage"),
            finite_scores_proof: h("finite-scores"),
            exponential_domain_proof: h("exponential-domain"),
            exceptional_policy: h("exceptional-policy"),
            underflow_policy: h("underflow-policy"),
            local_error_proof: h("local-error-proof"),
            sensitivity_proof: h("sensitivity-proof"),
        }
    }

    #[test]
    fn lossless_reconstruction_removes_only_the_codec_term() {
        let certificate = certify_structural_reconstruction(
            &reconstruction(),
            ReconstructionEvidence::Lossless {
                decoder_identity_proof: h("decoder-identity"),
            },
        )
        .unwrap();
        assert!(certificate.lossless_on_admitted_domain);
        assert!(certificate.representation_term_vanishes);
        assert!(certificate.resource_rebuild_required);
        assert_eq!(certificate.decoded_distortion_upper_bound, Rational::ZERO);
    }

    #[test]
    fn fixed_mask_is_lossless_only_when_all_omitted_coordinates_are_zero() {
        let lossless = fixed_mask_is_lossless_on_finite_domain(
            &[
                vec![
                    SignedRational::from_integer(1),
                    SignedRational::from_integer(2),
                    SignedRational::ZERO,
                ],
                vec![
                    SignedRational::ZERO,
                    SignedRational::from_integer(-3),
                    SignedRational::ZERO,
                ],
            ],
            3,
            &[0, 1],
            h("finite-domain"),
        )
        .unwrap();
        assert!(lossless);
        let lossy = fixed_mask_is_lossless_on_finite_domain(
            &[vec![
                SignedRational::ZERO,
                SignedRational::ZERO,
                SignedRational::from_integer(1),
            ]],
            3,
            &[0, 1],
            h("finite-domain"),
        )
        .unwrap();
        assert!(!lossy);
    }

    #[test]
    fn fixed_mask_error_matches_omitted_coordinate_norm() {
        let values = [
            SignedRational::from_integer(3),
            SignedRational::from_integer(-4),
            SignedRational::from_integer(2),
        ];
        let result = fixed_mask_pruning_error(&values, &[0], Some(2)).unwrap();
        assert_eq!(
            result.exact_error,
            ExactNormError::FinitePower {
                order: 2,
                power: Rational::from_integer(20)
            }
        );
        let linfinity = fixed_mask_pruning_error(&values, &[0], None).unwrap();
        assert_eq!(
            linfinity.exact_error,
            ExactNormError::Infinity {
                value: Rational::from_integer(4)
            }
        );
    }

    #[test]
    fn best_three_term_example_has_exact_squared_error_three_halves() {
        let values = [
            SignedRational::from_integer(6),
            SignedRational::from_integer(-4),
            SignedRational::from_integer(2),
            SignedRational::from_integer(-1),
            SignedRational::positive(r(1, 2)),
            SignedRational::negative(r(1, 2)),
        ];
        let result = exact_best_k_term_error(&values, 3, Some(2), top_k_policy()).unwrap();
        assert_eq!(result.selected_indices, vec![0, 1, 2]);
        assert_eq!(result.omitted_indices, vec![3, 4, 5]);
        assert_eq!(
            result.exact_error,
            ExactNormError::FinitePower {
                order: 2,
                power: r(3, 2)
            }
        );
        assert_eq!(result.realized_support_count, 3);
        assert_eq!(result.accounted_support_count, 3);
    }

    #[test]
    fn best_k_ties_and_support_count_are_declared() {
        let values = [
            SignedRational::from_integer(1),
            SignedRational::from_integer(-1),
            SignedRational::ZERO,
        ];
        let mut policy = top_k_policy();
        policy.allocation_and_event_count_basis = SupportCountBasis::MaximumK;
        let result = exact_best_k_term_error(&values, 2, None, policy).unwrap();
        assert_eq!(result.selected_indices, vec![0, 1]);
        assert_eq!(result.accounted_support_count, 2);
    }

    #[test]
    fn exact_attention_perturbation_matches_equation_7_114() {
        let softmax = softmax_lipschitz_certificate(4, h("Linf"), h("L1"), h("jacobian")).unwrap();
        assert_eq!(softmax.upper_bound, Rational::from_integer(1));
        let result = certify_exact_attention_perturbation(
            &softmax,
            r(1, 100),
            r(1, 200),
            Rational::from_integer(2),
            h("score-envelope"),
            h("value-envelope"),
            h("max-value"),
        )
        .unwrap();
        assert_eq!(result.score_error_contribution, r(1, 50));
        assert_eq!(result.value_error_contribution, r(1, 200));
        assert_eq!(result.upper_bound, r(1, 40));
    }

    #[test]
    fn online_recurrence_matches_exercise_7_11() {
        let blocks = vec![online_block(); 3];
        let result =
            propagate_online_state_error(h("z0"), h("z0-hat"), h("initial-agreement"), &blocks)
                .unwrap();
        assert_eq!(result.terminal_error, [r(3, 1000), r(9, 1000), r(18, 1000)]);
    }

    #[test]
    fn online_normalization_and_observation_match_exercise_7_11() {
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
                exact_online_invariant_proof: h("exact-invariant"),
                normalizer_lower_bound_proof: h("lambda-proof"),
                realized_value_bound_proof: h("value-bound"),
                final_normalization_defect_proof: h("normalization-defect"),
            },
        )
        .unwrap();
        assert_eq!(online.recurrence_contribution, r(9, 200));
        assert_eq!(online.upper_bound, r(1, 20));

        let softmax = softmax_lipschitz_certificate(4, h("Linf"), h("L1"), h("jacobian")).unwrap();
        let exact = certify_exact_attention_perturbation(
            &softmax,
            r(1, 100),
            r(1, 200),
            Rational::from_integer(2),
            h("score-envelope"),
            h("value-envelope"),
            h("max-value"),
        )
        .unwrap();
        let observation = certify_online_attention_observation_bound(
            &exact,
            &online,
            Rational::from_integer(3),
            r(1, 500),
            h("observer-lipschitz"),
            h("observer-realization"),
        )
        .unwrap();
        assert_eq!(observation.upper_bound, r(227, 1000));
        assert!(observation.upper_bound < r(23, 100));
    }

    #[test]
    fn sampled_positive_normalizers_cannot_replace_a_strict_lower_bound_proof() {
        let propagation = propagate_online_state_error(
            h("z0"),
            h("z0-hat"),
            h("initial-agreement"),
            &[online_block()],
        )
        .unwrap();
        let error = certify_online_attention_algorithm_defect(
            &propagation,
            &OnlineNormalizationEvidence {
                realized_normalizer_lower_bound: r(4, 5),
                maximum_realized_value_norm: Rational::from_integer(2),
                final_normalization_defect: Rational::ZERO,
                exact_online_invariant_proof: h("exact-invariant"),
                normalizer_lower_bound_proof: Digest::ZERO,
                realized_value_bound_proof: h("value-bound"),
                final_normalization_defect_proof: h("normalization-defect"),
            },
        )
        .unwrap_err();
        assert!(matches!(error, SpecializationError::MissingArtifact(_)));
    }
}
