# Milestone 2B — timed liveness, reservation, and allocation

This milestone implements the remainder of Chapter 2.1 from *A Resource
Theory of Inference*, revision 1.8. It is a downstream resource layer. It does
not alter Semantic IR, Execution IR, Core slots, or Core certificate identity.

## Separate objects

The public API deliberately keeps four objects distinct:

1. `TimedLogicalProfile` evaluates exact logical liveness at atomic action
   completion cuts. Reads remain recoverable through completion and outputs
   are born at completion.
2. `ReservationProfile` applies a prompt-release buffer policy. Completion-time
   and launch-time reservation are named policies; an explicit per-value policy
   is also checked by the library. Workspaces are separate action intervals and
   never enter logical live sets.
3. `FixedAddressAllocation` assigns one immutable contiguous address interval
   to every nonempty residence interval. Temporally overlapping objects must be
   address-disjoint. The reserved peak is a lower bound on arena capacity.
4. `InPlaceReuseCertificate` is a conditional exception, accepted only after
   the last-use, size/layout, alias-correctness, and non-interference premises
   have all been checked.

All intervals are half-open. At a common event time, release is therefore
effective before reservation. Retained outputs have no finite release event.

## Mathematical status

Timed logical and finite-event reservation profiles are exact for the declared
schedule, footprint, policy, and workspace model. The deterministic aligned
first-fit allocator is normally a constructed upper bound. It is reported as
exact only in the theorem-covered case of equal positive value footprints,
unit alignment, no workspace intervals, and equality with the reserved-peak
lower bound. Unequal sizes or alignment can create fragmentation, so equality
is never inferred merely from a successful allocation.

Completion-time output reservation is an idealized policy. It is physically
valid only if the first write occurs at completion or producer-local storage is
modeled separately. Launch-time reservation is the conservative built-in
alternative for an output written during execution.

## Canonical checks

`examples/projected_residual_core_0_1.ritl` reproduces the timed logical peaks:

- early projection: 16 MiB;
- projection delayed within its slack: 12 MiB;
- both schedules have makespan 12 abstract time units.

`examples/reservation_chain.ritl` isolates the strict policy difference:

- completion-time logical and reserved peak: 8 B;
- launch-time reserved peak: 14 B;
- launch-time plus a 3 B workspace on action `B`: 17 B.

Example commands:

```text
ritl reservation-profile examples/reservation_chain.ritl --plan chain_values --starts "A=0,B=1" --durations "A=1,B=1" --policy completion
ritl reservation-profile examples/reservation_chain.ritl --plan chain_values --starts "A=0,B=1" --durations "A=1,B=1" --policy launch --workspace "B=3 B"
ritl arena-allocate examples/reservation_chain.ritl --plan chain_values --starts "A=0,B=1" --durations "A=1,B=1" --policy launch --alignment "mu=2,mv=8"
```

The certified CLI paths first require a compatible proved Core correctness
certificate. Starts and durations are nonnegative/positive abstract units,
respectively, and the schedule is checked against execution precedence.

## Explicit exclusions

This milestone does not model hierarchy, stores, replicas, transfers, traffic,
bandwidth, cache behavior, machine capacity, allocation quanta, or latency.
Those concepts begin at later roadmap boundaries, starting with Milestone 2C.
