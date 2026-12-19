# RITL strategy IR — schemas `ritl.strategy.step/1` and `ritl.strategy.pipeline/1`

Research Milestone R2A packages the first complete functional transformation
step. It does not replace the transaction, candidate, proof, or resource
objects; it owns and audits them as one provenance chain.

## Functional boundary

```text
source DataflowGraph fingerprint
    -> immutable rewrite transaction
    -> rebuilt and semantically certified candidate
    -> rebuilt machine-open resource record
    -> output DataflowGraph fingerprint
```

The output fingerprint is the only valid dataflow boundary for a following
step. Names and source positions do not establish compatibility.

## Trace phases

The trace contains exactly three typed events:

1. `proposal-validated`: source dataflow -> transaction;
2. `candidate-rebuilt`: transaction -> applied candidate;
3. `resources-rebuilt`: candidate -> machine-open resource record.

Each event records only the obligations newly closed at that phase. On the
tiny CNN the candidate phase closes 11 obligations and the resource phase
closes 5.

## Obligation ledger

Every obligation introduced by the transaction has one final entry:

```text
Closed { phase, evidence artifact }
Open
```

The audit requires disjoint final closed/open sets whose union is exactly the
initial transaction obligation set. Candidate closure must be a subset of the
final closure, and a resource step cannot reopen an already closed obligation.

This monotonicity applies within one step.

## Pipeline composition

Research Milestone R2B adds an immutable ordered pipeline. Adjacent steps are
composable only when the predecessor's output Dataflow fingerprint is exactly
the successor's source Dataflow fingerprint:

```text
step 0: D0 -> D1
                 D1 == D1
step 1:           D1 -> D2
```

Names, action labels, and graph isomorphism are not substitutes for this
content boundary. Each accepted edge stores the producer step identity,
consumer step identity, and shared Dataflow fingerprint.

An obligation in a pipeline is keyed by `(introducing step ID, obligation)`.
Thus two `Traffic` rebuild obligations introduced by two fusions are distinct
facts even though their enum value is equal. The cumulative closed and open
sets must remain disjoint and cover every scoped entry exactly once.

Pipeline audit begins from the original Execution IR, Materialization IR, and
Dataflow graph. It re-audits the first step, then uses that step's owned
candidate as the source of the next step, recursively through the complete
sequence. Finally it reconstructs the canonical pipeline and identity.

## Inspection

```text
ritl strategy-step examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry declared \
  --declaration tiny_cnn_feature_access \
  --fuse FeatureConv:FeatureRelu:ex_features_linear \
  --name feature_fusion

ritl strategy-pipeline examples/two_fusions_walkthrough.ritl \
  --plan two_fusions_activations --geometry registered \
  --fusions "Conv1:Relu1:ex_z1;Conv2:Relu2:ex_z2" \
  --name two_fusions
```

`strategy_status: partial` means the strategy still carries open physical,
machine, backend, or measurement obligations. It does not weaken the semantic
or machine-open results already closed by nested artifacts.

`pipeline_status: partial` has the same meaning at cumulative scope. R2B
certifies composition and preserves the remaining obligations; it does not
claim that physical traffic, a machine schedule, backend code, or measurements
already exist.

## Heterogeneous steps

Research Milestone R2C adds `StrategyStep::Tiling` beside the original fusion
variant without weakening the common `ritl.strategy.step/1` contract. The
tiling transaction selects one exact-reference binary `add` and a tile count.
Its initial registered rule requires:

- exactly two logical inputs and one output;
- at least two tiles;
- an output coordinate count exactly divisible by the tile count;
- a direct exact-reference source action realizing one semantic `add`.

Application replaces that action by one `tile_add_partial` per equal coordinate
tile and a `tile_add_finalize`. The tile outputs are explicit auxiliary
execution values, slots, and declared materializations. The existing weak
simulation checker verifies one partial for every ordered tile index before
finalization; ordinary provenance is not accepted as a substitute.

Machine-open reconstruction divides the pointwise addition count exactly among
partials. Finalization adds a primitive dependency level but no hidden typed
addition. Whole-container Dataflow boundaries remain a conservative logical
accounting convention for the auxiliary values and are not physical traffic.

```text
ritl strategy-pipeline examples/fusion_tiling_walkthrough.ritl \
  --plan fusion_tiling_values --geometry registered \
  --steps "fuse:Conv:Relu:ex_z;tile:Add:2" \
  --name fusion_then_tiling
```

## Rematerialization step

Research Milestone R2D adds `StrategyStep::Rematerialization`. The initial
rule selects a direct exact-reference ReLU value with one producer and exactly
two consumers. The transaction fixes which consumer retains the original and
which receives a repeated evaluation. It rejects observable values, missing
producer precedence, and any added serialization edge that would create a
cycle.

Application preserves the original ReLU result for the retained branch and
creates a fresh action, execution value, slot, and declared materialization
for the other branch. `RematerializedReference` is a registered weak-summary
rule: it can fire only after the semantic ReLU has completed, and it verifies
the same ordered represented input and numerical map before binding the new
execution result to the same semantic output.

The machine-open record does not hide the tradeoff. For the eight-element
fixture it reports:

```text
added typed work:          {"relu": 8}
added primitive span:     2
added logical boundary:   128 bytes / 2 events
sequential logical peak:  128 bytes -> 128 bytes
```

The boundary ledger is logical action incidence, not physical traffic. A
later placement/movement layer may show a benefit, a loss, or neither.

```text
ritl strategy-pipeline examples/rematerialization_walkthrough.ritl \
  --plan rematerialization_values --geometry registered \
  --steps "remat:Producer:Left:Right:ex_a" \
  --name rematerialize_right
```

## Layout step

Research Milestone R2E adds `StrategyStep::Layout`. The initial rule selects a
materialized rank-2 intermediate and constructs a dense transposed physical
layout:

```text
logical (r,c) -> physical c * rows + r
```

The candidate stores every offset, reconstructs the inverse vector, and emits
one `ConjugatedLayoutAccess` for every read, write, or update relation touching
the selected container. Each record commits to the source Dataflow relation
and the physical map. Encoder and decoder conjugacy are vacuous only because
the initial rule deliberately accepts intermediates rather than semantic
inputs or outputs. The current Dataflow layer contains no physical transfers,
which is recorded explicitly as a zero transfer count rather than interpreted
as zero future machine traffic.

Logical Execution, Materialization, and Dataflow identities remain unchanged.
The layout candidate nevertheless has a distinct content identity through its
transaction, offsets, inverse, conjugated boundary, and proof artifacts.

From R2F onward the common pipeline boundary also carries
`StrategyPhysicalState { layout, placement }`. Layout produces its candidate
identity. A following structural step that expects empty physical state is
rejected even when its logical Dataflow fingerprint happens to match.

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:64:8" \
  --name tile_layout_place
```

## Partition-transfer step

Research Milestone R2H adds `StrategyStep::PartitionTransfer` as an
alternative consumer of a placement. It divides the physical element span
into an equal number of ordered contiguous partitions. The constructor checks
that the partition count is at least two and divides the represented element
count exactly; candidate audit independently reconstructs the offsets and
requires a disjoint complete cover.

The initial path is fixed but fully typed:

```text
store0 --link0--> relay0 --link1--> store1
```

For `partition-transfer:ex_z:2:64:64`, the 48-byte fixture becomes:

```text
partition 0: [ 0, 24)
partition 1: [24, 48)

link0: 48 bytes / 2 messages
link1: 48 bytes / 2 messages
path:  96 aggregate network bytes / 4 hop events
transaction granularity: 24 bytes
```

These partitions belong to the applied physical layout. They are not yet
semantic shards, and they do not modify operator domains or tensor shapes.
Likewise, hop declarations are not a legal timed execution until augmented
precedence and replica episodes are supplied.

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:64:8;partition-transfer:ex_z:2:64:64" \
  --name tile_layout_place_partition_path
```

## Placement step

Research Milestone R2F adds `StrategyStep::Placement`. The initial rule must
consume the exact preceding layout identity and the same selected rank-2
`f64` intermediate. It assigns the physical span to fixed store `store0` using
an explicit capacity and byte offset. The offset must be eight-byte aligned,
and `offset + footprint` must not exceed capacity.

For the layout fixture, `place:ex_z:64:8` creates this checked interval:

```text
store0 capacity:  [0, 64)
placed ex_z:      [8, 56)
footprint:        48 bytes
capacity slack:    8 bytes
```

The placement resource record closes `ResourceLedger`, `Placement`, and
`PerStorePeak` obligations through its transaction/candidate/resource chain.
Links, transfer events, schedules, device binding, backend code, and measured
performance remain open. A placement identity is therefore physical state,
not a claim that data movement has already occurred.

## Transfer step

Research Milestone R2G adds `StrategyStep::Transfer`. It consumes the exact
preceding placement identity and declares one complete-object copy:

```text
store0 --link0 / transfer0--> store1
```

The candidate directly uses the Chapter 2 finite-hierarchy and transfer types.
The source replica retains its checked placement. The destination has its own
capacity, aligned offset, footprint, and end address. The resource artifact
then records:

```text
store0 placed peak:       48 bytes
store1 placed peak:       48 bytes
link0 payload:            48 bytes
link0 messages:            1
transfer events:           1
transaction granularity:  complete object / 48 bytes
```

The physical pipeline boundary becomes
`{ layout, placement, movement }`; a later step cannot forget any of the three
identities. This initial transfer is an untimed declaration. It does not yet
construct augmented precedence, replica lifetimes, a legal timed schedule, a
link service model, or a latency claim.

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:64:8;transfer:ex_z:64:0" \
  --name tile_layout_place_transfer
```

## Transfer-schedule step

Research Milestone R2I adds `StrategyStep::TransferSchedule`. The transaction
consumes the exact complete-object movement identity; the output physical
boundary becomes `{ layout, placement, movement, schedule }`.

The applied candidate builds the Chapter 2 augmented graph, with explicit
`producer -> transfer0 -> consumer` edges, an abstract-unit timed schedule,
and dense replica episodes. The residence validator proves that every local
read has a valid replica and derives the copy genealogy/no-teleportation path.
The resource phase performs the exact per-store event sweep and records
capacity feasibility without turning an overflow into a fabricated legal
placement.

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;transfer:ex_z:128:0;schedule-transfer" \
  --name tile_layout_place_transfer_schedule
```

For this fixture the schedule has makespan 4 abstract units, five replica
episodes, one no-teleportation path, and store peaks of 48 and 96 bytes within
128-byte capacities. No link service rate or physical latency is claimed.

## Partition-transfer-schedule step

Research Milestone R2J adds `StrategyStep::PartitionSchedule`. It consumes an
exact R2H partition-movement identity and produces the schedule component of
the physical pipeline state.

Every `(partition, link)` hop has a dense identity and a unit abstract-time
interval. Hops on the same link cannot overlap; the second link may carry one
fragment while the first link carries the next. Each fragment therefore has
three distinct episodes:

```text
producer -> fragment in store0
         -> hop on link0 -> fragment in relay0
         -> hop on link1 -> fragment in store1 -> consumer
```

The validator requires all fragments locally at the consumer, derives one
three-store no-teleportation genealogy per partition, and sweeps fragment plus
whole-object reservations for each store.

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer" \
  --name tile_layout_place_partition_schedule
```

The fixture produces four timed hops, nine episodes, two genealogy paths, a
makespan of 6 abstract units, and 96/48/96-byte peaks in stores with
128/48/128-byte capacities. No physical link rate is inferred.

## Partition service-model step

Research Milestone R2K adds `StrategyStep::PartitionService`. It consumes the
exact R2J schedule identity and adds a separate `service` identity to the
physical pipeline state. The schedule still records structural order; the
service candidate records an optional modeled duration.

The initial link law is affine and exact:

```text
duration(payload) = startup_numerator / startup_denominator
                  + payload * time_units / payload_bytes
```

Rational arithmetic is checked. Each fragment may start on a link only after
its previous hop and that link's previous exclusive use have completed. The
validator recomputes the duration of every hop, checks link exclusivity and
store-and-forward causality, then gates consumers on completion of all final
hops. The resulting makespan is a model result with provenance `assumption`,
not a measurement.

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer;model-partition-service:1:2:24:1:true" \
  --name tile_layout_place_partition_service
```

For the 24-byte fragments, startup `1/2` plus a `24 bytes / 1 time unit`
payload rate gives duration `3/2` per hop and modeled makespan `15/2`. The R2J
structural makespan remains 6. Store peaks remain 96/48/96 bytes because this
initial common service law preserves the canonical causal event order.

## Calibrated heterogeneous partition service

Research Milestone R2L adds an alternative calibrated form of the partition
service step. Its calibration record is an immutable object with:

```text
label
external evidence SHA-256 commitment
positive sample count
link0 affine law
link1 affine law
evidence source = calibration
```

The CLI encodes each link law as
`startup_numerator,startup_denominator,payload_bytes,time_units,exclusive`:

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer;model-calibrated-partition-service:fixture-r2l:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:1,2,24,1,true:1,4,12,1,true" \
  --name r2l_tiled
```

Here `link0` takes `3/2` and `link1` takes `9/4` per 24-byte fragment. The
tiled modeled makespan is 9, while the structural makespan remains 6. The
calibration identity and evidence commitment appear in the pipeline dump.
Modeled peak residence remains open because unequal rates can change relay
accumulation; R2L does not recycle structural peaks as calibrated results.

## Rational modeled residence

Research Milestone R2M rebuilds residence after applying either an assumed or
calibrated service law. Each whole object or fragment episode has exact
rational boundaries:

```text
reserved_from <= valid_from < released_at
```

The checker requires hop sources and consumer-local fragments to cover their
complete modeled intervals. It then sweeps every rational event boundary per
store, using half-open reservations, and derives exact peaks, peak times, and
capacity feasibility.

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:3:48:128;schedule-partition-transfer;model-calibrated-partition-service:fixture-r2m:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:0,1,16,1,true:0,1,4,1,true" \
  --name r2m_slow_relay
```

The structural three-fragment schedule has makespan 7 and relay peak 32
bytes. The model gives `link0` duration 1 and `link1` duration 4, producing
makespan 16 and relay peak 48/48 bytes at exact times 4 and 5. The resource
record now reports `modeled_peak_residence=closed`.

## Generic finite partition paths

Research Milestone R2N replaces the implicit fixed topology with the
content-addressed `ritl.partition-transfer.path/1` input. Its ordered
destination capacities define a linear path with one more store than links.
The movement candidate generates a dense partition-major event set, while
the schedule and service layers derive their complete arity from that path.

The CLI uses comma-separated destination capacities and pipe-separated link
laws:

```text
ritl strategy-pipeline examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer-path:ex_z:3:three-hop:48,48,128;schedule-partition-transfer;model-calibrated-partition-service-path:fixture-r2n:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:0,1,16,1,true|0,1,8,1,true|0,1,4,1,true" \
  --name r2n_three_hop
```

This creates 3 partitions, 3 links, 4 stores, 9 timed hops, and 3 complete
no-teleportation paths. The structural schedule has makespan 8. Calibrated
durations of 1, 2, and 4 produce modeled makespan 18 and exact modeled peaks
of 48/48 bytes in the two relay stores. The older
`partition-transfer` and two-law `model-calibrated-partition-service` forms
remain valid compatibility interfaces.

## R2 strategy-contract closure

Research Milestone R2O freezes the first strategy contract without pretending
that test coverage is a proof of optimality. The command:

```text
ritl r2-closure
```

constructs `ritl.strategy.r2-closure/1`, audits 35 schema roles against the
frozen manifest, and reports coverage for all ten typed strategy rules. Its
content identity also commits to the cross-milestone invariants, negative
conformance classes, and remaining external boundaries.

The important compatibility rule is now explicit:

```text
same /1 schema       => preserve the frozen R2 representation and audit contract
incompatible change => introduce a new schema version
additive future rule => define and audit its own versioned role
```

R2O specifically rejects physical-path identity substitution and calibrated
service arity that differs from the scheduled hierarchy. Together with the
existing recursive artifact-tampering and pipeline-continuity tests, this
closes the initial R2 linear-path strategy contract. R3 may enumerate and rank
strategies only by constructing valid R2 artifacts; it may not bypass these
audits with opaque mutable graph edits.

## Finite proposal choice spaces

Research Milestone R3A introduces the first search-layer artifact:

```text
ritl.strategy.choice-space/1
```

For one immutable source Dataflow it enumerates all initial fusion triples,
all requested add-tile counts for every action, and a transpose-layout choice
for every container. The finite count is checked against `--max-choices`
before entries are built.

```text
ritl strategy-space examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --tile-counts 2,3 --max-choices 1000 \
  --name r3a_layout_space
```

The fixture has 16 choices. Four are proposal-applicable and carry canonical
R2 transactions; twelve remain present with typed rejection reasons. The
scope is intentionally `transaction-proposal`: an accepted fusion transaction,
for example, has not yet established that the registered applied fusion rule
supports those action intrinsics. That second gate belongs to R3B.

Choice-space identity commits to the source fingerprint, enumeration inputs,
limit, every choice identity, every admitted transaction identity, and every
typed rejection. Independent audit repeats the complete enumeration, so a
ranking or pruning algorithm cannot silently rewrite the candidate family.

## Applied candidate admission

Research Milestone R3B consumes an exact R3A choice space and builds:

```text
ritl.strategy.candidate-space/1
```

For proposal-applicable entries it invokes the same R2 functions used by a
manual strategy pipeline:

```text
transaction
  -> registered application
  -> machine-open resource rebuild
  -> typed StrategyStep composition
```

Every failure records its rule and phase. Every success retains the complete
strategy step. R3A rejections also remain in the output, preserving the exact
enumerated family across both gates.

```text
ritl strategy-candidates examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --tile-counts 2,3 --max-choices 1000 \
  --max-fiber-visits 1000000 --max-memory-states 1000000 \
  --name r3b_layout_candidates
```

The fixture retains 12 proposal rejections, one application rejection, and
three admitted strategy steps. Admission means the existing semantic and
machine-open R2 audits pass under the declared reconstruction limits. It does
not mean that a machine-bound capacity, deadline, numerical budget, or global
optimality statement is certified.

## Analytical feasibility gate

Research Milestone R3C consumes one exact R3B candidate space plus a
content-addressed feasibility policy and builds:

```text
ritl.strategy.feasibility-space/1
```

The initial policy optionally declares an envelope for
`sequential-logical-peak-bytes`. For each admitted R3B step, R3C compares that
envelope only with the exact transformed ledger in the same coordinate. It
also consumes the step's closed `CheckNumericalEquivalence` obligation. The two
axes remain explicit:

```text
capacity:  Admissible | Infeasible | Open
numerical: Admissible | Infeasible | Open

combined:
  Infeasible  if either axis is proved infeasible
  Admissible  if both axes are admitted
  Open        otherwise
```

```text
ritl strategy-feasibility examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --tile-counts 2,3 --max-choices 1000 \
  --max-fiber-visits 1000000 --max-memory-states 1000000 \
  --sequential-logical-capacity-bytes 64 \
  --name r3c_layout_feasibility
```

Earlier proposal and rule rejections remain in the same positions. Omitting
the capacity option does not reject a step: its capacity assessment is `open`.
The initial coordinate is logical, not a claim about GPU memory, cache, or any
other physical store. Ranking remains outside R3C.

## Exact finite I/O analysis

Research Milestone R3D consumes the exact R3C space and a separate
content-addressed I/O policy:

```text
ritl.strategy.io-analysis-policy/1
ritl.strategy.io-analysis-space/1
```

Only R3C `Admissible` entries are analyzed. Earlier rejections and non-admitted
feasibility states remain in place. The policy declares the fast-memory
capacity of a complete-object, no-recomputation logical game plus hard state
and linear-extension limits. This capacity is deliberately independent from
the R3C sequential logical envelope.

For each eligible step:

```text
rebuilt Execution + Materialization + Dataflow
  -> exact finite I/O instance
  -> exact shortest-path optimum | atomic infeasibility | analysis-open
  -> compulsory and global weighted-partition lower bounds
```

```text
ritl strategy-io-analysis examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --tile-counts 2,3 --max-choices 1000 \
  --sequential-logical-capacity-bytes 64 \
  --io-fast-capacity-bytes 1024 \
  --io-max-states 1000000 --io-max-orders 1000000 \
  --name r3d_layout_io
```

The three fixture strategies all have exact optimum 48 bytes and combined
lower bound 48 bytes, so the bound is tight for this declared game. This does
not identify cache traffic, DMA, link payload, latency, energy, or measured
performance. R3D performs no ordering or pruning of candidates.

## Compatible exact Pareto frontier

Research Milestone R3E consumes one exact R3D space and a content-addressed
policy over four exact logical axes:

```text
ritl.strategy.pareto-policy/1
ritl.strategy.pareto-space/1

(sequential logical peak,
 logical boundary payload,
 logical boundary event count,
 exact logical I/O optimum)
```

Only finite exact R3D entries become points. Every other entry remains visible
with an ineligibility reason. Exact vectors carry one compatibility-class
identity and a joint derivation from the same strategy's resource and I/O
evidence. Dominance is strict Pareto dominance: no larger coordinate and at
least one smaller coordinate.

```text
ritl strategy-pareto-analysis examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --tile-counts 2,3 --max-choices 1000 \
  --sequential-logical-capacity-bytes 64 \
  --io-fast-capacity-bytes 1024 \
  --io-max-states 1000000 --io-max-orders 1000000 \
  --name r3e_layout_pareto
```

The fixture frontier contains transpose layout `(48,240,5,48)`. Tiling by two
`(48,528,11,48)` is dominated by layout; tiling by three
`(48,720,15,48)` is dominated by both. All entries remain in the artifact.
This relation is certified only for coordinatewise-nondecreasing objectives
defined on these four logical axes. R3E does not rank predicted performance.

## Separated strategy rankings

Research Milestone R3F layers rankings over R3E without changing its proof
artifact:

```text
ritl.strategy.ranking-policy/1
ritl.strategy.empirical-catalog/1
ritl.strategy.ranking-space/1
```

The initial model is a declared nonnegative weighted sum of the four exact R3E
coordinates. The score computation is deterministic and overflow-checked;
its evidence source is nevertheless `Assumption`, because the choice and
meaning of weights are model inputs. Equal scores share a rank, and digest
order makes the serialized order deterministic.

An empirical catalog is optional. When present, it must cover every eligible
R3E point exactly once and declare a unit, nonzero sample count, and nonzero
SHA-256 commitment to the external measurement evidence. Empirical scores use
`Measurement` provenance and receive their own independent rank/order.

```text
ritl strategy-ranking-analysis examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --tile-counts 2,3 --max-choices 1000 \
  --sequential-logical-capacity-bytes 64 \
  --io-fast-capacity-bytes 1024 \
  --io-max-states 1000000 --io-max-orders 1000000 \
  --model-weights 1,1,1,1 --model-unit logical-score-unit \
  --name r3f_layout_ranking
```

For this fixture the model order is transpose layout (341), tiling by two
(635), then tiling by three (831). The same entries still carry the R3E statuses
`Frontier`, `Dominated`, and `Dominated`. Supplying empirical scores may change
only the empirical order; it never rewrites those statuses or their witnesses.

## Auditable external heuristic scheduling

Research Milestone R3G lets an external engine propose where evaluation effort
should be spent without placing that engine inside the trusted proof boundary:

```text
ritl.strategy.heuristic-policy/1
ritl.strategy.heuristic-proposal/1
ritl.strategy.heuristic-space/1
```

The policy declares an objective label, unit, minimization or maximization
direction, and selection limit. Its claim scope is always
`evaluation-order-only`. A proposal names the external engine, commits to its
external evidence with SHA-256, binds one exact R3F space and policy, and gives
priorities for any nonempty subset of eligible steps. Proposal priorities use
`Assumption` provenance.

RITL rejects duplicates and references to unknown or ineligible steps. It
orders the valid proposal deterministically and retains all source entries:

```text
Selected { heuristic_rank, selection_rank, estimate }
DeferredByBudget { heuristic_rank, estimate }
NotProposed
Ineligible { inherited reason }
```

```text
ritl strategy-heuristic-search examples/layout_walkthrough.ritl \
  --plan layout_values --geometry registered \
  --tile-counts 2,3 --max-choices 1000 \
  --sequential-logical-capacity-bytes 64 \
  --io-fast-capacity-bytes 1024 \
  --model-weights 1,1,1,1 \
  --heuristic-objective external-priority \
  --heuristic-direction min --heuristic-limit 2 \
  --heuristic-engine synthetic-engine/1 \
  --heuristic-evidence 2222222222222222222222222222222222222222222222222222222222222222 \
  --heuristic-scores 8:20,9:10,14:30 \
  --name r3g_layout_search
```

This fixture selects both dominated tilings and defers the exact frontier
layout. That is permitted because a heuristic is allowed to explore a poor
order. The R3G artifact still exposes the inherited `Dominated`/`Frontier`
statuses, exact dominators, model ranks, and `optimality_claim: none`.
