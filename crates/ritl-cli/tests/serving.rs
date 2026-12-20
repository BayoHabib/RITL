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
fn all_keeps_the_historical_order_and_appends_dual() {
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
            "DualRollout"
        ]
    );
    let scores: Vec<_> = text
        .lines()
        .filter_map(|s| s.strip_prefix("weighted_completion_ticks: "))
        .collect();
    assert_eq!(scores, ["250", "270", "189", "189", "189"]);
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
