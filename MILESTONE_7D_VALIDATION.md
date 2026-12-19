# Milestone 7D validation record

Normative source: *A Resource Theory of Inference*, revision 2.6,
Definition 7.24, Theorem 7.25, Proposition 7.26, Theorem 7.27,
Examples 7.28 and 7.30, and Proposition 7.29.

Implemented scope:

- exact saturating affine encode/decode and deterministic integer tie rules;
- branch-specific and uniform rounding/clipping certificates;
- symmetric minimax quantizer parameters;
- complete contiguous block partitions and exact coordinate/norm envelopes;
- exact structure-of-arrays code, metadata, offset, padding, and total bytes;
- distinct whole-buffer and three-subrange boundary event plans.

All numerical values use exact rational or checked integer arithmetic. The
`L2` certificate stores the exact squared bound rather than approximating an
irrational root with a host float. Block results assume neither independence,
unbiased errors, nor a data distribution. Footprint results make no latency,
cache, route, transaction, or measured-performance claim.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- quantized-footprint --elements 4096 --code-bits 4 --block-size 64 --scale-bytes 2 --zero-point-bytes 1 --scale-align 16 --zero-align 16 --buffer-align 256
cargo run -q -p ritl-cli -- numerical-admission-status
```

Dedicated conformance checks include:

- separate in-range rounding and lower/upper clipping branches;
- `J=7, R=1`: `r*=14/15`, `s*=2/15`, `eta*=1/15`;
- Example 7.28: coordinate bounds `(1,1,4,4)/15`, squared `L2` bound
  `34/225`, and `Linf` bound `4/15`;
- Example 7.30 footprints `2304`, `2304`, and `2560` bytes for per-tensor,
  `k=64`, and `k=32` metadata;
- `(2304 bytes, 1 event)` versus `(2240 bytes, 3 events)` for the same `k=64`
  storage under two declared boundary maps;
- rejection of malformed block partitions, missing unused-pattern
  declarations, and zero-byte zero-point records.
