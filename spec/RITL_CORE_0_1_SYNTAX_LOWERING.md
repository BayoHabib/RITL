# RITL Core 0.1 — Concrete Syntax and Lowering Specification

**Status:** Syntax Candidate 0.1  
**Normative dependency:** `RITL_CORE_0_1_NORMATIVE_CANDIDATE.md`  
**Purpose:** Fix the first concrete surface syntax and define the deterministic lowering pipeline into the normative Core IR.

---

## 1. Design rule

The parser does **not** define RITL semantics.

The source language is a convenient notation for constructing the objects defined by the Core specification:

\[
\text{Source}
\to
\text{AST}
\to
\text{Resolved HIR}
\to
\text{Semantic IR}
\to
\text{Execution IR}.
\]

The normative meaning remains attached to:

\[
\mathsf{Target}_S=(G_S,p,\mathcal C_S)
\]

and

\[
(G_E,\Psi_E),
\]

together with the well-formedness, safety, confluence, and refinement judgments.

This syntax deliberately contains no bytes, memory hierarchy, bandwidth, device, cache, workspace, or machine binding.

---

# 2. Why the grammar is intentionally small

Core 0.1 needs enough syntax to express:

- fixed-shape tensor signatures;
- a reference numerical contract;
- semantic inputs, parameters, values, ordered operator occurrences, and observations;
- execution-value identities and mutable slots;
- concrete parameter-valuation manifests backed by verified artifacts;
- encoders and decoders;
- atomic actions with ordered reads and simultaneous writes;
- optional proof-facing semantic summaries for exact fragments, operational
  stuttering, and registered auxiliary invariants;
- primitive execution precedence constraints;
- a named observation domain;
- a named discrepancy;
- a refinement claim and proof-method references.

It deliberately does **not** contain:

- arbitrary user functions;
- loops;
- dynamic control flow;
- a general predicate language for domains;
- arbitrary executable code in action bodies;
- resource quantities;
- machine descriptions.

The omitted constructs would materially enlarge the semantic problem and are not required for the first Rust milestone.

---

# 3. Lexical layer

## 3.1 Identifiers

Identifiers match:

```text
[A-Za-z_][A-Za-z0-9_]*
```

They are case-sensitive.

The following words are reserved in Core 0.1:

```text
const numerics scalar rounding fma reassociation reduction
order accumulator round_after_each_step allowed forbidden
semantic using input param value op observe
execution exec_value slot encode action read call implements summary stutter
precedence decode output
domain for all external
discrepancy traits reflexive separating symmetric triangle exact
certify refines on with tolerance safety by semantics
construction translation_validation numerical_bound
true false
```

A future version may add namespaces. Core 0.1 uses one lexical identifier form and separate semantic namespaces during name resolution.

## 3.2 Comments

```text
// line comment

/* block comment */
```

Block comments do not nest in Core 0.1.

## 3.3 Source spans

Every AST node MUST retain a source span:

```text
file_id
byte_start
byte_end
```

Line/column information MAY be derived from byte offsets.

Diagnostics MUST be able to refer to both the primary declaration and relevant secondary declarations.

---

# 4. Restricted constant language

Shape expressions are intentionally restricted to:

\[
\text{integer literals},\quad
\text{named constants},\quad
+,\ -,\ *,\quad
\text{parentheses}.
\]

Examples:

```text
const B = 1;
const C = 64;
const H = 56;
const W = H;

input x : tensor<fp32, [B, C, H, W]>;
```

There is no division, function call, runtime value, conditional, or environment lookup in Core 0.1 shape expressions.

After evaluation, every tensor dimension MUST be an integer in \(\mathbb N_0\).

Constant dependency cycles are ill formed.

This makes fixed-shape elaboration decidable and keeps the Semantic IR identical in spirit to the fixed finite signatures of the theory.

---

# 5. Numerical contracts in source

A reference contract is declared once and referenced by semantic modules.

Example:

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

The parser merely constructs syntax.

HIR resolution converts symbolic fields such as `nearest_even` and `lexical` into registered contract values.

Semantic admissibility still requires the operator environment to provide a unique denotation under the resulting \(\mathcal C_S\).

---

# 6. Semantic source syntax

Example:

```text
semantic ForkJoin using real_exact {
    input x : tensor<f64, []>;

    value u : tensor<f64, []>;
    value v : tensor<f64, []>;
    value y : tensor<f64, []>;

    op f = add_const(x; value = 1.0) -> u;
    op g = scale(x; alpha = 2.0) -> v;
    op h = add(u, v) -> y;

    observe y;
}
```

## 6.1 Explicit value declarations

Every semantic value is declared before lowering.

The parser does not infer output values from an operator expression.

This is intentional: a semantic value has an identity distinct from its producer.

## 6.2 Ordered arguments

The ordered list inside

```text
intrinsic(a, b, a)
```

is preserved exactly.

HIR stores it as:

```text
Vec<SemanticValueRef>
```

never as a set.

## 6.3 Attributes

Attributes are compile-time constants.

The parser preserves source order for diagnostics, but HIR canonicalizes them by attribute name after duplicate detection.

An occurrence with duplicate attribute names is ill formed.

The intrinsic registry determines:

- required attributes;
- optional attributes;
- default values;
- type constraints;
- semantic meaning.

## 6.4 Outputs

One output may be written without parentheses:

```text
op r = relu(x) -> y;
```

Multiple outputs use parentheses:

```text
op split = split2(x; axis = 1) -> (left, right);
```

The empty output tuple `()` is syntactically available only where an intrinsic registry explicitly permits a nullary result. It is not expected for ordinary semantic inference operators.

---

# 7. Concrete parameter-valuation syntax

Parameterized semantic targets require an explicit parameter set before a certification can denote

\[
\mathsf{Target}_S=(G_S,p,\mathcal C_S).
\]

Core 0.1 uses external canonical raw tensor artifacts:

```text
parameters zero_weights for ProjectedResidual {
    bind W1 = external "params/projected_residual/W1.raw"
              encoding raw_le
              sha256 "250480ec...";
}
```

`raw_le` means logical row-major tensor order with each scalar encoded by its declared fixed-width little-endian bit representation. The semantic tensor signature supplies element type and shape.

The external locator is a retrieval hint and is **not** the mathematical identity of the parameter. The verifier MUST read the artifact, verify its expected byte length and declared SHA-256 digest, and retain the actual canonical bytes as the concrete parameter-value representation before issuing a certificate.

SHA-256 is used for immutable engineering identity and cache invalidation; the logical valuation \(p\) is the verified decoded byte content, not the hash string by itself.

A certification for a parameterized target selects the set explicitly:

```text
certify baseline_exact
    execution baseline
    refines ProjectedResidual
    parameters zero_weights
    on all_projected_inputs
    with exact_output
    tolerance 0.0
{
    safety by slot_analysis;
    semantics by construction residual_direct;
}
```

For a semantic module with no parameters, the clause is optional and normally omitted.

---

# 8. Execution source syntax

A simple candidate:

```text
execution baseline for ForkJoin {
    exec_value ex_x : tensor<f64, []>;
    exec_value ex_u : tensor<f64, []>;
    exec_value ex_v : tensor<f64, []>;
    exec_value ex_y : tensor<f64, []>;

    slot sx : tensor<f64, []>;
    slot su : tensor<f64, []>;
    slot sv : tensor<f64, []>;
    slot sy : tensor<f64, []>;

    encode {
        input x -> sx as ex_x using identity_f64;
    }

    action au using exact_f64 {
        read sx as ex_x;
        call add_const(ex_x; value = 1.0)
            -> (su as ex_u);
        implements [f];
    }

    action av using exact_f64 {
        read sx as ex_x;
        call scale(ex_x; alpha = 2.0)
            -> (sv as ex_v);
        implements [g];
    }

    action ay using exact_f64 {
        read su as ex_u;
        read sv as ex_v;
        call add(ex_u, ex_v)
            -> (sy as ex_y);
        implements [h];
    }

    precedence au < ay;
    precedence av < ay;

    decode {
        sy as ex_y -> output y using identity_f64;
    }
}
```

The `implements` clauses are provenance only.

They do not enter the safety proof and do not establish refinement.

An action may additionally carry one proof-facing `summary` statement. The
summary is independent of `implements`: either annotation may appear first,
and neither one turns the other into evidence.

---

# 9. Action-body semantics

The execution meaning of a Core 0.1 action has exactly three conceptual parts:

\[
Pre_a,\quad K_a,\quad Eff_a.
\]

The surface syntax exposes this through `read` declarations and one `call`.
Optional `implements` and `summary` statements annotate that action without
changing (Pre_a), (K_a), or (Eff_a).

## 9.1 Reads

```text
read sx as ex_x;
```

lowers to the tag precondition

\[
(s_x,ex_x)\in Pre_a.
\]

Each slot may occur at most once among an action's `read` declarations.

An action may pass the same execution value multiple times to the call:

```text
read sx as ex_x;
call add(ex_x, ex_x) -> (...);
```

so argument multiplicity is preserved without duplicating the state precondition.

## 9.2 Call inputs

Every call input identifier MUST name an execution value introduced by a `read` in the same action.

Core 0.1 deliberately forbids implicit reads.

This ensures that:

\[
Reads(a)
\]

is syntactically explicit and usable by safety and independence analyses.

## 9.3 Call outputs

An output entry:

```text
sy as ex_y
```

means that, after the call completes, slot `sy` contains execution-value identity `ex_y`.

All outputs are committed simultaneously.

A slot may appear at most once in the result list.

## 9.4 Read-before-write

If the same slot appears in a read and an output:

```text
read sx as ex_x;

call relu(ex_x)
    -> (sx as ex_z);
```

the old `sx:ex_x` is read before the new `sx:ex_z` is committed.

This is the concrete syntax for Core's atomic in-place operation.

## 9.5 Purely operational actions

A registered execution semantic mode may expose an operation with no output tags:

```text
action barrier using runtime_control {
    call synchronize() -> ();
    summary stutter;
}
```

Such an action changes no slot tag in the Core abstraction.

Its concrete execution semantics still belongs to \(\Psi_E\).

The `summary stutter` declaration shown above is a separate proof obligation.
It is accepted only when the execution registry supplies the corresponding
operational-stutter rule and the action has no execution-value effects.

## 9.6 Proof-facing action summaries

An action may contain at most one of the following summary forms.

### Ordered exact fragment

```text
summary exact [f, g];
```

The non-empty list names semantic operator occurrences in the exact order in
which they are claimed to advance. The declaration does not prove that the
action realizes the fragment. A checker must match it against registered
execution evidence. A direct-reference action normally names one occurrence;
the registered `FusedAddConstScale` rule can discharge the supported
two-occurrence `add_const` then `scale` fragment.

### Plain operational stutter

```text
summary stutter;
```

This claims zero semantic steps. Core 0.1 accepts the plain form only for a
registered `OperationalStutter` action with no slot-tag effects. An arbitrary
effectful action cannot create unexplained execution content by declaring
itself invisible.

### Registered auxiliary rule

```text
summary by tile_add_partial [sum] (index = 0, count = 2);
summary by tile_add_finalize [sum] (count = 2);
```

The rule name selects a proof checker. The semantic occurrence list is
non-empty and ordered; rule attributes use the ordinary attribute grammar and
are canonicalized during HIR lowering. For the first tiled rule, partial
actions establish certified auxiliary invariants while taking zero semantic
steps, and the finalize action consumes a complete indexed family before
advancing the semantic `add` occurrence.

In all three forms:

\[
\boxed{\text{source summary declaration}\not\Rightarrow
       \text{registered summary theorem}.}
\]

The summary is proof metadata. It does not change action execution semantics,
and `implements [...]` remains independent provenance metadata.

The annotation is optional for backward compatibility with direct-construction
programs. An exact certification with no action summaries uses the existing
direct proof family. Once any action is summarized, the weak proof family is
selected and each reachable action must provide a summary; a missing summary
yields `open`, not an inferred theorem.

---

# 10. Execution semantic modes

The identifier following:

```text
action A using mode_name
```

does not denote a numerical datatype by itself.

It resolves through an **Execution Semantics Registry** to a mode object inside \(\Psi_E\).

The pair

```text
(mode_name, call_intrinsic)
```

must resolve to a registered action semantics.

Milestone 1F records three logically distinct components for each resolved
action:

```text
ActionSemanticsEvidence {
    PureDetTotal evidence,
    optional ExactReference evidence,
    RegisteredExecutionRule,
}
```

The current trusted rule identifiers are:

```text
DirectReference
OperationalStutter
FusedAddConstScale
TileAddPartial
TileAddFinalize
```

The rule is selected by the execution-semantics registry from the resolved
action semantics; it is not inferred from `implements` or from the spelling of
the source summary. In particular:

\[
\mathrm{PureDetTotal}\not\Rightarrow\mathrm{ExactReference}.
\]

For example:

```text
using int8_acc32
call conv2d(...)
```

may resolve to a different transition semantics from:

```text
using fp32_strict
call conv2d(...)
```

This is how the concrete syntax preserves the normative distinction:

\[
\mathcal C_S
\neq
\Psi_E.
\]

---

# 11. Encoder syntax

An encoder binding has the form:

```text
input x -> sx as ex_x using identity_fp32;
param W -> sw as ex_W using packed_weight_fp32;
```

Lowering records:

```text
source semantic value
destination slot
initial execution-value identity
encoder semantic reference
```

The Core safety engine uses only the destination slot and execution-value tag.

The concrete relation between semantic input/parameter content and execution content belongs to the encoder semantics and later refinement evidence.

An execution value appearing in the initial abstract state MUST be introduced by exactly one encoder binding per destination slot.

Multiple slots MAY receive the same execution-value identity if the encoder semantics explicitly represents replication.

---

# 12. Decoder syntax

A decoder binding has the form:

```text
sy as ex_y -> output y using identity_fp32;
```

This defines the terminal tag requirement:

\[
\widehat\xi(s_y)=ex_y.
\]

The named decoder semantics maps the execution payload to the semantic observable space.

Every semantic observed output MUST be supplied exactly once by the execution decoder.

A later version may support structured observation adapters; Core 0.1 keeps one explicit binding per observed semantic value.

---

# 13. Precedence syntax

Source declarations:

```text
precedence C1 < R1;
precedence R1 < C2;
```

form the primitive relation

\[
E_{\mathrm{prec}}.
\]

The source relation MUST be acyclic.

Lowering computes:

\[
\prec=TC(E_{\mathrm{prec}}).
\]

The HIR retains **both**:

```text
primitive_edges
transitive_precedence
```

because diagnostics should distinguish a user-written edge from an implied precedence pair.

The compiler MUST NOT invent semantic correctness from provenance.

A future `infer-precedence` tool may propose edges, but proposed edges are not part of Core 0.1 language semantics until accepted into the candidate or discharged by another proof rule.

---

# 14. Domain syntax

Core 0.1 deliberately avoids a general logical predicate language.

Two source forms exist:

```text
domain all_inputs for Model = all;
```

and

```text
domain validation_set for Model = external imagenet_val;
```

`all` denotes the complete semantic input value space induced by the semantic target's input signatures.

`external name` resolves to a registered domain object with its own identity and proof/provenance metadata.

This keeps domain semantics explicit without embedding an SMT language into the parser.

---

# 15. Discrepancy syntax

Examples:

```text
discrepancy exact_logits for ResNet18 = exact;
```

and

```text
discrepancy logits_linf for ResNet18 =
    external linf_logits
    traits [reflexive, separating, symmetric, triangle];
```

Traits are claims that must be backed by the discrepancy registry.

The source declaration does not prove the trait merely by spelling it.

During HIR resolution, the registry must confirm every declared trait.

If it cannot, the discrepancy declaration is ill formed.

---

# 16. Refinement-claim syntax

Example:

```text
certify fused_correct
    execution fused
    refines ResNet18
    on all_inputs
    with logits_linf
    tolerance 0.0
{
    safety by slot_analysis;
    semantics by translation_validation fused_equivalence;
}
```

This declaration creates a **proof obligation**, not an assertion that the result is already true.

The compiler or proof driver may return:

```text
proved
disproved-with-counterexample
open
ill-formed
```

as required by the normative candidate.

`slot_analysis` invokes the exact finite tag-state safety engine.

Other proof-method identifiers resolve to registered checkers.

Milestone 1F selects the bounded weak-forward-simulation checker with:

```text
semantics by construction weak_forward;
```

For this proof family, the checker explores all reachable structural branches
and discharges each action's summary against registered execution evidence.
The method name does not make a summary true by declaration.

---

# 17. AST

The AST is syntactic and unresolved.

A representative Rust-like schema is:

```rust
struct SourceFile {
    decls: Vec<TopLevelDecl>,
}

enum TopLevelDecl {
    Const(ConstDecl),
    Numerics(NumericsDecl),
    Semantic(SemanticDecl),
    Execution(ExecutionDecl),
    Domain(DomainDecl),
    Discrepancy(DiscrepancyDecl),
    Certify(CertifyDecl),
}

struct ActionDecl {
    // reads, call, provenance, and spans omitted here
    summary: Option<ActionSummaryDecl>,
}

enum ActionSummaryKind {
    Exact { ops: Vec<SpannedName> },
    Stutter,
    ByRule {
        rule: SpannedName,
        ops: Vec<SpannedName>,
        attrs: Vec<Attr>,
    },
}
```

Every node contains a `Span`.

Identifiers remain textual `Symbol`s.

No `ValueId`, `ActionId`, `SlotId`, or intrinsic registry ID exists in AST.

The AST MUST preserve:

- declaration order;
- argument order;
- result order;
- attribute source order;
- summary semantic-occurrence order and registered-rule attribute source order;
- source spans.

The AST MAY preserve comments for formatting tools, but comments are semantically irrelevant.

---

# 18. Name-resolution namespaces

Core 0.1 uses separate namespaces.

At minimum:

```text
Constant
NumericalContract
SemanticModule
SemanticValue        (local to a semantic module)
SemanticOccurrence   (local to a semantic module)
ExecutionModule
ExecValue             (local to an execution module)
Slot                  (local to an execution module)
Action                (local to an execution module)
Domain
Discrepancy
ExternalProofObject
```

Intrinsic and execution semantic names are resolved through registries rather than ordinary user declarations.

This means a semantic value named `relu` does not conflict with an intrinsic named `relu`.

Duplicate declarations in the same namespace and scope are ill formed.

---

# 19. Resolved HIR

HIR is the first compiler representation with resolved names and fixed shapes.

## 19.1 Semantic HIR

```rust
struct SemanticHir {
    name: SemanticModuleId,
    contract: NumericalContractId,

    values: Vec<SemanticValueHir>,
    ops: Vec<SemanticOpHir>,
    observations: Vec<SemanticValueId>,
}

struct SemanticValueHir {
    id: SemanticValueId,
    role: SemanticRole,
    signature: TensorSignature,
    span: Span,
}

struct SemanticOpHir {
    id: SemanticOpId,
    intrinsic: SemanticIntrinsicId,
    inputs: Vec<SemanticValueId>,
    outputs: Vec<SemanticValueId>,
    attrs: CanonicalAttrs,
    span: Span,
}
```

At this stage:

- constants have been evaluated;
- tensor shapes are fixed;
- names are resolved;
- attribute maps are canonical;
- intrinsic names are resolved;
- port order is preserved.

WF-S2 and semantic acyclicity may be checked during HIR validation or Semantic IR construction, but must be established before a valid Semantic IR is exposed.

## 19.2 Execution HIR

```rust
struct ExecutionHir {
    name: ExecutionModuleId,
    target: SemanticModuleId,

    exec_values: Vec<ExecValueHir>,
    slots: Vec<SlotHir>,
    encoder: Vec<EncodeBindingHir>,
    actions: Vec<ActionHir>,
    primitive_precedence: Vec<(ActionId, ActionId)>,
    decoder: Vec<DecodeBindingHir>,
}

struct ActionHir {
    id: ActionId,
    mode: ExecutionModeId,

    reads: Vec<ReadBindingHir>,
    call: ExecutionCallHir,
    writes: Vec<WriteBindingHir>,

    provenance: Vec<SemanticOpId>,
    summary: Option<ActionSummaryHir>,
    span: Span,
}

enum ActionSummaryHir {
    Exact {
        ops: Vec<SemanticOpId>,
    },
    Stutter,
    ByRule {
        rule: String,
        ops: Vec<SemanticOpId>,
        attrs: CanonicalAttrs,
    },
}
```

The write list is extracted from the call result syntax.

HIR preserves call input and output order even though abstract slot effects are later represented as a map. It also preserves exact-summary operator order, resolves every summary occurrence against the execution target's semantic namespace, and canonicalizes registered-summary attributes. Unknown occurrences and duplicate attributes are rejected during lowering.

---

# 20. Lowering: Source → AST

The parser performs only syntactic checks:

- token validity;
- delimiter matching;
- grammar conformance;
- basic lexical restrictions.

It does **not**:

- infer types;
- infer semantic dependencies;
- prove acyclicity;
- resolve intrinsics;
- evaluate shapes;
- check safety;
- infer refinement.

A syntactically valid program can still be ill formed at every later stage.

---

# 21. Lowering: AST → Resolved HIR

This stage performs deterministic elaboration.

## 21.1 Pass H1 — top-level symbol collection

Collect top-level names and detect same-namespace duplicates.

## 21.2 Pass H2 — constant dependency resolution

Construct the constant dependency graph.

Reject cycles.

Evaluate every `dim_expr` using exact mathematical integers.

Reject overflow only if the implementation cannot represent the mathematical result in its internal dimension type; such an implementation must use a sufficiently large integer representation or report an implementation-limit diagnostic distinct from language ill-formedness.

Require every elaborated dimension to lie in \(\mathbb N_0\).

## 21.3 Pass H3 — numerical-contract resolution

Resolve contract field names through the Numerical Contract Registry.

Produce `NumericalContractId`.

## 21.4 Pass H4 — semantic local-name resolution

Allocate stable IDs for all semantic values and operator occurrences.

Resolve every operator input/output reference.

Resolve observation references.

Do not derive operator dependencies yet from source ordering.

## 21.5 Pass H5 — intrinsic and attribute resolution

Resolve each semantic intrinsic through \(\Omega_{\mathcal C_S}\).

Canonicalize attributes.

Check duplicate, missing, unknown, and ill-typed attributes.

Produce the ordered input/output type obligation.

## 21.6 Pass H6 — execution local-name resolution

Allocate stable IDs for execution values, slots, and actions.

Resolve:

- encoder source semantic values;
- action reads;
- call arguments;
- action result slots/value tags;
- provenance references;
- summary semantic-occurrence references;
- registered-summary attributes;
- precedence endpoints;
- decoder observations.

## 21.7 Pass H7 — execution-semantics resolution

Resolve each `(mode, call)` pair through the Execution Semantics Registry.

Produce a `KernelSemanticsId` or equivalent entry in \(\Psi_E\), together with
its `PureDetTotal` evidence, optional `ExactReference` evidence, and explicit
`RegisteredExecutionRule`.

This pass does not infer the rule from provenance and does not treat a source
summary as registry evidence.

## 21.8 Pass H8 — domain/discrepancy/proof reference resolution

Resolve all external registry references.

No external object's mathematical claims are accepted unless its registered checker confirms them.

---

# 22. Lowering: HIR → Semantic IR

Semantic IR construction is independent of execution candidates.

The builder:

1. creates \(T,O,I,P,Out,\tau\);
2. preserves every ordered port;
3. computes a producer table for semantic values;
4. checks unique production;
5. rejects source production;
6. derives the direct dependency relation \(\triangleleft\);
7. checks acyclicity;
8. verifies occurrence type correctness;
9. records semantic-admissibility evidence references.

The valid result is:

\[
G_S=
(T,O,I,P,Out,\tau,\{in_o,out_o,F_o^{\mathcal C_S}\}).
\]

No execution object is consulted while constructing \(G_S\).

This independence is a required compiler invariant.

---

# 23. Lowering: HIR → Execution IR

Execution IR construction consumes the resolved execution module and its referenced semantic target identity, but does not modify Semantic IR.

For each action:

\[
Pre_a
=
\{(slot,value)\text{ from each read}\}.
\]

The ordered call argument list is retained separately for \(K_a\).

The effect map is:

\[
Eff_a:
SlotId\rightharpoonup ExecValueId
\]

constructed from call results.

Duplicate writes to one slot are rejected before IR construction.

The builder also creates:

```text
E_prec
prec = transitive_closure(E_prec)
encoder abstract initial-tag map
decoder terminal tag requirements
execution semantic references in Psi_E
proof-facing action summaries
```

Provenance and summaries are retained as metadata only. The registered
execution rule belongs to \(\Psi_E\); the summary remains an obligation that a
proof checker may discharge against that rule.

---

# 24. Execution IR invariants

A valid Core 0.1 Execution IR establishes at least:

1. every slot and execution value has a resolved execution signature;
2. every read pair has matching signatures;
3. every call argument names an explicitly read execution value;
4. every call output signature matches both the execution value and destination slot;
5. each action writes each slot at most once;
6. the action semantic entry in \(\Psi_E\) satisfies the Core totality requirement or references valid totality evidence;
7. encoder bindings are type compatible;
8. decoder bindings target every semantic observation exactly once;
9. primitive precedence is acyclic;
10. `prec` is exactly its transitive closure.
11. every summary occurrence resolves to an operator in the target semantic
    module and every registered-summary attribute map is canonical.

These are Execution IR well-formedness obligations, not safety obligations.

---

# 25. Safety-analysis input

The exact Core safety engine consumes only:

```text
ActionId set
transitive precedence
Pre_a tag requirements
Eff_a tag effects
initial abstract slot state
terminal decoder tag requirements
```

It does not need numerical tensor payloads.

This is justified only because Core 0.1 requires payload-total action semantics once tag preconditions hold.

The safety state is:

\[
q=(J,\widehat\xi).
\]

The initial state is produced by abstracting encoder bindings.

At every state the engine computes:

\[
En_\prec(J)
\]

and

\[
En_\phi(J,\widehat\xi).
\]

A mismatch returns a counterexample prefix.

---

# 26. Stable IDs and content hashes

Compiler-local IDs such as:

```text
SemanticValueId
SemanticOpId
ExecValueId
SlotId
ActionId
```

are dense or arena IDs and are not certificate identities.

Certificates instead use canonical content hashes.

Canonical hashing occurs after:

- name resolution;
- constant elaboration;
- attribute canonicalization;
- precedence normalization where appropriate.

Source spelling, comments, and irrelevant whitespace MUST NOT change a semantic object's content hash.

A semantically relevant change MUST change the appropriate hash.

In particular, the target certificate identity includes:

\[
hash(G_S),\quad hash(p),\quad hash(\mathcal C_S).
\]

Candidate identity includes:

\[
hash(G_E),\quad hash(\Psi_E).
\]

An action summary is excluded from this candidate hash. It is proof metadata,
not execution semantics: changing only a summary cannot change the denoted
candidate \((G_E,\Psi_E)\).

When a weak-simulation proof succeeds, the checked summary proof object is
included in the certificate identity under the domain:

```text
ritl.exact-refinement-certificate.v2
```

The v2 proof identity includes the proof family, explored product-state and
checked-transition counts, the checked summaries, registered-summary
attributes such as tile `index`/`count`, and terminal decoder representation
bindings. This changes the proof-artifact identity without changing the
refinement claim or execution-candidate identity.

---

# 27. Canonicalization rules

Core 0.1 canonicalization SHOULD satisfy:

- semantic input/output port order is preserved;
- semantic operator occurrence identity is stable within the canonical module;
- attribute ordering is canonical by attribute key;
- primitive precedence edge order is irrelevant;
- duplicate primitive precedence edges are removed;
- transitive closure is derived, not serialized as user authorship;
- declaration ordering that has no semantic effect may be normalized for hashing;
- execution call argument order is preserved;
- execution call output order is preserved;
- provenance ordering has no correctness meaning and may be canonicalized as a set.
- exact-summary semantic occurrence order is preserved in the checked proof object;
- registered-summary attributes are canonicalized by key in the checked proof object;
- source action summaries are excluded from execution-candidate hashing.

A future binary IR format should serialize canonical IDs rather than source names.

---

# 28. Diagnostic phases

RITL diagnostics should identify the phase that rejected an object.

Suggested codes:

```text
Pxxxx  parse / lexical
Nxxxx  name resolution
Cxxxx  constant elaboration
Sxxxx  Semantic IR / semantic WF
Exxxx  Execution IR / execution WF
Fxxxx  frontier / safety
Dxxxx  diamond / confluence
Rxxxx  refinement
```

Examples:

```text
S0102 multiple semantic producers
S0204 incompatible ordered input port
S0301 semantic dependency cycle

E0107 duplicate action write to slot
E0203 call argument was not explicitly read
E0302 unknown execution semantic mode

F1104 structurally enabled action is operationally disabled

R2001 proof engine returned open
R2403 proof rule requires triangle inequality
```

---

# 29. Projected residual conformance program

A first grammar-level conformance example is supplied separately as:

`projected_residual_core_0_1.ritl`

It should parse and lower to:

- one semantic target;
- one safe non-destructive execution;
- two initially incomparable branch actions;
- a join that depends on both branches;
- a four-trace structural execution space at the chosen action granularity.

A later negative variant should overwrite the shared input slot before the skip branch reads it and must be rejected by the exact safety engine.

---

# 30. Rust boundary implied by this document

This syntax/lowering specification suggests the following crate split without yet committing to implementation details:

```text
ritl-syntax       lexer, parser, spans, AST
ritl-hir          name resolution, constants, resolved HIR
ritl-semantics    contracts, intrinsic registry, Semantic IR
ritl-execution    execution registry, Execution IR
ritl-analysis     precedence, ideals, frontiers, exact slot safety
ritl-proof        proof-obligation API and result statuses
ritl-diagnostics  common diagnostic model
ritl-cli          user-facing commands
```

The first milestone needs:

```text
ritl-syntax
ritl-hir
ritl-semantics
ritl-execution
ritl-analysis
ritl-diagnostics
ritl-cli
```

`ritl-proof` can initially expose interfaces and result types without implementing universal refinement.

---

# 31. First milestone commands

A minimal CLI should eventually support:

```text
ritl parse file.ritl
ritl check file.ritl
ritl dump-hir file.ritl
ritl dump-semantic-ir file.ritl
ritl dump-execution-ir file.ritl
ritl safety file.ritl --execution baseline
```

Expected responsibility:

- `parse`: syntax only;
- `check`: all Core WF obligations available without universal proof search;
- `dump-*`: auditability;
- `safety`: exact finite slot analysis with counterexample witness.

A later milestone may add:

```text
ritl certify ...
ritl traces ...
ritl frontier ...
ritl confluence ...
```

---

# 32. Open syntax issues intentionally deferred

The following are not required to start the first Rust parser:

1. namespaces/imports;
2. user-defined semantic functions;
3. polymorphic source-level intrinsics;
4. structured parameter files;
5. embedded finite datasets;
6. predicate-domain language;
7. inline proof terms;
8. generic macros;
9. dynamic dimensions;
10. loops or stateful control flow.

Each would require a separate normative extension.

---

# 33. Syntax-candidate acceptance criteria

The concrete syntax is ready for Rust implementation when:

1. the EBNF parses the positive conformance examples unambiguously;
2. malformed examples have predictable parse locations;
3. every source construct has exactly one lowering destination;
4. no Semantic IR invariant depends on source declaration order unless explicitly stated;
5. no Execution IR safety property is silently inferred by the parser;
6. \(\mathcal C_S\) and \(\Psi_E\) remain separate;
7. provenance remains non-evidentiary;
8. source syntax contains no resource-layer concepts;
9. the grammar supports the projected residual positive and negative cases;
10. ResNet-18 can be represented without extending Core semantics.

After those checks, the grammar can be labeled **RITL Core 0.1 Concrete Syntax Candidate** and the `ritl-syntax` crate can begin.

---

# 34. Milestone 2A additive resource declaration

Milestone 2A adds `materialization` as a downstream top-level declaration. It
does not add resource fields to Semantic IR or Execution IR. The declaration
names an existing execution and explicitly records an opaque baseline plus
each materialized object's independent identity, optional execution-value
audit binding, source/retained flags, producer, complete consumer set, and
exact logical footprint.

Only `B`, `KiB`, `MiB`, and `GiB` are accepted, with binary multipliers and
checked `u64` arithmetic. Lowering creates a local `MaterializationValue`
namespace and rejects unknown execution/value/action names, duplicate local
names or consumers, illegal source producers, missing non-source producers,
and overflow. Precedence consistency is checked when building
`MaterializationIr` against the canonical Execution IR closure.

Core files without this declaration remain valid. The declaration constructs
the separate tuple `M=(V,V_src,V_out,prod,Cons,s)` and cannot affect Core
target, candidate, claim, or certificate identity.
