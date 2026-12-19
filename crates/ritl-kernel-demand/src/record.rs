use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use ritl_analysis::{EvidenceSource, MathematicalStatus};
use ritl_hash::{sha256, CanonicalBytes, Digest};

use crate::BoundaryDirection;

pub const CHAPTER_6_COMPLETE_REVISION: &str = "1.9";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AugmentedActionKind {
    Primitive,
    Reserve,
    Release,
    BoundaryEvent,
    Observation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AugmentedAction {
    pub id: Digest,
    pub name: String,
    pub kind: AugmentedActionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelPrecedenceEdge {
    pub before: Digest,
    pub after: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimitiveCoordinate {
    pub name: String,
    pub unit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TensorElementWidth {
    pub tensor: Digest,
    pub bytes: u128,
}

/// Definition 6.4. The contract fixes primitive coordinates and logical carried widths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelAccountingContract {
    pub artifact: Digest,
    pub primitive_alphabet: Vec<PrimitiveCoordinate>,
    pub logical_element_widths: Vec<TensorElementWidth>,
    pub convention: String,
    pub provenance: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedActionDemand {
    pub action: Digest,
    pub coordinates: BTreeMap<String, u128>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawAllocation {
    pub id: Digest,
    pub name: String,
    pub abstract_store: Digest,
    pub size_bytes: u128,
    pub reserve_action: Digest,
    pub release_action: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReservationWitness {
    pub id: Digest,
    pub simultaneous_allocations: Vec<Digest>,
    pub proof_artifact: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundaryElementCopies {
    pub tensor: Digest,
    pub element_index: u128,
    pub multiplicity: u128,
}

/// Definition 6.11. This is logical grouping, not a physical transaction claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredBoundaryEvent {
    pub id: Digest,
    pub name: String,
    pub boundary: Digest,
    pub direction: BoundaryDirection,
    pub padding_bytes: u128,
    pub carried_elements: Vec<BoundaryElementCopies>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbstractBoundaryLedger {
    pub boundary: Digest,
    pub events: Vec<DeclaredBoundaryEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredMode {
    pub name: String,
    pub proof_artifact: Digest,
}

/// One field of `Cert_K,pi` from Definition 6.5.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantitativeFieldCertificate {
    pub field: String,
    pub status: MathematicalStatus,
    pub unit: String,
    pub hypotheses: Vec<Digest>,
    pub witnesses: Vec<Digest>,
    pub evidence_source: EvidenceSource,
    pub open_obligation: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDemandCertificate {
    pub entries: Vec<QuantitativeFieldCertificate>,
    pub provenance: Digest,
}

/// `I^o_K,pi` from Equation 6.9. Machine supply is absent by construction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineOpenKernelDemandRecord {
    pub actions: Vec<AugmentedAction>,
    pub precedence: Vec<KernelPrecedenceEdge>,
    pub materialization: Digest,
    pub abstract_store_boundary_signature: Digest,
    pub per_action_demands: Vec<TypedActionDemand>,
    pub raw_allocations: Vec<RawAllocation>,
    pub reservation_witnesses: Vec<ReservationWitness>,
    pub abstract_boundaries: Vec<AbstractBoundaryLedger>,
    pub required_modes: Vec<RequiredMode>,
    pub numerical_contract: Digest,
    pub provenance: Digest,
}

/// Output pair of R6 together with the four frozen extraction arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDemandExtraction {
    pub semantic_kernel: Digest,
    pub certified_candidate: Digest,
    pub boundary_object: Digest,
    pub accounting_contract: KernelAccountingContract,
    pub record: MachineOpenKernelDemandRecord,
    pub certificate: KernelDemandCertificate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundaryAuditSummary {
    pub payload_bytes: u128,
    pub event_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDemandRecordAudit {
    pub record_fingerprint: Digest,
    pub action_count: usize,
    pub precedence_edge_count: usize,
    pub total_typed_work: BTreeMap<String, u128>,
    pub raw_allocation_bytes: u128,
    pub boundary_summaries: BTreeMap<Digest, BoundaryAuditSummary>,
    pub certificate_entry_count: usize,
    pub contains_machine_supply: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelRecordError {
    MissingArtifact(&'static str),
    EmptyConvention,
    DuplicatePrimitive(String),
    InvalidPrimitive(String),
    DuplicateTensorWidth,
    ZeroTensorWidth,
    EmptyActionSet,
    InvalidAction(usize),
    DuplicateAction(usize),
    InvalidPrecedenceEdge(usize),
    CyclicPrecedence,
    MissingActionDemand(Digest),
    DuplicateActionDemand(Digest),
    UnknownPrimitiveCoordinate(String),
    InvalidAllocation(usize),
    DuplicateAllocation(usize),
    InvalidAllocationLifetime(usize),
    InvalidReservationWitness(usize),
    UnknownReservedAllocation { witness: usize, allocation: Digest },
    DuplicateBoundary(usize),
    InvalidBoundaryEvent { boundary: usize, event: usize },
    DuplicateBoundaryEvent,
    UnknownBoundaryTensor { boundary: usize, event: usize },
    ZeroBoundaryMultiplicity { boundary: usize, event: usize },
    InvalidMode(usize),
    EmptyCertificate,
    InvalidCertificateEntry(usize),
    DuplicateCertificateField(String),
    UnexpectedFieldCertificate(String),
    MissingFieldCertificate(String),
    ResourceLimit { requested: u128, maximum: u128 },
    ArithmeticOverflow,
}

impl fmt::Display for KernelRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArtifact(field) => write!(f, "missing Chapter 6 artifact: {field}"),
            Self::EmptyConvention => write!(f, "kernel accounting convention is empty"),
            Self::DuplicatePrimitive(name) => write!(f, "duplicate primitive `{name}`"),
            Self::InvalidPrimitive(name) => write!(f, "invalid primitive coordinate `{name}`"),
            Self::DuplicateTensorWidth => write!(f, "duplicate logical tensor width"),
            Self::ZeroTensorWidth => write!(f, "logical tensor width must be positive"),
            Self::EmptyActionSet => write!(f, "augmented action set is empty"),
            Self::InvalidAction(index) => write!(f, "invalid augmented action {index}"),
            Self::DuplicateAction(index) => write!(f, "duplicate augmented action {index}"),
            Self::InvalidPrecedenceEdge(index) => write!(f, "invalid precedence edge {index}"),
            Self::CyclicPrecedence => write!(f, "augmented precedence relation is cyclic"),
            Self::MissingActionDemand(action) => write!(f, "action {action} has no typed demand"),
            Self::DuplicateActionDemand(action) => {
                write!(f, "action {action} has duplicate typed demands")
            }
            Self::UnknownPrimitiveCoordinate(name) => {
                write!(f, "unknown primitive coordinate `{name}`")
            }
            Self::InvalidAllocation(index) => write!(f, "invalid raw allocation {index}"),
            Self::DuplicateAllocation(index) => write!(f, "duplicate raw allocation {index}"),
            Self::InvalidAllocationLifetime(index) => write!(
                f,
                "allocation {index} has an invalid reserve/release lifetime"
            ),
            Self::InvalidReservationWitness(index) => {
                write!(f, "invalid reservation witness {index}")
            }
            Self::UnknownReservedAllocation {
                witness,
                allocation,
            } => write!(
                f,
                "reservation witness {witness} names unknown allocation {allocation}"
            ),
            Self::DuplicateBoundary(index) => write!(f, "duplicate abstract boundary {index}"),
            Self::InvalidBoundaryEvent { boundary, event } => {
                write!(f, "invalid event {event} at boundary {boundary}")
            }
            Self::DuplicateBoundaryEvent => write!(f, "duplicate declared boundary event"),
            Self::UnknownBoundaryTensor { boundary, event } => write!(
                f,
                "event {event} at boundary {boundary} names a tensor without a logical width"
            ),
            Self::ZeroBoundaryMultiplicity { boundary, event } => write!(
                f,
                "event {event} at boundary {boundary} contains a zero multiplicity"
            ),
            Self::InvalidMode(index) => write!(f, "invalid required mode {index}"),
            Self::EmptyCertificate => write!(f, "kernel demand certificate is empty"),
            Self::InvalidCertificateEntry(index) => {
                write!(f, "invalid quantitative certificate entry {index}")
            }
            Self::DuplicateCertificateField(field) => {
                write!(f, "duplicate certificate field `{field}`")
            }
            Self::UnexpectedFieldCertificate(field) => {
                write!(f, "unexpected quantitative certificate field `{field}`")
            }
            Self::MissingFieldCertificate(field) => {
                write!(f, "missing certificate for quantitative field `{field}`")
            }
            Self::ResourceLimit { requested, maximum } => write!(
                f,
                "expanded affine fixture size {requested} exceeds implementation limit {maximum}"
            ),
            Self::ArithmeticOverflow => write!(f, "Chapter 6 demand arithmetic overflow"),
        }
    }
}

impl std::error::Error for KernelRecordError {}

/// Definition 6.5 and Section 6.9 audit. The result remains machine-open.
pub fn audit_kernel_demand_record(
    extraction: &KernelDemandExtraction,
) -> Result<KernelDemandRecordAudit, KernelRecordError> {
    validate_artifacts(extraction)?;
    let primitive_names = validate_accounting_contract(&extraction.accounting_contract)?;
    let (actions, kinds, adjacency) = validate_action_poset(&extraction.record)?;
    let total_typed_work = validate_action_demands(
        &extraction.record.per_action_demands,
        &actions,
        &primitive_names,
    )?;
    let raw_allocation_bytes =
        validate_allocations(&extraction.record, &actions, &kinds, &adjacency)?;
    validate_reservations(&extraction.record)?;
    let boundary_summaries = validate_boundaries(
        &extraction.record.abstract_boundaries,
        &extraction.accounting_contract,
    )?;
    validate_modes(&extraction.record.required_modes)?;
    let expected = expected_certificate_fields(&extraction.record);
    validate_certificate(&extraction.certificate, &expected)?;
    Ok(KernelDemandRecordAudit {
        record_fingerprint: extraction_fingerprint(extraction),
        action_count: actions.len(),
        precedence_edge_count: extraction.record.precedence.len(),
        total_typed_work,
        raw_allocation_bytes,
        boundary_summaries,
        certificate_entry_count: extraction.certificate.entries.len(),
        contains_machine_supply: false,
    })
}

fn validate_artifacts(extraction: &KernelDemandExtraction) -> Result<(), KernelRecordError> {
    for (name, artifact) in [
        ("semantic kernel", extraction.semantic_kernel),
        ("certified candidate", extraction.certified_candidate),
        ("boundary object", extraction.boundary_object),
        (
            "accounting contract",
            extraction.accounting_contract.artifact,
        ),
        (
            "accounting provenance",
            extraction.accounting_contract.provenance,
        ),
        ("materialization", extraction.record.materialization),
        (
            "abstract store-boundary signature",
            extraction.record.abstract_store_boundary_signature,
        ),
        ("numerical contract", extraction.record.numerical_contract),
        ("record provenance", extraction.record.provenance),
        ("certificate provenance", extraction.certificate.provenance),
    ] {
        if artifact == Digest::ZERO {
            return Err(KernelRecordError::MissingArtifact(name));
        }
    }
    Ok(())
}

fn validate_accounting_contract(
    contract: &KernelAccountingContract,
) -> Result<BTreeSet<String>, KernelRecordError> {
    if contract.convention.trim().is_empty() {
        return Err(KernelRecordError::EmptyConvention);
    }
    let mut names = BTreeSet::new();
    for primitive in &contract.primitive_alphabet {
        if primitive.name.trim().is_empty() || primitive.unit.trim().is_empty() {
            return Err(KernelRecordError::InvalidPrimitive(primitive.name.clone()));
        }
        if !names.insert(primitive.name.clone()) {
            return Err(KernelRecordError::DuplicatePrimitive(
                primitive.name.clone(),
            ));
        }
    }
    let mut tensors = BTreeSet::new();
    for width in &contract.logical_element_widths {
        if width.tensor == Digest::ZERO || width.bytes == 0 {
            return Err(KernelRecordError::ZeroTensorWidth);
        }
        if !tensors.insert(width.tensor) {
            return Err(KernelRecordError::DuplicateTensorWidth);
        }
    }
    Ok(names)
}

type ActionValidation = (
    BTreeSet<Digest>,
    BTreeMap<Digest, AugmentedActionKind>,
    BTreeMap<Digest, Vec<Digest>>,
);

fn validate_action_poset(
    record: &MachineOpenKernelDemandRecord,
) -> Result<ActionValidation, KernelRecordError> {
    if record.actions.is_empty() {
        return Err(KernelRecordError::EmptyActionSet);
    }
    let mut actions = BTreeSet::new();
    let mut kinds = BTreeMap::new();
    for (index, action) in record.actions.iter().enumerate() {
        if action.id == Digest::ZERO || action.name.trim().is_empty() {
            return Err(KernelRecordError::InvalidAction(index));
        }
        if !actions.insert(action.id) {
            return Err(KernelRecordError::DuplicateAction(index));
        }
        kinds.insert(action.id, action.kind);
    }
    let mut adjacency = actions
        .iter()
        .copied()
        .map(|action| (action, Vec::new()))
        .collect::<BTreeMap<_, _>>();
    let mut indegree = actions
        .iter()
        .copied()
        .map(|action| (action, 0_usize))
        .collect::<BTreeMap<_, _>>();
    let mut edges = BTreeSet::new();
    for (index, edge) in record.precedence.iter().enumerate() {
        if edge.before == edge.after
            || !actions.contains(&edge.before)
            || !actions.contains(&edge.after)
            || !edges.insert((edge.before, edge.after))
        {
            return Err(KernelRecordError::InvalidPrecedenceEdge(index));
        }
        adjacency.entry(edge.before).or_default().push(edge.after);
        *indegree.entry(edge.after).or_default() += 1;
    }
    let mut queue = indegree
        .iter()
        .filter_map(|(action, degree)| (*degree == 0).then_some(*action))
        .collect::<VecDeque<_>>();
    let mut visited = 0_usize;
    while let Some(action) = queue.pop_front() {
        visited += 1;
        for successor in &adjacency[&action] {
            let degree = indegree.get_mut(successor).expect("known successor");
            *degree -= 1;
            if *degree == 0 {
                queue.push_back(*successor);
            }
        }
    }
    if visited != actions.len() {
        return Err(KernelRecordError::CyclicPrecedence);
    }
    Ok((actions, kinds, adjacency))
}

fn validate_action_demands(
    demands: &[TypedActionDemand],
    actions: &BTreeSet<Digest>,
    primitives: &BTreeSet<String>,
) -> Result<BTreeMap<String, u128>, KernelRecordError> {
    let mut seen = BTreeSet::new();
    let mut totals = primitives
        .iter()
        .cloned()
        .map(|name| (name, 0_u128))
        .collect::<BTreeMap<_, _>>();
    for demand in demands {
        if !actions.contains(&demand.action) {
            return Err(KernelRecordError::MissingActionDemand(demand.action));
        }
        if !seen.insert(demand.action) {
            return Err(KernelRecordError::DuplicateActionDemand(demand.action));
        }
        for (coordinate, value) in &demand.coordinates {
            let total = totals
                .get_mut(coordinate)
                .ok_or_else(|| KernelRecordError::UnknownPrimitiveCoordinate(coordinate.clone()))?;
            *total = total
                .checked_add(*value)
                .ok_or(KernelRecordError::ArithmeticOverflow)?;
        }
    }
    if let Some(action) = actions.iter().find(|action| !seen.contains(action)) {
        return Err(KernelRecordError::MissingActionDemand(*action));
    }
    Ok(totals)
}

fn validate_allocations(
    record: &MachineOpenKernelDemandRecord,
    actions: &BTreeSet<Digest>,
    kinds: &BTreeMap<Digest, AugmentedActionKind>,
    adjacency: &BTreeMap<Digest, Vec<Digest>>,
) -> Result<u128, KernelRecordError> {
    let mut seen = BTreeSet::new();
    let mut total = 0_u128;
    for (index, allocation) in record.raw_allocations.iter().enumerate() {
        if allocation.id == Digest::ZERO
            || allocation.name.trim().is_empty()
            || allocation.abstract_store == Digest::ZERO
            || allocation.size_bytes == 0
            || !actions.contains(&allocation.reserve_action)
            || !actions.contains(&allocation.release_action)
        {
            return Err(KernelRecordError::InvalidAllocation(index));
        }
        if !seen.insert(allocation.id) {
            return Err(KernelRecordError::DuplicateAllocation(index));
        }
        if kinds.get(&allocation.reserve_action) != Some(&AugmentedActionKind::Reserve)
            || kinds.get(&allocation.release_action) != Some(&AugmentedActionKind::Release)
            || !is_reachable(
                allocation.reserve_action,
                allocation.release_action,
                adjacency,
            )
        {
            return Err(KernelRecordError::InvalidAllocationLifetime(index));
        }
        total = total
            .checked_add(allocation.size_bytes)
            .ok_or(KernelRecordError::ArithmeticOverflow)?;
    }
    Ok(total)
}

fn is_reachable(start: Digest, target: Digest, adjacency: &BTreeMap<Digest, Vec<Digest>>) -> bool {
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(action) = queue.pop_front() {
        for successor in &adjacency[&action] {
            if *successor == target {
                return true;
            }
            if seen.insert(*successor) {
                queue.push_back(*successor);
            }
        }
    }
    false
}

fn validate_reservations(record: &MachineOpenKernelDemandRecord) -> Result<(), KernelRecordError> {
    let allocations = record
        .raw_allocations
        .iter()
        .map(|allocation| allocation.id)
        .collect::<BTreeSet<_>>();
    let mut witnesses = BTreeSet::new();
    for (index, witness) in record.reservation_witnesses.iter().enumerate() {
        if witness.id == Digest::ZERO
            || witness.proof_artifact == Digest::ZERO
            || witness.simultaneous_allocations.is_empty()
            || !witnesses.insert(witness.id)
        {
            return Err(KernelRecordError::InvalidReservationWitness(index));
        }
        let mut local = BTreeSet::new();
        for allocation in &witness.simultaneous_allocations {
            if !allocations.contains(allocation) || !local.insert(*allocation) {
                return Err(KernelRecordError::UnknownReservedAllocation {
                    witness: index,
                    allocation: *allocation,
                });
            }
        }
    }
    Ok(())
}

fn validate_boundaries(
    boundaries: &[AbstractBoundaryLedger],
    contract: &KernelAccountingContract,
) -> Result<BTreeMap<Digest, BoundaryAuditSummary>, KernelRecordError> {
    let widths = contract
        .logical_element_widths
        .iter()
        .map(|width| (width.tensor, width.bytes))
        .collect::<BTreeMap<_, _>>();
    let mut summaries = BTreeMap::new();
    let mut event_ids = BTreeSet::new();
    for (boundary_index, boundary) in boundaries.iter().enumerate() {
        if boundary.boundary == Digest::ZERO || summaries.contains_key(&boundary.boundary) {
            return Err(KernelRecordError::DuplicateBoundary(boundary_index));
        }
        let mut payload = 0_u128;
        for (event_index, event) in boundary.events.iter().enumerate() {
            if event.id == Digest::ZERO
                || event.name.trim().is_empty()
                || event.boundary != boundary.boundary
                || (event.carried_elements.is_empty() && event.padding_bytes == 0)
            {
                return Err(KernelRecordError::InvalidBoundaryEvent {
                    boundary: boundary_index,
                    event: event_index,
                });
            }
            if !event_ids.insert(event.id) {
                return Err(KernelRecordError::DuplicateBoundaryEvent);
            }
            let mut event_payload = event.padding_bytes;
            for copies in &event.carried_elements {
                if copies.multiplicity == 0 {
                    return Err(KernelRecordError::ZeroBoundaryMultiplicity {
                        boundary: boundary_index,
                        event: event_index,
                    });
                }
                let width =
                    widths
                        .get(&copies.tensor)
                        .ok_or(KernelRecordError::UnknownBoundaryTensor {
                            boundary: boundary_index,
                            event: event_index,
                        })?;
                event_payload = event_payload
                    .checked_add(
                        width
                            .checked_mul(copies.multiplicity)
                            .ok_or(KernelRecordError::ArithmeticOverflow)?,
                    )
                    .ok_or(KernelRecordError::ArithmeticOverflow)?;
            }
            payload = payload
                .checked_add(event_payload)
                .ok_or(KernelRecordError::ArithmeticOverflow)?;
        }
        summaries.insert(
            boundary.boundary,
            BoundaryAuditSummary {
                payload_bytes: payload,
                event_count: boundary.events.len(),
            },
        );
    }
    Ok(summaries)
}

fn validate_modes(modes: &[RequiredMode]) -> Result<(), KernelRecordError> {
    let mut names = BTreeSet::new();
    for (index, mode) in modes.iter().enumerate() {
        if mode.name.trim().is_empty()
            || mode.proof_artifact == Digest::ZERO
            || !names.insert(mode.name.clone())
        {
            return Err(KernelRecordError::InvalidMode(index));
        }
    }
    Ok(())
}

fn expected_certificate_fields(record: &MachineOpenKernelDemandRecord) -> BTreeSet<String> {
    let mut expected = BTreeSet::new();
    for demand in &record.per_action_demands {
        for coordinate in demand.coordinates.keys() {
            expected.insert(action_work_field(demand.action, coordinate));
        }
    }
    for allocation in &record.raw_allocations {
        expected.insert(allocation_field(allocation.id));
    }
    for boundary in &record.abstract_boundaries {
        expected.insert(boundary_payload_field(boundary.boundary));
        expected.insert(boundary_events_field(boundary.boundary));
    }
    expected
}

fn validate_certificate(
    certificate: &KernelDemandCertificate,
    expected: &BTreeSet<String>,
) -> Result<(), KernelRecordError> {
    if certificate.entries.is_empty() {
        return Err(KernelRecordError::EmptyCertificate);
    }
    let mut fields = BTreeSet::new();
    for (index, entry) in certificate.entries.iter().enumerate() {
        let legal_status = matches!(
            entry.status,
            MathematicalStatus::Exact
                | MathematicalStatus::LowerBound
                | MathematicalStatus::UpperBound
                | MathematicalStatus::Open
        );
        let open_is_explicit = match entry.status {
            MathematicalStatus::Open => entry
                .open_obligation
                .as_ref()
                .is_some_and(|obligation| !obligation.trim().is_empty()),
            _ => entry.open_obligation.is_none() && !entry.witnesses.is_empty(),
        };
        if entry.field.trim().is_empty()
            || entry.unit.trim().is_empty()
            || entry.hypotheses.is_empty()
            || entry.hypotheses.contains(&Digest::ZERO)
            || entry.witnesses.contains(&Digest::ZERO)
            || !legal_status
            || !open_is_explicit
        {
            return Err(KernelRecordError::InvalidCertificateEntry(index));
        }
        if !fields.insert(entry.field.clone()) {
            return Err(KernelRecordError::DuplicateCertificateField(
                entry.field.clone(),
            ));
        }
        if !expected.contains(&entry.field) {
            return Err(KernelRecordError::UnexpectedFieldCertificate(
                entry.field.clone(),
            ));
        }
    }
    if let Some(field) = expected.iter().find(|field| !fields.contains(*field)) {
        return Err(KernelRecordError::MissingFieldCertificate(field.clone()));
    }
    Ok(())
}

fn action_work_field(action: Digest, coordinate: &str) -> String {
    format!("action:{action}:work:{coordinate}")
}

fn allocation_field(allocation: Digest) -> String {
    format!("allocation:{allocation}:raw-bytes")
}

fn boundary_payload_field(boundary: Digest) -> String {
    format!("boundary:{boundary}:payload-bytes")
}

fn boundary_events_field(boundary: Digest) -> String {
    format!("boundary:{boundary}:event-count")
}

fn extraction_fingerprint(extraction: &KernelDemandExtraction) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.kernel-demand-record.r1.9.v1");
    bytes.field_digest("semantic", extraction.semantic_kernel);
    bytes.field_digest("candidate", extraction.certified_candidate);
    bytes.field_digest("boundary_object", extraction.boundary_object);
    bytes.field_digest("accounting", extraction.accounting_contract.artifact);
    bytes.field_str(
        "accounting_convention",
        &extraction.accounting_contract.convention,
    );
    bytes.field_digest(
        "accounting_provenance",
        extraction.accounting_contract.provenance,
    );
    for (index, primitive) in extraction
        .accounting_contract
        .primitive_alphabet
        .iter()
        .enumerate()
    {
        bytes.field_str(&format!("primitive_{index}_name"), &primitive.name);
        bytes.field_str(&format!("primitive_{index}_unit"), &primitive.unit);
    }
    for (index, width) in extraction
        .accounting_contract
        .logical_element_widths
        .iter()
        .enumerate()
    {
        bytes.field_digest(&format!("width_{index}_tensor"), width.tensor);
        bytes.field_bytes(&format!("width_{index}_bytes"), &width.bytes.to_be_bytes());
    }
    bytes.field_digest("materialization", extraction.record.materialization);
    bytes.field_digest(
        "hierarchy",
        extraction.record.abstract_store_boundary_signature,
    );
    bytes.field_digest("numerical", extraction.record.numerical_contract);
    bytes.field_digest("record_provenance", extraction.record.provenance);
    for (index, action) in extraction.record.actions.iter().enumerate() {
        bytes.field_digest(&format!("action_{index}"), action.id);
        bytes.field_str(&format!("action_{index}_name"), &action.name);
        bytes.field_str(
            &format!("action_{index}_kind"),
            augmented_action_kind_name(action.kind),
        );
    }
    for (index, edge) in extraction.record.precedence.iter().enumerate() {
        bytes.field_digest(&format!("edge_{index}_before"), edge.before);
        bytes.field_digest(&format!("edge_{index}_after"), edge.after);
    }
    for (index, demand) in extraction.record.per_action_demands.iter().enumerate() {
        bytes.field_digest(&format!("demand_{index}_action"), demand.action);
        for (coordinate, value) in &demand.coordinates {
            bytes.field_bytes(
                &format!("demand_{index}_{coordinate}"),
                &value.to_be_bytes(),
            );
        }
    }
    for (index, allocation) in extraction.record.raw_allocations.iter().enumerate() {
        bytes.field_digest(&format!("allocation_{index}"), allocation.id);
        bytes.field_str(&format!("allocation_{index}_name"), &allocation.name);
        bytes.field_digest(
            &format!("allocation_{index}_store"),
            allocation.abstract_store,
        );
        bytes.field_bytes(
            &format!("allocation_{index}_size"),
            &allocation.size_bytes.to_be_bytes(),
        );
        bytes.field_digest(
            &format!("allocation_{index}_reserve"),
            allocation.reserve_action,
        );
        bytes.field_digest(
            &format!("allocation_{index}_release"),
            allocation.release_action,
        );
    }
    for (index, reservation) in extraction.record.reservation_witnesses.iter().enumerate() {
        bytes.field_digest(&format!("reservation_{index}"), reservation.id);
        bytes.field_digest(
            &format!("reservation_{index}_proof"),
            reservation.proof_artifact,
        );
        for (allocation_index, allocation) in
            reservation.simultaneous_allocations.iter().enumerate()
        {
            bytes.field_digest(
                &format!("reservation_{index}_allocation_{allocation_index}"),
                *allocation,
            );
        }
    }
    for (index, boundary) in extraction.record.abstract_boundaries.iter().enumerate() {
        bytes.field_digest(&format!("boundary_{index}"), boundary.boundary);
        for (event_index, event) in boundary.events.iter().enumerate() {
            bytes.field_digest(&format!("boundary_{index}_event_{event_index}"), event.id);
            bytes.field_str(
                &format!("boundary_{index}_event_{event_index}_name"),
                &event.name,
            );
            bytes.field_str(
                &format!("boundary_{index}_event_{event_index}_direction"),
                boundary_direction_name(event.direction),
            );
            bytes.field_bytes(
                &format!("boundary_{index}_event_{event_index}_padding"),
                &event.padding_bytes.to_be_bytes(),
            );
            for (copy_index, copies) in event.carried_elements.iter().enumerate() {
                bytes.field_digest(
                    &format!("boundary_{index}_event_{event_index}_copy_{copy_index}_tensor"),
                    copies.tensor,
                );
                bytes.field_bytes(
                    &format!("boundary_{index}_event_{event_index}_copy_{copy_index}_index"),
                    &copies.element_index.to_be_bytes(),
                );
                bytes.field_bytes(
                    &format!("boundary_{index}_event_{event_index}_copy_{copy_index}_multiplicity"),
                    &copies.multiplicity.to_be_bytes(),
                );
            }
        }
    }
    for (index, mode) in extraction.record.required_modes.iter().enumerate() {
        bytes.field_str(&format!("mode_{index}_name"), &mode.name);
        bytes.field_digest(&format!("mode_{index}_proof"), mode.proof_artifact);
    }
    bytes.field_digest("certificate_provenance", extraction.certificate.provenance);
    for (index, entry) in extraction.certificate.entries.iter().enumerate() {
        bytes.field_str(&format!("certificate_{index}_field"), &entry.field);
        bytes.field_str(&format!("certificate_{index}_unit"), &entry.unit);
        bytes.field_str(
            &format!("certificate_{index}_status"),
            mathematical_status_name(entry.status),
        );
        bytes.field_str(
            &format!("certificate_{index}_evidence"),
            evidence_source_name(entry.evidence_source),
        );
        for (hypothesis_index, hypothesis) in entry.hypotheses.iter().enumerate() {
            bytes.field_digest(
                &format!("certificate_{index}_hypothesis_{hypothesis_index}"),
                *hypothesis,
            );
        }
        for (witness_index, witness) in entry.witnesses.iter().enumerate() {
            bytes.field_digest(
                &format!("certificate_{index}_witness_{witness_index}"),
                *witness,
            );
        }
        if let Some(obligation) = &entry.open_obligation {
            bytes.field_str(&format!("certificate_{index}_open_obligation"), obligation);
        }
    }
    bytes.finish()
}

const fn augmented_action_kind_name(kind: AugmentedActionKind) -> &'static str {
    match kind {
        AugmentedActionKind::Primitive => "primitive",
        AugmentedActionKind::Reserve => "reserve",
        AugmentedActionKind::Release => "release",
        AugmentedActionKind::BoundaryEvent => "boundary-event",
        AugmentedActionKind::Observation => "observation",
    }
}

const fn boundary_direction_name(direction: BoundaryDirection) -> &'static str {
    match direction {
        BoundaryDirection::IntoComputeSide => "into-compute-side",
        BoundaryDirection::OutOfComputeSide => "out-of-compute-side",
    }
}

const fn mathematical_status_name(status: MathematicalStatus) -> &'static str {
    match status {
        MathematicalStatus::Exact => "exact",
        MathematicalStatus::LowerBound => "lower-bound",
        MathematicalStatus::UpperBound => "upper-bound",
        MathematicalStatus::Interval => "interval",
        MathematicalStatus::Open => "open",
    }
}

const fn evidence_source_name(source: EvidenceSource) -> &'static str {
    match source {
        EvidenceSource::TrustedDefinition => "trusted-definition",
        EvidenceSource::DerivedProof => "derived-proof",
        EvidenceSource::ExternalProof => "external-proof",
        EvidenceSource::Assumption => "assumption",
        EvidenceSource::Calibration => "calibration",
        EvidenceSource::Measurement => "measurement",
    }
}

/// Exercise 6.3 conformance fixture: `y_i = alpha*x_i + z_i`.
pub fn affine_kernel_record(
    element_count: u128,
    scalar_bytes: u128,
) -> Result<KernelDemandExtraction, KernelRecordError> {
    const EXPANSION_LIMIT: u128 = 100_000;
    if element_count == 0 || scalar_bytes == 0 {
        return Err(KernelRecordError::ArithmeticOverflow);
    }
    if element_count > EXPANSION_LIMIT {
        return Err(KernelRecordError::ResourceLimit {
            requested: element_count,
            maximum: EXPANSION_LIMIT,
        });
    }
    let h = |name: &str| sha256(name.as_bytes());
    let reserve = h("exercise-6.3/reserve");
    let release = h("exercise-6.3/release");
    let mut actions = vec![AugmentedAction {
        id: reserve,
        name: "reserve-four-word-workspace".into(),
        kind: AugmentedActionKind::Reserve,
    }];
    let mut precedence = Vec::new();
    let mut per_action_demands = vec![TypedActionDemand {
        action: reserve,
        coordinates: BTreeMap::new(),
    }];
    let mut previous = reserve;
    let mut certificate_entries = Vec::new();
    let hypothesis = h("exercise-6.3/hypotheses");
    let witness = h("exercise-6.3/exact-count-witness");
    for index in 0..element_count {
        let multiply = h(&format!("exercise-6.3/multiply/{index}"));
        let add = h(&format!("exercise-6.3/add/{index}"));
        actions.push(AugmentedAction {
            id: multiply,
            name: format!("m{index}"),
            kind: AugmentedActionKind::Primitive,
        });
        actions.push(AugmentedAction {
            id: add,
            name: format!("a{index}"),
            kind: AugmentedActionKind::Primitive,
        });
        precedence.push(KernelPrecedenceEdge {
            before: previous,
            after: multiply,
        });
        precedence.push(KernelPrecedenceEdge {
            before: multiply,
            after: add,
        });
        per_action_demands.push(TypedActionDemand {
            action: multiply,
            coordinates: BTreeMap::from([("multiply".into(), 1)]),
        });
        per_action_demands.push(TypedActionDemand {
            action: add,
            coordinates: BTreeMap::from([("add".into(), 1)]),
        });
        for (action, coordinate) in [(multiply, "multiply"), (add, "add")] {
            certificate_entries.push(exact_field_certificate(
                action_work_field(action, coordinate),
                "primitive occurrence",
                hypothesis,
                witness,
            ));
        }
        previous = add;
    }
    actions.push(AugmentedAction {
        id: release,
        name: "release-four-word-workspace".into(),
        kind: AugmentedActionKind::Release,
    });
    precedence.push(KernelPrecedenceEdge {
        before: previous,
        after: release,
    });
    per_action_demands.push(TypedActionDemand {
        action: release,
        coordinates: BTreeMap::new(),
    });

    let store = h("exercise-6.3/compute-side-store");
    let mut raw_allocations = Vec::new();
    for name in ["alpha", "x", "z", "product-output"] {
        let id = h(&format!("exercise-6.3/allocation/{name}"));
        raw_allocations.push(RawAllocation {
            id,
            name: name.into(),
            abstract_store: store,
            size_bytes: scalar_bytes,
            reserve_action: reserve,
            release_action: release,
        });
        certificate_entries.push(exact_field_certificate(
            allocation_field(id),
            "byte",
            hypothesis,
            witness,
        ));
    }

    let alpha = h("exercise-6.3/tensor/alpha");
    let x = h("exercise-6.3/tensor/x");
    let z = h("exercise-6.3/tensor/z");
    let y = h("exercise-6.3/tensor/y");
    let parameter_boundary = h("exercise-6.3/boundary/parameter");
    let data_boundary = h("exercise-6.3/boundary/data");
    let parameter_events = vec![event(
        "alpha",
        parameter_boundary,
        BoundaryDirection::IntoComputeSide,
        vec![BoundaryElementCopies {
            tensor: alpha,
            element_index: 0,
            multiplicity: 1,
        }],
    )];
    let data_events = vec![
        stream_event(
            "x",
            x,
            element_count,
            data_boundary,
            BoundaryDirection::IntoComputeSide,
        ),
        stream_event(
            "z",
            z,
            element_count,
            data_boundary,
            BoundaryDirection::IntoComputeSide,
        ),
        stream_event(
            "y",
            y,
            element_count,
            data_boundary,
            BoundaryDirection::OutOfComputeSide,
        ),
    ];
    for boundary in [parameter_boundary, data_boundary] {
        certificate_entries.push(exact_field_certificate(
            boundary_payload_field(boundary),
            "byte",
            hypothesis,
            witness,
        ));
        certificate_entries.push(exact_field_certificate(
            boundary_events_field(boundary),
            "declared event",
            hypothesis,
            witness,
        ));
    }

    Ok(KernelDemandExtraction {
        semantic_kernel: h("exercise-6.3/semantic-kernel"),
        certified_candidate: h("exercise-6.3/certified-candidate"),
        boundary_object: h("exercise-6.3/boundary-object"),
        accounting_contract: KernelAccountingContract {
            artifact: h("exercise-6.3/accounting-contract"),
            primitive_alphabet: vec![
                PrimitiveCoordinate {
                    name: "multiply".into(),
                    unit: "primitive occurrence".into(),
                },
                PrimitiveCoordinate {
                    name: "add".into(),
                    unit: "primitive occurrence".into(),
                },
            ],
            logical_element_widths: [alpha, x, z, y]
                .into_iter()
                .map(|tensor| TensorElementWidth {
                    tensor,
                    bytes: scalar_bytes,
                })
                .collect(),
            convention: "separate multiply and add; product overwritten by output".into(),
            provenance: h("exercise-6.3/accounting-provenance"),
        },
        record: MachineOpenKernelDemandRecord {
            actions,
            precedence,
            materialization: h("exercise-6.3/materialization"),
            abstract_store_boundary_signature: h("exercise-6.3/abstract-hierarchy"),
            per_action_demands,
            raw_allocations: raw_allocations.clone(),
            reservation_witnesses: vec![ReservationWitness {
                id: h("exercise-6.3/reservation-witness"),
                simultaneous_allocations: raw_allocations
                    .iter()
                    .map(|allocation| allocation.id)
                    .collect(),
                proof_artifact: h("exercise-6.3/reservation-proof"),
            }],
            abstract_boundaries: vec![
                AbstractBoundaryLedger {
                    boundary: parameter_boundary,
                    events: parameter_events,
                },
                AbstractBoundaryLedger {
                    boundary: data_boundary,
                    events: data_events,
                },
            ],
            required_modes: vec![RequiredMode {
                name: "declared scalar multiply-add semantics".into(),
                proof_artifact: h("exercise-6.3/mode-proof"),
            }],
            numerical_contract: h("exercise-6.3/numerical-contract"),
            provenance: h("exercise-6.3/record-provenance"),
        },
        certificate: KernelDemandCertificate {
            entries: certificate_entries,
            provenance: h("exercise-6.3/certificate-provenance"),
        },
    })
}

fn exact_field_certificate(
    field: String,
    unit: &str,
    hypothesis: Digest,
    witness: Digest,
) -> QuantitativeFieldCertificate {
    QuantitativeFieldCertificate {
        field,
        status: MathematicalStatus::Exact,
        unit: unit.into(),
        hypotheses: vec![hypothesis],
        witnesses: vec![witness],
        evidence_source: EvidenceSource::DerivedProof,
        open_obligation: None,
    }
}

fn event(
    name: &str,
    boundary: Digest,
    direction: BoundaryDirection,
    carried_elements: Vec<BoundaryElementCopies>,
) -> DeclaredBoundaryEvent {
    DeclaredBoundaryEvent {
        id: sha256(format!("exercise-6.3/event/{name}").as_bytes()),
        name: name.into(),
        boundary,
        direction,
        padding_bytes: 0,
        carried_elements,
    }
}

fn stream_event(
    name: &str,
    tensor: Digest,
    element_count: u128,
    boundary: Digest,
    direction: BoundaryDirection,
) -> DeclaredBoundaryEvent {
    event(
        name,
        boundary,
        direction,
        (0..element_count)
            .map(|element_index| BoundaryElementCopies {
                tensor,
                element_index,
                multiplicity: 1,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exercise_six_three_is_a_complete_machine_open_record() {
        let extraction = affine_kernel_record(8, 2).expect("fixture");
        let audit = audit_kernel_demand_record(&extraction).expect("audit");
        assert_eq!(audit.action_count, 18);
        assert_eq!(audit.total_typed_work["multiply"], 8);
        assert_eq!(audit.total_typed_work["add"], 8);
        assert_eq!(audit.raw_allocation_bytes, 8);
        let mut summaries = audit.boundary_summaries.values().collect::<Vec<_>>();
        summaries.sort_by_key(|summary| summary.event_count);
        assert_eq!(
            (summaries[0].payload_bytes, summaries[0].event_count),
            (2, 1)
        );
        assert_eq!(
            (summaries[1].payload_bytes, summaries[1].event_count),
            (48, 3)
        );
        assert!(!audit.contains_machine_supply);
    }

    #[test]
    fn prebinding_machine_change_cannot_change_record_identity() {
        let extraction = affine_kernel_record(4, 4).expect("fixture");
        let first = audit_kernel_demand_record(&extraction)
            .expect("audit")
            .record_fingerprint;
        let second = audit_kernel_demand_record(&extraction)
            .expect("audit")
            .record_fingerprint;
        assert_eq!(first, second);
    }

    #[test]
    fn every_augmented_action_requires_a_typed_demand() {
        let mut extraction = affine_kernel_record(4, 2).expect("fixture");
        extraction.record.per_action_demands.pop();
        assert!(matches!(
            audit_kernel_demand_record(&extraction),
            Err(KernelRecordError::MissingActionDemand(_))
        ));
    }

    #[test]
    fn allocation_lifetime_must_use_exposed_reserve_and_release_actions() {
        let mut extraction = affine_kernel_record(4, 2).expect("fixture");
        extraction.record.raw_allocations[0].release_action =
            extraction.record.per_action_demands[1].action;
        assert!(matches!(
            audit_kernel_demand_record(&extraction),
            Err(KernelRecordError::InvalidAllocationLifetime(0))
        ));
    }

    #[test]
    fn event_payload_uses_logical_width_and_multiplicity() {
        let mut extraction = affine_kernel_record(4, 2).expect("fixture");
        extraction.record.abstract_boundaries[1].events[0].carried_elements[0].multiplicity = 3;
        let audit = audit_kernel_demand_record(&extraction).expect("audit");
        let data_boundary = extraction.record.abstract_boundaries[1].boundary;
        assert_eq!(audit.boundary_summaries[&data_boundary].payload_bytes, 28);
        assert_eq!(audit.boundary_summaries[&data_boundary].event_count, 3);
    }

    #[test]
    fn every_quantitative_field_requires_a_certificate() {
        let mut extraction = affine_kernel_record(4, 2).expect("fixture");
        extraction.certificate.entries.pop();
        assert!(matches!(
            audit_kernel_demand_record(&extraction),
            Err(KernelRecordError::MissingFieldCertificate(_))
        ));
    }

    #[test]
    fn interval_is_not_a_definition_six_five_field_status() {
        let mut extraction = affine_kernel_record(4, 2).expect("fixture");
        extraction.certificate.entries[0].status = MathematicalStatus::Interval;
        assert!(matches!(
            audit_kernel_demand_record(&extraction),
            Err(KernelRecordError::InvalidCertificateEntry(0))
        ));
    }

    #[test]
    fn machine_relative_certificate_fields_cannot_enter_the_open_record() {
        let mut extraction = affine_kernel_record(4, 2).expect("fixture");
        let mut latency = extraction.certificate.entries[0].clone();
        latency.field = "machine:latency".into();
        latency.unit = "second".into();
        extraction.certificate.entries.push(latency);
        assert!(matches!(
            audit_kernel_demand_record(&extraction),
            Err(KernelRecordError::UnexpectedFieldCertificate(field))
                if field == "machine:latency"
        ));
    }

    #[test]
    fn fingerprint_covers_mode_proof_identity() {
        let extraction = affine_kernel_record(4, 2).expect("fixture");
        let first = audit_kernel_demand_record(&extraction)
            .expect("audit")
            .record_fingerprint;
        let mut changed = extraction;
        changed.record.required_modes[0].proof_artifact = sha256(b"changed-mode-proof");
        let second = audit_kernel_demand_record(&changed)
            .expect("audit")
            .record_fingerprint;
        assert_ne!(first, second);
    }

    #[test]
    fn padding_only_event_has_exact_logical_payload() {
        let mut extraction = affine_kernel_record(4, 2).expect("fixture");
        let event = &mut extraction.record.abstract_boundaries[0].events[0];
        event.carried_elements.clear();
        event.padding_bytes = 7;
        let boundary = extraction.record.abstract_boundaries[0].boundary;
        let audit = audit_kernel_demand_record(&extraction).expect("audit");
        assert_eq!(audit.boundary_summaries[&boundary].payload_bytes, 7);
        assert_eq!(audit.boundary_summaries[&boundary].event_count, 1);
    }

    #[test]
    fn expanded_fixture_has_an_explicit_resource_limit() {
        assert!(matches!(
            affine_kernel_record(100_001, 2),
            Err(KernelRecordError::ResourceLimit {
                requested: 100_001,
                maximum: 100_000
            })
        ));
    }
}
