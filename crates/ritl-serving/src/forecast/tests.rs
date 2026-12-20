use super::Forecast;
use crate::{
    audit_serving_policy_run, choose_completion, forecast_inputs, legal_actions,
    run_serving_policy, LaboratoryAConfig, RequestId, RequestPhase, ServingAction, ServingError,
    ServingOptimalityClaim,
    ServingPolicy::{BellmanOptimal, CompletionOptimal, EstimatedCompletion},
};

fn example(decode_tokens: [u32; 3]) -> LaboratoryAConfig {
    LaboratoryAConfig {
        weights: [8, 3, 1],
        decode_tokens,
        prefill_ticks: 1,
        paired_decode_ticks: 37,
    }
}

#[test]
fn identical_observations_hide_different_optimal_actions_until_a_real_end() {
    let left = example([4, 6, 3]).build().unwrap();
    let right = example([4, 3, 6]).build().unwrap();
    let estimates = [4, 3, 6];
    assert_ne!(left.id(), right.id());
    assert_eq!(
        forecast_inputs(&left, estimates),
        forecast_inputs(&right, estimates)
    );
    let oracle_left = run_serving_policy(&left, BellmanOptimal).unwrap();
    let oracle_right = run_serving_policy(&right, BellmanOptimal).unwrap();
    assert_ne!(
        oracle_left.transitions()[0].action(),
        oracle_right.transitions()[0].action()
    );

    let policy = EstimatedCompletion { estimates };
    let a = run_serving_policy(&left, policy).unwrap();
    let b = run_serving_policy(&right, policy).unwrap();
    for i in 0..3 {
        assert_eq!(a.transitions()[i].action(), b.transitions()[i].action());
    }
    // Both see B emit its third token. Only the second world signals EOS.
    assert_eq!(a.transitions()[2].kv_after(), 2);
    assert_eq!(b.transitions()[2].kv_after(), 1);
    assert_eq!(
        a.transitions()[3].action(),
        &ServingAction::Decode(vec![RequestId(1)])
    );
    assert_eq!(
        b.transitions()[3].action(),
        &ServingAction::Prefill(RequestId(0))
    );
    assert_eq!(a.weighted_completion_ticks(), 2229);
    assert_eq!(oracle_left.weighted_completion_ticks(), 1971);
    assert_eq!(b.transitions(), oracle_right.transitions());
    assert_eq!(b.optimality_claim(), ServingOptimalityClaim::None);
}

#[test]
fn a_predicted_end_cannot_release_a_slot_and_an_early_end_cannot_be_ignored() {
    let mut forecast = Forecast::new(example([2, 1, 32])).unwrap();
    let pair = ServingAction::Decode(vec![RequestId(1), RequestId(2)]);
    forecast.observe(&pair, [false, false, false]);
    assert_eq!(
        forecast.state.phases[1],
        RequestPhase::Decode { remaining: 1 }
    );
    assert_eq!(
        forecast.state.phases[2],
        RequestPhase::Decode { remaining: 31 }
    );
    let prefill = ServingAction::Prefill(RequestId(0));
    assert_eq!(
        forecast.choose(std::slice::from_ref(&prefill)),
        Err(ServingError::StateNotCanonical)
    );
    forecast.observe(&pair, [false, false, true]);
    assert_eq!(
        forecast.state.phases[1],
        RequestPhase::Decode { remaining: 1 }
    );
    assert_eq!(forecast.state.phases[2], RequestPhase::Complete);
    let actions = legal_actions(&forecast.model, &forecast.state).unwrap();
    assert!(actions.contains(&prefill));
    forecast.observe(&prefill, [false, false, true]);
    assert_eq!(forecast.produced, [0, 2, 2]);
    assert_eq!(
        forecast.state.phases[0],
        RequestPhase::Decode { remaining: 2 }
    );
}

#[test]
fn estimates_are_audited_even_when_they_do_not_change_the_path() {
    let arena = LaboratoryAConfig {
        decode_tokens: [1, 1, 1],
        paired_decode_ticks: 1,
        ..LaboratoryAConfig::default()
    }
    .build()
    .unwrap();
    let policy = |n| EstimatedCompletion {
        estimates: [n, 1, 1],
    };
    let mut a = run_serving_policy(&arena, policy(1)).unwrap();
    let b = run_serving_policy(&arena, policy(2)).unwrap();
    assert_eq!(a.transitions(), b.transitions());
    assert_ne!(a.id(), b.id());
    assert_eq!(a.transitions()[0].kv_after(), 0);
    audit_serving_policy_run(&a, &arena).unwrap();
    a.policy = policy(2);
    assert_eq!(
        audit_serving_policy_run(&a, &arena),
        Err(ServingError::RunNotCanonical)
    );
    for n in [0, 33] {
        assert!(matches!(
            run_serving_policy(&arena, policy(n)),
            Err(ServingError::InvalidLaboratoryParameter(_))
        ));
    }
}

#[test]
fn overruns_survive_the_longest_trace_and_wide_weights() {
    let arena = LaboratoryAConfig {
        weights: [u32::MAX; 3],
        decode_tokens: [32; 3],
        prefill_ticks: u32::MAX,
        paired_decode_ticks: u32::MAX,
    }
    .build()
    .unwrap();
    let run = run_serving_policy(&arena, EstimatedCompletion { estimates: [1; 3] }).unwrap();
    assert_eq!(run.transitions().len(), 97);
    assert_eq!(run.completion_ticks().len(), 3);
    assert!(run.weighted_completion_ticks() > u128::from(u64::MAX));
    audit_serving_policy_run(&run, &arena).unwrap();
}

#[test]
#[ignore = "release timing on common histories, run with --nocapture"]
fn time_forecast_decisions() {
    use std::hint::black_box;
    use std::time::Instant;
    let mut samples = [Vec::new(), Vec::new()];
    for (config, estimates) in [
        (LaboratoryAConfig::default(), [4, 4, 4]),
        (example([4, 6, 3]), [4, 3, 6]),
        (example([4, 3, 6]), [4, 6, 3]),
        (
            LaboratoryAConfig {
                weights: [1, 9, 2],
                decode_tokens: [7, 8, 3],
                prefill_ticks: 50,
                paired_decode_ticks: 12,
            },
            [4, 4, 2],
        ),
        (
            LaboratoryAConfig {
                weights: [1; 3],
                decode_tokens: [8; 3],
                prefill_ticks: 20,
                paired_decode_ticks: 40,
            },
            [16; 3],
        ),
    ] {
        let arena = config.build().unwrap();
        let path = run_serving_policy(&arena, CompletionOptimal).unwrap();
        let mut planner = Forecast::new(forecast_inputs(&arena, estimates).unwrap()).unwrap();
        let mut state = arena.initial();
        for step in path.transitions() {
            let actions = legal_actions(&arena, state).unwrap();
            // Both see the same history. Advance along the reference path only.
            for round in 0..=50 {
                for i in [round % 2, 1 - round % 2] {
                    let start = Instant::now();
                    let action = if i == 0 {
                        choose_completion(&arena, state, &actions).unwrap()
                    } else {
                        planner.choose(&actions).unwrap()
                    };
                    let ns = start.elapsed().as_nanos();
                    black_box(action);
                    if round > 0 {
                        samples[i].push(ns);
                    }
                }
            }
            state = step.target();
            planner.observe(
                step.action(),
                std::array::from_fn(|i| state.phases()[i] == RequestPhase::Complete),
            );
        }
    }
    for (name, mut ns) in ["known", "estimated"].into_iter().zip(samples) {
        ns.sort_unstable();
        let n = ns.len();
        println!(
            "{name} n={n} median={} ns p95={} ns",
            ns[(n - 1) / 2],
            ns[(95 * n).div_ceil(100) - 1]
        );
    }
}
