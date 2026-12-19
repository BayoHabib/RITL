# Milestone 6F - controlled kernel specializations

This milestone implements Section 6.8 of *A Resource Theory of Inference*,
revision 1.9. Embedding lookup, convolution, and fixed routing specialize the
finite access calculus; none receives an independent resource law.

## Frozen embedding lookup

`embedding_lookup_demand` requires a concrete zero-based index realization.
For sequence length `L`, width `d`, and `u(i)` distinct referenced rows, it
implements Equations 6.68-6.72:

```text
references = Ld
distinct elements = u(i)d
row-element multiplicity = occurrence count of that row
direct gather = (Ld omega, L events)
retain referenced rows = (u(i)d omega, u(i) events, u(i)d omega raw)
```

Without the realization, only `1 <= u(i) <= min(L,V)` is licensed. The API
returns those shape-only bounds and never substitutes an average. Equal-valued
rows remain distinct addresses. Runtime deduplication actions, metadata, and
buffers are not silently included.

## Convolution as an indexed contraction

`indexed_convolution_demand` validates the stride/dilation extent conditions
of Equation 6.73 and implements Equations 6.74-6.78. It reports exact typed
work, weight references/distinct elements/multiplicity, and the exact spatial
fibers of the input access map.

The fiber derivation preserves edges, stride, and dilation rather than using a
uniform reuse factor. A caller-supplied visit limit makes exhaustive finite
fiber construction explicit and returns a resource-limit error instead of a
partial result.

Two lowering candidates remain distinct:

- an indexed view has zero lowering-boundary payload, events, and raw storage;
- materialized im2col allocates `B Ho Wo kappa` input words, then contributes
  two whole-traversal crossings and two events at the lowering boundary.

Materialized padding, synthesized constants, and skipped padded operations are
not assumed.

## Fixed routing

`fixed_routing_demand` requires an explicit duplicate-free relation between
zero-based tokens and experts. It implements Equations 6.79-6.85:

- exact token degrees, expert loads, active token/expert counts, and route count;
- exact multiply/add work for unweighted expert-output combination;
- X/W references, distinct elements, and multiplicities;
- exact dispatch and return payloads;
- `2G` tokenwise events.

The degree vectors have a caller-supplied size limit. For expert packing, the
projection `2|E+|` is exact, but the complete candidate record stays `Open`
until permutation actions, metadata, packed buffers, and token-order
restoration are supplied. The expert-load vector is machine-open geometry, not
a network topology or elapsed-time result.

## Proposition 6.21

Each API freezes the realization, operation convention, materialization,
boundary, retention policy, and event partition needed by the controlled-
specialization principle. Changing gather retention, convolution lowering, or
route packing changes the candidate identity.

## CLI

```text
ritl embedding-demand --table-rows 8 --width 4 --scalar-bytes 2 --indices 2,5,2,2,7
ritl convolution-demand --batch 1 --input-channels 1 --input-height 5 --input-width 5 --output-channels 2 --output-height 3 --output-width 3 --kernel-height 2 --kernel-width 2 --stride-height 1 --stride-width 1 --dilation-height 2 --dilation-width 2 --input-bytes 2 --max-fiber-visits 1000
ritl routing-demand --tokens 4 --experts 3 --input-width 2 --output-width 3 --input-bytes 2 --output-bytes 4 --max-degree-entries 100 --routes 0:0,0:1,1:1,3:1
```

## Scope

M6F introduces no cache misses, padding candidate, physical store, network
route, service rate, allocator rounding, or elapsed time. Together with the
formal Section 6.9 audit already implemented in M6B, this completes the planned
Chapter 6 machine-open specialization layer. Chapter 5 typed machine binding
is the next dependency boundary.
