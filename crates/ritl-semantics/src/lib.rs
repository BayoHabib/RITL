#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet, VecDeque};

use ritl_diagnostics::{Diagnostic, Span};
use ritl_hash::{CanonicalBytes, Digest};
use ritl_hir::{
    CanonicalAttr, HirAttrValue, NumericsId, ResolvedNumerics, ResolvedProgram, SemanticHir,
    SemanticModuleId, SemanticOpId, SemanticRole, SemanticValueId, TensorSignature,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceProvenance {
    TrustedDefinition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PureDetTotalEvidence {
    pub provenance: EvidenceProvenance,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticValue {
    pub id: SemanticValueId,
    pub name: String,
    pub role: SemanticRole,
    pub signature: TensorSignature,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticOp {
    pub id: SemanticOpId,
    pub name: String,
    pub intrinsic: String,
    pub inputs: Vec<SemanticValueId>,
    pub outputs: Vec<SemanticValueId>,
    pub attrs: Vec<CanonicalAttr>,
    pub evidence: PureDetTotalEvidence,
    pub span: Span,
}

/// Book reference: Chapter 1, Definitions 1.4 and 1.5 — semantic port graph
/// and its well-formedness obligations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticGraph {
    pub id: SemanticModuleId,
    pub name: String,
    pub contract: NumericsId,
    pub values: Vec<SemanticValue>,
    pub ops: Vec<SemanticOp>,
    pub inputs: Vec<SemanticValueId>,
    pub parameters: Vec<SemanticValueId>,
    pub observations: Vec<SemanticValueId>,
    /// Direct semantic dependency edges o -> o'.
    pub direct_dependencies: Vec<(SemanticOpId, SemanticOpId)>,
    /// A deterministic topological ordering, used for auditing/reference evaluation.
    pub topological_order: Vec<SemanticOpId>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticProgram {
    pub graphs: Vec<SemanticGraph>,
}

impl SemanticProgram {
    #[must_use]
    pub fn graph(&self, id: SemanticModuleId) -> Option<&SemanticGraph> {
        self.graphs.iter().find(|graph| graph.id == id)
    }
}

#[must_use]
pub fn numerical_contract_hash(contract: &ResolvedNumerics) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.reference-numerical-contract.v1");
    canonical.field_str("scalar", &contract.scalar);
    canonical.field_str("rounding", &contract.rounding);
    canonical.field_str("fma", &contract.fma);
    canonical.field_str("reassociation", &contract.reassociation);
    canonical.field_bool("has_reduction", contract.reduction.is_some());
    if let Some(reduction) = &contract.reduction {
        canonical.field_str("reduction_order", &reduction.order);
        canonical.field_str("reduction_accumulator", &reduction.accumulator);
        canonical.field_bool("round_after_each_step", reduction.round_after_each_step);
    }
    canonical.finish()
}

#[must_use]
pub fn semantic_graph_hash(graph: &SemanticGraph) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.semantic-graph.v1");
    canonical.field_u64("value_count", graph.values.len() as u64);
    for value in &graph.values {
        canonical.field_u64("value_id", u64::from(value.id.0));
        canonical.field_u64(
            "role",
            match value.role {
                SemanticRole::Input => 0,
                SemanticRole::Param => 1,
                SemanticRole::Value => 2,
            },
        );
        hash_signature(&mut canonical, &value.signature);
    }
    canonical.field_u64("op_count", graph.ops.len() as u64);
    for op in &graph.ops {
        canonical.field_u64("op_id", u64::from(op.id.0));
        canonical.field_str("intrinsic", &op.intrinsic);
        canonical.field_u64("input_count", op.inputs.len() as u64);
        for input in &op.inputs {
            canonical.field_u64("input", u64::from(input.0));
        }
        canonical.field_u64("output_count", op.outputs.len() as u64);
        for output in &op.outputs {
            canonical.field_u64("output", u64::from(output.0));
        }
        hash_attrs(&mut canonical, &op.attrs);
    }
    canonical.field_u64("observation_count", graph.observations.len() as u64);
    for output in &graph.observations {
        canonical.field_u64("observation", u64::from(output.0));
    }
    canonical.finish()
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

pub trait SemanticIntrinsicRegistry {
    /// Validates one intrinsic occurrence and returns its semantic evidence.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic if the intrinsic is unknown or its signature and
    /// attributes do not satisfy the registry contract.
    fn check_occurrence(
        &self,
        intrinsic: &str,
        inputs: &[TensorSignature],
        outputs: &[TensorSignature],
        attrs: &[CanonicalAttr],
        span: Span,
    ) -> Result<PureDetTotalEvidence, Diagnostic>;
}

/// Trusted finite Core semantic intrinsic environment.
///
/// Book reference: Chapter 1, Definition 1.4, Figure 1.1 and Example 1.6.
/// In particular, `matmul` preserves ordered ports and `bias_add` implements
/// the typed final-dimension broadcast used by the textbook graph.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoreSemanticRegistry;

impl SemanticIntrinsicRegistry for CoreSemanticRegistry {
    fn check_occurrence(
        &self,
        intrinsic: &str,
        inputs: &[TensorSignature],
        outputs: &[TensorSignature],
        attrs: &[CanonicalAttr],
        span: Span,
    ) -> Result<PureDetTotalEvidence, Diagnostic> {
        match intrinsic {
            "relu" => check_unary_same(intrinsic, inputs, outputs, attrs, span)?,
            "add" => check_binary_same(intrinsic, inputs, outputs, attrs, span)?,
            "matmul" => check_matmul(inputs, outputs, attrs, span)?,
            "bias_add" => check_bias_add(inputs, outputs, attrs, span)?,
            "scale" | "add_const" => {
                check_unary_scalar_attr(intrinsic, inputs, outputs, attrs, span)?;
            }
            "conv2d" => check_conv2d(inputs, outputs, attrs, span)?,
            other => {
                return Err(Diagnostic::new(
                    "S0401",
                    format!("semantic intrinsic `{other}` is not registered in the Core semantic registry"),
                    span,
                ));
            }
        }

        Ok(PureDetTotalEvidence {
            provenance: EvidenceProvenance::TrustedDefinition,
        })
    }
}

/// Builds the semantic IR with the Core intrinsic registry.
///
/// # Errors
///
/// Returns a diagnostic when a semantic graph is invalid.
pub fn lower(program: &ResolvedProgram) -> Result<SemanticProgram, Diagnostic> {
    lower_with_registry(program, &CoreSemanticRegistry)
}

/// Builds the semantic IR with an explicit intrinsic registry.
///
/// # Errors
///
/// Returns a diagnostic when a semantic graph or intrinsic occurrence is invalid.
pub fn lower_with_registry(
    program: &ResolvedProgram,
    registry: &dyn SemanticIntrinsicRegistry,
) -> Result<SemanticProgram, Diagnostic> {
    let mut graphs = Vec::with_capacity(program.semantic_modules.len());
    for module in &program.semantic_modules {
        graphs.push(lower_graph(module, registry)?);
    }
    graphs.sort_by_key(|graph| graph.id);
    Ok(SemanticProgram { graphs })
}

#[allow(clippy::too_many_lines)]
fn lower_graph(
    module: &SemanticHir,
    registry: &dyn SemanticIntrinsicRegistry,
) -> Result<SemanticGraph, Diagnostic> {
    let values: Vec<_> = module
        .values
        .iter()
        .map(|value| SemanticValue {
            id: value.id,
            name: value.name.clone(),
            role: value.role,
            signature: value.signature.clone(),
            span: value.span,
        })
        .collect();

    let value_by_id: HashMap<_, _> = values.iter().map(|value| (value.id, value)).collect();
    let mut producer: HashMap<SemanticValueId, (SemanticOpId, Span)> = HashMap::new();

    let mut inputs = Vec::new();
    let mut parameters = Vec::new();
    for value in &values {
        match value.role {
            SemanticRole::Input => inputs.push(value.id),
            SemanticRole::Param => parameters.push(value.id),
            SemanticRole::Value => {}
        }
    }

    let mut ops = Vec::with_capacity(module.ops.len());
    for op in &module.ops {
        let input_signatures = op
            .inputs
            .iter()
            .map(|id| {
                value_by_id
                    .get(id)
                    .map(|value| value.signature.clone())
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "S0101",
                            format!(
                                "operator `{}` refers to an unknown semantic input id {:?}",
                                op.name, id
                            ),
                            op.span,
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let output_signatures = op
            .outputs
            .iter()
            .map(|id| {
                value_by_id
                    .get(id)
                    .map(|value| value.signature.clone())
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "S0102",
                            format!(
                                "operator `{}` refers to an unknown semantic output id {:?}",
                                op.name, id
                            ),
                            op.span,
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;

        for output in &op.outputs {
            let value = value_by_id.get(output).ok_or_else(|| {
                Diagnostic::new("S0102", "unknown semantic output value", op.span)
            })?;
            if matches!(value.role, SemanticRole::Input | SemanticRole::Param) {
                return Err(Diagnostic::new(
                    "S0103",
                    format!(
                        "semantic source `{}` cannot be produced by operator `{}`",
                        value.name, op.name
                    ),
                    op.span,
                )
                .with_secondary(value.span, "source value declared here"));
            }
            if let Some((previous_op, previous_span)) = producer.insert(*output, (op.id, op.span)) {
                return Err(Diagnostic::new(
                    "S0104",
                    format!(
                        "semantic value `{}` has multiple producers (including {:?})",
                        value.name, previous_op
                    ),
                    op.span,
                )
                .with_secondary(previous_span, "previous producer is here"));
            }
        }

        let evidence = registry.check_occurrence(
            &op.intrinsic,
            &input_signatures,
            &output_signatures,
            &op.attrs,
            op.span,
        )?;

        ops.push(SemanticOp {
            id: op.id,
            name: op.name.clone(),
            intrinsic: op.intrinsic.clone(),
            inputs: op.inputs.clone(),
            outputs: op.outputs.clone(),
            attrs: op.attrs.clone(),
            evidence,
            span: op.span,
        });
    }

    for value in &values {
        if value.role == SemanticRole::Value && !producer.contains_key(&value.id) {
            return Err(Diagnostic::new(
                "S0105",
                format!("semantic value `{}` has no producer", value.name),
                value.span,
            ));
        }
    }

    let mut direct_set = HashSet::new();
    let mut direct_dependencies = Vec::new();
    for consumer in &ops {
        for input in &consumer.inputs {
            if let Some((producer_op, _)) = producer.get(input) {
                if direct_set.insert((*producer_op, consumer.id)) {
                    direct_dependencies.push((*producer_op, consumer.id));
                }
            }
        }
    }
    direct_dependencies.sort_unstable();

    let topological_order = topo_sort(&ops, &direct_dependencies, module.span)?;

    for observation in &module.observations {
        if !value_by_id.contains_key(observation) {
            return Err(Diagnostic::new(
                "S0106",
                "semantic observation refers to an unknown value",
                module.span,
            ));
        }
    }

    Ok(SemanticGraph {
        id: module.id,
        name: module.name.clone(),
        contract: module.contract,
        values,
        ops,
        inputs,
        parameters,
        observations: module.observations.clone(),
        direct_dependencies,
        topological_order,
        span: module.span,
    })
}

fn topo_sort(
    ops: &[SemanticOp],
    edges: &[(SemanticOpId, SemanticOpId)],
    span: Span,
) -> Result<Vec<SemanticOpId>, Diagnostic> {
    let mut indegree: HashMap<SemanticOpId, usize> = ops.iter().map(|op| (op.id, 0usize)).collect();
    let mut successors: HashMap<SemanticOpId, Vec<SemanticOpId>> =
        ops.iter().map(|op| (op.id, Vec::new())).collect();

    for &(before, after) in edges {
        *indegree.entry(after).or_default() += 1;
        successors.entry(before).or_default().push(after);
    }
    for next in successors.values_mut() {
        next.sort_unstable();
    }

    let mut ready: Vec<_> = indegree
        .iter()
        .filter_map(|(&id, &degree)| (degree == 0).then_some(id))
        .collect();
    ready.sort_unstable();
    let mut queue: VecDeque<_> = ready.into();
    let mut order = Vec::with_capacity(ops.len());

    while let Some(id) = queue.pop_front() {
        order.push(id);
        if let Some(next) = successors.get(&id) {
            for &succ in next {
                let degree = indegree
                    .get_mut(&succ)
                    .expect("successor has indegree entry");
                *degree -= 1;
                if *degree == 0 {
                    let pos = queue
                        .iter()
                        .position(|queued| *queued > succ)
                        .unwrap_or(queue.len());
                    queue.insert(pos, succ);
                }
            }
        }
    }

    if order.len() != ops.len() {
        return Err(Diagnostic::new(
            "S0301",
            "semantic dependency graph contains a cycle",
            span,
        ));
    }

    Ok(order)
}

fn check_unary_same(
    intrinsic: &str,
    inputs: &[TensorSignature],
    outputs: &[TensorSignature],
    attrs: &[CanonicalAttr],
    span: Span,
) -> Result<(), Diagnostic> {
    require_arity(intrinsic, inputs, 1, outputs, 1, span)?;
    require_no_attrs(intrinsic, attrs, span)?;
    if inputs[0] != outputs[0] {
        return Err(type_error(
            intrinsic,
            "input and output tensor signatures must be identical",
            span,
        ));
    }
    Ok(())
}

fn check_binary_same(
    intrinsic: &str,
    inputs: &[TensorSignature],
    outputs: &[TensorSignature],
    attrs: &[CanonicalAttr],
    span: Span,
) -> Result<(), Diagnostic> {
    require_arity(intrinsic, inputs, 2, outputs, 1, span)?;
    require_no_attrs(intrinsic, attrs, span)?;
    if inputs[0] != inputs[1] || inputs[0] != outputs[0] {
        return Err(type_error(
            intrinsic,
            "both inputs and the output must have identical tensor signatures",
            span,
        ));
    }
    Ok(())
}

/// Book reference: Chapter 1, Figure 1.1 and Example 1.6 (`F_omm`).
fn check_matmul(
    inputs: &[TensorSignature],
    outputs: &[TensorSignature],
    attrs: &[CanonicalAttr],
    span: Span,
) -> Result<(), Diagnostic> {
    require_arity("matmul", inputs, 2, outputs, 1, span)?;
    require_no_attrs("matmul", attrs, span)?;
    let left = &inputs[0];
    let right = &inputs[1];
    let output = &outputs[0];
    if left.shape.len() != 2 || right.shape.len() != 2 || output.shape.len() != 2 {
        return Err(type_error(
            "matmul",
            "expects rank-2 left input, right input, and output tensors",
            span,
        ));
    }
    if left.element != right.element || left.element != output.element {
        return Err(type_error(
            "matmul",
            "left input, right input, and output element types must match",
            span,
        ));
    }
    if left.shape[1] != right.shape[0] {
        return Err(type_error(
            "matmul",
            "ordered input ports have incompatible inner dimensions",
            span,
        ));
    }
    let expected = [left.shape[0], right.shape[1]];
    if output.shape.as_slice() != expected {
        return Err(type_error(
            "matmul",
            &format!(
                "output shape must be [{}, {}], found {:?}",
                expected[0], expected[1], output.shape
            ),
            span,
        ));
    }
    Ok(())
}

/// Book reference: Chapter 1, Figure 1.1 and Example 1.6 (`F_obias`).
fn check_bias_add(
    inputs: &[TensorSignature],
    outputs: &[TensorSignature],
    attrs: &[CanonicalAttr],
    span: Span,
) -> Result<(), Diagnostic> {
    require_arity("bias_add", inputs, 2, outputs, 1, span)?;
    require_no_attrs("bias_add", attrs, span)?;
    let matrix = &inputs[0];
    let bias = &inputs[1];
    let output = &outputs[0];
    if matrix.shape.len() != 2 || bias.shape.len() != 1 || output.shape.len() != 2 {
        return Err(type_error(
            "bias_add",
            "expects a rank-2 matrix, rank-1 bias, and rank-2 output",
            span,
        ));
    }
    if matrix.element != bias.element || matrix.element != output.element {
        return Err(type_error(
            "bias_add",
            "matrix, bias, and output element types must match",
            span,
        ));
    }
    if bias.shape[0] != matrix.shape[1] {
        return Err(type_error(
            "bias_add",
            "bias extent must equal the matrix's final dimension",
            span,
        ));
    }
    if output != matrix {
        return Err(type_error(
            "bias_add",
            "output signature must equal the matrix input signature",
            span,
        ));
    }
    Ok(())
}

fn check_unary_scalar_attr(
    intrinsic: &str,
    inputs: &[TensorSignature],
    outputs: &[TensorSignature],
    attrs: &[CanonicalAttr],
    span: Span,
) -> Result<(), Diagnostic> {
    require_arity(intrinsic, inputs, 1, outputs, 1, span)?;
    if inputs[0] != outputs[0] {
        return Err(type_error(
            intrinsic,
            "input and output tensor signatures must be identical",
            span,
        ));
    }
    let expected = if intrinsic == "scale" {
        "alpha"
    } else {
        "value"
    };
    if attrs.len() != 1
        || attrs[0].name != expected
        || !matches!(attrs[0].value, HirAttrValue::Number(_))
    {
        return Err(Diagnostic::new(
            "S0203",
            format!("intrinsic `{intrinsic}` requires exactly one numeric `{expected}` attribute"),
            span,
        ));
    }
    Ok(())
}

fn check_conv2d(
    inputs: &[TensorSignature],
    outputs: &[TensorSignature],
    attrs: &[CanonicalAttr],
    span: Span,
) -> Result<(), Diagnostic> {
    require_arity("conv2d", inputs, 2, outputs, 1, span)?;
    let x = &inputs[0];
    let w = &inputs[1];
    let y = &outputs[0];
    if x.shape.len() != 4 || w.shape.len() != 4 || y.shape.len() != 4 {
        return Err(type_error(
            "conv2d",
            "expects rank-4 NCHW input, OIHW weight, and rank-4 output",
            span,
        ));
    }
    if x.element != w.element || x.element != y.element {
        return Err(type_error(
            "conv2d",
            "input, weight, and output element types must match",
            span,
        ));
    }

    let stride = pair_attr(attrs, "stride", [1, 1], span)?;
    let padding = pair_attr(attrs, "padding", [0, 0], span)?;
    let dilation = pair_attr(attrs, "dilation", [1, 1], span)?;
    let groups = scalar_u64_attr(attrs, "groups", 1, span)?;
    reject_unknown_attrs(
        attrs,
        &["stride", "padding", "dilation", "groups"],
        "conv2d",
        span,
    )?;

    if stride[0] == 0 || stride[1] == 0 || dilation[0] == 0 || dilation[1] == 0 || groups == 0 {
        return Err(Diagnostic::new(
            "S0204",
            "conv2d stride, dilation, and groups must be positive",
            span,
        ));
    }

    let batch = x.shape[0];
    let cin = x.shape[1];
    let cout = w.shape[0];
    let weight_cin = w.shape[1];
    if !cin.is_multiple_of(groups) || !cout.is_multiple_of(groups) || weight_cin != cin / groups {
        return Err(type_error(
            "conv2d",
            "channel/group dimensions are inconsistent",
            span,
        ));
    }
    if y.shape[0] != batch || y.shape[1] != cout {
        return Err(type_error(
            "conv2d",
            "output batch/channel dimensions are inconsistent",
            span,
        ));
    }

    let expected_h = conv_extent(
        x.shape[2],
        w.shape[2],
        padding[0],
        stride[0],
        dilation[0],
        span,
    )?;
    let expected_w = conv_extent(
        x.shape[3],
        w.shape[3],
        padding[1],
        stride[1],
        dilation[1],
        span,
    )?;
    if y.shape[2] != expected_h || y.shape[3] != expected_w {
        return Err(Diagnostic::new(
            "S0205",
            format!(
                "conv2d output shape mismatch: expected spatial [{expected_h}, {expected_w}], found [{}, {}]",
                y.shape[2], y.shape[3]
            ),
            span,
        ));
    }
    Ok(())
}

fn conv_extent(
    input: u64,
    kernel: u64,
    padding: u64,
    stride: u64,
    dilation: u64,
    span: Span,
) -> Result<u64, Diagnostic> {
    let effective_kernel = dilation
        .checked_mul(kernel.saturating_sub(1))
        .and_then(|value| value.checked_add(1))
        .ok_or_else(|| Diagnostic::new("S0206", "conv2d shape arithmetic overflow", span))?;
    let padded =
        input
            .checked_add(padding.checked_mul(2).ok_or_else(|| {
                Diagnostic::new("S0206", "conv2d shape arithmetic overflow", span)
            })?)
            .ok_or_else(|| Diagnostic::new("S0206", "conv2d shape arithmetic overflow", span))?;
    if padded < effective_kernel {
        return Err(Diagnostic::new(
            "S0207",
            "conv2d effective kernel exceeds padded input extent",
            span,
        ));
    }
    Ok((padded - effective_kernel) / stride + 1)
}

fn require_arity(
    intrinsic: &str,
    inputs: &[TensorSignature],
    expected_inputs: usize,
    outputs: &[TensorSignature],
    expected_outputs: usize,
    span: Span,
) -> Result<(), Diagnostic> {
    if inputs.len() != expected_inputs || outputs.len() != expected_outputs {
        return Err(Diagnostic::new(
            "S0201",
            format!(
                "intrinsic `{intrinsic}` expects {expected_inputs} input(s) and {expected_outputs} output(s), found {} and {}",
                inputs.len(), outputs.len()
            ),
            span,
        ));
    }
    Ok(())
}

fn require_no_attrs(
    intrinsic: &str,
    attrs: &[CanonicalAttr],
    span: Span,
) -> Result<(), Diagnostic> {
    if !attrs.is_empty() {
        return Err(Diagnostic::new(
            "S0202",
            format!("intrinsic `{intrinsic}` does not accept attributes in Core 0.1"),
            span,
        ));
    }
    Ok(())
}

fn reject_unknown_attrs(
    attrs: &[CanonicalAttr],
    allowed: &[&str],
    intrinsic: &str,
    span: Span,
) -> Result<(), Diagnostic> {
    if let Some(attr) = attrs
        .iter()
        .find(|attr| !allowed.contains(&attr.name.as_str()))
    {
        return Err(Diagnostic::new(
            "S0208",
            format!(
                "unknown attribute `{}` for intrinsic `{intrinsic}`",
                attr.name
            ),
            attr.span,
        ));
    }
    let _ = span;
    Ok(())
}

fn pair_attr(
    attrs: &[CanonicalAttr],
    name: &str,
    default: [u64; 2],
    span: Span,
) -> Result<[u64; 2], Diagnostic> {
    let Some(attr) = attrs.iter().find(|attr| attr.name == name) else {
        return Ok(default);
    };
    let HirAttrValue::List(values) = &attr.value else {
        return Err(Diagnostic::new(
            "S0209",
            format!("attribute `{name}` must be a two-element integer list"),
            attr.span,
        ));
    };
    if values.len() != 2 {
        return Err(Diagnostic::new(
            "S0209",
            format!("attribute `{name}` must contain exactly two integers"),
            attr.span,
        ));
    }
    let left = attr_u64(&values[0], name, attr.span)?;
    let right = attr_u64(&values[1], name, attr.span)?;
    let _ = span;
    Ok([left, right])
}

fn scalar_u64_attr(
    attrs: &[CanonicalAttr],
    name: &str,
    default: u64,
    _span: Span,
) -> Result<u64, Diagnostic> {
    let Some(attr) = attrs.iter().find(|attr| attr.name == name) else {
        return Ok(default);
    };
    attr_u64(&attr.value, name, attr.span)
}

fn attr_u64(value: &HirAttrValue, name: &str, span: Span) -> Result<u64, Diagnostic> {
    let HirAttrValue::Number(text) = value else {
        return Err(Diagnostic::new(
            "S0210",
            format!("attribute `{name}` must be an integer"),
            span,
        ));
    };
    if text.chars().any(|c| matches!(c, '.' | 'e' | 'E')) {
        return Err(Diagnostic::new(
            "S0210",
            format!("attribute `{name}` must be an integer"),
            span,
        ));
    }
    text.parse::<u64>().map_err(|_| {
        Diagnostic::new(
            "S0210",
            format!("attribute `{name}` is outside the supported integer range"),
            span,
        )
    })
}

fn type_error(intrinsic: &str, detail: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        "S0200",
        format!("type error in intrinsic `{intrinsic}`: {detail}"),
        span,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_residual_builds_semantic_graph() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let ast = ritl_syntax::parse_source(source).expect("example parses");
        let hir = ritl_hir::lower(&ast).expect("example lowers to HIR");
        let program = lower(&hir).expect("semantic IR builds");
        let graph = &program.graphs[0];

        assert_eq!(graph.values.len(), 10);
        assert_eq!(graph.ops.len(), 6);
        assert_eq!(graph.inputs.len(), 1);
        assert_eq!(graph.parameters.len(), 3);
        assert_eq!(graph.observations.len(), 1);
        assert_eq!(graph.topological_order.len(), 6);
    }

    #[test]
    fn book_matmul_bias_relu_builds_complete_typed_semantic_tuple() {
        let source = include_str!("../../../examples/typed_matmul_bias_relu.ritl");
        let ast = ritl_syntax::parse_source(source).expect("book example parses");
        let hir = ritl_hir::lower(&ast).expect("book example lowers to HIR");
        let program = lower(&hir).expect("typed semantic graph builds");
        let graph = &program.graphs[0];

        assert_eq!(graph.values.len(), 6);
        assert_eq!(graph.ops.len(), 3);
        assert_eq!(graph.inputs.len(), 1);
        assert_eq!(graph.parameters.len(), 2);
        assert_eq!(graph.observations.len(), 1);
        assert_eq!(
            graph
                .ops
                .iter()
                .map(|op| op.intrinsic.as_str())
                .collect::<Vec<_>>(),
            vec!["matmul", "bias_add", "relu"]
        );
        assert_eq!(
            graph.topological_order,
            vec![SemanticOpId(0), SemanticOpId(1), SemanticOpId(2)]
        );
        assert_eq!(
            graph.ops[0].inputs,
            vec![SemanticValueId(0), SemanticValueId(1)]
        );
        assert_eq!(graph.ops[0].outputs, vec![SemanticValueId(3)]);
        assert_eq!(
            graph.ops[1].inputs,
            vec![SemanticValueId(3), SemanticValueId(2)]
        );
        assert_eq!(graph.ops[1].outputs, vec![SemanticValueId(4)]);
        assert_eq!(graph.ops[2].inputs, vec![SemanticValueId(4)]);
        assert_eq!(graph.ops[2].outputs, vec![SemanticValueId(5)]);
    }

    #[test]
    fn book_matmul_bias_relu_rejects_swapped_ports_and_bad_bias_extent() {
        let source = include_str!("../../../examples/typed_matmul_bias_relu.ritl");
        let lower_semantics = |source: &str| {
            let ast = ritl_syntax::parse_source(source).expect("syntax parses");
            let hir = ritl_hir::lower(&ast).expect("HIR resolves");
            lower(&hir)
        };

        let swapped = source.replace("matmul(X, W)", "matmul(W, X)");
        let error = lower_semantics(&swapped).expect_err("ordered ports are significant");
        assert_eq!(error.code, "S0200");
        assert!(error.message.contains("inner dimensions"));

        let bad_bias = source.replace("param b : tensor<f64, [h]>;", "param b : tensor<f64, [3]>;");
        let error = lower_semantics(&bad_bias).expect_err("bad bias extent is rejected");
        assert_eq!(error.code, "S0200");
        assert!(error.message.contains("bias extent"));
    }

    #[test]
    fn rejects_multiple_semantic_producers() {
        let source = r"
            numerics exact { scalar = real; rounding = exact; fma = allowed; reassociation = allowed; }
            semantic S using exact {
                input x : tensor<f64, []>;
                value y : tensor<f64, []>;
                op a = relu(x) -> y;
                op b = relu(x) -> y;
                observe y;
            }
        ";
        let ast = ritl_syntax::parse_source(source).expect("syntax parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let error = lower(&hir).expect_err("multiple producers rejected");
        assert_eq!(error.code, "S0104");
    }
    #[test]
    fn semantic_hash_ignores_source_names_when_resolved_structure_is_same() {
        let left = r"
            numerics exact { scalar = real; rounding = exact; fma = allowed; reassociation = allowed; }
            semantic A using exact {
                input x : tensor<f64, []>;
                value y : tensor<f64, []>;
                op f = relu(x) -> y;
                observe y;
            }
        ";
        let right = r"
            numerics exact { scalar = real; rounding = exact; fma = allowed; reassociation = allowed; }
            semantic Renamed using exact {
                input source : tensor<f64, []>;
                value result : tensor<f64, []>;
                op renamed_op = relu(source) -> result;
                observe result;
            }
        ";
        let build = |source: &str| {
            let ast = ritl_syntax::parse_source(source).expect("parse");
            let hir = ritl_hir::lower(&ast).expect("HIR");
            let mut program = lower(&hir).expect("semantic IR");
            program.graphs.remove(0)
        };
        assert_eq!(
            semantic_graph_hash(&build(left)),
            semantic_graph_hash(&build(right))
        );
    }
}
