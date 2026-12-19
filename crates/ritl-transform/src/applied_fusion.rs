use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_analysis::{check_safety, ProofStatus, SafetyCertificate};
use ritl_dataflow::{
    audit_dataflow_graph, dataflow_graph_fingerprint, lower_registered_kernel_geometry,
    project_rewrite_graph, DataflowGraph,
};
use ritl_execution::{execution_graph_hash, Action, ExecutionGraph, RegisteredExecutionRule};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{
    ActionId, ActionSummaryHir, ExecValueId, MaterializationPlanHir, MaterializationPlanId,
    MaterializationValueHir, MaterializationValueHirId, SlotId,
};
use ritl_materialization::{materialization_fingerprint, MaterializationIr};
use ritl_proof::{check_weak_forward_simulation, RefinementOpenReason, WeakSimulationCertificate};
use ritl_semantics::SemanticGraph;

use crate::{
    audit_rewrite_transaction, RebuildComponent, RewriteArtifact, RewriteObligation,
    RewriteOperation, RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_FUSION_SCHEMA: &str = "ritl.fusion.candidate/1";

type PrecedenceTables = (Vec<Vec<ActionId>>, Vec<Vec<bool>>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedFusionCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    safety: SafetyCertificate,
    semantics: WeakSimulationCertificate,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedFusionCandidate {
    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }

    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }

    #[must_use]
    pub const fn source_transaction(&self) -> Digest {
        self.source_transaction
    }

    #[must_use]
    pub const fn execution(&self) -> &ExecutionGraph {
        &self.execution
    }

    #[must_use]
    pub const fn materialization(&self) -> &MaterializationIr {
        &self.materialization
    }

    #[must_use]
    pub const fn dataflow(&self) -> &DataflowGraph {
        &self.dataflow
    }

    #[must_use]
    pub const fn safety(&self) -> &SafetyCertificate {
        &self.safety
    }

    #[must_use]
    pub const fn semantics(&self) -> &WeakSimulationCertificate {
        &self.semantics
    }

    #[must_use]
    pub const fn closed_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.closed_obligations
    }

    #[must_use]
    pub const fn open_obligations(&self) -> &BTreeSet<RewriteObligation> {
        &self.open_obligations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppliedFusionError {
    Transaction(RewriteTransactionError),
    ExecutionMismatch,
    UnsupportedPattern(&'static str),
    InvalidIdentifier(&'static str),
    Materialization(String),
    Dataflow(String),
    SafetyFailed,
    SemanticProofOpen(RefinementOpenReason),
    StaleCandidate,
}

impl fmt::Display for AppliedFusionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::ExecutionMismatch => {
                write!(f, "fusion source objects target different executions")
            }
            Self::UnsupportedPattern(reason) => {
                write!(f, "unsupported conv2d/relu fusion: {reason}")
            }
            Self::InvalidIdentifier(reason) => write!(f, "invalid fusion identifier: {reason}"),
            Self::Materialization(error) => {
                write!(f, "fusion materialization rebuild failed: {error}")
            }
            Self::Dataflow(error) => write!(f, "fusion dataflow rebuild failed: {error}"),
            Self::SafetyFailed => write!(f, "rebuilt fusion execution is not safety-certified"),
            Self::SemanticProofOpen(reason) => {
                write!(f, "rebuilt fusion refinement remains open: {reason}")
            }
            Self::StaleCandidate => {
                write!(f, "fusion candidate differs from canonical reconstruction")
            }
        }
    }
}

impl std::error::Error for AppliedFusionError {}

impl From<RewriteTransactionError> for AppliedFusionError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}

pub fn apply_conv2d_relu_fusion(
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<AppliedFusionCandidate, AppliedFusionError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    if source_execution.id != source_materialization.execution
        || source_execution.id != source_dataflow.execution
        || source_execution.target != target.id
    {
        return Err(AppliedFusionError::ExecutionMismatch);
    }
    let RewriteOperation::FuseActions {
        predecessor,
        successor,
        intermediate,
    } = transaction.operation()
    else {
        return Err(AppliedFusionError::UnsupportedPattern(
            "transaction is not a fusion operation",
        ));
    };
    let container = source_dataflow
        .containers
        .get(intermediate.0 as usize)
        .filter(|container| container.id == intermediate)
        .ok_or(AppliedFusionError::InvalidIdentifier(
            "missing intermediate container",
        ))?;
    let intermediate_value = container.execution_value;
    let predecessor_action = source_execution
        .action(predecessor)
        .ok_or(AppliedFusionError::InvalidIdentifier("missing predecessor"))?;
    let successor_action = source_execution
        .action(successor)
        .ok_or(AppliedFusionError::InvalidIdentifier("missing successor"))?;
    validate_conv_relu_pattern(
        predecessor_action,
        successor_action,
        intermediate_value,
        target,
    )?;

    let removed_slot = predecessor_action.effects[0].0;
    let value_map = dense_map(source_execution.exec_values.len(), intermediate_value.0)?;
    let slot_map = dense_map(source_execution.slots.len(), removed_slot.0)?;
    let action_map = fusion_action_map(source_execution.actions.len(), predecessor.0, successor.0)?;
    let execution = rebuild_execution(
        source_execution,
        predecessor,
        successor,
        intermediate_value,
        removed_slot,
        &value_map,
        &slot_map,
        &action_map,
    )?;
    let materialization = rebuild_materialization(
        transaction,
        source_materialization,
        &execution,
        intermediate_value,
        &value_map,
        &action_map,
    )?;
    let dataflow = lower_registered_kernel_geometry(&execution, &materialization)
        .map_err(|error| AppliedFusionError::Dataflow(error.to_string()))?;
    audit_dataflow_graph(&dataflow, &execution, &materialization)
        .map_err(|error| AppliedFusionError::Dataflow(error.to_string()))?;
    project_rewrite_graph(&dataflow)
        .map_err(|error| AppliedFusionError::Dataflow(error.to_string()))?;
    let safety = match check_safety(&execution) {
        ProofStatus::Proved(certificate) => certificate,
        ProofStatus::DisprovedWithCounterexample(_)
        | ProofStatus::Open
        | ProofStatus::IllFormed => {
            return Err(AppliedFusionError::SafetyFailed);
        }
    };
    let semantics = check_weak_forward_simulation(target, &execution, "weak_forward")
        .map_err(AppliedFusionError::SemanticProofOpen)?;

    let closed_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
        RewriteObligation::RebuildArtifact(RewriteArtifact::ExecutionGraph),
        RewriteObligation::RebuildArtifact(RewriteArtifact::DataflowGraph),
        RewriteObligation::RebuildArtifact(RewriteArtifact::RewriteProjection),
        RewriteObligation::RebuildArtifact(RewriteArtifact::MaterializationPlan),
        RewriteObligation::RebuildArtifact(RewriteArtifact::SafetyCertificate),
        RewriteObligation::RebuildArtifact(RewriteArtifact::SemanticRefinementCertificate),
        RewriteObligation::RebuildComponent(RebuildComponent::Dependencies),
        RewriteObligation::RebuildComponent(RebuildComponent::Actions),
        RewriteObligation::RebuildComponent(RebuildComponent::Materializations),
    ]);
    let open_obligations = transaction
        .open_obligations()
        .difference(&closed_obligations)
        .copied()
        .collect();
    let mut candidate = AppliedFusionCandidate {
        schema: APPLIED_FUSION_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        execution,
        materialization,
        dataflow,
        safety,
        semantics,
        closed_obligations,
        open_obligations,
    };
    candidate.id = applied_candidate_fingerprint(&candidate);
    Ok(candidate)
}

pub fn audit_applied_fusion_candidate(
    candidate: &AppliedFusionCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), AppliedFusionError> {
    let expected = apply_conv2d_relu_fusion(
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != applied_candidate_fingerprint(candidate) {
        return Err(AppliedFusionError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_fusion_candidate(candidate: &AppliedFusionCandidate) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "FUSION CANDIDATE {}", candidate.execution.name);
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(
        output,
        "source_transaction: {}",
        candidate.source_transaction
    );
    let _ = writeln!(
        output,
        "execution_fingerprint: {}",
        execution_graph_hash(&candidate.execution)
    );
    let _ = writeln!(
        output,
        "dataflow_fingerprint: {}",
        dataflow_graph_fingerprint(&candidate.dataflow)
    );
    let _ = writeln!(output, "actions: {}", candidate.execution.actions.len());
    let _ = writeln!(
        output,
        "execution_values: {}",
        candidate.execution.exec_values.len()
    );
    let _ = writeln!(
        output,
        "materializations: {}",
        candidate.materialization.values.len()
    );
    let _ = writeln!(output, "accesses: {}", candidate.dataflow.accesses.len());
    let _ = writeln!(
        output,
        "safety_states: {}",
        candidate.safety.explored_configurations
    );
    let _ = writeln!(
        output,
        "semantic_product_states: {}",
        candidate.semantics.explored_product_states
    );
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        candidate.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", candidate.open_obligations);
    let _ = writeln!(
        output,
        "candidate_status: rebuilt-and-semantically-certified"
    );
    let _ = writeln!(output, "full_strategy_status: open");
    output
}

fn validate_conv_relu_pattern(
    convolution: &Action,
    relu: &Action,
    intermediate: ExecValueId,
    target: &SemanticGraph,
) -> Result<(), AppliedFusionError> {
    if convolution.callee != "conv2d" || relu.callee != "relu" {
        return Err(AppliedFusionError::UnsupportedPattern(
            "actions must be conv2d followed by relu",
        ));
    }
    if convolution.effects.len() != 1
        || convolution.effects[0].1 != intermediate
        || relu.call_args != [intermediate]
        || relu.effects.len() != 1
    {
        return Err(AppliedFusionError::UnsupportedPattern(
            "intermediate boundary is not a single conv2d-to-relu value",
        ));
    }
    if convolution.mode != relu.mode
        || convolution.semantics.exact_reference.is_none()
        || convolution.semantics.exact_reference != relu.semantics.exact_reference
    {
        return Err(AppliedFusionError::UnsupportedPattern(
            "actions do not share exact reference-mode evidence",
        ));
    }
    let [convolution_op] = convolution.provenance.as_slice() else {
        return Err(AppliedFusionError::UnsupportedPattern(
            "convolution must realize exactly one semantic operator",
        ));
    };
    let [relu_op] = relu.provenance.as_slice() else {
        return Err(AppliedFusionError::UnsupportedPattern(
            "relu must realize exactly one semantic operator",
        ));
    };
    let conv_semantic =
        target
            .ops
            .get(convolution_op.0 as usize)
            .ok_or(AppliedFusionError::UnsupportedPattern(
                "missing semantic convolution",
            ))?;
    let relu_semantic =
        target
            .ops
            .get(relu_op.0 as usize)
            .ok_or(AppliedFusionError::UnsupportedPattern(
                "missing semantic relu",
            ))?;
    if conv_semantic.intrinsic != "conv2d"
        || relu_semantic.intrinsic != "relu"
        || conv_semantic.outputs != relu_semantic.inputs
    {
        return Err(AppliedFusionError::UnsupportedPattern(
            "semantic operators are not a direct conv2d/relu chain",
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn rebuild_execution(
    source: &ExecutionGraph,
    predecessor: ActionId,
    successor: ActionId,
    removed_value: ExecValueId,
    removed_slot: SlotId,
    value_map: &[Option<u32>],
    slot_map: &[Option<u32>],
    action_map: &[Option<u32>],
) -> Result<ExecutionGraph, AppliedFusionError> {
    let predecessor_action = source.action(predecessor).expect("validated predecessor");
    let successor_action = source.action(successor).expect("validated successor");
    let exec_values = source
        .exec_values
        .iter()
        .filter(|value| value.id != removed_value)
        .map(|value| {
            let mut value = value.clone();
            value.id = map_exec(value.id, value_map)?;
            Ok(value)
        })
        .collect::<Result<Vec<_>, AppliedFusionError>>()?;
    let slots = source
        .slots
        .iter()
        .filter(|slot| slot.id != removed_slot)
        .map(|slot| {
            let mut slot = slot.clone();
            slot.id = map_slot(slot.id, slot_map)?;
            Ok(slot)
        })
        .collect::<Result<Vec<_>, AppliedFusionError>>()?;
    let encoder = source
        .encoder
        .iter()
        .map(|binding| {
            let mut binding = binding.clone();
            binding.slot = map_slot(binding.slot, slot_map)?;
            binding.exec_value = map_exec(binding.exec_value, value_map)?;
            Ok(binding)
        })
        .collect::<Result<Vec<_>, AppliedFusionError>>()?;
    let decoder = source
        .decoder
        .iter()
        .map(|binding| {
            let mut binding = binding.clone();
            binding.slot = map_slot(binding.slot, slot_map)?;
            binding.exec_value = map_exec(binding.exec_value, value_map)?;
            Ok(binding)
        })
        .collect::<Result<Vec<_>, AppliedFusionError>>()?;
    let initial_tags = source
        .initial_tags
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != removed_slot.0 as usize)
        .map(|(_, value)| value.map(|value| map_exec(value, value_map)).transpose())
        .collect::<Result<Vec<_>, _>>()?;

    let mut actions = Vec::new();
    for action in &source.actions {
        if action.id == successor {
            continue;
        }
        let mut rebuilt = if action.id == predecessor {
            let [conv_op] = predecessor_action.provenance.as_slice() else {
                return Err(AppliedFusionError::UnsupportedPattern(
                    "convolution provenance is not singular",
                ));
            };
            let [relu_op] = successor_action.provenance.as_slice() else {
                return Err(AppliedFusionError::UnsupportedPattern(
                    "relu provenance is not singular",
                ));
            };
            Action {
                id: map_action(action.id, action_map)?,
                name: format!("{}__{}", predecessor_action.name, successor_action.name),
                mode: predecessor_action.mode.clone(),
                callee: "fused_conv2d_relu".to_owned(),
                preconditions: predecessor_action
                    .preconditions
                    .iter()
                    .map(|(slot, value)| {
                        Ok((map_slot(*slot, slot_map)?, map_exec(*value, value_map)?))
                    })
                    .collect::<Result<_, AppliedFusionError>>()?,
                call_args: predecessor_action
                    .call_args
                    .iter()
                    .map(|value| map_exec(*value, value_map))
                    .collect::<Result<_, _>>()?,
                effects: successor_action
                    .effects
                    .iter()
                    .map(|(slot, value)| {
                        Ok((map_slot(*slot, slot_map)?, map_exec(*value, value_map)?))
                    })
                    .collect::<Result<_, AppliedFusionError>>()?,
                attrs: predecessor_action.attrs.clone(),
                provenance: vec![*conv_op, *relu_op],
                summary: Some(ActionSummaryHir::Exact {
                    ops: vec![*conv_op, *relu_op],
                    span: predecessor_action.span.join(successor_action.span),
                }),
                semantics: ritl_execution::ActionSemanticsEvidence {
                    totality: predecessor_action.semantics.totality,
                    exact_reference: predecessor_action.semantics.exact_reference,
                    registered_rule: RegisteredExecutionRule::FusedConv2dRelu,
                },
                span: predecessor_action.span.join(successor_action.span),
            }
        } else {
            let mut action = action.clone();
            action.id = map_action(action.id, action_map)?;
            action.preconditions = action
                .preconditions
                .iter()
                .map(|(slot, value)| Ok((map_slot(*slot, slot_map)?, map_exec(*value, value_map)?)))
                .collect::<Result<_, AppliedFusionError>>()?;
            action.call_args = action
                .call_args
                .iter()
                .map(|value| map_exec(*value, value_map))
                .collect::<Result<_, _>>()?;
            action.effects = action
                .effects
                .iter()
                .map(|(slot, value)| Ok((map_slot(*slot, slot_map)?, map_exec(*value, value_map)?)))
                .collect::<Result<_, AppliedFusionError>>()?;
            if action.summary.is_none() {
                let [op] = action.provenance.as_slice() else {
                    return Err(AppliedFusionError::UnsupportedPattern(
                        "retained action lacks one direct semantic occurrence",
                    ));
                };
                action.summary = Some(ActionSummaryHir::Exact {
                    ops: vec![*op],
                    span: action.span,
                });
            }
            action
        };
        rebuilt.id = ActionId(u32::try_from(actions.len()).map_err(|_| {
            AppliedFusionError::InvalidIdentifier("action identity space exceeds u32")
        })?);
        actions.push(rebuilt);
    }
    let mut primitive_precedence = source
        .primitive_precedence
        .iter()
        .filter_map(|(before, after)| {
            let before = map_action(*before, action_map).ok()?;
            let after = map_action(*after, action_map).ok()?;
            (before != after).then_some((before, after))
        })
        .collect::<Vec<_>>();
    primitive_precedence.sort_unstable();
    primitive_precedence.dedup();
    let (predecessors, transitive_precedence) =
        precedence_tables(actions.len(), &primitive_precedence)?;
    Ok(ExecutionGraph {
        id: source.id,
        name: format!("{}::fusion", source.name),
        target: source.target,
        exec_values,
        slots,
        encoder,
        actions,
        primitive_precedence,
        transitive_precedence,
        predecessors,
        initial_tags,
        decoder,
        span: source.span,
    })
}

fn rebuild_materialization(
    transaction: &RewriteTransaction,
    source: &MaterializationIr,
    execution: &ExecutionGraph,
    removed_value: ExecValueId,
    value_map: &[Option<u32>],
    action_map: &[Option<u32>],
) -> Result<MaterializationIr, AppliedFusionError> {
    let mut values = Vec::new();
    for value in &source.values {
        let content = value.content.ok_or_else(|| {
            AppliedFusionError::Materialization(
                "source materialization lacks execution-value binding".to_owned(),
            )
        })?;
        if content == removed_value {
            continue;
        }
        let producer = value
            .producer
            .map(|action| map_action(action, action_map))
            .transpose()?;
        let mut consumers = value
            .consumers
            .iter()
            .map(|action| map_action(*action, action_map))
            .collect::<Result<Vec<_>, _>>()?;
        consumers.retain(|consumer| Some(*consumer) != producer);
        consumers.sort_unstable();
        consumers.dedup();
        values.push(MaterializationValueHir {
            id: MaterializationValueHirId(u32::try_from(values.len()).map_err(|_| {
                AppliedFusionError::InvalidIdentifier("materialization identity space exceeds u32")
            })?),
            name: value.name.clone(),
            content: map_exec(content, value_map)?,
            producer,
            consumers,
            footprint_bytes: value.footprint.0,
            source: value.source,
            terminal_retained: value.terminal_retained,
            span: execution.span,
        });
    }
    let plan = MaterializationPlanHir {
        id: MaterializationPlanId(0),
        name: format!("{}::{}", source.name, transaction.name()),
        execution: execution.id,
        baseline_bytes: source.baseline.0,
        values,
        span: execution.span,
    };
    MaterializationIr::from_hir(&plan, execution)
        .map_err(|error| AppliedFusionError::Materialization(error.to_string()))
}

fn dense_map(length: usize, removed: u32) -> Result<Vec<Option<u32>>, AppliedFusionError> {
    if removed as usize >= length {
        return Err(AppliedFusionError::InvalidIdentifier(
            "removed identity is out of range",
        ));
    }
    let mut next = 0u32;
    (0..length)
        .map(|index| {
            let index_u32 = u32::try_from(index)
                .map_err(|_| AppliedFusionError::InvalidIdentifier("identity space exceeds u32"))?;
            if index_u32 == removed {
                Ok(None)
            } else {
                let mapped = next;
                next = next
                    .checked_add(1)
                    .ok_or(AppliedFusionError::InvalidIdentifier(
                        "identity space exceeds u32",
                    ))?;
                Ok(Some(mapped))
            }
        })
        .collect()
}

fn fusion_action_map(
    length: usize,
    predecessor: u32,
    successor: u32,
) -> Result<Vec<Option<u32>>, AppliedFusionError> {
    if predecessor == successor || predecessor as usize >= length || successor as usize >= length {
        return Err(AppliedFusionError::InvalidIdentifier(
            "fusion action identities are invalid",
        ));
    }
    let mut map = dense_map(length, successor)?;
    let fused = map[predecessor as usize].ok_or(AppliedFusionError::InvalidIdentifier(
        "fusion predecessor was removed",
    ))?;
    map[successor as usize] = Some(fused);
    Ok(map)
}

fn map_exec(id: ExecValueId, map: &[Option<u32>]) -> Result<ExecValueId, AppliedFusionError> {
    map.get(id.0 as usize)
        .copied()
        .flatten()
        .map(ExecValueId)
        .ok_or(AppliedFusionError::InvalidIdentifier(
            "execution value was removed or is unknown",
        ))
}

fn map_slot(id: SlotId, map: &[Option<u32>]) -> Result<SlotId, AppliedFusionError> {
    map.get(id.0 as usize).copied().flatten().map(SlotId).ok_or(
        AppliedFusionError::InvalidIdentifier("slot was removed or is unknown"),
    )
}

fn map_action(id: ActionId, map: &[Option<u32>]) -> Result<ActionId, AppliedFusionError> {
    map.get(id.0 as usize)
        .copied()
        .flatten()
        .map(ActionId)
        .ok_or(AppliedFusionError::InvalidIdentifier(
            "action was removed or is unknown",
        ))
}

fn precedence_tables(
    action_count: usize,
    edges: &[(ActionId, ActionId)],
) -> Result<PrecedenceTables, AppliedFusionError> {
    let mut predecessors = vec![Vec::new(); action_count];
    let mut transitive = vec![vec![false; action_count]; action_count];
    for (before, after) in edges {
        let before_index = before.0 as usize;
        let after_index = after.0 as usize;
        if before_index >= action_count || after_index >= action_count || before == after {
            return Err(AppliedFusionError::InvalidIdentifier(
                "invalid rebuilt precedence edge",
            ));
        }
        predecessors[after_index].push(*before);
        transitive[before_index][after_index] = true;
    }
    for middle in 0..action_count {
        for before in 0..action_count {
            for after in 0..action_count {
                transitive[before][after] |=
                    transitive[before][middle] && transitive[middle][after];
            }
        }
    }
    if (0..action_count).any(|index| transitive[index][index]) {
        return Err(AppliedFusionError::InvalidIdentifier(
            "rebuilt precedence contains a cycle",
        ));
    }
    Ok((predecessors, transitive))
}

fn applied_candidate_fingerprint(candidate: &AppliedFusionCandidate) -> Digest {
    let execution = execution_graph_hash(&candidate.execution);
    let mut bytes = CanonicalBytes::new(APPLIED_FUSION_SCHEMA);
    bytes.field_digest("source_transaction", candidate.source_transaction);
    bytes.field_digest("execution", execution);
    bytes.field_digest(
        "materialization",
        materialization_fingerprint(&candidate.materialization, execution),
    );
    bytes.field_digest("dataflow", dataflow_graph_fingerprint(&candidate.dataflow));
    bytes.field_u64(
        "safety_states",
        u64::try_from(candidate.safety.explored_configurations).unwrap_or(u64::MAX),
    );
    bytes.field_u64(
        "semantic_states",
        u64::try_from(candidate.semantics.explored_product_states).unwrap_or(u64::MAX),
    );
    for (index, obligation) in candidate.closed_obligations.iter().enumerate() {
        bytes.field_str(&format!("closed.{index}"), &format!("{obligation:?}"));
    }
    for (index, obligation) in candidate.open_obligations.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), &format!("{obligation:?}"));
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_dataflow::{lower_declared_geometry, DataContainerId};

    fn fixture() -> (
        ritl_hir::ResolvedProgram,
        ritl_semantics::SemanticProgram,
        ExecutionGraph,
        MaterializationIr,
        DataflowGraph,
        RewriteTransaction,
    ) {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "tiny_cnn_activations")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow =
            lower_declared_geometry(&execution, &materialization, &hir.dataflows[0]).unwrap();
        let transaction = crate::propose_fusion_transaction(
            "feature_fusion",
            &dataflow,
            ActionId(0),
            ActionId(1),
            DataContainerId(3),
        )
        .unwrap();
        (
            hir,
            semantics,
            execution,
            materialization,
            dataflow,
            transaction,
        )
    }

    #[test]
    fn cnn_fusion_rebuilds_and_certifies_a_distinct_candidate() {
        let (_hir, semantics, execution, materialization, dataflow, transaction) = fixture();
        let target = semantics.graph(execution.target).unwrap();
        let candidate = apply_conv2d_relu_fusion(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        assert_eq!(candidate.execution().actions.len(), 2);
        assert_eq!(candidate.execution().exec_values.len(), 5);
        assert_eq!(candidate.materialization().values.len(), 2);
        assert_eq!(candidate.dataflow().containers.len(), 5);
        assert_eq!(candidate.dataflow().accesses.len(), 6);
        assert_eq!(candidate.execution().actions[0].callee, "fused_conv2d_relu");
        assert_ne!(
            execution_graph_hash(candidate.execution()),
            execution_graph_hash(&execution)
        );
        assert!(candidate
            .closed_obligations()
            .contains(&RewriteObligation::ComposeSemantics));
        assert!(!candidate
            .open_obligations()
            .contains(&RewriteObligation::ComposeSemantics));
        assert!(candidate
            .open_obligations()
            .contains(&RewriteObligation::RebuildArtifact(
                RewriteArtifact::ResourceLedger
            )));
        audit_applied_fusion_candidate(
            &candidate,
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
    }

    #[test]
    fn applied_candidate_audit_rejects_tampering() {
        let (_hir, semantics, execution, materialization, dataflow, transaction) = fixture();
        let target = semantics.graph(execution.target).unwrap();
        let mut candidate = apply_conv2d_relu_fusion(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        candidate.id = Digest::ZERO;
        assert_eq!(
            audit_applied_fusion_candidate(
                &candidate,
                &transaction,
                &execution,
                &materialization,
                &dataflow,
                target,
            ),
            Err(AppliedFusionError::StaleCandidate)
        );
    }
}
