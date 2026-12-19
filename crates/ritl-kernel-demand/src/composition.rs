use std::collections::BTreeMap;
use std::fmt;

use ritl_analysis::{EvidenceSource, Exact, OpenResult};
use ritl_hash::Digest;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterializedCompositionInputs {
    pub work_a: BTreeMap<String, u128>,
    pub work_b: BTreeMap<String, u128>,
    pub forward_payload_bytes: u128,
    pub reverse_payload_bytes: u128,
    pub intermediate_payload_bytes: u128,
    pub refinement_certificate: Digest,
    pub primitive_occurrence_certificate: Digest,
    pub numerical_order_certificate: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositionRebuildObligation {
    pub missing_structure: &'static str,
    pub required_action: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedCompositionLedger {
    pub fused_work: BTreeMap<String, u128>,
    pub materialized_forward_payload_bytes: u128,
    pub materialized_reverse_payload_bytes: u128,
    pub fused_forward_payload_bytes: u128,
    pub fused_reverse_payload_bytes: u128,
    pub eliminated_payload_bytes: u128,
    pub fused_raw_peak: OpenResult<CompositionRebuildObligation>,
    pub fused_chain_demand_set: OpenResult<CompositionRebuildObligation>,
    pub contains_machine_binding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FusedCompositionWitness {
    pub refinement_certificate: Digest,
    pub primitive_occurrence_certificate: Digest,
    pub numerical_order_certificate: Digest,
    pub removed_exactly_two_directed_crossings: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompositionError {
    EmptyPrimitiveCoordinate,
    MissingCertificate(&'static str),
    ZeroIntermediatePayload,
    IntermediateExceedsDirectedPayload {
        direction: &'static str,
        intermediate: u128,
        available: u128,
    },
    ArithmeticOverflow,
}

impl fmt::Display for CompositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPrimitiveCoordinate => write!(f, "composition work coordinate must not be empty"),
            Self::MissingCertificate(kind) => write!(f, "composition is missing its {kind} certificate"),
            Self::ZeroIntermediatePayload => write!(f, "materialized intermediate payload must be positive"),
            Self::IntermediateExceedsDirectedPayload { direction, intermediate, available } => write!(f, "intermediate payload {intermediate} exceeds {direction} materialized payload {available}"),
            Self::ArithmeticOverflow => write!(f, "composition demand arithmetic overflow"),
        }
    }
}

impl std::error::Error for CompositionError {}

/// Proposition 6.17. Raw peak and chain demand deliberately remain open.
pub fn certify_materialized_fused_composition(
    inputs: &MaterializedCompositionInputs,
) -> Result<Exact<FusedCompositionLedger, FusedCompositionWitness>, CompositionError> {
    for (kind, certificate) in [
        ("refinement", inputs.refinement_certificate),
        (
            "primitive-occurrence",
            inputs.primitive_occurrence_certificate,
        ),
        ("numerical-order", inputs.numerical_order_certificate),
    ] {
        if certificate == Digest::ZERO {
            return Err(CompositionError::MissingCertificate(kind));
        }
    }
    if inputs.intermediate_payload_bytes == 0 {
        return Err(CompositionError::ZeroIntermediatePayload);
    }
    for (direction, available) in [
        ("forward", inputs.forward_payload_bytes),
        ("reverse", inputs.reverse_payload_bytes),
    ] {
        if inputs.intermediate_payload_bytes > available {
            return Err(CompositionError::IntermediateExceedsDirectedPayload {
                direction,
                intermediate: inputs.intermediate_payload_bytes,
                available,
            });
        }
    }
    let mut fused_work = inputs.work_a.clone();
    for (coordinate, count) in &inputs.work_b {
        if coordinate.trim().is_empty() {
            return Err(CompositionError::EmptyPrimitiveCoordinate);
        }
        let total = fused_work.entry(coordinate.clone()).or_insert(0);
        *total = total
            .checked_add(*count)
            .ok_or(CompositionError::ArithmeticOverflow)?;
    }
    if fused_work
        .keys()
        .any(|coordinate| coordinate.trim().is_empty())
    {
        return Err(CompositionError::EmptyPrimitiveCoordinate);
    }
    let fused_forward_payload_bytes =
        inputs.forward_payload_bytes - inputs.intermediate_payload_bytes;
    let fused_reverse_payload_bytes =
        inputs.reverse_payload_bytes - inputs.intermediate_payload_bytes;
    let eliminated_payload_bytes = inputs
        .intermediate_payload_bytes
        .checked_mul(2)
        .ok_or(CompositionError::ArithmeticOverflow)?;
    let open = |missing_structure, required_action| OpenResult {
        reason: format!(
            "fusion changes {missing_structure}; aggregate input records are insufficient"
        ),
        witnesses: vec![CompositionRebuildObligation {
            missing_structure,
            required_action,
        }],
        evidence_source: EvidenceSource::TrustedDefinition,
    };
    Ok(Exact {
        value: FusedCompositionLedger {
            fused_work,
            materialized_forward_payload_bytes: inputs.forward_payload_bytes,
            materialized_reverse_payload_bytes: inputs.reverse_payload_bytes,
            fused_forward_payload_bytes,
            fused_reverse_payload_bytes,
            eliminated_payload_bytes,
            fused_raw_peak: open(
                "allocation lifetimes",
                "recompute the fused allocation and reservation ledger",
            ),
            fused_chain_demand_set: open(
                "precedence and local primitive chains",
                "recompute the fused augmented precedence record",
            ),
            contains_machine_binding: false,
        },
        witnesses: vec![FusedCompositionWitness {
            refinement_certificate: inputs.refinement_certificate,
            primitive_occurrence_certificate: inputs.primitive_occurrence_certificate,
            numerical_order_certificate: inputs.numerical_order_certificate,
            removed_exactly_two_directed_crossings: true,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn valid_inputs() -> MaterializedCompositionInputs {
        MaterializedCompositionInputs {
            work_a: BTreeMap::from([("multiply".into(), 10), ("add".into(), 4)]),
            work_b: BTreeMap::from([("add".into(), 6), ("relu".into(), 2)]),
            forward_payload_bytes: 100,
            reverse_payload_bytes: 80,
            intermediate_payload_bytes: 20,
            refinement_certificate: sha256(b"refinement"),
            primitive_occurrence_certificate: sha256(b"occurrences"),
            numerical_order_certificate: sha256(b"numerical-order"),
        }
    }

    #[test]
    fn materialized_and_fused_composition_matches_equations_six_forty_six_and_seven() {
        let result = certify_materialized_fused_composition(&valid_inputs()).expect("composition");
        let ledger = result.value;
        assert_eq!(ledger.fused_work["multiply"], 10);
        assert_eq!(ledger.fused_work["add"], 10);
        assert_eq!(ledger.fused_work["relu"], 2);
        assert_eq!(
            (
                ledger.fused_forward_payload_bytes,
                ledger.fused_reverse_payload_bytes
            ),
            (80, 60)
        );
        assert_eq!(ledger.eliminated_payload_bytes, 40);
        assert!(result.witnesses[0].removed_exactly_two_directed_crossings);
        assert!(!ledger.contains_machine_binding);
    }

    #[test]
    fn fused_peak_and_chain_set_remain_open() {
        let ledger = certify_materialized_fused_composition(&valid_inputs())
            .expect("composition")
            .value;
        assert!(ledger
            .fused_raw_peak
            .reason
            .contains("aggregate input records"));
        assert!(ledger
            .fused_chain_demand_set
            .reason
            .contains("aggregate input records"));
        assert!(ledger.fused_raw_peak.witnesses[0]
            .required_action
            .contains("recompute"));
    }

    #[test]
    fn numerical_order_certificate_is_mandatory() {
        let mut inputs = valid_inputs();
        inputs.numerical_order_certificate = Digest::ZERO;
        assert!(matches!(
            certify_materialized_fused_composition(&inputs),
            Err(CompositionError::MissingCertificate("numerical-order"))
        ));
    }

    #[test]
    fn intermediate_must_exist_in_each_directed_payload() {
        let mut inputs = valid_inputs();
        inputs.reverse_payload_bytes = 19;
        assert!(matches!(
            certify_materialized_fused_composition(&inputs),
            Err(CompositionError::IntermediateExceedsDirectedPayload {
                direction: "reverse",
                ..
            })
        ));
    }

    #[test]
    fn work_addition_overflow_is_explicit() {
        let mut inputs = valid_inputs();
        inputs.work_a.insert("add".into(), u128::MAX);
        assert!(matches!(
            certify_materialized_fused_composition(&inputs),
            Err(CompositionError::ArithmeticOverflow)
        ));
    }
}
