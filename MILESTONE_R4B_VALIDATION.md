# Research Milestone R4B validation record

Implemented scope:

- content-addressed `ritl.backend.triton.tile-add-policy/1`;
- recognition of a complete exactly certified
  `TileAddPartial* + TileAddFinalize` weak-simulation family;
- derived two-input/one-output logical ABI and equal tensor signatures;
- initial `f16`, `bf16`, `f32`, and `f64` element-type admission;
- checked nonzero element count and positive power-of-two block/warp policy;
- deterministic masked one-dimensional Triton add source and launch wrapper;
- exact source-byte SHA-256 commitment in
  `ritl.backend.triton.generated-source/1`;
- reconstructible `ritl.backend.triton.tile-add-lowering/1` identity;
- negative audit for altered generated source;
- distinct policy/source/lowering identities under block-size changes;
- CLI summary, annotated-source, and raw-source output;
- Python grammar validation without importing or executing Triton;
- no translation proof, Triton compilation, GPU execution, compiler-fact, or
  performance claim.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- triton-lower-tiled-add examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --format summary --name r4b_tiled_add
cargo run -q -p ritl-cli -- triton-lower-tiled-add examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --format raw-source --name r4b_tiled_add | python -c "import ast,sys; ast.parse(sys.stdin.read()); print('python syntax: ok')"
```

Fixture result:

```text
schema:                  ritl.backend.triton.tile-add-lowering/1
id:                      5fafea92503876cf892e3006f6c19b7d17d3c987d8941089abb2481ac9f952d1
source artifact:         f7dac5bcfc702dd2bbcdcf3bc3767431d41410a84a115f9d4af4b3d9f0eca2ed
source SHA-256:           173d139718754c5dcef93abb41be98281dd8142802125342c650cbde32f9a2b1
logical boundary:        ex_x, ex_y -> ex_z
logical tensor:          scalar f64
RITL tile count:         2
BLOCK_SIZE / num_warps:  128 / 4
semantic evidence:       DerivedProof
backend refinement:      Open
translation validation:  Open
compiler evidence:       Absent
Python syntax:           ok
```

The generated syntax follows the Triton vector-add programming pattern:
program IDs, block offsets, `tl.arange`, masked loads/stores, and a `triton.cdiv`
launch grid. This structural correspondence is not evidence that the generated
kernel refines the certified RITL target. Translation validation remains open.
