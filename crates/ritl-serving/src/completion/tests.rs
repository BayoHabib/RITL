use super::cost;
use crate::{
    audit_serving_policy_run, choose_action, legal_actions, optimal_cost_to_go, run_serving_policy,
    LaboratoryAConfig, ServingError, ServingOptimalityClaim, ServingPolicy,
};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;
use ServingPolicy::{BellmanOptimal, CompletionOptimal, DualRollout};

// Bellman visits every reachable nonterminal state, including paths that
// neither solver chooses. Compare their values, not just the winning paths.
fn compare_states(config: LaboratoryAConfig) -> usize {
    let arena = config.build().unwrap();
    let mut memo = BTreeMap::new();
    optimal_cost_to_go(&arena, arena.initial(), &mut memo).unwrap();
    for (state, expected) in &memo {
        assert_eq!(cost(&arena, state), Ok(*expected), "{config:?} {state:?}");
    }
    memo.len()
}

#[test]
fn exact_values_include_ties_cheap_pairs_and_wide_arithmetic() {
    for (weights, decode_tokens, prefill_ticks, paired_decode_ticks) in [
        ([8, 3, 1], [4, 6, 3], 1, 37),
        ([4, 1, 4], [2, 3, 4], 5, 25),
        ([1, 1, 1], [2, 2, 2], 20, 20),
        ([1, 9, 2], [3, 2, 3], 20, 1),
        ([u32::MAX; 3], [2, 1, 2], u32::MAX, u32::MAX),
    ] {
        let config = LaboratoryAConfig {
            weights,
            decode_tokens,
            prefill_ticks,
            paired_decode_ticks,
        };
        compare_states(config);
        let arena = config.build().unwrap();
        let oracle = run_serving_policy(&arena, BellmanOptimal).unwrap();
        let mut run = run_serving_policy(&arena, CompletionOptimal).unwrap();
        assert_eq!(run.transitions(), oracle.transitions());
        assert_eq!(run.completion_ticks(), oracle.completion_ticks());
        assert_ne!(run.id(), oracle.id());
        assert_eq!(
            run.optimality_claim(),
            ServingOptimalityClaim::ExactFiniteArena
        );
        assert_eq!(
            cost(&arena, run.transitions().last().unwrap().target()),
            Ok(0)
        );
        audit_serving_policy_run(&run, &arena).unwrap();
        run.policy = BellmanOptimal;
        assert_eq!(
            audit_serving_policy_run(&run, &arena),
            Err(ServingError::RunNotCanonical)
        );
    }
}

#[test]
fn maximum_inputs_need_no_search_and_exceed_u64_objective() {
    let arena = LaboratoryAConfig {
        weights: [u32::MAX; 3],
        decode_tokens: [32; 3],
        prefill_ticks: u32::MAX,
        paired_decode_ticks: u32::MAX,
    }
    .build()
    .unwrap();
    let run = run_serving_policy(&arena, CompletionOptimal).unwrap();
    let w = u128::from(u32::MAX);
    // All singleton actions, both residents finish before prefill.
    assert_eq!(run.transitions().len(), 97);
    assert_eq!(run.weighted_completion_ticks(), w * (640 + 1280 + 1920 + w));
    assert!(run.weighted_completion_ticks() > u128::from(u64::MAX));
}

#[test]
fn reject_models_outside_the_proof() {
    let mut arena = LaboratoryAConfig::default().build().unwrap();
    arena.kv_capacity_slots = 3;
    assert_eq!(
        cost(&arena, arena.initial()),
        Err(ServingError::ArenaNotCanonical)
    );
}

#[test]
#[ignore = "release-mode cross-check against token-level Bellman"]
fn sweep_completion_states() {
    let mut checked = 0;
    for weights in (1..=3).flat_map(|a| (1..=3).flat_map(move |b| (1..=3).map(move |c| [a, b, c])))
    {
        for a in 1..=3 {
            for prefill_ticks in [1, 20, 50] {
                for paired_decode_ticks in [1, 19, 20, 21, 30, 39, 40, 41, u32::MAX] {
                    checked += compare_states(LaboratoryAConfig {
                        weights,
                        decode_tokens: [a, 3, 3],
                        prefill_ticks,
                        paired_decode_ticks,
                    });
                }
            }
        }
    }
    println!("checked {checked} nonterminal state values");
}

fn timing_arenas() -> [crate::FiniteServingArena; 5] {
    [
        ([2, 1, 1], [1, 1, 2], 3, 36),
        ([8, 3, 1], [4, 6, 3], 1, 37),
        ([4, 1, 4], [2, 3, 4], 5, 25),
        ([1, 9, 1], [6, 8, 4], 50, 12),
        ([1, 1, 1], [8, 8, 8], 20, 40),
    ]
    .map(
        |(weights, decode_tokens, prefill_ticks, paired_decode_ticks)| {
            LaboratoryAConfig {
                weights,
                decode_tokens,
                prefill_ticks,
                paired_decode_ticks,
            }
            .build()
            .unwrap()
        },
    )
}

#[test]
#[ignore = "local paired timing, run in release with --nocapture"]
fn time_serving_decisions() {
    let mut samples = [Vec::new(), Vec::new()];
    for arena in timing_arenas() {
        let mut states = BTreeMap::new();
        optimal_cost_to_go(&arena, arena.initial(), &mut states).unwrap();
        for state in states.keys() {
            let actions = legal_actions(&arena, state).unwrap();
            let mut empty = BTreeMap::new();
            // Warm up both policies. Alternate their order on the same input.
            for round in 0..=10 {
                let mut pair = [(0, DualRollout), (1, CompletionOptimal)];
                if round % 2 == 1 {
                    pair.reverse();
                }
                for (i, policy) in pair {
                    let start = Instant::now();
                    let action =
                        choose_action(&arena, state, black_box(policy), &actions, &mut empty, None)
                            .unwrap();
                    let elapsed = start.elapsed().as_nanos();
                    black_box(action);
                    assert!(empty.is_empty());
                    if round > 0 {
                        samples[i].push(elapsed);
                    }
                }
            }
        }
    }
    for (name, mut ns) in ["dual", "completion"].into_iter().zip(samples) {
        ns.sort_unstable();
        let n = ns.len();
        let percentile = |p: usize| ns[(n * p).div_ceil(100) - 1];
        println!(
            "{name} n={n} median={} ns p95={} ns",
            percentile(50),
            percentile(95)
        );
    }
}

#[test]
#[ignore = "local complete runs, including Bellman memoization"]
fn time_exact_policy_runs() {
    let arenas = timing_arenas();
    for arena in &arenas {
        let oracle = run_serving_policy(arena, BellmanOptimal).unwrap();
        let direct = run_serving_policy(arena, CompletionOptimal).unwrap();
        assert_eq!(oracle.transitions(), direct.transitions());
    }

    // Each block includes the same five arenas. A new memo per trace is
    // populated and reused across decisions by the regular Bellman runner.
    for round in 0..10 {
        let mut pair = [BellmanOptimal, CompletionOptimal];
        if round % 2 == 1 {
            pair.reverse();
        }
        for policy in pair {
            let start = Instant::now();
            for arena in &arenas {
                black_box(run_serving_policy(black_box(arena), policy).unwrap());
            }
            println!("block={round} {policy:?} ns={}", start.elapsed().as_nanos());
        }
    }
}
