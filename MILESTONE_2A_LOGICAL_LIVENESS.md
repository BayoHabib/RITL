# Milestone 2A — Materialization and logical liveness

> Historical prototype note: the accepted explicit-source design supersedes
> the auto-derived builder described below. See
> `MILESTONE_2A_MATERIALIZATION_LIVENESS.md`. Certified results never infer
> consumers or footprints solely from `ExecValueId`.

## Goal

Milestone 2A begins the resource layers described in Chapter 2 without
weakening or reinterpreting the Core 0.1 correctness boundary:

```text
Execution IR -> Materialization IR -> Logical Liveness
```

It deliberately stops before buffer reservation and physical capacity.

## Materialization instance

For one execution poset, `ritl-materialization` represents the declared tuple

```text
M = (V, V_src, V_out, prod, Cons, s)
```

where each materialized object records:

- a debug-only `UncertifiedMaterializedValueId` distinct from `ExecValueId`;
- its associated execution value;
- whether it is available at the initial cut;
- whether it must remain through the terminal cut;
- its unique producing action, unless it is a source;
- the complete set of actions that read it;
- a non-negative declared footprint in bytes.

The builder derives incidence from explicit Execution IR reads and effects. It
rejects inconsistent identifiers, implicit call inputs, source objects with a
producer, non-source objects without exactly one producer, and any producer
which does not precede all consumers. Unused `exec_value` declarations are not
silently charged.

## Declared footprints

`uncertified_from_execution_incidence` accepts one `u128` footprint per execution
value. `uncertified_dense_unpadded` is a named debug construction for nominal
dense tensors:

```text
s(v) = element_bytes(v) * product(shape(v))
```

It is not a general layout or capacity claim. It excludes padding, alignment,
allocator metadata, hidden workspace, fragmentation, paging, compression,
aliasing savings, and an external baseline.

## Exact live sets

For an order ideal `J` of completed actions, an object is available when it is
a source or its producer belongs to `J`. It is live exactly when it is
available and either terminally retained or has an incomplete consumer.

The API returns both the ordered live-object identifiers and the checked sum
of their declared footprints. Non-ideal completed sets are rejected.

## Trace profiles and exact recurrence

For a complete admissible trace, the implementation evaluates the live payload
at the initial cut and after every action completion. Last-use release and
output birth are one atomic boundary update.

The minimum sequential peak uses the exact recurrence over order ideals:

```text
F(A) = m(A)
F(J) = min over enabled a of max(m(J), F(J union {a}))
```

The result contains:

- the exact minimum logical peak;
- a deterministic optimal trace witness;
- its complete cut profile;
- the number of memoized order ideals;
- the local lower bound from initial payload, retained outputs, and action
  input sets.

## Safety boundary

The library equations are structural and remain useful for auditing an
execution poset. The CLI does not present an unsafe structural trace as a
resource optimization: `ritl liveness` first requires the exact Core slot
safety checker to succeed.

## Conformance case

With the abstract footprints from the textbook's projected residual example,
the tests reproduce:

| Trace | Live-payload profile | Peak |
|---|---|---:|
| Projection early | `0, 8, 16, 16, 12, 4, 4` | 16 |
| Projection late | `0, 8, 8, 4, 12, 4, 4` | 12 |

The dynamic program visits 10 ideals, returns the late trace, and matches the
12-unit local lower bound.

## Exclusions and next boundary

Milestone 2A does not prove that logical payload equals allocated memory. The
next milestone must introduce an explicit reservation policy before discussing
physical capacity, legal reuse, fixed addresses, stores, or movement.
