# Milestone 3C - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

Section 3.2 of *A Resource Theory of Inference*, revision 1.8, was extracted
from the supplied PDF. Rendered pages covering Definitions 3.15 and 3.18,
Theorem 3.16, Theorem 3.19, Equations 3.2.10-3.2.17, and Section 3.2.8 were
visually inspected. The implementation preserves the following boundaries:

- lower bounds are impossibility certificates, not latency predictions;
- independent services combine by maximum, not addition;
- addition requires a declared coupled capacity or phase separation;
- storage residence is separate from renewable action demand;
- occupied startup is separate from propagation-only delay;
- deterministic throughput does not predict percentile latency.

## Mandatory gate

Executed from the workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace run executed 110 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| Total | 110 |

The CLI and diagnostics crates contain no unit tests. Every doctest target
also passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe`.

## Milestone-specific tests

Thirteen `ritl-bounds` tests passed:

- independent box capacity returns 8 while the shared simplex returns 14;
- zero support with positive mandatory volume is infeasible;
- renewable actions reject zero duration;
- storage residence 48/6 returns the separate lower bound 8;
- the residual graph gives W=15, L=12, average parallelism 5/4, lower bound
  12, and Brent-Graham upper bound 27/2 on two processors;
- the joint frontier returns 8 while the incompatible componentwise
  relaxation returns 4;
- the numerical Roofline case returns time lower bound 4, ridge intensity 5,
  and attained-rate ceiling 500;
- equal payload split into 64 messages incurs more occupied startup service;
- the longest indivisible message remains a lower bound with multiple lanes;
- full-duplex independent service returns 8 while shared half-duplex returns
  14;
- 64 mandatory cut bytes at aggregate rate 16 return lower bound 4;
- deterministic throughput remains an upper bound and deadline assessment is
  only Rejected or Undecided;
- rational ordering handles near-`u128::MAX` values without overflowing a
  cross product.

## Release CLI conformance

The commands in `examples/time_bounds_commands.txt` were executed against the
release binary. Results:

| Command family | Certified result |
|---|---:|
| independent resource box, volumes 6 and 8 | lower bound 8 |
| shared simplex, same volumes | lower bound 14 |
| work 15, span 12, two processors | interval [12, 27/2] |
| Roofline F=2000, Q=800, Pi=1000, beta=200 | time lower bound 4; rate ceiling 500 |
| four one-byte messages, startup 1/50, beta=16 | lane-service lower bound 33/100 |
| independent full-duplex payloads 6 and 8 | lower bound 8 |
| shared half-duplex payloads 6 and 8 | lower bound 14 |

The CLI labels Roofline as a service envelope and explicitly says no branch is
claimed attainable.

## Scope conclusion

M3C is validated for deterministic finite executions with fixed action
durations or declared hard service caps. General capacity regions are handled
through supplied certified support directions; the finite maximum is not
claimed to equal the full supremum unless those directions characterize the
region. Queueing, stochastic arrivals, percentile latency, thermal variation,
data-dependent generation length, and empirical performance prediction remain
outside this milestone.
