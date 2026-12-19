# Research Milestone R2D validation record

Source: third applied strategy rule in the non-normative R2 phase of
`ROADMAP.md`.

Implemented scope:

- content-addressed `RematerializeValue` transactions;
- checked unique producer, exactly two consumers, producer availability,
  non-observability, and acyclic consumer serialization;
- private-field `ritl.rematerialization.candidate/1` candidates;
- fresh repeated ReLU action, execution value, slot, materialization, and
  dependency closure;
- registered `RematerializedReference` weak-forward-simulation rule;
- fresh exact safety, simulation, and substitution certificates;
- rebuilt registered Dataflow and rewrite projection;
- private-field `ritl.rematerialization.machine-open-resources/1` records;
- exact added typed work, primitive span, logical boundary, critical path, and
  sequential logical-liveness reconstruction;
- typed rematerialization strategy steps and generic pipeline audit;
- `strategy-pipeline --steps` CLI support;
- `examples/rematerialization_walkthrough.ritl` end-to-end fixture.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/rematerialization_walkthrough.ritl --plan rematerialization_values --geometry registered --steps "remat:Producer:Left:Right:ex_a" --name rematerialize_right
```

Fixture result:

```text
source actions:                4
transformed actions:           5
added typed ReLU work:         8
added primitive span:          2
added logical payload:       128 bytes
added logical events:          2
source sequential peak:      128 bytes
transformed sequential peak: 128 bytes
closed scoped obligations:    16
open scoped obligations:      10
audit_status: canonical-and-continuous
pipeline_status: partial
```

R2D proves that the repeated exact ReLU represents the same semantic value;
it does not assert that rematerialization improves a machine objective. The
logical boundary increase is not physical traffic, and schedules, placement,
machine binding, backend code, measurements, overlap, makespan, messages,
workspace, and full footprint remain open.

Workspace result: 304 unit tests passed, 0 failed, plus successful doc tests.
