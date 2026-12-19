use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_analysis::{check_safety, ProofStatus, SafetyCertificate};
use ritl_dataflow::{
    audit_dataflow_graph, dataflow_graph_fingerprint, lower_registered_kernel_geometry,
    project_rewrite_graph, DataflowGraph,
};
use ritl_execution::{
    execution_graph_hash, Action, ActionSemanticsEvidence, ExecValue, ExecutionGraph,
    RegisteredExecutionRule, Slot,
};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{
    ActionId, ActionSummaryHir, CanonicalAttr, ExecValueId, HirAttrValue, MaterializationPlanHir,
    MaterializationPlanId, MaterializationValueHir, MaterializationValueHirId, SlotId,
};
use ritl_materialization::{materialization_fingerprint, MaterializationIr};
use ritl_proof::{check_weak_forward_simulation, RefinementOpenReason, WeakSimulationCertificate};
use ritl_semantics::SemanticGraph;

use crate::{
    audit_rewrite_transaction, RebuildComponent, RewriteArtifact, RewriteObligation,
    RewriteOperation, RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_TILING_SCHEMA: &str = "ritl.tiling.candidate/1";

type PrecedenceTables = (Vec<Vec<ActionId>>, Vec<Vec<bool>>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedTilingCandidate {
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

impl AppliedTilingCandidate {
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
pub enum AppliedTilingError {
    Transaction(RewriteTransactionError),
    ExecutionMismatch,
    UnsupportedPattern(&'static str),
    InvalidIdentifier(&'static str),
    Materialization(String),
    Dataflow(String),
    SafetyFailed,
    SemanticProofOpen(RefinementOpenReason),
    ArithmeticOverflow,
    StaleCandidate,
}

impl fmt::Display for AppliedTilingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::ExecutionMismatch => {
                write!(f, "tiling source objects target different executions")
            }
            Self::UnsupportedPattern(reason) => write!(f, "unsupported add tiling: {reason}"),
            Self::InvalidIdentifier(reason) => write!(f, "invalid tiling identifier: {reason}"),
            Self::Materialization(error) => {
                write!(f, "tiling materialization rebuild failed: {error}")
            }
            Self::Dataflow(error) => write!(f, "tiling dataflow rebuild failed: {error}"),
            Self::SafetyFailed => write!(f, "rebuilt tiled execution is not safety-certified"),
            Self::SemanticProofOpen(reason) => {
                write!(f, "rebuilt tiled refinement remains open: {reason}")
            }
            Self::ArithmeticOverflow => write!(f, "tiling reconstruction arithmetic overflow"),
            Self::StaleCandidate => {
                write!(f, "tiling candidate differs from canonical reconstruction")
            }
        }
    }
}

impl std::error::Error for AppliedTilingError {}

impl From<RewriteTransactionError> for AppliedTilingError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}

pub fn apply_add_tiling(
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<AppliedTilingCandidate, AppliedTilingError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    if source_execution.id != source_materialization.execution
        || source_execution.id != source_dataflow.execution
        || source_execution.target != target.id
    {
        return Err(AppliedTilingError::ExecutionMismatch);
    }
    let RewriteOperation::TileAdd { action, count } = transaction.operation() else {
        return Err(AppliedTilingError::UnsupportedPattern(
            "transaction is not an add-tiling operation",
        ));
    };
    let source_action =
        source_execution
            .action(action)
            .ok_or(AppliedTilingError::InvalidIdentifier(
                "missing tiled action",
            ))?;
    validate_add_pattern(source_action, target, count)?;
    let execution = rebuild_tiled_execution(source_execution, action, count)?;
    let materialization = rebuild_tiled_materialization(
        transaction,
        source_materialization,
        source_execution,
        &execution,
        action,
        count,
    )?;
    let dataflow = lower_registered_kernel_geometry(&execution, &materialization)
        .map_err(|error| AppliedTilingError::Dataflow(error.to_string()))?;
    audit_dataflow_graph(&dataflow, &execution, &materialization)
        .map_err(|error| AppliedTilingError::Dataflow(error.to_string()))?;
    project_rewrite_graph(&dataflow)
        .map_err(|error| AppliedTilingError::Dataflow(error.to_string()))?;
    let safety = match check_safety(&execution) {
        ProofStatus::Proved(certificate) => certificate,
        ProofStatus::DisprovedWithCounterexample(_)
        | ProofStatus::Open
        | ProofStatus::IllFormed => return Err(AppliedTilingError::SafetyFailed),
    };
    let semantics = check_weak_forward_simulation(target, &execution, "weak_forward")
        .map_err(AppliedTilingError::SemanticProofOpen)?;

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
    let mut candidate = AppliedTilingCandidate {
        schema: APPLIED_TILING_SCHEMA,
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
    candidate.id = applied_tiling_fingerprint(&candidate);
    Ok(candidate)
}

pub fn audit_applied_tiling_candidate(
    candidate: &AppliedTilingCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), AppliedTilingError> {
    let expected = apply_add_tiling(
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != applied_tiling_fingerprint(candidate) {
        return Err(AppliedTilingError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_tiling_candidate(candidate: &AppliedTilingCandidate) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "TILING CANDIDATE {}", candidate.execution.name);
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
        "materializations: {}",
        candidate.materialization.values.len()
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

fn validate_add_pattern(
    action: &Action,
    target: &SemanticGraph,
    count: u64,
) -> Result<(), AppliedTilingError> {
    if action.callee != "add"
        || action.call_args.len() != 2
        || action.effects.len() != 1
        || count < 2
    {
        return Err(AppliedTilingError::UnsupportedPattern(
            "action must be a binary single-output add with at least two tiles",
        ));
    }
    if action.semantics.registered_rule != RegisteredExecutionRule::DirectReference
        || action.semantics.exact_reference.is_none()
    {
        return Err(AppliedTilingError::UnsupportedPattern(
            "source add lacks exact direct-reference evidence",
        ));
    }
    let [op_id] = action.provenance.as_slice() else {
        return Err(AppliedTilingError::UnsupportedPattern(
            "source add must realize exactly one semantic operator",
        ));
    };
    let op = target
        .ops
        .get(op_id.0 as usize)
        .ok_or(AppliedTilingError::UnsupportedPattern(
            "semantic add occurrence is missing",
        ))?;
    if op.intrinsic != "add" || op.inputs.len() != 2 || op.outputs.len() != 1 {
        return Err(AppliedTilingError::UnsupportedPattern(
            "provenance does not name a binary semantic add",
        ));
    }
    Ok(())
}

fn rebuild_tiled_execution(
    source: &ExecutionGraph,
    tiled_action: ActionId,
    count: u64,
) -> Result<ExecutionGraph, AppliedTilingError> {
    let source_action =
        source
            .action(tiled_action)
            .ok_or(AppliedTilingError::InvalidIdentifier(
                "missing tiled action",
            ))?;
    let tile_count = usize::try_from(count).map_err(|_| AppliedTilingError::ArithmeticOverflow)?;
    let (_, output_value) = source_action.effects[0];
    let output = source
        .exec_values
        .get(output_value.0 as usize)
        .filter(|value| value.id == output_value)
        .ok_or(AppliedTilingError::InvalidIdentifier("missing add output"))?;

    let mut exec_values = source.exec_values.clone();
    let mut slots = source.slots.clone();
    let mut partial_values = Vec::with_capacity(tile_count);
    let mut partial_slots = Vec::with_capacity(tile_count);
    for index in 0..tile_count {
        let value_id = ExecValueId(
            u32::try_from(exec_values.len()).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
        );
        let slot_id =
            SlotId(u32::try_from(slots.len()).map_err(|_| AppliedTilingError::ArithmeticOverflow)?);
        exec_values.push(ExecValue {
            id: value_id,
            name: format!("{}__tile_{index}", output.name),
            signature: output.signature.clone(),
            span: source_action.span,
        });
        slots.push(Slot {
            id: slot_id,
            name: format!(
                "{}__tile_{index}",
                source.slot_name(source_action.effects[0].0)
            ),
            signature: output.signature.clone(),
            span: source_action.span,
        });
        partial_values.push(value_id);
        partial_slots.push(slot_id);
    }

    let partial_attrs = |index: usize| {
        vec![
            number_attr("count", count, source_action.span),
            number_attr(
                "index",
                u64::try_from(index).unwrap_or(u64::MAX),
                source_action.span,
            ),
        ]
    };
    let finalize_id = ActionId(
        tiled_action
            .0
            .checked_add(
                u32::try_from(tile_count).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
            )
            .ok_or(AppliedTilingError::ArithmeticOverflow)?,
    );
    let [op] = source_action.provenance.as_slice() else {
        return Err(AppliedTilingError::UnsupportedPattern(
            "source add provenance is not singular",
        ));
    };
    let tile_semantics = |rule| ActionSemanticsEvidence {
        totality: source_action.semantics.totality,
        exact_reference: None,
        registered_rule: rule,
    };
    let mut actions = Vec::with_capacity(source.actions.len() + tile_count);
    for action in &source.actions {
        if action.id == tiled_action {
            for index in 0..tile_count {
                let attrs = partial_attrs(index);
                actions.push(Action {
                    id: ActionId(
                        tiled_action
                            .0
                            .checked_add(
                                u32::try_from(index)
                                    .map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
                            )
                            .ok_or(AppliedTilingError::ArithmeticOverflow)?,
                    ),
                    name: format!("{}__tile_{index}", source_action.name),
                    mode: source_action.mode.clone(),
                    callee: "tile_add_partial".to_owned(),
                    preconditions: source_action.preconditions.clone(),
                    call_args: source_action.call_args.clone(),
                    effects: vec![(partial_slots[index], partial_values[index])],
                    attrs: attrs.clone(),
                    provenance: vec![*op],
                    summary: Some(ActionSummaryHir::ByRule {
                        rule: "tile_add_partial".to_owned(),
                        ops: vec![*op],
                        attrs,
                        span: source_action.span,
                    }),
                    semantics: tile_semantics(RegisteredExecutionRule::TileAddPartial),
                    span: source_action.span,
                });
            }
            let attrs = vec![number_attr("count", count, source_action.span)];
            actions.push(Action {
                id: finalize_id,
                name: format!("{}__finalize", source_action.name),
                mode: source_action.mode.clone(),
                callee: "tile_add_finalize".to_owned(),
                preconditions: partial_slots
                    .iter()
                    .copied()
                    .zip(partial_values.iter().copied())
                    .collect(),
                call_args: partial_values.clone(),
                effects: source_action.effects.clone(),
                attrs: attrs.clone(),
                provenance: vec![*op],
                summary: Some(ActionSummaryHir::ByRule {
                    rule: "tile_add_finalize".to_owned(),
                    ops: vec![*op],
                    attrs,
                    span: source_action.span,
                }),
                semantics: tile_semantics(RegisteredExecutionRule::TileAddFinalize),
                span: source_action.span,
            });
        } else {
            let mut retained = action.clone();
            retained.id = map_retained_action(action.id, tiled_action, count)?;
            if retained.summary.is_none() {
                let [op] = retained.provenance.as_slice() else {
                    return Err(AppliedTilingError::UnsupportedPattern(
                        "retained action lacks one direct semantic occurrence",
                    ));
                };
                retained.summary = Some(ActionSummaryHir::Exact {
                    ops: vec![*op],
                    span: retained.span,
                });
            }
            actions.push(retained);
        }
    }

    let mut primitive_precedence = Vec::new();
    for (before, after) in &source.primitive_precedence {
        match (*before == tiled_action, *after == tiled_action) {
            (true, false) => primitive_precedence.push((
                finalize_id,
                map_retained_action(*after, tiled_action, count)?,
            )),
            (false, true) => {
                let before = map_retained_action(*before, tiled_action, count)?;
                for index in 0..tile_count {
                    primitive_precedence.push((
                        before,
                        ActionId(
                            tiled_action
                                .0
                                .checked_add(
                                    u32::try_from(index)
                                        .map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
                                )
                                .ok_or(AppliedTilingError::ArithmeticOverflow)?,
                        ),
                    ));
                }
            }
            (false, false) => primitive_precedence.push((
                map_retained_action(*before, tiled_action, count)?,
                map_retained_action(*after, tiled_action, count)?,
            )),
            (true, true) => {
                return Err(AppliedTilingError::UnsupportedPattern(
                    "source precedence contains a self edge",
                ))
            }
        }
    }
    for index in 0..tile_count {
        primitive_precedence.push((
            ActionId(
                tiled_action
                    .0
                    .checked_add(
                        u32::try_from(index).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
                    )
                    .ok_or(AppliedTilingError::ArithmeticOverflow)?,
            ),
            finalize_id,
        ));
    }
    primitive_precedence.sort_unstable();
    primitive_precedence.dedup();
    let (predecessors, transitive_precedence) =
        precedence_tables(actions.len(), &primitive_precedence)?;
    let mut initial_tags = source.initial_tags.clone();
    initial_tags.extend((0..tile_count).map(|_| None));
    Ok(ExecutionGraph {
        id: source.id,
        name: format!("{}::tile-add-{count}", source.name),
        target: source.target,
        exec_values,
        slots,
        encoder: source.encoder.clone(),
        actions,
        primitive_precedence,
        transitive_precedence,
        predecessors,
        initial_tags,
        decoder: source.decoder.clone(),
        span: source.span,
    })
}

fn rebuild_tiled_materialization(
    transaction: &RewriteTransaction,
    source: &MaterializationIr,
    source_execution: &ExecutionGraph,
    execution: &ExecutionGraph,
    tiled_action: ActionId,
    count: u64,
) -> Result<MaterializationIr, AppliedTilingError> {
    let tile_count = usize::try_from(count).map_err(|_| AppliedTilingError::ArithmeticOverflow)?;
    let source_action =
        source_execution
            .action(tiled_action)
            .ok_or(AppliedTilingError::InvalidIdentifier(
                "missing tiled action",
            ))?;
    let output_value = source_action.effects[0].1;
    let output = source_execution
        .exec_values
        .get(output_value.0 as usize)
        .filter(|value| value.id == output_value)
        .ok_or(AppliedTilingError::InvalidIdentifier("missing add output"))?;
    let full_bytes = tensor_bytes(&output.signature.element, &output.signature.shape)?;
    let tile_bytes = full_bytes
        .checked_div(count)
        .ok_or(AppliedTilingError::ArithmeticOverflow)?;
    let first_partial_value = u32::try_from(source_execution.exec_values.len())
        .map_err(|_| AppliedTilingError::ArithmeticOverflow)?;
    let finalize = ActionId(
        tiled_action
            .0
            .checked_add(
                u32::try_from(tile_count).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
            )
            .ok_or(AppliedTilingError::ArithmeticOverflow)?,
    );
    let mut values = Vec::with_capacity(source.values.len() + tile_count);
    for value in &source.values {
        let content = value.content.ok_or_else(|| {
            AppliedTilingError::Materialization(
                "source materialization lacks execution-value binding".to_owned(),
            )
        })?;
        let producer = value
            .producer
            .map(|producer| {
                if producer == tiled_action {
                    Ok(finalize)
                } else {
                    map_retained_action(producer, tiled_action, count)
                }
            })
            .transpose()?;
        let mut consumers = Vec::new();
        for consumer in &value.consumers {
            if *consumer == tiled_action {
                for index in 0..tile_count {
                    consumers.push(ActionId(
                        tiled_action
                            .0
                            .checked_add(
                                u32::try_from(index)
                                    .map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
                            )
                            .ok_or(AppliedTilingError::ArithmeticOverflow)?,
                    ));
                }
            } else {
                consumers.push(map_retained_action(*consumer, tiled_action, count)?);
            }
        }
        consumers.sort_unstable();
        consumers.dedup();
        values.push(MaterializationValueHir {
            id: MaterializationValueHirId(
                u32::try_from(values.len()).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
            ),
            name: value.name.clone(),
            content,
            producer,
            consumers,
            footprint_bytes: value.footprint.0,
            source: value.source,
            terminal_retained: value.terminal_retained,
            span: execution.span,
        });
    }
    for index in 0..tile_count {
        values.push(MaterializationValueHir {
            id: MaterializationValueHirId(
                u32::try_from(values.len()).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
            ),
            name: format!("{}__tile_{index}", output.name),
            content: ExecValueId(
                first_partial_value
                    .checked_add(
                        u32::try_from(index).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
                    )
                    .ok_or(AppliedTilingError::ArithmeticOverflow)?,
            ),
            producer: Some(ActionId(
                tiled_action
                    .0
                    .checked_add(
                        u32::try_from(index).map_err(|_| AppliedTilingError::ArithmeticOverflow)?,
                    )
                    .ok_or(AppliedTilingError::ArithmeticOverflow)?,
            )),
            consumers: vec![finalize],
            footprint_bytes: tile_bytes,
            source: false,
            terminal_retained: false,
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
        .map_err(|error| AppliedTilingError::Materialization(error.to_string()))
}

fn map_retained_action(
    action: ActionId,
    tiled_action: ActionId,
    count: u64,
) -> Result<ActionId, AppliedTilingError> {
    if action == tiled_action {
        return Err(AppliedTilingError::InvalidIdentifier(
            "tiled action is not retained",
        ));
    }
    if action.0 < tiled_action.0 {
        return Ok(action);
    }
    let shift = u32::try_from(count).map_err(|_| AppliedTilingError::ArithmeticOverflow)?;
    Ok(ActionId(
        action
            .0
            .checked_add(shift)
            .ok_or(AppliedTilingError::ArithmeticOverflow)?,
    ))
}

fn number_attr(name: &str, value: u64, span: ritl_diagnostics::Span) -> CanonicalAttr {
    CanonicalAttr {
        name: name.to_owned(),
        value: HirAttrValue::Number(value.to_string()),
        span,
    }
}

fn tensor_bytes(element: &str, shape: &[u64]) -> Result<u64, AppliedTilingError> {
    let width = match element {
        "f64" | "i64" | "u64" => 8_u64,
        "f32" | "i32" | "u32" => 4,
        "f16" | "bf16" | "i16" | "u16" => 2,
        "i8" | "u8" | "bool" => 1,
        _ => {
            return Err(AppliedTilingError::UnsupportedPattern(
                "output element width is not registered",
            ))
        }
    };
    shape.iter().try_fold(width, |bytes, extent| {
        bytes
            .checked_mul(*extent)
            .ok_or(AppliedTilingError::ArithmeticOverflow)
    })
}

fn precedence_tables(
    action_count: usize,
    edges: &[(ActionId, ActionId)],
) -> Result<PrecedenceTables, AppliedTilingError> {
    let mut predecessors = vec![Vec::new(); action_count];
    let mut transitive = vec![vec![false; action_count]; action_count];
    for (before, after) in edges {
        let before_index = before.0 as usize;
        let after_index = after.0 as usize;
        if before_index >= action_count || after_index >= action_count || before == after {
            return Err(AppliedTilingError::InvalidIdentifier(
                "rebuilt precedence edge is invalid",
            ));
        }
        predecessors[after_index].push(*before);
        transitive[before_index][after_index] = true;
    }
    for list in &mut predecessors {
        list.sort_unstable();
        list.dedup();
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
        return Err(AppliedTilingError::InvalidIdentifier(
            "rebuilt precedence contains a cycle",
        ));
    }
    Ok((predecessors, transitive))
}

fn applied_tiling_fingerprint(candidate: &AppliedTilingCandidate) -> Digest {
    let execution = execution_graph_hash(&candidate.execution);
    let mut bytes = CanonicalBytes::new(APPLIED_TILING_SCHEMA);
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
    use ritl_dataflow::lower_registered_kernel_geometry;

    struct Fixture {
        semantics: ritl_semantics::SemanticProgram,
        source_execution: ExecutionGraph,
        source_materialization: MaterializationIr,
        source_dataflow: DataflowGraph,
        transaction: RewriteTransaction,
    }

    fn fixture() -> Fixture {
        let source = include_str!("../../../examples/fusion_tiling_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "fusion_tiling_values")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let target = semantics.graph(execution.target).unwrap();
        let fusion = crate::propose_fusion_transaction(
            "fuse conv relu",
            &dataflow,
            execution.actions[0].id,
            execution.actions[1].id,
            dataflow
                .containers
                .iter()
                .find(|container| container.name == "ex_z")
                .unwrap()
                .id,
        )
        .unwrap();
        let fused = crate::apply_conv2d_relu_fusion(
            &fusion,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        let add = fused
            .execution()
            .actions
            .iter()
            .find(|action| action.name == "Add")
            .unwrap()
            .id;
        let transaction =
            crate::propose_add_tiling_transaction("tile add twice", fused.dataflow(), add, 2)
                .unwrap();
        Fixture {
            semantics,
            source_execution: fused.execution().clone(),
            source_materialization: fused.materialization().clone(),
            source_dataflow: fused.dataflow().clone(),
            transaction,
        }
    }

    #[test]
    fn add_tiling_rebuilds_a_safe_semantically_exact_candidate() {
        let fixture = fixture();
        let target = fixture
            .semantics
            .graph(fixture.source_execution.target)
            .unwrap();
        let candidate = apply_add_tiling(
            &fixture.transaction,
            &fixture.source_execution,
            &fixture.source_materialization,
            &fixture.source_dataflow,
            target,
        )
        .unwrap();
        assert_eq!(candidate.execution().actions.len(), 4);
        assert_eq!(
            candidate
                .execution()
                .actions
                .iter()
                .filter(|action| action.callee == "tile_add_partial")
                .count(),
            2
        );
        assert_eq!(
            candidate.execution().actions.last().unwrap().callee,
            "tile_add_finalize"
        );
        assert_eq!(candidate.materialization().values.len(), 4);
        assert!(candidate
            .closed_obligations()
            .contains(&RewriteObligation::ComposeSemantics));
        audit_applied_tiling_candidate(
            &candidate,
            &fixture.transaction,
            &fixture.source_execution,
            &fixture.source_materialization,
            &fixture.source_dataflow,
            target,
        )
        .unwrap();
    }

    #[test]
    fn add_tiling_audit_rejects_tampering() {
        let fixture = fixture();
        let target = fixture
            .semantics
            .graph(fixture.source_execution.target)
            .unwrap();
        let mut candidate = apply_add_tiling(
            &fixture.transaction,
            &fixture.source_execution,
            &fixture.source_materialization,
            &fixture.source_dataflow,
            target,
        )
        .unwrap();
        candidate.id = Digest::ZERO;
        assert_eq!(
            audit_applied_tiling_candidate(
                &candidate,
                &fixture.transaction,
                &fixture.source_execution,
                &fixture.source_materialization,
                &fixture.source_dataflow,
                target,
            ),
            Err(AppliedTilingError::StaleCandidate)
        );
    }
}
