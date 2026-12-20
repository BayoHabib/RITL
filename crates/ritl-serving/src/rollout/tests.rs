use super::{fcfs_cost, singleton_cost};
use crate::{
    apply_serving_action, audit_serving_policy_run, define_resource_unlocking_laboratory,
    deterministic_cost_to_go, legal_actions, run_serving_policy, FiniteServingArena,
    LaboratoryAConfig, RequestPhase, ServingAction, ServingError, ServingOptimalityClaim,
    ServingPolicy, ServingState,
};
use std::collections::BTreeSet;
use ServingPolicy::{BellmanOptimal, DualRollout, FcfsOneStepRollout};

// Independent token-by-token reference, including the full-KV boundary.
fn replay_singletons(arena: &FiniteServingArena, start: &ServingState) -> u128 {
    let mut state = start.clone();
    let mut cost = 0;
    while !state.is_terminal() {
        let (.., chosen) = legal_actions(arena, &state)
            .unwrap()
            .into_iter()
            .filter_map(|action| {
                let id = match &action {
                    ServingAction::Prefill(id) => *id,
                    ServingAction::Decode(batch) if batch.len() == 1 => batch[0],
                    ServingAction::Decode(_) => return None,
                };
                let i = id.0 as usize;
                let spec = &arena.requests[i];
                let time = match state.phases[i] {
                    RequestPhase::AwaitingPrefill => {
                        spec.prefill_ticks + u64::from(spec.decode_tokens) * 20
                    }
                    RequestPhase::Decode { remaining } => u64::from(remaining) * 20,
                    RequestPhase::Complete => unreachable!(),
                };
                Some((u128::from(time), u128::from(spec.weight), id, action))
            })
            .min_by(|a, b| (a.0 * b.1).cmp(&(b.0 * a.1)).then(a.2.cmp(&b.2)))
            .unwrap();
        let t = apply_serving_action(arena, &state, &chosen).unwrap();
        cost += t.objective_increment();
        state = t.target;
    }
    cost
}

#[test]
fn projections_match_replay_in_every_reachable_state() {
    for config in [
        LaboratoryAConfig::default(),
        LaboratoryAConfig {
            weights: [4, 1, 4],
            decode_tokens: [2, 3, 4],
            prefill_ticks: 5,
            paired_decode_ticks: 25,
        },
        LaboratoryAConfig {
            weights: [1, 1, 1],
            decode_tokens: [2, 2, 2],
            prefill_ticks: 20,
            paired_decode_ticks: 47,
        },
        LaboratoryAConfig {
            weights: [u32::MAX, 1, u32::MAX],
            decode_tokens: [2, 1, 1],
            prefill_ticks: u32::MAX,
            paired_decode_ticks: u32::MAX,
        },
    ] {
        let arena = config.build().unwrap();
        let mut pending = vec![arena.initial().clone()];
        let mut seen = BTreeSet::new();
        while let Some(s) = pending.pop() {
            if !seen.insert(s.id()) {
                continue;
            }
            assert_eq!(
                fcfs_cost(&arena, &s).unwrap(),
                deterministic_cost_to_go(&arena, &s, ServingPolicy::Fcfs).unwrap()
            );
            assert_eq!(
                singleton_cost(&arena, &s).unwrap(),
                replay_singletons(&arena, &s)
            );
            for act in legal_actions(&arena, &s).unwrap() {
                pending.push(apply_serving_action(&arena, &s, &act).unwrap().target);
            }
        }
    }
}

#[test]
fn replay_and_claims_survive_a_change_of_policy() {
    let arena = define_resource_unlocking_laboratory();
    assert_eq!(arena, LaboratoryAConfig::default().build().unwrap());
    let original = run_serving_policy(&arena, FcfsOneStepRollout).unwrap();
    assert_eq!(
        original.id().to_string(),
        "ee32b83d1f859adad66463f1a9dea12e1b3c58422351610a0c9667bbf6be922d"
    );
    let mut new = run_serving_policy(&arena, DualRollout).unwrap();
    assert_eq!(new.transitions(), original.transitions());
    assert_ne!(new.id(), original.id());
    assert_eq!(
        new.optimality_claim(),
        ServingOptimalityClaim::NoWorseThanFcfsBaseline
    );
    audit_serving_policy_run(&new, &arena).unwrap();
    new.policy = FcfsOneStepRollout;
    assert_eq!(
        audit_serving_policy_run(&new, &arena),
        Err(ServingError::RunNotCanonical)
    );
}

fn score(arena: &FiniteServingArena, policy: ServingPolicy) -> u128 {
    run_serving_policy(arena, policy)
        .unwrap()
        .weighted_completion_ticks()
}

#[test]
fn heavier_waiting_request_changes_the_rollout_decision() {
    let arena = LaboratoryAConfig {
        weights: [4, 1, 1],
        ..LaboratoryAConfig::default()
    }
    .build()
    .unwrap();
    assert_ne!(arena.id(), define_resource_unlocking_laboratory().id());
    assert_eq!(score(&arena, FcfsOneStepRollout), 408);
    assert_eq!(score(&arena, DualRollout), 275);
    assert_eq!(score(&arena, BellmanOptimal), 275);
}

#[test]
fn retain_all_five_counterexamples_to_dominance_over_rollout() {
    for (weights, decode_tokens, prefill_ticks, paired_decode_ticks, baseline, dual) in [
        ([4, 1, 4], [2, 3, 4], 5, 25, 995, 1005),
        ([4, 4, 2], [4, 2, 3], 1, 29, 1000, 1006),
        ([3, 4, 1], [2, 1, 2], 5, 24, 368, 372),
        ([5, 3, 2], [3, 3, 1], 13, 29, 958, 964),
        ([5, 3, 1], [3, 2, 4], 14, 23, 874, 878),
    ] {
        let arena = LaboratoryAConfig {
            weights,
            decode_tokens,
            prefill_ticks,
            paired_decode_ticks,
        }
        .build()
        .unwrap();
        assert_eq!(score(&arena, FcfsOneStepRollout), baseline);
        assert_eq!(score(&arena, BellmanOptimal), baseline);
        assert_eq!(score(&arena, DualRollout), dual);
        assert!(dual <= score(&arena, ServingPolicy::Fcfs));
    }
}

#[test]
fn reject_invalid_laboratory_arguments() {
    let cfg = LaboratoryAConfig::default();
    for bad in [
        LaboratoryAConfig {
            weights: [0, 1, 1],
            ..cfg
        },
        LaboratoryAConfig {
            decode_tokens: [1, 0, 1],
            ..cfg
        },
        LaboratoryAConfig {
            decode_tokens: [1, 1, 33],
            ..cfg
        },
        LaboratoryAConfig {
            prefill_ticks: 0,
            ..cfg
        },
        LaboratoryAConfig {
            paired_decode_ticks: 0,
            ..cfg
        },
    ] {
        assert!(matches!(
            bad.build(),
            Err(ServingError::InvalidLaboratoryParameter(_))
        ));
    }
}
