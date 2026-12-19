# RITL logical dataflow IR — schema `ritl.dataflow/1`

Research Milestone R1A begins the Rust-native data-centric layer recorded in
`ROADMAP.md`. It is a derived, machine-open view and does not replace Semantic
IR, Execution IR, or Materialization IR.

## Objects

`DataflowGraph` retains the exact execution and materialization fingerprints
and contains:

- `DataContainer`: logical element type, shape, role, execution-value binding,
  optional declared-materialization binding, and source span;
- `TypedAccessRelation`: action/container endpoints, read/write/update kind,
  subset, affine reindexing, multiplicity, parallel domain, and provenance;
- `DataflowRegion`: stable hierarchy identity, parent, action membership, and
  provenance;
- the primitive precedence edges copied from Execution IR.

Subsets are whole-container, guarded affine reindex images, or rectilinear. Constant rectangles are
checked directly; symbolic rectangles require a nonzero proof artifact.
Parametric extents similarly require positivity evidence. Update relations
name their operator and identity and require associativity evidence, with
optional commutativity evidence.

## Initial lowering

`lower_whole_container_baseline` maps each execution value to one container.
Action arguments become logical reads and effects become logical writes.
Repeated argument positions are retained as multiplicity. Declared
materializations are connected by identity, and all actions enter a root
region.

This baseline describes action-boundary incidence only. It does not infer the
internal access fibres or traffic of convolution, attention, or another
kernel.

## Registered kernel geometry

Research Milestone R1B adds a distinct registered origin for exact access
geometry. The first registry contains:

- grouped NCHW/OIHW `conv2d` with positive stride and dilation and nonnegative
  padding;
- identity-shaped elementwise `relu`.

For convolution the iteration domain is `(n,g,co,ho,wo,ci,kh,kw)`, where
channel coordinates within a group are converted back to global coordinates
by affine maps. Spatial input coordinates have the form
`-pad + stride*out + dilation*kernel`. Input access is guarded by the exact
condition that every reindexed coordinate is inside the input tensor; its
subset is the exact image of this guarded map. The audit reconstructs these
relations from action attributes and tensor signatures. Invalid groups,
extents, ranks, zero strides/dilations, or arithmetic overflow are rejected
instead of approximated.

## Source-level declared geometry

R1B also admits partial affine refinements directly in RITL source:

```ritl
dataflow tiny_cnn_feature_access for layer_by_layer {
    access FeatureConv read ex_image
        domain [n=B, g=1, co=Hidden, ho=Hfeature, wo=Hfeature,
                ci=Cin, kh=3, kw=3]
        map [n, ci, ho + kh, wo + kw]
        subset reindex_image
        guard in_bounds
        identity feature_conv_image;
}
```

The HIR requires resolved execution endpoints, positive finite extents, an
affine map of the container rank, and a kind consistent with the action call.
Products of two domain dimensions are rejected as nonlinear. A declaration
may refine only some accesses; every other boundary relation remains the
conservative whole-container baseline.

`identity` is a source-level name. The graph stores a digest of that name and
a separately recomputable digest of the normalized relation. Neither digest
is a correctness proof or a physical-traffic certificate.

## Explicit rewrite projection

R1C projects the dataflow graph into the versioned
`ritl.dataflow.rewrite/1` schema. Actions, logical stores, and access
relations are all first-class nodes. The canonical directed paths are:

```text
read:   logical store -> read access -> action
write:  action -> write access -> logical store
update: both paths through one update-access node
```

Primitive precedence is retained as a separate dashed action-to-action arc.
The projection carries the source dataflow fingerprint and can be rebuilt and
compared independently. This makes it suitable as the read-only input surface
for future functional strategy rewrites; it is not yet authorization to
mutate or certify a transformed candidate.

The DOT adapter uses boxes for actions, cylinders for logical stores, diamonds
for accesses, and preserves stable numeric identities in node identifiers.
Names are labels only. A logical store remains a value container rather than
a physical allocation.

## Immutable rewrite transactions

R1D introduces `ritl.rewrite.transaction/1` in `ritl-transform`. A transaction
is a content-addressed proposal bound to one exact source dataflow fingerprint.
Its fields are private after construction: callers inspect it through accessors
and cannot silently mark an obligation complete.

The initial operation proposes fusion of two primitively ordered actions across
one intermediate logical store. Construction checks that the actions are
distinct, the precedence edge exists, the predecessor writes the intermediate,
the successor reads it, the intermediate has one producer and consumer, and it
is not an observable output. These are structural applicability checks only.

The transaction retains the semantic target, input domain, parameter set, and
numerical contract as targets. It invalidates the execution, dataflow,
projection, materialization, safety/refinement certificates, resource ledger,
schedule, machine binding, backend artifact, and measurements. The required
resource closure is derived from the existing Chapter 4 structural, scheduling,
and storage transformation classes.

Every invalidated artifact and rebuild component remains an open obligation,
along with semantic composition and numerical equivalence. Consequently the
transaction dump ends with `application_status: not-applied`.

## Applied fusion candidate

R1E introduces `ritl.fusion.candidate/1` for the first registered
`conv2d` + `relu` transformation. Applying the R1D proposal creates new
objects; it never mutates the source execution, materialization, or dataflow
graph.

The reconstruction identifies the two source actions as one quotient action,
removes the private convolution result and its slot, renumbers identities, and
rebuilds primitive and transitive precedence. The ReLU output becomes the
fused action output. Materialization is then rebuilt from execution-value
incidence, so `features_linear` disappears while the final feature tensor is
produced by the fused action. Registered dataflow lowering derives the
convolution fibres directly for `fused_conv2d_relu` and emits no access to the
eliminated logical container.

The candidate is accepted only if the rebuilt graphs audit, slot safety is
proved, and the fused exact summary weakly simulates the ordered semantic
`conv2d`/`relu` fragment. This closes semantic composition and numerical
equivalence under the existing exact-reference contract. Resource ledgers,
work, span, logical traffic, footprint, scheduling, machine binding, backend
compilation, and measurement remain open for later rebuilding.

## Machine-open fusion resource record

R1F adds `ritl.fusion.machine-open-resources/1`, bound to one exact R1E
candidate. It rebuilds the source and transformed ledgers under two explicit
accounting conventions:

```text
work/span: typed primitive occurrences with parallel output points,
           increasing left-fold convolution reductions, and ReLU after Conv
logical boundary: one whole-container event per action/value incidence
```

For the current CNN this yields:

```text
typed work:               {multiply: 864, add: 789, relu: 72} -> unchanged
primitive span:           82 -> 82
logical boundary payload: 4712 B -> 3560 B
logical boundary events:  8 -> 6
sequential logical peak:  576 B -> 576 B
total declared peak:      2960 B -> 2960 B
```

The eliminated 1,152 bytes are exactly the logical write and read incidences
of the 576-byte private intermediate. This is not a claim that a particular
cache, memory link, or device transferred 1,152 fewer bytes. Likewise, six
logical events are not six hardware messages. Those fields remain open until
placement, event realization, allocation, scheduling, and machine declarations
exist.

## Inspection

```text
ritl dataflow-ir examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations

ritl dataflow-ir examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --format json

ritl dataflow-ir examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry registered --format json

ritl dataflow-ir examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry declared \
  --declaration tiny_cnn_feature_access --format json

ritl dataflow-ir examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry declared \
  --declaration tiny_cnn_feature_access --format dot

ritl dataflow-rewrite examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry declared \
  --declaration tiny_cnn_feature_access \
  --fuse FeatureConv:FeatureRelu:ex_features_linear \
  --name feature_fusion

ritl fusion-candidate examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry declared \
  --declaration tiny_cnn_feature_access \
  --fuse FeatureConv:FeatureRelu:ex_features_linear \
  --name feature_fusion

ritl fusion-resources examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry declared \
  --declaration tiny_cnn_feature_access \
  --fuse FeatureConv:FeatureRelu:ex_features_linear \
  --name feature_fusion

ritl strategy-step examples/tiny_cnn_walkthrough.ritl \
  --plan tiny_cnn_activations --geometry declared \
  --declaration tiny_cnn_feature_access \
  --fuse FeatureConv:FeatureRelu:ex_features_linear \
  --name feature_fusion
```

Both forms are deterministic and carry a content fingerprint. JSON is
structured for downstream visualization and strategy tooling.

## Explicitly absent

The schema contains no physical address, allocation, cache or memory level,
device, route, transfer event, bandwidth, latency, or measurement. Logical
access is not physical movement. Those claims require later machine binding,
strategy, backend, and evidence layers.
