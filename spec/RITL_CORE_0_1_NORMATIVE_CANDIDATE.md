# RITL Core 0.1
## Normative Candidate Specification
### Resource-aware Inference Theory Language

**Status:** Normative Candidate 0.1  
**Scope:** Semantic Core, Execution Core, Safety Core, Refinement Core  
**Out of scope:** materialization sizes, memory capacity, data movement, I/O complexity, machine binding, measured performance

---

# 0. Normative intent

RITL Core 0.1 is a specification and verification language for finite, fixed-shape inference computations and candidate executions.

Its central engineering question is:

> **What may an inference implementation change while preserving the declared observable computation?**

The Core enforces the separation

\[
\text{semantic meaning}
\neq
\text{execution structure}
\neq
\text{safety}
\neq
\text{refinement}.
\]

RITL is not a model-authoring framework and is not a kernel language. Its role is to provide a normative layer in which:

1. a semantic target is declared;
2. one or more execution candidates are declared;
3. safety and confluence properties are checked or certified;
4. observational refinement is proved, disproved, or left open.

The Core invariant is:

\[
\boxed{
\text{No resource optimization is admitted before the candidate belongs to a declared correctness space.}
}
\]

Normative keywords **MUST**, **MUST NOT**, **SHOULD**, and **MAY** are used in the usual specification sense.

---

# 1. Formal domains

## 1.1 Element types

Let \(\mathcal D\) be a set of declared semantic element types.

For each semantic element type \(\delta\in\mathcal D\) and reference numerical contract \(\mathcal C_S\), let

\[
D_{\delta}^{\mathcal C_S}
\]

denote the admitted semantic values of that element type under \(\mathcal C_S\).

Examples include exact real arithmetic, IEEE binary32, IEEE binary16, BF16, signed integers, or other precisely declared representations.

A conforming implementation MUST associate each admitted semantic element type with a precise interpretation under every reference numerical contract it claims to support.

## 1.2 Tensor signatures

A tensor signature is

\[
\tau=(\delta,\mathbf n),
\qquad
\mathbf n=(n_1,\ldots,n_r)\in\mathbb N_0^r,
\qquad
r\in\mathbb N_0.
\]

The corresponding semantic value space is

\[
\mathcal X_\tau^{\mathcal C_S}
=
\left(D_\delta^{\mathcal C_S}\right)^{n_1\times\cdots\times n_r}.
\]

For \(r=0\), the shape is the empty tuple and the tensor is scalar.

Every shape in Core 0.1 Semantic IR MUST be finite and fully resolved before semantic evaluation.

Symbolic constants MAY appear in source syntax, but elaboration MUST reduce them to fixed finite dimensions before producing Semantic IR.

---

# 2. Reference numerical contracts

## 2.1 Reference contract

A reference numerical contract \(\mathcal C_S\) records every convention required to make the semantic target unambiguous.

A contract MAY specify:

```text
numerics fp32_strict {
    scalar = ieee754_binary32;
    rounding = nearest_even;
    fma = forbidden;
    reassociation = forbidden;

    reduction {
        order = lexical;
        accumulator = fp32;
        round_after_each_step = true;
    }
}
```

The concrete syntax is non-normative. The normative requirement is that every semantic operator occurrence has a unique denotation under the selected contract.

## 2.2 Contract completeness

If the selected contract leaves the denotation of any semantic occurrence ambiguous, the semantic module MUST be rejected as ill formed or semantically inadmissible.

For example, a floating-point reduction whose result depends on reduction order MUST NOT be treated as exact when the contract leaves the order unspecified.

---

# 3. Trusted semantic operator environment

Let \(\Omega_{\mathcal C_S}\) be the semantic operator environment under reference contract \(\mathcal C_S\).

For an intrinsic \(f\),

\[
\Omega_{\mathcal C_S}(f)
=
(
\operatorname{Type}_f,
F_f^{\mathcal C_S},
E_f
),
\]

where:

- \(\operatorname{Type}_f\) is the type-and-attribute rule;
- \(F_f^{\mathcal C_S}\) is its semantic denotation;
- \(E_f\) is evidence establishing the semantic admissibility properties required by the Core.

Core 0.1 distinguishes:

\[
\boxed{\text{type correctness}}
\]

from

\[
\boxed{\text{semantic admissibility}}.
\]

## 3.1 Static type admissibility

The decidable judgment

\[
\mathcal C_S;\Omega
\vdash_{\mathrm{type}}
o:\mathrm{ok}
\]

checks input/output signatures, ordered ports, attributes, and contract compatibility.

## 3.2 Semantic admissibility

The judgment

\[
\mathcal C_S;\Omega
\vdash
F_o:
\mathrm{PureDetTotal}
\]

requires evidence that \(F_o^{\mathcal C_S}\) is:

- pure;
- deterministic;
- total on its declared semantic domain.

This judgment need not be decidable by inference from arbitrary code.

A Core intrinsic MAY obtain this evidence from the Trusted Semantic Base. An external intrinsic MUST supply registered evidence or remain unavailable for Semantic Core.

Hidden mutable state, an implicit RNG, unspecified side effects, or an under-specified reduction MUST NOT be silently admitted.

---

# 4. Semantic Core

## 4.1 Semantic graph

A Semantic IR module elaborates to

\[
G_S=
\left(
T,O,I,P,Out,\tau,
\{in_o,out_o,F_o^{\mathcal C_S}\}_{o\in O}
\right),
\]

where:

- \(T\) is a finite set of semantic tensor values;
- \(O\) is a finite set of semantic operator occurrences;
- \(I\subseteq T\) is the set of runtime inputs;
- \(P\subseteq T\) is the set of fixed semantic parameters;
- \(Out\subseteq T\) is the set of observed outputs;
- \(\tau:T\to\mathcal T\) assigns one tensor signature to every semantic value;
- \(in_o:[m_o]\to T\) specifies ordered input ports;
- \(out_o:[n_o]\to T\) specifies ordered output ports;
- \(F_o^{\mathcal C_S}\) is the occurrence denotation under the reference contract.

Semantic values are immutable mathematical values.

Semantic Core contains no physical buffers, addresses, allocation policy, memory levels, device placement, kernels, streams, or resource costs.

## 4.2 Ordered ports

Input and output ports MUST preserve order and multiplicity.

Thus

\[
\operatorname{MatMul}(A,B)
\neq
\operatorname{MatMul}(B,A)
\]

as ordered applications in general, and

\[
\operatorname{Add}(x,x)
\]

contains two occurrences of the same semantic value in the input-port list.

A conforming implementation MUST NOT use a representation that destroys this information.

## 4.3 Direct dependency

For \(o,o'\in O\),

\[
o\triangleleft o'
\iff
\exists j\in[n_o],\exists i\in[m_{o'}]:
out_o(j)=in_{o'}(i).
\]

This relation is derived from semantic value flow. It is not independently declared as a second semantic source of truth.

---

# 5. Semantic well-formedness

The judgment

\[
\boxed{
\mathcal C_S;\Omega\vdash G_S\;\mathrm{wf}
}
\]

holds when all of the following are satisfied.

### WF-S1 — disjoint source roles

\[
I\cap P=\varnothing.
\]

### WF-S2 — unique producer

For every

\[
t\in T\setminus(I\cup P),
\]

there exists exactly one pair \((o,j)\) such that

\[
out_o(j)=t.
\]

### WF-S3 — sources are not produced

No value in \(I\cup P\) occurs at an operator output port.

### WF-S4 — occurrence type correctness

Every occurrence satisfies

\[
\mathcal C_S;\Omega
\vdash_{\mathrm{type}}
o:\mathrm{ok}.
\]

### WF-S5 — semantic acyclicity

The direct dependency relation \(\triangleleft\) is acyclic.

### WF-S6 — observation declaration

\[
Out\subseteq T
\]

and every \(t\in Out\) has a defined signature \(\tau(t)\).

WF-S6 does not require semantic evaluation and therefore introduces no circularity into well-formedness.

---

# 6. Semantic admissibility and evaluation

## 6.1 Semantic-module admissibility

A well-formed semantic graph is semantically admissible when every occurrence additionally satisfies

\[
\mathcal C_S;\Omega
\vdash
F_o:
\mathrm{PureDetTotal}.
\]

Write

\[
\boxed{
\mathcal C_S;\Omega
\vdash
G_S\;\mathrm{semantic}
}
\]

for this stronger judgment.

## 6.2 Semantic valuations

A semantic valuation is a partial typed map

\[
\nu:
T\rightharpoonup
\bigsqcup_{\tau\in\mathcal T}
\mathcal X_\tau^{\mathcal C_S}.
\]

Whenever \(\nu(t)\) is defined,

\[
\nu(t)\in
\mathcal X_{\tau(t)}^{\mathcal C_S}.
\]

Given runtime input

\[
x\in
\prod_{t\in I}
\mathcal X_{\tau(t)}^{\mathcal C_S}
\]

and fixed parameter valuation

\[
p\in
\prod_{t\in P}
\mathcal X_{\tau(t)}^{\mathcal C_S},
\]

the initial valuation \(\nu_0\) has domain \(I\cup P\) and is induced by \((x,p)\).

## 6.3 Semantic readiness

An occurrence \(o\) is semantically ready in \(\nu\) when

\[
Ready_S(o,\nu)
\iff
\forall i\in[m_o],
\quad
in_o(i)\in\operatorname{dom}(\nu).
\]

## 6.4 One-step semantic evaluation

Let

\[
in_o=(t_1,\ldots,t_m),
\qquad
out_o=(u_1,\ldots,u_n).
\]

If \(o\) is ready and

\[
F_o^{\mathcal C_S}
(
\nu(t_1),\ldots,\nu(t_m)
)
=
(w_1,\ldots,w_n),
\]

then

\[
\nu
\xrightarrow{o}_{S}
\nu'
\]

where

\[
\nu'
=
\nu[
u_1\mapsto w_1,\ldots,u_n\mapsto w_n
].
\]

Because semantic production is single assignment, semantic evaluation extends a valuation and does not overwrite an earlier semantic value.

## 6.5 Denotation

For any topological ordering

\[
\pi=(o_1,\ldots,o_{|O|}),
\]

evaluate occurrences in order from \(\nu_0\) to obtain \(\nu_f\), and define

\[
\llbracket G_S\rrbracket_{p}^{\mathcal C_S,\pi}(x)
=
(\nu_f(t))_{t\in Out}.
\]

### Theorem RITL-S1 — topological-order invariance

If

\[
\mathcal C_S;\Omega
\vdash
G_S\;\mathrm{semantic},
\]

then for all topological orders \(\pi_1,\pi_2\),

\[
\llbracket G_S\rrbracket_{p}^{\mathcal C_S,\pi_1}(x)
=
\llbracket G_S\rrbracket_{p}^{\mathcal C_S,\pi_2}(x).
\]

Hence RITL defines

\[
\boxed{
\llbracket G_S\rrbracket_{p}^{\mathcal C_S}
:
\mathcal X_I^{\mathcal C_S}
\to
\mathcal X_{Out}^{\mathcal C_S}.
}
\]

---

# 7. Semantic target identity

Core 0.1 defines the semantic target as

\[
\boxed{
\mathsf{Target}_S
=
(G_S,p,\mathcal C_S).
}
\]

The fixed parameter valuation \(p\) is part of the certified target.

A refinement certificate for a transformed implementation of folded, packed, sparse, quantized, or otherwise parameter-dependent weights MUST become invalid when the certified parameter valuation changes, unless the certificate is explicitly parametric.

Parametric parameter certificates are outside Core 0.1.

## 7.1 Concrete parameter instantiation

A parameterized certification MUST select a parameter set that instantiates every value in \(P\). Core 0.1 represents each parameter by canonical `raw_le` tensor bytes whose element type and shape are inherited from the semantic signature. The bytes are loaded from an external artifact, length-checked, and verified against a declared SHA-256 digest before certification.

The logical valuation \(p\) is the decoded canonical byte content. The SHA-256 digest is an engineering content identifier used for immutable artifact checking and certificate caching; it is not, by itself, the mathematical parameter value.

---

# 8. Execution Core

## 8.1 Execution semantic environment

Execution candidates are not required to use the reference numerical contract internally.

Let

\[
\Psi_E
\]

be the execution semantic environment. It assigns each execution action a complete numerical transition semantics.

Thus

\[
\mathcal C_S
\]

defines the reference computation, while

\[
\Psi_E
\]

defines the candidate execution semantics.

This distinction permits, for example:

\[
\text{FP32 reference}
\quad\text{vs}\quad
\text{INT8/INT32 candidate}.
\]

The refinement relation compares the resulting observations; it does not require identical internal representations.

## 8.2 Execution values

Let \(V_E\) be a finite set of execution-value identities.

Every

\[
v\in V_E
\]

has an execution signature

\[
\kappa(v).
\]

An `ExecValueId` identifies abstract content, not a storage location.

The same execution value MAY be represented in multiple slots:

\[
s_1:v,
\qquad
s_2:v.
\]

This represents abstract replication.

Recomputation produces a fresh execution-value identity by default:

\[
v'\neq v,
\]

even if a later semantic certificate proves their numerical contents equal.

Naming equality MUST NOT serve as a substitute for semantic equality evidence.

## 8.3 Slots

Let \(L\) be a finite set of mutable typed slots with

\[
\rho:L\to\mathcal T_E.
\]

A slot is an abstract execution-state location.

Core 0.1 assigns no byte size, physical address, alignment, memory level, allocation policy, or device placement to a slot.

---

# 9. Abstract and concrete execution state

## 9.1 Abstract state

The abstract execution state is

\[
\widehat\xi:
L\to V_E\cup\{\bot\}.
\]

If

\[
\widehat\xi(l)=v,
\]

then

\[
\kappa(v)=\rho(l).
\]

The execution-value tag is part of abstract safety semantics.

Two values with equal signatures remain distinct unless they have the same execution-value identity.

## 9.2 Concrete state

A concrete state stores both the execution-value identity and numerical payload:

\[
\xi(l)
\in
\{\bot\}
\cup
\bigsqcup_{v:\kappa(v)=\rho(l)}
\{v\}\times
\mathcal X_{\kappa(v)}^{\Psi_E}.
\]

The abstraction

\[
\alpha:\Sigma_E\to\widehat\Sigma_E
\]

forgets numerical payload while retaining execution-value identities.

---

# 10. Atomic execution actions

An execution action is

\[
a=(Pre_a,Eff_a,K_a).
\]

Here:

- \(Pre_a\) is a finite collection of required slot/value-tag pairs;
- \(K_a\) is the concrete numerical computation supplied by \(\Psi_E\);
- \(Eff_a\) is a finite simultaneous update of slots to fresh or existing execution-value identities.

## 10.1 Read-before-write atomicity

All reads of an action observe the pre-action state.

All numerical outputs are computed from those pre-action reads.

Only after all reads and numerical computations are complete are the writes in \(Eff_a\) committed simultaneously.

Thus an in-place action

```text
read sx as x;
write sx as z = call f(x);
```

means:

1. read the old \(sx:x\);
2. compute \(z\);
3. atomically replace the slot tag by \(sx:z\).

## 10.2 Unique write per action

A single action MUST NOT write the same slot more than once.

## 10.3 Core totality restriction

For Core 0.1, once all tag preconditions in \(Pre_a\) are satisfied, the numerical action transition \(K_a\) MUST be total on all payloads admitted by the declared execution signatures and any action-local certified domain.

Therefore action partiality in Core 0.1 may arise only from:

- an uninitialized slot;
- a mismatched execution-value identity;
- an undefined terminal decoder.

Payload-dependent guards are outside Core 0.1 unless they are encoded into a refined finite abstraction with a separate soundness proof.

This restriction is required so that abstract tag-state safety exactly characterizes operational definedness.

---

# 11. Execution precedence

## 11.1 Declared primitive constraints

The source-level execution declaration provides a finite acyclic relation

\[
E_{\mathrm{prec}}
\subseteq
A\times A.
\]

## 11.2 Induced precedence order

The normative execution precedence relation is the transitive closure

\[
\boxed{
\prec
=
TC(E_{\mathrm{prec}}).
}
\]

The source constraint graph and the induced precedence poset are different objects.

Redundant source edges do not strengthen the induced order when the corresponding precedence pair is already implied transitively.

---

# 12. Execution system

An execution system is

\[
G_E=
(
A,\prec,\Sigma_E,
\{\phi_a\}_{a\in A},
enc_p,
dec
).
\]

Each action fires exactly once in a complete Core 0.1 trace.

The encoder

\[
enc_p
\]

creates the initial execution state from runtime input and fixed parameters or their certified execution representations.

The decoder

\[
dec
\]

maps a terminal execution state into the semantic observable space.

One semantic operator MAY correspond to many actions.

One action MAY correspond to many semantic operators.

An action MAY be purely operational and correspond to zero semantic steps.

---

# 13. Execution well-formedness

The judgment

\[
\boxed{
\Gamma_E;\Psi_E
\vdash
G_E\;\mathrm{wf}
}
\]

checks:

- slot signatures;
- execution-value signatures;
- read compatibility;
- write compatibility;
- unique write per action;
- encoder typing;
- decoder typing;
- action-local numerical semantic availability in \(\Psi_E\);
- acyclicity of \(E_{\mathrm{prec}}\).

Well-formedness does not imply safety.

---

# 14. Structural scheduling state

For the precedence poset \((A,\prec)\), a set

\[
J\subseteq A
\]

is an order ideal when

\[
a\in J,\ b\prec a
\Longrightarrow
b\in J.
\]

For an ideal \(J\),

\[
En_\prec(J)
=
\{
a\in A\setminus J:
Pred(a)\subseteq J
\}.
\]

A structural trace is a linear extension of \((A,\prec)\).

A prefix

\[
(a_1,\ldots,a_k)
\]

is structurally admissible iff

\[
a_i\in En_\prec(J_{i-1})
\]

for every \(i\), where

\[
J_i=\{a_1,\ldots,a_i\}.
\]

---

# 15. Operational readiness

For abstract state \(\widehat\xi\), an action \(a\) is operationally enabled when every pair

\[
(l,v)\in Pre_a
\]

is satisfied by

\[
\widehat\xi(l)=v.
\]

Define

\[
En_\phi(J,\widehat\xi)
=
\{
a\in En_\prec(J):
Pre_a\text{ is satisfied in }\widehat\xi
\}.
\]

Always,

\[
En_\phi(J,\widehat\xi)
\subseteq
En_\prec(J).
\]

Because of the Core totality restriction, tag-level operational readiness is exact for action definedness.

---

# 16. Abstract execution transition

If

\[
a\in En_\phi(J,\widehat\xi),
\]

the abstract transition

\[
\widehat\xi
\xrightarrow{a}_{E}
\widehat\xi'
\]

is obtained by applying all tag writes in \(Eff_a\) simultaneously.

The completed set updates to

\[
J'=J\cup\{a\}.
\]

The abstract configuration transition is therefore

\[
(J,\widehat\xi)
\xrightarrow{a}
(J\cup\{a\},\widehat\xi').
\]

The abstract state graph is finite.

---

# 17. Safety

## 17.1 Global definition

\(G_E\) is safe on input domain \(D\) when every structurally admissible complete trace is concretely defined for every input \(x\in D\), and every resulting terminal state is decodable.

## 17.2 Exact abstract criterion for Core 0.1

Under:

1. Execution well-formedness;
2. the Core totality restriction;
3. a tag-complete encoder abstraction;
4. a tag-defined decoder condition;

the following criterion is exact.

At every reachable nonterminal abstract configuration,

\[
\boxed{
En_\phi(J,\widehat\xi)
=
En_\prec(J).
}
\]

At every reachable terminal configuration, the decoder precondition must hold.

Thus Core 0.1 safety is decidable by finite reachable-state exploration.

## 17.3 Safety diagnostics

A safety failure SHOULD return:

- a reachable action prefix;
- the completed ideal \(J\);
- the abstract state \(\widehat\xi\);
- \(En_\prec(J)\);
- \(En_\phi(J,\widehat\xi)\);
- the first structurally enabled but operationally disabled action;
- the missing or mismatched slot/value obligation.

---

# 18. Safety decidability

Let

\[
|A|=n,
\qquad
|L|=\ell,
\qquad
|V_E|=v.
\]

The crude configuration-space bound is finite:

\[
|\mathcal Q|
\leq
2^n(v+1)^\ell.
\]

Only order ideals and type-valid slot states are reachable, so the practical space is usually smaller.

Core 0.1 therefore classifies safety as:

\[
\boxed{\text{decidable but potentially exponential}.}
\]

Implementations MAY use memoization, antichain methods, symbolic states, or other exact accelerations, provided they preserve the normative result.

---

# 19. Local commutation

At reachable concrete configuration \((J,\xi)\), two distinct actions

\[
a,b\in En_\prec(J)
\]

satisfy the local diamond property when both orders are defined and

\[
\phi_b(\phi_a(\xi))
=
\phi_a(\phi_b(\xi)).
\]

RITL MAY establish a diamond by:

- syntactic read/write independence;
- a trusted intrinsic commutation theorem;
- symbolic equivalence;
- external proof.

Syntactic independence is sufficient, not necessary.

## 19.1 Simple independence rule

A sufficient static rule is:

\[
Writes(a)\cap(Reads(b)\cup Writes(b))=\varnothing
\]

and

\[
Writes(b)\cap(Reads(a)\cup Writes(a))=\varnothing.
\]

Under read-before-write atomicity, this certifies state commutation.

---

# 20. Confluence

### Theorem RITL-E1 — local diamonds imply state confluence

Assume \(G_E\) is safe on \(D\).

If every pair of jointly precedence-enabled actions satisfies the local diamond property at every reachable concrete configuration for every input in \(D\), then all admissible traces from a fixed input reach the same terminal concrete state.

Consequently,

\[
|\llbracket G_E\rrbracket_p^{\Psi_E}(x)|=1
\]

for every \(x\in D\).

This theorem is sufficient, not necessary, for observational determinism.

General semantic commutation is not decidable in Core 0.1 without additional proof evidence.

---

# 21. Observable execution semantics

For admissible trace

\[
\pi=(a_1,\ldots,a_{|A|}),
\]

define

\[
obs(\pi,x)
=
dec\left(
\phi_{a_{|A|}}
\circ\cdots\circ
\phi_{a_1}
(enc_p(x))
\right)
\]

when all transitions and the decoder are defined.

The observable candidate semantics is

\[
\boxed{
\llbracket G_E\rrbracket_p^{\Psi_E}(x)
=
\{
obs(\pi,x):
\pi\text{ structurally admissible and concretely defined}
\}.
}
\]

RITL MUST NOT silently collapse a nondeterministic observable set to one representative.

---

# 22. Observation domains and discrepancies

A refinement claim fixes a nonempty domain

\[
D
\subseteq
\mathcal X_I^{\mathcal C_S}
\]

and a discrepancy

\[
d_Y:
\mathcal X_{Out}^{\mathcal C_S}
\times
\mathcal X_{Out}^{\mathcal C_S}
\to
[0,\infty]
\]

satisfying

\[
d_Y(y,y)=0.
\]

A discrepancy carries separately certified mathematical traits, which MAY include:

- separating;
- symmetric;
- triangle inequality.

Proof rules requiring a trait MUST reject discrepancies for which that trait is not certified.

---

# 23. Observational refinement

The central correctness relation is

\[
\boxed{
G_E^{\Psi_E}
\preceq_{\varepsilon,D}^{d_Y}
\mathsf{Target}_S
}
\]

where

\[
\mathsf{Target}_S=(G_S,p,\mathcal C_S),
\]

and the relation holds iff:

1. \(G_E\) is safe on \(D\); and
2.

\[
\sup_{x\in D}
\sup_{y\in\llbracket G_E\rrbracket_p^{\Psi_E}(x)}
d_Y
\left(
y,
\llbracket G_S\rrbracket_p^{\mathcal C_S}(x)
\right)
\leq
\varepsilon.
\]

If \(d_Y\) is separating and \(\varepsilon=0\), the refinement is exact.

A finite test set proves a universal refinement claim only when that finite set is itself the complete declared domain.

---

# 24. Semantic summaries

An execution action MAY carry a semantic summary

\[
Summary(a).
\]

A summary states the abstract function that the action claims to realize.

A summary is not trusted merely because it is declared.

A separate proof obligation MUST establish

\[
K_a\models Summary(a).
\]

Provenance metadata such as

```text
implements [conv, bias, relu]
```

does not constitute semantic evidence.

---

# 25. Weak forward simulation

For exact general refinements, RITL permits a relation

\[
R(\xi,\nu)
\]

between execution states and semantic valuations.

A weak forward simulation certificate establishes:

## SIM-1 — initialization

\[
R(enc_p(x),\nu_0).
\]

## SIM-2 — step preservation

If

\[
R(\xi,\nu)
\]

and

\[
\xi\xrightarrow{a}_{E}\xi',
\]

then there exists \(\nu'\) such that

\[
\nu
\xrightarrow{*}_{S}
\nu'
\]

and

\[
R(\xi',\nu').
\]

Here

\[
\xrightarrow{*}_{S}
\]

is the reflexive transitive closure of semantic evaluation.

Therefore:

- zero semantic steps permit purely operational actions;
- one semantic step permits direct implementation;
- multiple semantic steps permit fusion.

## SIM-3 — terminal observation

If

\[
R(\xi_f,\nu_f)
\]

and \(\xi_f\) is terminal, then

\[
dec(\xi_f)
=
Obs(\nu_f).
\]

A valid weak forward simulation together with execution safety proves exact observational refinement.

---

# 26. Refinement proof mechanisms

Core 0.1 recognizes four proof families.

## 26.1 Construction

The candidate is produced by a sequence of rules whose semantic preservation is already certified, and a checker validates the composition.

## 26.2 Translation validation

A candidate-specific proof establishes exact equivalence or bounded discrepancy.

The validator MAY use SMT or another solver, but a solver failure MAY produce `open` rather than `false`.

## 26.3 Numerical bound

A proof derives an end-to-end error upper bound from local approximation and sensitivity evidence.

## 26.4 External proof

A registered checker verifies an external theorem or proof artifact, including:

- proposition identity;
- object identity;
- numerical contracts;
- domains;
- assumptions;
- conclusion.

A proof-producing search engine need not belong to the Trusted Semantic Base if its proof object is independently checkable.

---

# 27. Chain error propagation rule

Core 0.1 includes a numerical error rule only for chains.

Consider

\[
x_i=f_i(x_{i-1}),
\qquad
\widetilde x_i=\widetilde f_i(\widetilde x_{i-1}),
\qquad
1\leq i\leq m.
\]

Assume certified reachable-domain bounds

\[
\|\widetilde f_i(z)-f_i(z)\|_i
\leq
\eta_i
\]

and

\[
\|f_i(u)-f_i(v)\|_i
\leq
L_i\|u-v\|_{i-1}.
\]

Then

\[
\boxed{
\|\widetilde x_m-x_m\|_m
\leq
\sum_{i=1}^{m}
\eta_i
\prod_{j=i+1}^{m}L_j.
}
\]

The result has mathematical status

\[
UpperBound<Error>.
\]

It is not an exact observed error.

General DAG error propagation is outside Core 0.1.

---

# 28. Evidence model

RITL separates two independent evidence axes.

## 28.1 Mathematical status

Examples:

```text
Exact<T>
LowerBound<T>
UpperBound<T>
Interval<T>
Open<T>
```

This axis describes the logical relation between a quantity and the claim it supports.

## 28.2 Provenance

Examples:

```text
TrustedDefinition
DerivedProof
ExternalProof
Assumption
Calibration
Measurement
```

This axis records where the evidence came from.

Thus one may have:

```text
UpperBound<Error> by ExternalProof
Exact<MeasuredRuntime> by Measurement
```

for one specific measured run.

A provenance label MUST NOT change the mathematical status.

A conforming implementation MUST NOT silently convert measurement or calibration evidence into a universal proof claim.

---

# 29. Refinement certificate identity

A refinement certificate is bound to

\[
\boxed{
(
G_S,
p,
\mathcal C_S,
G_E,
\Psi_E,
D,
d_Y
).
}
\]

It contains at least:

```text
semantic_graph_hash
parameter_valuation_hash
reference_contract_hash
execution_graph_hash
execution_semantics_hash
domain_hash
discrepancy_hash
safety_certificate
epsilon_status
proof_object
```

If any semantically relevant component changes, the certificate MUST become invalid.

Core 0.1 SHOULD use content-addressed identities or an equivalent immutable-version mechanism.

---

# 30. Trusted Semantic Base

The Trusted Semantic Base (TSB) contains the minimum components that must be trusted for semantic certificates to be meaningful.

At minimum, the TSB contains:

- reference numerical-contract semantics;
- trusted semantic intrinsic denotations;
- type and well-formedness checker;
- proof/certificate checker.

The execution numerical semantics \(\Psi_E\) used by a certified candidate must itself be either:

- part of the trusted base; or
- accompanied by independently checkable semantics evidence.

Search procedures, optimizers, SMT solvers, autotuners, and heuristic schedulers SHOULD remain outside the TSB whenever they can return independently checkable proof objects.

Design principle:

\[
\boxed{
\text{trust the checker, not the search procedure}.
}
\]

---

# 31. Result statuses

For each proof obligation, RITL distinguishes, where meaningful:

```text
proved
disproved-with-counterexample
open
ill-formed
```

These statuses have distinct meanings.

## 31.1 proved

A registered proof rule or exact decision procedure establishes the claim.

## 31.2 disproved-with-counterexample

A valid counterexample establishes the negation of the claim.

## 31.3 open

No valid proof or disproof has been obtained.

`open` MUST NOT be presented as likely true or likely false by the normative core.

## 31.4 ill-formed

The object does not satisfy the syntactic or static semantic prerequisites required for the proof obligation.

---

# 32. Decidability table

Core 0.1 classifies its principal obligations as follows.

| Obligation | Core 0.1 status |
|---|---|
| Parsing | decidable |
| Name resolution | decidable |
| Fixed-shape constant elaboration | decidable for the restricted constant language |
| Semantic type checking | decidable |
| Unique producer | decidable |
| Semantic acyclicity | decidable |
| Semantic topological ordering | decidable |
| Semantic intrinsic PureDetTotal | evidence-required in general |
| Parameter artifact length/digest verification | decidable when artifacts are available |
| Execution type checking | decidable |
| Execution precedence closure | decidable |
| Order-ideal/frontier construction | decidable |
| Trace enumeration | decidable, potentially exponential |
| Slot-calculus safety | decidable, potentially exponential |
| Read/write independence diamonds | decidable, sufficient only |
| General semantic local diamond | not decidable in general; proof-required |
| Confluence via certified diamonds | checkable |
| Refinement on a finite explicit domain | decidable if all evaluators terminate |
| Universal exact refinement on an infinite domain | not decidable in general |
| SMT translation validation | theory-dependent; may return open |
| Chain numerical error certificate | checkable when premises are supplied |
| General DAG numerical error propagation | outside Core 0.1 |
| External proof | checkable relative to registered proof checker |

The existence of `open` is therefore part of the language semantics, not an implementation deficiency.

---

# 33. Minimal surface syntax

The following syntax is illustrative and non-normative.

```text
numerics <reference-contract> {
    ...
}

semantic <name> using <reference-contract> {
    input <value> : <tensor-type>;
    param <value> : <tensor-type>;
    value <value> : <tensor-type>;

    op <occurrence> =
        <intrinsic>(<ordered-inputs>; <attrs>)
        -> <ordered-outputs>;

    observe <values>;
}

parameters <name> for <semantic-name> {
    bind <semantic-param> = external <string-locator>
         encoding raw_le
         sha256 <string-digest>;
}

execution <name> for <semantic-name> {
    exec_value <name> : <execution-type>;
    slot <slot> : <execution-type>;

    encode {
        ...
    }

    action <name> using <execution-semantic-mode> {
        read <slot> as <exec-value>;
        write <slot> as <exec-value> =
            call <implementation>(...);
    }

    precedence <action> < <action>;

    decode {
        ...
    }
}

domain <name> {
    ...
}

discrepancy <name> {
    ...
}

certify <name>
    execution <execution-name>
    refines <semantic-name>
    [parameters <parameter-set>]
    on <domain>
    with <discrepancy>
    tolerance <epsilon>
{
    safety by <method>;
    semantics by <proof-method>;
}
```

The normative semantics is the IR and judgments in this document, not this concrete syntax.

---

# 34. Core conformance judgments

A conforming implementation exposes results equivalent to the following judgments.

## Semantic well-formedness

\[
\boxed{
\mathcal C_S;\Omega
\vdash
G_S\;\mathrm{wf}
}
\]

## Semantic admissibility

\[
\boxed{
\mathcal C_S;\Omega
\vdash
G_S\;\mathrm{semantic}
}
\]

## Semantic denotation

\[
\boxed{
\mathcal C_S;\Omega
\vdash
G_S:
\mathcal X_I^{\mathcal C_S}
\Rightarrow
\mathcal X_{Out}^{\mathcal C_S}
}
\]

## Execution well-formedness

\[
\boxed{
\Gamma_E;\Psi_E
\vdash
G_E\;\mathrm{wf}
}
\]

## Safety

\[
\boxed{
\Gamma_E;\Psi_E
\vdash
G_E\;\mathrm{safe}
}
\]

for Core 0.1 slot-calculus candidates satisfying the totality restriction.

## Confluence

\[
\boxed{
\Gamma_E;\Psi_E
\vdash
G_E\;\mathrm{confluent\ on}\ D
}
\]

when a valid proof is available.

## Observational refinement

\[
\boxed{
\mathcal C_S;\Omega;
\Psi_E;
D;
d_Y
\vdash
c:
G_E^{\Psi_E}
\preceq_{\varepsilon,D}^{d_Y}
(G_S,p,\mathcal C_S).
}
\]

Failure to prove a judgment is not automatically proof of its negation.

---

# 35. Deliberate exclusions

Core 0.1 intentionally excludes:

```text
byte footprints
logical liveness costs
physical buffer reservation
physical addresses
alignment
memory hierarchy
transfer traffic
bandwidth
latency models
cache behavior
workspace size
CPU/GPU binding
queues
stochastic arrivals
energy
monetary cost
```

Their absence is a design boundary.

Later RITL layers MUST consume Core objects rather than silently inserting resource properties into Semantic Core or Execution Core.

---

# 36. Normative lowering architecture

The intended Core lowering pipeline is

\[
\text{RITL source}
\to
\text{AST}
\to
\text{resolved HIR}
\to
\boxed{\text{Semantic IR}}
\to
\boxed{\text{Execution IR}}
\to
\boxed{\text{Core certificates}}.
\]

Later extensions may add

\[
\boxed{\text{Materialization IR}}
\to
\boxed{\text{Movement IR}}
\to
\boxed{\text{Machine-bound IR}}.
\]

The distinction among these representations is normative.

---

# 37. Reference conformance cases

## 37.1 Minimal case

A projected residual block SHOULD be maintained as the minimal conformance case because it exercises:

- fan-out;
- fork/join;
- incomparable branches;
- destructive aliasing;
- missing join precedence;
- local commutation;
- multiple admissible traces.

## 37.2 Architecture-scale case

ResNet-18 SHOULD serve as the first architecture-scale conformance case.

The conformance suite should test at least:

- semantic graph well-formedness;
- semantic admissibility;
- fixed-shape elaboration;
- topological-order invariance assumptions;
- multiple execution structures for one semantic target;
- exact frontier generation;
- safety counterexamples for destructive aliasing;
- safety counterexamples for a missing join constraint;
- local-diamond reasoning;
- exact refinement;
- approximate refinement interface;
- certificate invalidation after parameter or contract changes.

---

# 38. Rust implementation boundary

The first Rust implementation MUST treat this specification as normative rather than mechanically porting the Python prototype.

The first implementation milestone is restricted to:

\[
\text{parser}
\to
\text{resolved HIR}
\to
\text{Semantic IR}
\to
\text{Execution IR}
\to
\text{WF}
\to
\text{exact slot-safety analysis}.
\]

The first Rust milestone does not need to solve universal observational refinement.

It MUST, however, expose the proof-obligation interface and result statuses required for later refinement engines.

---

# 39. Normative candidate summary

RITL Core 0.1 now defines two independently interpreted computations:

\[
\boxed{
\mathsf{Target}_S=(G_S,p,\mathcal C_S)
}
\]

and

\[
\boxed{
(G_E,\Psi_E).
}
\]

The semantic target defines the reference observable function

\[
\llbracket G_S\rrbracket_p^{\mathcal C_S}.
\]

The execution candidate defines a set-valued observable semantics

\[
\llbracket G_E\rrbracket_p^{\Psi_E}.
\]

The Core first requires structural and operational legality, then asks whether

\[
\boxed{
G_E^{\Psi_E}
\preceq_{\varepsilon,D}^{d_Y}
(G_S,p,\mathcal C_S).
}
\]

Only candidates inside that declared correctness space may proceed to later resource layers.
