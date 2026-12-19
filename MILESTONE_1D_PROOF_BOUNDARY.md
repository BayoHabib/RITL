# RITL Milestone 1D — Proof Boundary

## 1. Purpose

Milestone 1D is the first point at which RITL distinguishes a **checked correctness certificate** from descriptive provenance.

The implementation now has three logically different statements:

\[
\text{action is total}
\neq
\text{action is exact-reference equivalent}
\neq
\text{execution refines the semantic target}.
\]

`ritl-execution` records the first two as different evidence fields. `ritl-proof` is responsible for the third.

---

## 2. Independence certificate

For a safe reachable configuration \((J,\widehat\xi)\), let \(a,b\in En_\prec(J)\).

The current checker proves the local diamond using the sufficient condition

\[
W(a)\cap(R(b)\cup W(b))=\varnothing,
\]

\[
W(b)\cap(R(a)\cup W(a))=\varnothing.
\]

Because actions use read-before-write atomicity and simultaneous commits, this condition establishes that the two state transitions touch no location in a conflicting way. If it holds for every jointly enabled pair at every reachable safe configuration, `ritl-analysis` emits a `ConfluenceCertificate`.

A syntactic conflict does **not** disprove confluence. It yields `Open`, because two conflicting actions may still commute by a semantic theorem unavailable to this checker.

---

## 3. Direct exact construction rule

The first refinement rule is intentionally restrictive.

It applies only when:

- safety is proved by exact slot analysis;
- the domain is `all`;
- the discrepancy is `exact`;
- tolerance is exactly zero;
- the semantic target has no unbound parameters;
- there is exactly one execution action for every semantic operator occurrence;
- every action carries exactly one provenance occurrence;
- every action has trusted exact-reference evidence;
- action intrinsic and canonical attributes equal those of the semantic occurrence;
- ordered execution inputs represent the corresponding ordered semantic inputs;
- ordered outputs establish representations of the semantic outputs;
- exact encoder and decoder adapters close the representation relation.

The checker constructs a finite relation

\[
M:V_E\rightharpoonup T
\]

from execution-value identities to semantic values.

The relation begins with encoder bindings. Semantic operators are then processed in a semantic topological order. For operator \(o\), its realizing action \(a\) is checked against the already established representation of every input. Exact-reference evidence then justifies extending \(M\) to the ordered outputs.

Finally, every decoded observation must be represented by the corresponding semantic output.

---

## 4. Why safety plus direct construction covers every execution trace

The proof rule is not merely “compare one schedule”.

Suppose an action realizing semantic operator \(o\) consumes an execution value representing a non-source semantic value \(t\). The direct construction relation establishes that \(t\) is produced by the action realizing the unique semantic producer of \(t\).

If the consumer action were structurally allowed to execute before that producer, the required execution-value tag would not yet be present. Exact slot safety forbids such a structurally admissible but operationally undefined prefix.

Therefore every safe execution trace induces an ordering of semantic occurrences compatible with semantic data dependence. Such an ordering is a semantic topological order.

By semantic topological-order invariance, all those orders yield the same semantic observation.

Thus the direct construction rule establishes the universal trace quantification required by observational refinement for its supported fragment.

---

## 5. Why confluence is useful but not required by the direct rule

The direct refinement rule can establish correct observations even when terminal execution states differ in irrelevant slots.

Confluence is therefore not a prerequisite for refinement.

This distinction is important:

\[
\text{state confluence}
\Longrightarrow
\text{observational determinism},
\]

but observational correctness can hold without full state confluence.

The confluence checker is retained because it is a powerful independent certificate and can drastically simplify later proof obligations.

---

## 6. Parameter boundary

The normative target is

\[
\mathsf{Target}_S=(G_S,p,\mathcal C_S).
\]

The current surface language declares semantic parameters and their signatures, but it does not bind a concrete parameter valuation \(p\) to a stable artifact identity.

For that reason, `ritl-proof` does not issue a full exact certificate for parameterized targets. It returns

```text
Open(ParameterValuationUnbound)
```

instead.

This exposes a real language-design requirement: the next certificate-identity extension must add an explicit, immutable parameter valuation reference before a parameterized model can receive a Core 0.1 exact refinement certificate.

---

## 7. Current proof statuses

For certification:

```text
Proved(ExactRefinementCertificate)
DisprovedWithSafetyCounterexample(...)
Open(...)
IllFormed(...)
```

A safety counterexample disproves refinement because safety is a conjunct of the refinement definition.

A failed direct-construction pattern match normally yields `Open`, not `Disproved`, because another proof method may still establish correctness.

---

## 8. Next proof extension

The next refinement rule should not weaken this direct rule. It should add a separate mechanism for semantic summaries / weak forward simulation, enabling:

- fusion;
- tiling;
- operational stuttering;
- non-one-to-one action/operator mappings.

Only after parameter identity and certificate identity are stable should RITL move into memory/resource layers.
