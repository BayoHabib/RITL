# Milestone 4B - concrete transformation checkers

This milestone implements the concrete transformation results of Chapter 4
through Theorem 4.15 and Equation 4.1.20 of *A Resource Theory of Inference*,
revision 1.8. It consumes M4A's complete-record discipline but does not yet
construct the M4C transformation graph or decision sandwich.

## Fusion

`certify_exact_fusion` accepts only a cover relation in an acyclic action
poset. It requires nonzero source-safety and transition-composition artifacts,
unchanged state/encoder/decoder and unfused transitions, and exactness under
the declared numerical contract. The quotient merges the two actions and is
checked again for acyclicity.

`rebuild_fusion_plan_ledger` implements the exact payload, message, and
operation-count identities only for a fully specified pair of plans with an
unobserved, internalized, single-consumer intermediate. The capacity analyzer
encodes Counterexample 4.7: 4-byte input/intermediate/output objects fit an
8-byte capacity before fusion, while an 8-byte fused workspace raises the
atomic footprint to 16 bytes.

## Tiling

The finite checker makes its quantification boundary explicit: every admitted
input case must have matching reference and reconstructed output digests.
Extractors, tile maps, reconstruction, numerical contract, dependency safety,
and transformed safety are mandatory. This proves the declared finite domain,
not all possible inputs.

The binary32 helper refuses to derive exactness from rectangular coverage when
two reduction trees differ. A nonzero reassociation contract can admit the
change; otherwise the result requires a positive tolerance. The stencil
ledger implements the exact payload, message, launch, and tile-footprint
identities. Its affine service estimate has the separate
`ModelApproximation` type.

## Rematerialization

Exact rematerialization requires a pure deterministic source action, the same
numerical map and input values, available inputs, safe new dependencies, no
hidden state or side effects, and a transformed safety certificate. Its plan
ledger distinguishes removing both store/reload transfers from removing only
the selected reload when another consumer still needs the stored value.

The serial break-even helper is accepted only when all strict model hypotheses
are declared. Equality does not count as favorable because the textbook
condition is strict.

## Layout and packing

A physical layout is checked for injectivity over its finite logical domain.
Exact layout conversion additionally requires a checked bijection and inverse,
conjugated encoder, every action, every producer/consumer, every transfer, and
decoder, plus source and transformed safety. Omitting one consumer therefore
cannot produce a certificate.

Row padding and quantized packing expose exact physical-footprint ledgers.
They do not claim that alignment reduces transactions or elapsed time.

## Numerical error

`propagate_numerical_error` computes

```text
sum_i eta_i product_{j=i+1}^m L_j
```

with exact rational arithmetic. Local and Lipschitz certificates, compatible
norms, and domains covering both exact and transformed reachable states are
required. The result is an `UpperBound`, not a prediction. If this bound is
above the budget, `InsufficientCertificate` is returned; actual budget
violation is not inferred.

## CLI examples

The four reproducible commands are listed in
`examples/transformation_checker_commands.txt`.

## Boundary

M4B checks individual transformations and their local ledgers. Composition
into a transformation graph, dominance/Pareto reasoning, relative discrepancy,
and one-sided performance decisions remain M4C.
