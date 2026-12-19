#![forbid(unsafe_code)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::missing_errors_doc,
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::type_complexity
)]

use std::collections::{HashMap, HashSet};

use ritl_diagnostics::{Diagnostic, Span};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{
    ActionId, ActionSummaryHir, CanonicalAttr, ExecValueId, ExecutionHir, ExecutionModuleId,
    HirAttrValue, NumericsId, ResolvedNumerics, ResolvedProgram, SemanticModuleId, SemanticValueId,
    SlotId, TensorSignature,
};
use ritl_semantics::{
    CoreSemanticRegistry, EvidenceProvenance, PureDetTotalEvidence, SemanticGraph,
    SemanticIntrinsicRegistry, SemanticProgram,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecValue {
    pub id: ExecValueId,
    pub name: String,
    pub signature: TensorSignature,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub id: SlotId,
    pub name: String,
    pub signature: TensorSignature,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactAdapterEvidence {
    pub provenance: EvidenceProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactReferenceEvidence {
    pub reference_contract: NumericsId,
    pub provenance: EvidenceProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegisteredExecutionRule {
    DirectReference,
    OperationalStutter,
    FusedAddConstScale,
    FusedConv2dRelu,
    TileAddPartial,
    TileAddFinalize,
    RematerializedReference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSemanticsEvidence {
    pub totality: PureDetTotalEvidence,
    pub exact_reference: Option<ExactReferenceEvidence>,
    pub registered_rule: RegisteredExecutionRule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodeBinding {
    pub semantic_value: SemanticValueId,
    pub slot: SlotId,
    pub exec_value: ExecValueId,
    pub encoder: String,
    pub exact_adapter: Option<ExactAdapterEvidence>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecoderRequirement {
    pub slot: SlotId,
    pub exec_value: ExecValueId,
    pub output: SemanticValueId,
    pub decoder: String,
    pub exact_adapter: Option<ExactAdapterEvidence>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub id: ActionId,
    pub name: String,
    pub mode: String,
    pub callee: String,
    pub preconditions: Vec<(SlotId, ExecValueId)>,
    pub call_args: Vec<ExecValueId>,
    pub effects: Vec<(SlotId, ExecValueId)>,
    pub attrs: Vec<CanonicalAttr>,
    pub provenance: Vec<ritl_hir::SemanticOpId>,
    pub summary: Option<ActionSummaryHir>,
    pub semantics: ActionSemanticsEvidence,
    pub span: Span,
}

/// Book reference: Chapter 1, Definition 1.9 — execution system.
///
/// This object is intentionally distinct from [`SemanticGraph`]; actions,
/// mutable abstract slots, and precedence describe one implementation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionGraph {
    pub id: ExecutionModuleId,
    pub name: String,
    pub target: SemanticModuleId,
    pub exec_values: Vec<ExecValue>,
    pub slots: Vec<Slot>,
    pub encoder: Vec<EncodeBinding>,
    pub actions: Vec<Action>,
    pub primitive_precedence: Vec<(ActionId, ActionId)>,
    /// `transitive_precedence[i][j]` iff action `i` precedes action `j`.
    pub transitive_precedence: Vec<Vec<bool>>,
    pub predecessors: Vec<Vec<ActionId>>,
    pub initial_tags: Vec<Option<ExecValueId>>,
    pub decoder: Vec<DecoderRequirement>,
    pub span: Span,
}

impl ExecutionGraph {
    #[must_use]
    pub fn action(&self, id: ActionId) -> Option<&Action> {
        self.actions
            .get(id.0 as usize)
            .filter(|action| action.id == id)
    }

    #[must_use]
    pub fn slot_name(&self, id: SlotId) -> &str {
        self.slots
            .get(id.0 as usize)
            .map_or("<unknown-slot>", |slot| slot.name.as_str())
    }

    #[must_use]
    pub fn exec_value_name(&self, id: ExecValueId) -> &str {
        self.exec_values
            .get(id.0 as usize)
            .map_or("<unknown-exec-value>", |value| value.name.as_str())
    }
}

#[must_use]
pub fn execution_graph_hash(graph: &ExecutionGraph) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.execution-graph-and-semantics.v2");
    canonical.field_u64("target", u64::from(graph.target.0));
    canonical.field_u64("exec_value_count", graph.exec_values.len() as u64);
    for value in &graph.exec_values {
        canonical.field_u64("exec_value_id", u64::from(value.id.0));
        hash_signature(&mut canonical, &value.signature);
    }
    canonical.field_u64("slot_count", graph.slots.len() as u64);
    for slot in &graph.slots {
        canonical.field_u64("slot_id", u64::from(slot.id.0));
        hash_signature(&mut canonical, &slot.signature);
    }
    canonical.field_u64("encoder_count", graph.encoder.len() as u64);
    for binding in &graph.encoder {
        canonical.field_u64("semantic_value", u64::from(binding.semantic_value.0));
        canonical.field_u64("slot", u64::from(binding.slot.0));
        canonical.field_u64("exec_value", u64::from(binding.exec_value.0));
        canonical.field_str("encoder", &binding.encoder);
        canonical.field_bool("encoder_has_exact_adapter", binding.exact_adapter.is_some());
    }
    canonical.field_u64("action_count", graph.actions.len() as u64);
    for action in &graph.actions {
        canonical.field_u64("action_id", u64::from(action.id.0));
        canonical.field_str("mode", &action.mode);
        canonical.field_str("callee", &action.callee);
        canonical.field_u64("precondition_count", action.preconditions.len() as u64);
        for (slot, value) in &action.preconditions {
            canonical.field_u64("pre_slot", u64::from(slot.0));
            canonical.field_u64("pre_value", u64::from(value.0));
        }
        canonical.field_u64("arg_count", action.call_args.len() as u64);
        for value in &action.call_args {
            canonical.field_u64("arg", u64::from(value.0));
        }
        canonical.field_u64("effect_count", action.effects.len() as u64);
        for (slot, value) in &action.effects {
            canonical.field_u64("eff_slot", u64::from(slot.0));
            canonical.field_u64("eff_value", u64::from(value.0));
        }
        hash_attrs(&mut canonical, &action.attrs);
        canonical.field_u64(
            "registered_execution_rule",
            registered_execution_rule_tag(action.semantics.registered_rule),
        );
        canonical.field_bool(
            "has_exact_reference",
            action.semantics.exact_reference.is_some(),
        );
        if let Some(evidence) = action.semantics.exact_reference {
            canonical.field_u64(
                "exact_reference_contract",
                u64::from(evidence.reference_contract.0),
            );
        }
    }
    let mut edges = graph.primitive_precedence.clone();
    edges.sort_unstable();
    edges.dedup();
    canonical.field_u64("primitive_edge_count", edges.len() as u64);
    for (before, after) in edges {
        canonical.field_u64("edge_before", u64::from(before.0));
        canonical.field_u64("edge_after", u64::from(after.0));
    }
    canonical.field_u64("decoder_count", graph.decoder.len() as u64);
    for binding in &graph.decoder {
        canonical.field_u64("decoder_slot", u64::from(binding.slot.0));
        canonical.field_u64("decoder_exec_value", u64::from(binding.exec_value.0));
        canonical.field_u64("decoder_output", u64::from(binding.output.0));
        canonical.field_str("decoder", &binding.decoder);
        canonical.field_bool("decoder_has_exact_adapter", binding.exact_adapter.is_some());
    }
    canonical.finish()
}

fn registered_execution_rule_tag(rule: RegisteredExecutionRule) -> u64 {
    match rule {
        RegisteredExecutionRule::DirectReference => 0,
        RegisteredExecutionRule::OperationalStutter => 1,
        RegisteredExecutionRule::FusedAddConstScale => 2,
        RegisteredExecutionRule::FusedConv2dRelu => 3,
        RegisteredExecutionRule::TileAddPartial => 4,
        RegisteredExecutionRule::TileAddFinalize => 5,
        RegisteredExecutionRule::RematerializedReference => 6,
    }
}

fn hash_signature(canonical: &mut CanonicalBytes, signature: &TensorSignature) {
    canonical.field_str("element", &signature.element);
    canonical.field_u64("rank", signature.shape.len() as u64);
    for dim in &signature.shape {
        canonical.field_u64("dim", *dim);
    }
}

fn hash_attrs(canonical: &mut CanonicalBytes, attrs: &[CanonicalAttr]) {
    canonical.field_u64("attr_count", attrs.len() as u64);
    for attr in attrs {
        canonical.field_str("attr_name", &attr.name);
        hash_attr_value(canonical, &attr.value);
    }
}

fn hash_attr_value(canonical: &mut CanonicalBytes, value: &HirAttrValue) {
    match value {
        HirAttrValue::Number(text) => {
            canonical.field_u64("attr_kind", 0);
            canonical.field_str("attr_number", text);
        }
        HirAttrValue::Bool(value) => {
            canonical.field_u64("attr_kind", 1);
            canonical.field_bool("attr_bool", *value);
        }
        HirAttrValue::String(value) => {
            canonical.field_u64("attr_kind", 2);
            canonical.field_str("attr_string", value);
        }
        HirAttrValue::Name(value) => {
            canonical.field_u64("attr_kind", 3);
            canonical.field_str("attr_name_value", value);
        }
        HirAttrValue::List(items) => {
            canonical.field_u64("attr_kind", 4);
            canonical.field_u64("attr_list_len", items.len() as u64);
            for item in items {
                hash_attr_value(canonical, item);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionProgram {
    pub graphs: Vec<ExecutionGraph>,
}

impl ExecutionProgram {
    #[must_use]
    pub fn graph(&self, id: ExecutionModuleId) -> Option<&ExecutionGraph> {
        self.graphs.iter().find(|graph| graph.id == id)
    }
}

pub trait ExecutionSemanticsRegistry {
    fn check_action(
        &self,
        reference_contract: &ResolvedNumerics,
        mode: &str,
        callee: &str,
        inputs: &[TensorSignature],
        outputs: &[TensorSignature],
        attrs: &[CanonicalAttr],
        span: Span,
    ) -> Result<ActionSemanticsEvidence, Diagnostic>;

    fn check_encoder(
        &self,
        encoder: &str,
        semantic: &TensorSignature,
        execution: &TensorSignature,
        span: Span,
    ) -> Result<Option<ExactAdapterEvidence>, Diagnostic>;

    fn check_decoder(
        &self,
        decoder: &str,
        execution: &TensorSignature,
        semantic: &TensorSignature,
        span: Span,
    ) -> Result<Option<ExactAdapterEvidence>, Diagnostic>;
}

/// Registered execution semantics for Core direct and weak proof rules.
///
/// Book reference: Chapter 1, Definition 1.9 and Figure 1.3. Direct-reference
/// actions reuse the semantic intrinsic type contract without merging the
/// semantic and execution graphs.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoreExecutionRegistry;

impl CoreExecutionRegistry {
    fn mode_supported(mode: &str) -> bool {
        matches!(mode, "exact_f64" | "real_exact" | "exact" | "fp32_strict")
    }

    fn identity_adapter(name: &str) -> bool {
        matches!(name, "identity_f64" | "identity_fp32" | "identity" | "id")
    }

    fn trusted_totality() -> PureDetTotalEvidence {
        PureDetTotalEvidence {
            provenance: EvidenceProvenance::TrustedDefinition,
        }
    }

    fn require_reference_mode(
        reference_contract: &ResolvedNumerics,
        mode: &str,
        callee: &str,
        span: Span,
    ) -> Result<ExactReferenceEvidence, Diagnostic> {
        if mode != reference_contract.name {
            return Err(Diagnostic::new(
                "E0304",
                format!(
                    "registered exact execution rule `{callee}` requires reference mode `{}`, found `{mode}`",
                    reference_contract.name
                ),
                span,
            ));
        }
        Ok(ExactReferenceEvidence {
            reference_contract: reference_contract.id,
            provenance: EvidenceProvenance::TrustedDefinition,
        })
    }

    fn check_same_signatures(
        callee: &str,
        inputs: &[TensorSignature],
        outputs: &[TensorSignature],
        input_count: usize,
        output_count: usize,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if inputs.len() != input_count || outputs.len() != output_count {
            return Err(Diagnostic::new(
                "E0305",
                format!(
                    "execution intrinsic `{callee}` expects {input_count} input(s) and {output_count} output(s)"
                ),
                span,
            ));
        }
        let Some(first) = inputs.first().or_else(|| outputs.first()) else {
            return Ok(());
        };
        if inputs
            .iter()
            .chain(outputs)
            .any(|signature| signature != first)
        {
            return Err(Diagnostic::new(
                "E0306",
                format!("execution intrinsic `{callee}` requires identical tensor signatures"),
                span,
            ));
        }
        Ok(())
    }

    fn number_attr<'a>(
        attrs: &'a [CanonicalAttr],
        name: &str,
        callee: &str,
        span: Span,
    ) -> Result<&'a str, Diagnostic> {
        let Some(attr) = attrs.iter().find(|attr| attr.name == name) else {
            return Err(Diagnostic::new(
                "E0307",
                format!("execution intrinsic `{callee}` requires numeric attribute `{name}`"),
                span,
            ));
        };
        match &attr.value {
            HirAttrValue::Number(text) => Ok(text),
            _ => Err(Diagnostic::new(
                "E0307",
                format!("execution intrinsic `{callee}` requires numeric attribute `{name}`"),
                attr.span,
            )),
        }
    }

    fn unsigned_attr(
        attrs: &[CanonicalAttr],
        name: &str,
        callee: &str,
        span: Span,
    ) -> Result<u64, Diagnostic> {
        let text = Self::number_attr(attrs, name, callee, span)?;
        text.parse::<u64>().map_err(|_| {
            Diagnostic::new(
                "E0308",
                format!(
                    "execution intrinsic `{callee}` requires `{name}` to be a non-negative integer"
                ),
                span,
            )
        })
    }

    fn require_attr_names(
        attrs: &[CanonicalAttr],
        expected: &[&str],
        callee: &str,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if attrs.len() != expected.len()
            || attrs
                .iter()
                .zip(expected)
                .any(|(attr, expected)| attr.name != *expected)
        {
            return Err(Diagnostic::new(
                "E0309",
                format!(
                    "execution intrinsic `{callee}` requires exactly attributes ({})",
                    expected.join(", ")
                ),
                span,
            ));
        }
        Ok(())
    }
}

impl ExecutionSemanticsRegistry for CoreExecutionRegistry {
    fn check_action(
        &self,
        reference_contract: &ResolvedNumerics,
        mode: &str,
        callee: &str,
        inputs: &[TensorSignature],
        outputs: &[TensorSignature],
        attrs: &[CanonicalAttr],
        span: Span,
    ) -> Result<ActionSemanticsEvidence, Diagnostic> {
        if !Self::mode_supported(mode) {
            return Err(Diagnostic::new(
                "E0302",
                format!("execution semantic mode `{mode}` is not registered in Core 0.1"),
                span,
            ));
        }
        if callee == "synchronize" {
            if !inputs.is_empty() || !outputs.is_empty() || !attrs.is_empty() {
                return Err(Diagnostic::new(
                    "E0303",
                    "operational intrinsic `synchronize` expects no inputs, outputs, or attributes",
                    span,
                ));
            }
            return Ok(ActionSemanticsEvidence {
                totality: Self::trusted_totality(),
                exact_reference: None,
                registered_rule: RegisteredExecutionRule::OperationalStutter,
            });
        }
        if callee == "fused_add_const_scale" {
            let exact_reference =
                Self::require_reference_mode(reference_contract, mode, callee, span)?;
            Self::check_same_signatures(callee, inputs, outputs, 1, 1, span)?;
            Self::require_attr_names(attrs, &["alpha", "value"], callee, span)?;
            Self::number_attr(attrs, "alpha", callee, span)?;
            Self::number_attr(attrs, "value", callee, span)?;
            return Ok(ActionSemanticsEvidence {
                totality: Self::trusted_totality(),
                exact_reference: Some(exact_reference),
                registered_rule: RegisteredExecutionRule::FusedAddConstScale,
            });
        }
        if callee == "fused_conv2d_relu" {
            let exact_reference =
                Self::require_reference_mode(reference_contract, mode, callee, span)?;
            let totality =
                CoreSemanticRegistry.check_occurrence("conv2d", inputs, outputs, attrs, span)?;
            return Ok(ActionSemanticsEvidence {
                totality,
                exact_reference: Some(exact_reference),
                registered_rule: RegisteredExecutionRule::FusedConv2dRelu,
            });
        }
        if callee == "tile_add_partial" {
            Self::require_reference_mode(reference_contract, mode, callee, span)?;
            Self::check_same_signatures(callee, inputs, outputs, 2, 1, span)?;
            Self::require_attr_names(attrs, &["count", "index"], callee, span)?;
            let count = Self::unsigned_attr(attrs, "count", callee, span)?;
            let index = Self::unsigned_attr(attrs, "index", callee, span)?;
            if count == 0 || index >= count {
                return Err(Diagnostic::new(
                    "E0310",
                    format!("execution intrinsic `{callee}` requires count > 0 and index < count"),
                    span,
                ));
            }
            return Ok(ActionSemanticsEvidence {
                totality: Self::trusted_totality(),
                exact_reference: None,
                registered_rule: RegisteredExecutionRule::TileAddPartial,
            });
        }
        if callee == "tile_add_finalize" {
            Self::require_reference_mode(reference_contract, mode, callee, span)?;
            Self::require_attr_names(attrs, &["count"], callee, span)?;
            let count = Self::unsigned_attr(attrs, "count", callee, span)?;
            if count == 0 {
                return Err(Diagnostic::new(
                    "E0310",
                    format!("execution intrinsic `{callee}` requires count > 0"),
                    span,
                ));
            }
            let input_count = usize::try_from(count).map_err(|_| {
                Diagnostic::new(
                    "E0311",
                    format!("execution intrinsic `{callee}` count does not fit this platform"),
                    span,
                )
            })?;
            Self::check_same_signatures(callee, inputs, outputs, input_count, 1, span)?;
            return Ok(ActionSemanticsEvidence {
                totality: Self::trusted_totality(),
                exact_reference: None,
                registered_rule: RegisteredExecutionRule::TileAddFinalize,
            });
        }
        let totality =
            CoreSemanticRegistry.check_occurrence(callee, inputs, outputs, attrs, span)?;
        let exact_reference =
            (mode == reference_contract.name.as_str()).then_some(ExactReferenceEvidence {
                reference_contract: reference_contract.id,
                provenance: EvidenceProvenance::TrustedDefinition,
            });
        Ok(ActionSemanticsEvidence {
            totality,
            exact_reference,
            registered_rule: RegisteredExecutionRule::DirectReference,
        })
    }

    fn check_encoder(
        &self,
        encoder: &str,
        semantic: &TensorSignature,
        execution: &TensorSignature,
        span: Span,
    ) -> Result<Option<ExactAdapterEvidence>, Diagnostic> {
        if !Self::identity_adapter(encoder) {
            return Err(Diagnostic::new(
                "E0201",
                format!("encoder `{encoder}` is not registered in Core 0.1"),
                span,
            ));
        }
        if semantic != execution {
            return Err(Diagnostic::new(
                "E0202",
                format!("identity encoder `{encoder}` requires identical semantic and execution signatures"),
                span,
            ));
        }
        Ok(Some(ExactAdapterEvidence {
            provenance: EvidenceProvenance::TrustedDefinition,
        }))
    }

    fn check_decoder(
        &self,
        decoder: &str,
        execution: &TensorSignature,
        semantic: &TensorSignature,
        span: Span,
    ) -> Result<Option<ExactAdapterEvidence>, Diagnostic> {
        if !Self::identity_adapter(decoder) {
            return Err(Diagnostic::new(
                "E0203",
                format!("decoder `{decoder}` is not registered in Core 0.1"),
                span,
            ));
        }
        if semantic != execution {
            return Err(Diagnostic::new(
                "E0204",
                format!("identity decoder `{decoder}` requires identical execution and semantic signatures"),
                span,
            ));
        }
        Ok(Some(ExactAdapterEvidence {
            provenance: EvidenceProvenance::TrustedDefinition,
        }))
    }
}

pub fn lower(
    hir: &ResolvedProgram,
    semantics: &SemanticProgram,
) -> Result<ExecutionProgram, Diagnostic> {
    lower_with_registry(hir, semantics, &CoreExecutionRegistry)
}

pub fn lower_with_registry(
    hir: &ResolvedProgram,
    semantics: &SemanticProgram,
    registry: &dyn ExecutionSemanticsRegistry,
) -> Result<ExecutionProgram, Diagnostic> {
    let mut graphs = Vec::with_capacity(hir.execution_modules.len());
    for module in &hir.execution_modules {
        let target = semantics.graph(module.target).ok_or_else(|| {
            Diagnostic::new(
                "E0101",
                format!(
                    "execution `{}` refers to a missing Semantic IR target",
                    module.name
                ),
                module.span,
            )
        })?;
        let reference_contract = hir
            .numerics
            .iter()
            .find(|contract| contract.id == target.contract)
            .ok_or_else(|| {
                Diagnostic::new(
                    "E0100",
                    format!(
                        "execution `{}` refers to a semantic target with a missing numerical contract",
                        module.name
                    ),
                    module.span,
                )
            })?;
        graphs.push(lower_graph(module, target, reference_contract, registry)?);
    }
    graphs.sort_by_key(|graph| graph.id);
    Ok(ExecutionProgram { graphs })
}

fn lower_graph(
    module: &ExecutionHir,
    target: &SemanticGraph,
    reference_contract: &ResolvedNumerics,
    registry: &dyn ExecutionSemanticsRegistry,
) -> Result<ExecutionGraph, Diagnostic> {
    let exec_values: Vec<_> = module
        .exec_values
        .iter()
        .map(|value| ExecValue {
            id: value.id,
            name: value.name.clone(),
            signature: value.signature.clone(),
            span: value.span,
        })
        .collect();
    let slots: Vec<_> = module
        .slots
        .iter()
        .map(|slot| Slot {
            id: slot.id,
            name: slot.name.clone(),
            signature: slot.signature.clone(),
            span: slot.span,
        })
        .collect();

    let exec_by_id: HashMap<_, _> = exec_values.iter().map(|value| (value.id, value)).collect();
    let slot_by_id: HashMap<_, _> = slots.iter().map(|slot| (slot.id, slot)).collect();
    let semantic_by_id: HashMap<_, _> = target
        .values
        .iter()
        .map(|value| (value.id, value))
        .collect();

    let mut initial_tags = vec![None; slots.len()];
    let mut encoder = Vec::with_capacity(module.encoder.len());
    let mut initialized_slots = HashSet::new();
    for binding in &module.encoder {
        let semantic = semantic_by_id.get(&binding.semantic_value).ok_or_else(|| {
            Diagnostic::new(
                "E0102",
                "encoder refers to a semantic value outside the target graph",
                binding.span,
            )
        })?;
        let slot = slot_by_id.get(&binding.slot).ok_or_else(|| {
            Diagnostic::new("E0103", "encoder refers to an unknown slot", binding.span)
        })?;
        let exec_value = exec_by_id.get(&binding.exec_value).ok_or_else(|| {
            Diagnostic::new(
                "E0104",
                "encoder refers to an unknown execution value",
                binding.span,
            )
        })?;
        if slot.signature != exec_value.signature {
            return Err(Diagnostic::new(
                "E0105",
                format!(
                    "encoder slot `{}` and execution value `{}` have incompatible signatures",
                    slot.name, exec_value.name
                ),
                binding.span,
            ));
        }
        let exact_adapter = registry.check_encoder(
            &binding.encoder,
            &semantic.signature,
            &exec_value.signature,
            binding.span,
        )?;
        if !initialized_slots.insert(binding.slot) {
            return Err(Diagnostic::new(
                "E0106",
                format!(
                    "slot `{}` is initialized more than once by the encoder",
                    slot.name
                ),
                binding.span,
            ));
        }
        initial_tags[binding.slot.0 as usize] = Some(binding.exec_value);
        encoder.push(EncodeBinding {
            semantic_value: binding.semantic_value,
            slot: binding.slot,
            exec_value: binding.exec_value,
            encoder: binding.encoder.clone(),
            exact_adapter,
            span: binding.span,
        });
    }

    let initially_available_values: HashSet<_> = module
        .encoder
        .iter()
        .map(|binding| binding.exec_value)
        .collect();
    let mut produced_values: HashMap<ExecValueId, (ActionId, Span)> = HashMap::new();

    let mut actions = Vec::with_capacity(module.actions.len());
    for action in &module.actions {
        let mut preconditions = Vec::with_capacity(action.reads.len());
        for read in &action.reads {
            let slot = slot_by_id.get(&read.slot).ok_or_else(|| {
                Diagnostic::new("E0107", "action read refers to an unknown slot", read.span)
            })?;
            let exec_value = exec_by_id.get(&read.exec_value).ok_or_else(|| {
                Diagnostic::new(
                    "E0108",
                    "action read refers to an unknown execution value",
                    read.span,
                )
            })?;
            if slot.signature != exec_value.signature {
                return Err(Diagnostic::new(
                    "E0109",
                    format!(
                        "read of slot `{}` as `{}` has incompatible signatures",
                        slot.name, exec_value.name
                    ),
                    read.span,
                ));
            }
            preconditions.push((read.slot, read.exec_value));
        }

        let input_signatures = action
            .call
            .args
            .iter()
            .map(|id| {
                exec_by_id
                    .get(id)
                    .map(|value| value.signature.clone())
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "E0110",
                            "call argument refers to an unknown execution value",
                            action.call.span,
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let mut effects = Vec::with_capacity(action.call.results.len());
        let mut output_signatures = Vec::with_capacity(action.call.results.len());
        let mut action_output_values = HashSet::new();
        for write in &action.call.results {
            let slot = slot_by_id.get(&write.slot).ok_or_else(|| {
                Diagnostic::new(
                    "E0111",
                    "action write refers to an unknown slot",
                    write.span,
                )
            })?;
            let exec_value = exec_by_id.get(&write.exec_value).ok_or_else(|| {
                Diagnostic::new(
                    "E0112",
                    "action write refers to an unknown execution value",
                    write.span,
                )
            })?;
            if slot.signature != exec_value.signature {
                return Err(Diagnostic::new(
                    "E0113",
                    format!(
                        "write to slot `{}` as `{}` has incompatible signatures",
                        slot.name, exec_value.name
                    ),
                    write.span,
                ));
            }
            if initially_available_values.contains(&write.exec_value) {
                return Err(Diagnostic::new(
                    "E0118",
                    format!("action `{}` attempts to produce initially encoded execution value `{}`; action outputs must use fresh execution identities in Core 0.1", action.name, exec_value.name),
                    write.span,
                ));
            }
            if action_output_values.insert(write.exec_value) {
                if let Some((previous_action, previous_span)) =
                    produced_values.insert(write.exec_value, (action.id, write.span))
                {
                    if previous_action != action.id {
                        return Err(Diagnostic::new(
                            "E0119",
                            format!(
                                "execution value `{}` is produced by more than one action",
                                exec_value.name
                            ),
                            write.span,
                        )
                        .with_secondary(
                            previous_span,
                            "previous execution-value producer is here",
                        ));
                    }
                }
            }
            effects.push((write.slot, write.exec_value));
            output_signatures.push(exec_value.signature.clone());
        }

        let action_semantics = registry.check_action(
            reference_contract,
            &action.mode,
            &action.call.callee,
            &input_signatures,
            &output_signatures,
            &action.call.attrs,
            action.span,
        )?;

        actions.push(Action {
            id: action.id,
            name: action.name.clone(),
            mode: action.mode.clone(),
            callee: action.call.callee.clone(),
            preconditions,
            call_args: action.call.args.clone(),
            effects,
            attrs: action.call.attrs.clone(),
            provenance: action.provenance.clone(),
            summary: action.summary.clone(),
            semantics: action_semantics,
            span: action.span,
        });
    }
    actions.sort_by_key(|action| action.id);

    let (transitive_precedence, predecessors) =
        precedence_closure(actions.len(), &module.primitive_precedence, module.span)?;

    let mut decoder = Vec::with_capacity(module.decoder.len());
    for binding in &module.decoder {
        let slot = slot_by_id.get(&binding.slot).ok_or_else(|| {
            Diagnostic::new("E0114", "decoder refers to an unknown slot", binding.span)
        })?;
        let exec_value = exec_by_id.get(&binding.exec_value).ok_or_else(|| {
            Diagnostic::new(
                "E0115",
                "decoder refers to an unknown execution value",
                binding.span,
            )
        })?;
        let semantic = semantic_by_id.get(&binding.output).ok_or_else(|| {
            Diagnostic::new(
                "E0116",
                "decoder refers to an unknown semantic observation",
                binding.span,
            )
        })?;
        if slot.signature != exec_value.signature {
            return Err(Diagnostic::new(
                "E0117",
                format!(
                    "decoder slot `{}` and execution value `{}` have incompatible signatures",
                    slot.name, exec_value.name
                ),
                binding.span,
            ));
        }
        let exact_adapter = registry.check_decoder(
            &binding.decoder,
            &exec_value.signature,
            &semantic.signature,
            binding.span,
        )?;
        decoder.push(DecoderRequirement {
            slot: binding.slot,
            exec_value: binding.exec_value,
            output: binding.output,
            decoder: binding.decoder.clone(),
            exact_adapter,
            span: binding.span,
        });
    }

    Ok(ExecutionGraph {
        id: module.id,
        name: module.name.clone(),
        target: module.target,
        exec_values,
        slots,
        encoder,
        actions,
        primitive_precedence: module.primitive_precedence.clone(),
        transitive_precedence,
        predecessors,
        initial_tags,
        decoder,
        span: module.span,
    })
}

fn precedence_closure(
    action_count: usize,
    edges: &[(ActionId, ActionId)],
    span: Span,
) -> Result<(Vec<Vec<bool>>, Vec<Vec<ActionId>>), Diagnostic> {
    let mut closure = vec![vec![false; action_count]; action_count];
    for &(before, after) in edges {
        let i = before.0 as usize;
        let j = after.0 as usize;
        if i >= action_count || j >= action_count {
            return Err(Diagnostic::new(
                "E0400",
                "precedence edge references an unknown action",
                span,
            ));
        }
        closure[i][j] = true;
    }

    for k in 0..action_count {
        for i in 0..action_count {
            if !closure[i][k] {
                continue;
            }
            for j in 0..action_count {
                if closure[k][j] {
                    closure[i][j] = true;
                }
            }
        }
    }

    if (0..action_count).any(|i| closure[i][i]) {
        return Err(Diagnostic::new(
            "E0401",
            "primitive execution precedence contains a cycle",
            span,
        ));
    }

    let predecessors = (0..action_count)
        .map(|after| {
            (0..action_count)
                .filter_map(|before| closure[before][after].then_some(ActionId(before as u32)))
                .collect::<Vec<_>>()
        })
        .collect();

    Ok((closure, predecessors))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(source: &str) -> Result<ExecutionProgram, Diagnostic> {
        let ast = ritl_syntax::parse_source(source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let sem = ritl_semantics::lower(&hir)?;
        lower(&hir, &sem)
    }

    #[test]
    fn projected_residual_builds_execution_ir() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let program = build(source).expect("execution IR builds");
        let graph = &program.graphs[0];
        assert_eq!(graph.actions.len(), 6);
        assert_eq!(graph.primitive_precedence.len(), 5);
        assert_eq!(
            graph
                .initial_tags
                .iter()
                .filter(|tag| tag.is_some())
                .count(),
            4
        );
        assert!(graph.transitive_precedence[0][4]);
        assert!(graph.transitive_precedence[3][5]);
        assert!(graph
            .encoder
            .iter()
            .all(|binding| binding.exact_adapter.is_some()));
        assert!(graph
            .decoder
            .iter()
            .all(|binding| binding.exact_adapter.is_some()));
        assert!(graph.actions.iter().all(|action| {
            action.semantics.totality.provenance == EvidenceProvenance::TrustedDefinition
                && action.semantics.exact_reference.is_some()
        }));
    }

    #[test]
    fn book_matmul_bias_relu_keeps_execution_distinct_and_exactly_typed() {
        let source = include_str!("../../../examples/typed_matmul_bias_relu.ritl");
        let program = build(source).expect("book execution candidate builds");
        let graph = &program.graphs[0];

        assert_eq!(graph.actions.len(), 3);
        assert_eq!(graph.primitive_precedence.len(), 2);
        assert_eq!(
            graph
                .actions
                .iter()
                .map(|action| action.callee.as_str())
                .collect::<Vec<_>>(),
            vec!["matmul", "bias_add", "relu"]
        );
        assert!(graph.transitive_precedence[0][2]);
        assert!(graph.actions.iter().all(|action| {
            action.semantics.registered_rule == RegisteredExecutionRule::DirectReference
                && action.semantics.exact_reference.is_some()
        }));
    }

    #[test]
    fn totality_does_not_imply_exact_reference_semantics() {
        let source = include_str!("../../../examples/fork_join_exact.ritl")
            .replace("action F using real_exact", "action F using exact_f64")
            .replace("action G using real_exact", "action G using exact_f64")
            .replace("action H using real_exact", "action H using exact_f64");
        let program = build(&source).expect("total but non-reference execution IR builds");
        let graph = &program.graphs[0];
        assert!(graph.actions.iter().all(|action| {
            action.semantics.totality.provenance == EvidenceProvenance::TrustedDefinition
                && action.semantics.exact_reference.is_none()
        }));
    }

    #[test]
    fn rejects_precedence_cycle() {
        let source = r"
            numerics exact { scalar = real; rounding = exact; fma = allowed; reassociation = allowed; }
            semantic S using exact {
                input x : tensor<f64, []>;
                value y : tensor<f64, []>;
                op f = relu(x) -> y;
                observe y;
            }
            execution E for S {
                exec_value ex_x : tensor<f64, []>;
                exec_value ex_y : tensor<f64, []>;
                slot sx : tensor<f64, []>;
                slot sy : tensor<f64, []>;
                encode { input x -> sx as ex_x using identity_f64; }
                action A using exact_f64 {
                    read sx as ex_x;
                    call relu(ex_x) -> (sy as ex_y);
                }
                action B using exact_f64 { call synchronize() -> (); }
                precedence A < B;
                precedence B < A;
                decode { sy as ex_y -> output y using identity_f64; }
            }
        ";
        let error = build(source).expect_err("precedence cycle rejected");
        assert_eq!(error.code, "E0401");
    }
    #[test]
    fn execution_hash_excludes_provenance_metadata() {
        let source = include_str!("../../../examples/fork_join_exact.ritl");
        let without_provenance = source
            .replace("implements [f];", "implements [];")
            .replace("implements [g];", "implements [];")
            .replace("implements [h];", "implements [];");
        let mut left_program = build(source).expect("left execution");
        let mut right_program = build(&without_provenance).expect("right execution");
        let left = left_program.graphs.remove(0);
        let right = right_program.graphs.remove(0);
        assert_eq!(execution_graph_hash(&left), execution_graph_hash(&right));
    }

    #[test]
    fn core_registry_attaches_registered_weak_summary_rules() {
        let fused = build(include_str!(
            "../../../examples/fused_chain_weak_simulation.ritl"
        ))
        .expect("fused execution IR builds");
        assert_eq!(
            fused.graphs[0].actions[0].semantics.registered_rule,
            RegisteredExecutionRule::FusedAddConstScale
        );
        assert!(fused.graphs[0].actions[0]
            .semantics
            .exact_reference
            .is_some());

        let tiled = build(include_str!(
            "../../../examples/tiled_add_weak_simulation.ritl"
        ))
        .expect("tiled execution IR builds");
        assert_eq!(
            tiled.graphs[0].actions[0].semantics.registered_rule,
            RegisteredExecutionRule::TileAddPartial
        );
        assert_eq!(
            tiled.graphs[0].actions[2].semantics.registered_rule,
            RegisteredExecutionRule::TileAddFinalize
        );
        assert!(tiled.graphs[0]
            .actions
            .iter()
            .all(|action| action.semantics.exact_reference.is_none()));
    }

    #[test]
    fn registered_exact_composite_requires_reference_mode() {
        let source = include_str!("../../../examples/fused_chain_weak_simulation.ritl").replace(
            "action Fused using real_exact",
            "action Fused using exact_f64",
        );
        let error = build(&source).expect_err("non-reference fused mode must be rejected");
        assert_eq!(error.code, "E0304");
    }

    #[test]
    fn execution_hash_excludes_summary_but_includes_registered_rule() {
        let source = include_str!("../../../examples/fused_chain_weak_simulation.ritl");
        let changed_summary = source.replace(
            "summary exact [add1, scale2];",
            "summary exact [scale2, add1];",
        );
        let left = build(source).expect("left execution").graphs.remove(0);
        let mut right = build(&changed_summary)
            .expect("right execution")
            .graphs
            .remove(0);
        assert_eq!(execution_graph_hash(&left), execution_graph_hash(&right));

        right.actions[0].semantics.registered_rule = RegisteredExecutionRule::DirectReference;
        assert_ne!(execution_graph_hash(&left), execution_graph_hash(&right));
    }
}
