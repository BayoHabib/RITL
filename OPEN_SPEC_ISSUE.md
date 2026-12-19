# Open specification issues

## RITL-OPEN-CH6-DEMAND-RECORD

Status: `Closed by revision 1.9`  
Opened against: *A Resource Theory of Inference*, revision 1.8, Chapter 6  
Closing source: revision 1.9, Definitions 6.2-6.5 and Section 6.9

The Chapter 6 contract promises a typed, provenance-complete machine-open
kernel demand record. The final paragraph of Section 6.1 says that Section 6.2
will define this object and its accounting contract. In revision 1.8, however,
Section 6.2 contains only Exercises 6.1 and 6.2; no formal definition follows.

The revision does normatively establish these distinct candidate-relative
coordinates:

```text
persistent parameter count P
typed operation multiset/work F
primitive-operation dependency depth D
raw working storage Braw
abstract-boundary payload QB
abstract-boundary event count NB
```

It also states that a future record must retain per-action demand, event
partitions, simultaneity, precedence, mode obligations, units, provenance, and
proof role. It does not specify their final tuple, identities, well-formedness
rules, composition laws, or certificate format.

Consequently, `ritl-kernel-demand::KernelDemandDraft` is an explicitly
provisional carrier. Its structural audit cannot produce a normative complete
demand-record certificate and always reports
`SpecMissingFormalDefinition { manuscript_revision: "1.8" }`.

Revision 1.9 supplies the promised accounting contract, extraction map,
machine-open tuple, field-certificate roles, finite well-posedness conditions,
and candidate-wise handoff audit. The issue is therefore closed.

The revision 1.8 `KernelDemandDraft` was reviewed and deliberately not silently
promoted. Revision 1.9 uses the separate `KernelDemandExtraction` and
`MachineOpenKernelDemandRecord` types, with a new identity domain and audit.
