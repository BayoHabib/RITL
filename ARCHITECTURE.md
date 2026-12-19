# RITL Rust architecture — through Research Milestone R4F

The workspace mirrors the normative Core separation.

```text
                         +------------------+
source ----------------->| ritl-syntax      |
                         | lexer / AST      |
                         | parser           |
                         +--------+---------+
                                  |
                                  v
                         +------------------+
                         | ritl-hir         |
                         | names / shapes   |
                         | canonical attrs  |
                         +--------+---------+
                                  |
                    +-------------+-------------+
                    |                           |
                    v                           v
          +--------------------+       +--------------------+
          | ritl-semantics     |       | execution HIR      |
          | Semantic IR G_S    |       +---------+----------+
          | producer / DAG     |                 |
          | PureDetTotal       |                 |
          +---------+----------+                 |
                    |                            |
                    +------------+---------------+
                                 v
                       +--------------------+
                       | ritl-execution     |
                       | Execution IR G_E   |
                       | Pre / Eff / slots  |
                       | prec = TC(E_prec)  |
                       | Psi_E evidence +   |
                       | registered rules   |
                       +---------+----------+
                                 |
                      +----------+----------+
                      |                     |
                      v                     v
             +----------------+    +----------------+
             | ritl-analysis  |    | ritl-proof     |
             | safety         |    | proof claims   |
             | trace count    |    | construction   |
             | diamonds       |    | certificates   |
             | confluence     |    | weak BFS       |
             | critical path  |    +----------------+
             | typed results  |
             +----------------+
                      |
                      v
             +----------------------+
             | ritl-materialization |
             | value incidence      |
             | logical live sets    |
             | exact sequential DP  |
             | timed reservations   |
             | arena allocation     |
             | hierarchy/movement   |
             +----------------------+
                      |
                      v
             +----------------------+
             | ritl-io              |
             | z = (D,F,B)          |
             | load/store/drop      |
             | exact shortest path  |
             | analytical bounds    |
             +----------------------+
                      |
                      v
             +----------------------+
             | ritl-bounds          |
             | resource-time        |
             | work/span + service  |
             | Roofline / messages  |
             +----------------------+
                      |
                      v
             +----------------------+
             | ritl-transform       |
             | complete records     |
             | proof/resource log   |
             | rebuild certificates |
             | concrete checkers    |
             | graph / decisions    |
             +----------------------+
                      |
                      v
             +----------------------+
             | ritl-kernel-demand   |
             | machine-open records |
             | field certificates   |
             | access/contractions  |
             | Chapter 6 r1.9       |
             +----------------------+
                      |
                      v
             +----------------------+
             | ritl-numerics        |
             | complete rho record  |
             | three-state NCert    |
             | Chapter 6 rebuild    |
             | Chapter 7 r2.6       |
             +----------------------+

             +----------------------+
             | ritl-dataflow        |
             | HIR declarations +   |
             | derives from G_E + M |
             | logical containers   |
             | rewrite projection   |
             | ritl.dataflow/1      |
             +----------------------+
```

`ritl-diagnostics` is shared infrastructure. `ritl-cli` orchestrates public APIs and contains no theorem logic.

## Logical dataflow boundary

Research Milestone R1A introduces `ritl-dataflow` as a derived view over an
existing `ExecutionGraph` and `MaterializationIr`. A container is tied to an
execution value and may be tied to one declared materialization. An access is
tied to an action and carries a typed read/write/update rule, a logical subset,
an affine reindexing map, multiplicity, a parallel domain, and source
provenance. Regions preserve existing action identities and primitive
precedence.

The initial lowering is deliberately conservative: action arguments and
effects become whole-container boundary accesses. It does not infer convolution
fibres, cache traffic, loads, stores, addresses, devices, or latency. Finer
geometry enters only through checked source declarations or registered kernel
lowerings. Execution and materialization fingerprints prevent a dataflow graph
from being reused after either upstream object changes.

Research Milestone R1B refines selected whole-container relations through a
registry rather than heuristics. The grouped NCHW convolution rule derives its
eight-dimensional iteration space and affine input/weight/output maps from the
checked action attributes and tensor signatures. Stride and dilation become
affine coefficients; padding becomes a negative offset plus an in-bounds guard,
so implicit zeros are not container accesses. The elementwise ReLU rule derives
an identity map. During every audit, the registered relation is reconstructed
and compared structurally; a modified coefficient or inconsistent convolution
configuration is rejected. The relation still denotes logical access only and
does not create a physical transfer event.

The source-level `dataflow` form targets an existing execution and names each
refined action/value boundary explicitly. HIR resolves the endpoints, lowers
finite domain extents, canonicalizes affine maps, rejects nonlinear products,
and checks map rank and read/write incidence. Its lowering starts from the
conservative graph and replaces only named relations. The declaration label
and normalized relation receive separate content identities; audit recomputes
the relation identity to catch stale or modified geometry. These identities
are provenance and integrity records, not mathematical proof certificates.

Research Milestone R1C adds a canonical adapter above `DataflowGraph` rather
than a second source of truth. It materializes actions, logical stores, and
accesses as distinct typed nodes, and read/write incidence as directed arcs.
Primitive precedence remains distinguishable from data incidence. The adapter
is tied to the source graph fingerprint and can be rederived exactly during an
audit. DOT is only a deterministic visualization of this projection. The next
strategy layer must consume this immutable view and emit a complete rebuilt
candidate plus invalidation obligations.

Research Milestone R1D places that first immutable strategy object in
`ritl-transform`. The transaction references R1C node identities and the
source dataflow fingerprint. Its constructor checks only source-local fusion
applicability; it does not edit either source IR. The manifest reuses the
existing Chapter 4 transformation-class closure and separately records
retained and invalidated compiler artifacts. Semantic composition, numerical
equivalence, every downstream artifact, and every required quantitative
component stay open until a new candidate is constructed and independently
audited. Transaction identity covers the operation, selection, witnesses,
classes, manifest, and obligations.

Research Milestone R1E applies only the registered `conv2d` + `relu` rule. It
constructs a new Execution IR quotient in which both old actions map to one
fused action, removes their private intermediate value and slot, and preserves
all external precedence. It then reconstructs materialization and registered
dataflow geometry from the new execution rather than editing derived graphs.
The fused action has an exact two-operator summary checked by the existing weak
forward-simulation engine, and the rebuilt execution must separately pass slot
safety. These proofs close semantic composition and exact-reference numerical
equivalence. They do not close resource, schedule, machine, backend, or
measurement obligations; consequently the result is a certified candidate,
not yet a complete realization strategy.

Research Milestone R1F derives a separate machine-open resource record from
both the source and R1E candidate. Registered action rules produce typed
primitive counts and local primitive dependency depths. Existing precedence
analysis then derives an abstract critical path, while materialization analysis
independently recomputes the exact sequential completion-cut peak. A declared
whole-container action-incidence convention groups logical boundary events and
payloads; it does not reinterpret dataflow fibres as physical transfers.

The rebuilt resource artifact may contain open coordinates. R1F closes the
fresh-artifact, work, span, critical-path, and logical peak-residence rebuilds,
but leaves traffic, messages, workspace, full footprint, overlap, and makespan
open. This is deliberate: logical event count is not message count, logical
payload is not physical traffic, and primitive span is not elapsed time.

Research Milestone R2A makes the R1 vertical slice one functional strategy
object. A `ritl.strategy.step/1` owns its audited transaction, transformed
candidate, and resource reconstruction. Its trace has three typed phases whose
artifact output is the next phase's input. The step's source is the transaction
dataflow fingerprint and its output is the transformed dataflow fingerprint,
so a later pipeline can require exact boundary equality instead of matching
names.

Every transaction obligation appears exactly once in the step ledger. Closed
entries cite the candidate or resource artifact and the phase that discharged
them; unresolved entries remain `Open`. Closure is monotone within a step and
the union of final closed and open sets must equal the initial transaction set.

Research Milestone R2B composes those objects in
`ritl.strategy.pipeline/1`. Every edge requires byte-for-byte equality of the
content fingerprint at the predecessor output and successor input. Obligations
are lifted to `(introducing step ID, obligation)` keys, so equal reconstruction
kinds introduced for different candidates cannot collapse in a set. Audit
walks forward from the original source objects and recursively reconstructs
each nested R1/R2A chain before accepting the canonical cumulative identity.
The initial R2B two-step fixture applies both independent `conv2d` + `relu`
fusions; heterogeneous transformation pipelines were the next boundary.

Research Milestone R2C crosses that boundary with a second applied rule. An
`add` tiling transaction expands one direct action into registered partial
actions and a finalize action. The rebuilt graph owns its auxiliary values,
slots, precedences, and materializations; safety and weak simulation are
rederived over that graph. The tile auxiliary invariant is therefore part of
the proof artifact rather than an informal interpretation of action names.

`StrategyPipeline` now stores a typed sum of fusion and tiling steps. During
audit, each variant invokes its own canonical constructor and resource audit,
then exposes one common Execution/Materialization/Dataflow output triple to the
next step. Exact Dataflow fingerprint equality remains the composition law.
The first heterogeneous fixture fuses `Conv + ReLU`, then tiles the following
pointwise `Add` into two equal coordinate pieces.

Research Milestone R2D adds `StrategyStep::Rematerialization`. Its initial
registered rule duplicates a pure direct-reference ReLU result used by exactly
two consumers. One consumer retains the original value; a newly serialized
ReLU action produces a distinct execution value for the other. The source
semantic operator is not duplicated: `RematerializedReference` proves that
the repeated execution realizes the already represented semantic output.

Resource reconstruction counts the repeated ReLU and the extra logical input
and output boundary events. It independently recomputes span, critical path,
and exact sequential liveness, while physical traffic and machine time remain
open until placement and machine declarations exist.

Research Milestone R2E adds a physical-layout overlay without changing the
logical Dataflow identity. The initial `TransposeLayout` rule targets one
materialized rank-2 intermediate and enumerates the dense mapping
`(row,column) -> column * rows + row`. Validation checks every offset is
unique, reconstructs the complete inverse vector, and binds every logical
producer/consumer access to the same physical-map identity.

The applied candidate reruns logical safety and weak simulation, then invokes
the Chapter 4 state-conjugacy checker. Its resource record proves that work,
primitive span, logical boundary incidence, and exact logical liveness remain
unchanged. Physical span uses named element units and is not reinterpreted as
bytes, addresses, transfers, or machine placement.

Research Milestone R2F extends every pipeline edge with
`StrategyPhysicalState { layout, placement }`. A layout produces its candidate
identity; the initial placement rule consumes that exact identity and produces
a placement identity. Logical Dataflow equality remains independently
mandatory. Consequently a structural step cannot silently discard layout or
placement merely because its logical graph is unchanged.

The initial placement is deliberately narrow: one fixed store named `store0`,
one materialized rank-2 `f64` intermediate, an explicit byte capacity, and an
eight-byte-aligned offset. Its candidate records exact footprint and end
offset; its resource artifact closes the per-store peak and capacity slack.
No link, route, transfer event, cache behavior, device binding, or latency is
inferred. Those are the R2G boundary.

Research Milestone R2G crosses only the declaration/accounting part of that
boundary. `StrategyPhysicalState` gains a separate movement identity. A
`TransferPlacement` step consumes the exact layout and placement identities,
then owns the Chapter 2 objects for two stores, one directed link, and one
complete-object transfer. Its logical Execution, Materialization, and Dataflow
objects remain unchanged.

The movement resource record derives one payload and one message from the one
declared transfer, plus exact occupied bytes for both store replicas. The link
has `affine_model: None`: augmented precedence, replica episodes, timed
schedules, rates, overlap, device binding, and latency are not silently
created. R2I connects the complete-object declaration to those Chapter 2
validation objects; partition-fragment timing was the R2J boundary closed
below.

Research Milestone R2H adds an alternative movement candidate from the same
placement boundary. It partitions the flattened physical element span, after
layout, into ordered contiguous byte intervals. Construction proves that the
intervals are nonempty, disjoint, adjacent, and cover the full footprint
exactly. This is intentionally distinct from partitioning a semantic tensor
axis or changing the logical Dataflow graph.

Every partition owns two hop declarations over
`store0 -> relay0 -> store1`. Resource reconstruction distinguishes 48 bytes
on each link from 96 aggregate bytes across the two-hop path, and distinguishes
two 24-byte messages per link from one 48-byte complete-object message. The
partition candidate still has no augmented precedence, replica lifetime,
timed interval, or service-rate model; those remain obligations for the
partitioned R2J path.

Research Milestone R2I closes that structural-time boundary for the
complete-object R2G path. `ScheduleTransfer` consumes the exact movement
identity and constructs a `PlacedAugmentedExecution`. Producer ancestors are
placed in `store0`; the transferred value's consumers and descendants are
placed in `store1`. Any other materialized value crossing this cut is rejected
because no transfer for it was declared.

The scheduler gives every compute action and the transfer one abstract unit,
then enforces `producer -> transfer0 -> each consumer`. Replica episodes are
created for initial, compute, and copy origins and checked by
`validate_residence_plan`; `check_storewise_capacity` independently reports
the resulting peak in every store. The physical pipeline state is now
`{layout, placement, movement, schedule}`. No affine link model is invented,
so the makespan is a constructed structural schedule, not machine time.

Research Milestone R2J adds a separate fragment-aware scheduling model for the
R2H path. A `FragmentResidenceSubject` cannot be confused with the Chapter 2
complete-object identity: it contains both the materialization and physical
partition index. Each partition follows two dense timed hop events and three
episodes, from producer storage through `relay0` to `store1`.

The canonical schedule serializes events on each directed link and overlaps
different links in store-and-forward fashion. Its validator checks interval
shape, link non-overlap, source availability for each hop, all-fragment
availability for consumers, terminal observations, and complete three-store
genealogy. Capacity sweeping includes the other whole materializations, so a
fragment schedule cannot hide output-buffer overlap. R2J still assigns one
abstract unit per hop; optional service laws and calibrated timing begin at
R2K.

Research Milestone R2K adds a separate service-model overlay after the R2J
schedule. A `ModelPartitionService` transaction consumes the exact schedule
identity, and `AppliedPartitionServiceCandidate` attaches an
`AffineIsolatedLinkModel` to each link. The initial law is shared by the two
links and has exact rational form:

```text
duration(payload) = startup + payload * time_units / payload_bytes
```

The candidate reconstructs hop intervals from the producer completion,
fragment order, link availability, and previous-hop completion. It validates
every modeled duration against the declared law, preserves store-and-forward
causality, and enforces same-link non-overlap when the model declares the link
exclusive. Consumer compute is then delayed until all destination fragments
arrive, yielding an exact rational modeled makespan.

This overlay does not reinterpret structural time as hardware time. Its
provenance is always `EvidenceSource::Assumption`, its resource dump says
`modeled-not-measured`, and machine binding and measurement obligations remain
open. `StrategyPhysicalState` therefore carries separate `schedule` and
`service` identities. R2L is the boundary for heterogeneous per-link laws and
identified calibration evidence.

Research Milestone R2L introduces
`PartitionServiceCalibration` as a content-addressed artifact independent of
the schedule and modeled candidate. It contains a human label, a nonzero
SHA-256 commitment to external calibration evidence, a positive sample count,
and one dense `AffineIsolatedLinkModel` per scheduled link. All models in this
artifact carry `EvidenceSource::Calibration`; the raw measurements are not
embedded or relabeled as proofs.

`ModelCalibratedPartitionService` consumes both the R2J schedule identity and
the calibration identity. Application recursively audits both objects,
requires exact agreement with the scheduled link set, and then uses each
link's own startup, rate, and exclusivity fields. The resulting service
candidate remains a separate physical-state identity and exposes its
calibration by identity and evidence commitment.

Heterogeneous timing invalidates one convenience that was sound in the common
R2K model: relay residence peaks cannot generally be copied from the
structural unit schedule. A slow downstream link may accumulate several
fragments. R2L therefore closes modeled timing but leaves `PeakResidence`
open, reports `modeled_peak_residence=open`, and publishes no calibrated store
peak. R2M rebuilds those episodes and capacity peaks over rational event time.

Research Milestone R2M makes modeled residence a first-class part of
`AppliedPartitionServiceCandidate`. `ModeledFragmentReplicaEpisode` uses
`RationalTime` for reservation, validity, and finite release boundaries, while
retained values keep an explicit unbounded end. Fragment subjects remain
distinct from whole materialization identities.

Episode construction follows the modeled compute and hop intervals rather
than converting the R2J unit schedule. Every hop must be covered by a valid
source fragment for its full interval; every modeled consumer must have all
fragments locally for its full compute interval; retained terminal values must
cover the modeled observation boundary.

The capacity sweep builds the finite ordered set of all rational reservation,
validity, release, zero, and observation times. At each boundary it sums
half-open reservations independently per store and records exact peak bytes
and every rational peak time. `PartitionServiceResources` now closes
`PeakResidence` from this result for both assumed and calibrated models.

This exposes timing-dependent buffering. In the R2M fixture, R2J's unit
schedule pipelines three fragments with a 32-byte relay peak. A calibrated
downstream duration of four units lets all three 16-byte fragments coexist in
the relay, giving an exact 48-byte peak at times 4 and 5.

Research Milestone R2N lifts the remaining fixed two-link topology
restriction. `PartitionPhysicalPath` is a content-addressed input carrying a
nonempty label and an ordered capacity for every destination store. A path of
`N` links deterministically expands to stores `0..=N`, links `0..N`, and dense
partition-major events:

```text
event_id = partition_index * N + hop_index
link[h]: store[h] -> store[h + 1]
```

The first `N - 1` destinations are relays and the last is the consumer store.
Every downstream component derives arity from this hierarchy: resource
ledgers, unit schedules, fragment genealogy, calibration compatibility,
service intervals, final-hop compute gates, rational residence, and all-store
capacity sweeps. The legacy two-hop constructors remain adapters to the same
generic application path, preserving existing schemas and callers.

The R2N fixture constructs four stores and nine events for three fragments.
Its calibrated link durations are 1, 2, and 4. The structural schedule has
makespan 8; the modeled schedule has makespan 18 and exact 48-byte peaks in
both 48-byte relay stores.

Research Milestone R2O adds a closure layer above individual artifacts. Its
`R2ClosureAudit` is not another strategy step and does not mutate a pipeline.
It is a content-addressed implementation-contract record whose inputs are:

```text
35 frozen schema roles
10 StrategyStepKind coverage entries
10 cross-milestone invariants
5 negative-conformance classes
4 explicitly open external boundaries
```

The schema manifest compares the constants compiled into every R2 artifact
against independent frozen literals. Missing, duplicated, unexpected, changed,
or milestone-relabeled roles fail the audit. Reusing one shared
`ritl.strategy.step/1` schema is explicit: each of its ten typed roles is
audited independently.

The closure also records positive test evidence and the rejection boundary
for every rule. Dedicated R2O fixtures prove that a transaction-bound physical
path cannot be substituted and that a calibration with two laws cannot model
a scheduled three-link path. Existing recursive audit tests cover stale
transactions, candidates, resources, steps, pipelines, and logical/physical
boundary discontinuity.

The closure identity commits to the complete manifest and audit claims. A
future incompatible representation change must use a new schema identifier;
an additive new version or strategy rule remains possible. R3 consumes this
frozen boundary to define auditable search spaces and pruning decisions.

Research Milestone R3A adds the first such search object without mutating or
applying the source graph. `StrategyChoiceSpace` binds one exact Dataflow
fingerprint and deterministically enumerates:

```text
Fusion choices:  |A| * (|A| - 1) * |V|
Tiling choices:  |A| * |requested tile counts|
Layout choices:  |V|
```

The count is computed in checked `u128` arithmetic and compared with a caller
supplied hard limit before allocation. Repeated tiling counts are rejected so
that one logical choice cannot appear twice under different positions.

Every `StrategyChoiceEntry` contains the typed choice and one of two results:

```text
Applicable(Box<RewriteTransaction>)
Rejected(RewriteTransactionError)
```

Here `Applicable` has the explicit scope `TransactionProposal`. It means that
the frozen R2 proposal constructor accepted the structural preconditions. It
does not mean that the rule-specific application, semantic proof, numerical
admission, resource reconstruction, or machine performance has passed.

The audit reruns the appropriate proposal constructor for every entry, audits
every admitted transaction, and reconstructs the entire space from its label,
source, tile counts, and limit. Consequently a search heuristic may select
from the recorded admitted subset, but it cannot erase rejected alternatives
or manufacture an admission result. R3B adds the distinct applied-candidate
gate described below.

Research Milestone R3B consumes that exact choice-space identity together with
the source Execution, Materialization, Dataflow, and Semantic target. It keeps
one `StrategyCandidateEntry` for every R3A entry and classifies it as:

```text
ProposalRejected(RewriteTransactionError)
RuleRejected { kind, stage, error }
Admitted(Box<StrategyStep>)
```

Proposal rejections are copied without reinterpretation. For every proposed
transaction, R3B dispatches by typed choice to the existing R2 application,
resource, and step constructors. `RuleRejected.stage` distinguishes
`Application`, `ResourceRebuild`, and `StepComposition`; an admitted entry is
therefore a complete R2 step rather than a partially built graph.

The candidate-space identity commits to the source choice space, execution,
materialization, semantic target, resource limits, source-choice identity of
every entry, admitted step identities, and all rejection evidence. Audit
repeats the entire two-gate construction. This is intentionally still a flat
one-step family: it neither chains candidates into search trees nor compares
their costs.

The fixture exposes why the gates must remain separate. Structural incidence
makes `add -> relu` a valid fusion transaction, but the registered applied
fusion rule accepts only `conv2d -> relu`; R3B retains that application-stage
failure. Two add tilings and one transpose layout complete all R2 audits and
are admitted.

Research Milestone R3C consumes that exact R3B identity through a separate
content-addressed feasibility policy and produces:

```text
ritl.strategy.feasibility-space/1
```

Every earlier rejection remains positional and unchanged. Every admitted step
receives two independent assessments. The capacity assessment compares the
step's exact transformed sequential logical peak with an optional envelope in
the same coordinate. A missing envelope is `open`; `required > envelope` is a
proof of infeasibility only for that declared logical coordinate. It is not a
device-memory statement. The numerical assessment consumes the step's audited
`CheckNumericalEquivalence` closure and evidence identity.

The combined status is `infeasible` if either axis has a proof of failure,
`admissible` only if both axes have positive evidence, and `open` otherwise.
The audit reconstructs R3A, R3B, the policy, every comparison, and the complete
R3C space. R3C performs no ranking or Pareto pruning.

Research Milestone R3D introduces a second, independently declared capacity:
the usable fast capacity of the Chapter 3.1 logical two-level game. It is not
inferred from R3C's sequential logical envelope. For every R3C-admissible step,
R3D binds the exact output Execution, Materialization, and Dataflow identities,
projects a complete-object I/O instance, and produces:

```text
ritl.strategy.io-analysis-space/1
```

The exact no-recomputation solver explores the complete reachable finite state
graph under an explicit state limit. A capacity below the atomic action
footprint yields exact `+infinity`; exhausting the exploration limit yields
`analysis-open`, never a guessed optimum. On finite cases, the proof retains
the shortest trace and load/store payload.

The analytical branch exhaustively evaluates the global weighted-partition
lower bound under an explicit linear-extension limit and combines it with
compulsory traffic by maximum. Both branches consume the same instance,
capacity, and complete-object/no-recomputation hypotheses. R3D evidence binds
the step, all projected identities, both witnesses, the reachable graph, and
the policy. Full audit reconstructs R3A through R3D. Logical I/O is not
physical traffic; the following R3E boundary adds compatible exact comparison.

Research Milestone R3E consumes one exact R3D space and produces:

```text
ritl.strategy.pareto-space/1
```

The policy freezes four minimization coordinates:

```text
sequential-logical-peak-bytes
logical-boundary-payload-bytes
logical-boundary-event-count
exact-logical-io-optimum-bytes
```

Only finite exact R3D results are eligible. The compatibility identity binds
the semantic target, all upstream spaces and policies, the logical boundary
convention, and the axis schema. Thus vectors derived under another capacity,
game, semantic family, accounting convention, or feasibility policy cannot be
compared accidentally.

A candidate dominates another only when all four exact coordinates are no
larger and at least one is strictly smaller. Each vector commits jointly to
the same step's resource ledger and I/O evidence. Dominated entries are marked,
not deleted, and retain every dominator identity. R3E therefore preserves
minimizers only for objectives separately known to be coordinatewise
nondecreasing functions of exactly these logical axes. It makes no statement
about latency, energy, physical traffic, or an objective containing open
coordinates.

Research Milestone R3F consumes that immutable R3E artifact and produces:

```text
ritl.strategy.ranking-policy/1
ritl.strategy.empirical-catalog/1       (optional)
ritl.strategy.ranking-space/1
```

The model policy declares four nonnegative weights and a result unit. Its
weighted sum is evaluated with checked integer arithmetic over the four exact
R3E coordinates. The calculation is reproducible, but its provenance is
`Assumption`: the weights do not turn logical coordinates into measured
latency or establish a new dominance theorem.

An optional empirical catalog is a distinct, complete mapping from every R3E
point identity to an observed scalar. It records a nonzero sample count, unit,
and SHA-256 commitment to evidence kept outside the artifact. These values use
`Measurement` provenance. Model ranks and empirical ranks are independently
sorted with deterministic tie handling.

Every R3F entry retains its source R3E entry, exact Pareto status, and all
dominator identities. Consequently, even an empirical order opposite to the
logical frontier cannot promote a dominated point to `Frontier` or erase a
proof witness. Full audit recursively reconstructs R3A through R3E before
recomputing both R3F orders.

Research Milestone R3G consumes that audited R3F artifact and produces:

```text
ritl.strategy.heuristic-policy/1
ritl.strategy.heuristic-proposal/1
ritl.strategy.heuristic-space/1
```

The policy makes the heuristic's objective name, unit, direction, selection
limit, and `evaluation-order-only` scope explicit. The proposal binds the
exact R3F space and policy to a named external engine, a SHA-256 evidence
commitment, and a partial finite map from eligible step identities to integer
priorities. Priorities have `Assumption` provenance; RITL checks their
structure and use but does not claim to prove the external computation that
produced them.

The evaluator orders proposed steps deterministically by declared direction,
priority, and digest, then applies the selection limit. Every R3F entry remains
in the output. Eligible points become `Selected`, `DeferredByBudget`, or
`NotProposed`; inherited ineligible entries remain ineligible. Each point also
retains its exact Pareto status and dominators plus model and optional
empirical ranks.

This permits arbitrary external search implementations while preventing them
from deleting inconvenient alternatives or presenting their preferred order
as proof. The recursive audit reconstructs R3A through R3F, validates the
proposal against exact eligible identities, and independently recomputes the
R3G schedule.

Research Milestone R4A adds a separate late-backend crate and three artifacts:

```text
ritl-backend-triton
ritl.backend.triton.implementation/1
ritl.backend.triton.binding/1
ritl.backend.triton.registry/1
```

A Triton implementation is only a trusted declaration of module, entry point,
source commitment, and logical ABI convention. A binding may target one action
or a canonical set of actions, but every action must belong to the exact
Execution graph and be explicitly covered by an exact semantic-refinement
certificate. This prevents action names or source strings from replacing the
candidate and proof identities.

The logical boundary is reconstructed rather than supplied by the backend:
inputs are values read by the fragment and not produced inside it; outputs are
produced values consumed outside the fragment or decoded as observations.
Intermediate values wholly internal to a multi-action fragment are omitted.
The boundary identity commits to the target identity and ordered value sets.

The binding deliberately contains three different states:

```text
semantic target evidence = DerivedProof or ExternalProof
backend refinement       = Open
compiler evidence        = Absent
```

Thus registry membership proves neither that the declared Triton code realizes
the target nor that it compiles. The backend-neutral target fingerprint is
separate from the Triton implementation identity, preserving the option to
bind another backend to the same certified target.

Research Milestone R4B adds the first generated-source path:

```text
exact tiled-add certificate + canonical target + block/warp policy
                              |
                              v
          ritl.backend.triton.generated-source/1
                              +
          ritl.backend.triton.binding/1
                              |
                              v
          ritl.backend.triton.tile-add-lowering/1
```

The recognizer accepts only a complete weak-simulation family with ordered
`TileAddPartial` summaries and one matching `TileAddFinalize`. It independently
checks the two-input/one-output boundary, the finalizer incidence, equal tensor
signatures, supported element type, nonzero shape product, and explicit
power-of-two block/warp policy. Generation is deterministic: the source hash
commits to the exact Python bytes, while the lowering identity also commits to
the target and policy.

The generated kernel follows a masked one-dimensional add shape. Regenerating
the source is an integrity audit, not a translation proof. Consequently R4B
retains `backend_refinement = Open`, `translation_validation = Open`, and
`compiler_evidence = Absent`. Compiler inspection is the R4C boundary.

Research Milestone R4C adds an external compiler-evidence envelope:

```text
R4B lowering + raw JSON report + exact compiler artifact bytes
                             |
                             v
          ritl.backend.triton.compiler-report/1
```

The importer first re-audits the exact semantic certificate and regenerates
the R4B source. It then verifies the report schema, source hash, kernel name,
block/warp specialization, toolchain/target declarations, required backend
binary stage, safe relative artifact paths, byte lengths, and SHA-256 digests.
The report identity commits to all of those fields and the raw report bytes.

This is compiler-reported evidence, not a semantic theorem. It records
`compiler_evidence = Imported` while retaining `backend_refinement = Open` and
`translation_validation = Open`. Hardware execution and measurement belong to
R4D.

Research Milestone R4D adds an immutable measurement envelope:

```text
R4C compiler report + machine + harness + inputs + raw timing samples
                                  |
                                  v
             ritl.backend.triton.benchmark-report/1
```

The importer reconstructs R4B and R4C before accepting a benchmark. It checks
machine/compiler compatibility, exact launch specialization, logical size,
timing protocol, nonzero commitments, positive raw samples, and the separate
finite output-validation record. It derives min, an exact median interval, and
max without floating-point aggregation.

Execution and timing are empirical observations. Therefore R4D records
`Measurement` and `Observed`, but keeps backend refinement and translation
validation open. A finite passed validation set is not a universal proof.

Research Milestone R4E adds a comparative envelope:

```text
distinct R4D reports + exact shared compatibility context
                              |
                              v
        ritl.backend.triton.benchmark-campaign/1
```

Every entry retains its lowering, compiler report, benchmark report, launch
specialization, exact integer order statistics, and empirical rank. Campaign
construction rejects duplicate lowerings, failed or absent finite validation,
and any change to the compiler environment, machine, kernel, logical size,
input/harness commitments, or timing protocol. The compatibility record and
complete campaign are independently content-addressed and reconstructible.

Ranking is an order over the compatible observations only. It cannot alter
semantic proof status, analytical resource bounds, or R3 Pareto witnesses, and
it deliberately carries no global-optimality claim. The repository campaign
uses synthetic records; supported-hardware collection and the R3 empirical
catalog bridge remain later boundaries.

Research Milestone R4F adds an explicitly untrusted collection process:

```text
exact R4B source bytes
       |
       v
external Python collector -- compiler artifacts + raw benchmark JSON
       |
       v
R4C/R4D Rust import and reconstruction -- R4E compatible campaign
```

The collector cannot mint a RITL evidence identity. It records environment,
artifacts, deterministic input/harness commitments, finite output comparison,
and raw timings, but the Rust importers still recompute all accepted hashes
and relationships. A failed preflight produces no report.

R4F also freezes a scope distinction needed before R3 integration. The two
entries in an R4E campaign are backend specializations of the same certified
fragment. R3 empirical observations are keyed by distinct complete strategy
steps and require exact coverage. Therefore a campaign rank cannot be copied
directly into R3. A later bridge must bind a measured whole-strategy boundary,
or define and justify another common objective, before constructing the R3
empirical catalog.

## Numerical admission boundary

Milestone 7A consumes a certified machine-open Chapter 6 extraction. It keeps
the six realization fields `(Rep, Conv, Prim, Exc, Eval, Pack)` explicit,
checks single-valued finite lookups, commutation evidence, and extractor-map
totality, and audits both branches of the Chapter 7 admission interface.

The resource branch computes the mandatory rebuild closure from changed
realization fields and a coverage-certified extractor dependency manifest.
Required coordinates need fresh Chapter 6 derivations;
retained coordinates need equality/dependency evidence and are compared with
the reference record. The numerical branch reports exactly `certified`,
`rejected`, or `open`. A proved upper bound above tolerance is `open` unless a
separate witness proves an actual violation.

Milestone 7B adds a representation-specific module below that generic gate.
`FiniteBinarySystem` derives its four scale parameters exactly, and local laws
are selected from certified reachable exact-result envelopes. Underflow, FTZ,
overflow, infinity, saturation, NaN, and traps remain distinct branches; no
exceptional outcome is forced into an unrestricted multiplicative error term.

Milestone 7C makes evaluation structure numerical state. A reduction tree has
a content identity and determines every leaf depth and the rounded height used
by its error certificate. Separate multiply-add and FMA are different maps,
and the mixed-precision theorem consumes an audited tree plus explicit domain,
embedding, product-sum, and reference-result evidence.

Milestone 7D makes quantization metadata part of both the numerical and
physical records. An `AffineQuantizer` includes its code interval, decoded
scale, zero point, tie rule, saturation endpoints, and unused-pattern
declaration. Block certificates validate a complete contiguous coordinate
partition and derive coordinate, `Lp`-power, and `Linf` bounds without a
distributional assumption. The structure-of-arrays footprint independently
derives dense-code bytes, metadata offsets, internal/tail padding, and boundary
event maps; equal aligned sizes do not identify equal layouts or event plans.

Milestone 7E separates four numerical roles that cannot be merged into one
error constant: representation distortion, conditioning of the exact problem,
algorithmic forward/backward stability, and observation sensitivity. The
continuous-observer path composes constants only after checking compatible
reachable sets and norm identities. The discontinuous path instead checks a
strict state-error-versus-boundary-radius inequality. For top-one, the exact
`Linf` radius is half the unique logit margin; failure of the strict inequality
is `Open`, not evidence of a label change.

Milestone 7F routes controlled specializations through three different proof
branches. Structural reconstruction can prove decoded identity while still
invalidating packing and decoder resource fields. Pruning and lossy compression
produce norm-qualified representation distortion. Online attention keeps the
exact-map score/value sensitivity separate from a three-component recurrent
algorithmic defect. Every online block carries its reachable tube, local-error
vector, sensitivity matrix, exponential domain, and exceptional policies; the
final reciprocal is unavailable until a strict positive normalizer bound is
proved.

Milestone 7G closes the executable Chapter 7 conformance inventory. Its
closure record links Exercises 7.1-7.11 to exact executable checks or
cross-milestone dossiers and marks the numerical API ready to freeze. This is
an implementation audit, not a proof of unrestricted real-domain suprema.
General-domain theorems continue to consume proof artifacts, machine-relative
legality and performance wait for Chapter 5 binding, and stateful or dynamic
candidates remain a Chapter 8-and-later concern.

## Precedence-only timing boundary

`ritl-analysis` implements the weighted action-poset calculation of Chapter 1:

```text
ExecutionGraph + positive abstract ActionDuration
    -> PrecedenceTiming(earliest starts, critical chain, exact span)
    -> SchedulingSlack(target, latest starts, per-action slack)
```

The result assumes unlimited overlap and no conflicts, as in Theorem 1.37. It
does not add timed transitions, resources, bandwidth, contention, or hardware
latency to `ExecutionGraph`. Those remain distinct later-layer objects.

The same crate owns the dependency-light mathematical-result vocabulary. A
logical status (`Exact`, `LowerBound`, `UpperBound`, `Interval`, `Open`) and an
evidence source are independent axes; downstream crates reuse these types.

## Typed semantic intrinsic boundary

The Core semantic registry includes the Figure 1.1 rules for ordered rank-2
`matmul(X, W)` and rank-1 broadcast `bias_add(U, b)`. Their checks consume only
logical tensor signatures. The execution registry reuses the same occurrence
checker for direct-reference actions, so typing is not duplicated and neither
registry introduces storage, kernels, placement, or schedule into Semantic IR.

## Materialization and logical-liveness boundary

Milestone 2A adds a resource-facing IR after Execution IR rather than inserting
storage meaning into Core values or slots:

```text
Core certificate + ExecutionGraph
    -> explicit MaterializationIr(V, V_src, V_out, prod, Cons, s, B0)
    -> ExactLiveSet(J)
    -> SequentialMemoryOptimum
    -> SequentialLogicalMemoryCertificate
```

Each materialized object has an independent `MaterializationId`, an optional
audit binding to `ExecValueId`, a declared `Bytes(u64)` footprint, optional producer, complete consumer set,
and source/output-retention flags. These fields come from the separate source
declaration; consumers are not inferred from `ExecValueId`. Construction
validates resolution and precedence consistency.

The exact recurrence memoizes order ideals and returns minimizing actions, an
optimal trace, peak witnesses, and exploration counts. Certified CLI paths
require compatible Core refinement evidence. `uncertified_dense_unpadded` remains an
explicit nominal debug choice, not a physical-capacity theorem.

`ritl-analysis::ActionPoset` is the shared precedence/order-ideal abstraction
used by both Core structural analysis and the strict materialization DP.

Milestone 2A itself does not introduce those physical objects. Milestone 2B
adds them downstream without changing the 2A logical definitions.

## Timed reservation and allocation boundary

```text
MaterializationIr + TimedSchedule
    -> TimedLogicalProfile
    -> ReservationPolicy + WorkspaceRequirement
    -> ReservationProfile
    -> FixedAddressAllocation
    -> optional InPlaceReuseCertificate
```

`TimedLogicalProfile` remains a statement about recoverability at atomic
completion cuts. `ReservationProfile` is a separate physical policy object;
workspace intervals are counted only in its augmented load. Fixed offsets add
a third geometric constraint and therefore report a constructed upper bound
unless the equal-positive-footprint interval-coloring theorem closes the gap.

Reuse is not inferred from liveness. `certify_last_use_reuse` requires a final
consumer at the output-birth cut, size and layout compatibility, proof-grade
alias-correct action evidence, and address non-interference with all other
relevant values. Launch-time overlap is rejected by this certificate API.

No type in this layer names a physical store, route, transfer, replica,
bandwidth, or machine service rate; those belong to M2C and later milestones.

## Hierarchy and movement boundary

Milestone 2C remains inside `ritl-materialization` because it places and moves
declared materialized content; it does not reinterpret Core slots or semantic
values:

```text
ExecutionGraph + MaterializationIr
    -> FiniteMemoryHierarchy
    -> PlacedAugmentedExecution
    -> AugmentedTimedSchedule
    -> LocallyLegalResidencePlan
       + NoTeleportationCertificate
       + StorewiseCapacityCheck
       + DeclaredTrafficProfile / StoreCutTrafficBound
       + optional AffineScheduleCertificate
```

The reservation interval of a replica is a capacity fact. Its valid interval
is a content-access fact. A transfer completion creates validity in its
destination without destroying the source; a move is represented by a copy
followed by source release. Store capacity is never pooled across stores.

The affine link object is an explicitly declared isolated-transfer model with
provenance. Exact rational arithmetic makes its duration check exact relative
to the model, while documentation continues to classify the law itself as an
approximation. M3A will change the question from auditing this one movement
plan to minimizing I/O over a legal state graph.

`ritl.hierarchy-movement-plan.v1` hashes the downstream hierarchy, placement,
schedule, residence, baseline, and workspace declaration together with the
materialization fingerprint. It references the existing identity chain and
does not mutate any Core target, candidate, claim, or proof certificate.

## Exact I/O optimization boundary

Milestone 3A moves to a separate `ritl-io` crate because its question differs
from the M2C audit:

```text
ExecutionGraph + MaterializationIr + usable fast capacity K
    -> IoInstance(A,V,In,Out,prec,Vsrc,Vobs,s)
    -> reachable Gamma_K with legal weighted moves
    -> ExactIoOutcome
       = Exact<Bytes, IoTraceWitness> + graph statistics
       | exact atomic-capacity infeasibility
```

The canonical boundary is explicit: sources start only in the unbounded
backing store, the fast store starts empty, every action must execute, and
observed values must finish in backing. `load` and `store` pay the complete
value size; `drop` and `compute` pay zero payload. Compute is nondestructive,
so all inputs and newly created outputs coexist. Consequently
`K_atom=max_a ||In(a) union Out(a)||_s` is an exact feasibility threshold.

`exact_io_no_recomputation` and `exact_io_with_recomputation` are distinct
APIs. The second permits an already completed deterministic action to fire
again and revalidate its outputs; it does not silently alter the first game.
The solver materializes the entire reachable finite graph before Dijkstra and
returns an explicit resource-limit error if the graph exceeds the caller's
bound. M3B adds analytical partition and GEMM certificates without
reclassifying them as state-graph simulation.

Milestone 3B now provides that analytical sublayer inside `ritl-io`:

```text
IoInstance + K + one linear extension/partition
    -> LowerBound<Bytes> = Phi_K(P)

IoInstance + K + exhaustive linear-extension limit
    -> LowerBound<Bytes> = min_order max_partition Phi_K(P)

Classical scalar GEMM(n,M words)
    -> LowerBound<Words> from compulsory and Loomis-Whitney terms
    -> Exact<Words> traffic of one blocked construction
    -> UpperBound<Words> on the optimum
```

The analytical search reports a limit error if not every linear extension was
examined. GEMM records its classical execute-once accumulator model, backing
boundaries, and scalar-word unit explicitly. No word count is silently
converted to bytes or elapsed time. Rectangular GEMM currently has only the
book's lower bound because the cited section explicitly withholds a matching
upper bound without aspect-ratio hypotheses.

## Universal time-bound boundary

Milestone 3C is a separate `ritl-bounds` crate. It consumes fixed action
durations, certified demand volumes, and declared hard service envelopes; it
does not add timing or hardware semantics to Core Execution IR.

```text
fixed actions + renewable capacity region
    -> LowerBound<Time> from critical span and support directions

ExecutionGraph + ActionDuration + p identical processors
    -> work/span LowerBound<Time>
    -> Brent-Graham UpperBound<Time> for work-conserving list schedules

fixed operations/payload + hard rate caps
    -> Roofline LowerBound<Time> + UpperBound<operation rate>
```

Storage residence has its own integral API because a retained tensor can
outlive its creating action. Likewise, independent duplex directions and one
shared half-duplex service are different enum variants: the first takes a
maximum of directional times, the second sums payload before dividing by the
aggregate rate. Joint-frontier APIs retain each plan's compatible demand
vector. Message startup is accepted only as occupied lane service; propagation
delay belongs on dependency paths.

All arithmetic is exact and dimensioned at the public boundary. These APIs
produce impossibility certificates and service envelopes, not scheduler
predictions, stochastic tails, or claims of attainability.

## Complete-record and rebuild boundary

Milestone 4A adds `ritl-transform` after the resource-specific layers. It
aggregates immutable fingerprints without collapsing the referenced object
types:

```text
semantic target + domain + execution + materialization
  + operation convention + movement/placement/residence
  + reservation/workspace/allocation/concurrency/renewable requirements
  + execution family + proof ledger + resource ledger
    -> DeclaredImplementationRecord
```

`declaration_fingerprint` excludes derived ledgers so quantitative statements
can cite it without circularity. The complete record fingerprint includes both
ledgers and an optional exact constructed-plan vector. Changing any declaration
therefore makes old quantitative entries stale instead of silently carrying
them forward.

Transformation certification starts with the generic M4A envelope. It requires the same
semantic target and input domain, proved preconditions, a fresh safe semantic
certificate within tolerance, all reconstruction fields selected by Table
4.1, and new derivation artifacts for affected coordinates. The transformation
certificate commits to both record identities and the rebuild manifest.

M4B adds five concrete checker modules without weakening that envelope:

```text
fusion     -> cover quotient + transition composition + rebuilt plan ledger
tiling     -> finite reconstruction + stencil ledger + reassociation outcome
rematerialization -> pure deterministic substitution + rebuilt traffic
layout     -> injective offsets + whole-boundary state conjugacy + packing
numerical  -> reachable-domain Lipschitz upper bound + budget assessment
```

Exact ledgers and semantic certificates use `Exact` or `UpperBound` as
appropriate. Hardware service estimates use `ModelApproximation`, so model
predictions cannot be mistaken for mathematical bounds.

M4C adds the deterministic graph and decision layer. A graph-level declaration
fingerprint fixes every comparability coordinate before nodes enter the graph.
Each node combines one admissible complete record, one feasible fully specified
plan, and one jointly attained exact resource vector. Edges carry semantic and
resource proof ledgers. Pareto pruning consumes only vectors with the same axis
schema and a monotonicity artifact; interval dominance uses the stronger
upper-versus-lower sufficient test.

Decision sandwiches keep a whole-family lower bound separate from an exact
constructed-plan upper endpoint. Deadline rejection, plan certification, and
the undecided gap are distinct enum outcomes. This layer is deterministic and
does not introduce stochastic arrivals, percentile objectives, or measurements
as theorem evidence.

## Machine-open kernel-demand boundary

Milestones 6A-6B follow the master dependency order by extracting Chapter 6
demand before Chapter 5 supply binding. The opening API retains the vector:

```text
(persistent parameters, typed operations, primitive depth,
 raw working storage, abstract-boundary payload, event count)
```

These vectors contain no physical capacity, allocation quantum, service rate,
achieved overlap, cache measurement, deadline, or latency. Equal intensity is
therefore insufficient to order candidates by time.

Revision 1.9 defines the extraction map and complete machine-open tuple. The
normative carrier is now:

```text
(K, pi, Bdry, Acct)
    -> MachineOpenKernelDemandRecord
       + KernelDemandCertificate
```

The record retains augmented actions and precedence, materialization and
abstract boundary identities, per-action typed demand, individual unrounded
allocations, reservation witnesses, logical event partitions, required modes,
the numerical contract, and provenance. Its audit requires a field certificate
with status, unit, hypotheses, derivation/witness, and evidence source for every
reported work, allocation, payload, and event-count coordinate. The historical
revision 1.8 `KernelDemandDraft` remains domain-separated and explicitly
`SpecMissing`; it is not an alias for the new record.

Milestone 6C adds two replayable derivation layers inside the same crate:

```text
explicit finite iteration domain + total operand access maps
    -> references + distinct elements + multiplicity support

fixed contraction shape + divisible tiles + declared event convention
    -> exact typed work + raw tiles + candidate-relative payload/events
```

The first layer intentionally stops before residence and traffic. The second
adds a concrete residence/event plan and can therefore report exact logical
crossings. Neither introduces a cache, allocation quantum, physical
transaction, service time, or configured machine.

Milestone 6D extends this machine-open derivation boundary:

```text
fixed per-point primitive vector -> exact coordinatewise work
row shape + permitted association -> work + symbolic primitive depth
two-pass normalization plan -> typed work + accesses + input residence ledger
certified materialized pair -> fused work + directed-payload identities
```

The fusion result deliberately keeps raw peak and primitive-chain demand
`Open`: both depend on rebuilt allocation lifetimes and augmented precedence.
The numerical-order certificate is a required input, and no symbolic depth is
silently interpreted as time.

Milestone 6E composes those derivators into fixed-shape attention without
creating an operator-specific resource law:

```text
fixed attention shape + operation convention
    -> exact work + Q/K/P/V access identities
    -> Amat and Arow boundary/store ledgers

nonempty key-block partition + exact-real assumptions
    -> Aonline work + events + raw workspace
    -> real-arithmetic invariant witness
```

External-tensor and score/probability boundaries are distinct enum values.
The online witness explicitly denies a finite-precision equivalence claim, and
all candidate ledgers remain free of machine capacity, topology, rates, and
time.

Milestone 6F closes the planned controlled-specialization layer:

```text
frozen embedding indices -> exact row fibers + gather/retain candidates
valid convolution shape -> exact spatial fibers + view/im2col candidates
frozen route relation -> degree/load vectors + tokenwise boundary ledger
```

Explicit finite derivations carry caller-supplied resource limits. Expert-
packed routing exposes its exact event projection but remains `Open` as a full
record until packing actions and storage are declared. These objects complete
the demand side needed by the next typed Chapter 5 machine-binding boundary.

## Resolved HIR observability

`ritl-hir` owns the complete resolved-program dump so that the CLI does not
reconstruct or partially mirror compiler state. `ritl dump-hir FILE` emits a
human-readable diagnostic representation. `ritl dump-hir FILE --format json`
emits the deterministic `ritl.hir/1` envelope, including source spans, typed
semantic operations, execution actions and bindings, materialization plans,
domains, discrepancies, safety/proof declarations, and certification blocks.
The JSON schema version is independent of the Rust crate version; incompatible
changes require a schema-version increment.

## Evidence separation

Milestone 1D adds a critical distinction to `ritl-execution`.

An action can be known to be:

```text
pure + deterministic + total
```

without being known to implement the same numerical function as the semantic reference.

Therefore Milestone 1D made actions carry separate totality and exact-reference
evidence. Milestone 1F adds an explicit registered execution rule:

```text
ActionSemanticsEvidence {
    PureDetTotal evidence,
    optional ExactReference evidence,
    RegisteredExecutionRule,
}
```

The safety engine needs totality. Direct and weak exact proof steps additionally
consume exact-reference evidence when their rule requires it, and every
summary is checked against the explicit registered rule.

This prevents a future INT8 or approximate kernel from being accidentally promoted to exact refinement simply because it is total.

It also prevents a source declaration from manufacturing a theorem:

```text
summary declaration != registered execution rule
implements provenance != either form of evidence
```

## Local-diamond boundary

The current confluence checker is deliberately a **sufficient checker**.

At each reachable safe configuration it considers every pair in the structural frontier and proves the local diamond only through read/write non-interference:

```text
W(a) ∩ (R(b) ∪ W(b)) = ∅
W(b) ∩ (R(a) ∪ W(a)) = ∅
```

If every pair passes, the checker emits `ConfluenceCertificate`.

If a pair conflicts syntactically, the result is:

```text
Open
```

not `Disproved`, because the two transitions may still commute semantically.

## First exact refinement rule

`ritl-proof` implements a deliberately narrow direct-construction rule.

It constructs a representation relation:

```text
ExecValueId -> SemanticValueId
```

starting from exact encoder bindings.

Semantic operators are visited in semantic topological order. For each operator the checker requires exactly one realizing action and verifies:

```text
exact-reference action evidence
same intrinsic
same canonical attributes
ordered execution inputs represent ordered semantic inputs
ordered execution outputs extend the representation relation
```

Finally, exact decoder bindings must map the represented execution outputs to every semantic observation.

Together with exact slot safety, this establishes exact observational
refinement for the supported direct case; parameterized targets additionally
require the verified valuation introduced by Milestone 1E.

The rule remains intentionally narrow and is retained as a distinct
`DirectConstruction` proof certificate. Milestone 1F adds weak simulation as a
second proof family; it does not weaken or reinterpret the direct rule.

## Symbolic weak-forward-simulation layer

The weak checker explores the finite product

```text
(J_E, xi_hat, J_S, mu, alpha)
```

where `J_E` is the completed execution-action set, `xi_hat` is the exact slot
tag state, `J_S` is the simulated semantic-op set, `mu` maps execution values
to complete semantic representations, and `alpha` stores registered auxiliary
invariants.

After exact slot safety has succeeded, BFS visits every reachable structural
choice. Each execution transition must be matched by zero or more semantic
steps under one of six registered rules:

```text
DirectReference
OperationalStutter
FusedAddConstScale
TileAddPartial
TileAddFinalize
RematerializedReference
```

The direct rule advances one semantic op. Fusion advances the supported
`add_const` then `scale` fragment without representing the intermediate value.
Operational stutter advances no semantic op and has no execution-value effects.
Tile partials stutter while extending `alpha`; finalize consumes one certified
partial for each index and advances the semantic `add`.

The rematerialized-reference rule is admissible only after the corresponding
semantic operator has already completed. It rechecks the exact intrinsic,
attributes, ordered input representations, and result signature, then relates
a fresh execution value to the existing semantic output without advancing the
semantic graph a second time.

At every terminal product state, all semantic operators must be simulated and
exact decoder adapters must relate every declared observation exactly once.
Confluence remains a useful independent certificate, but it is not a weak-proof
premise because BFS checks all structural branches.

## Parameter identity

Milestone 1E closes the previous parameter gap. A parameterized claim selects a concrete `ParameterSetHir`; `ritl-params` loads canonical `raw_le` artifacts, checks shape-derived byte lengths and SHA-256 commitments, and returns `VerifiedParameterSet` containing the actual canonical payload bytes.

Thus the semantic target can now be instantiated as:

```text
(G_S, p, C_S)
```

without treating the digest itself as `p`.

## Content identity hierarchy

```text
semantic graph -----------+
reference contract -------+--> target fingerprint
parameter manifest -------+
                                  |
execution + Psi_E ----------------+--> candidate fingerprint
                                         |
domain + discrepancy + epsilon ----------+--> claim fingerprint
                                                |
checked proof object ---------------------------+--> certificate id
```

The claim and the proof artifact deliberately have different identities.
Provenance and source action summaries are excluded from candidate semantic
hashing. A checked direct mapping or weak-summary proof object is included in
the proof-artifact hash.

Milestone 1F advances the certificate domain to:

```text
ritl.exact-refinement-certificate.v2
```

The v2 weak certificate commits to its construction rule, explored product
states, checked weak transitions, checked summaries (including tile
`index`/`count`), and terminal decoder representation relation. Candidate and
claim identities retain their Milestone 1E meaning.

The remaining v1 target, candidate, and claim fingerprints are conservative
invalidation identities rather than graph-isomorphism canonical forms; only
the exact-refinement certificate domain advances to v2 in Milestone 1F.
