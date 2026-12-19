use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_analysis::{check_safety, ProofStatus, SafetyCertificate};
use ritl_dataflow::{
    audit_dataflow_graph, dataflow_graph_fingerprint, lower_registered_kernel_geometry,
    project_rewrite_graph, DataflowGraph,
};
use ritl_execution::{
    execution_graph_hash, Action, ExecValue, ExecutionGraph, RegisteredExecutionRule, Slot,
};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{
    ActionId, ActionSummaryHir, ExecValueId, MaterializationPlanHir, MaterializationPlanId,
    MaterializationValueHir, MaterializationValueHirId, SlotId,
};
use ritl_materialization::{materialization_fingerprint, MaterializationIr};
use ritl_proof::{check_weak_forward_simulation, RefinementOpenReason, WeakSimulationCertificate};
use ritl_semantics::SemanticGraph;

use crate::{
    audit_rewrite_transaction, certify_exact_rematerialization, RebuildComponent,
    RematerializationCertificate, RematerializationEvidence, RewriteArtifact, RewriteObligation,
    RewriteOperation, RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_REMATERIALIZATION_SCHEMA: &str = "ritl.rematerialization.candidate/1";

type PrecedenceTables = (Vec<Vec<ActionId>>, Vec<Vec<bool>>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedRematerializationCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    repeated_action: ActionId,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    safety: SafetyCertificate,
    semantics: WeakSimulationCertificate,
    substitution: RematerializationCertificate,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedRematerializationCandidate {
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
    pub const fn repeated_action(&self) -> ActionId {
        self.repeated_action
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
    pub const fn substitution(&self) -> &RematerializationCertificate {
        &self.substitution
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
pub enum AppliedRematerializationError {
    Transaction(RewriteTransactionError),
    ExecutionMismatch,
    UnsupportedPattern(&'static str),
    InvalidIdentifier(&'static str),
    Materialization(String),
    Dataflow(String),
    SafetyFailed,
    SemanticProofOpen(RefinementOpenReason),
    Substitution(String),
    ArithmeticOverflow,
    StaleCandidate,
}

impl fmt::Display for AppliedRematerializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::ExecutionMismatch => {
                write!(
                    f,
                    "rematerialization source objects target different executions"
                )
            }
            Self::UnsupportedPattern(reason) => {
                write!(f, "unsupported rematerialization: {reason}")
            }
            Self::InvalidIdentifier(reason) => {
                write!(f, "invalid rematerialization identifier: {reason}")
            }
            Self::Materialization(error) => {
                write!(f, "rematerialization plan rebuild failed: {error}")
            }
            Self::Dataflow(error) => {
                write!(f, "rematerialization dataflow rebuild failed: {error}")
            }
            Self::SafetyFailed => {
                write!(
                    f,
                    "rebuilt rematerialized execution is not safety-certified"
                )
            }
            Self::SemanticProofOpen(reason) => {
                write!(
                    f,
                    "rebuilt rematerialization refinement remains open: {reason}"
                )
            }
            Self::Substitution(error) => write!(f, "exact substitution failed: {error}"),
            Self::ArithmeticOverflow => write!(f, "rematerialization identity overflow"),
            Self::StaleCandidate => {
                write!(f, "rematerialization candidate is not canonical")
            }
        }
    }
}

impl std::error::Error for AppliedRematerializationError {}

impl From<RewriteTransactionError> for AppliedRematerializationError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}

pub fn apply_rematerialization(
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<AppliedRematerializationCandidate, AppliedRematerializationError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    if source_execution.id != source_materialization.execution
        || source_execution.id != source_dataflow.execution
        || source_execution.target != target.id
    {
        return Err(AppliedRematerializationError::ExecutionMismatch);
    }
    let RewriteOperation::RematerializeValue {
        producer,
        retained_consumer,
        rematerialized_consumer,
        value,
    } = transaction.operation()
    else {
        return Err(AppliedRematerializationError::UnsupportedPattern(
            "transaction is not a rematerialization operation",
        ));
    };
    let source_action = source_execution.action(producer).ok_or(
        AppliedRematerializationError::InvalidIdentifier("missing source producer"),
    )?;
    validate_source_action(source_action, target)?;
    let container = source_dataflow
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(AppliedRematerializationError::InvalidIdentifier(
            "missing rematerialized container",
        ))?;
    let source_value = container.execution_value;
    if !source_action
        .effects
        .iter()
        .any(|(_, output)| *output == source_value)
    {
        return Err(AppliedRematerializationError::UnsupportedPattern(
            "selected producer does not emit the rematerialized execution value",
        ));
    }
    let (execution, repeated_value, repeated_action) = rebuild_execution(
        source_execution,
        producer,
        retained_consumer,
        rematerialized_consumer,
        source_value,
    )?;
    let materialization = rebuild_materialization(
        transaction,
        source_materialization,
        &execution,
        retained_consumer,
        rematerialized_consumer,
        source_value,
        repeated_value,
        repeated_action,
    )?;
    let dataflow = lower_registered_kernel_geometry(&execution, &materialization)
        .map_err(|error| AppliedRematerializationError::Dataflow(error.to_string()))?;
    audit_dataflow_graph(&dataflow, &execution, &materialization)
        .map_err(|error| AppliedRematerializationError::Dataflow(error.to_string()))?;
    project_rewrite_graph(&dataflow)
        .map_err(|error| AppliedRematerializationError::Dataflow(error.to_string()))?;
    let safety = match check_safety(&execution) {
        ProofStatus::Proved(certificate) => certificate,
        ProofStatus::DisprovedWithCounterexample(_)
        | ProofStatus::Open
        | ProofStatus::IllFormed => return Err(AppliedRematerializationError::SafetyFailed),
    };
    let semantics = check_weak_forward_simulation(target, &execution, "weak_forward")
        .map_err(AppliedRematerializationError::SemanticProofOpen)?;
    let source_action_semantics = action_semantics_fingerprint(source_execution, producer);
    let repeated_action_semantics = action_semantics_fingerprint(&execution, repeated_action);
    let safety_artifact = safety_fingerprint(&execution, &safety);
    let substitution = certify_exact_rematerialization(&RematerializationEvidence {
        source_action_semantics,
        repeated_action_semantics,
        source_pure: true,
        source_deterministic: true,
        same_numerical_map: true,
        same_input_values: true,
        inputs_available: true,
        new_dependencies_safe: true,
        no_hidden_state: true,
        no_side_effects: true,
        transformed_safety_certificate: safety_artifact,
    })
    .map_err(|error| AppliedRematerializationError::Substitution(error.to_string()))?
    .value;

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
    let mut candidate = AppliedRematerializationCandidate {
        schema: APPLIED_REMATERIALIZATION_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        repeated_action,
        execution,
        materialization,
        dataflow,
        safety,
        semantics,
        substitution,
        closed_obligations,
        open_obligations,
    };
    candidate.id = candidate_fingerprint(&candidate);
    Ok(candidate)
}

pub fn audit_applied_rematerialization_candidate(
    candidate: &AppliedRematerializationCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), AppliedRematerializationError> {
    let expected = apply_rematerialization(
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != candidate_fingerprint(candidate) {
        return Err(AppliedRematerializationError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_rematerialization_candidate(
    candidate: &AppliedRematerializationCandidate,
) -> String {
    let mut output = String::new();
    let _ = writeln!(
        output,
        "REMATERIALIZATION CANDIDATE {}",
        candidate.execution.name
    );
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(
        output,
        "source_transaction: {}",
        candidate.source_transaction
    );
    let _ = writeln!(output, "repeated_action: {:?}", candidate.repeated_action);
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
        "exact_substitution: {}",
        candidate.substitution.exact_substitution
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
    output
}

fn validate_source_action(
    action: &Action,
    target: &SemanticGraph,
) -> Result<(), AppliedRematerializationError> {
    if action.callee != "relu" || action.call_args.len() != 1 || action.effects.len() != 1 {
        return Err(AppliedRematerializationError::UnsupportedPattern(
            "initial rule supports one-input one-output ReLU",
        ));
    }
    if action.semantics.registered_rule != RegisteredExecutionRule::DirectReference
        || action.semantics.exact_reference.is_none()
    {
        return Err(AppliedRematerializationError::UnsupportedPattern(
            "source producer lacks exact direct-reference evidence",
        ));
    }
    let [op] = action.provenance.as_slice() else {
        return Err(AppliedRematerializationError::UnsupportedPattern(
            "source producer must realize one semantic operator",
        ));
    };
    if target
        .ops
        .get(op.0 as usize)
        .is_none_or(|semantic| semantic.intrinsic != "relu")
    {
        return Err(AppliedRematerializationError::UnsupportedPattern(
            "source provenance is not a semantic ReLU",
        ));
    }
    Ok(())
}

fn rebuild_execution(
    source: &ExecutionGraph,
    producer: ActionId,
    retained_consumer: ActionId,
    rematerialized_consumer: ActionId,
    source_value: ExecValueId,
) -> Result<(ExecutionGraph, ExecValueId, ActionId), AppliedRematerializationError> {
    let producer_action =
        source
            .action(producer)
            .ok_or(AppliedRematerializationError::InvalidIdentifier(
                "missing producer",
            ))?;
    let output = source
        .exec_values
        .get(source_value.0 as usize)
        .filter(|value| value.id == source_value)
        .ok_or(AppliedRematerializationError::InvalidIdentifier(
            "missing source value",
        ))?;
    let repeated_value = ExecValueId(
        u32::try_from(source.exec_values.len())
            .map_err(|_| AppliedRematerializationError::ArithmeticOverflow)?,
    );
    let repeated_slot = SlotId(
        u32::try_from(source.slots.len())
            .map_err(|_| AppliedRematerializationError::ArithmeticOverflow)?,
    );
    let repeated_action = ActionId(
        u32::try_from(source.actions.len())
            .map_err(|_| AppliedRematerializationError::ArithmeticOverflow)?,
    );
    let mut exec_values = source.exec_values.clone();
    exec_values.push(ExecValue {
        id: repeated_value,
        name: format!("{}__rematerialized", output.name),
        signature: output.signature.clone(),
        span: producer_action.span,
    });
    let mut slots = source.slots.clone();
    slots.push(Slot {
        id: repeated_slot,
        name: format!(
            "{}__rematerialized",
            source.slot_name(producer_action.effects[0].0)
        ),
        signature: output.signature.clone(),
        span: producer_action.span,
    });
    let mut actions = source.actions.clone();
    let consumer = actions
        .get_mut(rematerialized_consumer.0 as usize)
        .filter(|action| action.id == rematerialized_consumer)
        .ok_or(AppliedRematerializationError::InvalidIdentifier(
            "missing selected consumer",
        ))?;
    for (slot, value) in &mut consumer.preconditions {
        if *value == source_value {
            *slot = repeated_slot;
            *value = repeated_value;
        }
    }
    for value in &mut consumer.call_args {
        if *value == source_value {
            *value = repeated_value;
        }
    }
    for action in &mut actions {
        if action.summary.is_none() {
            let [op] = action.provenance.as_slice() else {
                return Err(AppliedRematerializationError::UnsupportedPattern(
                    "retained action lacks direct semantic provenance",
                ));
            };
            action.summary = Some(ActionSummaryHir::Exact {
                ops: vec![*op],
                span: action.span,
            });
        }
    }
    let [op] = producer_action.provenance.as_slice() else {
        return Err(AppliedRematerializationError::UnsupportedPattern(
            "producer provenance is not singular",
        ));
    };
    actions.push(Action {
        id: repeated_action,
        name: format!("{}__rematerialized", producer_action.name),
        mode: producer_action.mode.clone(),
        callee: producer_action.callee.clone(),
        preconditions: producer_action.preconditions.clone(),
        call_args: producer_action.call_args.clone(),
        effects: vec![(repeated_slot, repeated_value)],
        attrs: producer_action.attrs.clone(),
        provenance: vec![*op],
        summary: Some(ActionSummaryHir::ByRule {
            rule: "rematerialize".to_owned(),
            ops: vec![*op],
            attrs: producer_action.attrs.clone(),
            span: producer_action.span,
        }),
        semantics: ritl_execution::ActionSemanticsEvidence {
            totality: producer_action.semantics.totality,
            exact_reference: producer_action.semantics.exact_reference,
            registered_rule: RegisteredExecutionRule::RematerializedReference,
        },
        span: producer_action.span,
    });
    let mut primitive_precedence = source
        .primitive_precedence
        .iter()
        .copied()
        .filter(|edge| *edge != (producer, rematerialized_consumer))
        .collect::<Vec<_>>();
    primitive_precedence.push((retained_consumer, repeated_action));
    primitive_precedence.push((repeated_action, rematerialized_consumer));
    primitive_precedence.sort_unstable();
    primitive_precedence.dedup();
    let (predecessors, transitive_precedence) =
        precedence_tables(actions.len(), &primitive_precedence)?;
    let mut initial_tags = source.initial_tags.clone();
    initial_tags.push(None);
    Ok((
        ExecutionGraph {
            id: source.id,
            name: format!("{}::rematerialized", source.name),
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
        },
        repeated_value,
        repeated_action,
    ))
}

#[allow(clippy::too_many_arguments)]
fn rebuild_materialization(
    transaction: &RewriteTransaction,
    source: &MaterializationIr,
    execution: &ExecutionGraph,
    retained_consumer: ActionId,
    rematerialized_consumer: ActionId,
    source_value: ExecValueId,
    repeated_value: ExecValueId,
    repeated_action: ActionId,
) -> Result<MaterializationIr, AppliedRematerializationError> {
    let mut values = Vec::with_capacity(source.values.len() + 1);
    let mut repeated_footprint = None;
    for value in &source.values {
        let content = value.content.ok_or_else(|| {
            AppliedRematerializationError::Materialization(
                "source materialization lacks execution-value binding".to_owned(),
            )
        })?;
        let mut consumers = value.consumers.clone();
        if content == source_value {
            if !consumers.contains(&retained_consumer)
                || !consumers.contains(&rematerialized_consumer)
            {
                return Err(AppliedRematerializationError::Materialization(
                    "selected consumers do not match materialization incidence".to_owned(),
                ));
            }
            consumers.retain(|consumer| *consumer != rematerialized_consumer);
            repeated_footprint = Some(value.footprint.0);
        }
        values.push(MaterializationValueHir {
            id: MaterializationValueHirId(
                u32::try_from(values.len())
                    .map_err(|_| AppliedRematerializationError::ArithmeticOverflow)?,
            ),
            name: value.name.clone(),
            content,
            producer: value.producer,
            consumers,
            footprint_bytes: value.footprint.0,
            source: value.source,
            terminal_retained: value.terminal_retained,
            span: execution.span,
        });
    }
    values.push(MaterializationValueHir {
        id: MaterializationValueHirId(
            u32::try_from(values.len())
                .map_err(|_| AppliedRematerializationError::ArithmeticOverflow)?,
        ),
        name: format!("rematerialized_{}", source_value.0),
        content: repeated_value,
        producer: Some(repeated_action),
        consumers: vec![rematerialized_consumer],
        footprint_bytes: repeated_footprint.ok_or_else(|| {
            AppliedRematerializationError::Materialization(
                "rematerialized value has no declared source materialization".to_owned(),
            )
        })?,
        source: false,
        terminal_retained: false,
        span: execution.span,
    });
    let plan = MaterializationPlanHir {
        id: MaterializationPlanId(0),
        name: format!("{}::{}", source.name, transaction.name()),
        execution: execution.id,
        baseline_bytes: source.baseline.0,
        values,
        span: execution.span,
    };
    MaterializationIr::from_hir(&plan, execution)
        .map_err(|error| AppliedRematerializationError::Materialization(error.to_string()))
}

fn precedence_tables(
    action_count: usize,
    edges: &[(ActionId, ActionId)],
) -> Result<PrecedenceTables, AppliedRematerializationError> {
    let mut predecessors = vec![Vec::new(); action_count];
    let mut transitive = vec![vec![false; action_count]; action_count];
    for (before, after) in edges {
        let before_index = before.0 as usize;
        let after_index = after.0 as usize;
        if before_index >= action_count || after_index >= action_count || before == after {
            return Err(AppliedRematerializationError::InvalidIdentifier(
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
        return Err(AppliedRematerializationError::InvalidIdentifier(
            "rebuilt precedence contains a cycle",
        ));
    }
    Ok((predecessors, transitive))
}

fn action_semantics_fingerprint(execution: &ExecutionGraph, action: ActionId) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.rematerialization.action-semantics/1");
    bytes.field_digest("execution", execution_graph_hash(execution));
    bytes.field_u64("action", u64::from(action.0));
    bytes.finish()
}

fn safety_fingerprint(execution: &ExecutionGraph, safety: &SafetyCertificate) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.rematerialization.safety/1");
    bytes.field_digest("execution", execution_graph_hash(execution));
    bytes.field_u64(
        "states",
        u64::try_from(safety.explored_configurations).unwrap_or(u64::MAX),
    );
    bytes.finish()
}

fn candidate_fingerprint(candidate: &AppliedRematerializationCandidate) -> Digest {
    let execution = execution_graph_hash(&candidate.execution);
    let mut bytes = CanonicalBytes::new(APPLIED_REMATERIALIZATION_SCHEMA);
    bytes.field_digest("source_transaction", candidate.source_transaction);
    bytes.field_u64("repeated_action", u64::from(candidate.repeated_action.0));
    bytes.field_digest("execution", execution);
    bytes.field_digest(
        "materialization",
        materialization_fingerprint(&candidate.materialization, execution),
    );
    bytes.field_digest("dataflow", dataflow_graph_fingerprint(&candidate.dataflow));
    bytes.field_digest(
        "source_action_semantics",
        candidate.substitution.source_action_semantics,
    );
    bytes.field_digest(
        "repeated_action_semantics",
        candidate.substitution.repeated_action_semantics,
    );
    bytes.field_digest(
        "safety_certificate",
        candidate.substitution.transformed_safety_certificate,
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
        execution: ExecutionGraph,
        materialization: MaterializationIr,
        dataflow: DataflowGraph,
        transaction: RewriteTransaction,
    }

    fn fixture() -> Fixture {
        let source = include_str!("../../../examples/rematerialization_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "rematerialization_values")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let action = |name: &str| {
            dataflow
                .actions
                .iter()
                .find(|action| action.name == name)
                .unwrap()
                .id
        };
        let value = dataflow
            .containers
            .iter()
            .find(|container| container.name == "ex_a")
            .unwrap()
            .id;
        let transaction = crate::propose_rematerialization_transaction(
            "repeat producer for right",
            &dataflow,
            action("Producer"),
            action("Left"),
            action("Right"),
            value,
        )
        .unwrap();
        Fixture {
            semantics,
            execution,
            materialization,
            dataflow,
            transaction,
        }
    }

    #[test]
    fn rematerialization_repeats_pure_relu_and_certifies_substitution() {
        let fixture = fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let candidate = apply_rematerialization(
            &fixture.transaction,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
        assert_eq!(candidate.execution().actions.len(), 5);
        assert_eq!(candidate.materialization().values.len(), 5);
        assert!(candidate.substitution().exact_substitution);
        assert_eq!(
            candidate
                .execution()
                .action(candidate.repeated_action())
                .unwrap()
                .semantics
                .registered_rule,
            RegisteredExecutionRule::RematerializedReference
        );
        assert!(candidate
            .semantics()
            .checked_action_summaries
            .iter()
            .any(|summary| matches!(
                summary,
                ritl_proof::CheckedActionSummary::RematerializedReference { .. }
            )));
        audit_applied_rematerialization_candidate(
            &candidate,
            &fixture.transaction,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
    }

    #[test]
    fn rematerialization_candidate_audit_rejects_tampering() {
        let fixture = fixture();
        let target = fixture.semantics.graph(fixture.execution.target).unwrap();
        let mut candidate = apply_rematerialization(
            &fixture.transaction,
            &fixture.execution,
            &fixture.materialization,
            &fixture.dataflow,
            target,
        )
        .unwrap();
        candidate.id = Digest::ZERO;
        assert_eq!(
            audit_applied_rematerialization_candidate(
                &candidate,
                &fixture.transaction,
                &fixture.execution,
                &fixture.materialization,
                &fixture.dataflow,
                target,
            ),
            Err(AppliedRematerializationError::StaleCandidate)
        );
    }
}
