//! The planner owns a synthetic arena. No true state, transition, predicted
//! completion from a prior step, or real arena id enters its decision.
use crate::{
    choose_completion, legal_actions, state_fingerprint, FiniteServingArena, LaboratoryAConfig,
    RequestPhase, ServingAction, ServingError, ServingState,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Forecast {
    model: FiniteServingArena,
    state: ServingState,
    produced: [u32; 3],
}

impl Forecast {
    // The caller supplies public service parameters and *estimated* lengths.
    pub(super) fn new(inputs: LaboratoryAConfig) -> Result<Self, ServingError> {
        let model = inputs.build()?;
        Ok(Self {
            state: model.initial().clone(),
            model,
            produced: [0; 3],
        })
    }

    pub(super) fn choose(&self, actions: &[ServingAction]) -> Result<ServingAction, ServingError> {
        if legal_actions(&self.model, &self.state)? != actions {
            return Err(ServingError::StateNotCanonical);
        }
        choose_completion(&self.model, &self.state, actions)
    }

    // Only the committed action and observed end signals cross this boundary.
    // A candidate finishing in the model never frees a real KV slot.
    pub(super) fn observe(&mut self, action: &ServingAction, finished: [bool; 3]) {
        match action {
            ServingAction::Prefill(id) => {
                let i = id.0 as usize;
                self.state.phases[i] = RequestPhase::Decode {
                    remaining: self.model.requests[i].decode_tokens,
                };
            }
            ServingAction::Decode(batch) => {
                for id in batch {
                    let i = id.0 as usize;
                    self.produced[i] += 1;
                    self.state.phases[i] = if finished[i] {
                        RequestPhase::Complete
                    } else {
                        let estimated = self.model.requests[i].decode_tokens;
                        RequestPhase::Decode {
                            remaining: estimated.saturating_sub(self.produced[i]).max(1),
                        }
                    };
                }
            }
        }
        self.state.id = state_fingerprint(&self.state);
    }
}

#[cfg(test)]
mod tests;
