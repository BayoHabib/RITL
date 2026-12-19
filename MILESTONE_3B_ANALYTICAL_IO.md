# Milestone 3B - analytical I/O bounds

This milestone implements Sections 3.1.4-3.1.5 of *A Resource Theory of
Inference*, revision 1.8. These APIs produce theorem-level bounds and audited
constructions. They do not simulate hardware and do not replace M3A's exact
finite state graph.

## Weighted boundary partitions

For an action set `U`, `weighted_block_boundary` computes:

```text
incoming(U) = values consumed in U but not produced in U
outgoing(U) = values produced in U that are observed or consumed outside U
```

Payloads use the materialization's exact byte weights. For a contiguous
partition `P` of one linear extension, `weighted_partition_bound` returns

```text
Phi_K(P) = sum_U [(||incoming(U)|| - K)+ + (||outgoing(U)|| - K)+].
```

The result is a `LowerBound<Bytes>` under explicit complete-object,
no-recomputation, free-packing hypotheses. It is scoped to the declared
compute order. `global_weighted_partition_lower_bound` separately enumerates
all linear extensions and uses segmentation dynamic programming to calculate
the exact right side of Equation 3.1.3. If the configured order limit is hit,
the API returns an error rather than a partial bound.

`combined_io_lower_bound` takes the maximum of the compulsory and structural
bounds. Adding them would double-count transfers and is intentionally absent.

## Classical GEMM

The matrix-product APIs use `Words(u128)`, not `Bytes`:

- classical scalar multiply-accumulate graph;
- every `(i,l,j)` update executes once;
- empty initial fast store;
- `A` and `B` begin in backing;
- `C` ends in backing;
- persistent partial sums may spill/reload but may not be discarded or
  recomputed.

`classical_gemm_io_lower_bound` evaluates the finite integer form

```text
max(3 n^2, ceil(n^3 / sqrt(M) - M)) words
```

without floating-point arithmetic. The rectangular specialization evaluates
`max(Bd + dh + Bh, ceil(Bdh/sqrt(M) - M))`. It deliberately returns only a
lower bound because the book does not claim a matching rectangular
construction without additional aspect-ratio hypotheses.

## Blocked construction and proof roles

For a declared `r >= 1` satisfying `r^2 + 2r <= M`, the output-stationary
construction returns:

```text
p = ceil(n/r)
Q_block = 2 n^2 p + n^2 words
peak = r^2 + 2r words
```

The traffic is exact for that construction. Consequently it is also an upper
bound on the unknown optimum. Both roles are returned independently:

```text
Exact<Words, BlockedGemmWitness>
UpperBound<Words, BlockedGemmWitness>
```

The lower theorem is never promoted to a prediction, and the construction is
never promoted to an exact optimum unless a future proof closes the finite
gap.

## CLI examples

```text
ritl io-partition-bound examples/io_partition_spill.ritl --plan partition_values --capacity "4 B" --max-orders 100
ritl gemm-bound --n 16 --capacity-words 80
```

The first command evaluates all 90 legal orders, reports a 4 B global
structural partition term and the independent 12 B compulsory bound. The fixed
producer-first partition in the unit test reproduces `Phi_4=8 B` exactly. The
second command reports a 768-word lower bound and a 1,280-word blocked upper
bound with `r=8`; this is a certified interval, not an exact optimum.
