use std::collections::BTreeSet;
use std::fmt;

use ritl_analysis::{ActionPoset, EvidenceSource, Exact};
use ritl_hash::Digest;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactFusionEvidence {
    pub source_safety_certificate: Digest,
    pub transition_composition_certificate: Digest,
    pub state_space_unchanged: bool,
    pub encoder_unchanged: bool,
    pub decoder_unchanged: bool,
    pub unfused_transitions_unchanged: bool,
    pub exact_under_numerical_contract: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionQuotient {
    pub fused_predecessor: usize,
    pub fused_successor: usize,
    pub fused_action: usize,
    pub old_to_new: Vec<usize>,
    pub predecessors: Vec<BTreeSet<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionSemanticWitness {
    pub source_safety_certificate: Digest,
    pub transition_composition_certificate: Digest,
    pub trace_inclusion: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FusionError {
    InvalidActionIndex { action: usize },
    SameAction,
    NotOrdered,
    NotCoverRelation { intervening_action: usize },
    MissingSourceSafetyCertificate,
    MissingTransitionCompositionCertificate,
    ChangedSemanticBoundary,
    NotExactUnderNumericalContract,
    QuotientCycle,
    EmptyLinkName,
    ArithmeticOverflow,
    RemovedPayloadExceedsOriginal { link: String },
    RemovedMessagesExceedOriginal { link: String },
    InvalidFusionPlanHypotheses,
}

impl fmt::Display for FusionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidActionIndex { action } => write!(f, "fusion action index {action} is invalid"),
            Self::SameAction => write!(f, "fusion requires two distinct actions"),
            Self::NotOrdered => write!(f, "fusion predecessor does not precede its successor"),
            Self::NotCoverRelation { intervening_action } => write!(f, "fusion pair is not a cover relation; action {intervening_action} lies strictly between it"),
            Self::MissingSourceSafetyCertificate => write!(f, "fusion is missing source safety evidence"),
            Self::MissingTransitionCompositionCertificate => write!(f, "fusion is missing exact transition-composition evidence"),
            Self::ChangedSemanticBoundary => write!(f, "fusion changed state/encoder/decoder or an unfused transition"),
            Self::NotExactUnderNumericalContract => write!(f, "transition composition is not exact under the numerical contract"),
            Self::QuotientCycle => write!(f, "fused quotient precedence relation is cyclic"),
            Self::EmptyLinkName => write!(f, "fusion ledger link name must not be empty"),
            Self::ArithmeticOverflow => write!(f, "fusion ledger arithmetic overflow"),
            Self::RemovedPayloadExceedsOriginal { link } => write!(f, "removed intermediate payload exceeds original payload on `{link}`"),
            Self::RemovedMessagesExceedOriginal { link } => write!(f, "removed intermediate messages exceed original messages on `{link}`"),
            Self::InvalidFusionPlanHypotheses => write!(f, "fusion plan ledger requires an unobserved single-consumer intermediate internalized by the fused action"),
        }
    }
}

impl std::error::Error for FusionError {}

/// Theorem 4.5: checks the cover quotient and supplied transition-composition proof.
pub fn certify_exact_fusion(
    poset: &ActionPoset,
    predecessor: usize,
    successor: usize,
    evidence: &ExactFusionEvidence,
) -> Result<Exact<FusionQuotient, FusionSemanticWitness>, FusionError> {
    if predecessor >= poset.len() {
        return Err(FusionError::InvalidActionIndex {
            action: predecessor,
        });
    }
    if successor >= poset.len() {
        return Err(FusionError::InvalidActionIndex { action: successor });
    }
    if predecessor == successor {
        return Err(FusionError::SameAction);
    }
    let before = poset.action_ids()[predecessor];
    let after = poset.action_ids()[successor];
    if !poset.precedes(before, after) {
        return Err(FusionError::NotOrdered);
    }
    for middle in 0..poset.len() {
        if middle != predecessor
            && middle != successor
            && poset.precedes(before, poset.action_ids()[middle])
            && poset.precedes(poset.action_ids()[middle], after)
        {
            return Err(FusionError::NotCoverRelation {
                intervening_action: middle,
            });
        }
    }
    if evidence.source_safety_certificate == Digest::ZERO {
        return Err(FusionError::MissingSourceSafetyCertificate);
    }
    if evidence.transition_composition_certificate == Digest::ZERO {
        return Err(FusionError::MissingTransitionCompositionCertificate);
    }
    if !(evidence.state_space_unchanged
        && evidence.encoder_unchanged
        && evidence.decoder_unchanged
        && evidence.unfused_transitions_unchanged)
    {
        return Err(FusionError::ChangedSemanticBoundary);
    }
    if !evidence.exact_under_numerical_contract {
        return Err(FusionError::NotExactUnderNumericalContract);
    }
    let quotient = build_fusion_quotient(poset, predecessor, successor)?;
    Ok(Exact {
        value: quotient,
        witnesses: vec![FusionSemanticWitness {
            source_safety_certificate: evidence.source_safety_certificate,
            transition_composition_certificate: evidence.transition_composition_certificate,
            trace_inclusion: true,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

fn build_fusion_quotient(
    poset: &ActionPoset,
    predecessor: usize,
    successor: usize,
) -> Result<FusionQuotient, FusionError> {
    let mut old_to_new = vec![usize::MAX; poset.len()];
    let mut next = 0;
    for (old, mapped) in old_to_new.iter_mut().enumerate() {
        if old == successor {
            continue;
        }
        *mapped = next;
        next += 1;
    }
    old_to_new[successor] = old_to_new[predecessor];
    let fused_action = old_to_new[predecessor];
    let mut predecessors = vec![BTreeSet::new(); poset.len() - 1];
    for old_before in 0..poset.len() {
        for old_after in 0..poset.len() {
            let mapped_before = old_to_new[old_before];
            let mapped_after = old_to_new[old_after];
            if mapped_before != mapped_after
                && poset.precedes(
                    poset.action_ids()[old_before],
                    poset.action_ids()[old_after],
                )
            {
                predecessors[mapped_after].insert(mapped_before);
            }
        }
    }
    if !is_acyclic(&predecessors) {
        return Err(FusionError::QuotientCycle);
    }
    Ok(FusionQuotient {
        fused_predecessor: predecessor,
        fused_successor: successor,
        fused_action,
        old_to_new,
        predecessors,
    })
}

fn is_acyclic(predecessors: &[BTreeSet<usize>]) -> bool {
    let mut completed = vec![false; predecessors.len()];
    loop {
        let ready = (0..predecessors.len())
            .filter(|&action| {
                !completed[action] && predecessors[action].iter().all(|&before| completed[before])
            })
            .collect::<Vec<_>>();
        if ready.is_empty() {
            break;
        }
        for action in ready {
            completed[action] = true;
        }
    }
    completed.into_iter().all(|done| done)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionPlanHypotheses {
    pub intermediate_single_consumer: bool,
    pub intermediate_unobserved: bool,
    pub intermediate_internalized: bool,
    pub fully_specified_source_plan: bool,
    pub fully_specified_transformed_plan: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionLinkLedgerInput {
    pub link: String,
    pub original_payload: u128,
    pub original_messages: u128,
    pub removed_intermediate_transfers: u128,
    pub intermediate_bytes: u128,
    pub added_payload: u128,
    pub added_messages: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionLinkLedger {
    pub link: String,
    pub transformed_payload: u128,
    pub transformed_messages: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionPlanLedger {
    pub transformed_operation_count: u128,
    pub links: Vec<FusionLinkLedger>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionPlanWitness {
    pub original_operation_count: u128,
    pub predecessor_operations: u128,
    pub successor_operations: u128,
    pub fused_operations: u128,
}

/// Proposition 4.6 and Equation (4.1.9) for two fully specified plans.
pub fn rebuild_fusion_plan_ledger(
    hypotheses: &FusionPlanHypotheses,
    original_operation_count: u128,
    predecessor_operations: u128,
    successor_operations: u128,
    fused_operations: u128,
    links: &[FusionLinkLedgerInput],
) -> Result<Exact<FusionPlanLedger, FusionPlanWitness>, FusionError> {
    if !(hypotheses.intermediate_single_consumer
        && hypotheses.intermediate_unobserved
        && hypotheses.intermediate_internalized
        && hypotheses.fully_specified_source_plan
        && hypotheses.fully_specified_transformed_plan)
    {
        return Err(FusionError::InvalidFusionPlanHypotheses);
    }
    let transformed_operation_count = original_operation_count
        .checked_sub(predecessor_operations)
        .and_then(|value| value.checked_sub(successor_operations))
        .and_then(|value| value.checked_add(fused_operations))
        .ok_or(FusionError::ArithmeticOverflow)?;
    let mut rebuilt_links = Vec::with_capacity(links.len());
    for input in links {
        if input.link.trim().is_empty() {
            return Err(FusionError::EmptyLinkName);
        }
        let removed_payload = input
            .removed_intermediate_transfers
            .checked_mul(input.intermediate_bytes)
            .ok_or(FusionError::ArithmeticOverflow)?;
        let transformed_payload = input
            .original_payload
            .checked_sub(removed_payload)
            .ok_or_else(|| FusionError::RemovedPayloadExceedsOriginal {
                link: input.link.clone(),
            })?
            .checked_add(input.added_payload)
            .ok_or(FusionError::ArithmeticOverflow)?;
        let transformed_messages = input
            .original_messages
            .checked_sub(input.removed_intermediate_transfers)
            .ok_or_else(|| FusionError::RemovedMessagesExceedOriginal {
                link: input.link.clone(),
            })?
            .checked_add(input.added_messages)
            .ok_or(FusionError::ArithmeticOverflow)?;
        rebuilt_links.push(FusionLinkLedger {
            link: input.link.clone(),
            transformed_payload,
            transformed_messages,
        });
    }
    Ok(Exact {
        value: FusionPlanLedger {
            transformed_operation_count,
            links: rebuilt_links,
        },
        witnesses: vec![FusionPlanWitness {
            original_operation_count,
            predecessor_operations,
            successor_operations,
            fused_operations,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionCapacityEffect {
    pub unfused_peak: u128,
    pub fused_peak: u128,
    pub capacity: u128,
    pub unfused_feasible: bool,
    pub fused_feasible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionCapacityWitness {
    pub first_atomic_footprint: u128,
    pub second_atomic_footprint: u128,
    pub fused_atomic_footprint: u128,
}

/// Counterexample 4.7 generalized to declared nondestructive footprints.
pub fn analyze_fusion_capacity(
    input_bytes: u128,
    intermediate_bytes: u128,
    output_bytes: u128,
    first_workspace: u128,
    second_workspace: u128,
    fused_workspace: u128,
    capacity: u128,
) -> Result<Exact<FusionCapacityEffect, FusionCapacityWitness>, FusionError> {
    let first = input_bytes
        .checked_add(intermediate_bytes)
        .and_then(|value| value.checked_add(first_workspace))
        .ok_or(FusionError::ArithmeticOverflow)?;
    let second = intermediate_bytes
        .checked_add(output_bytes)
        .and_then(|value| value.checked_add(second_workspace))
        .ok_or(FusionError::ArithmeticOverflow)?;
    let fused = input_bytes
        .checked_add(output_bytes)
        .and_then(|value| value.checked_add(fused_workspace))
        .ok_or(FusionError::ArithmeticOverflow)?;
    let unfused_peak = first.max(second);
    Ok(Exact {
        value: FusionCapacityEffect {
            unfused_peak,
            fused_peak: fused,
            capacity,
            unfused_feasible: unfused_peak <= capacity,
            fused_feasible: fused <= capacity,
        },
        witnesses: vec![FusionCapacityWitness {
            first_atomic_footprint: first,
            second_atomic_footprint: second,
            fused_atomic_footprint: fused,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}
