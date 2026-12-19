# Resolved HIR dump

RITL exposes the complete name-resolved and typed `ResolvedProgram` through
the CLI. The command lowers the source exactly once and emits either a human
diagnostic representation or versioned JSON.

## Commands

```text
ritl dump-hir model.ritl
ritl dump-hir model.ritl --format text
ritl dump-hir model.ritl --format json
```

`text` is the default. It is exhaustive and includes derived Rust type and
variant names, identifiers, resolved signatures, attributes, bindings,
materializations, proof declarations, and source spans. It is intended for
humans and compiler debugging; its exact whitespace is not a compatibility
contract.

JSON is wrapped in a schema envelope:

```json
{
  "schema": "ritl.hir",
  "schema_version": 1,
  "program": {
    "constants": [],
    "numerics": [],
    "semantic_modules": [],
    "execution_modules": [],
    "materialization_plans": [],
    "parameter_sets": [],
    "domains": [],
    "discrepancies": [],
    "certifications": []
  }
}
```

The JSON payload is the actual serialized `ResolvedProgram`, not a second
reconstructed summary. It retains:

- resolved constant values and numerical contracts;
- semantic value/operator IDs, roles, signatures, attributes, observations,
  and spans;
- execution values, slots, encoders, calls, summaries, precedence, decoders,
  and spans;
- materialization IDs, producer/consumer links, footprints, baseline, and
  retention flags;
- parameter bindings, domains, discrepancy declarations, and certification
  methods when present.

Consumers must check both `schema` and `schema_version`. Additive or breaking
schema evolution must update the version rather than silently changing the
machine-readable contract.

## Tiny CNN conformance

For `examples/tiny_cnn_walkthrough.ritl`, the JSON dump was parsed by an
independent Python JSON parser and checked to contain:

```text
schema=ritl.hir, schema_version=1
semantic=TinyCnn, operators=3
execution=layer_by_layer, actions=3
materialization=tiny_cnn_activations, baseline=2384
semantic source span={source:0,start:398,end:1438}
```

The `ritl-hir` unit test also parses the emitted JSON with `serde_json` and
checks semantic, execution, materialization, and span fields.
