//! Exact cost to go in laboratory A, evaluated at request completions.
//! See `SERVING_COMPLETION.md` for the exchange argument and endpoint proof.
use super::{FiniteServingArena, RequestPhase, ServingError, ServingState};

#[derive(Clone, Copy, Default)]
struct Job {
    tokens: u32,
    weight: u128,
}

#[derive(Clone, Copy)]
struct Times {
    single: u128,
    pair: u128,
    prefill: u128,
}

impl Times {
    fn alone(self, job: Job) -> u128 {
        u128::from(job.tokens) * self.single
    }

    // An optimal prefix can always drain either resident alone, or pair
    // until the shorter one completes. The continuation sees only the survivor.
    fn busy(self, x: Job, y: Job, waiting_weight: u128, tail: impl Fn(Job) -> u128) -> u128 {
        let weight = x.weight + y.weight + waiting_weight;
        let (short, long) = if x.tokens <= y.tokens { (x, y) } else { (y, x) };
        let survivor = Job {
            tokens: long.tokens - short.tokens,
            ..long
        };
        let drain_x = self.alone(x) * weight + tail(y);
        let drain_y = self.alone(y) * weight + tail(x);
        let paired = u128::from(short.tokens) * self.pair * weight + tail(survivor);
        drain_x.min(drain_y).min(paired)
    }

    fn ready(self, x: Job, y: Job) -> u128 {
        self.busy(x, y, 0, |last| self.alone(last) * last.weight)
    }

    // One free slot. A partial run of the resident before prefill commutes
    // with prefill, unless the resident completes (the drain case).
    fn free(self, pending: Job, resident: Job) -> u128 {
        let alone = (self.prefill + self.alone(pending)) * pending.weight;
        if resident.tokens == 0 {
            return alone;
        }
        let weight = pending.weight + resident.weight;
        let drain = self.alone(resident) * weight + alone;
        let admit = self.prefill * weight + self.ready(pending, resident);
        drain.min(admit)
    }
}

pub(super) fn cost(arena: &FiniteServingArena, state: &ServingState) -> Result<u128, ServingError> {
    // Guard the proof's domain, including the arithmetic bound. At most
    // 3 * u32::MAX tokens plus one setup, each taking <= u32::MAX ticks,
    // charged at <= 3 * u32::MAX weight, give a total below 2^100.
    if arena.requests.len() != 3
        || arena.kv_capacity_slots != 2
        || arena.max_decode_batch != 2
        || arena.single_decode_ticks > u64::from(u32::MAX)
        || arena.paired_decode_ticks > u64::from(u32::MAX)
        || arena
            .requests
            .iter()
            .any(|r| r.weight > u64::from(u32::MAX) || r.prefill_ticks > u64::from(u32::MAX))
    {
        return Err(ServingError::ArenaNotCanonical);
    }
    let mut times = Times {
        single: u128::from(arena.single_decode_ticks),
        pair: u128::from(arena.paired_decode_ticks),
        prefill: 0,
    };
    let mut ready = [Job::default(); 2];
    let mut count = 0;
    let mut waiting = None;
    for (phase, spec) in state.phases.iter().zip(&arena.requests) {
        let weight = u128::from(spec.weight);
        match *phase {
            RequestPhase::Complete => {}
            RequestPhase::Decode { remaining } if count < 2 => {
                ready[count] = Job {
                    tokens: remaining,
                    weight,
                };
                count += 1;
            }
            RequestPhase::AwaitingPrefill if waiting.is_none() => {
                waiting = Some(Job {
                    tokens: spec.decode_tokens,
                    weight,
                });
                times.prefill = u128::from(spec.prefill_ticks);
            }
            _ => return Err(ServingError::StateNotCanonical),
        }
    }
    let [x, y] = ready;
    Ok(match waiting {
        Some(a) if count == 2 => times.busy(x, y, a.weight, |last| times.free(a, last)),
        Some(a) => times.free(a, x),
        None if count == 2 => times.ready(x, y),
        None => times.alone(x) * x.weight,
    })
}

#[cfg(test)]
mod tests;
