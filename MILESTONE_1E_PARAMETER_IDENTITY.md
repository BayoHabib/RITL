# Milestone 1E — Concrete parameter identity and content-addressed proof claims

## Goal

Milestone 1D exposed a formal gap: the semantic target is

\[
\mathsf{Target}_S=(G_S,p,\mathcal C_S),
\]

but the source language could declare parameter *names and types* without instantiating the valuation \(p\).

Milestone 1E closes that gap before resource layers or more general proof rules are added.

## 1. Concrete parameter sets

A parameterized certification now selects a named parameter set:

```text
parameters zero_weights for ProjectedResidual {
    bind W1 = external "params/projected_residual/W1.raw"
              encoding raw_le
              sha256 "...";
    ...
}
```

and:

```text
certify baseline_exact
    execution baseline
    refines ProjectedResidual
    parameters zero_weights
    ...
```

HIR requires the set to bind every semantic parameter exactly once and no non-parameter value.

## 2. Canonical `raw_le` parameter encoding

For Core 0.1, `raw_le` means:

1. logical row-major tensor order;
2. fixed-width scalar representation determined by the semantic element type;
3. little-endian scalar bytes;
4. no container header, padding, compression, or metadata.

The expected byte length is therefore derived from the semantic signature:

\[
B(\tau)=\left(\prod_i n_i\right)w(\delta).
\]

The verifier rejects wrong length before certification.

## 3. Hashes are identifiers, not mathematical values

The external path is a locator only. The verifier reads the file, checks its length, computes SHA-256, compares it to the declared digest, and retains the actual canonical bytes in `VerifiedParameterSet`.

Thus the logical parameter value is the canonical byte payload interpreted under the declared signature and encoding. SHA-256 is used for artifact integrity, immutable cache identity, and certificate invalidation.

This distinction matters:

\[
\boxed{p \neq \operatorname{SHA256}(p).}
\]

A digest is not silently promoted to a mathematical equality proof.

## 4. Parameter manifest

After verification, RITL constructs a manifest fingerprint from:

```text
target module identity
semantic parameter identity
semantic tensor signature
encoding
byte length
verified payload SHA-256
```

The locator path is deliberately excluded. Moving an unchanged artifact does not change the parameter manifest.

## 5. Hash implementation

A dependency-free `ritl-hash` crate now implements SHA-256 and domain-separated length-prefixed canonical hashing.

Known SHA-256 test vectors for the empty string and `abc` are included in source tests.

No general serialization format is trusted as an implicit hash encoding; every fingerprint has a domain string such as:

```text
ritl.semantic-graph.v1
ritl.parameter-manifest.v1
ritl.semantic-target.v1
ritl.execution-candidate.v1
ritl.refinement-claim.v1
ritl.exact-refinement-certificate.v1
```

## 6. Fingerprint hierarchy

The first content-addressed hierarchy is:

\[
h_S = H(G_S),
\]

\[
h_C = H(\mathcal C_S),
\]

\[
h_p = H(p\text{-manifest}),
\]

\[
\boxed{h_T=H(h_S,h_C,h_p)},
\]

then

\[
h_E=H(G_E,\Psi_E),
\]

\[
\boxed{h_{cand}=H(h_E,h_T)}.
\]

For a refinement obligation:

\[
\boxed{h_{claim}=H(h_T,h_{cand},h_D,h_d,\varepsilon)}.
\]

Finally, the proof artifact gets a distinct identity:

\[
\boxed{h_{cert}=H(h_{claim},\text{proof family},\text{proof object})}.
\]

This separates the identity of **what is being proved** from the identity of **how it was proved**.

## 7. Provenance remains outside semantic candidate hashing

`implements [...]` is still provenance metadata only. It is used by the current direct-construction proof search to propose an action/operator correspondence, but it is not included in execution semantic identity.

This is intentional. Two source files with different provenance annotations can denote the same execution candidate.

The proof-artifact identity, however, includes the checked action/operator mapping actually used by the proof.

## 8. Canonical-hash boundary

The v1 fingerprints are **sound invalidation fingerprints**, not yet full graph-isomorphism canonical forms.

Whitespace, comments, spans, external artifact paths, and provenance do not enter semantic/candidate hashes.

Dense resolved IDs and ordered IR structure do enter v1 hashes. Therefore some semantics-preserving source reorderings may produce different fingerprints. This is conservative: it may invalidate a reusable certificate unnecessarily, but must not silently reuse a certificate after a semantically relevant change.

Full alpha-renaming / graph-isomorphism canonicalization is deferred.

## 9. Parameterized direct construction

The direct exact-construction rule can now certify the projected residual example after the selected parameter artifacts are verified.

The checker still does not infer correctness from the numerical values themselves. The direct rule proves that semantic and execution computations use the same represented sources and exact-reference actions. The concrete parameter set fixes the target instance to which the certificate is attached.

Expected outcome:

```text
VERIFIED PARAMETERS: `zero_weights`
PROVED EXACT REFINEMENT: `baseline_exact`
target fingerprint: ...
candidate fingerprint: ...
claim fingerprint: ...
certificate id: ...
```

## 10. New crates

```text
ritl-hash    SHA-256 + canonical domain-separated hashing
ritl-params  parameter artifact verification + concrete parameter valuation manifests
```

The Core dependency direction remains acyclic:

```text
syntax -> hir -> semantics -> params
                  |
                  +-> execution -> analysis
                         |            |
                         +------------+-> proof
```

## 11. What Milestone 1E does not prove

This milestone does not yet provide:

- a general proof for fused actions;
- tiled partial-state invariants;
- weak-forward-simulation proof terms;
- quantized parameter transformations;
- approximate refinement bounds;
- a proof-producing SMT backend;
- a machine/resource model.

Those remain later proof/resource layers.

## 12. Next proof boundary

With \(p\) and certificate identity now explicit, the next proof extension can safely generalize

\[
\text{one action} \leftrightarrow \text{one semantic operator}
\]

toward

\[
\boxed{R(\xi,\nu)}
\]

using semantic summaries and weak forward simulation, which is the required route for fusion, tiling, and operational stuttering.
