use std::fmt;

use ritl_analysis::{EvidenceSource, Exact};
use ritl_bounds::{ByteCount, ByteRate, Rational, Time};
use ritl_hash::Digest;

use crate::ModelApproximation;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationEvidence {
    pub source_action_semantics: Digest,
    pub repeated_action_semantics: Digest,
    pub source_pure: bool,
    pub source_deterministic: bool,
    pub same_numerical_map: bool,
    pub same_input_values: bool,
    pub inputs_available: bool,
    pub new_dependencies_safe: bool,
    pub no_hidden_state: bool,
    pub no_side_effects: bool,
    pub transformed_safety_certificate: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationCertificate {
    pub source_action_semantics: Digest,
    pub repeated_action_semantics: Digest,
    pub transformed_safety_certificate: Digest,
    pub exact_substitution: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationWitness {
    pub all_inputs_available: bool,
    pub dependency_safety_checked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RematerializationError {
    MissingSemanticArtifact,
    SourceNotPure,
    SourceNotDeterministic,
    DifferentNumericalMap,
    DifferentInputValues,
    InputsUnavailable,
    UnsafeDependencies,
    HiddenStateOrSideEffect,
    MissingSafetyCertificate,
    ArithmeticOverflow,
    RemovedPayloadExceedsOriginal,
    InvalidSerialPhaseHypotheses,
    InvalidAffineRate(String),
}

impl fmt::Display for RematerializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingSemanticArtifact => {
                write!(f, "rematerialization semantic artifact is missing")
            }
            Self::SourceNotPure => write!(f, "rematerialized source action is not certified pure"),
            Self::SourceNotDeterministic => write!(
                f,
                "rematerialized source action is not certified deterministic"
            ),
            Self::DifferentNumericalMap => {
                write!(f, "repeated action uses a different numerical map")
            }
            Self::DifferentInputValues => {
                write!(f, "repeated action does not consume the same input values")
            }
            Self::InputsUnavailable => write!(
                f,
                "rematerialization inputs are unavailable at the new action"
            ),
            Self::UnsafeDependencies => {
                write!(f, "rematerialized dependencies are not certified safe")
            }
            Self::HiddenStateOrSideEffect => {
                write!(f, "rematerialized action has hidden state or side effects")
            }
            Self::MissingSafetyCertificate => {
                write!(f, "rematerialized execution has no safety certificate")
            }
            Self::ArithmeticOverflow => write!(f, "rematerialization ledger arithmetic overflow"),
            Self::RemovedPayloadExceedsOriginal => write!(
                f,
                "removed rematerialization payload exceeds original traffic"
            ),
            Self::InvalidSerialPhaseHypotheses => write!(
                f,
                "serial rematerialization model hypotheses are not all declared"
            ),
            Self::InvalidAffineRate(message) => {
                write!(f, "invalid affine rematerialization model: {message}")
            }
        }
    }
}

impl std::error::Error for RematerializationError {}

/// Theorem 4.11: exact substitution by pure deterministic recomputation.
pub fn certify_exact_rematerialization(
    evidence: &RematerializationEvidence,
) -> Result<Exact<RematerializationCertificate, RematerializationWitness>, RematerializationError> {
    if evidence.source_action_semantics == Digest::ZERO
        || evidence.repeated_action_semantics == Digest::ZERO
    {
        return Err(RematerializationError::MissingSemanticArtifact);
    }
    if !evidence.source_pure {
        return Err(RematerializationError::SourceNotPure);
    }
    if !evidence.source_deterministic {
        return Err(RematerializationError::SourceNotDeterministic);
    }
    if !evidence.same_numerical_map {
        return Err(RematerializationError::DifferentNumericalMap);
    }
    if !evidence.same_input_values {
        return Err(RematerializationError::DifferentInputValues);
    }
    if !evidence.inputs_available {
        return Err(RematerializationError::InputsUnavailable);
    }
    if !evidence.new_dependencies_safe {
        return Err(RematerializationError::UnsafeDependencies);
    }
    if !evidence.no_hidden_state || !evidence.no_side_effects {
        return Err(RematerializationError::HiddenStateOrSideEffect);
    }
    if evidence.transformed_safety_certificate == Digest::ZERO {
        return Err(RematerializationError::MissingSafetyCertificate);
    }
    Ok(Exact {
        value: RematerializationCertificate {
            source_action_semantics: evidence.source_action_semantics,
            repeated_action_semantics: evidence.repeated_action_semantics,
            transformed_safety_certificate: evidence.transformed_safety_certificate,
            exact_substitution: true,
        },
        witnesses: vec![RematerializationWitness {
            all_inputs_available: true,
            dependency_safety_checked: true,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationPlanLedger {
    pub transformed_operation_count: u128,
    pub transformed_payload: u128,
    pub removed_intermediate_transfers: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationPlanWitness {
    pub repeated_operations: u128,
    pub intermediate_bytes: u128,
    pub additional_input_payload: u128,
    pub another_consumer_still_needs_store: bool,
}

/// Equation (4.1.14), including its selected-reload-only variant.
pub fn rebuild_rematerialization_plan_ledger(
    original_operation_count: u128,
    original_payload: u128,
    repeated_operations: u128,
    intermediate_bytes: u128,
    additional_input_payload: u128,
    another_consumer_still_needs_store: bool,
) -> Result<Exact<RematerializationPlanLedger, RematerializationPlanWitness>, RematerializationError>
{
    let transformed_operation_count = original_operation_count
        .checked_add(repeated_operations)
        .ok_or(RematerializationError::ArithmeticOverflow)?;
    let removed_intermediate_transfers = if another_consumer_still_needs_store {
        1_u8
    } else {
        2_u8
    };
    let removed_payload = intermediate_bytes
        .checked_mul(u128::from(removed_intermediate_transfers))
        .ok_or(RematerializationError::ArithmeticOverflow)?;
    let transformed_payload = original_payload
        .checked_sub(removed_payload)
        .ok_or(RematerializationError::RemovedPayloadExceedsOriginal)?
        .checked_add(additional_input_payload)
        .ok_or(RematerializationError::ArithmeticOverflow)?;
    Ok(Exact {
        value: RematerializationPlanLedger {
            transformed_operation_count,
            transformed_payload,
            removed_intermediate_transfers,
        },
        witnesses: vec![RematerializationPlanWitness {
            repeated_operations,
            intermediate_bytes,
            additional_input_payload,
            another_consumer_still_needs_store,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerialRematerializationHypotheses {
    pub exposed_serial_phase: bool,
    pub same_exclusive_affine_interface: bool,
    pub recomputation_inputs_already_resident: bool,
    pub no_other_path_changes: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationBreakEven {
    pub repeated_action_time: Time,
    pub avoided_transfer_service: Time,
    pub rematerialization_favored: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationBreakEvenWitness {
    pub intermediate_bytes: u128,
    pub occupied_startup_per_transfer: Time,
}

/// Equation (4.1.15), explicitly confined to its exposed serial-phase model.
pub fn serial_rematerialization_break_even(
    hypotheses: &SerialRematerializationHypotheses,
    repeated_action_time: Time,
    occupied_startup_per_transfer: Time,
    intermediate_bytes: u128,
    payload_rate: ByteRate,
) -> Result<
    ModelApproximation<RematerializationBreakEven, RematerializationBreakEvenWitness>,
    RematerializationError,
> {
    if !(hypotheses.exposed_serial_phase
        && hypotheses.same_exclusive_affine_interface
        && hypotheses.recomputation_inputs_already_resident
        && hypotheses.no_other_path_changes)
    {
        return Err(RematerializationError::InvalidSerialPhaseHypotheses);
    }
    let startup_service = occupied_startup_per_transfer
        .0
        .checked_mul(Rational::from_integer(2))
        .map_err(|_| RematerializationError::ArithmeticOverflow)?;
    let avoided_payload = intermediate_bytes
        .checked_mul(2)
        .ok_or(RematerializationError::ArithmeticOverflow)?;
    let payload_service = payload_rate
        .service_time(ByteCount(avoided_payload))
        .map_err(|error| RematerializationError::InvalidAffineRate(error.to_string()))?;
    let avoided_transfer_service = Time(
        startup_service
            .checked_add(payload_service.0)
            .map_err(|_| RematerializationError::ArithmeticOverflow)?,
    );
    Ok(ModelApproximation {
        value: RematerializationBreakEven {
            repeated_action_time,
            avoided_transfer_service,
            rematerialization_favored: repeated_action_time < avoided_transfer_service,
        },
        witnesses: vec![RematerializationBreakEvenWitness {
            intermediate_bytes,
            occupied_startup_per_transfer,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}
