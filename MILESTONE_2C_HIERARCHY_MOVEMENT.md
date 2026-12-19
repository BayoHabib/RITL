# Milestone 2C — memory hierarchy and data movement

This milestone implements the declared-plan model of Chapter 2.2 from *A
Resource Theory of Inference*, revision 1.8. It adds location and movement
downstream of Core execution, materialization, and one-store reservation. It
does not change any of those earlier meanings or certificate identities.

## Model boundary

The public API keeps the following objects distinct:

```text
ExecutionGraph + MaterializationIr
    -> FiniteMemoryHierarchy(stores, directed links)
    -> PlacedAugmentedExecution(compute placements, transfers, boundaries)
    -> AugmentedTimedSchedule
    -> ReplicaEpisode(reserved interval, valid interval, origin)
    -> LocallyLegalResidencePlan
```

`StoreId`, `LinkId`, `TransferId`, and `ReplicaEpisodeId` are independent
identities. A transfer is a complete-object copy action, never a hidden side
effect of a compute action. Multi-hop routes are sequences of causally valid
transfer actions.

## Reservation is not validity

A replica episode stores both `[reserved_from, released_at)` and
`[valid_from, released_at)`. The destination of a transfer may be reserved at
launch, but its content becomes valid only at copy completion. The local
legality checker requires:

- every compute input to remain valid in the compute store throughout the
  complete declared action interval;
- every materialized output to have a compute-origin episode in that store;
- every transfer source to remain valid throughout the copy and exactly one
  destination episode to be born at completion;
- every retained output to remain valid in its observation store through the
  terminal observation event.

The resulting `NoTeleportationCertificate` reconstructs a time-respecting
directed transfer route from an initial or producer store to each remote
consumer. Replica birth/release events also expose the exact conservation
identity of Proposition 2.29.

## Storewise capacity and traffic

`check_storewise_capacity` performs the exact finite-event sweep of the
declared free-packing model. Baseline, compute workspace, and reserved replica
payload are separate terms for every store. Feasibility requires every store
peak to fit its own usable capacity; aggregate capacity is reported only as a
necessary check.

`declared_link_traffic` is an exact complete-object payload identity for the
declared transfer plan. It deliberately excludes protocol headers, retries,
cache overfetch, and physical bus encoding. `store_cut_traffic_bound` applies
the distinct-value entering-cut lower bound only when immutable complete
copies, no in-flight representation change, and no internal recomputation are
explicitly declared.

## Affine isolated-transfer model

`AffineIsolatedLinkModel` records a rational startup time, rational payload
rate, evidence provenance, and whether a directed link is exclusive. Transfer
durations use exact rational arithmetic. `validate_affine_transfer_schedule`
checks each declared duration and rejects overlap on exclusive links.
`store_and_forward_propagation_bound`, `augmented_timing_lower_bound`, and
`analyze_hidden_transfer` implement Propositions 2.31–2.33 with their distinct
lower-bound/exact-identity result roles and explicit isolation hypotheses. The
affine law is a model approximation; an exact result means exact relative to
that declared model, not a universal hardware measurement or full-request
latency.

## CLI conformance example

The certified `examples/reservation_chain.ritl` model can place producer `A`
in host store `H`, consumer `B` in device store `G`, and copy `mu` explicitly:

```text
ritl hierarchy-check examples/reservation_chain.ritl --plan chain_values --stores "H=20 B,G=20 B" --links "H_to_G=H>G" --affine "H_to_G=1@3@1@exclusive" --placements "A=H,B=G" --starts "A=0,B=5" --durations "A=2,B=3" --transfers "X_mu=mu@H_to_G@2@5" --precedence "A<X_mu,X_mu<B" --observe "mv@G" --observation-time "8" --episodes "mu@H@0@2@5@compute:A;mu@G@2@5@8@copy:X_mu;mv@G@5@8@retained@compute:B" --cut "G"
```

The result proves local legality, reconstructs `H -> G`, reports store peaks
of 6 B and 14 B, establishes exact declared link traffic of 6 B, and closes
the entering-cut lower bound at 6 B. The CLI also prints a deterministic
`ritl.hierarchy-movement-plan.v1` fingerprint downstream from the compatible
Core certificate and materialization fingerprint.

## Explicit exclusions

This milestone audits one declared movement plan. It does not minimize I/O
over alternative legal executions, model recomputation games, cache lines,
packetization, coherence, multicast, collectives, streaming, stochastic
congestion, or concurrent requests. Exact I/O minimization begins at M3A.
