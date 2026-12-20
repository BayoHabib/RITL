use std::process::{Command, Output};

fn lab(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ritl"))
        .arg("serving-lab-a")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn custom_lab_exposes_the_dual_policy_without_an_optimality_claim() {
    let out = lab(&[
        "--policy",
        "dual-rollout",
        "--weights",
        "4,1,1",
        "--tokens",
        "1,1,2",
        "--prefill-ticks",
        "3",
        "--pair-ticks",
        "36",
    ]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.matches("SERVING POLICY RUN").count(), 1);
    assert!(text.contains("policy: DualRollout"));
    assert!(text.contains("weighted_completion_ticks: 275"));
    assert!(text.contains("optimality_claim: NoWorseThanFcfsBaseline"));
}

#[test]
fn all_keeps_the_historical_order_and_appends_completion() {
    let out = lab(&["--policy", "all"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let policies: Vec<_> = text
        .lines()
        .filter_map(|s| s.strip_prefix("policy: "))
        .collect();
    assert_eq!(
        policies,
        [
            "Fcfs",
            "GradientPressure",
            "FcfsOneStepRollout",
            "BellmanOptimal",
            "DualRollout",
            "CompletionOptimal"
        ]
    );
    let ids: Vec<_> = text
        .lines()
        .filter_map(|s| s.strip_prefix("id: "))
        .collect();
    assert_eq!(
        &ids[..5],
        &[
            "159dcab105078bddf2130c85199f11170bca75b315f1ca34d4b1e7c9d853736e",
            "b823ac62b811c640540f6ca8c22b916ae0618b578668cc6194aa761978f1d45b",
            "ee32b83d1f859adad66463f1a9dea12e1b3c58422351610a0c9667bbf6be922d",
            "7a4e9c04a8d058b5466e85969822956546c922689047f5718d3b0e888e387da1",
            "ba366689c43009ef8701379813fb20c70dd81a5fc83dc338e4a5c134eec6c686",
        ]
    );
    let scores: Vec<_> = text
        .lines()
        .filter_map(|s| s.strip_prefix("weighted_completion_ticks: "))
        .collect();
    assert_eq!(scores, ["250", "270", "189", "189", "189", "189"]);
}

#[test]
fn malformed_parameters_produce_no_partial_run() {
    for args in [
        &["--policy", "unknown"][..],
        &["--policy", "rollout", "--policy", "fcfs"],
        &["--weights", "1,2"],
        &["--tokens", "1,2,3,4"],
        &["--tokens", "0,1,1"],
        &["--prefill-ticks", "4294967296"],
        &["--pair-ticks", "0"],
        &["--tokens", "1,33,1"],
    ] {
        let out = lab(args);
        assert!(!out.status.success(), "{args:?}");
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
    assert!(lab(&["--help"]).status.success());
}

#[test]
fn completion_solver_frees_c_before_admitting_a() {
    let out = lab(&[
        "--policy",
        "completion-optimal",
        "--weights",
        "8,3,1",
        "--tokens",
        "4,6,3",
        "--prefill-ticks",
        "1",
        "--pair-ticks",
        "37",
    ]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.matches("SERVING POLICY RUN").count(), 1);
    assert!(text.contains("policy: CompletionOptimal"));
    assert!(text.contains("step 0: action=decode(r2),"));
    assert!(text.contains("completion: request=r2,name=C,ticks=60"));
    assert!(text.contains("completion: request=r0,name=A,ticks=141"));
    assert!(text.contains("weighted_completion_ticks: 1971"));
    assert!(text.contains("optimality_claim: ExactFiniteArena"));
}

#[test]
fn estimates_must_be_explicit_valid_and_used() {
    for args in [
        &["--policy", "estimated-completion"][..],
        &["--estimates", "1,1,1"],
        &["--policy", "optimal", "--estimates", "1,1,1"],
        &["--policy", "estimated-completion", "--estimates", "1,2"],
        &["--policy", "estimated-completion", "--estimates", "1,0,1"],
        &["--policy", "estimated-completion", "--estimates", "33,1,1"],
        &[
            "--policy",
            "estimated-completion",
            "--estimates",
            "1,1,1",
            "--estimates",
            "1,1,1",
        ],
    ] {
        let out = lab(args);
        assert!(!out.status.success(), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn estimated_completion_distinguishes_simulated_lengths_from_predictions() {
    let out = lab(&[
        "--policy",
        "estimated-completion",
        "--weights",
        "8,3,1",
        "--tokens",
        "4,6,3",
        "--estimates",
        "4,3,6",
        "--prefill-ticks",
        "1",
        "--pair-ticks",
        "37",
    ]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.matches("SERVING POLICY RUN").count(), 1);
    assert!(text.contains("policy: EstimatedCompletion"));
    assert!(text.contains("estimated_tokens: [4, 3, 6]"));
    assert!(text.contains("step 0: action=decode(r1),"));
    assert!(text.contains("completion: request=r1,name=B,ticks=120"));
    assert!(text.contains("weighted_completion_ticks: 2229"));
    assert!(text.contains("optimality_claim: None"));
}
