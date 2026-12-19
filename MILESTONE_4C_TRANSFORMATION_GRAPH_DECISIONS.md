# Milestone 4C - transformation graph and deterministic decisions

This milestone implements Definitions 4.3, 4.17, 4.19-4.20, Theorems 4.4 and
4.18, and Proposition 4.21 of *A Resource Theory of Inference*, revision 1.8.
It completes the deterministic Chapter 4 protocol without inventing the later
stochastic or machine-binding theory.

## Directed discrepancy and composition

`finite_directed_observational_discrepancy` evaluates Definition 4.3 exactly
over a declared finite domain and complete finite observable sets. For each
input it computes the nearest reference output for every transformed output,
then takes both suprema. Reversing the executions is a different calculation;
zero in one direction is not treated as equivalence.

`compose_transformation_error` implements Theorem 4.4. It requires every stage
to be safe, a continuous execution chain over one domain, a nonzero relative
certificate per edge, and a certified pseudometric triangle inequality. Its
result is an `UpperBound<Rational>` equal to the initial refinement bound plus
the relative bounds. It is never labeled an exact accumulated error.

## Certified transformation graph

`ComparabilityDeclarations` fixes the semantic graph, parameter valuation,
input domain, numerical contract and budget, hardware model, boundary
placements, workload, and accounting conventions. Every graph node must cite
that same fingerprint.

A node contains:

- one admissible complete implementation record;
- one feasible fully specified plan;
- separate admissibility and feasibility artifacts;
- a resource axis schema with explicit units;
- one exact jointly attained vector and its derivation artifact.

An edge connects distinct existing nodes and carries a transformation
certificate plus semantic and resource proof ledgers. The content-addressed
graph identity commits to declarations, records, plans, axes, values, evidence,
and edges.

## Pareto reasoning

For smaller-is-better exact coordinates, one node dominates another only when
every coordinate is no larger and at least one is strictly smaller. Safe
pruning additionally requires a certificate that the selected scalar objective
is coordinatewise nondecreasing.

Intervals use the sufficient condition from Equation 4.1.22: every candidate
upper endpoint must be no larger than the corresponding target lower endpoint,
with one strict inequality. Comparing lower bounds alone returns
`NotCertified`.

Exercise 4.10 is reproduced exactly. For

```text
A=(11,24,9,2) B=(14,0,8,0) C=(8,12,11,4)
D=(12,24,10,3) E=(8,0,15,0)
```

`D` is dominated by `A`; the frontier is `{A,B,C,E}`.

## Deterministic decision sandwich

The decision instance fixes the semantic/numerical contract, hardware/resource
model, candidate graph, hard feasibility constraints, scalar objective,
deadline, observation boundary, workload, units, and accounting conventions.

The lower endpoint must cover the whole declared feasible family. A finite
upper endpoint must cite an existing graph node, an exact plan derivation, and
proof that the hard constraints are satisfied. Absence of a constructed plan
is represented explicitly rather than as a fabricated finite number.

The deadline outcomes are:

```text
L > D         -> RejectDeclaredFamily
U <= D        -> CertifyConstructedPlan
L <= D < U    -> Undecided
```

Equality `L=U` separately marks optimum closure. `U/L` is reported only for a
positive finite lower endpoint. Exercise 4.12 is covered, including rejection
for `[15,15]`, certification for `[10,12]`, an undecided missing upper endpoint,
and invalidation of `[14,12]`.

## CLI

Reproducible commands are stored in
`examples/transformation_graph_decision_commands.txt`.

## Scope

The API does not interpret a lower bound below a deadline as feasibility. It
does not combine componentwise optima from different plans, use measurements
as proof, or claim percentile latency. Complete machine-specific dossiers
require the later demand-side Chapter 6 and supply-side Chapter 5 layers.
