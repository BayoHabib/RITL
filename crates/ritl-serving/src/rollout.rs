//! Exact costs of two deterministic continuations in laboratory A.
//! Only the lookahead tails are compressed. Actual transitions, the candidate
//! action set and the tie break still use the ordinary, audited state machine.
use super::{FiniteServingArena, RequestPhase, ServingError, ServingState};
use ServingError::ArithmeticOverflow;

fn add_completion(total: &mut u128, weight: u64, finish: u64) -> Result<(), ServingError> {
    *total = total
        .checked_add(u128::from(weight) * u128::from(finish))
        .ok_or(ArithmeticOverflow)?;
    Ok(())
}

// FCFS keeps decoding until no resident remains. With two slots there is
// exactly one paired prefix and at most one singleton suffix. Only A can wait.
pub(super) fn fcfs_cost(
    arena: &FiniteServingArena,
    state: &ServingState,
) -> Result<u128, ServingError> {
    let mut ready = state.phases.iter().filter_map(|phase| match phase {
        RequestPhase::Decode { remaining } => Some(*remaining),
        _ => None,
    });
    let paired = match (ready.next(), ready.next()) {
        (Some(x), Some(y)) => x.min(y),
        _ => 0,
    };
    if ready.next().is_some() {
        return Err(ServingError::ArenaNotCanonical);
    }
    let prefix = u64::from(paired)
        .checked_mul(arena.paired_decode_ticks)
        .ok_or(ArithmeticOverflow)?;
    let mut total = 0;
    let mut last = 0;
    let mut waiting = None;
    for (&phase, spec) in state.phases.iter().zip(&arena.requests) {
        match phase {
            RequestPhase::Decode { remaining } => {
                let finish = u64::from(remaining - paired)
                    .checked_mul(arena.single_decode_ticks)
                    .and_then(|d| d.checked_add(prefix))
                    .ok_or(ArithmeticOverflow)?;
                add_completion(&mut total, spec.weight, finish)?;
                last = last.max(finish);
            }
            RequestPhase::AwaitingPrefill => {
                if waiting.replace(spec).is_some() {
                    return Err(ServingError::ArenaNotCanonical);
                }
            }
            RequestPhase::Complete => {}
        }
    }
    if let Some(spec) = waiting {
        let finish = u64::from(spec.decode_tokens)
            .checked_mul(arena.single_decode_ticks)
            .and_then(|d| d.checked_add(spec.prefill_ticks))
            .and_then(|d| d.checked_add(last))
            .ok_or(ArithmeticOverflow)?;
        add_completion(&mut total, spec.weight, finish)?;
    }
    Ok(total)
}

// Among legal singleton actions choose the smallest remaining time / weight.
// Its ratio strictly decreases until completion and no new job becomes eligible
// before then. Thus we may charge the whole job in one step. A full cache
// prevents choosing A until a resident actually completes.
pub(super) fn singleton_cost(
    arena: &FiniteServingArena,
    state: &ServingState,
) -> Result<u128, ServingError> {
    let mut phases: [RequestPhase; 3] = state
        .phases
        .as_slice()
        .try_into()
        .map_err(|_| ServingError::ArenaNotCanonical)?;
    let mut elapsed = 0_u64;
    let mut total = 0;
    while phases.iter().any(|phase| *phase != RequestPhase::Complete) {
        let full = phases
            .iter()
            .filter(|p| matches!(p, RequestPhase::Decode { .. }))
            .count()
            >= arena.kv_capacity_slots as usize;
        let mut best: Option<(usize, u64, u64)> = None;
        for (i, (&phase, spec)) in phases.iter().zip(&arena.requests).enumerate() {
            let (tokens, setup) = match phase {
                RequestPhase::AwaitingPrefill if !full => (spec.decode_tokens, spec.prefill_ticks),
                RequestPhase::Decode { remaining } => (remaining, 0),
                _ => continue,
            };
            let time = u64::from(tokens)
                .checked_mul(arena.single_decode_ticks)
                .and_then(|t| t.checked_add(setup))
                .ok_or(ArithmeticOverflow)?;
            // Iteration is in request-ID order. Equality keeps the lower ID.
            if best.is_none_or(|(_, t, w)| {
                u128::from(time) * u128::from(w) < u128::from(t) * u128::from(spec.weight)
            }) {
                best = Some((i, time, spec.weight));
            }
        }
        let (i, time, weight) = best.ok_or(ServingError::Deadlock)?;
        elapsed = elapsed.checked_add(time).ok_or(ArithmeticOverflow)?;
        add_completion(&mut total, weight, elapsed)?;
        phases[i] = RequestPhase::Complete;
    }
    Ok(total)
}

#[cfg(test)]
mod tests;
