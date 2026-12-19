# Milestone 6E - fixed-shape attention by certified composition

This milestone implements Section 6.7 of *A Resource Theory of Inference*,
revision 1.9. Attention is derived from contractions, reductions, pointwise
maps, and declared materializations; it is not assigned a new resource law.

## Fixed geometry and exact work

`AttentionShape` fixes `(B, Ha, m, n, d, dv, omega)`. The implementation uses
`Ar = B Ha m` attention rows and `As = B Ha m n` scores. Under increasing
left-fold dot products and softmax sums, left-to-right maxima, one reciprocal
per row, and an immediate zero-demand scale constant, Proposition 6.18 gives:

```text
F_mul   = As(d + dv + 2)
F_add   = As(d - 1) + Ar(n - 1) + Ar dv(n - 1)
F_sub   = As
F_max   = Ar(n - 1)
F_exp   = As
F_recip = Ar
```

Reciprocal-multiply and scalar division remain distinct primitives. Access
references and distinct-address counts for Q, K, P, and V are exported
separately; neither is labeled physical traffic.

## Materialized and row-streaming candidates

`fixed_shape_attention_demand` returns two complete candidate ledgers with
named boundaries:

- `Amat` retains Q, K, V, and O, materializes distinct full S and P tensors,
  and crosses the score/probability boundary in both directions;
- `Arow` scans K and V for every query row, uses one overwriteable score row,
  and has no score/probability crossing.

Equations 6.54-6.56 provide exact per-store raw peaks and the repeated-scan
payload difference. Common external backing allocations are explicitly
excluded from the peak comparison, not deleted from a future full record.
Every byte count carries its boundary identity.

The local increasing-left-fold chain implements Equations 6.57-6.58. Its
primitive depth is symbolic precedence, never elapsed time. A full formal
record must additionally retain event actions and cross-row workspace-reuse
edges.

## Online softmax by blocks

`online_attention_demand` requires an explicit partition of all key indices
into nonempty blocks. It implements Equations 6.63-6.66:

- the same external payload as `Arow`;
- `Ar(2 gb + 2)` external events;
- compute-side raw peak `omega(d + b_max + dv + 2)`;
- no score/probability crossing;
- the distinct online typed primitive program, including block-rescaling work.

The returned Proposition 6.19 witness requires nonzero finite-score and
exact-real-contract artifacts, records positivity of the running normalizer,
and explicitly sets `finite_precision_equivalence_claimed` to false. A
zero-buffer recomputation candidate is not silently conflated with this
block-buffer candidate.

## Example 6.20

For `B=1`, `Ha=32`, `m=n=2048`, `d=dv=128`, and `omega=2` bytes:

```text
As = 134,217,728
Amat S/P raw peak = 512 MiB
Amat S/P store-reloads = 1 GiB in 262,144 events
Amat external tensors = 64 MiB
Arow compute raw peak = 4,612 bytes
Arow external scans = 64.03125 GiB
```

This is a machine-open storage/payload/event tradeoff, not a latency result.

## CLI

```text
ritl attention-demand --batch 1 --heads 32 --queries 2048 --keys 2048 --query-key-width 128 --value-width 128 --scalar-bytes 2
ritl attention-online --batch 1 --heads 2 --queries 3 --keys 4 --query-key-width 5 --value-width 6 --scalar-bytes 2 --blocks 1,3
```

## Scope

M6E does not implement finite-precision equivalence, cache behavior, physical
placement, topology, allocation rounding, rates, overlap, or latency. The
controlled embedding, convolution, and fixed-routing specializations of
Section 6.8 remain the next Chapter 6 boundary.
