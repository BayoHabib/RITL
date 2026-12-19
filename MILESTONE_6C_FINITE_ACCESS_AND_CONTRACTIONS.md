# Milestone 6C - finite access calculus and dense contractions

This milestone implements Sections 6.3-6.5 of *A Resource Theory of
Inference*, revision 1.9. It derives exact machine-open geometry from explicit
finite maps and declared candidate plans.

## Finite access relations

`FiniteAccessRelation` stores:

- one explicit finite iteration domain;
- one finite tensor index space;
- named operand slots with read/write roles;
- one total access-map image for every operand and iteration point.

`analyze_finite_access_relation` computes Definition 6.8's reference count,
distinct-element count, and multiplicity support. It checks Proposition 6.9:

```text
references = sum of multiplicities
distinct = size of nonzero multiplicity support
distinct <= references
```

Iteration and tensor coordinates use a zero-based Rust carrier; only their
finite map structure and cardinalities implement the book's `[n]` convention.
Duplicate domain points, duplicate operand slots, non-total maps, rank
mismatches, and out-of-range images are rejected.

`aggregate_finite_typed_work` implements Equation 6.17 for a fixed primitive
multiset at every explicit iteration point. It does not average a
data-dependent branch.

## Logical events

`LogicalEventPartition` groups a finite multiset of logical element copies.
`certify_event_repartition` implements Proposition 6.12:

- regrouping the same copies preserves payload;
- event count becomes the number of new blocks;
- retransmitting a copy increases payload by its carried width;
- one logical element cannot silently change carried width.

These groups are not packets, cache transactions, DMA commands, or physical
contiguity claims.

## Conformance examples

`broadcast_affine_ledger` reproduces Example 6.10. For `B=4`, `H=3`, and
two-byte X, bias, and Y elements:

```text
X:    R=12, U=12, multiplicity=1
beta: R=12, U=3,  multiplicity=4
Y:    R=12, U=12, multiplicity=1
F_add=12
Q_once=54 bytes
```

`sliding_stencil_ledgers(6, 2)` reproduces Example 6.14:

```text
12 input references, 6 distinct inputs, 4 outputs, 8 additions
S: payload=20 B, events=2, raw=8 B
L: payload=32 B, events=8
```

The raw peak of L is not asserted because Equation 6.30 reports only its
payload and event count.

## Dense contractions

`dense_contraction_demand` implements Equations 6.32-6.33. It keeps
multiplication and addition coordinates separate, derives exact access
multiplicities, and returns compulsory payload as a lower bound under explicit
complete-copy/no-recomputation/cut hypotheses.

`tiled_contraction_ledgers` implements Proposition 6.15 for divisible tile
dimensions, common word width, one event per complete tile crossing, no double
buffering, and increasing reduction order. It returns exact output-stationary
O and weight-stationary-group G ledgers without selecting a hardware.

Example 6.16 is reproduced exactly:

```text
shape (R,D,H) = (256,256,512)
tiles (r,d,h) = (32,64,64)
(p,q,s) = (8,8,4)
F_multiply = 33,554,432
F_add      = 33,423,360
Braw       = 16 KiB
O          = 3,407,872 B, 576 events
G          = 3,145,728 B, 736 events
```

G saves 256 KiB of declared payload but creates 160 additional events. Their
payload/event Pareto relation is therefore `Crossed`; no latency ordering
follows before Chapter 5 binding.

## CLI

```text
ritl access-affine --batch 4 --width 3 --x-bytes 2 --bias-bytes 2 --y-bytes 2
ritl stencil-demand --n 6 --scalar-bytes 2
ritl contraction-ledger --rows 256 --reduction 256 --columns 512 --row-tile 32 --reduction-tile 64 --column-tile 64 --scalar-bytes 2
```

## Scope

The derivators feed the revision 1.9 formal record layer but do not yet build a
complete `KernelDemandExtraction` automatically from RITL source. Pointwise
maps, reductions, layer normalization, composition, attention, embedding,
convolution, and fixed routing remain later Chapter 6 milestones.
