# Milestone 3C - universal execution-time bounds

This milestone implements the deterministic finite certificates of Section
3.2 of *A Resource Theory of Inference*, revision 1.8. The new `ritl-bounds`
crate produces impossibility certificates and constructed theorem bounds. It
does not predict scheduler latency or percentile distributions.

## Renewable resources

`ResourceAction` records a fixed-duration action and a nonnegative
instantaneous demand vector. The implementation first computes the exact
mandatory volume

```text
V = sum_a w(a) d_a.
```

For an independent capacity box it returns

```text
max(L_crit, max_r V_r/c_r).
```

For a coupled region, callers provide certified nonnegative support directions
and support values. Each direction yields `theta.V / h_K(theta)`; their maximum
and the critical span remain a universal lower bound. A zero-support direction
with positive mandatory volume is reported as infeasible. A finite direction
list equals the full supremum only when those directions characterize the
capacity region.

Tensor residence is not encoded as renewable action demand.
`storage_residence_lower_bound` separately implements the proven residence
volume divided by store capacity.

## Work, span, and compatible service

`work_span_bounds` reuses the exact Chapter 1 critical path and computes:

```text
T_p* >= max(L, W/p)
C_list <= (W-L)/p + L
P_avg = W/L.
```

The first result is `LowerBound<Time>`; the Brent-Graham theorem is an
`UpperBound<Time>` for work-conserving list schedules. It is not relabeled
exact unless a separate schedule closes the gap.

`joint_service_frontier` evaluates every implementation plan's complete
normalized vector before minimizing its maximum. It also exposes the weaker
componentwise relaxation for audit, making the book's `(10,2)` versus `(4,8)`
example return 8 rather than the incompatible value 4.

## Roofline, messages, and topology

`roofline_service_envelope` returns

```text
T >= max(F/Pi, Q/beta)
R <= min(Pi, beta F/Q)
I* = Pi/beta.
```

The result type and CLI both call the first quantity a lower bound, not a
predicted latency. No branch is claimed attainable.

`affine_message_service_lower_bound` keeps message payloads, occupied startup,
payload rate, and lane count distinct. It simultaneously enforces total lane
volume divided by lane count and the longest indivisible message. A
propagation-only delay is outside this API and belongs on dependency paths.

`cut_bandwidth_lower_bound` consumes a mandatory cut payload established by a
separate topology theorem. `DuplexServiceModel` has two noninterchangeable
variants:

- independent full-duplex directions: maximum of directional service times;
- shared half-duplex service: sum payload first, then divide by aggregate rate.

Finally, `no_reuse_throughput_upper_bound` implements deterministic completion
throughput under the explicit no-cross-request-reuse premise. Deadline
assessment is one-sided: a lower bound above the deadline rejects the design;
a lower bound below it leaves feasibility undecided.

## CLI examples

The reproducible command set is in `examples/time_bounds_commands.txt`. The
most important contrast is:

```text
ritl resource-time-bound --span 0 --volumes 6,8 --capacities 1,1
# lower bound 8

ritl resource-time-bound --span 0 --volumes 6,8 --shared-support 1
# lower bound 14
```

The same 8-versus-14 distinction is executable through `duplex-bound` for
independent full-duplex and shared half-duplex service.
