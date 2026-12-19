# Milestone M1 — Chapter 1 closure

## Scope

- Preserve the existing Semantic IR / Execution IR and proof boundaries.
- Implement the typed MatMul–Bias–ReLU graph from Figure 1.1 and Example 1.6,
  preserving ordered ports and the distinction between inputs and parameters.
- Provide a separate three-action execution candidate without placing action,
  slot, or scheduling information in the semantic tuple.
- Add exact precedence-only critical path for positive abstract durations.
- Add scheduling slack at a declared target makespan.
- Keep traces distinct from timed schedules and machine latency.
- Centralize mathematical status and evidence provenance types.
- Retain `Open` as distinct from a witnessed false claim.

## Deliberate exclusions

This milestone adds no hardware duration, contention, renewable-resource,
reservation, transfer, bandwidth, or latency-prediction semantics. The general
timed-schedule and resource models belong to later chapters.

## Canonical semantic acceptance case

For `B=1`, `d=h=2`, accept:

```text
X:[B,d], W:[d,h] -> matmul -> U:[B,h]
U:[B,h], b:[h]   -> bias_add -> V:[B,h]
V:[B,h]          -> relu -> Y:[B,h]
```

Reject swapped MatMul ports and a bias whose extent is not `h`.

## Canonical timing acceptance case

For projected residual action durations
`C1=4, R1=1, C2=5, Cs=3, J=1, R2=1`:

- critical path is 12;
- one witness is `C1 -> R1 -> C2 -> J -> R2`;
- earliest start of `Cs` is 0;
- slack of `Cs` at target 12 is 7.
