# RITL roadmap

This roadmap records product and research direction. It is non-normative:
the textbook and the versioned RITL specifications remain the sources of
truth. Chapter 7 is complete in textbook revision 2.6. Milestone 7A freezes
its generic realization/admission interface. Milestone 7B adds finite binary
geometry and domain-qualified rounding, and Milestone 7C adds accumulation,
reduction order, FMA, and mixed precision. Milestone 7D adds affine/block
quantization and physical metadata footprints. Milestone 7E adds conditioning,
stability, and observation-boundary propagation. Milestone 7F adds controlled
reconstruction, pruning, compression, and attention specializations.
Milestone 7G closes the executable audit of all eleven Section 7.8 exercises
and marks the Chapter 7 numerical API ready to freeze. The cross-chapter
static-graph audit remains.

## North star

RITL is intended to be a language for constructing and certifying inference
realization strategies, not only a language for describing tensor operators
or individual kernels.

A strategy transforms a complete candidate:

```text
(semantic reference,
 numerical contract,
 execution graph,
 access relations,
 materialization plan,
 machine binding,
 resource claims,
 evidence)
    ->
(new execution and materialization,
 rebuilt resource claims,
 proof obligations,
 provenance)
```

The core research question is whether explicit data movement, resource
theory, composable transformations, and executable backends can be joined
without collapsing proof, bound, model, and measurement into one notion of
cost.

## Research synthesis

RITL will learn from, interoperate with, or reproduce a deliberately small
verified subset of the following ideas:

| Line of work | Idea to retain | RITL boundary |
|---|---|---|
| DaCe / SDFG | explicit data containers, tasklets, access subsets, hierarchical stateful dataflow, reusable graph transformations | keep the semantic reference separate from the executable dataflow graph |
| SOAP and pebble-game work | derive mandatory I/O and communication bounds from statically analyzable access structure | preserve hypotheses, exactness, approximation, and proof witnesses in typed results |
| PartIR | incremental, inspectable, composable strategies independent of model source | generalize beyond SPMD partitioning and rebuild all affected resource records |
| FuzzyFlow | isolate transformation effects and minimize failing validation cases | classify differential validation below formal proof and retain counterexample provenance |
| DCIR / MLIR-DaCe | combine control-centric and data-centric representations | use explicit lowering boundaries instead of forcing every fact into one graph |
| Triton | blocked GPU programming and high-performance kernel realization | use Triton as a late backend, never as the semantic source of truth |

This is not a plan to port DaCe line by line. The trusted implementation core
remains Rust. Python may later be exposed as an exploration frontend, and an
SDFG importer/exporter may be useful, but neither belongs in the trusted proof
boundary.

## Evidence discipline

Every strategy result must keep these categories distinct:

```text
logical access and payload
constructed-plan identity
derived lower or upper bound
machine-relative model estimate
compiler-reported property
hardware measurement
formal proof or finite validation
open obligation
```

Compilation success does not prove semantic refinement. Autotuning does not
prove global optimality. A logical access volume is not automatically physical
traffic, and predicted latency is not measured latency.

## Planned phases

### R0 - close the static-graph foundation

- freeze the Chapter 7 numerical API after the completed Milestone 7G audit;
- audit Chapters 1-7 as one static-graph theory;
- reconcile the HIR, Semantic IR, Execution IR, materialization, access, and
  transformation boundaries;
- version the first stable static-graph contract only after that audit;
- retain the tiny CNN as the end-to-end conformance fixture.

Chapter 5 typed machine binding remains the next normative implementation
boundary already identified by the current book traceability. The new
data-centric strategy layer must consume the frozen Chapter 7 boundary rather
than duplicate its numerical semantics.

### R1 - Rust-native data-centric execution/resource graph

- **R1A implemented:** explicit logical data containers and typed access
  relations;
- **R1A implemented:** subsets, affine reindexing, multiplicity, proof-carrying
  update rules, and parametric parallel domains without physical-transfer
  claims;
- **R1A implemented:** connections to actions, declared materializations, and
  primitive precedences, plus stable identities and source provenance;
- **R1A implemented:** hierarchical region carrier and deterministic
  `ritl.dataflow/1` text/structured-JSON dumps;
- **R1B implemented for the initial scope:** source-level checked affine
  access declarations plus registered exact geometry for grouped NCHW
  convolution with stride, dilation, padding guards, and identity-shaped
  elementwise ReLU; additional registered kernel rules remain incremental
  extensions rather than an R1B blocker;
- **R1C implemented for the initial scope:** canonical first-class action,
  logical-store, and access nodes; typed directional arcs; independently
  auditable projection identities; and deterministic Graphviz DOT output;
- **R1D implemented:** immutable source-fingerprinted rewrite transactions,
  checked fusion selection/preconditions, explicit retained/invalidated
  artifacts, and complete Chapter 4 rebuild obligations without applying an
  uncertified edit;
- **R1E implemented for the first registered rule:** execute the tiny-CNN
  `conv2d` + `relu` transaction as a distinct immutable candidate; rebuild
  Execution IR, registered access geometry, the rewrite projection, and
  materialization; and attach fresh safety and weak-simulation evidence;
- **R1F implemented for the first registered rule:** rebuild typed primitive
  work, primitive span/critical path, exact sequential logical liveness, and
  whole-container logical action-boundary payload/event ledgers; keep physical
  traffic/messages, workspace/full footprint, schedules, machine timing,
  backend facts, and measurements open until their required declarations
  exist.

This completes the initial R1 vertical slice for the canonical CNN: immutable
dataflow projection, transaction, applied candidate, semantic certification,
and machine-open partial resource reconstruction. Additional registered kernel
rules remain incremental extensions.

R1A is intentionally provisional while the R0 cross-chapter contract audit
remains open. It consumes existing Execution IR and materialization identities
without modifying or silently reinterpreting the Chapter 1-7 objects.

### R2 - first-class composable strategies

- **R2A implemented:** promote the R1D -> R1E -> R1F chain into one immutable
  typed strategy step with an inspectable three-phase provenance trace,
  explicit source/output dataflow boundaries, and monotone per-obligation
  closure evidence;
- **R2B implemented:** compose multiple typed steps into a strategy pipeline, scope
  obligations by the identity of the step that introduced them, enforce exact
  output-to-input boundary compatibility, retain cumulative provenance, and
  recursively audit every nested step from the original source objects;
- **R2C implemented:** add a checked equal-coordinate `add` tiling rule that
  reconstructs Execution IR, tile auxiliaries, materialization, Dataflow,
  safety, weak simulation, and machine-open resources; generalize pipelines to
  heterogeneous `fusion -> tiling` sequences;
- **R2D implemented:** add exact-reference ReLU rematerialization with checked
  producer/consumer incidence, input availability, acyclic dependency
  serialization, rebuilt execution/materialization/dataflow, fresh semantic
  evidence, and explicit recomputation plus logical-boundary accounting;
- **R2E implemented:** add a dense rank-2 transpose layout with enumerated
  bijection/inverse evidence, complete producer/consumer access conjugacy,
  preserved logical resource ledgers, and an explicit terminal-layout
  composition boundary;
- **R2F implemented:** promote layout and placement identities into typed
  pipeline physical state; add exact-layout-consuming placement in one fixed
  store with checked byte alignment, capacity, per-store peak, and explicit
  open link/transfer obligations;
- **R2G implemented for the initial scope:** add two typed stores, one directed
  link, and one complete-object transfer event that consumes exact placement;
  reconstruct per-store peaks, per-link payload, message/event count, and
  transaction granularity without inventing a timing model;
- **R2H implemented for the initial scope:** partition one placed physical
  span into an exact equal cover and move every partition over a checked
  two-hop path; reconstruct per-link payload/messages, path-wide payload,
  transaction granularity, and relay/destination residence;
- **R2I implemented for complete-object movement:** consume the exact movement
  identity, construct augmented producer/transfer/consumer precedence, derive
  an abstract-unit schedule and dense replica episodes, check local access and
  no-teleportation legality, and sweep exact per-store scheduled peaks;
- **R2J implemented for the initial partition path:** give every physical
  fragment explicit source/relay/destination episodes, serialize each link,
  permit checked store-and-forward overlap across links, derive one
  no-teleportation genealogy per fragment, and sweep whole-plus-fragment
  store residence;
- **R2K implemented for the initial partition path:** consume the exact R2J
  schedule identity, attach one explicit affine startup-plus-payload service
  law to its links, derive exact rational hop intervals and makespan, validate
  optional link exclusivity, and label the result as an assumption rather than
  a measurement;
- **R2L implemented for the initial partition path:** permit heterogeneous
  affine laws per link, bind them to a content-addressed calibration record
  with external evidence commitment and sample count, retain calibration as a
  distinct evidence source, and refuse to reuse structural residence peaks
  when heterogeneous timing can change fragment accumulation;
- **R2M implemented for the initial partition path:** rebuild whole and
  fragment residence on exact rational modeled time, validate local
  availability, sweep every store at all rational event boundaries, and close
  modeled peak-residence and capacity feasibility without reusing structural
  peaks;
- **R2N implemented:** generalize the fixed two-link/three-store path to
  content-addressed arbitrary finite directed paths while preserving dense
  event identity, per-link service calibration, no-teleportation genealogy,
  and rational capacity validation;
- **R2O implemented — closure:** the content-addressed cross-milestone audit
  covers all ten strategy rules, freezes 35 initial schema roles, records ten
  contract invariants and five negative-conformance classes, and publishes the
  R2 closure record required before R3 search;
- define functional, typed transformations rather than opaque mutable graph
  edits;
- make applicability preconditions and invalidated claims explicit;
- rebuild execution, access, materialization, and resource records after each
  transformation;
- retain an inspectable transformation trace;
- support at least fusion, tiling, rematerialization, layout, placement, and
  partitioning as composable strategy steps.

### R3 - analytical search and pruning

- **R3A implemented for the initial logical rules:** define a finite,
  content-addressed strategy-choice space over the frozen R2 transaction
  contract; enumerate fusion, add-tiling, and transpose-layout proposals;
  preserve both admitted transactions and typed rejections; independently
  recompute every proposal-level applicability decision;
- **R3B implemented for the R3A logical rules:** expand every
  proposal-applicable entry through registered application, machine-open
  resource reconstruction, and strategy-step composition; retain proposal
  rejections and typed second-gate failures alongside admitted R2 steps;
- **R3C implemented for the R3B logical candidates:** attach independent
  capacity and numerical assessments to every admitted step; compare only an
  exact transformed sequential-logical-peak ledger with a declared compatible
  envelope; preserve absent evidence as `open`; mark infeasible only from a
  proved failed comparison; retain all earlier typed rejections;
- **R3D implemented for the R3C logical candidates:** project each admissible
  rebuilt Execution/Materialization/Dataflow tuple into the complete-object
  no-recomputation game; derive exact finite optima or atomic-capacity
  infeasibility, attach compulsory and global weighted-partition lower bounds,
  and preserve resource-limit failures as `open`;
- reject capacity-infeasible and numerically inadmissible candidates before
  backend compilation;
- **R3E implemented for the R3D logical candidates:** build jointly attained
  exact vectors over sequential logical peak, logical-boundary payload/events,
  and exact logical I/O optimum; compare only one content-addressed
  compatibility class; retain the full frontier, dominated alternatives, and
  exact dominator witnesses;
- **R3F implemented:** layer deterministic weighted model ranks and optional
  externally committed empirical ranks over R3E while preserving exact
  frontier status and dominator witnesses unchanged; keep proof, assumption,
  and measurement provenance in separate fields and orders;
- **R3G implemented:** accept finite externally committed priority proposals
  under a declared objective and budget; retain selected, budget-deferred,
  unproposed, ineligible, dominated, and frontier entries; recursively audit
  the complete source result without granting the heuristic an optimality
  claim.

This completes the initial R3 vertical slice from finite logical choice-space
construction through analytical gates, exact Pareto pruning, separated
ranking, and auditable external scheduling. R4 Triton realization is now in
progress.

### R4 - Triton realization boundary

- **R4A implemented:** define a content-addressed registry mapping exactly
  certified RITL actions or fragments to declared Triton source/entry-point
  commitments, with an independently derived logical ABI and explicitly open
  backend refinement/compiler evidence;
- **R4B implemented for the initial tiled-add scope:** recognize one complete
  exactly certified `TileAddPartial* + TileAddFinalize` family, derive its
  logical tensor boundary, and generate deterministic content-addressed
  masked Triton source under an explicit block/warp policy while leaving
  translation validation and backend refinement open;
- **R4C implemented for committed external reports:** import a versioned
  compiler report and recompute every report/artifact commitment against one
  exact R4B lowering; retain toolchain and target metadata as `Imported`
  compiler evidence, never as mathematical proof or backend refinement;
- **R4D implemented for committed external benchmark reports:** retain exact
  machine/host/configuration identity, input and harness commitments, timing
  protocol, raw integer samples, reconstructed order statistics, and separate
  finite output-validation evidence without promoting measurement to proof;
- **R4E implemented for the initial comparative boundary:** require at least
  two distinct, fully audited R4D candidates under one exact compatibility
  class; reconstruct a content-addressed campaign and deterministic tie-aware
  empirical ranks while stating that no global optimality is claimed;
- **R4F implemented for the collection boundary:** export exact R4B source,
  preflight a supported CUDA host, retain exposed JIT compiler stages, capture
  deterministic inputs and finite output-validation evidence, and preserve
  all raw `do_bench` timings in importable R4C/R4D reports; the local Pascal
  GPU remains correctly rejected and supplies no real measurement;
- **R4G-CPU-A implemented:** bind one complete baseline `ExecutionGraph` and
  exact ONNX bytes, execute the tiny CNN through ONNX Runtime's CPU provider,
  retain session policy, optimized-model identity, finite numerical
  validation, and every raw timing sample in an auditable report; the local
  backend requires an explicit `f64 -> f32 compute -> f64` numerical lowering,
  whose general validation remains open;
- **R4G-CPU-B implemented:** bind the exact rebuilt tiny-CNN
  `FuseConv2dRelu` `StrategyStep` and its realized execution to a structurally
  distinct `com.microsoft::FusedConv` model; compare it with the baseline only
  under an exact compatible CPU measurement envelope, while retaining the
  observed loss and preventing the empirical rank from modifying analytical
  Pareto facts;
- **R4G-CPU-C implemented:** require exact identity and set coverage between
  measured ONNX Runtime strategy subjects and analytical R3 Pareto points;
  export the explicitly named upper-median statistic into a canonical R3
  empirical catalog, retain the campaign as evidence commitment, and exclude
  baseline executions that are not yet R3 alternatives;
- **R4G completion next:** execute R4F on supported Linux hardware, represent
  the baseline as an explicit R3 alternative, and extend the checked bridge
  to several distinct complete strategy or pipeline identities;
- **R4H planned:** add an external oneDNN realization collector exposing
  primitive descriptors, layout propagation, explicit reorders, fusion
  post-operations, and scratchpad ownership for CPU strategies;
- keep Triton kernels replaceable by other backends.

### R5 - validation and certification

- prove registered strategy rules where practical;
- add finite translation validation and minimized counterexamples for the
  remaining rules;
- verify semantic summaries, numerical contracts, safety, and materialization
  reconstruction independently of performance measurements;
- expose `Certified`, `Disproved`, and `Open` outcomes at every relevant
  boundary.

### R6 - strategy discovery

- enumerate or synthesize cross-kernel plans;
- combine manual tactics with automatic search;
- use lower bounds to prune strategy families;
- persist reusable strategy recipes separately from models and machines;
- compare portable abstract strategies through machine-specific realizations.

### R8/R9 - stateful and online serving

- **R8A/R9A implemented:** define a finite content-addressed serving arena with
  strict KV capacity, stateful prefill/decode transitions, exact resource
  release effects, FCFS and pressure baselines, one-step rollout, and a finite
  Bellman oracle; reproduce Chapter 9 laboratory A exactly;
- **R8B planned:** generalize the state carrier to paged KV blocks, shared
  prefixes, partial eviction/recomputation, and explicit preemption costs while
  retaining finite legality and provenance checks;
- **R9B planned:** add online arrivals, deadlines/weights, bounded prediction
  intervals, and receding-horizon scheduling whose claims distinguish
  feasible, baseline-improving, competitive, and finite-instance-optimal;
- **R9C planned:** calibrate action service profiles from a real CPU/GPU
  decoder and compare RITL decisions against serving baselines under identical
  traces;
- **R9D planned:** connect scheduling actions to R3 strategy candidates and
  R4 realizations so the scheduler may jointly choose batch composition,
  kernel strategy, placement, and movement without conflating analytical
  evidence with measurements.

## Canonical demonstrator

The first complete demonstrator is the current tiny CNN. RITL should derive
and compare at least:

```text
A  layer-by-layer baseline with two materialized intermediates
B  Conv + ReLU fusion eliminating features_linear
C  tiled Conv + ReLU with bounded local storage
D  cross-layer pipelining attempting to eliminate features
```

For every candidate, the report should state independently:

```text
semantic refinement
numerical relation
safety
logical traffic
I/O lower bound
materialization peak
machine capacity
compiler-derived local resources
measured traffic and latency
global optimality status
```

The decisive demonstration is not merely a fast CNN. RITL must discover or
express a cross-kernel strategy unavailable to kernel-local autotuning, justify
its semantic and resource claims, lower it to Triton, and confirm the relevant
machine-relative claims by measurement.

## Novelty and scope tests

Combining existing systems is useful engineering but is not, by itself, the
research contribution. At least one of these must be demonstrated:

- sound composition of strategy certificates;
- resource-bound-guided elimination of strategy families;
- independently checkable certificates from an untrusted search/backend;
- discovery of a profitable cross-kernel materialization strategy;
- reuse of one abstract strategy across materially different machines while
  retaining honest evidence boundaries.

RITL will not initially rebuild a general Python frontend, the full DaCe
transformation library, every CPU/GPU/FPGA backend, or a general-purpose
dynamic-control compiler. Those are possible interoperability targets, not
requirements for the first validated strategy-discovery loop.

## Primary research references

- Ben-Nun et al., *Stateful Dataflow Multigraphs*, SC 2019,
  <https://doi.org/10.1145/3295500.3356173>.
- Kwasniewski et al., *Pebbles, Graphs, and a Pinch of Combinatorics*,
  SPAA 2021, <https://doi.org/10.1145/3409964.3461796>.
- Rausch et al., *A Data-Centric Optimization Framework for Machine
  Learning*, ICS 2022, <https://doi.org/10.1145/3524059.3532364>.
- Schaad et al., *FuzzyFlow*, SC 2023,
  <https://doi.org/10.1145/3581784.3613214>.
- Ben-Nun et al., *Bridging Control-Centric and Data-Centric Optimization*,
  CGO 2023, <https://doi.org/10.1145/3579990.3580018>.
- Alabed et al., *PartIR*, ASPLOS 2025,
  <https://doi.org/10.1145/3669940.3707284>.
