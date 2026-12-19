# Milestone 3B - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Mandatory gate

Executed from the workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Result: all commands passed. The workspace test run executed 97 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| Total | 97 |

The CLI and diagnostics crates contain no unit tests. All crate doctest targets
also passed with no doctest cases. A release workspace build completed.

## Milestone-specific tests

Seven analytical tests passed:

- Example 3.9's producer-first order and two blocks give `Phi_4=8 B`;
- exhaustive minimization examines all 90 legal orders and gives a 4 B global
  structural term, combined by maximum with the 12 B compulsory term;
- an insufficient linear-extension limit returns `I5003`, not a partial bound;
- square GEMM preserves the compulsory/geometric lower terms and distinguishes
  the exact blocked traffic from its upper-bound role;
- the divisible `n=16`, `M=80`, `r=8` construction gives exactly 1,280 words
  with an 80-word peak;
- rectangular GEMM records its separate dimensions and geometric lower term;
- illegal blocks and checked-arithmetic overflow produce explicit errors.

The M3A suite also gained the textbook diamond capacity cases: exact traffic is
6 words at `K=3` and the 4-word compulsory optimum is attained at `K=4`.

## Partition CLI conformance

Executed:

```text
ritl io-partition-bound examples/io_partition_spill.ritl --plan partition_values --capacity "4 B" --max-orders 100
```

Result:

| Check | Result |
|---|---:|
| Linear extensions evaluated | 90 |
| Contiguous action blocks evaluated | 1,890 |
| Global weighted-partition term | 4 B |
| Compulsory term | 12 B |
| Combined lower bound | 12 B, by maximum |

The command requires a compatible Core certificate and prints the
materialization fingerprint. It states the complete-object,
no-recomputation, free-packing hypotheses explicitly.

## GEMM CLI conformance

Executed:

```text
ritl gemm-bound --n 16 --capacity-words 80
```

Result:

| Check | Result |
|---|---:|
| Compulsory lower term | 768 words |
| Geometric lower term | 378 words |
| Certified lower bound | 768 words |
| Recommended block size | 8 |
| Blocked peak | 80 words |
| Exact blocked traffic | 1,280 words |
| Certified optimum interval | [768, 1,280] words |

The CLI reports the lower theorem as `LowerBound<Words>`, the audited blocked
schedule as `Exact<Words>`, and its implication for the optimum as
`UpperBound<Words>`.

## Scope conclusion

M3B is validated for finite weighted partitions and the stated classical
scalar matrix-product model. It does not cover recomputation partitions,
Strassen-type algorithms, tensor-core macro-operations, cache lines, elapsed
time, or a matching rectangular upper bound without additional hypotheses.
