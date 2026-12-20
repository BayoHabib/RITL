# RITL Rust implementation status

## Estimated output lengths in laboratory A

The [length uncertainty experiment](SERVING_FORECAST.md) adds an opt-in
`EstimatedCompletion` policy. Specify `--policy estimated-completion` and
`--estimates A,B,C` to run it. Only the simulator sees true remaining
lengths. A separate model replans after each committed action and
observed end signal. Its run carries no optimality or baseline claim.
The default six-policy output stays unchanged.

## Exact completion-order scheduling in laboratory A

The [completion solver](SERVING_COMPLETION.md) evaluates three prefixes
when two residents share the KV cache. It reproduces the token-level
Bellman decisions using constant space for the projected cost. The CLI
keeps `--policy optimal` for Bellman and adds `--policy completion-optimal`.
The default and `all` append a sixth trace to the five existing records.
Rust callers matching `ServingPolicy` exhaustively must cover the new
`CompletionOptimal` variant. The exact claim applies to laboratory A only.

## Parameterized serving laboratory and dual rollout

The [dual rollout experiment](SERVING_ROLLOUT.md) extends the original four
policies with a fifth choice. Both rollout policies now score their continuations
directly. The independent validation harness compares them with token-level
replay and a finite oracle across 1,092 synthetic instances.

## Research Milestone R8A/R9A - finite resource-unlocking serving arena

Implemented the first executable bridge from the Chapter 8 stateful model to
the Chapter 9 online scheduling model:

- `ritl-serving` defines a content-addressed finite arena with request phases,
  strict KV-slot capacity, prefill/decode actions, exact elapsed ticks, and
  explicit newly-legal actions after every transition;
- the objective is reconstructed in two independent forms: accumulated
  unfinished weight times elapsed service and weighted request completion
  ticks;
- deterministic FCFS, local gradient-pressure, one-step rollout over an FCFS
  continuation, and exact finite Bellman policies are executable and audited;
- the exact Chapter 9 resource-unlocking laboratory is reproduced: FCFS
  `12.50`, local pressure `13.50`, rollout `9.45`, and finite Bellman optimum
  `9.45`;
- the rollout's first action completes B alone, freeing a KV slot and making
  A's prefill legal; this is the first executable scheduling decision whose
  value depends on a future resource-enabling effect;
- `ritl serving-lab-a --policy all` prints the complete transition traces,
  completion times, content identities, and explicitly scoped claims.

The exact optimality claim is restricted to the declared finite laboratory.
There is not yet arrival handling, paged/block KV allocation, preemption,
machine calibration, stochastic service, or integration with a live decoder.
Validation is recorded in `MILESTONE_R8A_R9A_SERVING_VALIDATION.md`.

## Research Milestone R4G-CPU-C - checked ONNX Runtime to R3 catalog bridge

Implemented as the first direct measured-strategy input to R3 ranking:

- the bridge requires exact set equality between ONNX Runtime fusion subjects
  and every analytical R3 Pareto point;
- the tiny-CNN fusion now uses the canonical enumerator identity
  `search-fuse-a0-a1-v3`, whose `StrategyStep` is exactly the sole R3 point;
- baseline executions remain recorded contextual controls and are explicitly
  excluded from the strategy catalog;
- the R3 scalar is the named upper median order statistic, never an implicit
  collapse of an even-sized median interval;
- the campaign ID becomes the catalog evidence commitment, while empirical
  order remains backend-relative and cannot alter the Pareto frontier;
- tests cover successful R3 ranking ingestion and rejection of the older
  semantically similar but identity-mismatched step.

The remaining scope is to represent the baseline as an explicit R3
alternative and measure several complete strategy or pipeline alternatives.
Validation and exact identities are in `MILESTONE_R4G_CPU_C_VALIDATION.md`.

## Research Milestone R4G-CPU-B - measured complete fusion strategy

Implemented as the first empirical comparison containing an exact rebuilt RITL
strategy identity:

- the ONNX backend binds `FusionStrategyStep`, its source/realized executions,
  source/output Dataflows, and exact model bytes;
- the baseline keeps separate `Conv` and `Relu` nodes while the strategy model
  uses `com.microsoft::FusedConv`; ORT optimizations are disabled for the
  comparison;
- both reports share the exact provider, host, numerical, threading, memory,
  input, collector, timing, sample-count, and validation protocol;
- the local 300-sample campaign ranks the 33.8 microsecond baseline ahead of
  the 113.8--113.9 microsecond fusion strategy;
- this observed loss is preserved as machine/backend evidence, not allowed to
  refute the logical materialization benefit or rewrite R3 Pareto facts;
- the campaign has no global-optimality claim; its direct R3 projection is
  implemented by R4G-CPU-C.

Validation and exact identities are recorded in
`MILESTONE_R4G_CPU_B_VALIDATION.md`.

## Research Milestone R4G-CPU-A - whole-execution ONNX Runtime boundary

Implemented as the first real local CPU execution and measurement boundary:

- `ritl-backend-onnx` commits one complete `ExecutionGraph` and exact ONNX
  model bytes without claiming translation correctness;
- `tools/onnxruntime_collect_tiny_cnn.py` builds the deterministic CNN and
  runs only `CPUExecutionProvider` under an explicit optimizer/thread/memory
  policy;
- the local ONNX Runtime lacks `f64` convolution, so casts surrounding `f32`
  compute are explicit and the finite output check is kept separate from a
  still-open general numerical relation;
- the importer verifies every relevant identity and reconstructs statistics
  from all raw nanosecond samples;
- local disabled/all-optimization runs both pass three-logit validation; these
  observations are not a controlled comparative campaign or global claim;
- R3 catalog integration remains open because this slice binds a baseline
  execution, not a complete transformed strategy-step identity.

Validation is recorded in `MILESTONE_R4G_CPU_A_VALIDATION.md`; architecture and
reproduction commands are in `BACKEND_ONNX_RUNTIME.md`.

## Research Milestone R4F - supported-hardware collection boundary

Implemented as an untrusted-but-auditable collector in front of R4C/R4D:

- `triton-lower-tiled-add --format raw-source --output <file>` writes the exact
  generated UTF-8 bytes and reports their R4B SHA-256;
- `tools/triton_collect_tiled_add.py preflight` checks the host OS, Python
  packages, visible accelerator, and NVIDIA compute-capability floor before
  any compilation or measurement;
- `compiler-report` uses Triton JIT warmup, retains every exposed nonempty
  compiler stage including the mandatory `cubin`, and emits the strict R4C
  external schema;
- `benchmark-report` constructs deterministic committed inputs, performs a
  separate exact finite output check, obtains all raw per-run timings from
  `triton.testing.do_bench(return_mode="all")`, converts milliseconds to
  positive integer nanoseconds, and emits the strict R4D external schema;
- report and artifact files are not overwritten unless `--force` is supplied;
- the collector remains outside the trusted Rust core: only successful RITL
  import and reconstruction give the resulting records their R4C/R4D IDs.

Local preflight is deliberately negative: Windows, absent Triton, CPU-only
PyTorch, and Quadro P1000 compute capability 6.1 do not meet the collector's
supported CUDA environment. No real compiler, execution, or performance
evidence was produced. Validation is recorded in
`MILESTONE_R4F_VALIDATION.md`.

## Research Milestone R4E - compatible benchmark campaigns

Implemented as the first comparative measurement envelope over R4D:

- a campaign contains at least two distinct R4B lowerings and their exact
  R4C/R4D report identities;
- candidates must share the compiler environment, backend target, device,
  host, kernel, logical size, input/harness commitments, timer,
  synchronization, and warmup/measurement protocol;
- every candidate must carry passed finite output validation;
- the campaign is content-addressed and its compatibility fingerprint is
  reconstructed during audit;
- deterministic, tie-aware empirical ranks use the retained integer median
  interval, then minimum, maximum, and report identity;
- the scope is explicitly `observed-compatible-candidates-only` and the dump
  states `global_optimality_claim: none`;
- `ritl triton-benchmark-campaign` reconstructs both complete
  certificate-through-benchmark chains before comparison.

The checked two-candidate fixture is entirely synthetic. It produces campaign
identity
`7c1e3987c0cfee905cfb65bcb2865ebf7eff09d3b1e03c7e05fcee92b9714b08`
and does not constitute a hardware result. Validation is recorded in
`MILESTONE_R4E_VALIDATION.md`.

## Research Milestone R4D - committed benchmark and validation reports

Implemented as the first hardware-observation envelope over R4C:

- strict external `ritl.external.triton.benchmark-report/1` JSON records bind
  one exact compiler report, machine identity, host, launch specialization,
  input/harness commitments, timing protocol, and raw nanosecond samples;
- compiler identity, backend, target, driver, kernel, block size, warp count,
  and logical element count must match the reconstructed R4B/R4C chain;
- every raw sample is retained, and integer min, exact median interval, and
  max are independently reconstructed;
- output validation is separately `NotRun`, `Passed`, or `Failed`, with a
  mandatory evidence commitment for finite passed/failed checks;
- provenance remains `Measurement`, compiler `Imported`, and execution
  `Observed`, while backend refinement and translation validation stay `Open`;
- `ritl triton-import-benchmark-report` reconstructs and audits the complete
  certificate-through-benchmark chain.

The CLI fixture is explicitly synthetic and yields
`881e2485d8efbba60789c7b2a9453fe7562418905d6aa386aa7cf9d0d8f2c5f6`.
It is not a hardware measurement. Validation is recorded in
`MILESTONE_R4D_VALIDATION.md`.

## Research Milestone R4C - committed external compiler reports

Implemented as an evidence-import boundary over the exact R4B lowering:

- versioned external `ritl.external.triton.compiler-report/1` JSON reports
  declare toolchain, target, launch specialization, compiler metadata, and
  named compiler artifacts;
- content-addressed `ritl.backend.triton.compiler-report/1` records bind the
  raw report bytes and every artifact byte sequence to one exact R4B lowering
  and generated-source SHA-256;
- kernel name, block size, and warp count must match the lowering exactly;
- environment fields retain Triton, Python, backend, target architecture,
  warp-size, and driver declarations;
- CUDA imports require a nonempty committed `cubin`; HIP imports require a
  nonempty committed `hsaco`;
- artifact paths must be safe relative paths, stages and files must be unique,
  and declared SHA-256/byte lengths are recomputed from disk;
- unknown JSON fields, malformed digests, missing payloads, modified bytes,
  wrong source commitments, and post-import substitutions are rejected;
- compiler evidence becomes `Imported` only in the R4C report. Backend
  refinement and translation validation remain `Open`;
- `ritl triton-import-compiler-report` reconstructs and audits the entire
  semantic certificate -> R4B lowering -> external-report chain.

The checked CLI fixture is deliberately labelled `synthetic-test-only`; its
`cubin` payload is not executable and makes no compilation claim. It produces
report identity
`4ac1ae91ba833bc3cdd4522ed3e987485ffce4361cfceb6ee15ced9084fc314e`.
The local Quadro P1000 is below the current official Triton NVIDIA support
floor, so no real compiler report or GPU execution is claimed. Validation is
recorded in `MILESTONE_R4C_VALIDATION.md`.

## Research Milestone R4B - generated certified tiled-add Triton source

Implemented as the first concrete lowering after the R4A registry boundary:

- content-addressed `ritl.backend.triton.tile-add-policy/1` records fix a
  positive power-of-two block size and warp count;
- the initial lowering recognizes only a complete, exactly certified
  `TileAddPartial* + TileAddFinalize` weak-simulation family;
- the logical two-input/one-output boundary, matching tensor signatures,
  supported element type, shape, element count, tile family, and ordered
  finalizer incidence are derived and checked before source generation;
- supported initial element types are `f16`, `bf16`, `f32`, and `f64`;
- generated Python source uses a deterministic masked one-dimensional Triton
  addition kernel and launch wrapper;
- `ritl.backend.triton.generated-source/1` commits to the exact generated
  UTF-8 bytes with SHA-256;
- `ritl.backend.triton.tile-add-lowering/1` binds source, policy, certified
  target, implementation declaration, logical shape, and open validation
  status into one reconstructible identity;
- audits regenerate the complete source and reject policy, target, source,
  commitment, binding, or metadata substitution;
- `ritl triton-lower-tiled-add` exposes summary, annotated-source, and raw
  source output through the CLI.

The scalar tiled-add fixture produces lowering
`5fafea92503876cf892e3006f6c19b7d17d3c987d8941089abb2481ac9f952d1`
and source SHA-256
`173d139718754c5dcef93abb41be98281dd8142802125342c650cbde32f9a2b1`.
Python grammar is checked independently. Backend refinement and translation
validation remain `Open`, compiler evidence remains `Absent`, and no Triton
compiler, GPU, or performance claim is made. Validation is recorded in
`MILESTONE_R4B_VALIDATION.md`.

## Research Milestone R4A - certified-target Triton registry

Implemented as the first late-backend boundary after the completed initial R3
search slice:

- the new `ritl-backend-triton` crate is separate from Semantic IR, Execution
  IR, proof, and strategy search;
- content-addressed `ritl.backend.triton.implementation/1` records declare a
  module, entry point, source SHA-256 commitment, and fixed logical ABI schema;
- content-addressed `ritl.backend.triton.binding/1` records bind an
  implementation to one action or canonical multi-action fragment in one
  exact Execution identity;
- every target action must exist and be covered by an exact derived or
  external semantic-refinement certificate;
- logical ABI inputs and outputs are independently derived from action
  preconditions, call arguments, effects, outside consumers, and decoders;
- internal fragment values do not leak into the external ABI;
- content-addressed `ritl.backend.triton.registry/1` records reject duplicate
  target identities and retain complete binding records;
- target identity is independent of the selected backend implementation, so a
  different backend can later bind the same certified target;
- semantic target evidence remains `DerivedProof`, while Triton backend
  refinement is explicitly `Open` and compiler evidence is explicitly
  `Absent`;
- binding and registry audits reconstruct all canonical identities;
- `ritl triton-registry` exposes one checked registry binding through the CLI.

The fused-chain fixture binds its certified `Fused` action to a declared
`fixture_kernels::fused_add_scale` entry and derives boundary values `ex_x ->
ex_y`. The source commitment is a synthetic validation commitment; no Triton
compiler, GPU execution, backend correctness, or performance claim is made.
Validation is recorded in `MILESTONE_R4A_VALIDATION.md`.

## Research Milestone R3G - auditable external heuristic scheduling

Implemented as an evaluation-order layer over the fully audited R3F space:

- content-addressed `ritl.strategy.heuristic-policy/1` records declare an
  objective name, unit, minimization/maximization direction, evaluation
  budget, and the fixed `evaluation-order-only` claim scope;
- content-addressed `ritl.strategy.heuristic-proposal/1` records bind one R3F
  identity, policy, external engine label, nonzero SHA-256 evidence
  commitment, and a finite partial map of step priorities;
- external priorities carry `Assumption` provenance and never become proof,
  measurement, or an optimality certificate;
- duplicate, unknown, and R3F-ineligible step references are rejected;
- content-addressed `ritl.strategy.heuristic-space/1` records retain every R3F
  entry positionally and mark eligible points as `Selected`,
  `DeferredByBudget`, or `NotProposed`;
- selection is deterministic under the declared direction, priority value,
  digest tie-break, and budget;
- each eligible entry preserves its exact R3E Pareto status, all dominators,
  and independent R3F model/empirical ranks;
- audit reconstructs the complete R3A -> R3G chain before recomputing the
  heuristic order and every disposition;
- `ritl strategy-heuristic-search` exposes the boundary through the CLI.

The discriminating layout fixture deliberately makes the external engine
prefer tiling by three, then tiling by two, over transpose layout. Under a
two-candidate budget, both dominated candidates are selected and the exact
frontier point is deferred. The artifact still reports the original R3E
statuses and explicitly reports `optimality_claim: none`. Validation is
recorded in `MILESTONE_R3G_VALIDATION.md`.

## Research Milestone R3F - separated model and empirical rankings

Implemented as a non-proof ranking layer over the immutable R3E frontier:

- content-addressed `ritl.strategy.ranking-policy/1` records declare four
  nonnegative model weights, one output unit, minimization direction, and the
  fixed weighted-sum formula over the exact R3E vector;
- content-addressed `ritl.strategy.ranking-space/1` records retain every R3E
  entry positionally, including every ineligible and dominated alternative;
- R3E `Frontier`/`Dominated` status and every exact dominator are copied as
  derived-proof evidence and cannot be rewritten by a later rank;
- model scores are checked `u128` arithmetic but carry `Assumption`
  provenance because the weights and their interpretation are a declared
  model, not a theorem about machine performance;
- optional `ritl.strategy.empirical-catalog/1` records require complete point
  coverage, a unit, nonzero sample count, and a nonzero external SHA-256
  evidence commitment; their scores carry `Measurement` provenance;
- model and empirical orders are stored independently, use deterministic
  tie-aware ranks, and may disagree without changing the R3E frontier;
- audit reconstructs the full R3A -> R3F chain and rejects policy, catalog,
  score, rank, order, entry, or source substitution;
- `ritl strategy-ranking-analysis` exposes model-only ranking by default and
  accepts a complete explicitly committed empirical catalog when supplied.

For the layout fixture and model weights `[1,1,1,1]`, transpose layout scores
341 and ranks first, tiling by two scores 635 and ranks second, and tiling by
three scores 831 and ranks third. These values are logical model scores in a
declared synthetic unit, not latency estimates or measurements. A negative
fixture reverses the empirical order while preserving the exact R3E frontier.
Validation is recorded in `MILESTONE_R3F_VALIDATION.md`.

## Research Milestone R3E - compatible exact Pareto frontier

Implemented as the fifth gate over exact R3D I/O-analysis identities:

- content-addressed `ritl.strategy.pareto-policy/1` records freeze four exact
  logical minimization axes and the coordinatewise-nondecreasing objective
  family;
- content-addressed `ritl.strategy.pareto-space/1` records retain every R3D
  entry, including all ineligible and dominated alternatives;
- only R3D finite exact outcomes become Pareto points; prior rejection,
  non-admission, I/O infeasibility, and `analysis-open` never become invented
  numeric vectors;
- the compatibility class binds the semantic target, R3B/R3C/R3D spaces and
  policies, logical-boundary accounting convention, and exact axis schema;
- each jointly attained vector contains exact sequential logical peak,
  logical-boundary payload, logical-boundary event count, and exact logical
  I/O optimum, with both resource and I/O evidence identities;
- dominance requires equality of compatibility class, non-increase on every
  axis, and strict improvement on at least one axis;
- every dominated point retains all exact dominator identities;
- audit reconstructs the full R3A -> R3E chain and every pairwise comparison;
- `ritl strategy-pareto-analysis` exposes the exact logical frontier without
  model-based ranking.

The layout fixture yields one frontier point and two dominated points. The
vectors `(peak, boundary bytes, boundary events, I/O optimum)` are
`(48,240,5,48)` for transpose layout, `(48,528,11,48)` for tiling by two, and
`(48,720,15,48)` for tiling by three. This certifies dominance only for the
declared logical objective family; it is not a GPU-performance ordering.
Validation is recorded in `MILESTONE_R3E_VALIDATION.md`.

## Research Milestone R3D - exact finite I/O analysis

Implemented as the fourth gate over exact R3C feasibility identities:

- content-addressed `ritl.strategy.io-analysis-policy/1` records declare a
  separate fast-memory capacity and finite state/order limits;
- content-addressed `ritl.strategy.io-analysis-space/1` records preserve every
  earlier proposal and rule rejection;
- R3C `Open` and `Infeasible` candidates remain visible but are not silently
  promoted into I/O analysis;
- every R3C-admissible step projects its exact rebuilt Execution,
  Materialization, and Dataflow identities into a Chapter 3.1 complete-object
  I/O instance;
- the no-recomputation state game returns either an exact finite optimum, an
  exact atomic-capacity infeasibility proof, or a typed `analysis-open` result
  when a resource limit prevents completion;
- the global weighted-partition theorem and compulsory bound are evaluated on
  the same instance and capacity, and combined by maximum rather than sum;
- evidence identities commit to the strategy, projection, policy, exact
  witness, reachable graph, and analytical witness;
- audit reconstructs the complete R3A -> R3D chain;
- `ritl strategy-io-analysis` exposes the result without ranking candidates.

With a distinct 1024-byte fast-game capacity, the three layout-fixture
strategies have exact 48-byte optima and tight 48-byte combined lower bounds.
Their reachable graphs contain 345/1302, 1405/6655, and 21/39 states/edges.
A zero-byte game capacity proves all three atomically infeasible; a one-state
exploration limit leaves all three analyses open. These are logical
two-level-game quantities, not physical traffic or measurements. Validation is
recorded in `MILESTONE_R3D_VALIDATION.md`.

## Research Milestone R3C - analytical feasibility gate

Implemented as a third, independently auditable gate over the exact R3B
candidate-space identity:

- content-addressed `ritl.strategy.feasibility-policy/1` records declare an
  optional capacity envelope in the exact `sequential-logical-peak-bytes`
  coordinate;
- content-addressed `ritl.strategy.feasibility-space/1` records preserve every
  R3B proposal and rule rejection without reinterpretation;
- each admitted R3B step receives independent capacity and numerical
  assessments;
- capacity is `admissible` or `infeasible` only when an exact transformed
  logical-peak ledger is compared with a declared compatible envelope;
- absent capacity supply and unavailable compatible coordinates remain `open`;
- numerical admission consumes the already audited
  `CheckNumericalEquivalence` obligation and its exact evidence identity;
- the overall result is `infeasible` if an axis proves failure, `admissible`
  only if both axes are admitted, and `open` otherwise;
- audit reconstructs the policy, R3A, R3B, every R3C assessment, and the whole
  feasibility space;
- `ritl strategy-feasibility` exposes the third gate without ranking.

For the 16-entry layout fixture, 13 prior rejections remain visible. A 64-byte
logical envelope admits all three R3B steps because each has an exact 48-byte
sequential logical peak and closed numerical-equivalence evidence. Without an
envelope all three remain open; a 32-byte envelope proves all three
infeasible. These are logical-coordinate claims, not physical-device capacity
claims. Validation is recorded in `MILESTONE_R3C_VALIDATION.md`.

## Research Milestone R3B - applied strategy admission

Implemented as the second gate over an exact R3A choice-space identity:

- content-addressed `ritl.strategy.candidate-space/1` records additionally
  bind the source Execution, Materialization, and Semantic target identities;
- every R3A entry is preserved positionally and by choice identity;
- proposal rejections remain unchanged rather than disappearing from the
  searched family;
- proposal-applicable fusion, tiling, and layout transactions are passed
  through their registered R2 application, machine-open resource rebuild, and
  typed strategy-step composition functions;
- successful entries retain the complete recursively auditable `StrategyStep`;
- second-gate failures retain the strategy kind, typed phase (`Application`,
  `ResourceRebuild`, or `StepComposition`), and exact diagnostic;
- audits re-run R3A, every application/rebuild/composition path, and the full
  candidate-space reconstruction;
- source-choice, execution, materialization, semantic-target, entry, and space
  substitutions are rejected;
- `ritl strategy-candidates` exposes the complete two-gate result.

The 16-entry layout fixture retains 12 proposal rejections, rejects one
structurally proposable `add -> relu` fusion because the registered rule needs
`conv2d -> relu`, and admits two tiled-add steps plus one transpose-layout
step. Its identity is
`544556719335f3b61c94c6659c8d9a77a5ab3dfc14e9f86a6a8f1a1293cafdeb`.
No cost ranking or optimality claim is made. Validation is recorded in
`MILESTONE_R3B_VALIDATION.md`.

## Research Milestone R3A - finite auditable logical choice spaces

Implemented as the first consumer of the frozen R2 contract:

- content-addressed `ritl.strategy.choice-space/1` records bind one exact
  source Dataflow identity, label, finite tiling-count set, and hard choice
  limit;
- the initial deterministic enumerator covers every ordered distinct action
  pair and container for fusion, every requested `(action, tile_count)`, and
  every container for transpose-layout;
- every enumerated choice remains visible and receives either a canonical R2
  rewrite transaction or the exact typed `RewriteTransactionError` that
  rejects it;
- applicability is explicitly scoped to `transaction-proposal`; it does not
  claim that an applied candidate, semantic certificate, resource record, or
  performance result already exists;
- audits recompute every decision and transaction from the source Dataflow,
  then reconstruct the complete choice-space identity;
- duplicate tiling counts, zero limits, malformed source projections, search
  counts above the declared limit, stale sources, tampered decisions, and
  stale spaces are rejected;
- `ritl strategy-space` exposes this finite first gate through the CLI.

The layout fixture enumerates 16 choices for tile counts 2 and 3: 4 are
proposal-applicable and 12 retain explicit rejection evidence. Its choice-space
identity is
`ee12b64c5324c3ea4285c8026f2fc410aeac5fc3bf42435e2106219ca5a74c43`.
Validation is recorded in `MILESTONE_R3A_VALIDATION.md`.

## Research Milestone R2O - initial strategy-contract closure

The first-class strategy phase is closed for its initial linear-path scope:

- `ritl.strategy.r2-closure/1` is a content-addressed implementation audit;
- all milestones R2A through R2O are listed explicitly;
- 35 artifact roles are checked against a frozen schema-and-milestone
  manifest, including every transaction, candidate, resource, step, pipeline,
  physical path, calibration, and closure role;
- all ten `StrategyStepKind` variants have positive evidence and an explicit
  rejected boundary;
- ten cross-milestone invariants cover content identity, logical and physical
  continuity, obligation monotonicity, recursive audit, locality, evidence
  separation, time separation, and finite-path arity;
- negative fixtures reject missing, duplicate, unexpected, and changed schema
  entries, physical-path substitution, and calibration/path arity mismatch;
- the existing pipeline discontinuity and tampering tests remain part of the
  closure evidence;
- `ritl r2-closure` prints the reproducible manifest and audit identity.

The closure identity is
`cb1afb119363054575539ce1d26cde6f0545fad35c90ba1879f7e16f4c4614fd`.
This freezes the initial schemas: incompatible changes require a new schema
version. It does not freeze future additive strategy rules, prove performance,
or extend the physical topology beyond finite directed linear paths.
Validation is recorded in `MILESTONE_R2O_VALIDATION.md`. R3 analytical search
and pruning is now the next research phase.

## Research Milestone R2N - generic finite partition paths

Implemented across the complete R2M partition pipeline:

- immutable, content-addressed `ritl.partition-transfer.path/1` records carry
  an arbitrary finite sequence of destination-store capacities;
- path transactions consume the exact placement and path identities;
- partition application constructs `N + 1` stores, `N` adjacent directed
  links, and one dense event for every `(partition, hop)` pair;
- resource reconstruction derives arbitrary per-store and per-link ledgers
  without fixed relay or link indices;
- structural scheduling derives generic store-and-forward intervals, fragment
  episodes, and one complete no-teleportation genealogy per partition;
- calibrated service records accept exactly one affine law per path link;
- modeled compute gating, rational fragment residence, peak sweeps, and
  capacity feasibility all use the terminal store and complete path rather
  than hard-coded `store2`/`link1` identities;
- the original two-hop CLI and Rust APIs remain supported, while
  `partition-transfer-path` and `model-calibrated-partition-service-path`
  expose arbitrary path arity;
- the Windows CLI now executes its large typed dispatch on an explicitly
  sized worker stack.

The discriminating fixture uses three 16-byte fragments over three links and
four stores. It creates 9 hop events and 3 checked genealogies. Link durations
of 1, 2, and 4 yield a modeled makespan of 18 versus structural makespan 8;
both intermediate stores reach exact 48/48-byte modeled peaks. Validation is
recorded in `MILESTONE_R2N_VALIDATION.md`.

## Research Milestone R2M - exact rational modeled residence

Implemented for the R2L two-link calibrated path:

- every modeled fragment receives distinct source, relay, and destination
  residence episodes with exact rational reservation, validity, and release
  boundaries;
- whole materializations are reconstructed on the modeled compute timeline,
  including retained terminal values;
- the validator checks dense episodes, positive lifetimes, hop-source
  availability, consumer-local availability of every fragment, and terminal
  retention;
- a finite rational event sweep recomputes the exact peak payload and all peak
  times in every store;
- modeled capacity feasibility is derived from those peaks rather than copied
  from the R2J structural schedule;
- `PeakResidence` is now closed for both common R2K assumptions and
  heterogeneous R2L calibrations;
- candidate and resource identities commit to modeled episodes, peak bytes,
  capacities, rational peak times, and feasibility.

The discriminating fixture uses three 16-byte fragments. Its structural relay
peak is 32 bytes, but a downstream link four times slower accumulates all
three fragments and produces an exact modeled relay peak of 48 bytes at times
4 and 5. The modeled makespan is 16 versus a structural makespan of 7.
Validation is recorded in `MILESTONE_R2M_VALIDATION.md`.

## Research Milestone R2L - heterogeneous calibrated link service

Implemented for the R2J two-link partition path:

- immutable calibration records carry a nonzero external evidence commitment,
  positive sample count, dense link identities, and one checked affine law per
  link;
- every calibrated law carries `EvidenceSource::Calibration`, distinct from
  both R2K assumptions and raw `Measurement` evidence;
- `ModelCalibratedPartitionService` transactions consume the exact schedule
  and calibration identities and retain the calibration record explicitly;
- calibrated candidates reject missing, stale, or topology-incompatible link
  sets;
- heterogeneous startup, rate, and exclusivity parameters produce exact
  rational hop intervals and a recomputed modeled makespan;
- the pipeline dump exposes the calibration identity, label, sample count,
  evidence commitment, and every per-link law;
- raw observations remain external and are referenced only by their SHA-256
  commitment;
- modeled peak residence remains explicitly open because heterogeneous link
  rates can change fragment accumulation at relay stores.

The tiled fixture uses 32 externally committed samples. `link0` has duration
`3/2` per 24-byte fragment, while `link1` has duration `9/4`; the modeled
makespan becomes 9. The R2J structural makespan remains 6. Validation is
recorded in `MILESTONE_R2L_VALIDATION.md`.

## Research Milestone R2K - affine service time for partition hops

Implemented for the R2J two-partition/two-link schedule:

- immutable `ModelPartitionService` transactions consume the exact fragment
  schedule identity;
- an explicit affine law `startup + payload * time_units / payload_bytes` is
  attached to every link without changing the structural R2J schedule;
- startup, rate denominator, rate numerator, and rational arithmetic are
  checked before a candidate is admitted;
- every partition-hop receives an exact rational start, completion, and
  duration;
- modeled hops preserve store-and-forward causality and can require exclusive
  non-overlap on each link;
- consumer compute is gated by completion of every destination fragment and a
  new exact rational makespan is derived;
- the model and resource record carry `evidence_source: assumption` and
  `resource_status: modeled-not-measured`;
- modeled service becomes an independent component of typed pipeline physical
  state after the R2J schedule identity;
- exact R2J store peaks are retained because this initial common service law
  preserves the canonical event ordering.

With startup `1/2` and rate `24 bytes / 1 time unit`, every 24-byte fragment
hop lasts `3/2`. The tiled fixture has modeled makespan `15/2`, while the R2J
structural makespan remains 6 abstract units. No device calibration or
measurement is claimed. Validation is recorded in
`MILESTONE_R2K_VALIDATION.md`.

## Research Milestone R2J - scheduled partition fragments over a multi-hop path

Implemented for the R2H two-partition/two-link path:

- immutable `SchedulePartitionTransfer` transactions consume the exact
  partition-movement identity;
- one typed timed-hop interval is constructed for every `(partition, link)`
  event;
- each link is serialized while adjacent links may overlap as a
  store-and-forward pipeline;
- fragment residence subjects are distinct from whole materializations;
- each fragment receives source, relay, and destination episodes with
  reservation and validity boundaries;
- the validator checks dense identities, positive intervals, exclusive-link
  non-overlap, hop-source availability, consumer-local availability of every
  fragment, retained whole objects, and complete fragment genealogy;
- one no-teleportation path is derived per fragment;
- a finite event sweep includes both fragment and whole-object episodes and
  reports exact peaks in all three stores;
- typed `schedule-partition-transfer` strategy steps produce an independent
  schedule identity and compose after `partition-transfer`.

The tiled fixture creates four timed hop events, nine replica episodes and two
genealogy paths. Its deterministic pipeline has makespan 6 abstract units and
peaks of 96/48/96 bytes in 128/48/128-byte stores. These are structural units,
not calibrated latency. Validation is recorded in
`MILESTONE_R2J_VALIDATION.md`.

## Research Milestone R2I - augmented transfer schedule and replica legality

Implemented for the complete-object R2G movement path:

- immutable `ScheduleTransfer` transactions consume the exact movement
  identity and select its already-declared materialized value;
- pipeline physical state now carries independent layout, placement, movement,
  and schedule identities;
- `PlacedAugmentedExecution` inserts both
  `producer -> transfer0` and `transfer0 -> consumer` precedence;
- a deterministic abstract-unit scheduler places producer ancestors in
  `store0`, consumers and descendants in `store1`, and rejects any additional
  cross-store value that would need an undeclared transfer;
- dense replica episodes distinguish reservation from validity, compute
  origins from copy origins, and finite release from retained observation;
- the Chapter 2 residence validator derives a no-teleportation certificate;
- the Chapter 2 per-store sweep derives exact scheduled peaks and an explicit
  capacity-feasibility result;
- typed `schedule-transfer` strategy steps close the scheduling dependency,
  span, overlap, makespan, schedule, peak-residence, and resource-ledger
  obligations;
- audited
  `tiling -> layout -> placement -> transfer -> schedule-transfer`
  composition and CLI execution.

For the tiled walkthrough with 128-byte stores, the constructed plan has four
abstract time units, five replica episodes, one checked no-teleportation path,
and feasible 48/96-byte store peaks. These units are structural schedule time,
not machine latency: link service rate, device binding, backend code, and
measurements remain open. Partition-fragment scheduling is deliberately left
for R2J. Validation is recorded in `MILESTONE_R2I_VALIDATION.md`.

## Research Milestone R2H - partitioned multi-hop movement

Implemented as the second explicit movement strategy rule:

- immutable `PartitionPlacement` transactions consuming one exact placement;
- checked nontrivial partition count, divisibility of the physical element
  span, and relay/destination capacities;
- private-field `ritl.partition-transfer.candidate/1` candidates containing an
  exact disjoint cover of the placed physical representation;
- a typed three-store/two-link path
  `store0 -> relay0 -> store1`;
- one explicit hop event per `(partition, link)` pair;
- private-field `ritl.partition-transfer.machine-open-resources/1` records
  with per-store peaks, per-link payload/message counts, total network payload,
  event count, path length, and partition transaction granularity;
- typed `partition-transfer` strategy steps and CLI syntax
  `partition-transfer:value:count:relay_capacity:destination_capacity`;
- audited `tiling -> layout -> placement -> partition-transfer` composition.

The fixture partitions the 48-byte physical representation into two disjoint
24-byte intervals. Each interval crosses two links, yielding 2 messages and
48 bytes per link, 4 hop events, and 96 aggregate network bytes. This is a
physical-span partition, not yet a semantic tensor-axis shard. Validation is
recorded in `MILESTONE_R2H_VALIDATION.md`.

## Research Milestone R2G - explicit stores, links, and transfer events

Implemented as the first explicit movement strategy rule:

- pipeline physical state now carries independent layout, placement, and
  movement identities;
- immutable `TransferPlacement` transactions consume one exact placement and
  select a destination capacity and aligned byte offset;
- direct reuse of the Chapter 2 `Store`, `DirectedLink`,
  `FiniteMemoryHierarchy`, and `TransferAction` types;
- private-field `ritl.transfer.candidate/1` candidates declaring `store0`,
  `store1`, directed `link0`, and one complete-object `transfer0` event;
- source-placement, value, footprint, destination alignment, and capacity
  checks;
- private-field `ritl.transfer.machine-open-resources/1` records with exact
  per-store peaks, link payload, message count, event count, and transaction
  granularity;
- typed `transfer-placement` strategy steps and CLI syntax
  `transfer:value:destination_capacity_bytes:destination_offset_bytes`;
- audited `tiling -> layout -> placement -> transfer` composition.

The fixture retains a 48-byte replica in `store0` and declares a 48-byte copy
in `store1`, producing one 48-byte message on `link0`. The link has no timing
model, and transfer scheduling, legality over time, bandwidth, and latency
remain open. Validation is recorded in `MILESTONE_R2G_VALIDATION.md`.

## Research Milestone R2F - physical pipeline state and placement

Implemented as the first consumer of an applied layout:

- pipeline edges now carry typed `StrategyPhysicalState` in addition to the
  logical Dataflow fingerprint;
- layout steps produce a content-addressed layout identity, and placement
  steps must consume that exact identity;
- immutable `PlaceLayout` transactions select the same rank-2 `f64`
  intermediate, a store capacity, and an aligned byte offset;
- private-field `ritl.placement.candidate/1` candidates bind the layout to the
  initial fixed store `store0` with exact footprint and end offsets;
- capacity and eight-byte alignment are checked before application;
- private-field `ritl.placement.machine-open-resources/1` records close the
  exact per-store peak and capacity slack while leaving links and transfers
  open;
- typed `place-layout` strategy steps and CLI syntax
  `place:value:capacity_bytes:offset_bytes`;
- audited `tiling -> layout -> placement` composition, with rejection of any
  step that would silently forget physical state.

The `2 x 3` fixture occupies 48 bytes at byte offset 8 in a 64-byte store,
ending at byte 56 with 8 bytes of capacity slack. Validation is recorded in
`MILESTONE_R2F_VALIDATION.md`.

## Research Milestone R2E - applied transpose layout

Implemented as the fourth functional transformation rule:

- immutable `TransposeLayout` transactions selecting one materialized rank-2
  intermediate and its complete producer/consumer access boundary;
- checked intermediate role, nonempty access boundary, bounded finite
  coordinate domain, and dense transpose bijection;
- private-field, content-addressed `ritl.layout.candidate/1` candidates;
- explicit logical-to-physical offsets and an independently enumerated inverse
  map for every coordinate;
- one conjugated access record for every producer/consumer relation, tied to
  both the source logical relation and physical map identities;
- fresh logical safety and weak-forward-simulation checks plus Chapter 4
  state-conjugacy certification;
- private-field `ritl.layout.machine-open-resources/1` records separating
  logical footprint bytes from physical span units;
- preservation checks for logical work, span, boundary events, and exact
  sequential liveness;
- typed terminal `transpose-layout` strategy steps and CLI syntax
  `layout:value`;
- audited `tiling -> layout` composition and explicit rejection of a
  nonterminal layout until layout identity enters the common pipeline state;
- an end-to-end `2 x 3` matrix fixture.

The fixture maps row-major logical coordinates through offsets
`[0, 2, 4, 1, 3, 5]`, conjugates two action accesses, preserves a 48-byte
logical materialization, and has physical span 6 with zero padding in
`f64-element` units. It creates no physical-transfer claim. Validation is
recorded in `MILESTONE_R2E_VALIDATION.md`.

## Research Milestone R2D - applied ReLU rematerialization

Implemented as the third functional transformation rule:

- immutable `RematerializeValue` transactions selecting a pure producer, one
  retained consumer, one rematerialized consumer, and a non-observable value;
- checked unique production, exactly two consumers, producer availability,
  acyclic serialization, and exact-reference ReLU applicability;
- private-field, content-addressed `ritl.rematerialization.candidate/1`
  candidates with a new execution value, slot, action, materialization, and
  rebuilt precedence closure;
- registered `RematerializedReference` weak-summary semantics, which relates a
  second exact evaluation to an already-completed semantic operator without
  advancing that operator twice;
- fresh safety, weak-forward-simulation, and exact-rematerialization
  certificates;
- private-field `ritl.rematerialization.machine-open-resources/1` records that
  count recomputation, logical boundary growth, primitive span, critical path,
  and exact sequential logical liveness;
- typed `rematerialize-relu` strategy steps and recursive support in generic
  heterogeneous pipelines;
- CLI syntax
  `remat:Producer:RetainedConsumer:RematerializedConsumer:value`;
- an end-to-end fork/join ReLU fixture.

The fixture adds 8 ReLU evaluations, 2 primitive span levels, 128 logical
boundary bytes, and 2 logical events while preserving the exact 128-byte
sequential logical peak. Physical traffic and machine time remain open.
Validation is recorded in `MILESTONE_R2D_VALIDATION.md`.

## Research Milestone R2C - applied Add tiling and heterogeneous pipelines

Implemented as the second functional transformation rule:

- immutable `TileAdd { action, count }` rewrite transactions with checked
  two-input/one-output structure, nontrivial tile count, and exact divisibility
  of the output coordinate domain;
- private-field, content-addressed `ritl.tiling.candidate/1` values;
- expansion of one exact-reference `add` action into registered
  `tile_add_partial` actions plus one `tile_add_finalize` action;
- reconstruction of Execution IR identities, precedence, auxiliary values and
  slots, declared tile materializations, registered Dataflow, and rewrite
  projection;
- fresh exact slot-safety and weak-forward-simulation certificates using the
  existing tile auxiliary invariant;
- private-field `ritl.tiling.machine-open-resources/1` reconstruction with
  exact typed work, primitive span, completion-cut logical liveness, and
  whole-container logical boundary ledgers;
- typed `tile-add` strategy steps under the shared `ritl.strategy.step/1`
  envelope;
- generic `StrategyStep::{Fusion,Tiling}` pipelines with recursive
  kind-specific audit;
- heterogeneous CLI syntax through `strategy-pipeline --steps`;
- an end-to-end `fusion -> tiling` CNN fixture.

The registered two-way tiling preserves 72 pointwise additions, introduces an
explicit finalize level, and keeps physical traffic, messages, machine timing,
backend code, and measurements open. Validation is recorded in
`MILESTONE_R2C_VALIDATION.md`.

## Research Milestone R2B - composable strategy pipelines

Implemented over the typed R2A fusion step:

- private-field, content-addressed `ritl.strategy.pipeline/1` values;
- ordered ownership of every immutable typed step and its nested R1 artifacts;
- exact output-to-input Dataflow fingerprint equality at every pipeline edge;
- explicit typed edge records carrying producer, consumer, and shared boundary;
- obligation keys scoped by the identity of the step that introduced them;
- cumulative closed/open ledgers without merging equal obligation kinds from
  distinct transformations;
- recursive audit of every transaction, candidate, resource record, step, and
  boundary from the original execution/materialization/dataflow triple;
- rejection of empty pipelines, duplicate steps, discontinuity, stale initial
  state, inconsistent scoped ledgers, and tampering;
- the `strategy-pipeline` CLI command and a real two-convolution fixture.

The two-fusion trace contains 2 steps, 1 exact intermediate boundary, 32
closed scoped obligations, and 20 open scoped obligations. Validation is
recorded in `MILESTONE_R2B_VALIDATION.md`.

## Research Milestone R2A - typed fusion strategy step

Implemented over the complete R1D -> R1E -> R1F vertical slice:

- private-field, content-addressed `ritl.strategy.step/1` values;
- ownership of the immutable transaction, applied candidate, and machine-open
  resource record rather than loose digest-only provenance;
- explicit source and output dataflow fingerprints defining the functional
  composition boundary;
- a canonical three-phase trace: proposal validation, candidate rebuild, and
  resource rebuild;
- per-phase sets of newly closed obligations;
- one monotone resolution entry for every obligation introduced by the
  transaction, carrying either its closing phase/evidence or `Open`;
- rejection of mismatched transaction/candidate/resource chains, dropped or
  contradictory obligations, source-boundary mismatches, and tampering;
- independent canonical rederivation of all nested R1 artifacts during audit;
- the `strategy-step` CLI command.

The CNN trace closes 11 obligations at candidate reconstruction and 5 more at
resource reconstruction, leaving 10 explicitly open. Validation is recorded
in `MILESTONE_R2A_VALIDATION.md`.

## Research Milestone R1F - machine-open fusion resource reconstruction

Implemented for the R1E tiny-CNN fusion candidate:

- private-field, content-addressed
  `ritl.fusion.machine-open-resources/1` records tied to the exact fusion
  candidate;
- registered Chapter 6 work extraction for `conv2d`, `relu`, and
  `fused_conv2d_relu` under an explicit typed-primitive convention;
- exact precedence critical path under a declared primitive-dependency-depth
  convention, without interpreting the result as machine time;
- exact source and transformed sequential logical-liveness optima;
- explicit whole-container logical action-boundary events and payloads,
  distinguished from physical transfers and messages;
- canonical rederivation, source/transformed dataflow audits, and tampering
  rejection;
- fresh closure of the resource-ledger artifact plus work, span, logical peak
  residence, and critical-path rebuild obligations;
- explicit retention of physical traffic, messages, workspace, full
  footprint, overlap, makespan, machine, backend, and measurement obligations;
- the `fusion-resources` CLI command.

For the CNN, fusion preserves typed work and primitive span, removes two
logical boundary events totaling 1,152 bytes, and leaves the 576-byte
completion-cut logical peak unchanged. Validation is recorded in
`MILESTONE_R1F_VALIDATION.md`.

## Research Milestone R1E - rebuilt and semantically certified fusion candidate

Implemented for the tiny-CNN `conv2d` + `relu` strategy step:

- private-field, content-addressed `ritl.fusion.candidate/1` values derived
  from an audited R1D transaction, without mutating the source objects;
- quotient reconstruction of Execution IR, including dense identities and
  preserved precedence from the fused fragment to later actions;
- elimination of the internal execution value, slot, logical container, and
  declared materialization for `features_linear`;
- registered `fused_conv2d_relu` exact-reference execution and NCHW access
  geometry rules;
- independently rebuilt dataflow graph and rewrite projection;
- fresh exact slot-safety and weak-forward-simulation certificates;
- semantic composition and exact-reference numerical equivalence closed only
  for the registered rule;
- resource ledgers, schedules, machine binding, backend artifacts, and
  measurements retained as explicit open obligations;
- canonical reconstruction audit and the `fusion-candidate` CLI command.

Validation is recorded in `MILESTONE_R1E_VALIDATION.md`.

## Research Milestone R1D - immutable rewrite transactions

Implemented for fusion proposals over the R1C projection:

- private-field, content-addressed `ritl.rewrite.transaction/1` values bound to
  an exact source dataflow fingerprint;
- typed selection of predecessor, successor, logical intermediate, producing
  access, and consuming access;
- seven checked structural fusion preconditions, including primitive
  precedence, unique producer/consumer, and non-output intermediate;
- reuse of the existing Chapter 4 transformation classes and executable
  rebuild-component closure;
- explicit retained versus invalidated artifact manifest;
- open semantic-composition, numerical-equivalence, artifact-rebuild, and
  resource-rebuild obligations;
- canonical transaction rederivation with stale-source and tampering rejection;
- `dataflow-rewrite ... --fuse A:B:value`, which reports
  `application_status: not-applied`.

Validation is recorded in `MILESTONE_R1D_VALIDATION.md`.

## Research Milestone R1C - explicit rewrite graph and visualization

Implemented for the logical dataflow layer:

- self-contained action records in `DataflowGraph`, checked against Execution
  IR during every audit;
- canonical first-class action, logical-store, and access nodes with stable
  typed identities;
- directed read paths `store -> access -> action`, write paths
  `action -> access -> store`, and both paths for updates;
- primitive precedence retained as a separate arc kind;
- source-fingerprinted `ritl.dataflow.rewrite/1` projections with independent
  canonical reconstruction and stale/tampering rejection;
- deterministic Graphviz DOT output through `dataflow-ir --format dot`;
- no physical-allocation, address, movement, bandwidth, or latency claims.

Validation is recorded in `MILESTONE_R1C_VALIDATION.md`.

## Research Milestone R1B - declared and registered access geometry

Implemented for the tiny-CNN path in the non-normative research layer:

- explicit provenance distinguishing conservative whole-container geometry,
  declared geometry, and registered geometry;
- a checked NCHW/OIHW `conv2d` rule with positive stride and dilation,
  nonnegative padding, and grouped channels;
- exact convolution iteration domain `(n,g,co,ho,wo,ci,kh,kw)`;
- affine grouped input, weight, and output maps, including stride, dilation,
  and negative padding offsets;
- guarded input fibres and exact reindex-image subsets so implicit padding is
  never misclassified as an out-of-bounds container access;
- a checked identity-shaped elementwise rule for `relu`;
- audit-time rederivation of every registered relation from action attributes
  and tensor signatures;
- explicit rejection of inconsistent output extents, invalid group divisors,
  zero stride/dilation, and overflowing affine geometry;
- `dataflow-ir --geometry registered` in text or structured JSON.
- source-level `dataflow <name> for <execution>` declarations with explicit
  action/value endpoints, finite parallel domains, affine maps, subsets,
  guards, and declaration identities;
- HIR rejection of unknown endpoints, duplicate/zero dimensions, rank
  mismatches, nonlinear maps, and incoherent read/write boundaries;
- partial refinement: undeclared relations remain conservative rather than
  being guessed;
- content identities for declared relations, rechecked during graph audit;
- `dataflow-ir --geometry declared --declaration <name>`.

These are logical access fibres, not physical loads or measured traffic.
Validation is recorded in `MILESTONE_R1B_VALIDATION.md`.

## Research Milestone R1A - Rust-native logical dataflow IR

Implemented from the non-normative RITL research roadmap:

- explicit logical data containers with stable identities, tensor signatures,
  roles, source spans, execution-value bindings, and optional declared
  materialization bindings;
- typed read, write, and proof-carrying update relations;
- whole and rectilinear subsets, affine reindexing, access multiplicity, and
  constant or proof-qualified parametric parallel domains;
- hierarchical region identities and exact retention of primitive execution
  precedence;
- stale execution/materialization fingerprint rejection;
- a conservative whole-container lowering that never infers internal kernel
  traffic from an action call;
- deterministic `ritl.dataflow/1` text and structured JSON dumps;
- `dataflow-ir <file> --plan <name> [--format text|json|dot]`;
- end-to-end conformance on the tiny CNN.

This milestone is research-layer infrastructure, not a new normative theorem.
Physical stores, addresses, devices, movement, bandwidth, latency, and machine
binding remain absent. Validation is recorded in
`MILESTONE_R1A_VALIDATION.md`.

## Milestone 7G - Chapter 7 closure and exercise conformance

Implemented from Section 7.8 of revision 2.6:

- executable conformance dossiers for Exercises 7.1-7.11;
- nearest-level uniform codec-error certificates and an exact unequal-error
  counterexample for equal-width codebooks;
- finite-benchmark auditing that keeps empirical error distinct from a
  uniform-domain certificate;
- cross-milestone checks for footprint, admission status, floating-point
  domains, reductions, mixed precision, quantization, conditioning, pruning,
  and online attention;
- a non-normative closure record that inventories Milestones 7A-7G and keeps
  external proof, machine-binding, and future stateful obligations open;
- the `chapter7-closure` standalone CLI command;
- the Chapter 7 numerical API marked ready to freeze at this boundary.

Validation is recorded in `MILESTONE_7G_VALIDATION.md`.

## Milestone 7F - controlled numerical specializations

Implemented from Section 7.7 of revision 2.6:

- Definition 7.41 structural encoder/decoder declarations with admitted
  domain, malformed-code policy, and distinct lossless/lossy evidence;
- Proposition 7.42's zero codec term for exact reconstruction without any
  resource-record retention claim;
- Proposition 7.43 fixed-mask finite-`Lp` power and `Linf` pruning errors;
- exact finite-domain losslessness checks for structural sparsity;
- Theorem 7.44 deterministic best-k support with explicit tie, non-real,
  fewer-nonzero, index-order, allocation, and event-count policies;
- Proposition 7.45's softmax `Linf`-to-`L1` constant and exact-attention
  perturbation envelope;
- Theorem 7.46's componentwise online-state recurrence with per-block tubes,
  local errors, sensitivity matrices, exponential domains, and exception
  policies;
- Equations 7.121-7.122 online normalization and observation certificates;
- exact executable conformance with Exercise 7.11;
- the `online-attention-bound` standalone CLI command.

Validation is recorded in `MILESTONE_7F_VALIDATION.md`.

## Milestone 7E - stability, conditioning, and observation propagation

Implemented from Section 7.6 of revision 2.6:

- Definition 7.31 absolute condition-modulus certificates and exact finite
  enumeration over declared normed domains;
- distinct Definition 7.32 forward-defect and backward-error carriers,
  including an explicit infinite backward radius;
- Theorem 7.33 conversion of finite backward stability through conditioning;
- Theorem 7.35 forward representation-stability-observation propagation;
- Corollary 7.36 backward-stability propagation;
- explicit `D`, `q(D)`, `R`, `F(D)`, `F(q(D))`, `A(q(D))`, and `T`
  compatibility obligations;
- componentwise linear propagation and executable Example 7.37;
- Definition 7.38 robustness-radius certificates and Proposition 7.39's
  strict observation-boundary assessment;
- Proposition 7.40's exact rational top-one margin/radius certificate;
- the `observation-bound` standalone CLI command.

Validation is recorded in `MILESTONE_7E_VALIDATION.md`.

## Milestone 7D - affine and block quantization

Implemented from Section 7.5 of revision 2.6:

- exact saturating affine encode/decode with declared code endpoints, scale,
  zero point, deterministic integer tie rule, and unused code patterns;
- Theorem 7.25's mutually exclusive rounding and clipping branches;
- exact uniform domain envelopes using the sharper maximum law;
- Proposition 7.26's symmetric minimax radius, scale, and error;
- validated contiguous block partitions and coordinatewise error envelopes;
- Theorem 7.27 norm certificates, with exact `Lp` power bounds and `Linf`;
- executable Example 7.28 without host floating-point approximations;
- Proposition 7.29's exact three-array structure-of-arrays offsets, padding,
  aligned footprint identity, and distinct boundary-event maps;
- executable Example 7.30 and the `quantized-footprint` CLI command.

Validation is recorded in `MILESTONE_7D_VALIDATION.md`.

## Milestone 7C - accumulation, reduction order, FMA, and mixed precision

Implemented from Section 7.4 of revision 2.6:

- exact accumulated perturbation coefficient `gamma_k(u)` with its `ku < 1` gate;
- heterogeneous product bounds without independence assumptions;
- explicit sequential and balanced binary reduction trees;
- tree identity, leaf-depth, rounded-height, and operation-count auditing;
- Theorem 7.19 absolute and condition-number-relative reduction certificates;
- Example 7.20's exact sequential and balanced coefficients;
- ties-to-even and the order-dependent three-term counterexample;
- distinct separate multiply-add and FMA evaluation maps;
- Proposition 7.21's separate and fused local bounds and range obligations;
- Theorem 7.22's mixed-precision dot-product certificate from a concrete tree;
- exact-product-embedding, reachable-domain, product-sum, and reference-result proofs;
- executable Example 7.23 bounds;
- the `reduction-gamma` standalone CLI command.

Validation is recorded in `MILESTONE_7C_VALIDATION.md`.

## Milestone 7B - finite binary geometry and domain-qualified rounding

Implemented from Section 7.3 of revision 2.6:

- exact Definition 7.12 binary scale parameters `(u, alpha, nu, Omega)`;
- exact subnormal grid and normal-binade spacing from Proposition 7.13;
- signed exact rational decoded values without floating host arithmetic;
- deterministic finite round-to-nearest with explicit enumeration limits;
- normal relative, gradual-underflow absolute, and mixed finite laws;
- reachable exact-result envelopes gating every primitive local theorem;
- separate subnormal-input/result, FTZ, overflow, division-by-zero, invalid,
  NaN-propagation, signed-zero, and observable-flag declarations;
- infinity, saturation, NaN, and trap outcomes outside real-valued delta laws;
- Proposition 7.15 counterexamples to a global relative-error model;
- complete executable conformance with Example 7.16;
- the `floating-format` standalone CLI command.

Accumulation, reduction trees, FMA, and mixed-precision dot products remain
Milestone 7C. Validation is recorded in `MILESTONE_7B_VALIDATION.md`.

## Milestone 7A - numerical realization and certified admission interface

Implemented from Sections 7.2–7.2.3 of revision 2.6:

- the complete six-field realization carrier `(Rep, Conv, Prim, Exc, Eval, Pack)`;
- typed and single-valued required lookups;
- explicit deterministic evaluation order and commutation proofs;
- totality evidence for finite maps consumed by the Chapter 6 extractor;
- the complete Definition 7.9 certificate field structure;
- exactly three derived states: `certified`, `rejected`, and `open`;
- the rule that a loose upper bound above tolerance is open, not rejected;
- Equation 7.18 dependency closure over fourteen Chapter 6 coordinates, from
  an extractor-specific dependency manifest with coverage proof;
- fresh derivations for required coordinates and equality/dependency evidence
  for retained coordinates;
- independent validation of reference and rebuilt Chapter 6 records;
- the `numerical-admission-status` standalone CLI command.

At Milestone 7A, representation-specific theorems were deferred. Milestones
7B-7G now implement finite binary geometry, accumulation, quantization,
stability, controlled specializations, and whole-chapter exercise conformance.
Validation of the original generic
interface is recorded in `MILESTONE_7A_VALIDATION.md`.

## Compiler tooling - complete resolved HIR dump

Implemented:

- `dump-hir` with exhaustive human-readable text output;
- `dump-hir --format json` with a `ritl.hir/1` schema envelope;
- serialization of the actual `ResolvedProgram`, all nested HIR declarations,
  IDs, attributes, proof methods, and source spans;
- independent JSON parsing against the tiny CNN fixture;
- a regression test covering semantic, execution, materialization, and span data.

The former `hir` and `check-hir` summary commands remain unchanged. See
`HIR_DUMP.md`.

## Milestone 6F - controlled kernel specializations

Implemented from Section 6.8 of revision 1.9:

- frozen-index embedding references, distinct rows, and multiplicities;
- direct-gather and retain-referenced-row candidate ledgers;
- shape-only unique-row bounds without an unlicensed average;
- valid convolution extent checks for stride and dilation;
- exact convolution work, weight geometry, and spatial input fibers;
- distinct indexed-view and materialized-im2col lowering candidates;
- fixed duplicate-free token/expert routing relations;
- exact route work, access multiplicities, payloads, and tokenwise events;
- expert-packed event projection with an explicitly open full-record obligation;
- explicit fiber and degree-vector resource limits;
- three standalone controlled-specialization CLI commands.

Validation is recorded in `MILESTONE_6F_VALIDATION.md`.

## Milestone 6E - fixed-shape attention by certified composition

Implemented from Section 6.7 of revision 1.9:

- fixed `(B, Ha, m, n, d, dv, omega)` attention geometry;
- exact Proposition 6.18 typed work and Q/K/P/V access identities;
- separate external and score/probability boundary ledgers;
- exact materialized and row-streaming candidate payload/event plans;
- per-store raw peaks and the Equation 6.56 repeated-scan difference;
- exact local left-fold primitive depth and typed chain demand;
- explicit nonempty block partitions for online softmax;
- exact online work, event, payload, and raw-peak identities;
- a Proposition 6.19 exact-real witness that rejects finite-precision overclaiming;
- executable conformance with transformer-shaped Example 6.20;
- two standalone attention CLI commands.

Validation is recorded in `MILESTONE_6E_VALIDATION.md`.

## Milestone 6D - pointwise maps, normalization, and composition

Implemented from Sections 6.6-6.6.2 of revision 1.9:

- exact coordinatewise pointwise work from Equation 6.41;
- row-reduction work and symbolic primitive depth from Equation 6.42;
- an explicit numerical-contract gate on balanced reassociation;
- exact two-pass layer-normalization work and access ledgers;
- separate retain-row and three-pass-stream input residence candidates;
- exact materialized/fused work and directed-payload composition identities;
- mandatory refinement, occurrence, and numerical-order certificates;
- explicit `Open` fused raw peak and chain-demand results with rebuild obligations;
- four standalone M6D CLI commands.

Validation is recorded in `MILESTONE_6D_VALIDATION.md`.

## Milestone 6C - finite access calculus and dense contractions

Implemented from Sections 6.3-6.5 of revision 1.9:

- explicit finite iteration domains and total operand access maps;
- read/write roles, reference count, distinct-element count, and exact multiplicity maps;
- executable Proposition 6.9 identities with malformed-map rejection;
- fixed per-iteration typed primitive multisets and Equation 6.17 aggregation;
- logical element-copy event partitions and Proposition 6.12 repartition certificates;
- rejection of inconsistent carried widths for one logical element;
- Example 6.10 broadcast-affine references, multiplicities, work, and once-crossing payload;
- Example 6.14 sliding-window versus separate-load stencil ledgers;
- dense contraction work and access identities from Equations 6.32-6.33;
- exact output-stationary and weight-stationary tiled ledgers from Equations 6.34-6.40;
- Example 6.16's exact `256 KiB` payload saving versus `160` additional events;
- explicit crossed Pareto result without a stationary-dataflow or latency theorem;
- three standalone M6C CLI commands.

Validation is recorded in `MILESTONE_6C_VALIDATION.md`.

## Milestone 6B - formal machine-open kernel demand record

Implemented from Chapter 6 of revision 1.9:

- the four frozen extraction arguments `(K, pi, Bdry, Acct)` with distinct identities;
- the complete machine-open carrier of Definition 6.5 and Equation 6.9;
- finite augmented action-poset validation, including cycle rejection;
- per-action typed symbolic demand under a declared primitive alphabet;
- individual unrounded raw allocations with exposed reserve/release lifetimes;
- reservation and simultaneity witnesses without physical allocation quanta;
- logical element widths and Definition 6.11 event-payload reconstruction;
- per-boundary payload and event counts without physical-transaction claims;
- required modes, numerical contract, provenance, and machine-open identity;
- field-level certificates with unit, hypotheses, witness/obligation, status,
  and independent evidence source;
- the Section 6.9 candidate-wise handoff audit, with machine supply absent by construction;
- an executable Exercise 6.3 affine-kernel record through `affine-record`;
- closure of `RITL-OPEN-CH6-DEMAND-RECORD` by revision 1.9.

The revision 1.8 `KernelDemandDraft` remains available as a historical,
domain-separated provisional type. It is not silently promoted to the revision
1.9 record. Validation is recorded in `MILESTONE_6B_VALIDATION.md`.

## Milestone 6A - Chapter 6 opening and machine-open demand draft

Implemented in source:

- a separate `ritl-kernel-demand` crate with no machine supply fields;
- exact candidate-relative coordinates `(P,F,D,Braw,QB,NB)` from Table 6.1;
- exact boundary-specific arithmetic intensity without latency interpretation;
- lookup-versus-dense and streaming-versus-resident witnesses for Proposition 6.1;
- Exercise 6.1 conformance at `n=16` and preservation of the full joint vector;
- explicit `Open` latency ordering before machine binding;
- Exercise 6.2 audits for physical traffic, store fit, elapsed span, and equal-intensity latency claims;
- a structurally audited `KernelDemandDraft` that always reports
  `SpecMissingFormalDefinition`;
- `OPEN_SPEC_ISSUE.md` documenting the missing formal record definition in revision 1.8;
- three standalone Chapter 6 CLI commands.

The draft is not a normative complete demand record. Its promised tuple and
accounting contract are absent from revision 1.8. Validation is recorded in
`MILESTONE_6A_VALIDATION.md`.

## Milestone 4C - transformation graph and deterministic decisions

Implemented in source:

- exact finite directed observational discrepancy with its one-sided orientation;
- pseudometric-only composition of transformation-error upper bounds;
- certified finite transformation graphs whose nodes are admissible records paired
  with feasible fully specified plans;
- fixed comparability declarations covering semantics, parameters, domain, numerical
  budget, hardware, placements, workload, and accounting conventions;
- exact jointly attained resource vectors and proof-carrying transformation edges;
- exact-vector Pareto dominance and safe pruning for certified coordinatewise
  nondecreasing objectives;
- sufficient interval dominance using candidate upper bounds against target lower bounds;
- deterministic decision instances, family lower bounds, constructed upper endpoints,
  multiplicative proof gaps, optimum closure, and deadline logic;
- standalone error-composition, Pareto-frontier, and decision-sandwich CLI commands.

M4C deliberately excludes stochastic arrivals, percentile objectives, measurements as
proof, and machine-model details not yet implemented. Validation is recorded in
`MILESTONE_4C_VALIDATION.md`.

## Milestone 4B - concrete transformation checkers

Implemented in source:

- exact fusion of a cover relation with a checked transition-composition artifact;
- exact rebuilt fusion and rematerialization plan ledgers;
- the fusion-capacity counterexample, which prevents unconditional improvement claims;
- finite-domain exact tiling with explicit extraction, tile maps, reconstruction,
  dependency safety, and numerical contract;
- an explicit binary32 reduction-reassociation counterexample;
- exact stencil tiling payload/message/launch/footprint identities and a separately
  typed affine service-model approximation;
- exact pure deterministic rematerialization and its strict serial break-even model;
- injective physical layouts and exact state conjugacy across the whole semantic boundary;
- row-padding and packed-quantization footprint identities;
- reachable-domain Lipschitz error propagation as an upper bound, with a distinct
  insufficient-certificate outcome when it exceeds budget;
- four standalone M4B CLI commands.

M4B's individual certificates are now consumable by the M4C graph above. Validation is recorded in
`MILESTONE_4B_VALIDATION.md`.

## Milestone 4A - complete implementation records

Implemented in source:

- separate declaration and complete-record content identities;
- immutable references to execution, materialization, hierarchy, placement,
  residence, and resource-requirement artifacts;
- explicit movement-not-modeled and requirement-not-applicable states;
- machine-open versus machine-bound execution families;
- proof ledger with independent mathematical status and evidence provenance;
- quantitative ledger with units and the seven Chapter 4 classifications;
- exact plan vector `(F,(Q_e),(N_e),(M_h^max),C_max)` for machine-bound plans;
- per-claim resource-completeness checking;
- executable Table 4.1 rebuild obligations;
- partial transformation certification with preconditions, fresh semantic
  proof, tolerance budget, rebuilt record, and stale-resource rejection;
- standalone `transformation-rebuild-map` CLI command.

M4A's generic envelope is now consumed by the concrete M4B checkers above.
Validation is recorded in `MILESTONE_4A_VALIDATION.md`.

## Milestone 3C - universal execution-time bounds

Implemented in source:

- exact rational time, operation, payload, and hard-rate quantities;
- renewable-resource conservation for independent boxes and certified coupled facets;
- separate storage-residence conservation;
- work/span, average parallelism, processor lower bound, and Brent-Graham upper bound;
- joint service frontiers without mixing incompatible implementation plans;
- Roofline time/rate envelopes with explicit non-attainment status;
- occupied startup, message count, lane volume, and indivisible-message bounds;
- cut-bandwidth and distinct full-duplex/shared-half-duplex combination laws;
- deterministic no-reuse throughput and one-sided deadline rejection;
- five standalone CLI certificate commands.

M3C never promotes a service lower bound to a latency prediction and never
uses a deterministic certificate to predict percentile latency. Validation is
recorded in `MILESTONE_3C_VALIDATION.md`.

The following M4A boundary is implemented in the section above.

## Milestone 3B — analytical I/O bounds

Implemented in source:

- exact weighted incoming/outgoing boundaries for arbitrary action blocks;
- fixed-order contiguous partition certificates `Phi_K(P)`;
- exhaustive `min_order max_partition` evaluation with an explicit order limit;
- compulsory/partition combination by maximum rather than double counting;
- classical scalar GEMM compulsory and Loomis-Whitney phase lower terms;
- rectangular `B x d` by `d x h` lower-bound specialization;
- output-stationary blocked GEMM with exact constructed traffic and peak;
- distinct `LowerBound<Words>`, `Exact<Words>`, and `UpperBound<Words>` roles;
- `io-partition-bound` and standalone `gemm-bound` CLI commands;
- checked overflow, invalid tile, deterministic order, and textbook examples.

M3B keeps scalar words distinct from bytes and payload distinct from elapsed
time. Validation is recorded in `MILESTONE_3B_VALIDATION.md`.

The following M3C boundary is implemented in the section above.

## Milestone 3A — exact two-level I/O

Implemented in source:

- separate `ritl-io` crate for global optimization rather than declared-plan audit;
- fixed `C=(A,V,In,Out,prec,Vsrc,Vobs,s)` construction from explicit materialization;
- weighted states `z=(D,F,B)` with explicit canonical boundary conditions;
- exact legal `load`, `store`, `drop`, and nondestructive `compute` moves;
- complete reachable finite state graph and exact Dijkstra shortest path;
- replayable witness with load/store subtotals and state/edge counts;
- exact atomic capacity threshold with maximizing action witnesses;
- distinct no-recomputation and recomputation solver APIs;
- compulsory traffic lower bound and a strict recomputation-improvement test;
- certified `io-opt` CLI path and Chapter 3.1 residual conformance example.
- deterministic downstream I/O certificate identity with materialization invalidation.

The textbook case proves `K_atom=16 MiB` and
`IO_nr(C,16 MiB)=12 MiB` (8 MiB load plus 4 MiB store). The complete gate and
test count are recorded in `MILESTONE_3A_VALIDATION.md`.

The following boundary was M3B; it is now implemented in the section above,
still distinct from exact state-graph simulation.

## Milestone 2C — hierarchy and declared movement

Implemented in source:

- independent store, directed-link, transfer, and replica-episode identities;
- placed augmented executions extending, never replacing, Core precedence;
- rational timed transfers and a terminal observation boundary;
- distinct reserved and valid intervals for every replica episode;
- exact local-access validation for compute, copy, and observation;
- reconstructed no-teleportation paths and replica-count event identities;
- exact per-store free-packing load with baseline and workspace terms;
- storewise capacity verdicts with local overflow witnesses;
- exact declared complete-object payload traffic per directed link;
- hypothesis-carrying store-cut traffic lower bounds;
- affine isolated-transfer duration and exclusive-link validation;
- store-and-forward propagation, augmented timing lower bounds, and the
  isolated hidden-transfer identity;
- deterministic downstream hierarchy-plan identity without Core hash changes;
- certified CLI command `hierarchy-check`.

The complete format/check/test/Clippy gate passes with 81 unit tests. See
`MILESTONE_2C_VALIDATION.md`.

The next boundary is M3A: exact I/O minimization over legal executions, kept
distinct from this declared-plan audit.

## Milestone 2B — timed reservation and fixed-address allocation

Implemented in source:

- precedence-checked timed schedules with positive abstract durations;
- exact completion-cut logical liveness and the projected-residual 16/12 MiB case;
- checked completion-time, launch-time, and explicit reservation starts;
- exact finite-event reserved peaks with release-before-reserve boundaries;
- separate action workspace intervals and augmented reserved peaks;
- deterministic aligned first-fit fixed-address construction and an independent validator;
- reserved-peak lower bounds separated from constructed arena upper bounds;
- exact allocation status only for the equal-positive-footprint theorem case;
- conditional last-use alias/reuse certificates checking every stated premise;
- certified CLI commands `reservation-profile` and `arena-allocate`;
- canonical 8 B logical versus 14 B launch reservation example.

The complete format/check/test/Clippy gate passes with 76 unit tests. See
`MILESTONE_2B_VALIDATION.md`.

Hierarchy, stores, transfers, replica validity, traffic, bandwidth, and machine
binding remain out of scope for M2B; hierarchy and declared movement are added
by M2C.

## Master-roadmap audit — M0 and Chapter 1 closure

Validated on 2026-08-23 against *A Resource Theory of Inference*, revision
1.8. The mandatory format/check/test/Clippy gate passes with 70 unit tests.
`BASELINE_VALIDATION.md` records the executed commands and
`BOOK_TRACEABILITY.md` is the authoritative coverage matrix.

Chapter 1 now additionally exposes exact precedence-only critical path and
scheduling slack for positive abstract action durations. The projected
residual conformance result is critical path 12 with `Cs` slack 7 at target
12. These quantities are explicitly not machine-time predictions.

The shared result vocabulary now separates `MathematicalStatus` from
`EvidenceSource` and provides typed `Exact`, `LowerBound`, `UpperBound`,
`Interval`, and `OpenResult` records. The Chapter 2 local payload bound is a
`LowerBound<Bytes, LocalBoundWitness>` by derived proof.

The canonical typed MatMul–Bias–ReLU semantic graph is now checked end to end
through parser, HIR, Semantic IR, and a distinct direct-action Execution IR.
Negative tests show that swapping MatMul ports or declaring a wrong bias extent
is rejected. M1 is therefore closed.

## Milestone 2A — explicit materialization and sequential logical memory

Implemented in source:

- additive `materialization NAME for EXECUTION` syntax and AST/HIR lowering;
- exact checked `B/KiB/MiB/GiB` units and a local materialization namespace;
- independent `MaterializationId` and `Bytes(u64)` types;
- explicit `M=(V,Vsrc,Vout,prod,Cons,s)` plus disjoint baseline `B0`;
- exact live sets/profiles, witnessed local bound, memoized optimum and trace;
- global capacity witnesses and a non-certifying local memory frontier;
- downstream plan fingerprint and logical-memory certificate;
- four explicit-plan CLI commands guarded by compatible Core evidence;
- base, DP, dead-end, baseline, and projected-residual conformance tests.

Timed reservation, workspace, and fixed-address allocation are implemented by
M2B. Hierarchy, placement across stores, traffic, and machine capacity remain
out of scope.

## Milestone 1A — Syntax front-end

Implemented in source:
- dependency-free lexer;
- source spans and diagnostics;
- AST matching the Core 0.1 syntax candidate;
- recursive-descent parser;
- projected residual parsing example.

## Milestone 1B — Resolved HIR

Implemented in source:
- top-level namespace collection;
- constant dependency evaluation with cycle detection;
- fixed-shape elaboration to `u64` dimensions;
- stable typed IDs for semantic modules/values/ops and execution modules/values/slots/actions;
- ordered port preservation;
- attribute duplicate detection and canonical ordering;
- semantic observation resolution;
- encoder/action/precedence/decoder name resolution;
- explicit-read enforcement for execution calls;
- duplicate action-read and duplicate action-write rejection;
- provenance resolution as metadata only;
- domain/discrepancy/certification reference resolution;
- certification target-consistency checks.

## Milestone 1C — Core IR + exact slot safety

Implemented in source:

### `ritl-semantics`
- Semantic IR builder for `G_S`;
- source/input/parameter role separation;
- producer table;
- rejection of source production;
- rejection of missing or multiple producers;
- direct semantic dependency derivation;
- semantic DAG acyclicity and deterministic topological order;
- Core intrinsic registry;
- trusted `PureDetTotal` evidence records for registered intrinsics;
- type rules for `matmul`, `bias_add`, `relu`, `add`, `scale`, `add_const`, and fixed-shape NCHW/OIHW `conv2d`;
- `conv2d` output-shape verification for stride/padding/dilation/groups.

### `ritl-execution`
- Execution IR builder for `G_E`;
- execution-value/slot signature checks;
- encoder and decoder checks for Core identity adapters;
- registered execution semantic modes;
- action `Pre`, ordered call arguments, and simultaneous `Eff` representation;
- primitive precedence graph and exact transitive closure `prec = TC(E_prec)`;
- abstract initial tag state and terminal decoder tag obligations.

### `ritl-analysis`
- exact structural frontier `En_prec`;
- exact operational frontier `En_phi`;
- finite BFS over configurations `(J, xi_hat)`;
- exact Core 0.1 safety decision under the totality restriction;
- safety counterexample prefixes;
- exact structural trace counting by dynamic programming over ideals.

## Milestone 1D — Confluence + first refinement certificates

Implemented in source:

### Stronger execution evidence
- actions now carry `ActionSemanticsEvidence` rather than only a totality marker;
- `exact_reference` evidence is separate from `PureDetTotal` evidence;
- Core gives exact-reference evidence only when the execution semantic mode is the same registered reference contract used by the semantic target;
- encoders and decoders carry explicit exact-adapter evidence.

This prevents the proof engine from treating “well typed and total” as equivalent to “same semantics as the reference”.

### Local independence / confluence
- `check_confluence_by_independence` first requires exact slot safety;
- every jointly precedence-enabled pair is checked at every reachable abstract configuration;
- the sufficient rule is exact read/write non-interference;
- if every pair is independent, a `ConfluenceCertificate` is emitted;
- a read/write conflict returns **Open**, not false, because semantic commutation may still hold;
- an unsafe execution returns its safety witness and the local-diamond theorem is not applied.

Expected result for `projected_residual_core_0_1.ritl`:

```text
PROVED CONFLUENT BY INDEPENDENCE
```

### `ritl-proof`
A new proof crate implements the first checked refinement rule.

The initial rule is intentionally narrow: **direct exact construction**. It requires:
- exact slot safety;
- `domain = all`;
- exact discrepancy;
- tolerance exactly zero, checked lexically rather than by floating-point conversion;
- one execution action per semantic operator;
- exactly one provenance occurrence per action;
- a bijective action/operator realization;
- exact-reference action evidence;
- identical intrinsic and canonical attributes;
- ordered execution inputs already representing the corresponding semantic inputs;
- action outputs extending the execution-to-semantic representation relation;
- exact encoder/decoder representation consistency.

If the rule succeeds it emits an `ExactRefinementCertificate` with:

```text
MathematicalStatus::Exact
EvidenceSource::DerivedProof
SafetyCertificate
DirectConstructionCertificate
```

This is the first Rust object in the project whose intended proposition is genuinely an exact observational-refinement claim rather than provenance metadata.

### Important parameter boundary discovered by the checker
The normative target contains `(G_S, p, C_S)`, but Core source syntax does not yet bind a concrete parameter valuation `p`.

Therefore the 1D proof engine **does not falsely certify parameterized models**. For the projected ResNet-style residual example it returns:

```text
OPEN REFINEMENT
reason: concrete parameter valuation is unbound
```

A parameter-free conformance model, `examples/fork_join_exact.ritl`, is included and is expected to receive the first actual exact refinement certificate.

This is intentional: the implementation is respecting the normative target identity instead of silently treating a structural proof as a certificate for unspecified weights.

### CLI
Commands represented in source now include:

```text
ritl parse <file>
ritl hir <file>
ritl semantic-ir <file>
ritl execution-ir <file>
ritl check <file>
ritl traces <file>
ritl safety <file>
ritl confluence <file>
ritl certify <file>
```


## Milestone 1E — Concrete parameters + content-addressed claims

Implemented in source:

### `ritl-hash`
- dependency-free SHA-256 implementation;
- known standard test vectors;
- 32-byte `Digest` with strict hex parsing;
- domain-separated, length-prefixed canonical hashing.

### Parameter-valued targets
- new top-level `parameters` declaration;
- every semantic parameter must be bound exactly once;
- certification claims may select `parameters <set>`;
- Core 0.1 `raw_le` parameter encoding;
- artifact byte-length verification from semantic tensor signatures;
- SHA-256 artifact verification;
- actual canonical payload bytes retained in `VerifiedParameterSet`;
- parameter manifest fingerprint excludes locator paths.

### Content-addressed proof identity
- semantic graph fingerprint;
- reference numerical-contract fingerprint;
- verified parameter-manifest fingerprint;
- execution candidate fingerprint;
- domain/discrepancy fingerprints;
- separate refinement-claim fingerprint and proof-certificate ID.

The distinction is intentional:

```text
claim fingerprint = identity of the theorem obligation
certificate id    = identity of the checked proof artifact
```

### Parameterized exact construction
`projected_residual_core_0_1.ritl` now binds a concrete zero-valued parameter set through canonical raw artifacts. The direct exact-construction checker is expected to issue an exact certificate after artifact verification rather than returning `Open(ParameterValuationUnbound)`.

### CLI additions

```text
ritl params <file>
ritl certify <file>
```

`certify` now verifies selected parameter artifacts before checking the proof and prints target, candidate, claim, and certificate fingerprints.

## Milestone 1F — Semantic summaries + weak forward simulation

Implemented in source:

### Summary syntax and lowering

- optional per-action `summary exact [f, ...];` with ordered, non-empty semantic occurrence lists;
- `summary stutter;` for registered no-effect operational stuttering;
- `summary by <rule> [f, ...] (...);` with canonical registered-rule attributes;
- summary occurrence resolution to stable `SemanticOpId`s;
- duplicate summary annotations and duplicate registered-summary attributes rejected;
- `implements [...]` retained as independent provenance metadata.

### Execution evidence

- `ActionSemanticsEvidence` separates `PureDetTotal`, optional
  `ExactReference`, and `RegisteredExecutionRule` evidence;
- registered rules: `DirectReference`, `OperationalStutter`,
  `FusedAddConstScale`, `TileAddPartial`, and `TileAddFinalize`;
- neither provenance nor a source summary declaration can manufacture a
  registered semantics theorem.

### Symbolic weak simulation

- finite product states `(J_E, xi_hat, J_S, mu, alpha)`;
- exact slot safety checked before simulation;
- BFS over every reachable structurally enabled execution choice;
- direct exact steps with ordered input/output representation checks;
- two-step `add_const`/`scale` fusion without requiring an execution
  representation of the intermediate semantic value;
- zero-step `synchronize` stutter with no slot-tag effects;
- tiled-add partial invariants stored separately from complete semantic
  representations;
- finalize requires exactly one certified partial for every index before
  advancing the semantic `add`;
- terminal checks require all semantic ops simulated and all observations
  related through exact decoder evidence;
- confluence is not a premise because every reachable structural branch is
  checked.

### Proof identity

- `ExactProofCertificate` distinguishes `DirectConstruction` and
  `WeakSimulation` proof objects;
- weak certificates record explored product states, checked transitions,
  checked summaries, registered attributes, and terminal decoder mappings;
- exact certificate hashing uses
  `ritl.exact-refinement-certificate.v2`;
- action summaries remain excluded from execution-candidate hashing because
  they are proof metadata.

## Conformance expectations

Positive projected residual:
- 10 semantic values;
- 6 semantic operator occurrences;
- 6 execution actions;
- 5 primitive precedence edges;
- 4 structural traces;
- safety: proved;
- confluence by read/write independence: proved;
- concrete zero-weight parameter artifacts: verified;
- full direct exact refinement claim: expected proved after parameter verification.

Parameter-free fork/join:
- 3 semantic operator occurrences;
- 3 direct execution actions;
- safety: proved;
- direct exact construction: proved;
- exact observational refinement certificate: expected.

Negative examples:
- `projected_residual_missing_join.ritl`: safety disproved because `J` can be structurally enabled before `ex_q` exists;
- `identity_residual_unsafe_alias.ritl`: safety disproved because `A` overwrites `sx:ex_x` while incomparable `B` still requires it.

Milestone 1F weak-simulation examples:

| Example | Structural traces | Product states | Checked transitions | Expected result |
|---|---:|---:|---:|---|
| `fused_chain_weak_simulation.ritl` | 1 | 2 | 1 | exact refinement proved |
| `operational_stutter_weak_simulation.ritl` | 2 | 4 | 4 | exact refinement proved in both orders |
| `tiled_add_weak_simulation.ritl` | 2 | 5 | 5 | exact refinement proved through auxiliary invariants |

## Toolchain status

The per-tree validation record is maintained in
`MILESTONE_1F_VALIDATION.md`. It deliberately distinguishes static sanity
checks from actual compiler and test results.

The mandatory workspace checks are:

```bash
cargo check --workspace
cargo test --workspace
```

The existing 1D/1E conformance commands remain applicable. The 1F positive
certifications are:

```bash
cargo run -p ritl-cli -- certify examples/fused_chain_weak_simulation.ritl
cargo run -p ritl-cli -- certify examples/operational_stutter_weak_simulation.ritl
cargo run -p ritl-cli -- certify examples/tiled_add_weak_simulation.ritl
```

## Milestone 2A — Materialization + logical liveness

Implemented as a resource layer separate from Core 0.1:

- `ritl-materialization` consumes a lowered `ExecutionGraph`;
- explicit materialization instances record sources, retained outputs,
  unique producers, complete consumer sets, and declared `u64` footprints;
- construction rejects implicit reads, missing/multiple producers, and
  producer/consumer pairs inconsistent with execution precedence;
- exact live sets and live payload are computed at arbitrary order ideals;
- complete traces receive exact completion-cut profiles and peaks;
- the Definition 2.6/Theorem 2.7 dynamic program returns the minimum
  sequential peak, an optimal trace, and the number of visited ideals;
- the Proposition 2.5 local lower bound and a capacity-feasibility query are
  exposed;
- `uncertified_dense_unpadded` declares a nominal tensor footprint while explicitly
  excluding physical overheads;
- CLI `liveness` first requires proved Core slot safety.

The projected residual test reproduces the textbook's abstract profiles:

```text
early: 0, 8, 16, 16, 12, 4, 4   peak 16
late:  0, 8,  8,  4, 12, 4, 4   peak 12
```

The exact DP visits 10 ideals and proves optimum = local lower bound = 12 in
that declared abstract-footprint instance.

## Next boundary

The formal record and Sections 6.3-6.8 derivators now complete the planned
Chapter 6 machine-open specialization boundary:

```text
machine-open kernel records -> typed Chapter 5 machine binding
```

Chapter 5 machine binding is now the next implementation boundary. Machine
supply, typed physical placement, allocation rounding, service envelopes, and
machine-relative decisions remain unimplemented.

The non-normative research roadmap after static-graph closure is recorded in
`ROADMAP.md`. It combines selected SDFG/DaCe, SOAP, PartIR, FuzzyFlow, and DCIR
ideas with a late Triton backend while preserving RITL's distinct semantic,
numerical, resource, evidence, and measurement boundaries. No corresponding
The Milestone 7G closure audit marks the Chapter 7 API ready to freeze. General
real-domain proofs, Chapter 5 machine binding, and Chapter 8 stateful theory
remain separate open boundaries.
