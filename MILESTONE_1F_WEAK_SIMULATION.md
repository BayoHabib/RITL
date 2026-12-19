# Milestone 1F — Semantic summaries and weak forward simulation

## Goal

Milestone 1E fixed the identity of the semantic target

\[
\mathsf{Target}_S=(G_S,p,\mathcal C_S)
\]

and the identity of the execution candidate. The remaining restriction in the
first exact proof rule was the direct-construction assumption

\[
1\ \text{execution action}
\leftrightarrow
1\ \text{semantic operator}.
\]

Milestone 1F removes that assumption for a bounded, checkable Core proof
language. Its proof object is a finite symbolic weak-forward-simulation check,
not a general theorem prover.

The supported non-bijective cases are:

- **fusion:** one execution action advances several semantic steps;
- **operational stuttering:** one execution action advances zero semantic
  steps;
- **tiled auxiliary state:** several actions take zero semantic steps while
  establishing registered auxiliary invariants, then a final action advances
  the semantic computation.

## 1. Proof-facing action summaries

An execution action may carry one optional summary.

### 1.1 Exact summary

```text
summary exact [f, g];
```

The action claims to realize the ordered semantic fragment \(f;g\). The list is
non-empty and its order is significant. This declaration is an obligation, not
evidence: the execution-semantics registry must supply a registered rule that
can discharge the exact fragment.

### 1.2 Plain stutter

```text
summary stutter;
```

The action claims to take zero semantic steps. In Core 0.1 this plain form is
accepted only for a registered operational-stutter action with no
execution-value effects.

### 1.3 Registered auxiliary rule

```text
summary by tile_add_partial [sum] (index = 0, count = 2);
summary by tile_add_finalize [sum] (count = 2);
```

The rule name selects a checker registered in the proof engine. The semantic
occurrence list is non-empty, and the attributes are lowered canonically. The
source spelling does not establish the registered theorem.

`implements [...]` remains independent provenance metadata. It is neither a
summary nor execution-semantics evidence.

Summary syntax is optional so Milestone 1D/1E programs remain valid. If every
action omits a summary, certification uses the existing direct-construction
proof family. If any action has a summary, certification selects weak
simulation and every action reachable in that execution must supply a summary;
there is no silent provenance-based fallback for an unannotated action.

## 2. Execution semantic evidence

Milestone 1F makes the separation introduced in Milestone 1D explicit in every
action:

```text
ActionSemanticsEvidence {
    PureDetTotal evidence,
    optional ExactReference evidence,
    RegisteredExecutionRule,
}
```

The two key non-implications are

\[
\boxed{\mathrm{PureDetTotal}\not\Rightarrow\mathrm{ExactReference}}
\]

and

\[
\boxed{
\text{source summary declaration}
\not\Rightarrow
\text{registered summary theorem}
}.
\]

The current trusted execution rules are:

```text
DirectReference
OperationalStutter
FusedAddConstScale
TileAddPartial
TileAddFinalize
```

The rule enum is part of execution semantic evidence. It is selected by the
execution registry and is never inferred from provenance.

## 3. Symbolic simulation relation

The checker does not enumerate tensor payloads. It explores a finite product
whose states are

\[
q=(J_E,\widehat\xi,J_S,\mu,\alpha),
\]

where:

- \(J_E\subseteq A\) is the set of completed execution actions;
- \(\widehat\xi\) is the exact Core slot/tag state;
- \(J_S\subseteq O\) is the set of semantic operators already simulated;
- \(\mu:V_E\rightharpoonup T\) records complete semantic representations;
- \(\alpha\) records registered auxiliary invariants that are not complete
  semantic values.

Initially,

\[
J_E=\varnothing,
\qquad
J_S=\varnothing,
\]

and exact encoder evidence establishes \(\mu(v_E)=t\) for every semantic input
and parameter source. This finite symbolic object represents the mathematical
relation \(R(\xi,\nu)\) used by weak simulation.

## 4. Breadth-first weak-step obligation

Exact slot safety is proved first. The simulation checker then performs a BFS
over all reachable product states. For every structurally enabled execution
action at every reachable state,

\[
R(\xi,\nu)
\land
\xi\xrightarrow{a}_E\xi'
\]

must be matched by the action's registered summary transition

\[
\nu\xrightarrow{*}_S\nu'
\]

such that the updated symbolic relation holds.

The BFS follows every structural execution choice, rather than a canonical
trace. Confluence is therefore not a premise: each reachable branch is checked
directly against the weak-simulation obligation.

## 5. Direct exact step

For a registered `DirectReference` action,

```text
summary exact [f];
```

is accepted only if:

- the action carries exact-reference evidence for the target contract;
- \(f\) is semantically enabled;
- intrinsic and canonical attributes match;
- ordered execution call inputs represent the ordered semantic inputs;
- action output order matches semantic output order.

The transition sets

\[
J'_S=J_S\cup\{f\}
\]

and extends \(\mu\) with the action outputs.

## 6. Fusion rule

The first multi-step registered exact rule is `FusedAddConstScale`, exposed by
the execution intrinsic `fused_add_const_scale`:

```text
summary exact [add1, scale2];
```

The checker verifies the semantic fragment

\[
add1:u=x+c,
\qquad
scale2:y=\lambda u,
\]

including that `scale2` consumes the output of `add1`, that the action boundary
input represents \(x\), and that the action attributes match the semantic
`value` and `alpha` attributes. It then matches the action with

\[
\nu
\xrightarrow{add1}_S
\nu_1
\xrightarrow{scale2}_S
\nu_2.
\]

The intermediate semantic value \(u\) need not have an execution
representation. This is the first concrete removal of the one-action / one-op
restriction.

## 7. Operational stuttering

For a registered `OperationalStutter`/`synchronize` action,

```text
summary stutter;
```

is matched by

\[
\nu\xrightarrow{0}_S\nu.
\]

The action must have no slot-tag effects. Effectful stuttering is deliberately
outside the plain rule; a future registered invariant rule would have to
explain every auxiliary value it creates.

## 8. Tiled auxiliary invariant

The first tiled theorem proves one binary semantic `add` using two partial
actions and one finalize action.

For

```text
summary by tile_add_partial [sum] (index = i, count = n);
```

the checker requires exact representations of both semantic add inputs and one
fresh auxiliary execution output. Rather than extending \(\mu\), it records

\[
\alpha(v)=\mathrm{TileAddPartial}(sum,i,n),
\]

while the semantic state stutters:

\[
J'_S=J_S.
\]

For

```text
summary by tile_add_finalize [sum] (count = n);
```

the action must consume exactly one certified partial for each index

\[
0,1,\ldots,n-1.
\]

Only then may the checker advance the semantic add step and establish
\(\mu(v_{out})=z\). A partial tile is never treated as a complete semantic
tensor.

`TileAddPartial` and `TileAddFinalize` are trusted registered
execution-semantics lemmas. Merely naming either source rule is insufficient.
A backend kernel still needs a separate refinement argument to the registered
execution intrinsic; Milestone 1F does not identify a source function name
with arbitrary machine code.

## 9. Terminal obligation

At every terminal product state, the checker requires:

- every semantic operator to have been simulated;
- every semantic observation to be decoded exactly once;
- every decoder to carry exact-reference adapter evidence;
- every decoded execution value to represent its declared semantic
  observation.

The accepted proof therefore establishes the exact observation relation at
every terminal structural trace.

## 10. Proof object and content identity

`ExactRefinementCertificate` now contains one of:

```text
ExactProofCertificate::DirectConstruction(...)
ExactProofCertificate::WeakSimulation(...)
```

The weak certificate records:

- the construction rule;
- the number of explored product states;
- the number of checked weak transitions;
- the checked action summaries, including registered-rule attributes;
- the terminal decoder representation relation.

Its certificate hash uses the new domain

```text
ritl.exact-refinement-certificate.v2
```

and includes the checked summary proof object. Tile indices and counts are part
of proof identity.

An action summary is deliberately excluded from the execution-candidate hash:
it is proof metadata, not execution semantics. Thus the Milestone 1E
target/candidate/claim hierarchy remains intact while the identity of the proof
artifact advances to v2.

## 11. Conformance examples

| Case | Example | Structural traces | Product states | Checked transitions |
|---|---|---:|---:|---:|
| Fusion | `examples/fused_chain_weak_simulation.ritl` | 1 | 2 | 1 |
| Operational stutter | `examples/operational_stutter_weak_simulation.ritl` | 2 | 4 | 4 |
| Tiled add | `examples/tiled_add_weak_simulation.ritl` | 2 | 5 | 5 |

All three positive examples are expected to prove exact slot safety, weak
forward simulation, and exact observational refinement. In the stutter case,
the two initially incomparable actions must be checked in both orders. In the
tiled case, the two partials stutter and establish auxiliary invariants; only
the finalize action advances the semantic `add`.

## 12. Deliberate limits

Milestone 1F does not provide:

- arbitrary fused-subgraph equivalence;
- arbitrary tiling algebra;
- symbolic arithmetic proof search;
- approximate refinement or quantization-error bounds;
- a proof-producing SMT backend;
- general stateful/control-flow simulation;
- memory or resource semantics.

The fused and tiled rules are registered Core theorems. Generalization requires
additional registered checkers or external proof objects.

## 13. Next boundary

With semantic meaning, execution, safety, confluence, concrete parameters,
content-addressed claims, direct refinement, fusion, operational stuttering,
and a first tiled invariant represented, Core 0.1 reaches a useful proof
boundary. The next theory layer can begin from Chapter 2:

\[
\boxed{
\text{Execution IR}
\longrightarrow
\text{Materialization / Liveness IR}
}
\]

without weakening the correctness boundary already established by Core 0.1.
