# Milestone 6D - pointwise maps, normalization, and composition

This milestone implements Sections 6.6-6.6.2 of *A Resource Theory of
Inference*, revision 1.9. All results remain candidate-relative and
machine-open.

## Pointwise maps and row reductions

`pointwise_typed_work` implements Equation 6.41. Given `|I|` output points
and a fixed per-point typed primitive vector `c`, every coordinate is exactly
`|I| c_f`. The API rejects an empty primitive name and reports arithmetic
overflow rather than wrapping.

`row_reduction_demand` implements Equation 6.42. For `R` rows of width `D`,
both supported association schemes perform exactly `R(D-1)` primitive
applications:

- an increasing left fold has local primitive depth `D-1`;
- an order-preserving balanced tree has depth `ceil(log2 D)`.

The balanced tree is accepted only when the candidate and numerical contract
explicitly permit reassociation. Primitive dependency depth is not reported as
elapsed time.

## Two-pass layer normalization

`two_pass_layer_normalization_demand` implements Equations 6.43-6.45 using
increasing left-fold sums. For an `R x D` input:

```text
F_add   = R(3D-1)
F_sub   = 2RD
F_mul   = R(3D+2)
F_rsqrt = R
```

The exact access ledger reports `3RD` input references over `RD` distinct
input elements. Gamma and beta each have `RD` references over `D` distinct
elements, and the output has `RD` writes.

Two explicit input-residence candidates preserve the book's distinction:

```text
Lrow:    input payload RD*omega,  R events, retain one D-element row
Lstream: input payload 3RD*omega, 3R events, retain no complete row
```

Parameter and output crossings are common excluded terms in this comparison.
Scalar-statistics storage remains open instead of being guessed.

## Materialized and fused composition

`certify_materialized_fused_composition` implements Proposition 6.17 and
Equations 6.46-6.47. It requires nonzero refinement, primitive-occurrence, and
numerical-order certificates. Typed work adds coordinatewise. Removing an
intermediate of payload `q_Z` subtracts `q_Z` from both the forward and reverse
materialized payloads, for `2q_Z` eliminated directed payload in aggregate.

Fusion changes allocation lifetimes and primitive chains. Consequently the
fused raw peak and fused chain-demand set are returned as `OpenResult` values
with explicit rebuild obligations. They are never reconstructed from scalar
aggregate records. The certificate contains no machine binding.

## CLI

```text
ritl pointwise-work --points 8 --coordinate multiply --per-point 3
ritl row-reduction --rows 2 --width 8 --association balanced --reassociation-permitted true
ritl layernorm-demand --rows 2 --width 4 --scalar-bytes 2
ritl kernel-compose --coordinate add --work-a 10 --work-b 6 --forward-payload 100 --reverse-payload 80 --intermediate-bytes 20
```

## Scope

M6D does not implement attention, embedding lookup, convolution, or fixed
routing. It introduces no cache behavior, physical traffic, allocation
rounding, service rate, overlap, or latency prediction.
