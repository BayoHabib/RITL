# Milestone 4A - complete implementation records

This milestone implements Definitions 4.1-4.2, Equation 4.1.1, Figure 4.1,
and the reconstruction map of Table 4.1 from *A Resource Theory of Inference*,
revision 1.8. It supplies the generic record and certificate envelope. The
concrete transformation proofs belong to M4B.

## Declared record

`DeclaredImplementationRecord` aggregates typed references to:

- semantic target and input domain;
- execution system;
- materialization and operation-count convention;
- hierarchy signature, boundary placements, compute/transfer requirements,
  and residence plan when movement is modeled;
- reservation, workspace, allocation, concurrency, and renewable-resource
  requirements;
- a machine-open assignment schema or machine-bound timed family;
- proof and quantitative resource ledgers;
- an optional exact constructed-plan ledger.

Absence is explicit. Movement uses `NotModeled { rationale }`, and each
resource requirement uses `NotApplicable { rationale }`. These states validate
the record itself but do not satisfy a claim that requires the omitted
component.

The declaration fingerprint excludes ledgers. Every quantitative statement
cites that fingerprint, its unit, one of the seven classifications required by
Definition 4.2, its evidence source, and a derivation artifact. The complete
record fingerprint then commits to declarations and ledgers. This avoids a
circular hash while making declaration changes invalidate stale results.

## Machine-open boundary and exact plan ledger

A machine-open record may contain symbolic supply requirements. It cannot
contain a numerical makespan, numerical augmented weighted span, or
`ExactPlanLedger`. The latter is admitted only for a machine-bound record and
stores the exact vector

```text
(F, (Q_e), (N_e), (M_h^max), C_max).
```

Payload and message maps must use the same link keys. This ledger is exact for
one fully specified constructed plan; it is not the lower-bound vector from
Chapter 3.2.

## Transformation reconstruction

`required_rebuild_components` is the executable form of Table 4.1. Multiple
classes take the union of their obligations. For example, structural plus
storage requires:

```text
actions, materializations, work, traffic, messages, workspace,
footprint, critical path
```

`certify_transformation` then requires:

1. every declared precondition has a nonzero proof artifact;
2. source and result share the semantic target and input domain;
3. declarations actually changed;
4. a fresh semantic certificate proves transformed safety and an error upper
   bound no larger than the budget;
5. the transformed proof ledger contains that certificate;
6. every Table 4.1 field is marked rebuilt;
7. the transformed record contains a resource or exact-plan ledger;
8. affected quantitative coordinates do not reuse source derivation artifacts.

The resulting content-addressed certificate commits to both complete records,
both declaration identities, the transformation classes, preconditions,
semantic certificate, and rebuild manifest.

## CLI

```text
ritl transformation-rebuild-map --classes structural,storage
```

This command audits the Table 4.1 union. It does not claim that a concrete
structural or storage transformation has been proved.

## Scope

M4A validates record completeness and supplied proof-artifact wiring. It does
not itself establish transition composition, index-space factorization,
rematerialization legality, layout conjugacy, or numerical error propagation.
Those positive checkers are M4B. Transformation graphs, Pareto pruning, and
decision sandwiches remain M4C.
