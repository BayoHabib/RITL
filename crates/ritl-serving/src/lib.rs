#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};

mod completion;
mod forecast;
mod rollout;

pub const SERVING_ARENA_SCHEMA: &str = "ritl.serving.finite-arena/1";
pub const SERVING_STATE_SCHEMA: &str = "ritl.serving.state/1";
pub const SERVING_TRANSITION_SCHEMA: &str = "ritl.serving.transition/1";
pub const SERVING_POLICY_RUN_SCHEMA: &str = "ritl.serving.policy-run/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RequestId(pub u32);

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "r{}", self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestSpec {
    id: RequestId,
    name: String,
    weight: u64,
    prefill_ticks: u64,
    decode_tokens: u32,
    starts_prefilled: bool,
}

impl RequestSpec {
    #[must_use]
    pub const fn id(&self) -> RequestId {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn weight(&self) -> u64 {
        self.weight
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RequestPhase {
    AwaitingPrefill,
    Decode { remaining: u32 },
    Complete,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ServingAction {
    Prefill(RequestId),
    Decode(Vec<RequestId>),
}

impl fmt::Display for ServingAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prefill(request) => write!(f, "prefill({request})"),
            Self::Decode(requests) => {
                write!(f, "decode(")?;
                for (index, request) in requests.iter().enumerate() {
                    if index != 0 {
                        write!(f, "+")?;
                    }
                    write!(f, "{request}")?;
                }
                write!(f, ")")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ServingState {
    schema: &'static str,
    id: Digest,
    arena: Digest,
    phases: Vec<RequestPhase>,
}

impl ServingState {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn phases(&self) -> &[RequestPhase] {
        &self.phases
    }

    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.phases
            .iter()
            .all(|phase| *phase == RequestPhase::Complete)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteServingArena {
    schema: &'static str,
    id: Digest,
    label: String,
    tick_unit: String,
    ticks_per_time_unit: u64,
    kv_capacity_slots: u32,
    max_decode_batch: usize,
    single_decode_ticks: u64,
    paired_decode_ticks: u64,
    requests: Vec<RequestSpec>,
    fcfs_priority: Vec<RequestId>,
    initial: ServingState,
    claim_scope: &'static str,
}

impl FiniteServingArena {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn initial(&self) -> &ServingState {
        &self.initial
    }

    #[must_use]
    pub fn requests(&self) -> &[RequestSpec] {
        &self.requests
    }

    #[must_use]
    pub const fn kv_capacity_slots(&self) -> u32 {
        self.kv_capacity_slots
    }

    #[must_use]
    pub const fn ticks_per_time_unit(&self) -> u64 {
        self.ticks_per_time_unit
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServingTransition {
    schema: &'static str,
    id: Digest,
    source: Digest,
    action: ServingAction,
    target: ServingState,
    elapsed_ticks: u64,
    objective_increment: u128,
    kv_before: u32,
    kv_after: u32,
    newly_legal: Vec<ServingAction>,
}

impl ServingTransition {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn action(&self) -> &ServingAction {
        &self.action
    }

    #[must_use]
    pub const fn target(&self) -> &ServingState {
        &self.target
    }

    #[must_use]
    pub const fn elapsed_ticks(&self) -> u64 {
        self.elapsed_ticks
    }

    #[must_use]
    pub const fn objective_increment(&self) -> u128 {
        self.objective_increment
    }

    #[must_use]
    pub const fn kv_before(&self) -> u32 {
        self.kv_before
    }

    #[must_use]
    pub const fn kv_after(&self) -> u32 {
        self.kv_after
    }

    #[must_use]
    pub fn newly_legal(&self) -> &[ServingAction] {
        &self.newly_legal
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServingPolicy {
    Fcfs,
    GradientPressure,
    FcfsOneStepRollout,
    /// Scores every legal action against both FCFS and weighted singleton service.
    DualRollout,
    BellmanOptimal,
    /// Exact completion-order solver for the fixed three-request laboratory.
    CompletionOptimal,
    /// Re-plan on estimated total lengths, observing only actual completion signals.
    EstimatedCompletion {
        estimates: [u32; 3],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServingOptimalityClaim {
    None,
    NoWorseThanFcfsBaseline,
    ExactFiniteArena,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServingPolicyRun {
    schema: &'static str,
    id: Digest,
    label: String,
    arena: Digest,
    policy: ServingPolicy,
    transitions: Vec<ServingTransition>,
    completion_ticks: Vec<(RequestId, u64)>,
    elapsed_ticks: u64,
    weighted_completion_ticks: u128,
    optimality_claim: ServingOptimalityClaim,
    claim_scope: &'static str,
}

impl ServingPolicyRun {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn policy(&self) -> ServingPolicy {
        self.policy
    }

    #[must_use]
    pub fn transitions(&self) -> &[ServingTransition] {
        &self.transitions
    }

    #[must_use]
    pub fn completion_ticks(&self) -> &[(RequestId, u64)] {
        &self.completion_ticks
    }

    #[must_use]
    pub const fn elapsed_ticks(&self) -> u64 {
        self.elapsed_ticks
    }

    #[must_use]
    pub const fn weighted_completion_ticks(&self) -> u128 {
        self.weighted_completion_ticks
    }

    #[must_use]
    pub const fn optimality_claim(&self) -> ServingOptimalityClaim {
        self.optimality_claim
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServingError {
    InvalidLaboratoryParameter(&'static str),
    ArenaNotCanonical,
    StateNotCanonical,
    UnknownRequest(RequestId),
    IllegalAction(ServingAction),
    ArithmeticOverflow,
    Deadlock,
    RunNotCanonical,
}

impl fmt::Display for ServingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLaboratoryParameter(message) => f.write_str(message),
            Self::ArenaNotCanonical => write!(f, "finite serving arena is not canonical"),
            Self::StateNotCanonical => write!(f, "finite serving state is not canonical"),
            Self::UnknownRequest(request) => write!(f, "unknown serving request `{request}`"),
            Self::IllegalAction(action) => write!(f, "illegal serving action `{action}`"),
            Self::ArithmeticOverflow => write!(f, "finite serving arithmetic overflow"),
            Self::Deadlock => write!(f, "finite serving arena reached a nonterminal deadlock"),
            Self::RunNotCanonical => write!(f, "finite serving policy run is not canonical"),
        }
    }
}

impl std::error::Error for ServingError {}

/// Parameters for the fixed three-request laboratory, always in A, B, C order.
/// A waits for prefill. B and C occupy both slots. One singleton token costs 20 ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaboratoryAConfig {
    pub weights: [u32; 3],
    pub decode_tokens: [u32; 3],
    pub prefill_ticks: u32,
    pub paired_decode_ticks: u32,
}

impl Default for LaboratoryAConfig {
    fn default() -> Self {
        Self {
            weights: [2, 1, 1],
            decode_tokens: [1, 1, 2],
            prefill_ticks: 3,
            paired_decode_ticks: 36,
        }
    }
}

impl LaboratoryAConfig {
    /// Build a validated instance. The token limit bounds the depth of the
    /// recursive exact oracle to at most 97 transitions in this laboratory.
    ///
    /// # Errors
    ///
    /// Returns an error for zero costs, zero weights or lengths outside 1..=32.
    pub fn build(self) -> Result<FiniteServingArena, ServingError> {
        if self.weights.contains(&0) {
            return Err(ServingError::InvalidLaboratoryParameter(
                "weights must be positive",
            ));
        }
        if self.decode_tokens.iter().any(|n| !(1..=32).contains(n)) {
            return Err(ServingError::InvalidLaboratoryParameter(
                "each laboratory token count must be in 1..=32",
            ));
        }
        if self.prefill_ticks == 0 || self.paired_decode_ticks == 0 {
            return Err(ServingError::InvalidLaboratoryParameter(
                "service durations must be positive",
            ));
        }
        Ok(build_laboratory(self))
    }
}

/// Defines the exact finite resource-unlocking laboratory from Chapter 9.
/// One time unit contains twenty ticks, so all durations are integral.
#[must_use]
pub fn define_resource_unlocking_laboratory() -> FiniteServingArena {
    build_laboratory(LaboratoryAConfig::default())
}

fn build_laboratory(config: LaboratoryAConfig) -> FiniteServingArena {
    let requests = ["A", "B", "C"]
        .into_iter()
        .zip(0_u32..)
        .map(|(name, id)| {
            let i = id as usize;
            RequestSpec {
                id: RequestId(id),
                name: name.to_owned(),
                weight: u64::from(config.weights[i]),
                prefill_ticks: if i == 0 {
                    u64::from(config.prefill_ticks)
                } else {
                    0
                },
                decode_tokens: config.decode_tokens[i],
                starts_prefilled: i != 0,
            }
        })
        .collect::<Vec<_>>();
    let phases = requests
        .iter()
        .map(|request| {
            if request.starts_prefilled {
                RequestPhase::Decode {
                    remaining: request.decode_tokens,
                }
            } else {
                RequestPhase::AwaitingPrefill
            }
        })
        .collect::<Vec<_>>();
    let mut arena = FiniteServingArena {
        schema: SERVING_ARENA_SCHEMA,
        id: Digest::ZERO,
        label: if config == LaboratoryAConfig::default() {
            "Chapter 9 resource-unlocking laboratory A".to_owned()
        } else {
            "Parameterized resource-unlocking laboratory A".to_owned()
        },
        tick_unit: "one-twentieth-time-unit".to_owned(),
        ticks_per_time_unit: 20,
        kv_capacity_slots: 2,
        max_decode_batch: 2,
        single_decode_ticks: 20,
        paired_decode_ticks: u64::from(config.paired_decode_ticks),
        requests,
        fcfs_priority: vec![RequestId(2), RequestId(1), RequestId(0)],
        initial: ServingState {
            schema: SERVING_STATE_SCHEMA,
            id: Digest::ZERO,
            arena: Digest::ZERO,
            phases,
        },
        claim_scope: "exact-declared-finite-laboratory; not-calibrated-machine-time",
    };
    arena.id = arena_fingerprint(&arena);
    arena.initial.arena = arena.id;
    arena.initial.id = state_fingerprint(&arena.initial);
    arena
}

/// Audits the canonical finite laboratory record.
///
/// # Errors
///
/// Returns an error if any declared field or content address differs.
pub fn audit_serving_arena(arena: &FiniteServingArena) -> Result<(), ServingError> {
    if arena.schema != SERVING_ARENA_SCHEMA
        || arena.id != arena_fingerprint(arena)
        || arena.initial.schema != SERVING_STATE_SCHEMA
        || arena.initial.arena != arena.id
        || arena.initial.id != state_fingerprint(&arena.initial)
        || arena.requests.is_empty()
        || arena.ticks_per_time_unit == 0
        || arena.kv_capacity_slots == 0
        || arena.max_decode_batch != 2
        || arena.single_decode_ticks == 0
        || arena.paired_decode_ticks == 0
    {
        return Err(ServingError::ArenaNotCanonical);
    }
    Ok(())
}

#[must_use]
pub fn kv_occupancy(_arena: &FiniteServingArena, state: &ServingState) -> u32 {
    u32::try_from(
        state
            .phases
            .iter()
            .filter(|phase| matches!(phase, RequestPhase::Decode { .. }))
            .count(),
    )
    .unwrap_or(u32::MAX)
}

/// Enumerates every legal prefill and decode action in canonical order.
///
/// # Errors
///
/// Returns an error when the arena or state is stale.
pub fn legal_actions(
    arena: &FiniteServingArena,
    state: &ServingState,
) -> Result<Vec<ServingAction>, ServingError> {
    audit_serving_arena(arena)?;
    validate_state(arena, state)?;
    let occupancy = kv_occupancy(arena, state);
    let mut actions = Vec::new();
    if occupancy < arena.kv_capacity_slots {
        for (index, phase) in state.phases.iter().enumerate() {
            if *phase == RequestPhase::AwaitingPrefill {
                actions.push(ServingAction::Prefill(arena.requests[index].id));
            }
        }
    }
    let ready = state
        .phases
        .iter()
        .enumerate()
        .filter_map(|(index, phase)| {
            matches!(phase, RequestPhase::Decode { remaining } if *remaining > 0)
                .then_some(arena.requests[index].id)
        })
        .collect::<Vec<_>>();
    for request in &ready {
        actions.push(ServingAction::Decode(vec![*request]));
    }
    if arena.max_decode_batch >= 2 {
        for left in 0..ready.len() {
            for right in (left + 1)..ready.len() {
                actions.push(ServingAction::Decode(vec![ready[left], ready[right]]));
            }
        }
    }
    actions.sort();
    Ok(actions)
}

/// Applies one legal action and records its exact finite resource effect.
///
/// # Errors
///
/// Returns an error for a stale state, unknown request, illegal action, or
/// arithmetic overflow.
pub fn apply_serving_action(
    arena: &FiniteServingArena,
    state: &ServingState,
    action: &ServingAction,
) -> Result<ServingTransition, ServingError> {
    let source_actions = legal_actions(arena, state)?;
    if !source_actions.contains(action) {
        return Err(ServingError::IllegalAction(action.clone()));
    }
    let mut target = state.clone();
    let elapsed_ticks = match action {
        ServingAction::Prefill(request) => {
            let index = request_index(arena, *request)?;
            target.phases[index] = RequestPhase::Decode {
                remaining: arena.requests[index].decode_tokens,
            };
            arena.requests[index].prefill_ticks
        }
        ServingAction::Decode(requests) => {
            for request in requests {
                let index = request_index(arena, *request)?;
                let RequestPhase::Decode { remaining } = target.phases[index] else {
                    return Err(ServingError::IllegalAction(action.clone()));
                };
                target.phases[index] = if remaining == 1 {
                    RequestPhase::Complete
                } else {
                    RequestPhase::Decode {
                        remaining: remaining - 1,
                    }
                };
            }
            if requests.len() == 1 {
                arena.single_decode_ticks
            } else {
                arena.paired_decode_ticks
            }
        }
    };
    let unfinished_weight = state
        .phases
        .iter()
        .zip(&arena.requests)
        .filter(|(phase, _)| **phase != RequestPhase::Complete)
        .try_fold(0_u128, |sum, (_, request)| {
            sum.checked_add(u128::from(request.weight))
                .ok_or(ServingError::ArithmeticOverflow)
        })?;
    let objective_increment = unfinished_weight
        .checked_mul(u128::from(elapsed_ticks))
        .ok_or(ServingError::ArithmeticOverflow)?;
    target.id = state_fingerprint(&target);
    let target_actions = legal_actions(arena, &target)?;
    let source_set = source_actions.into_iter().collect::<BTreeSet<_>>();
    let newly_legal = target_actions
        .into_iter()
        .filter(|candidate| !source_set.contains(candidate))
        .collect::<Vec<_>>();
    let mut transition = ServingTransition {
        schema: SERVING_TRANSITION_SCHEMA,
        id: Digest::ZERO,
        source: state.id,
        action: action.clone(),
        target,
        elapsed_ticks,
        objective_increment,
        kv_before: kv_occupancy(arena, state),
        kv_after: 0,
        newly_legal,
    };
    transition.kv_after = kv_occupancy(arena, &transition.target);
    transition.id = transition_fingerprint(&transition);
    Ok(transition)
}

// Construct the planner's inputs from an explicit allowlist. In particular,
// do not clone the simulator's arena or pass any of its content addresses.
fn forecast_inputs(
    arena: &FiniteServingArena,
    estimates: [u32; 3],
) -> Result<LaboratoryAConfig, ServingError> {
    let [a, b, c] = arena.requests.as_slice() else {
        return Err(ServingError::ArenaNotCanonical);
    };
    let narrow = |v| u32::try_from(v).map_err(|_| ServingError::ArenaNotCanonical);
    Ok(LaboratoryAConfig {
        weights: [narrow(a.weight)?, narrow(b.weight)?, narrow(c.weight)?],
        decode_tokens: estimates,
        prefill_ticks: narrow(a.prefill_ticks)?,
        paired_decode_ticks: narrow(arena.paired_decode_ticks)?,
    })
}

/// Executes one deterministic serving policy to completion.
///
/// # Errors
///
/// Returns an error for a stale arena, deadlock, invalid transition or
/// an estimated length outside 1..=32.
pub fn run_serving_policy(
    arena: &FiniteServingArena,
    policy: ServingPolicy,
) -> Result<ServingPolicyRun, ServingError> {
    audit_serving_arena(arena)?;
    let mut forecast = match policy {
        ServingPolicy::EstimatedCompletion { estimates } => {
            Some(forecast::Forecast::new(forecast_inputs(arena, estimates)?)?)
        }
        _ => None,
    };
    let mut state = arena.initial.clone();
    let mut transitions = Vec::new();
    let mut completion_ticks = Vec::new();
    let mut elapsed_ticks = 0_u64;
    let mut weighted_completion_ticks = 0_u128;
    let mut memo = BTreeMap::new();
    while !state.is_terminal() {
        let actions = legal_actions(arena, &state)?;
        if actions.is_empty() {
            return Err(ServingError::Deadlock);
        }
        let action = choose_action(
            arena,
            &state,
            policy,
            &actions,
            &mut memo,
            forecast.as_ref(),
        )?;
        let transition = apply_serving_action(arena, &state, &action)?;
        if let Some(planner) = &mut forecast {
            let finished =
                std::array::from_fn(|i| transition.target.phases[i] == RequestPhase::Complete);
            planner.observe(&action, finished);
        }
        elapsed_ticks = elapsed_ticks
            .checked_add(transition.elapsed_ticks)
            .ok_or(ServingError::ArithmeticOverflow)?;
        weighted_completion_ticks = weighted_completion_ticks
            .checked_add(transition.objective_increment)
            .ok_or(ServingError::ArithmeticOverflow)?;
        for (index, (before, after)) in state
            .phases
            .iter()
            .zip(&transition.target.phases)
            .enumerate()
        {
            if *before != RequestPhase::Complete && *after == RequestPhase::Complete {
                completion_ticks.push((arena.requests[index].id, elapsed_ticks));
            }
        }
        state = transition.target.clone();
        transitions.push(transition);
    }
    completion_ticks.sort_by_key(|(request, _)| *request);
    let direct_objective =
        completion_ticks
            .iter()
            .try_fold(0_u128, |sum, (request, completion)| {
                let weight = arena.requests[request_index(arena, *request)?].weight;
                sum.checked_add(u128::from(weight) * u128::from(*completion))
                    .ok_or(ServingError::ArithmeticOverflow)
            })?;
    if direct_objective != weighted_completion_ticks {
        return Err(ServingError::RunNotCanonical);
    }
    let optimality_claim = match policy {
        ServingPolicy::Fcfs
        | ServingPolicy::GradientPressure
        | ServingPolicy::EstimatedCompletion { .. } => ServingOptimalityClaim::None,
        ServingPolicy::FcfsOneStepRollout | ServingPolicy::DualRollout => {
            // Confirm the baseline bound for this instance before exposing the claim.
            if weighted_completion_ticks > rollout::fcfs_cost(arena, &arena.initial)? {
                return Err(ServingError::RunNotCanonical);
            }
            ServingOptimalityClaim::NoWorseThanFcfsBaseline
        }
        ServingPolicy::BellmanOptimal => ServingOptimalityClaim::ExactFiniteArena,
        ServingPolicy::CompletionOptimal => {
            if weighted_completion_ticks != completion::cost(arena, &arena.initial)? {
                return Err(ServingError::RunNotCanonical);
            }
            ServingOptimalityClaim::ExactFiniteArena
        }
    };
    let mut run = ServingPolicyRun {
        schema: SERVING_POLICY_RUN_SCHEMA,
        id: Digest::ZERO,
        label: format!("{} {policy:?}", arena.label),
        arena: arena.id,
        policy,
        transitions,
        completion_ticks,
        elapsed_ticks,
        weighted_completion_ticks,
        optimality_claim,
        claim_scope: "declared-finite-arena-only; no-machine-or-workload-generalization",
    };
    run.id = run_fingerprint(&run);
    Ok(run)
}

/// Reconstructs a finite policy run.
///
/// # Errors
///
/// Returns an error if the supplied run differs from deterministic replay.
pub fn audit_serving_policy_run(
    run: &ServingPolicyRun,
    arena: &FiniteServingArena,
) -> Result<(), ServingError> {
    let expected = run_serving_policy(arena, run.policy)?;
    if run.schema != SERVING_POLICY_RUN_SCHEMA || *run != expected {
        return Err(ServingError::RunNotCanonical);
    }
    Ok(())
}

#[must_use]
pub fn dump_serving_policy_run(run: &ServingPolicyRun, arena: &FiniteServingArena) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "SERVING POLICY RUN {}", run.label);
    let _ = writeln!(output, "schema: {}", run.schema);
    let _ = writeln!(output, "id: {}", run.id);
    let _ = writeln!(output, "arena: {}", run.arena);
    if let ServingPolicy::EstimatedCompletion { estimates } = run.policy {
        let _ = writeln!(output, "policy: EstimatedCompletion");
        let _ = writeln!(output, "estimated_tokens: {estimates:?}");
    } else {
        let _ = writeln!(output, "policy: {:?}", run.policy);
    }
    let _ = writeln!(output, "tick_unit: {}", arena.tick_unit);
    let _ = writeln!(output, "ticks_per_time_unit: {}", arena.ticks_per_time_unit);
    let _ = writeln!(output, "kv_capacity_slots: {}", arena.kv_capacity_slots);
    let _ = writeln!(output, "claim_scope: {}", run.claim_scope);
    for (index, transition) in run.transitions.iter().enumerate() {
        let _ = writeln!(
            output,
            "step {index}: action={},dt={},objective_increment={},kv={}→{},newly_legal={}",
            transition.action,
            transition.elapsed_ticks,
            transition.objective_increment,
            transition.kv_before,
            transition.kv_after,
            transition
                .newly_legal
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("|")
        );
    }
    for (request, completion) in &run.completion_ticks {
        let name = arena
            .requests
            .iter()
            .find(|spec| spec.id == *request)
            .map_or("<unknown>", RequestSpec::name);
        let _ = writeln!(
            output,
            "completion: request={request},name={name},ticks={completion}"
        );
    }
    let integer = run.weighted_completion_ticks / u128::from(arena.ticks_per_time_unit);
    let remainder = run.weighted_completion_ticks % u128::from(arena.ticks_per_time_unit);
    let _ = writeln!(output, "elapsed_ticks: {}", run.elapsed_ticks);
    let _ = writeln!(
        output,
        "weighted_completion_ticks: {}",
        run.weighted_completion_ticks
    );
    let _ = writeln!(
        output,
        "weighted_completion_time: {integer}+{remainder}/{}",
        arena.ticks_per_time_unit
    );
    let _ = writeln!(output, "optimality_claim: {:?}", run.optimality_claim);
    output
}

fn choose_action(
    arena: &FiniteServingArena,
    state: &ServingState,
    policy: ServingPolicy,
    actions: &[ServingAction],
    memo: &mut BTreeMap<ServingState, u128>,
    forecast: Option<&forecast::Forecast>,
) -> Result<ServingAction, ServingError> {
    match policy {
        ServingPolicy::EstimatedCompletion { .. } => forecast
            .ok_or(ServingError::StateNotCanonical)?
            .choose(actions),
        ServingPolicy::Fcfs => choose_fcfs(arena, actions),
        ServingPolicy::GradientPressure => choose_pressure(arena, state, actions),
        ServingPolicy::FcfsOneStepRollout => choose_min_by_continuation(
            arena,
            state,
            actions,
            |arena, successor, _| rollout::fcfs_cost(arena, successor),
            memo,
        ),
        ServingPolicy::DualRollout => choose_min_by_continuation(
            arena,
            state,
            actions,
            |arena, successor, _| {
                let fcfs = rollout::fcfs_cost(arena, successor)?;
                Ok(fcfs.min(rollout::singleton_cost(arena, successor)?))
            },
            memo,
        ),
        ServingPolicy::CompletionOptimal => choose_completion(arena, state, actions),
        ServingPolicy::BellmanOptimal => {
            choose_min_by_continuation(arena, state, actions, optimal_cost_to_go, memo)
        }
    }
}

fn choose_completion(
    arena: &FiniteServingArena,
    state: &ServingState,
    actions: &[ServingAction],
) -> Result<ServingAction, ServingError> {
    choose_min_by_continuation(
        arena,
        state,
        actions,
        |arena, successor, _| completion::cost(arena, successor),
        &mut BTreeMap::new(),
    )
}

fn choose_fcfs(
    arena: &FiniteServingArena,
    actions: &[ServingAction],
) -> Result<ServingAction, ServingError> {
    let ready = arena
        .fcfs_priority
        .iter()
        .filter(|request| {
            actions.iter().any(|action| {
                matches!(action, ServingAction::Decode(requests) if requests.len() == 1 && requests[0] == **request)
            })
        })
        .take(arena.max_decode_batch)
        .copied()
        .collect::<Vec<_>>();
    if !ready.is_empty() {
        let mut ready = ready;
        ready.sort_unstable();
        let action = ServingAction::Decode(ready);
        if actions.contains(&action) {
            return Ok(action);
        }
    }
    for request in &arena.fcfs_priority {
        let action = ServingAction::Prefill(*request);
        if actions.contains(&action) {
            return Ok(action);
        }
    }
    Err(ServingError::Deadlock)
}

fn choose_pressure(
    arena: &FiniteServingArena,
    state: &ServingState,
    actions: &[ServingAction],
) -> Result<ServingAction, ServingError> {
    let mut best: Option<(ServingAction, u128, u64)> = None;
    for action in actions {
        let ServingAction::Decode(requests) = action else {
            continue;
        };
        let numerator = requests.iter().try_fold(0_u128, |sum, request| {
            let phase = state.phases[request_index(arena, *request)?];
            let RequestPhase::Decode { remaining } = phase else {
                return Err(ServingError::IllegalAction(action.clone()));
            };
            sum.checked_add(u128::from(remaining))
                .ok_or(ServingError::ArithmeticOverflow)
        })?;
        let denominator = if requests.len() == 1 {
            arena.single_decode_ticks
        } else {
            arena.paired_decode_ticks
        };
        let replace = best
            .as_ref()
            .is_none_or(|(best_action, best_num, best_den)| {
                numerator * u128::from(*best_den) > *best_num * u128::from(denominator)
                    || (numerator * u128::from(*best_den) == *best_num * u128::from(denominator)
                        && action < best_action)
            });
        if replace {
            best = Some((action.clone(), numerator, denominator));
        }
    }
    if let Some((action, _, _)) = best {
        return Ok(action);
    }
    choose_fcfs(arena, actions)
}

fn choose_min_by_continuation<F>(
    arena: &FiniteServingArena,
    state: &ServingState,
    actions: &[ServingAction],
    continuation: F,
    memo: &mut BTreeMap<ServingState, u128>,
) -> Result<ServingAction, ServingError>
where
    F: Fn(
        &FiniteServingArena,
        &ServingState,
        &mut BTreeMap<ServingState, u128>,
    ) -> Result<u128, ServingError>,
{
    let mut best: Option<(u128, ServingAction)> = None;
    for action in actions {
        let transition = apply_serving_action(arena, state, action)?;
        let value = transition
            .objective_increment
            .checked_add(continuation(arena, &transition.target, memo)?)
            .ok_or(ServingError::ArithmeticOverflow)?;
        if best.as_ref().is_none_or(|(best_value, best_action)| {
            value < *best_value || (value == *best_value && action < best_action)
        }) {
            best = Some((value, action.clone()));
        }
    }
    best.map(|(_, action)| action).ok_or(ServingError::Deadlock)
}

#[cfg(test)]
fn deterministic_cost_to_go(
    arena: &FiniteServingArena,
    state: &ServingState,
    policy: ServingPolicy,
) -> Result<u128, ServingError> {
    let mut state = state.clone();
    let mut total = 0_u128;
    let mut memo = BTreeMap::new();
    while !state.is_terminal() {
        let actions = legal_actions(arena, &state)?;
        let action = choose_action(arena, &state, policy, &actions, &mut memo, None)?;
        let transition = apply_serving_action(arena, &state, &action)?;
        total = total
            .checked_add(transition.objective_increment)
            .ok_or(ServingError::ArithmeticOverflow)?;
        state = transition.target;
    }
    Ok(total)
}

fn optimal_cost_to_go(
    arena: &FiniteServingArena,
    state: &ServingState,
    memo: &mut BTreeMap<ServingState, u128>,
) -> Result<u128, ServingError> {
    if state.is_terminal() {
        return Ok(0);
    }
    if let Some(value) = memo.get(state) {
        return Ok(*value);
    }
    let actions = legal_actions(arena, state)?;
    let mut best = None;
    for action in actions {
        let transition = apply_serving_action(arena, state, &action)?;
        let value = transition
            .objective_increment
            .checked_add(optimal_cost_to_go(arena, &transition.target, memo)?)
            .ok_or(ServingError::ArithmeticOverflow)?;
        best = Some(best.map_or(value, |current: u128| current.min(value)));
    }
    let value = best.ok_or(ServingError::Deadlock)?;
    memo.insert(state.clone(), value);
    Ok(value)
}

fn request_index(arena: &FiniteServingArena, request: RequestId) -> Result<usize, ServingError> {
    arena
        .requests
        .iter()
        .position(|candidate| candidate.id == request)
        .ok_or(ServingError::UnknownRequest(request))
}

fn validate_state(arena: &FiniteServingArena, state: &ServingState) -> Result<(), ServingError> {
    if state.schema != SERVING_STATE_SCHEMA
        || state.arena != arena.id
        || state.phases.len() != arena.requests.len()
        || state.id != state_fingerprint(state)
        || kv_occupancy(arena, state) > arena.kv_capacity_slots
    {
        return Err(ServingError::StateNotCanonical);
    }
    Ok(())
}

fn arena_fingerprint(arena: &FiniteServingArena) -> Digest {
    let mut bytes = CanonicalBytes::new(SERVING_ARENA_SCHEMA);
    bytes.field_str("label", &arena.label);
    bytes.field_str("tick_unit", &arena.tick_unit);
    bytes.field_u64("ticks_per_time_unit", arena.ticks_per_time_unit);
    bytes.field_u64("kv_capacity_slots", u64::from(arena.kv_capacity_slots));
    bytes.field_u64("max_decode_batch", arena.max_decode_batch as u64);
    bytes.field_u64("single_decode_ticks", arena.single_decode_ticks);
    bytes.field_u64("paired_decode_ticks", arena.paired_decode_ticks);
    for (index, request) in arena.requests.iter().enumerate() {
        bytes.field_u64(&format!("request.{index}.id"), u64::from(request.id.0));
        bytes.field_str(&format!("request.{index}.name"), &request.name);
        bytes.field_u64(&format!("request.{index}.weight"), request.weight);
        bytes.field_u64(
            &format!("request.{index}.prefill_ticks"),
            request.prefill_ticks,
        );
        bytes.field_u64(
            &format!("request.{index}.decode_tokens"),
            u64::from(request.decode_tokens),
        );
        bytes.field_bool(
            &format!("request.{index}.starts_prefilled"),
            request.starts_prefilled,
        );
    }
    for (index, request) in arena.fcfs_priority.iter().enumerate() {
        bytes.field_u64(&format!("fcfs_priority.{index}"), u64::from(request.0));
    }
    bytes.field_str("claim_scope", arena.claim_scope);
    bytes.finish()
}

fn state_fingerprint(state: &ServingState) -> Digest {
    let mut bytes = CanonicalBytes::new(SERVING_STATE_SCHEMA);
    bytes.field_digest("arena", state.arena);
    for (index, phase) in state.phases.iter().enumerate() {
        match phase {
            RequestPhase::AwaitingPrefill => {
                bytes.field_str(&format!("phase.{index}.kind"), "awaiting-prefill");
            }
            RequestPhase::Decode { remaining } => {
                bytes.field_str(&format!("phase.{index}.kind"), "decode");
                bytes.field_u64(&format!("phase.{index}.remaining"), u64::from(*remaining));
            }
            RequestPhase::Complete => {
                bytes.field_str(&format!("phase.{index}.kind"), "complete");
            }
        }
    }
    bytes.finish()
}

fn encode_action(bytes: &mut CanonicalBytes, prefix: &str, action: &ServingAction) {
    match action {
        ServingAction::Prefill(request) => {
            bytes.field_str(&format!("{prefix}.kind"), "prefill");
            bytes.field_u64(&format!("{prefix}.request"), u64::from(request.0));
        }
        ServingAction::Decode(requests) => {
            bytes.field_str(&format!("{prefix}.kind"), "decode");
            for (index, request) in requests.iter().enumerate() {
                bytes.field_u64(&format!("{prefix}.request.{index}"), u64::from(request.0));
            }
        }
    }
}

fn transition_fingerprint(transition: &ServingTransition) -> Digest {
    let mut bytes = CanonicalBytes::new(SERVING_TRANSITION_SCHEMA);
    bytes.field_digest("source", transition.source);
    encode_action(&mut bytes, "action", &transition.action);
    bytes.field_digest("target", transition.target.id);
    bytes.field_u64("elapsed_ticks", transition.elapsed_ticks);
    bytes.field_str(
        "objective_increment",
        &transition.objective_increment.to_string(),
    );
    bytes.field_u64("kv_before", u64::from(transition.kv_before));
    bytes.field_u64("kv_after", u64::from(transition.kv_after));
    for (index, action) in transition.newly_legal.iter().enumerate() {
        encode_action(&mut bytes, &format!("newly_legal.{index}"), action);
    }
    bytes.finish()
}

fn run_fingerprint(run: &ServingPolicyRun) -> Digest {
    let mut bytes = CanonicalBytes::new(SERVING_POLICY_RUN_SCHEMA);
    bytes.field_str("label", &run.label);
    bytes.field_digest("arena", run.arena);
    bytes.field_str("policy", &format!("{:?}", run.policy));
    for (index, transition) in run.transitions.iter().enumerate() {
        bytes.field_digest(&format!("transition.{index}"), transition.id);
    }
    for (index, (request, completion)) in run.completion_ticks.iter().enumerate() {
        bytes.field_u64(&format!("completion.{index}.request"), u64::from(request.0));
        bytes.field_u64(&format!("completion.{index}.ticks"), *completion);
    }
    bytes.field_u64("elapsed_ticks", run.elapsed_ticks);
    bytes.field_str(
        "weighted_completion_ticks",
        &run.weighted_completion_ticks.to_string(),
    );
    bytes.field_str("optimality_claim", &format!("{:?}", run.optimality_claim));
    bytes.field_str("claim_scope", run.claim_scope);
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_capacity_blocks_prefill_and_finishing_b_unlocks_it() {
        let arena = define_resource_unlocking_laboratory();
        audit_serving_arena(&arena).unwrap();
        let actions = legal_actions(&arena, arena.initial()).unwrap();
        assert!(!actions.contains(&ServingAction::Prefill(RequestId(0))));
        let transition = apply_serving_action(
            &arena,
            arena.initial(),
            &ServingAction::Decode(vec![RequestId(1)]),
        )
        .unwrap();
        assert_eq!((transition.kv_before(), transition.kv_after()), (2, 1));
        assert!(transition
            .newly_legal()
            .contains(&ServingAction::Prefill(RequestId(0))));
    }

    #[test]
    fn policies_reproduce_the_exact_chapter_nine_laboratory() {
        let arena = define_resource_unlocking_laboratory();
        let fcfs = run_serving_policy(&arena, ServingPolicy::Fcfs).unwrap();
        let pressure = run_serving_policy(&arena, ServingPolicy::GradientPressure).unwrap();
        let rollout = run_serving_policy(&arena, ServingPolicy::FcfsOneStepRollout).unwrap();
        let optimal = run_serving_policy(&arena, ServingPolicy::BellmanOptimal).unwrap();
        assert_eq!(fcfs.weighted_completion_ticks(), 250);
        assert_eq!(pressure.weighted_completion_ticks(), 270);
        assert_eq!(rollout.weighted_completion_ticks(), 189);
        assert_eq!(optimal.weighted_completion_ticks(), 189);
        assert_eq!(
            rollout.transitions()[0].action(),
            &ServingAction::Decode(vec![RequestId(1)])
        );
        assert_eq!(
            optimal.transitions()[0].action(),
            &ServingAction::Decode(vec![RequestId(1)])
        );
        for run in [&fcfs, &pressure, &rollout, &optimal] {
            audit_serving_policy_run(run, &arena).unwrap();
        }
    }

    #[test]
    fn optimality_and_baseline_claims_remain_distinct() {
        let arena = define_resource_unlocking_laboratory();
        assert_eq!(
            run_serving_policy(&arena, ServingPolicy::GradientPressure)
                .unwrap()
                .optimality_claim(),
            ServingOptimalityClaim::None
        );
        assert_eq!(
            run_serving_policy(&arena, ServingPolicy::FcfsOneStepRollout)
                .unwrap()
                .optimality_claim(),
            ServingOptimalityClaim::NoWorseThanFcfsBaseline
        );
        assert_eq!(
            run_serving_policy(&arena, ServingPolicy::BellmanOptimal)
                .unwrap()
                .optimality_claim(),
            ServingOptimalityClaim::ExactFiniteArena
        );
    }

    #[test]
    fn run_audit_rejects_tampering() {
        let arena = define_resource_unlocking_laboratory();
        let mut run = run_serving_policy(&arena, ServingPolicy::BellmanOptimal).unwrap();
        run.weighted_completion_ticks += 1;
        assert_eq!(
            audit_serving_policy_run(&run, &arena),
            Err(ServingError::RunNotCanonical)
        );
    }
}
