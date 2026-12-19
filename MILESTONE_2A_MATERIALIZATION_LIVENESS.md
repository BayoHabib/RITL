# Milestone 2A — explicit materialization and logical liveness

## The certified boundary

```text
proved Core execution
  -> explicit materialization declaration
  -> MaterializationIr
  -> exact sequential logical-memory theorem
```

The resource layer neither changes execution semantics nor adds bytes to
Semantic IR, Execution IR, slots, or the Core claim hash. A certified resource
result requires a compatible `ExactRefinementCertificate` and emits a distinct
`SequentialLogicalMemoryCertificate` referencing its certificate ID.

## Declared model

`MaterializationIr` represents `M=(V,V_src,V_out,prod,Cons,s)` directly.
`MaterializationId` is independent of `ExecValueId`, `SemanticValueId`, and
`SlotId`; `content: Option<ExecValueId>` is audit metadata only. Consumers are
resolved from explicit `consumed_by` clauses and are never inferred solely
from execution-value reads.

`Bytes(u64)` uses checked addition, multiplication, and exact binary unit
conversion. Accepted source units are only `B`, `KiB`, `MiB`, and `GiB`.
`baseline` is opaque, disjoint, and always reported separately from logical
payload and `total_declared`.

## Completion-cut equations

At an execution order ideal `J`, the implementation computes:

```text
Avail(J) = V_src union {v : prod(v) in J}
L(J)     = {v in Avail(J) : v in V_out or Cons(v) is not a subset of J}
m(J)     = sum s(v), v in L(J)
```

Last-use release and output birth occur at the same completion boundary. No
launch-time reservation, workspace, allocator, alignment, fragmentation,
placement, store hierarchy, traffic, or machine capacity is modeled.

## Bounds and exact optimization

The local theorem is the maximum of initial payload, retained terminal output,
and each action's declared input payload. It is returned as a lower bound with
maximizing witnesses.

The optimizer memoizes order ideals and implements:

```text
F(A) = m(A)
F(J) = min(a enabled at J) max(m(J), F(J union {a}))
```

The implementation reuses the canonical `ritl_analysis::ActionPoset` for
precedence, ideal validation, and structural frontiers; it does not maintain a
second certified DAG model. Each DP state retains all minimizing next actions and one deterministic trace.
Results include state and transition counts plus peak-cut witnesses. The state
representation is `Vec<bool>`, so the API has no 64-action semantic limit. A
configured state limit returns `ResourceLimit`, never a guessed optimum.

Capacity feasibility is global (`F(empty) <= B`). `memory_frontier` is exposed
only as a local diagnostic and is explicitly not a certificate.

## Fingerprints and CLI

`ritl.materialization-plan.v1` hashes the execution candidate fingerprint,
plan contents, and baseline. Resource certificate identity uses the separate
domain `ritl.sequential-logical-memory-certificate.v1`.

```text
ritl materialization-ir FILE --plan NAME
ritl live-profile FILE --plan NAME --execution NAME --trace "A,B,C"
ritl memory-opt FILE --plan NAME
ritl memory-check FILE --plan NAME --capacity "12 MiB"
```

The legacy `liveness` command remains an explicitly nominal dense-unpadded
debug path. It is not used for certified resource results.
