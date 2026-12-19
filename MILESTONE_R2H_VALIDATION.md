# Research Milestone R2H validation record

Source: partitioned-value and multi-link-path milestone in the non-normative
R2 phase of `ROADMAP.md`.

Implemented scope:

- content-addressed `PartitionPlacement` transactions;
- exact preceding-placement and selected-value identity checks;
- nontrivial partition-count and physical-element divisibility checks;
- relay and destination capacity validation;
- private-field `ritl.partition-transfer.candidate/1` candidates;
- ordered contiguous physical partitions with independently checked complete
  coverage;
- typed `store0 -> relay0 -> store1` hierarchy with two directed links;
- one explicit hop event per partition and link;
- private-field
  `ritl.partition-transfer.machine-open-resources/1` records;
- exact per-store peaks, per-link payload/messages, aggregate network payload,
  hop-event count, and partition transaction granularity;
- typed `partition-transfer` strategy steps;
- CLI syntax
  `partition-transfer:value:count:relay_capacity:destination_capacity`;
- audited `tiling -> layout -> placement -> partition-transfer` composition;
- rejection of trivial/nondivisible partitions and insufficient relay or
  destination capacity.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:64:8;partition-transfer:ex_z:2:64:64" --name "R2H partition walkthrough"
```

Partition fixture result:

```text
physical footprint:             48 bytes / 6 f64 elements
partition count:                 2
partition intervals:            [0,24), [24,48)
partition elements:              3 each
path:                            store0 -> relay0 -> store1
path length:                     2 links
payload per link:               48 bytes
messages per link:               2
hop events:                      4
aggregate network payload:      96 bytes
transaction granularity:        24 bytes
store capacities:               64, 64, 64 bytes
placed peak per store:           48 bytes
```

Pipeline result:

```text
step kinds:                  tile-add -> transpose-layout -> place-layout -> partition-transfer
exact logical edges:        3
closed scoped obligations: 32
open scoped obligations:   28
audit_status: canonical-and-continuous
pipeline_status: partial
```

R2H partitions the physical representation, not a semantic tensor axis. It
does not construct augmented precedence, relay replica episodes, timed
intervals, service rates, concurrency legality, device binding, latency,
backend code, or measurements. These remain R2I and later obligations.

Workspace result: 308 unit tests passed, 0 failed, plus successful doc tests.
