# Milestone 6B - formal machine-open kernel demand record

This milestone implements the formal demand-record boundary added by Chapter 6
of *A Resource Theory of Inference*, revision 1.9.

## Normative extraction boundary

The public API keeps the four inputs of Definition 6.5 separate:

```text
semantic kernel K
certified fixed-shape candidate pi
directed abstract boundary object Bdry
kernel accounting contract Acct
```

`KernelDemandExtraction` pairs those identities with
`MachineOpenKernelDemandRecord` and `KernelDemandCertificate`. The record
contains no configured machine supply.

## Record content

The Equation 6.9 carrier retains:

- the finite augmented action set and precedence relation;
- the materialization and abstract store-boundary signatures;
- typed symbolic demand for every augmented action;
- each individual unrounded raw allocation;
- reservation and simultaneity witnesses;
- logical payload and declared event families at every directed boundary;
- required modes, numerical contract, and provenance.

The accounting contract fixes the primitive alphabet, logical carried element
widths, units, and convention. Boundary payload is reconstructed from element
multiplicity and explicit padding. Event count is the number of declared
logical groups; it does not claim physical contiguity, packets, transactions,
or commands.

## Certificate audit

`audit_kernel_demand_record` validates:

- nonzero and distinct input identities;
- a finite acyclic augmented action graph;
- exactly one typed demand for every action and only declared coordinates;
- explicit reserve/release lifetimes for every raw allocation;
- reservation witnesses naming existing allocation objects;
- event boundaries, logical tensor widths, multiplicities, payload, and count;
- required mode evidence;
- one field certificate for every work, raw-byte, payload-byte, and event-count
  coordinate.

Each quantitative certificate declares a unit, hypotheses, derivation or
witness, evidence provenance, and one Definition 6.5 status: exact identity,
proved lower bound, constructive upper witness, or open obligation. `Interval`
is intentionally rejected at this field boundary.

## Exercise 6.3 conformance

`affine_kernel_record(n, omega)` constructs the candidate

```text
y_i = alpha*x_i + z_i
```

with distinct multiply/add actions, serialized workspace reuse, four
simultaneous one-word allocations, one parameter event, three data events, and
field-complete exact certificates. The CLI command is:

```text
ritl affine-record --n 8 --scalar-bytes 2
```

It reports `2n+2` augmented actions, `n` multiplies, `n` additions, `4*omega`
raw allocated bytes, `omega` parameter-boundary bytes, and `3n*omega`
data-boundary bytes.

## Compatibility and scope

`KernelDemandDraft` remains the historical revision 1.8 carrier and continues
to report `SpecMissingFormalDefinition { manuscript_revision: "1.8" }`. It is
not an alias or conversion path to the revision 1.9 record.

The formal record contains no physical capacity, allocation quantum, route,
service rate, startup law, achieved overlap, deadline, timed schedule, or
latency prediction. Those remain Chapter 5 binding responsibilities.
