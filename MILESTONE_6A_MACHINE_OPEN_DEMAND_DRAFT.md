# Milestone 6A - machine-open kernel demand draft

This milestone implements the normative content actually present in Chapter 6
of *A Resource Theory of Inference*, revision 1.8. The chapter is explicitly an
opening edition: it contains its contract, Section 6.1, Proposition 6.1, Table
6.1, and two exercises, but not the promised formal demand-record definition.

## Machine-open boundary

`ritl-kernel-demand` is downstream of semantic, execution, resource, and
transformation certificates but upstream of Chapter 5 binding. Its exact
candidate vector keeps six coordinates separate:

```text
P     persistent scalar parameter count
F     typed primitive-operation multiset
D     primitive-operation dependency depth
Braw  raw simultaneously required compute-side storage
QB    payload at one declared abstract boundary
NB    declared contiguous event count at that boundary
```

`D` is not elapsed time. `Braw` is not allocated physical capacity. `QB` is not
traffic on every physical link. Boundary-specific arithmetic intensity is not
a latency model.

## Table 6.1

`monoid_reduction_demands(n, omega)` requires `n=2^h`, `h>=2`, and positive
scalar width. It returns exact candidate-relative vectors:

| Candidate | F | D | Braw/omega | QB/omega | NB |
|---|---:|---:|---:|---:|---:|
| C: streaming chain | n-1 | n-1 | 2 | n+1 | 2 |
| R: resident tree | n-1 | h | n | n+1 | 2 |
| M: materialized tree | n-1 | h | 3 | 3n-3 | 2h |

For Exercise 6.1 with `n=16` and two-byte scalars, the implementation obtains:

```text
C = (P=0,F=15,D=15,Braw=4 B,QB=34 B,NB=2)
R = (P=0,F=15,D=4, Braw=32 B,QB=34 B,NB=2)
M = (P=0,F=15,D=4, Braw=6 B,QB=90 B,NB=8)
```

No pair dominates another over the complete listed demand vector. C and R
have equal intensity `15/34 op/B`, while latency ordering remains `Open`.

## Proposition 6.1

Two executable counterexamples are provided:

- lookup and dense projection share `P=Vd` but have different typed operation
  multisets and touched-parameter payload;
- C and R share `(P,F,QB,NB)` but differ in both raw storage and primitive depth.

The API therefore does not offer a one-number kernel size or a reconstruction
from parameter count, FLOPs, or intensity.

## Prebinding audit

`audit_prebinding_claim` implements Exercise 6.2's four repairs. It rejects:

- treating abstract `QB` as charged traffic on every physical link;
- treating `Braw` as proof of fit in any advertised store;
- multiplying primitive depth by an unbound operation duration to claim span;
- inferring equal latency from equal arithmetic intensity.

Each result names the first missing Chapter 5 binding and the strongest valid
machine-open replacement statement.

## Provisional record carrier

`KernelDemandDraft` retains the fields named by the final paragraph of Section
6.1: operation convention and multiset, per-action demand, boundary payload and
event partition, raw storage/simultaneity, primitive depth, mode obligations,
units, provenance, and proof roles.

`audit_kernel_demand_draft` checks internal reconciliation and produces a
draft-domain fingerprint. It does not certify normative completeness and always
returns:

```text
SpecMissingFormalDefinition {
    issue_id: "RITL-OPEN-CH6-DEMAND-RECORD",
    manuscript_revision: "1.8"
}
```

The missing specification is recorded in `OPEN_SPEC_ISSUE.md`.

## Scope

This milestone intentionally contains no physical capacity, allocation
rounding, machine service rate, achieved overlap, cache-hit measurement,
deadline, timed schedule, or latency prediction. The next implementation step
may begin Chapter 5 binding only against the supported coordinates, while the
full-record interface remains provisional until a later manuscript revision.
