# RITL Core 0.1 technical reference

See the [project overview](README.md) for a walkthrough and runnable examples.

This workspace implements the first executable core of the **Resource-aware Inference Theory Language (RITL)**.

The normative semantics remains defined by `spec/RITL_CORE_0_1_NORMATIVE_CANDIDATE.md`; Rust is an implementation of that specification, not its source of truth.

## Implemented pipeline

```text
RITL source
  -> ritl-syntax      lexer / parser / AST
  -> ritl-hir         constants / names / fixed shapes / resolved HIR
  -> ritl-semantics   Semantic IR G_S + semantic WF/admissibility
  -> ritl-execution   Execution IR G_E + precedence closure + registered semantics evidence
  -> ritl-analysis    posets / safety / trace count / diamonds / critical path / result types
  -> ritl-materialization  declared value incidence / logical liveness / exact sequential peak
  -> ritl-dataflow    logical containers / typed access geometry / hierarchical regions
  -> ritl-io          exact two-level I/O state graphs / shortest paths
  -> ritl-bounds      renewable resources / work-span / service-time certificates
  -> ritl-transform   complete implementation records / rebuilt transformation ledgers
  -> ritl-kernel-demand  formal machine-open Chapter 6 demand records
  -> ritl-numerics    numerical realization / admission / Chapter 6 rebuild closure
  -> ritl-params      verified concrete parameter valuations
  -> ritl-hash        content fingerprints / SHA-256
  -> ritl-proof       direct construction + weak simulation / content-addressed certificates
  -> ritl-backend-triton  certified-target registry / generated Triton source
  -> ritl-backend-onnx    whole-execution ONNX Runtime CPU observation boundary
  -> ritl-serving     finite stateful serving arenas / legal actions / audited policies
```

Core IR deliberately contains no memory-capacity, traffic, cache, bandwidth,
device-binding, or machine-cost concepts. Milestones 2A and 2B add separate
logical-materialization, timed-reservation, workspace, and fixed-address
allocation objects which consume Execution IR without changing Core meaning.
R1A adds a separate data-centric view over Execution IR and declared
materialization. Its access relations are logical; they do not assert physical
traffic or placement.
R1E adds the first functional strategy application: a registered tiny-CNN
`conv2d` + `relu` fusion rebuilt as a distinct execution/materialization/
dataflow candidate with fresh safety and weak-simulation evidence. Resource and
machine-relative claims remain open.
R1F adds its first machine-open resource reconstruction: typed work, abstract
primitive span, exact sequential logical peak, and logical action-boundary
events. Physical traffic/messages, workspace, timing, backend facts, and
measurements remain explicitly open.
R2A packages transaction, rebuilt candidate, semantic evidence, and resource
record as one typed, content-addressed strategy step with a monotone obligation
trace and an exact output-dataflow composition boundary.
R2B composes those steps into a content-addressed pipeline, requires exact
Dataflow continuity, scopes obligations by their introducing step, and
recursively audits the full provenance chain from the original source.
R2C adds a second applied rule: equal-coordinate tiling of an exact-reference
binary `add` into registered partial/finalize actions. Pipelines now carry a
typed fusion-or-tiling sum and can audit heterogeneous `fusion -> tiling`
strategies.
R2D adds applied exact-reference ReLU rematerialization. Pipelines can now
duplicate a pure evaluation for one branch, rebuild its execution value,
materialization, dependencies, safety and weak simulation, and account for
the added work and logical boundary without calling it physical traffic.
R2E adds an applied dense transpose layout for rank-2 intermediates. It
enumerates the physical bijection and inverse, conjugates every logical
producer/consumer access, and preserves the logical graph while keeping
placement and physical traffic open.
R2F makes layout and placement identities part of the typed pipeline boundary.
The first placement rule consumes one exact layout, assigns its rank-2 `f64`
intermediate to `store0` at an aligned byte offset, checks capacity, and closes
the per-store peak while leaving links and transfer events open.
R2G adds the first explicit movement rule. It consumes the exact placement,
declares `store0 -> link0 -> store1`, creates one complete-object transfer, and
rebuilds exact per-store peaks and per-link payload/message ledgers. The link
has no rate or timing model, so no latency is claimed.
R2H adds an alternative partitioned movement rule. It divides the physical
element span into an exact equal cover and moves each part through
`store0 -> relay0 -> store1`, exposing the difference between per-link payload,
path-wide traffic, message count, and transaction size. It does not yet claim
semantic tensor-axis sharding or timed legality.
R2I schedules the complete-object R2G path. It adds augmented
`producer -> transfer -> consumer` precedence, constructs replica residence
episodes, checks local reads and copy genealogy with the Chapter 2
no-teleportation validator, and computes exact scheduled store peaks. The
schedule uses abstract unit durations only; it is not a bandwidth or latency
prediction. Partition-fragment episodes were the R2J boundary.
R2J crosses that boundary for the initial two-hop path. Every physical
partition now has timed hop intervals and three explicit residence episodes
(`store0`, `relay0`, `store1`). The checker verifies per-link serialization,
store-and-forward genealogy, local availability of every fragment at the
consumer, and whole-plus-fragment memory peaks. The durations remain abstract;
service-rate and calibrated-latency models were the R2K boundary.
R2K adds an optional affine service assumption for those same physical hops:
`startup + payload * time_units / payload_bytes`. It constructs exact rational
intervals, rechecks store-and-forward causality and optional exclusive-link
serialization, gates consumer compute on destination arrival, and derives a
modeled makespan. This is explicitly `modeled-not-measured`; heterogeneous
per-link calibration evidence was the R2L boundary.
R2L records one affine law per link together with a positive sample count and
the SHA-256 commitment of external calibration evidence. The calibrated
candidate consumes that exact record and reports `evidence=calibration`, never
`measurement`. Because unequal link rates can accumulate more fragments in a
relay, R2L deliberately left modeled peak residence open instead of reusing
R2J's structural peaks.
R2M closes that boundary. It reconstructs whole-object and fragment episodes
on rational modeled time, verifies local availability, and sweeps every event
boundary for exact store peaks and capacity feasibility. In the three-fragment
fixture, the structural relay peak is 32 bytes but the calibrated slow-link
peak is 48 bytes at modeled times 4 and 5.
R2N removes the fixed two-link topology. A content-addressed physical-path
record now constructs any finite linear chain, with generic dense hop events,
per-link calibration, structural genealogy, modeled rational residence, and
capacity sweeps across every store. The three-link fixture has four stores,
nine hop events, structural makespan 8, and modeled makespan 18. R2O is now
the R2 closure-audit boundary.
R2O closes that boundary with a content-addressed audit of all R2A-R2O
milestones. It freezes 35 initial schema roles, covers all ten strategy-step
variants, records ten cross-milestone invariants, and executes negative
conformance for schema drift, identity substitution, topology/calibration
arity, pipeline discontinuity, and artifact tampering. The frozen contract is
the input boundary for R3 analytical search; it is not a performance proof or
a ban on additive versioned strategy rules.
R3A begins that search layer with finite content-addressed logical choice
spaces. It exhaustively enumerates initial fusion, requested add-tiling, and
transpose-layout proposals for one exact Dataflow graph. Every choice records
either its canonical R2 transaction or its typed rejection, and the complete
result is independently reauditable. This is deliberately only
`transaction-proposal` applicability; full candidate application and resource
admission remain the R3B boundary.
R3B crosses that boundary. It preserves every R3A entry, applies each admitted
transaction through its registered rule, rebuilds machine-open resources, and
composes a complete R2 strategy step. Failures name the exact second-gate
phase. In the fixture, a structurally valid `add -> relu` fusion is rejected by
the registered `conv2d -> relu` application rule, while two tiled adds and one
layout become audited steps. No latency or optimality ranking is introduced.
R3C adds a third analytical gate. It evaluates capacity and numerical evidence
independently, distinguishes `admissible`, `infeasible`, and `open`, and
preserves every earlier rejection. Its initial capacity coordinate is the
exact sequential logical peak; it must not be presented as physical-device
capacity. Numerical admission reuses the audited exact-equivalence obligation.
No model-based ranking is introduced.
R3D projects each R3C-admissible rebuilt plan into the exact finite
complete-object, no-recomputation I/O game and evaluates the global weighted
partition plus compulsory lower bounds on the same declared fast capacity.
Finite optima, atomic infeasibility, and resource-limit `open` results remain
distinct. The result is logical two-level movement, not measured device
traffic, and candidates are still not ranked.
R3E constructs a compatible exact Pareto frontier over four jointly attained
logical coordinates: sequential peak, boundary payload, boundary event count,
and exact logical I/O optimum. It retains both frontier and dominated points
with exact dominator witnesses. This is a proof-only logical frontier, not a
latency prediction or device ranking.
R3F adds a deliberately separate ranking layer. A declared weighted model
scores the same exact vector with `Assumption` provenance; an optional complete
empirical catalog carries `Measurement` provenance plus an external evidence
commitment. Neither order can alter the R3E frontier or its dominator witnesses.
R3G accepts externally generated priorities only as an auditable evaluation
schedule. Its policy declares the objective, direction, unit, and budget; the
proposal binds an engine and external evidence commitment. Selected, deferred,
unproposed, and ineligible alternatives all remain visible, and no heuristic
priority carries an optimality claim.
R4A introduces the first late-backend crate. It maps exactly certified actions
or fragments to declared Triton modules and source commitments, derives their
logical boundary ABI from Execution IR, and keeps semantic proof distinct from
backend correctness. At this stage backend refinement is `Open` and compiler
evidence is `Absent`; no Triton toolchain is invoked.
R4B adds the first actual source lowering for one complete exactly certified
tiled-add weak-simulation family. It derives the tensor boundary and shape,
checks an explicit block/warp policy, and emits a deterministic masked Triton
kernel plus launch wrapper. The generated bytes and complete lowering are
content-addressed and reconstructibly audited. Python grammar is checked, but
translation validation and backend refinement remain `Open`, compiler
evidence remains `Absent`, and no GPU execution or performance is claimed.

```text
cargo run -q -p ritl-cli -- triton-lower-tiled-add examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --format source --name r4b_tiled_add
```

R4C imports a versioned external compiler report and hashes its raw bytes plus
every referenced compiler artifact. Source commitment, entry point, block size,
and warp count must match the exact R4B lowering. CUDA reports require `cubin`
and HIP reports require `hsaco`. The resulting evidence is `Imported`; it does
not close backend refinement or translation validation. The repository's R4C
fixture is explicitly synthetic and not executable because the local Pascal
GPU is outside the current official Triton support floor.

```text
cargo run -q -p ritl-cli -- triton-import-compiler-report examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --report examples/r4c_compiler_report_fixture/report.json --name r4b_tiled_add
```

R4D adds a committed external benchmark envelope over R4C. It retains machine,
host, inputs, harness, timer, synchronization, warmup/measurement durations,
and every raw nanosecond sample. Integer min/median interval/max are rebuilt,
while finite output validation remains distinct from measurement and formal
refinement. The included report is synthetic test data, not a GPU benchmark.

```text
cargo run -q -p ritl-cli -- triton-import-benchmark-report examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --compiler-report examples/r4c_compiler_report_fixture/report.json --benchmark-report examples/r4d_benchmark_report_fixture/report.json --name r4b_tiled_add
```

R4E compares at least two distinct R4D candidates only when compiler, machine,
logical input, harness, and timing contexts are exactly compatible and every
finite output check passed. It records deterministic empirical ranks over the
observed candidates, not a global optimum. Both included candidates and all
timings are synthetic importer-test data.

```text
cargo run -q -p ritl-cli -- triton-benchmark-campaign examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --num-warps 4 --a-block-size 128 --a-compiler-report examples/r4c_compiler_report_fixture/report.json --a-benchmark-report examples/r4d_benchmark_report_fixture/report.json --b-block-size 256 --b-compiler-report examples/r4e_compiler_256_fixture/report.json --b-benchmark-report examples/r4e_benchmark_256_fixture/report.json --name r4b_tiled_add --campaign-name r4e_synthetic_tiled_add
```

R4F adds the external supported-hardware collector. First export exact source
without parsing decorated CLI output, then run the preflight:

```text
cargo run -q -p ritl-cli -- triton-lower-tiled-add examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --format raw-source --output generated_tiled_add_128.py --name r4b_tiled_add
python tools/triton_collect_tiled_add.py preflight
```

On a compatible Linux/CUDA machine, `compiler-report` produces the R4C JSON
and exact artifacts. Import that report to obtain its RITL compiler-report ID,
then pass the ID to `benchmark-report` to produce the R4D JSON. Full commands
and trust boundaries are in `MILESTONE_R4F_VALIDATION.md`. The local P1000 is
rejected and no hardware timing is claimed.

R4G-CPU-A adds the first real whole-execution CPU observation. The new
`ritl-backend-onnx` crate binds the complete `layer_by_layer` tiny-CNN
`ExecutionGraph` to exact ONNX bytes. An external collector runs the model only
through `CPUExecutionProvider`, checks three logits against an independent
direct NumPy convolution, retains every timing sample, and emits a strict
report which the Rust CLI reconstructs and audits. The local runtime lacks an
`f64` convolution kernel, so the model and report explicitly declare
`f64-input-f32-compute-f64-output`; translation validation and general
numerical refinement remain open.

```text
python tools/onnxruntime_collect_tiny_cnn.py build-model --output collected/onnx/tiny_cnn.onnx
cargo run -q -p ritl-cli -- onnx-runtime-binding examples/tiny_cnn_walkthrough.ritl --execution layer_by_layer --model collected/onnx/tiny_cnn.onnx --name "tiny CNN ONNX Runtime binding" --format json
```

The full collection/import workflow and measured local record are in
`BACKEND_ONNX_RUNTIME.md` and `MILESTONE_R4G_CPU_A_VALIDATION.md`. This is a
baseline whole-execution binding, not yet the transformed `StrategyStep`
identity required to populate the R3 empirical catalog.

R4G-CPU-B crosses the complete-strategy identity boundary for the registered
tiny-CNN fusion. The baseline ONNX graph retains separate `Conv` and `Relu`
nodes; the strategy graph uses `com.microsoft::FusedConv`. With ORT graph
optimization disabled and otherwise identical 300-sample protocols, the local
campaign observed a 33.8 microsecond baseline median and a 113.8--113.9
microsecond fusion median. RITL retains this loss: eliminating a logical
materialization is not a theorem about backend latency. The campaign declares
no global optimum and cannot modify the analytical Pareto frontier.

Exact identities, limitations, and commands are recorded in
`MILESTONE_R4G_CPU_B_VALIDATION.md`.

R4G-CPU-C connects that backend evidence to R3 without weakening strategy
identity. `onnx-runtime-r3-catalog` reconstructs the analytical Pareto space,
requires exact coverage by measured strategy subjects, excludes the baseline
execution from the catalog, and emits a canonical
`ritl.strategy.empirical-catalog/1`. The exported scalar is explicitly the
upper median order statistic in nanoseconds, and the campaign remains its
evidence commitment. The tiny-CNN R3 space has one point, the canonical
`search-fuse-a0-a1-v3` fusion, so the current measurement covers it exactly.
The remaining work is an explicit baseline alternative and several complete
strategy or pipeline subjects. See `MILESTONE_R4G_CPU_C_VALIDATION.md`.

The repository is audited through Milestone 7G of *A Resource
Theory of Inference*, revision 2.6. See `BASELINE_VALIDATION.md` for the original commands and
`BOOK_TRACEABILITY.md` for the book-to-API/test matrix.

`ROADMAP.md` records the non-normative post-Chapter-7 research direction:
Rust-native data-centric graphs, composable strategies, analytical pruning,
and Triton realization with explicit proof/model/measurement boundaries.

## Important invariants

- semantic values are immutable and single-assignment;
- semantic ports preserve order and multiplicity;
- Semantic IR and Execution IR are different Rust types;
- `implements [...]` is provenance metadata only;
- an action `summary` is a proof obligation, not registered evidence;
- `ExecValueId` identifies abstract execution content, not storage;
- slots are mutable abstract state locations, not physical buffers;
- all action reads observe the pre-action state;
- action writes commit simultaneously;
- `prec` is the transitive closure of primitive precedence constraints;
- Core slot-safety is exact only because registered actions are total once tag preconditions hold;
- totality evidence, optional exact-reference evidence, and the registered
  execution rule are distinct;
- failure of the syntactic diamond checker means `open`, not “non-confluent”;
- parameterized semantic targets require a verified concrete parameter set;
- target/candidate/claim identity is content-addressed and distinct from proof-artifact identity;
- action summaries are excluded from candidate identity, while a checked weak
  summary proof is included in the exact-certificate v2 identity.
- precedence critical path and slack use positive abstract durations and are
  not machine-time predictions;
- mathematical status and evidence provenance are separate public axes.

## CLI represented in source

```bash
ritl parse model.ritl
ritl hir model.ritl
ritl dump-hir model.ritl
ritl dump-hir model.ritl --format json
ritl semantic-ir model.ritl
ritl execution-ir model.ritl
ritl onnx-runtime-binding model.ritl --execution execution_name --model model.onnx --format json
ritl onnx-runtime-import-benchmark model.ritl --execution execution_name --model model.onnx --report report.json
ritl onnx-runtime-strategy-binding model.ritl --plan materialization --fuse A:B:value --model fused.onnx --format json
ritl onnx-runtime-import-strategy-benchmark model.ritl --plan materialization --fuse A:B:value --model fused.onnx --report fused-report.json
ritl onnx-runtime-strategy-campaign model.ritl --execution baseline --baseline-model baseline.onnx --baseline-report baseline.json --plan materialization --fuse A:B:value --strategy-model fused.onnx --strategy-report fused.json
ritl onnx-runtime-r3-catalog model.ritl --execution baseline --baseline-model baseline.onnx --baseline-report baseline.json --plan materialization --geometry declared --declaration accesses --fuse A:B:value --step-name canonical-search-step --strategy-model fused.onnx --strategy-report fused.json --io-fast-capacity-bytes 1024
ritl dataflow-ir model.ritl --plan plan_name
ritl dataflow-ir model.ritl --plan plan_name --format json
ritl dataflow-ir model.ritl --plan plan_name --geometry registered --format json
ritl dataflow-rewrite model.ritl --plan plan_name --fuse A:B:intermediate
ritl fusion-candidate model.ritl --plan plan_name --fuse A:B:intermediate
ritl fusion-resources model.ritl --plan plan_name --fuse A:B:intermediate
ritl strategy-step model.ritl --plan plan_name --fuse A:B:intermediate
ritl strategy-pipeline model.ritl --plan plan_name --fusions "A:B:x;C:D:y"
ritl strategy-pipeline model.ritl --plan plan_name --steps "fuse:A:B:x;tile:C:2"
ritl strategy-pipeline examples/rematerialization_walkthrough.ritl --plan rematerialization_values --geometry registered --steps "remat:Producer:Left:Right:ex_a"
ritl strategy-space examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3
ritl strategy-candidates examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3
ritl strategy-feasibility examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --sequential-logical-capacity-bytes 64
ritl strategy-io-analysis examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024
ritl strategy-pareto-analysis examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024
ritl strategy-ranking-analysis examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024 --model-weights 1,1,1,1 --model-unit logical-score-unit
ritl strategy-heuristic-search examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024 --heuristic-engine external-engine/1 --heuristic-evidence 2222222222222222222222222222222222222222222222222222222222222222 --heuristic-scores 8:20,9:10,14:30 --heuristic-limit 2
ritl triton-registry examples/fused_chain_weak_simulation.ritl --claim fused_chain_exact --actions Fused --module fixture_kernels --entry fused_add_scale --source-sha256 3333333333333333333333333333333333333333333333333333333333333333 --name r4a_fused_registry
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:64:8;transfer:ex_z:64:0"
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;transfer:ex_z:128:0;schedule-transfer"
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:64:8;partition-transfer:ex_z:2:64:64"
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer"
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer;model-partition-service:1:2:24:1:true"
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer;model-calibrated-partition-service:fixture-r2l:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:1,2,24,1,true:1,4,12,1,true"
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:3:48:128;schedule-partition-transfer;model-calibrated-partition-service:fixture-r2m:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:0,1,16,1,true:0,1,4,1,true"
ritl strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer-path:ex_z:3:three-hop:48,48,128;schedule-partition-transfer;model-calibrated-partition-service-path:fixture-r2n:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:0,1,16,1,true|0,1,8,1,true|0,1,4,1,true"
ritl r2-closure
ritl strategy-space examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --name r3a_layout_space
ritl strategy-candidates examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --max-fiber-visits 1000000 --max-memory-states 1000000 --name r3b_layout_candidates
ritl check model.ritl
ritl traces model.ritl
ritl safety model.ritl
ritl confluence model.ritl
ritl liveness model.ritl
ritl materialization-ir model.ritl --plan plan_name
ritl live-profile model.ritl --plan plan_name --execution execution_name --trace "A,B,C"
ritl memory-opt model.ritl --plan plan_name
ritl memory-check model.ritl --plan plan_name --capacity "12 MiB"
ritl io-opt model.ritl --plan plan_name --capacity "16 MiB" --model no-recomputation
ritl io-partition-bound model.ritl --plan plan_name --capacity "16 MiB"
ritl gemm-bound --n 1024 --capacity-words 65536
ritl resource-time-bound --span 0 --volumes 6,8 --capacities 1,1
ritl work-span-bound --work 15 --span 12 --processors 2
ritl roofline-bound --operations 2000 --bytes 800 --compute-rate 1000 --bandwidth-rate 200
ritl message-bound --payloads 16,16,16,16 --startup 1/50 --bandwidth-rate 16 --lanes 1
ritl duplex-bound --outbound 6 --inbound 8 --mode half --aggregate-rate 1
ritl transformation-rebuild-map --classes structural,storage
ritl fusion-capacity --input-bytes 4 --intermediate-bytes 4 --output-bytes 4 --first-workspace 0 --second-workspace 0 --fused-workspace 8 --capacity 8
ritl stencil-tiling --outputs 10 --tile-size 4 --scalar-bytes 4
ritl row-padding --rows 3 --columns 5 --element-bytes 4 --alignment 16
ritl error-budget --etas 1/100,2/100,5/1000 --lipschitz 1,3,2 --budget 1/10
ritl compose-error --initial 1/20 --relative 1/10,1/5
ritl pareto-frontier --axes M,Q,F,N --vectors "A:11,24,9,2;B:14,0,8,0;C:8,12,11,4;D:12,24,10,3;E:8,0,15,0"
ritl decision-sandwich --lower 10 --upper 12 --deadline 13 --unit ms
ritl reduction-demand --n 16 --scalar-bytes 2
ritl affine-record --n 8 --scalar-bytes 2
ritl access-affine --batch 4 --width 3 --x-bytes 2 --bias-bytes 2 --y-bytes 2
ritl stencil-demand --n 6 --scalar-bytes 2
ritl contraction-ledger --rows 256 --reduction 256 --columns 512 --row-tile 32 --reduction-tile 64 --column-tile 64 --scalar-bytes 2
ritl pointwise-work --points 8 --coordinate multiply --per-point 3
ritl row-reduction --rows 2 --width 8 --association balanced --reassociation-permitted true
ritl layernorm-demand --rows 2 --width 4 --scalar-bytes 2
ritl kernel-compose --coordinate add --work-a 10 --work-b 6 --forward-payload 100 --reverse-payload 80 --intermediate-bytes 20
ritl attention-demand --batch 1 --heads 32 --queries 2048 --keys 2048 --query-key-width 128 --value-width 128 --scalar-bytes 2
ritl attention-online --batch 1 --heads 2 --queries 3 --keys 4 --query-key-width 5 --value-width 6 --scalar-bytes 2 --blocks 1,3
ritl embedding-demand --table-rows 8 --width 4 --scalar-bytes 2 --indices 2,5,2,2,7
ritl convolution-demand --batch 1 --input-channels 1 --input-height 5 --input-width 5 --output-channels 2 --output-height 3 --output-width 3 --kernel-height 2 --kernel-width 2 --stride-height 1 --stride-width 1 --dilation-height 2 --dilation-width 2 --input-bytes 2 --max-fiber-visits 1000
ritl routing-demand --tokens 4 --experts 3 --input-width 2 --output-width 3 --input-bytes 2 --output-bytes 4 --max-degree-entries 100 --routes 0:0,0:1,1:1,3:1
ritl prebinding-audit --claim equal-intensity-latency
ritl kernel-demand-status
ritl numerical-admission-status
ritl chapter7-closure
ritl serving-lab-a --policy all
ritl serving-lab-a --policy estimated-completion --weights 8,3,1 --tokens 4,6,3 --estimates 4,3,6 --prefill-ticks 1 --pair-ticks 37
ritl serving-lab-a --policy completion-optimal --weights 8,3,1 --tokens 4,6,3 --prefill-ticks 1 --pair-ticks 37
ritl serving-lab-a --policy dual-rollout --weights 4,1,1 --tokens 1,1,2 --prefill-ticks 3 --pair-ticks 36
ritl floating-format --precision 3 --emin -2 --emax 2
ritl reduction-gamma --terms 1024 --unit-roundoff 1/2048 --tree balanced
ritl quantized-footprint --elements 4096 --code-bits 4 --block-size 64 --scale-bytes 2 --zero-point-bytes 1 --scale-align 16 --zero-align 16 --buffer-align 256
ritl observation-bound --representation 1/10 --condition 3 --algorithm 1/20 --observer-lipschitz 2 --observer-realization 1/100
ritl online-attention-bound --blocks 3 --row-length 4 --local-errors 1/1000,2/1000,4/1000 --sensitivity "1,0,0;1,1,0;2,0,1" --lambda 4/5 --max-value 2 --normalization-defect 1/200 --score-error 1/100 --value-error 1/200 --observer-lipschitz 3 --observer-realization 1/500
ritl reservation-profile model.ritl --plan plan_name --starts "A=0,B=1" --durations "A=1,B=1" --policy launch
ritl arena-allocate model.ritl --plan plan_name --starts "A=0,B=1" --durations "A=1,B=1" --policy launch
ritl hierarchy-check model.ritl --plan plan_name [hierarchy-plan options]
ritl params model.ritl
ritl certify model.ritl
```

`dump-hir` exposes the complete resolved compiler IR. Its human-readable text
form is intended for inspection; its versioned JSON envelope is intended for
tools, regression tests, and editor integrations. See `HIR_DUMP.md`.

## Conformance examples

### Typed semantic port graph

`examples/typed_matmul_bias_relu.ritl` implements Chapter 1, Figure 1.1 and
Example 1.6: ordered rank-2 MatMul, rank-1 bias broadcast, and ReLU under an
exact-real contract. It also declares a separate three-action execution to
demonstrate that actions and slots do not enter the semantic tuple.

### Parameter-free exact certification

```text
examples/fork_join_exact.ritl
```

Expected:

```text
PROVED EXACT REFINEMENT
```

The direct construction checker establishes the execution-to-semantic representation mapping, checks exact action semantics evidence, and combines it with exact slot safety.

### Weak forward simulation

Milestone 1F adds three bounded non-bijective conformance cases:

| Case | Example | Product states | Checked transitions |
|---|---|---:|---:|
| Fusion | `examples/fused_chain_weak_simulation.ritl` | 2 | 1 |
| Operational stutter | `examples/operational_stutter_weak_simulation.ritl` | 4 | 4 |
| Tiled add | `examples/tiled_add_weak_simulation.ritl` | 5 | 5 |

The weak checker first requires exact slot safety, then performs BFS over every
reachable product state
`(completed actions, slot tags, simulated ops, representations, auxiliaries)`.
It checks all structural branches rather than relying on one canonical trace or
assuming confluence.

The registered rules cover direct exact steps, `add_const`/`scale` fusion, a
no-effect `synchronize` stutter, and the partial/finalize invariant for binary
tiled add. See `MILESTONE_1F_WEAK_SIMULATION.md` for the proof boundary.

### Logical materialization and liveness

Milestone 2A implements the first Chapter 2 resource layer as a separate
`ritl-materialization` crate. It constructs the declared value-incidence tuple
`(V, V_src, V_out, prod, Cons, s)`, computes exact live sets at execution
order ideals, evaluates a trace's completion-cut profile, and solves the exact
minimum sequential peak recurrence over every reachable ideal.

The certified CLI command consumes an explicit source declaration:

```bash
ritl memory-opt examples/projected_residual_core_0_1.ritl --plan residual_activations
```

first requires a compatible proved Core refinement certificate, then analyzes
the explicitly declared materialization plan. The result is a logical payload
statement only. See `MILESTONE_2A_MATERIALIZATION_LIVENESS.md`. The older
`liveness` command remains a nominal dense-unpadded debug helper.

### Timed reservation and fixed-address allocation

Milestone 2B adds precedence-checked timed schedules, exact completion-cut
logical profiles, prompt-release completion/launch reservation policies,
separate action workspaces, and checked fixed-address arenas with alignment.
The reserved peak remains distinct from both logical liveness and arena
capacity. Conditional last-use aliasing is accepted only through a checked
reuse certificate. See `MILESTONE_2B_RESERVATION_ALLOCATION.md` and the
certified `examples/reservation_chain.ritl` example.

Hierarchy, stores, replicas, movement, traffic, bandwidth, and machine binding
remain outside this milestone.

### Memory hierarchy and declared movement

Milestone 2C adds finite stores, directed links, placed compute actions,
explicit complete-object transfers, initial/observation placements, and
replica episodes with separate reservation and validity intervals. The local
checker proves access legality and reconstructs no-teleportation routes.

Per-store free-packing capacity includes separate baselines and workspaces.
Declared link payload is exact for the chosen movement plan, while entering
store cuts expose hypothesis-carrying lower bounds. An optional affine
isolated-transfer model uses exact rational time and enforces exclusive-link
nonoverlap. See `MILESTONE_2C_HIERARCHY_MOVEMENT.md`.

This layer audits one declared movement plan; global I/O minimization belongs
to the separate `ritl-io` layer below.

### Exact two-level I/O optimization

Milestone 3A adds the weighted state `z=(D,F,B)` and the exact `load`, `store`,
`drop`, and nondestructive `compute` rules from Chapter 3.1. The new
`ritl-io` crate constructs the complete reachable state graph under a usable
fast-store capacity and runs an exact nonnegative shortest-path search. A
finite result includes `Exact<Bytes>`, a replayable path, load/store subtotals,
explicit boundary conditions, and state/edge counts. Hitting the configured
state limit is an error, never a guessed answer.

No-recomputation and recomputation are separate public solver entry points.
The latter changes only the compute guard and can revalidate outputs of an
already executed deterministic action. The complete-object atomic threshold
is returned with maximizing action witnesses; capacities below it produce an
exact infeasibility certificate.

The textbook residual conformance case is executable with:

```bash
ritl io-opt examples/io_residual_exact.ritl --plan io_residual_values --capacity "16 MiB" --model no-recomputation
```

It proves `K_atom = 16 MiB` and `IO_nr = 12 MiB`, split into an 8 MiB load and
a 4 MiB store. See `MILESTONE_3A_EXACT_IO.md`.

### Analytical I/O bounds

Milestone 3B adds theorem-level bounds without turning them into runtime
simulation. For a fixed compute order it computes weighted incoming/outgoing
block boundaries and `Phi_K(P)`. The global API exhaustively evaluates
`min_order max_partition Phi_K(P)` with an explicit linear-extension limit.
The compulsory and partition results are combined by maximum, never by sum.

The same module implements the classical scalar GEMM lower bound in scalar
words, the rectangular projection specialization, and the exact traffic of
the output-stationary blocked construction. The latter is simultaneously an
`Exact<Words>` audit of that construction and an `UpperBound<Words>` on the
unknown optimum; it is not relabeled as exact I/O complexity. See
`MILESTONE_3B_ANALYTICAL_IO.md`.

### Universal execution-time bounds

Milestone 3C adds `ritl-bounds`, a theorem layer over exact nonnegative
rationals. Renewable action service and storage residence are separate APIs.
Independent box resources use `max_r V_r/c_r`; coupled capacity facets use
their declared support directions, so the shared-simplex example correctly
returns 14 instead of the independent value 8.

The crate also implements work/span and the weighted Brent-Graham upper bound,
joint service frontiers, the Roofline service envelope, occupied message
startup, cut bandwidth, explicit full-duplex versus shared half-duplex laws,
and deterministic no-reuse throughput. Every time result retains its proof
role. In particular, `max(F/Pi,Q/beta)` is printed as a lower bound and never
as predicted latency. See `MILESTONE_3C_TIME_BOUNDS.md` and
`examples/time_bounds_commands.txt`.

### Complete implementation records

Milestone 4A adds `ritl-transform`. A declared implementation record references
the semantic target, input domain, execution system, materialization,
operation-count convention, movement declarations, reservation/workspace/
allocation/concurrency/renewable requirements, execution family, proof ledger,
and quantitative resource ledger without merging their identities.

Machine-open records may carry typed requirements but cannot claim a numerical
makespan or an exact timed plan ledger. Every quantitative statement declares
its unit, proof role, evidence provenance, derivation artifact, and the exact
declaration fingerprint from which it was rebuilt.

Generic transformation certification checks proved preconditions, a fresh
safe semantic certificate within budget, the Table 4.1 reconstruction set,
and fresh derivations for affected resource coordinates. It never transports
the source resource vector automatically. M4B now adds concrete fusion,
tiling, rematerialization, layout/packing, and numerical-error checkers while
keeping exact results, upper bounds, and model approximations distinct. See
`MILESTONE_4A_IMPLEMENTATION_RECORDS.md` and
`MILESTONE_4B_TRANSFORMATION_CHECKERS.md`.

Milestone 4C completes the deterministic Chapter 4 layer with directed
discrepancy composition, certified transformation graphs, comparable jointly
attained vectors, safe Pareto pruning, and decision sandwiches. A family lower
bound below a deadline remains undecided unless a constructed feasible upper
endpoint meets it. See `MILESTONE_4C_TRANSFORMATION_GRAPH_DECISIONS.md`.

### Machine-open kernel demand records

Milestone 6A preserves the opening theory from revision 1.8: Table 6.1,
Proposition 6.1, and the separation of persistent parameters, typed work,
primitive depth, raw storage, abstract-boundary payload, and event count.

Milestone 6B implements the formal record added by revision 1.9. The
`KernelDemandExtraction` output keeps the four frozen inputs `(K, pi, Bdry,
Acct)` separate from `MachineOpenKernelDemandRecord` and its field-level
certificate. The audit validates the augmented action DAG, typed per-action
demands, individual unrounded allocations, reservation witnesses, logical
boundary events, modes, units, hypotheses, witnesses, proof status, provenance,
and candidate-relative identity. `affine-record` exposes the Exercise 6.3
fixture. The historical revision 1.8 `KernelDemandDraft` remains available but
is not silently promoted. See `MILESTONE_6B_FORMAL_KERNEL_DEMAND_RECORD.md`.

No capacity, physical allocation rounding, service rate, route, deadline, or
latency field exists in this layer.

Milestone 6C adds the finite access and event calculus of Sections 6.3-6.5.
Explicit total maps derive reference counts, distinct elements, and
multiplicities without treating them as traffic. Logical event repartitioning
preserves payload while changing event count. Broadcast affine, sliding
stencil, and the two tiled dense-contraction candidates have executable exact
ledgers, including Example 6.16's crossed payload/event tradeoff. See
`MILESTONE_6C_FINITE_ACCESS_AND_CONTRACTIONS.md`.

Milestone 6D implements Sections 6.6-6.6.2: pointwise typed work, row
reductions with an explicit reassociation permission, exact two-pass layer
normalization work/access/residence ledgers, and certified materialized/fused
composition. Fusion adds work and removes the intermediate's two directed
crossings, while raw peak and chain-demand reconstruction remain explicitly
open. See `MILESTONE_6D_NORMALIZATION_AND_COMPOSITION.md`.

Milestone 6E composes those kernels into Section 6.7 fixed-shape attention.
It derives exact typed work and access identities, separate materialized and
row-streaming boundary/store ledgers, symbolic left-fold chain demand, and a
block-partitioned online-softmax ledger. The online invariant is certified only
for exact real arithmetic and never promoted to finite-precision equivalence.
See `MILESTONE_6E_FIXED_SHAPE_ATTENTION.md`.

Milestone 6F implements Section 6.8 controlled specializations. Frozen
embedding indices produce exact row multiplicities and gather/retain ledgers;
valid convolution shapes produce exact stride/dilation-aware fibers and
view/im2col ledgers; fixed token/expert relations produce exact route loads,
work, accesses, payloads, and tokenwise events. Expert-packed routing remains
open until its packing record is supplied. See
`MILESTONE_6F_CONTROLLED_SPECIALIZATIONS.md`.

### Projected residual

```text
examples/projected_residual_core_0_1.ritl
```

Expected:
- structural trace count: `4`;
- safety: `PROVED SAFE`;
- independence confluence: `PROVED CONFLUENT BY INDEPENDENCE`;
- parameter set `zero_weights`: verified against canonical raw artifacts;
- refinement: expected `PROVED EXACT REFINEMENT`;
- target/candidate/claim/certificate fingerprints printed by the CLI.

### Negative missing join

```text
examples/projected_residual_missing_join.ritl
```

Expected: a safety counterexample where `J` requires `sq:ex_q` before `Cs` has produced it.

### Negative destructive aliasing

```text
examples/identity_residual_unsafe_alias.ritl
```

Expected: a safety counterexample where `A` replaces `sx:ex_x` with `sx:ex_z` before incomparable `B` consumes `ex_x`.

## Toolchain validation

Run the mandatory workspace checks from the repository root:

```bash
cargo check --workspace
cargo test --workspace
```

The recorded Milestone 1F, 2A, 2B, 2C, 3A, and 3B results are in
`MILESTONE_1F_VALIDATION.md`, `MILESTONE_2A_VALIDATION.md`,
`MILESTONE_2B_VALIDATION.md`, `MILESTONE_2C_VALIDATION.md`,
`MILESTONE_3A_VALIDATION.md`, and `MILESTONE_3B_VALIDATION.md`.
