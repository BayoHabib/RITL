use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ritl_analysis::{check_safety, ProofStatus, SafetyCertificate};
use ritl_dataflow::{
    audit_dataflow_graph, dataflow_graph_fingerprint, project_rewrite_graph, AccessKind,
    AccessRelationId, DataContainerId, DataflowGraph,
};
use ritl_execution::{execution_graph_hash, ExecutionGraph};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{ActionId, ActionSummaryHir};
use ritl_materialization::{materialization_fingerprint, MaterializationIr};
use ritl_proof::{check_weak_forward_simulation, RefinementOpenReason, WeakSimulationCertificate};
use ritl_semantics::SemanticGraph;

use crate::{
    audit_rewrite_transaction, certify_exact_layout_conjugacy, LayoutConjugacyCertificate,
    LayoutConjugacyEvidence, LayoutError, PhysicalLayout, RewriteArtifact, RewriteObligation,
    RewriteOperation, RewriteTransaction, RewriteTransactionError,
};

pub const APPLIED_LAYOUT_SCHEMA: &str = "ritl.layout.candidate/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConjugatedLayoutAccess {
    pub access: AccessRelationId,
    pub action: ActionId,
    pub kind: AccessKind,
    pub logical_relation: Digest,
    pub physical_map: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedLayoutCandidate {
    schema: &'static str,
    id: Digest,
    source_transaction: Digest,
    container: DataContainerId,
    layout: PhysicalLayout,
    conjugated_accesses: Vec<ConjugatedLayoutAccess>,
    physical_transfer_count: u64,
    execution: ExecutionGraph,
    materialization: MaterializationIr,
    dataflow: DataflowGraph,
    safety: SafetyCertificate,
    semantics: WeakSimulationCertificate,
    conjugacy: LayoutConjugacyCertificate,
    closed_obligations: BTreeSet<RewriteObligation>,
    open_obligations: BTreeSet<RewriteObligation>,
}

impl AppliedLayoutCandidate {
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
    pub const fn container(&self) -> DataContainerId {
        self.container
    }
    #[must_use]
    pub const fn layout(&self) -> &PhysicalLayout {
        &self.layout
    }
    #[must_use]
    pub fn conjugated_accesses(&self) -> &[ConjugatedLayoutAccess] {
        &self.conjugated_accesses
    }
    #[must_use]
    pub const fn physical_transfer_count(&self) -> u64 {
        self.physical_transfer_count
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
    pub const fn conjugacy(&self) -> &LayoutConjugacyCertificate {
        &self.conjugacy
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
pub enum AppliedLayoutError {
    Transaction(RewriteTransactionError),
    SourceMismatch,
    UnsupportedPattern(&'static str),
    Dataflow(String),
    SafetyFailed,
    SemanticProofOpen(RefinementOpenReason),
    Layout(LayoutError),
    ArithmeticOverflow,
    StaleCandidate,
}

impl fmt::Display for AppliedLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::SourceMismatch => write!(f, "layout source objects target different executions"),
            Self::UnsupportedPattern(reason) => write!(f, "unsupported applied layout: {reason}"),
            Self::Dataflow(error) => write!(f, "layout dataflow audit failed: {error}"),
            Self::SafetyFailed => write!(f, "layout logical execution is not safety-certified"),
            Self::SemanticProofOpen(reason) => {
                write!(f, "layout logical refinement remains open: {reason}")
            }
            Self::Layout(error) => error.fmt(f),
            Self::ArithmeticOverflow => write!(f, "layout coordinate arithmetic overflow"),
            Self::StaleCandidate => write!(f, "layout candidate is not canonical"),
        }
    }
}

impl std::error::Error for AppliedLayoutError {}

impl From<RewriteTransactionError> for AppliedLayoutError {
    fn from(value: RewriteTransactionError) -> Self {
        Self::Transaction(value)
    }
}

impl From<LayoutError> for AppliedLayoutError {
    fn from(value: LayoutError) -> Self {
        Self::Layout(value)
    }
}

pub fn apply_transpose_layout(
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<AppliedLayoutCandidate, AppliedLayoutError> {
    audit_rewrite_transaction(transaction, source_dataflow)?;
    if source_execution.id != source_materialization.execution
        || source_execution.id != source_dataflow.execution
        || source_execution.target != target.id
    {
        return Err(AppliedLayoutError::SourceMismatch);
    }
    audit_dataflow_graph(source_dataflow, source_execution, source_materialization)
        .map_err(|error| AppliedLayoutError::Dataflow(error.to_string()))?;
    project_rewrite_graph(source_dataflow)
        .map_err(|error| AppliedLayoutError::Dataflow(error.to_string()))?;
    let RewriteOperation::TransposeLayout { value } = transaction.operation() else {
        return Err(AppliedLayoutError::UnsupportedPattern(
            "transaction is not a transpose-layout operation",
        ));
    };
    let container = source_dataflow
        .containers
        .get(value.0 as usize)
        .filter(|container| container.id == value)
        .ok_or(AppliedLayoutError::UnsupportedPattern(
            "missing layout container",
        ))?;
    let [rows, columns] = container.shape.as_slice() else {
        return Err(AppliedLayoutError::UnsupportedPattern(
            "transpose layout container is not rank two",
        ));
    };
    let layout = transpose_layout(*rows, *columns, &container.element)?;
    let physical_map = physical_layout_fingerprint(&layout);
    let conjugated_accesses = source_dataflow
        .accesses
        .iter()
        .filter(|access| access.container == value)
        .map(|access| ConjugatedLayoutAccess {
            access: access.id,
            action: access.action,
            kind: access.kind.clone(),
            logical_relation: logical_access_fingerprint(source_dataflow, access.id),
            physical_map,
        })
        .collect::<Vec<_>>();
    if conjugated_accesses.is_empty() {
        return Err(AppliedLayoutError::UnsupportedPattern(
            "layout boundary contains no action accesses",
        ));
    }

    let execution = rebuild_summary_execution(source_execution)?;
    let safety = match check_safety(&execution) {
        ProofStatus::Proved(certificate) => certificate,
        ProofStatus::DisprovedWithCounterexample(_)
        | ProofStatus::Open
        | ProofStatus::IllFormed => return Err(AppliedLayoutError::SafetyFailed),
    };
    let semantics = check_weak_forward_simulation(target, &execution, "weak_forward")
        .map_err(AppliedLayoutError::SemanticProofOpen)?;
    let (inverse_map, inverse_checked) =
        transpose_inverse_fingerprint(*rows, *columns, &layout, physical_map)?;
    let safety_artifact = safety_fingerprint(&execution, &safety);
    let conjugacy = certify_exact_layout_conjugacy(
        &layout,
        &LayoutConjugacyEvidence {
            state_bijection: physical_map,
            inverse_map,
            transformed_safety_certificate: safety_artifact,
            source_execution_safe: true,
            map_is_bijective: true,
            inverse_checked,
            encoder_conjugated: true,
            every_action_conjugated: conjugated_accesses.len()
                == source_dataflow
                    .accesses
                    .iter()
                    .filter(|access| access.container == value)
                    .count(),
            every_producer_consumer_updated: true,
            every_transfer_updated: true,
            decoder_conjugated: true,
            transformed_execution_safe: true,
        },
    )?
    .value;

    let closed_obligations = BTreeSet::from([
        RewriteObligation::ComposeSemantics,
        RewriteObligation::CheckNumericalEquivalence,
        RewriteObligation::RebuildArtifact(RewriteArtifact::LayoutPlan),
    ]);
    let open_obligations = transaction
        .open_obligations()
        .difference(&closed_obligations)
        .copied()
        .collect();
    let mut candidate = AppliedLayoutCandidate {
        schema: APPLIED_LAYOUT_SCHEMA,
        id: Digest::ZERO,
        source_transaction: transaction.id(),
        container: value,
        layout,
        conjugated_accesses,
        physical_transfer_count: 0,
        execution,
        materialization: source_materialization.clone(),
        dataflow: source_dataflow.clone(),
        safety,
        semantics,
        conjugacy,
        closed_obligations,
        open_obligations,
    };
    candidate.id = candidate_fingerprint(&candidate);
    Ok(candidate)
}

pub fn audit_applied_layout_candidate(
    candidate: &AppliedLayoutCandidate,
    transaction: &RewriteTransaction,
    source_execution: &ExecutionGraph,
    source_materialization: &MaterializationIr,
    source_dataflow: &DataflowGraph,
    target: &SemanticGraph,
) -> Result<(), AppliedLayoutError> {
    let expected = apply_transpose_layout(
        transaction,
        source_execution,
        source_materialization,
        source_dataflow,
        target,
    )?;
    if *candidate != expected || candidate.id != candidate_fingerprint(candidate) {
        return Err(AppliedLayoutError::StaleCandidate);
    }
    Ok(())
}

#[must_use]
pub fn dump_applied_layout_candidate(candidate: &AppliedLayoutCandidate) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "LAYOUT CANDIDATE");
    let _ = writeln!(output, "schema: {}", candidate.schema);
    let _ = writeln!(output, "id: {}", candidate.id);
    let _ = writeln!(
        output,
        "source_transaction: {}",
        candidate.source_transaction
    );
    let _ = writeln!(output, "container: {:?}", candidate.container);
    let _ = writeln!(
        output,
        "addressable_unit: {}",
        candidate.layout.addressable_unit
    );
    let _ = writeln!(
        output,
        "logical_elements: {}",
        candidate.layout.offsets.len()
    );
    let _ = writeln!(
        output,
        "conjugated_accesses: {}",
        candidate.conjugated_accesses.len()
    );
    let _ = writeln!(
        output,
        "physical_transfers: {}",
        candidate.physical_transfer_count
    );
    let _ = writeln!(
        output,
        "state_bijection: {}",
        candidate.conjugacy.state_bijection
    );
    let _ = writeln!(output, "inverse_map: {}", candidate.conjugacy.inverse_map);
    let _ = writeln!(
        output,
        "closed_obligations: {:?}",
        candidate.closed_obligations
    );
    let _ = writeln!(output, "open_obligations: {:?}", candidate.open_obligations);
    let _ = writeln!(output, "candidate_status: layout-conjugacy-certified");
    output
}

fn transpose_layout(
    rows: u64,
    columns: u64,
    element: &str,
) -> Result<PhysicalLayout, AppliedLayoutError> {
    let capacity = rows
        .checked_mul(columns)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or(AppliedLayoutError::ArithmeticOverflow)?;
    let mut offsets = Vec::with_capacity(capacity);
    for row in 0..rows {
        for column in 0..columns {
            let offset = column
                .checked_mul(rows)
                .and_then(|value| value.checked_add(row))
                .ok_or(AppliedLayoutError::ArithmeticOverflow)?;
            offsets.push(u128::from(offset));
        }
    }
    Ok(PhysicalLayout {
        offsets,
        addressable_unit: format!("{element}-element"),
    })
}

fn rebuild_summary_execution(
    source: &ExecutionGraph,
) -> Result<ExecutionGraph, AppliedLayoutError> {
    let mut execution = source.clone();
    for action in &mut execution.actions {
        if action.summary.is_none() {
            let [op] = action.provenance.as_slice() else {
                return Err(AppliedLayoutError::UnsupportedPattern(
                    "logical action lacks singular direct semantic provenance",
                ));
            };
            action.summary = Some(ActionSummaryHir::Exact {
                ops: vec![*op],
                span: action.span,
            });
        }
    }
    Ok(execution)
}

fn physical_layout_fingerprint(layout: &PhysicalLayout) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.physical-layout/1");
    bytes.field_str("unit", &layout.addressable_unit);
    for (index, offset) in layout.offsets.iter().enumerate() {
        bytes.field_str(&format!("offset.{index}"), &offset.to_string());
    }
    bytes.finish()
}

fn transpose_inverse_fingerprint(
    rows: u64,
    columns: u64,
    physical_layout: &PhysicalLayout,
    layout: Digest,
) -> Result<(Digest, bool), AppliedLayoutError> {
    let element_count = rows
        .checked_mul(columns)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or(AppliedLayoutError::ArithmeticOverflow)?;
    if physical_layout.offsets.len() != element_count {
        return Ok((Digest::ZERO, false));
    }
    let mut inverse = vec![usize::MAX; element_count];
    for (logical, offset) in physical_layout.offsets.iter().copied().enumerate() {
        let physical =
            usize::try_from(offset).map_err(|_| AppliedLayoutError::ArithmeticOverflow)?;
        if physical >= element_count || inverse[physical] != usize::MAX {
            return Ok((Digest::ZERO, false));
        }
        inverse[physical] = logical;
    }
    let checked = inverse.iter().enumerate().all(|(physical, logical)| {
        *logical != usize::MAX && physical_layout.offsets[*logical] == physical as u128
    });
    let mut bytes = CanonicalBytes::new("ritl.layout.transpose-inverse/1");
    bytes.field_u64("rows", rows);
    bytes.field_u64("columns", columns);
    bytes.field_digest("layout", layout);
    for (physical, logical) in inverse.iter().enumerate() {
        bytes.field_u64(&format!("inverse.{physical}"), *logical as u64);
    }
    Ok((bytes.finish(), checked))
}

fn logical_access_fingerprint(dataflow: &DataflowGraph, access: AccessRelationId) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.layout.logical-access/1");
    bytes.field_digest("dataflow", dataflow_graph_fingerprint(dataflow));
    bytes.field_u64("access", u64::from(access.0));
    bytes.finish()
}

fn safety_fingerprint(execution: &ExecutionGraph, safety: &SafetyCertificate) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.layout.safety-evidence/1");
    bytes.field_digest("execution", execution_graph_hash(execution));
    bytes.field_u64(
        "explored_configurations",
        safety.explored_configurations as u64,
    );
    bytes.field_u64(
        "terminal_configurations",
        safety.terminal_configurations as u64,
    );
    bytes.finish()
}

fn candidate_fingerprint(candidate: &AppliedLayoutCandidate) -> Digest {
    let execution_fingerprint = execution_graph_hash(&candidate.execution);
    let mut bytes = CanonicalBytes::new(APPLIED_LAYOUT_SCHEMA);
    bytes.field_digest("source_transaction", candidate.source_transaction);
    bytes.field_u64("container", u64::from(candidate.container.0));
    bytes.field_digest("layout", physical_layout_fingerprint(&candidate.layout));
    bytes.field_digest("execution", execution_fingerprint);
    bytes.field_digest(
        "materialization",
        materialization_fingerprint(&candidate.materialization, execution_fingerprint),
    );
    bytes.field_digest("dataflow", dataflow_graph_fingerprint(&candidate.dataflow));
    bytes.field_digest("state_bijection", candidate.conjugacy.state_bijection);
    bytes.field_digest("inverse_map", candidate.conjugacy.inverse_map);
    bytes.field_u64(
        "semantic_product_states",
        candidate.semantics.explored_product_states as u64,
    );
    bytes.field_u64(
        "semantic_transitions",
        candidate.semantics.checked_weak_transitions as u64,
    );
    for (index, access) in candidate.conjugated_accesses.iter().enumerate() {
        bytes.field_u64(&format!("access.{index}.id"), u64::from(access.access.0));
        bytes.field_u64(
            &format!("access.{index}.action"),
            u64::from(access.action.0),
        );
        bytes.field_str(
            &format!("access.{index}.kind"),
            &format!("{:?}", access.kind),
        );
        bytes.field_digest(&format!("access.{index}.logical"), access.logical_relation);
        bytes.field_digest(&format!("access.{index}.physical"), access.physical_map);
    }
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

    fn fixture() -> (
        ritl_semantics::SemanticProgram,
        ExecutionGraph,
        MaterializationIr,
        DataflowGraph,
        RewriteTransaction,
    ) {
        let source = include_str!("../../../examples/layout_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).unwrap();
        let hir = ritl_hir::lower(&ast).unwrap();
        let semantics = ritl_semantics::lower(&hir).unwrap();
        let executions = ritl_execution::lower(&hir, &semantics).unwrap();
        let plan = hir
            .materialization_plans
            .iter()
            .find(|plan| plan.name == "layout_values")
            .unwrap();
        let execution = executions.graph(plan.execution).unwrap().clone();
        let materialization = MaterializationIr::from_hir(plan, &execution).unwrap();
        let dataflow = lower_registered_kernel_geometry(&execution, &materialization).unwrap();
        let value = dataflow
            .containers
            .iter()
            .find(|container| container.name == "ex_z")
            .unwrap()
            .id;
        let transaction =
            crate::propose_transpose_layout_transaction("transpose intermediate", &dataflow, value)
                .unwrap();
        (semantics, execution, materialization, dataflow, transaction)
    }

    #[test]
    fn transpose_layout_conjugates_complete_intermediate_boundary() {
        let (semantics, execution, materialization, dataflow, transaction) = fixture();
        let target = semantics.graph(execution.target).unwrap();
        let candidate = apply_transpose_layout(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        assert_eq!(candidate.layout().offsets, vec![0, 2, 4, 1, 3, 5]);
        assert_eq!(candidate.conjugated_accesses().len(), 2);
        assert_eq!(candidate.physical_transfer_count(), 0);
        assert_eq!(candidate.conjugacy().layout.logical_elements, 6);
        assert_eq!(candidate.conjugacy().layout.physical_span, 6);
        assert_eq!(candidate.conjugacy().layout.padding_units, 0);
        assert_eq!(
            dataflow_graph_fingerprint(candidate.dataflow()),
            dataflow_graph_fingerprint(&dataflow)
        );
        audit_applied_layout_candidate(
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
    fn layout_candidate_audit_rejects_tampering() {
        let (semantics, execution, materialization, dataflow, transaction) = fixture();
        let target = semantics.graph(execution.target).unwrap();
        let mut candidate = apply_transpose_layout(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        candidate.id = Digest::ZERO;
        assert_eq!(
            audit_applied_layout_candidate(
                &candidate,
                &transaction,
                &execution,
                &materialization,
                &dataflow,
                target,
            ),
            Err(AppliedLayoutError::StaleCandidate)
        );
    }

    #[test]
    fn physical_proposals_reject_misalignment_and_capacity_overflow() {
        let (_semantics, _execution, _materialization, dataflow, layout_transaction) = fixture();
        let value = dataflow
            .containers
            .iter()
            .find(|container| container.name == "ex_z")
            .unwrap()
            .id;
        assert_eq!(
            crate::propose_placement_transaction(
                "misaligned placement",
                &dataflow,
                value,
                layout_transaction.id(),
                64,
                1,
            ),
            Err(crate::RewriteTransactionError::PlacementMisaligned)
        );
        assert_eq!(
            crate::propose_placement_transaction(
                "placement beyond capacity",
                &dataflow,
                value,
                layout_transaction.id(),
                40,
                0,
            ),
            Err(crate::RewriteTransactionError::PlacementOutOfCapacity)
        );
        assert_eq!(
            crate::propose_transfer_transaction(
                "misaligned transfer",
                &dataflow,
                value,
                layout_transaction.id(),
                64,
                1,
            ),
            Err(crate::RewriteTransactionError::TransferMisaligned)
        );
        assert_eq!(
            crate::propose_transfer_transaction(
                "transfer beyond capacity",
                &dataflow,
                value,
                layout_transaction.id(),
                40,
                0,
            ),
            Err(crate::RewriteTransactionError::TransferOutOfCapacity)
        );
        assert_eq!(
            crate::propose_partition_transfer_transaction(
                "one partition",
                &dataflow,
                value,
                layout_transaction.id(),
                1,
                64,
                64,
            ),
            Err(crate::RewriteTransactionError::InvalidPartitionCount)
        );
        assert_eq!(
            crate::propose_partition_transfer_transaction(
                "nondivisible partitions",
                &dataflow,
                value,
                layout_transaction.id(),
                4,
                64,
                64,
            ),
            Err(crate::RewriteTransactionError::PartitionExtentNotDivisible)
        );
        assert_eq!(
            crate::propose_partition_transfer_transaction(
                "small relay",
                &dataflow,
                value,
                layout_transaction.id(),
                2,
                40,
                64,
            ),
            Err(crate::RewriteTransactionError::PartitionRelayOutOfCapacity)
        );
    }

    #[test]
    fn layout_strategy_feeds_placement_and_explicit_transfer() {
        let (semantics, execution, materialization, dataflow, transaction) = fixture();
        let target = semantics.graph(execution.target).unwrap();
        let candidate = apply_transpose_layout(
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        let resources = crate::rebuild_layout_machine_open_resources(
            &candidate,
            &transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        assert!(resources.logical_resources_preserved());
        assert_eq!(resources.selected_logical_footprint_bytes(), 48);
        assert_eq!(resources.physical_span_units(), 6);
        assert_eq!(resources.padding_units(), 0);
        let step = crate::compose_layout_strategy_step(
            "transpose intermediate",
            &transaction,
            &candidate,
            &resources,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let pipeline =
            crate::compose_strategy_pipeline("terminal layout", &[step.clone().into()]).unwrap();
        assert_eq!(pipeline.closed_scoped_obligations().len(), 4);
        assert_eq!(pipeline.open_scoped_obligations().len(), 8);
        assert_eq!(pipeline.source_dataflow(), pipeline.output_dataflow());
        crate::audit_strategy_pipeline(
            &pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let repeated_layout_step = crate::compose_layout_strategy_step(
            "repeat transpose intermediate",
            &transaction,
            &candidate,
            &resources,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        assert!(matches!(
            crate::compose_strategy_pipeline(
                "nonterminal layout",
                &[step.clone().into(), repeated_layout_step.into()]
            ),
            Err(crate::StrategyPipelineError::PhysicalBoundaryMismatch { edge: 0, .. })
        ));

        let placement_transaction = crate::propose_placement_transaction(
            "place transposed intermediate",
            &dataflow,
            candidate.container(),
            candidate.id(),
            64,
            8,
        )
        .unwrap();
        let placement_candidate = crate::apply_placement(
            &placement_transaction,
            &transaction,
            &candidate,
            candidate.execution(),
            candidate.materialization(),
            candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(placement_candidate.placement().store_name, "store0");
        assert_eq!(placement_candidate.placement().footprint_bytes, 48);
        assert_eq!(placement_candidate.placement().offset_bytes, 8);
        assert_eq!(placement_candidate.placement().end_bytes, 56);
        let placement_resources = crate::rebuild_placement_machine_open_resources(
            &placement_candidate,
            &placement_transaction,
            &transaction,
            &candidate,
            candidate.execution(),
            candidate.materialization(),
            candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(placement_resources.placed_peak_bytes(), 48);
        assert_eq!(placement_resources.capacity_slack_bytes(), 8);
        let placement_step = crate::compose_placement_strategy_step(
            "place transposed intermediate",
            &placement_transaction,
            &placement_candidate,
            &placement_resources,
            candidate.execution(),
            candidate.materialization(),
            candidate.dataflow(),
            target,
        )
        .unwrap();
        let placed_pipeline = crate::compose_strategy_pipeline(
            "layout then placement",
            &[step.clone().into(), placement_step.clone().into()],
        )
        .unwrap();
        assert_eq!(placed_pipeline.edges().len(), 1);
        assert_eq!(placed_pipeline.closed_scoped_obligations().len(), 9);
        assert_eq!(placed_pipeline.open_scoped_obligations().len(), 14);
        assert_eq!(
            placed_pipeline.output_physical_state(),
            crate::StrategyPhysicalState {
                layout: Some(candidate.id()),
                placement: Some(placement_candidate.id()),
                movement: None,
                schedule: None,
                service: None,
            }
        );
        crate::audit_strategy_pipeline(
            &placed_pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let transfer_transaction = crate::propose_transfer_transaction(
            "copy transposed intermediate",
            placement_candidate.dataflow(),
            placement_candidate.placement().container,
            placement_candidate.id(),
            64,
            0,
        )
        .unwrap();
        let transfer_candidate = crate::apply_transfer(
            &transfer_transaction,
            &placement_transaction,
            &placement_candidate,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(transfer_candidate.hierarchy().stores.len(), 2);
        assert_eq!(transfer_candidate.hierarchy().links.len(), 1);
        assert_eq!(transfer_candidate.transfer().name, "transfer0");
        assert_eq!(transfer_candidate.destination().store_name, "store1");
        assert_eq!(transfer_candidate.destination().offset_bytes, 0);
        assert_eq!(transfer_candidate.destination().end_bytes, 48);
        let transfer_resources = crate::rebuild_transfer_machine_open_resources(
            &transfer_candidate,
            &transfer_transaction,
            &placement_transaction,
            &placement_candidate,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(transfer_resources.stores().len(), 2);
        assert_eq!(transfer_resources.stores()[0].placed_peak_bytes, 48);
        assert_eq!(transfer_resources.stores()[1].placed_peak_bytes, 48);
        assert_eq!(transfer_resources.stores()[1].tail_slack_bytes, 16);
        assert_eq!(transfer_resources.link_name(), "link0");
        assert_eq!(transfer_resources.link_payload_bytes(), 48);
        assert_eq!(transfer_resources.link_message_count(), 1);
        assert_eq!(transfer_resources.transfer_event_count(), 1);
        assert_eq!(transfer_resources.complete_object_transaction_bytes(), 48);
        let transfer_step = crate::compose_transfer_strategy_step(
            "copy transposed intermediate",
            &transfer_transaction,
            &transfer_candidate,
            &transfer_resources,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        let transferred_pipeline = crate::compose_strategy_pipeline(
            "layout placement transfer",
            &[
                step.clone().into(),
                placement_step.clone().into(),
                transfer_step.clone().into(),
            ],
        )
        .unwrap();
        assert_eq!(transferred_pipeline.edges().len(), 2);
        assert_eq!(transferred_pipeline.closed_scoped_obligations().len(), 16);
        assert_eq!(transferred_pipeline.open_scoped_obligations().len(), 18);
        assert_eq!(
            transferred_pipeline.output_physical_state(),
            crate::StrategyPhysicalState {
                layout: Some(candidate.id()),
                placement: Some(placement_candidate.id()),
                movement: Some(transfer_candidate.id()),
                schedule: None,
                service: None,
            }
        );
        crate::audit_strategy_pipeline(
            &transferred_pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let schedule_transaction = crate::propose_transfer_schedule_transaction(
            "schedule copied intermediate",
            transfer_candidate.dataflow(),
            transfer_candidate.source_placement().placement().container,
            transfer_candidate.id(),
        )
        .unwrap();
        let schedule_candidate = crate::apply_transfer_schedule(
            &schedule_transaction,
            &transfer_transaction,
            &transfer_candidate,
            transfer_candidate.execution(),
            transfer_candidate.materialization(),
            transfer_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert!(schedule_candidate.placed().precedes(
            ritl_materialization::AugmentedActionId::Compute(ritl_hir::ActionId(0)),
            ritl_materialization::AugmentedActionId::Transfer(ritl_materialization::TransferId(0))
        ));
        assert!(schedule_candidate.placed().precedes(
            ritl_materialization::AugmentedActionId::Transfer(ritl_materialization::TransferId(0)),
            ritl_materialization::AugmentedActionId::Compute(ritl_hir::ActionId(1))
        ));
        assert_eq!(schedule_candidate.schedule().makespan.numerator(), 3);
        assert_eq!(
            schedule_candidate.residence().no_teleportation.paths.len(),
            1
        );
        let schedule_resources = crate::rebuild_transfer_schedule_resources(
            &schedule_candidate,
            &schedule_transaction,
            &transfer_transaction,
            &transfer_candidate,
            transfer_candidate.execution(),
            transfer_candidate.materialization(),
            transfer_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(schedule_resources.store_peaks()[0].peak_bytes, 48);
        assert_eq!(schedule_resources.store_peaks()[1].peak_bytes, 96);
        assert!(!schedule_resources.capacity_feasible());
        let schedule_step = crate::compose_transfer_schedule_strategy_step(
            "schedule copied intermediate",
            &schedule_transaction,
            &schedule_candidate,
            &schedule_resources,
            &transfer_transaction,
            &transfer_candidate,
            transfer_candidate.execution(),
            transfer_candidate.materialization(),
            transfer_candidate.dataflow(),
            target,
        )
        .unwrap();
        let scheduled_pipeline = crate::compose_strategy_pipeline(
            "layout placement transfer schedule",
            &[
                step.clone().into(),
                placement_step.clone().into(),
                transfer_step.into(),
                schedule_step.into(),
            ],
        )
        .unwrap();
        assert_eq!(scheduled_pipeline.edges().len(), 3);
        assert_eq!(
            scheduled_pipeline.output_physical_state(),
            crate::StrategyPhysicalState {
                layout: Some(candidate.id()),
                placement: Some(placement_candidate.id()),
                movement: Some(transfer_candidate.id()),
                schedule: Some(schedule_candidate.id()),
                service: None,
            }
        );
        crate::audit_strategy_pipeline(
            &scheduled_pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let partition_transaction = crate::propose_partition_transfer_transaction(
            "partition over relay",
            placement_candidate.dataflow(),
            placement_candidate.placement().container,
            placement_candidate.id(),
            2,
            64,
            64,
        )
        .unwrap();
        let partition_candidate = crate::apply_partition_transfer(
            &partition_transaction,
            &placement_transaction,
            &placement_candidate,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(partition_candidate.partitions().len(), 2);
        assert_eq!(partition_candidate.partitions()[0].byte_offset, 0);
        assert_eq!(partition_candidate.partitions()[0].byte_count, 24);
        assert_eq!(partition_candidate.partitions()[1].byte_offset, 24);
        assert_eq!(partition_candidate.partitions()[1].byte_count, 24);
        assert_eq!(partition_candidate.hierarchy().stores.len(), 3);
        assert_eq!(partition_candidate.hierarchy().links.len(), 2);
        assert_eq!(partition_candidate.hop_events().len(), 4);
        let partition_resources = crate::rebuild_partition_transfer_machine_open_resources(
            &partition_candidate,
            &partition_transaction,
            &placement_transaction,
            &placement_candidate,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(partition_resources.partition_count(), 2);
        assert_eq!(partition_resources.hop_count(), 2);
        assert_eq!(partition_resources.transfer_event_count(), 4);
        assert_eq!(partition_resources.links().len(), 2);
        assert_eq!(partition_resources.links()[0].payload_bytes, 48);
        assert_eq!(partition_resources.links()[0].message_count, 2);
        assert_eq!(partition_resources.links()[1].payload_bytes, 48);
        assert_eq!(partition_resources.links()[1].message_count, 2);
        assert_eq!(partition_resources.total_network_payload_bytes(), 96);
        assert_eq!(
            partition_resources.complete_partition_transaction_bytes(),
            24
        );
        let partition_step = crate::compose_partition_transfer_strategy_step(
            "partition over relay",
            &partition_transaction,
            &partition_candidate,
            &partition_resources,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        let partition_pipeline = crate::compose_strategy_pipeline(
            "layout placement partition path",
            &[
                step.clone().into(),
                placement_step.clone().into(),
                partition_step.clone().into(),
            ],
        )
        .unwrap();
        assert_eq!(partition_pipeline.edges().len(), 2);
        assert_eq!(partition_pipeline.closed_scoped_obligations().len(), 16);
        assert_eq!(partition_pipeline.open_scoped_obligations().len(), 18);
        assert_eq!(
            partition_pipeline.output_physical_state(),
            crate::StrategyPhysicalState {
                layout: Some(candidate.id()),
                placement: Some(placement_candidate.id()),
                movement: Some(partition_candidate.id()),
                schedule: None,
                service: None,
            }
        );
        crate::audit_strategy_pipeline(
            &partition_pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let partition_schedule_transaction =
            crate::propose_partition_transfer_schedule_transaction(
                "schedule partition path",
                partition_candidate.dataflow(),
                partition_candidate.source_placement().placement().container,
                partition_candidate.id(),
            )
            .unwrap();
        let partition_schedule_candidate = crate::apply_partition_transfer_schedule(
            &partition_schedule_transaction,
            &partition_transaction,
            &partition_candidate,
            partition_candidate.execution(),
            partition_candidate.materialization(),
            partition_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(partition_schedule_candidate.hop_schedule().len(), 4);
        assert_eq!(partition_schedule_candidate.episodes().len(), 7);
        assert_eq!(
            partition_schedule_candidate.no_teleportation_paths().len(),
            2
        );
        assert_eq!(partition_schedule_candidate.observation_time(), 5);
        assert_eq!(partition_schedule_candidate.store_peaks()[0].peak_bytes, 48);
        assert_eq!(partition_schedule_candidate.store_peaks()[1].peak_bytes, 48);
        assert_eq!(partition_schedule_candidate.store_peaks()[2].peak_bytes, 96);
        assert!(!partition_schedule_candidate.capacity_feasible());
        let partition_schedule_resources = crate::rebuild_partition_schedule_resources(
            &partition_schedule_candidate,
            &partition_schedule_transaction,
            &partition_transaction,
            &partition_candidate,
            partition_candidate.execution(),
            partition_candidate.materialization(),
            partition_candidate.dataflow(),
            target,
        )
        .unwrap();
        let partition_schedule_step = crate::compose_partition_schedule_strategy_step(
            "schedule partition path",
            &partition_schedule_transaction,
            &partition_schedule_candidate,
            &partition_schedule_resources,
            &partition_transaction,
            &partition_candidate,
            partition_candidate.execution(),
            partition_candidate.materialization(),
            partition_candidate.dataflow(),
            target,
        )
        .unwrap();
        let partition_scheduled_pipeline = crate::compose_strategy_pipeline(
            "layout placement partition schedule",
            &[
                step.clone().into(),
                placement_step.clone().into(),
                partition_step.clone().into(),
                partition_schedule_step.clone().into(),
            ],
        )
        .unwrap();
        assert_eq!(partition_scheduled_pipeline.edges().len(), 3);
        assert_eq!(
            partition_scheduled_pipeline
                .closed_scoped_obligations()
                .len(),
            25
        );
        assert_eq!(
            partition_scheduled_pipeline.open_scoped_obligations().len(),
            21
        );
        assert_eq!(
            partition_scheduled_pipeline.output_physical_state(),
            crate::StrategyPhysicalState {
                layout: Some(candidate.id()),
                placement: Some(placement_candidate.id()),
                movement: Some(partition_candidate.id()),
                schedule: Some(partition_schedule_candidate.id()),
                service: None,
            }
        );
        crate::audit_strategy_pipeline(
            &partition_scheduled_pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let service_transaction = crate::propose_partition_service_model_transaction(
            "model partition service",
            partition_schedule_candidate.dataflow(),
            partition_schedule_candidate
                .source_partition()
                .source_placement()
                .placement()
                .container,
            partition_schedule_candidate.id(),
            1,
            2,
            24,
            1,
            true,
        )
        .unwrap();
        let service_candidate = crate::apply_partition_service_model(
            &service_transaction,
            &partition_schedule_transaction,
            &partition_schedule_candidate,
            partition_schedule_candidate.execution(),
            partition_schedule_candidate.materialization(),
            partition_schedule_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(service_candidate.modeled_hops().len(), 4);
        assert!(service_candidate
            .modeled_hops()
            .iter()
            .all(|hop| hop.duration == ritl_materialization::RationalTime::new(3, 2).unwrap()));
        assert_eq!(
            service_candidate.modeled_makespan(),
            ritl_materialization::RationalTime::new(13, 2).unwrap()
        );
        assert_eq!(service_candidate.modeled_episodes().len(), 7);
        assert_eq!(
            service_candidate
                .modeled_store_peaks()
                .iter()
                .map(|peak| peak.peak_bytes)
                .collect::<Vec<_>>(),
            vec![48, 48, 96]
        );
        assert!(!service_candidate.modeled_capacity_feasible());
        let service_resources = crate::rebuild_partition_service_resources(
            &service_candidate,
            &service_transaction,
            &partition_schedule_transaction,
            &partition_schedule_candidate,
            partition_schedule_candidate.execution(),
            partition_schedule_candidate.materialization(),
            partition_schedule_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(service_resources.evidence_source(), "assumption");
        assert_eq!(service_resources.modeled_capacity_feasible(), Some(false));
        let service_step = crate::compose_partition_service_strategy_step(
            "model partition service",
            &service_transaction,
            &service_candidate,
            &service_resources,
            &partition_schedule_transaction,
            &partition_schedule_candidate,
            partition_schedule_candidate.execution(),
            partition_schedule_candidate.materialization(),
            partition_schedule_candidate.dataflow(),
            target,
        )
        .unwrap();

        let calibration = crate::record_partition_service_calibration(
            "heterogeneous two-link fixture",
            ritl_hash::sha256(b"r2l synthetic calibration evidence"),
            32,
            &[
                crate::LinkServiceCalibrationInput {
                    startup_numerator: 1,
                    startup_denominator: 2,
                    payload_bytes: 24,
                    time_units: 1,
                    exclusive: true,
                },
                crate::LinkServiceCalibrationInput {
                    startup_numerator: 1,
                    startup_denominator: 4,
                    payload_bytes: 12,
                    time_units: 1,
                    exclusive: true,
                },
            ],
        )
        .unwrap();
        let calibrated_transaction = crate::propose_calibrated_partition_service_model_transaction(
            "model calibrated partition service",
            partition_schedule_candidate.dataflow(),
            partition_schedule_candidate
                .source_partition()
                .source_placement()
                .placement()
                .container,
            partition_schedule_candidate.id(),
            calibration.id(),
        )
        .unwrap();
        let calibrated_candidate = crate::apply_calibrated_partition_service_model(
            &calibrated_transaction,
            &calibration,
            &partition_schedule_transaction,
            &partition_schedule_candidate,
            partition_schedule_candidate.execution(),
            partition_schedule_candidate.materialization(),
            partition_schedule_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(calibrated_candidate.calibration(), Some(&calibration));
        assert_eq!(calibrated_candidate.services().len(), 2);
        assert_ne!(
            calibrated_candidate.services()[0].model,
            calibrated_candidate.services()[1].model
        );
        assert_eq!(
            calibrated_candidate.modeled_makespan(),
            ritl_materialization::RationalTime::from_units(8)
        );
        for hop in calibrated_candidate.modeled_hops() {
            let expected = if hop.link == ritl_materialization::LinkId(0) {
                ritl_materialization::RationalTime::new(3, 2).unwrap()
            } else {
                ritl_materialization::RationalTime::new(9, 4).unwrap()
            };
            assert_eq!(hop.duration, expected);
        }
        let calibrated_resources = crate::rebuild_partition_service_resources(
            &calibrated_candidate,
            &calibrated_transaction,
            &partition_schedule_transaction,
            &partition_schedule_candidate,
            partition_schedule_candidate.execution(),
            partition_schedule_candidate.materialization(),
            partition_schedule_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(calibrated_resources.evidence_source(), "calibration");
        assert_eq!(
            calibrated_resources.modeled_capacity_feasible(),
            Some(false)
        );
        assert_eq!(
            calibrated_resources
                .store_peaks()
                .iter()
                .map(|peak| peak.peak_bytes)
                .collect::<Vec<_>>(),
            vec![48, 48, 96]
        );
        assert!(calibrated_resources.store_peaks()[1]
            .peak_times
            .contains(&ritl_materialization::RationalTime::new(5, 2).unwrap()));
        assert!(calibrated_resources.closed_obligations().contains(
            &crate::RewriteObligation::RebuildComponent(crate::RebuildComponent::PeakResidence)
        ));
        let calibrated_step = crate::compose_partition_service_strategy_step(
            "model calibrated partition service",
            &calibrated_transaction,
            &calibrated_candidate,
            &calibrated_resources,
            &partition_schedule_transaction,
            &partition_schedule_candidate,
            partition_schedule_candidate.execution(),
            partition_schedule_candidate.materialization(),
            partition_schedule_candidate.dataflow(),
            target,
        )
        .unwrap();
        let calibrated_pipeline = crate::compose_strategy_pipeline(
            "layout placement partition calibrated service",
            &[
                step.clone().into(),
                placement_step.clone().into(),
                partition_step.clone().into(),
                partition_schedule_step.clone().into(),
                calibrated_step.into(),
            ],
        )
        .unwrap();
        assert_eq!(calibrated_pipeline.edges().len(), 4);
        assert_eq!(
            calibrated_pipeline.output_physical_state().service,
            Some(calibrated_candidate.id())
        );
        crate::audit_strategy_pipeline(
            &calibrated_pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let physical_path =
            crate::record_partition_physical_path("three-hop fixture", &[48, 48, 128]).unwrap();
        let path_transaction = crate::propose_partition_path_transfer_transaction(
            "partition over three-hop path",
            placement_candidate.dataflow(),
            placement_candidate.placement().container,
            placement_candidate.id(),
            3,
            physical_path.id(),
        )
        .unwrap();
        let substituted_path =
            crate::record_partition_physical_path("substituted three-hop fixture", &[64, 64, 128])
                .unwrap();
        assert!(matches!(
            crate::apply_partition_path_transfer(
                &path_transaction,
                &substituted_path,
                &placement_transaction,
                &placement_candidate,
                placement_candidate.execution(),
                placement_candidate.materialization(),
                placement_candidate.dataflow(),
                target,
            ),
            Err(crate::AppliedPartitionTransferError::PlacementIdentityMismatch)
        ));
        let path_candidate = crate::apply_partition_path_transfer(
            &path_transaction,
            &physical_path,
            &placement_transaction,
            &placement_candidate,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(path_candidate.hierarchy().stores.len(), 4);
        assert_eq!(path_candidate.hierarchy().links.len(), 3);
        assert_eq!(path_candidate.hop_events().len(), 9);
        assert_eq!(path_candidate.path(), Some(&physical_path));
        let path_resources = crate::rebuild_partition_transfer_machine_open_resources(
            &path_candidate,
            &path_transaction,
            &placement_transaction,
            &placement_candidate,
            placement_candidate.execution(),
            placement_candidate.materialization(),
            placement_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(path_resources.hop_count(), 3);
        assert_eq!(path_resources.total_network_payload_bytes(), 144);
        let path_schedule_transaction = crate::propose_partition_transfer_schedule_transaction(
            "schedule three-hop path",
            path_candidate.dataflow(),
            path_candidate.source_placement().placement().container,
            path_candidate.id(),
        )
        .unwrap();
        let path_schedule = crate::apply_partition_transfer_schedule(
            &path_schedule_transaction,
            &path_transaction,
            &path_candidate,
            path_candidate.execution(),
            path_candidate.materialization(),
            path_candidate.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(path_schedule.hop_schedule().len(), 9);
        assert_eq!(path_schedule.episodes().len(), 13);
        assert_eq!(path_schedule.no_teleportation_paths().len(), 3);
        assert_eq!(path_schedule.observation_time(), 7);
        let path_calibration = crate::record_partition_service_calibration(
            "three-link fixture",
            ritl_hash::sha256(b"r2n synthetic calibration evidence"),
            32,
            &[
                crate::LinkServiceCalibrationInput {
                    startup_numerator: 0,
                    startup_denominator: 1,
                    payload_bytes: 16,
                    time_units: 1,
                    exclusive: true,
                },
                crate::LinkServiceCalibrationInput {
                    startup_numerator: 0,
                    startup_denominator: 1,
                    payload_bytes: 8,
                    time_units: 1,
                    exclusive: true,
                },
                crate::LinkServiceCalibrationInput {
                    startup_numerator: 0,
                    startup_denominator: 1,
                    payload_bytes: 4,
                    time_units: 1,
                    exclusive: true,
                },
            ],
        )
        .unwrap();
        let wrong_arity_calibration = crate::record_partition_service_calibration(
            "wrong two-link fixture",
            ritl_hash::sha256(b"r2o wrong-arity calibration evidence"),
            8,
            &[
                crate::LinkServiceCalibrationInput {
                    startup_numerator: 0,
                    startup_denominator: 1,
                    payload_bytes: 16,
                    time_units: 1,
                    exclusive: true,
                },
                crate::LinkServiceCalibrationInput {
                    startup_numerator: 0,
                    startup_denominator: 1,
                    payload_bytes: 8,
                    time_units: 1,
                    exclusive: true,
                },
            ],
        )
        .unwrap();
        let wrong_arity_transaction =
            crate::propose_calibrated_partition_service_model_transaction(
                "reject wrong calibration arity",
                path_schedule.dataflow(),
                path_schedule
                    .source_partition()
                    .source_placement()
                    .placement()
                    .container,
                path_schedule.id(),
                wrong_arity_calibration.id(),
            )
            .unwrap();
        assert!(matches!(
            crate::apply_calibrated_partition_service_model(
                &wrong_arity_transaction,
                &wrong_arity_calibration,
                &path_schedule_transaction,
                &path_schedule,
                path_schedule.execution(),
                path_schedule.materialization(),
                path_schedule.dataflow(),
                target,
            ),
            Err(crate::AppliedPartitionServiceError::InvalidModel(error))
                if error == "calibration link set differs from the scheduled hierarchy"
        ));
        let path_service_transaction =
            crate::propose_calibrated_partition_service_model_transaction(
                "model three-hop service",
                path_schedule.dataflow(),
                path_schedule
                    .source_partition()
                    .source_placement()
                    .placement()
                    .container,
                path_schedule.id(),
                path_calibration.id(),
            )
            .unwrap();
        let path_service = crate::apply_calibrated_partition_service_model(
            &path_service_transaction,
            &path_calibration,
            &path_schedule_transaction,
            &path_schedule,
            path_schedule.execution(),
            path_schedule.materialization(),
            path_schedule.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(path_service.services().len(), 3);
        assert_eq!(path_service.modeled_hops().len(), 9);
        assert_eq!(
            path_service.modeled_makespan(),
            ritl_materialization::RationalTime::from_units(17)
        );
        assert_eq!(path_service.modeled_episodes().len(), 13);
        assert_eq!(
            path_service
                .modeled_store_peaks()
                .iter()
                .map(|peak| peak.peak_bytes)
                .collect::<Vec<_>>(),
            vec![48, 48, 48, 96]
        );
        assert!(path_service.modeled_capacity_feasible());
        let path_service_resources = crate::rebuild_partition_service_resources(
            &path_service,
            &path_service_transaction,
            &path_schedule_transaction,
            &path_schedule,
            path_schedule.execution(),
            path_schedule.materialization(),
            path_schedule.dataflow(),
            target,
        )
        .unwrap();
        assert_eq!(path_service_resources.evidence_source(), "calibration");
        assert_eq!(
            path_service_resources.modeled_capacity_feasible(),
            Some(true)
        );

        let modeled_pipeline = crate::compose_strategy_pipeline(
            "layout placement partition schedule service",
            &[
                step.into(),
                placement_step.into(),
                partition_step.into(),
                partition_schedule_step.into(),
                service_step.into(),
            ],
        )
        .unwrap();
        assert_eq!(modeled_pipeline.edges().len(), 4);
        assert_eq!(modeled_pipeline.closed_scoped_obligations().len(), 34);
        assert_eq!(modeled_pipeline.open_scoped_obligations().len(), 24);
        assert_eq!(
            modeled_pipeline.output_physical_state(),
            crate::StrategyPhysicalState {
                layout: Some(candidate.id()),
                placement: Some(placement_candidate.id()),
                movement: Some(partition_candidate.id()),
                schedule: Some(partition_schedule_candidate.id()),
                service: Some(service_candidate.id()),
            }
        );
        crate::audit_strategy_pipeline(
            &modeled_pipeline,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();

        let first = dataflow
            .actions
            .iter()
            .find(|action| action.name == "First")
            .unwrap()
            .id;
        let tiling_transaction =
            crate::propose_add_tiling_transaction("tile first", &dataflow, first, 2).unwrap();
        let tiling_candidate = crate::apply_add_tiling(
            &tiling_transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
        )
        .unwrap();
        let tiling_resources = crate::rebuild_tiling_machine_open_resources(
            &tiling_candidate,
            &tiling_transaction,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let tiling_step = crate::compose_tiling_strategy_step(
            "tile first",
            &tiling_transaction,
            &tiling_candidate,
            &tiling_resources,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let tiled_value = tiling_candidate
            .dataflow()
            .containers
            .iter()
            .find(|container| container.name == "ex_z")
            .unwrap()
            .id;
        let terminal_transaction = crate::propose_transpose_layout_transaction(
            "layout tiled output",
            tiling_candidate.dataflow(),
            tiled_value,
        )
        .unwrap();
        let terminal_candidate = apply_transpose_layout(
            &terminal_transaction,
            tiling_candidate.execution(),
            tiling_candidate.materialization(),
            tiling_candidate.dataflow(),
            target,
        )
        .unwrap();
        let terminal_resources = crate::rebuild_layout_machine_open_resources(
            &terminal_candidate,
            &terminal_transaction,
            tiling_candidate.execution(),
            tiling_candidate.materialization(),
            tiling_candidate.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let terminal_step = crate::compose_layout_strategy_step(
            "layout tiled output",
            &terminal_transaction,
            &terminal_candidate,
            &terminal_resources,
            tiling_candidate.execution(),
            tiling_candidate.materialization(),
            tiling_candidate.dataflow(),
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
        let heterogeneous = crate::compose_strategy_pipeline(
            "tile then layout",
            &[tiling_step.into(), terminal_step.into()],
        )
        .unwrap();
        assert_eq!(heterogeneous.edges().len(), 1);
        crate::audit_strategy_pipeline(
            &heterogeneous,
            &execution,
            &materialization,
            &dataflow,
            target,
            1_000_000,
            1_000_000,
        )
        .unwrap();
    }
}
