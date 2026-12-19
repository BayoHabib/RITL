# Milestone 3A - exact two-level I/O

This milestone implements the finite optimization model of Chapter 3.1 in *A
Resource Theory of Inference*, revision 1.8. It changes the question from
auditing one M2C movement plan to minimizing payload over every legal trace of
one fixed computation and materialization.

## Fixed instance and boundaries

`IoInstance::from_materialization` builds
`C=(A,V,In,Out,prec,Vsrc,Vobs,s)` from explicit producer and consumer
declarations. It does not infer incidence from execution-value names. Every
payload is strictly positive and each non-source value has one producer.

The canonical boundary conditions are first-class result data:

```text
z0 = (empty, empty, Vsrc)
ZT = {(A,F,B) : Vobs subset B}
```

Capacity `K` is usable fast-store payload after any unrepresented baseline,
allocator reserve, or workspace has already been removed.

## Legal weighted moves

From `z=(D,F,B)` the solver implements exactly four complete-object rules:

- `load v`: copy `v` from backing to fast at cost `s(v)` if it fits;
- `store v`: add a backing replica at cost `s(v)`;
- `drop v`: remove only the fast replica at zero payload cost;
- `compute a`: require all predecessors completed and all inputs in fast,
  then add fresh outputs at zero payload cost if inputs and outputs coexist
  within `K`.

The no-recomputation solver additionally requires `a` not in `D`. The distinct
recomputation solver removes only this guard; repeated deterministic compute
revalidates the same outputs and leaves `D` monotone.

## Exact graph result

The implementation enumerates every state reachable from `z0`, records every
legal directed edge, and then runs Dijkstra over nonnegative payload weights.
`ExactIoResult` returns:

- `Exact<Bytes, IoTraceWitness>` by derived proof;
- exact load and store subtotals;
- every state and move on one shortest path;
- reachable state and edge counts;
- the game model, capacity, and boundary conditions.

`certify_exact_io` binds a finite result to the upstream Core certificate and
materialization fingerprint in the domain
`ritl.exact-io-certificate.v1`. Its identity commits to the model, capacity,
boundaries, graph counts, optimum, and complete path witness.

A caller-provided state bound protects the exponential algorithm. Exceeding it
returns `IoError::ResourceLimit`; no upper bound or heuristic value is relabeled
as exact.

## Atomic feasibility and analytical boundary

`atomic_capacity_threshold` computes
`K_atom=max_a ||In(a) union Out(a)||_s` with all maximizing action witnesses.
For the canonical nondestructive game, `K<K_atom` returns an exact infeasibility
outcome, corresponding to infinite I/O complexity.

`compulsory_traffic_lower_bound` implements the used-source loads plus produced
observed-value stores of Proposition 3.6. Weighted partitions and GEMM bounds
remain M3B analytical certificates; they are not simulated by this graph.

## Conformance example

`examples/io_residual_exact.ritl` encodes Example 3.7 after pre-resident
weights and the main input are removed as baseline:

```text
ritl io-opt examples/io_residual_exact.ritl --plan io_residual_values --capacity "16 MiB" --model no-recomputation
```

The result is `K_atom=16 MiB` and an exact 12 MiB optimum: load the 8 MiB
projection just in time and store the 4 MiB observed output. The reachable
graph has 1,066 states and 4,066 legal edges.
