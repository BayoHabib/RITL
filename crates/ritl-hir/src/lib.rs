#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap, HashSet};

use ritl_diagnostics::{Diagnostic, Span};
use ritl_syntax::ast;
use ritl_syntax::ast::{DimExpr, SourceFile, TopLevelDecl};
use serde::Serialize;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
        pub struct $name(pub u32);
    };
}

id_type!(NumericsId);
id_type!(SemanticModuleId);
id_type!(ExecutionModuleId);
id_type!(ParameterSetId);
id_type!(DomainId);
id_type!(DiscrepancyId);
id_type!(CertifyId);
id_type!(SemanticValueId);
id_type!(SemanticOpId);
id_type!(ExecValueId);
id_type!(SlotId);
id_type!(ActionId);
id_type!(MaterializationPlanId);
id_type!(MaterializationValueHirId);
id_type!(DataflowId);
id_type!(DataflowAccessHirId);

/// Book reference: Chapter 1, Definition 1.1 — tensor signature.
///
/// Contains only logical scalar type and fixed finite shape; it carries no
/// stride, address, memory level, device, or alias relation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TensorSignature {
    pub element: String,
    pub shape: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResolvedNumerics {
    pub id: NumericsId,
    pub name: String,
    pub scalar: String,
    pub rounding: String,
    pub fma: String,
    pub reassociation: String,
    pub reduction: Option<ResolvedReduction>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResolvedReduction {
    pub order: String,
    pub accumulator: String,
    pub round_after_each_step: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum SemanticRole {
    Input,
    Param,
    Value,
}

impl From<ast::SemanticRole> for SemanticRole {
    fn from(value: ast::SemanticRole) -> Self {
        match value {
            ast::SemanticRole::Input => Self::Input,
            ast::SemanticRole::Param => Self::Param,
            ast::SemanticRole::Value => Self::Value,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SemanticValueHir {
    pub id: SemanticValueId,
    pub name: String,
    pub role: SemanticRole,
    pub signature: TensorSignature,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum HirAttrValue {
    Number(String),
    Bool(bool),
    String(String),
    Name(String),
    List(Vec<HirAttrValue>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CanonicalAttr {
    pub name: String,
    pub value: HirAttrValue,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SemanticOpHir {
    pub id: SemanticOpId,
    pub name: String,
    pub intrinsic: String,
    pub inputs: Vec<SemanticValueId>,
    pub outputs: Vec<SemanticValueId>,
    pub attrs: Vec<CanonicalAttr>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SemanticHir {
    pub id: SemanticModuleId,
    pub name: String,
    pub contract: NumericsId,
    pub values: Vec<SemanticValueHir>,
    pub ops: Vec<SemanticOpHir>,
    pub observations: Vec<SemanticValueId>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExecValueHir {
    pub id: ExecValueId,
    pub name: String,
    pub signature: TensorSignature,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SlotHir {
    pub id: SlotId,
    pub name: String,
    pub signature: TensorSignature,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum SourceKind {
    Input,
    Param,
}

impl From<ast::SourceKind> for SourceKind {
    fn from(value: ast::SourceKind) -> Self {
        match value {
            ast::SourceKind::Input => Self::Input,
            ast::SourceKind::Param => Self::Param,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EncodeBindingHir {
    pub source_kind: SourceKind,
    pub semantic_value: SemanticValueId,
    pub slot: SlotId,
    pub exec_value: ExecValueId,
    pub encoder: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReadBindingHir {
    pub slot: SlotId,
    pub exec_value: ExecValueId,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WriteBindingHir {
    pub slot: SlotId,
    pub exec_value: ExecValueId,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExecutionCallHir {
    pub callee: String,
    pub args: Vec<ExecValueId>,
    pub attrs: Vec<CanonicalAttr>,
    pub results: Vec<WriteBindingHir>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum ActionSummaryHir {
    Exact {
        ops: Vec<SemanticOpId>,
        span: Span,
    },
    Stutter {
        span: Span,
    },
    ByRule {
        rule: String,
        ops: Vec<SemanticOpId>,
        attrs: Vec<CanonicalAttr>,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActionHir {
    pub id: ActionId,
    pub name: String,
    pub mode: String,
    pub reads: Vec<ReadBindingHir>,
    pub call: ExecutionCallHir,
    pub provenance: Vec<SemanticOpId>,
    pub summary: Option<ActionSummaryHir>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DecodeBindingHir {
    pub slot: SlotId,
    pub exec_value: ExecValueId,
    pub output: SemanticValueId,
    pub decoder: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExecutionHir {
    pub id: ExecutionModuleId,
    pub name: String,
    pub target: SemanticModuleId,
    pub exec_values: Vec<ExecValueHir>,
    pub slots: Vec<SlotHir>,
    pub encoder: Vec<EncodeBindingHir>,
    pub actions: Vec<ActionHir>,
    pub primitive_precedence: Vec<(ActionId, ActionId)>,
    pub decoder: Vec<DecodeBindingHir>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MaterializationValueHir {
    pub id: MaterializationValueHirId,
    pub name: String,
    pub content: ExecValueId,
    pub producer: Option<ActionId>,
    pub consumers: Vec<ActionId>,
    pub footprint_bytes: u64,
    pub source: bool,
    pub terminal_retained: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MaterializationPlanHir {
    pub id: MaterializationPlanId,
    pub name: String,
    pub execution: ExecutionModuleId,
    pub baseline_bytes: u64,
    pub values: Vec<MaterializationValueHir>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum DataflowAccessKindHir {
    Read,
    Write,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum DataflowSubsetHir {
    Whole,
    ReindexImage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum DataflowGuardHir {
    Always,
    InBounds,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DataflowDomainDimensionHir {
    pub name: String,
    pub extent: u64,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DataflowAffineTermHir {
    pub dimension: u32,
    pub coefficient: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DataflowAffineExprHir {
    pub constant: i64,
    pub terms: Vec<DataflowAffineTermHir>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DataflowAccessHir {
    pub id: DataflowAccessHirId,
    pub action: ActionId,
    pub kind: DataflowAccessKindHir,
    pub value: ExecValueId,
    pub domain: Vec<DataflowDomainDimensionHir>,
    pub map: Vec<DataflowAffineExprHir>,
    pub subset: DataflowSubsetHir,
    pub guard: DataflowGuardHir,
    pub identity: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DataflowHir {
    pub id: DataflowId,
    pub name: String,
    pub execution: ExecutionModuleId,
    pub accesses: Vec<DataflowAccessHir>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParameterBindingHir {
    pub semantic_value: SemanticValueId,
    pub locator: String,
    pub encoding: String,
    pub sha256: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParameterSetHir {
    pub id: ParameterSetId,
    pub name: String,
    pub target: SemanticModuleId,
    pub bindings: Vec<ParameterBindingHir>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum ResolvedDomainSpec {
    All,
    External(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DomainHir {
    pub id: DomainId,
    pub name: String,
    pub target: SemanticModuleId,
    pub spec: ResolvedDomainSpec,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum ResolvedDiscrepancySpec {
    Exact,
    External(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum DiscrepancyTrait {
    Reflexive,
    Separating,
    Symmetric,
    Triangle,
}

impl From<ast::DiscrepancyTrait> for DiscrepancyTrait {
    fn from(value: ast::DiscrepancyTrait) -> Self {
        match value {
            ast::DiscrepancyTrait::Reflexive => Self::Reflexive,
            ast::DiscrepancyTrait::Separating => Self::Separating,
            ast::DiscrepancyTrait::Symmetric => Self::Symmetric,
            ast::DiscrepancyTrait::Triangle => Self::Triangle,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DiscrepancyHir {
    pub id: DiscrepancyId,
    pub name: String,
    pub target: SemanticModuleId,
    pub spec: ResolvedDiscrepancySpec,
    pub traits: Vec<DiscrepancyTrait>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum SafetyMethodHir {
    SlotAnalysis,
    External(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum ProofMethodHir {
    Construction(String),
    TranslationValidation(String),
    NumericalBound(String),
    External(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CertifyHir {
    pub id: CertifyId,
    pub name: String,
    pub execution: ExecutionModuleId,
    pub target: SemanticModuleId,
    pub parameters: Option<ParameterSetId>,
    pub domain: DomainId,
    pub discrepancy: DiscrepancyId,
    pub tolerance: String,
    pub safety: SafetyMethodHir,
    pub semantics: ProofMethodHir,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResolvedProgram {
    pub constants: Vec<(String, i128)>,
    pub numerics: Vec<ResolvedNumerics>,
    pub semantic_modules: Vec<SemanticHir>,
    pub execution_modules: Vec<ExecutionHir>,
    pub dataflows: Vec<DataflowHir>,
    pub materialization_plans: Vec<MaterializationPlanHir>,
    pub parameter_sets: Vec<ParameterSetHir>,
    pub domains: Vec<DomainHir>,
    pub discrepancies: Vec<DiscrepancyHir>,
    pub certifications: Vec<CertifyHir>,
}

pub const HIR_DUMP_SCHEMA: &str = "ritl.hir";
pub const HIR_DUMP_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HirDumpFormat {
    Text,
    Json,
}

#[derive(Serialize)]
struct HirDumpEnvelope<'a> {
    schema: &'static str,
    schema_version: u32,
    program: &'a ResolvedProgram,
}

/// Serializes the resolved HIR without dropping identifiers, spans, or declarations.
///
/// # Errors
///
/// JSON serialization failures are returned to the caller. Text output is
/// infallible and uses the complete derived debug representation.
pub fn dump_resolved_program(
    program: &ResolvedProgram,
    format: HirDumpFormat,
) -> Result<String, serde_json::Error> {
    match format {
        HirDumpFormat::Text => Ok(format!(
            "RITL HIR dump (schema {HIR_DUMP_SCHEMA}/{HIR_DUMP_SCHEMA_VERSION})\n{program:#?}"
        )),
        HirDumpFormat::Json => serde_json::to_string_pretty(&HirDumpEnvelope {
            schema: HIR_DUMP_SCHEMA,
            schema_version: HIR_DUMP_SCHEMA_VERSION,
            program,
        }),
    }
}

#[derive(Default)]
struct TopLevelNames {
    constants: HashMap<String, Span>,
    numerics: HashMap<String, NumericsId>,
    semantics: HashMap<String, SemanticModuleId>,
    executions: HashMap<String, ExecutionModuleId>,
    dataflows: HashMap<String, DataflowId>,
    materializations: HashMap<String, MaterializationPlanId>,
    parameter_sets: HashMap<String, ParameterSetId>,
    domains: HashMap<String, DomainId>,
    discrepancies: HashMap<String, DiscrepancyId>,
    certifications: HashMap<String, CertifyId>,
}

/// Resolves names and lowers a parsed source file into the typed HIR.
///
/// # Errors
///
/// Returns a diagnostic when declarations cannot be resolved or validated.
pub fn lower(source: &SourceFile) -> Result<ResolvedProgram, Diagnostic> {
    let names = collect_top_level_names(source)?;
    let constants = evaluate_constants(source, &names.constants)?;
    let numerics = lower_numerics(source, &names)?;
    let semantic_modules = lower_semantics(source, &names, &constants)?;
    let execution_modules = lower_executions(source, &names, &constants, &semantic_modules)?;
    let dataflows = lower_dataflows(source, &names, &constants, &execution_modules)?;
    let materialization_plans = lower_materializations(source, &names, &execution_modules)?;
    let parameter_sets = lower_parameter_sets(source, &names, &semantic_modules)?;
    let domains = lower_domains(source, &names)?;
    let discrepancies = lower_discrepancies(source, &names)?;
    let certifications = lower_certifications(
        source,
        &names,
        &execution_modules,
        &parameter_sets,
        &domains,
        &discrepancies,
    )?;

    let mut constant_values: Vec<_> = constants.into_iter().collect();
    constant_values.sort_by(|left, right| left.0.cmp(&right.0));

    Ok(ResolvedProgram {
        constants: constant_values,
        numerics,
        semantic_modules,
        execution_modules,
        dataflows,
        materialization_plans,
        parameter_sets,
        domains,
        discrepancies,
        certifications,
    })
}

#[allow(clippy::too_many_lines)]
fn collect_top_level_names(source: &SourceFile) -> Result<TopLevelNames, Diagnostic> {
    let mut names = TopLevelNames::default();
    let mut numerics_count = 0u32;
    let mut semantic_count = 0u32;
    let mut execution_count = 0u32;
    let mut dataflow_count = 0u32;
    let mut materialization_count = 0u32;
    let mut parameter_set_count = 0u32;
    let mut domain_count = 0u32;
    let mut discrepancy_count = 0u32;
    let mut certify_count = 0u32;

    for decl in &source.decls {
        match decl {
            TopLevelDecl::Const(decl) => {
                if let Some(previous) = names.constants.insert(decl.name.clone(), decl.span) {
                    return Err(duplicate(
                        "N0101", "constant", &decl.name, decl.span, previous,
                    ));
                }
            }
            TopLevelDecl::Numerics(decl) => {
                if names.numerics.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "N0102",
                        format!("duplicate numerical contract `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .numerics
                    .insert(decl.name.clone(), NumericsId(numerics_count));
                numerics_count += 1;
            }
            TopLevelDecl::Semantic(decl) => {
                if names.semantics.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "N0103",
                        format!("duplicate semantic module `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .semantics
                    .insert(decl.name.clone(), SemanticModuleId(semantic_count));
                semantic_count += 1;
            }
            TopLevelDecl::Execution(decl) => {
                if names.executions.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "N0104",
                        format!("duplicate execution module `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .executions
                    .insert(decl.name.clone(), ExecutionModuleId(execution_count));
                execution_count += 1;
            }
            TopLevelDecl::Dataflow(decl) => {
                if names.dataflows.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "D0101",
                        format!("duplicate dataflow declaration `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .dataflows
                    .insert(decl.name.clone(), DataflowId(dataflow_count));
                dataflow_count += 1;
            }
            TopLevelDecl::Materialization(decl) => {
                if names.materializations.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "M1101",
                        format!("duplicate materialization plan `{}`", decl.name),
                        decl.span,
                    ));
                }
                names.materializations.insert(
                    decl.name.clone(),
                    MaterializationPlanId(materialization_count),
                );
                materialization_count += 1;
            }
            TopLevelDecl::Parameters(decl) => {
                if names.parameter_sets.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "N0108",
                        format!("duplicate parameter set `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .parameter_sets
                    .insert(decl.name.clone(), ParameterSetId(parameter_set_count));
                parameter_set_count += 1;
            }
            TopLevelDecl::Domain(decl) => {
                if names.domains.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "N0105",
                        format!("duplicate domain `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .domains
                    .insert(decl.name.clone(), DomainId(domain_count));
                domain_count += 1;
            }
            TopLevelDecl::Discrepancy(decl) => {
                if names.discrepancies.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "N0106",
                        format!("duplicate discrepancy `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .discrepancies
                    .insert(decl.name.clone(), DiscrepancyId(discrepancy_count));
                discrepancy_count += 1;
            }
            TopLevelDecl::Certify(decl) => {
                if names.certifications.contains_key(&decl.name) {
                    return Err(Diagnostic::new(
                        "N0107",
                        format!("duplicate certification `{}`", decl.name),
                        decl.span,
                    ));
                }
                names
                    .certifications
                    .insert(decl.name.clone(), CertifyId(certify_count));
                certify_count += 1;
            }
        }
    }
    Ok(names)
}

fn duplicate(code: &'static str, kind: &str, name: &str, span: Span, previous: Span) -> Diagnostic {
    Diagnostic::new(code, format!("duplicate {kind} `{name}`"), span)
        .with_secondary(previous, "first declaration is here")
}

fn evaluate_constants(
    source: &SourceFile,
    declarations: &HashMap<String, Span>,
) -> Result<HashMap<String, i128>, Diagnostic> {
    let mut exprs: HashMap<String, (&DimExpr, Span)> = HashMap::new();
    for decl in &source.decls {
        if let TopLevelDecl::Const(decl) = decl {
            exprs.insert(decl.name.clone(), (&decl.value, decl.span));
        }
    }

    let mut values = HashMap::new();
    let mut visiting = HashSet::new();
    for name in declarations.keys() {
        eval_const(name, &exprs, &mut values, &mut visiting)?;
    }
    Ok(values)
}

fn eval_const(
    name: &str,
    exprs: &HashMap<String, (&DimExpr, Span)>,
    values: &mut HashMap<String, i128>,
    visiting: &mut HashSet<String>,
) -> Result<i128, Diagnostic> {
    if let Some(value) = values.get(name) {
        return Ok(*value);
    }
    let Some((expr, span)) = exprs.get(name) else {
        return Err(Diagnostic::new(
            "C0101",
            format!("unknown constant `{name}`"),
            Span::default(),
        ));
    };
    if !visiting.insert(name.to_owned()) {
        return Err(Diagnostic::new(
            "C0102",
            format!("constant dependency cycle involving `{name}`"),
            *span,
        ));
    }
    let value = eval_dim_expr(expr, exprs, values, visiting)?;
    visiting.remove(name);
    values.insert(name.to_owned(), value);
    Ok(value)
}

fn eval_dim_expr(
    expr: &DimExpr,
    exprs: &HashMap<String, (&DimExpr, Span)>,
    values: &mut HashMap<String, i128>,
    visiting: &mut HashSet<String>,
) -> Result<i128, Diagnostic> {
    match expr {
        DimExpr::Integer(text, span) => text.parse::<i128>().map_err(|_| {
            Diagnostic::new(
                "C0103",
                format!("integer literal `{text}` is outside the supported constant range"),
                *span,
            )
        }),
        DimExpr::Name(name, span) => {
            if !exprs.contains_key(name) {
                return Err(Diagnostic::new(
                    "C0101",
                    format!("unknown constant `{name}`"),
                    *span,
                ));
            }
            eval_const(name, exprs, values, visiting)
        }
        DimExpr::Add(left, right, span) => checked_bin(
            left,
            right,
            *span,
            exprs,
            values,
            visiting,
            i128::checked_add,
        ),
        DimExpr::Sub(left, right, span) => checked_bin(
            left,
            right,
            *span,
            exprs,
            values,
            visiting,
            i128::checked_sub,
        ),
        DimExpr::Mul(left, right, span) => checked_bin(
            left,
            right,
            *span,
            exprs,
            values,
            visiting,
            i128::checked_mul,
        ),
        DimExpr::Group(inner, _) => eval_dim_expr(inner, exprs, values, visiting),
    }
}

fn checked_bin(
    left: &DimExpr,
    right: &DimExpr,
    span: Span,
    exprs: &HashMap<String, (&DimExpr, Span)>,
    values: &mut HashMap<String, i128>,
    visiting: &mut HashSet<String>,
    op: fn(i128, i128) -> Option<i128>,
) -> Result<i128, Diagnostic> {
    let lhs = eval_dim_expr(left, exprs, values, visiting)?;
    let rhs = eval_dim_expr(right, exprs, values, visiting)?;
    op(lhs, rhs).ok_or_else(|| Diagnostic::new("C0104", "constant arithmetic overflow", span))
}

fn lower_tensor_type(
    ty: &ast::TensorType,
    constants: &HashMap<String, i128>,
) -> Result<TensorSignature, Diagnostic> {
    let mut shape = Vec::with_capacity(ty.shape.len());
    for dim in &ty.shape {
        let value = eval_dim_expr_closed(dim, constants)?;
        if value < 0 || value > i128::from(u64::MAX) {
            return Err(Diagnostic::new(
                "C0201",
                format!("tensor dimension must lie in N0 and fit u64, found `{value}`"),
                dim.span(),
            ));
        }
        shape.push(u64::try_from(value).map_err(|_| {
            Diagnostic::new(
                "C0201",
                format!("tensor dimension must lie in N0 and fit u64, found `{value}`"),
                dim.span(),
            )
        })?);
    }
    Ok(TensorSignature {
        element: ty.element.clone(),
        shape,
    })
}

fn eval_dim_expr_closed(
    expr: &DimExpr,
    constants: &HashMap<String, i128>,
) -> Result<i128, Diagnostic> {
    match expr {
        DimExpr::Integer(text, span) => text
            .parse::<i128>()
            .map_err(|_| Diagnostic::new("C0103", "invalid integer literal", *span)),
        DimExpr::Name(name, span) => constants
            .get(name)
            .copied()
            .ok_or_else(|| Diagnostic::new("C0101", format!("unknown constant `{name}`"), *span)),
        DimExpr::Add(left, right, span) => eval_dim_expr_closed(left, constants)?
            .checked_add(eval_dim_expr_closed(right, constants)?)
            .ok_or_else(|| Diagnostic::new("C0104", "constant arithmetic overflow", *span)),
        DimExpr::Sub(left, right, span) => eval_dim_expr_closed(left, constants)?
            .checked_sub(eval_dim_expr_closed(right, constants)?)
            .ok_or_else(|| Diagnostic::new("C0104", "constant arithmetic overflow", *span)),
        DimExpr::Mul(left, right, span) => eval_dim_expr_closed(left, constants)?
            .checked_mul(eval_dim_expr_closed(right, constants)?)
            .ok_or_else(|| Diagnostic::new("C0104", "constant arithmetic overflow", *span)),
        DimExpr::Group(inner, _) => eval_dim_expr_closed(inner, constants),
    }
}

#[allow(clippy::unnecessary_wraps)]
fn lower_numerics(
    source: &SourceFile,
    names: &TopLevelNames,
) -> Result<Vec<ResolvedNumerics>, Diagnostic> {
    let mut out = Vec::new();
    for decl in &source.decls {
        if let TopLevelDecl::Numerics(decl) = decl {
            let id = *names
                .numerics
                .get(&decl.name)
                .expect("collected numerical contract");
            out.push(ResolvedNumerics {
                id,
                name: decl.name.clone(),
                scalar: decl.scalar.clone(),
                rounding: decl.rounding.clone(),
                fma: decl.fma.clone(),
                reassociation: decl.reassociation.clone(),
                reduction: decl.reduction.as_ref().map(|r| ResolvedReduction {
                    order: r.order.clone(),
                    accumulator: r.accumulator.clone(),
                    round_after_each_step: r.round_after_each_step,
                }),
                span: decl.span,
            });
        }
    }
    out.sort_by_key(|item| item.id);
    Ok(out)
}

#[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
fn lower_semantics(
    source: &SourceFile,
    names: &TopLevelNames,
    constants: &HashMap<String, i128>,
) -> Result<Vec<SemanticHir>, Diagnostic> {
    let mut modules = Vec::new();
    for top in &source.decls {
        let TopLevelDecl::Semantic(decl) = top else {
            continue;
        };
        let id = *names
            .semantics
            .get(&decl.name)
            .expect("collected semantic module");
        let contract = *names.numerics.get(&decl.contract).ok_or_else(|| {
            Diagnostic::new(
                "N0201",
                format!("unknown numerical contract `{}`", decl.contract),
                decl.span,
            )
        })?;

        let mut value_names: HashMap<String, (SemanticValueId, Span)> = HashMap::new();
        let mut op_names: HashMap<String, (SemanticOpId, Span)> = HashMap::new();
        let mut values = Vec::new();
        let mut op_decls = Vec::new();

        for item in &decl.items {
            match item {
                ast::SemanticItem::Value(value) => {
                    let value_id = SemanticValueId(values.len() as u32);
                    if let Some((_, previous)) =
                        value_names.insert(value.name.clone(), (value_id, value.span))
                    {
                        return Err(duplicate(
                            "N0202",
                            "semantic value",
                            &value.name,
                            value.span,
                            previous,
                        ));
                    }
                    values.push(SemanticValueHir {
                        id: value_id,
                        name: value.name.clone(),
                        role: value.role.into(),
                        signature: lower_tensor_type(&value.ty, constants)?,
                        span: value.span,
                    });
                }
                ast::SemanticItem::Op(op) => {
                    let op_id = SemanticOpId(op_decls.len() as u32);
                    if let Some((_, previous)) = op_names.insert(op.name.clone(), (op_id, op.span))
                    {
                        return Err(duplicate(
                            "N0203",
                            "semantic operator occurrence",
                            &op.name,
                            op.span,
                            previous,
                        ));
                    }
                    op_decls.push(op);
                }
                ast::SemanticItem::Observe(_) => {}
            }
        }

        let mut ops = Vec::with_capacity(op_decls.len());
        for (index, op) in op_decls.into_iter().enumerate() {
            let inputs = resolve_semantic_values(&op.inputs, &value_names, op.span)?;
            let outputs = resolve_semantic_values(&op.outputs, &value_names, op.span)?;
            ops.push(SemanticOpHir {
                id: SemanticOpId(index as u32),
                name: op.name.clone(),
                intrinsic: op.intrinsic.clone(),
                inputs,
                outputs,
                attrs: canonicalize_attrs(&op.attrs)?,
                span: op.span,
            });
        }

        let mut observations = Vec::new();
        let mut observed = HashSet::new();
        for item in &decl.items {
            if let ast::SemanticItem::Observe(obs) = item {
                for name in &obs.values {
                    let (value_id, _) = value_names.get(name).ok_or_else(|| {
                        Diagnostic::new(
                            "N0204",
                            format!("unknown observed semantic value `{name}`"),
                            obs.span,
                        )
                    })?;
                    if !observed.insert(*value_id) {
                        return Err(Diagnostic::new(
                            "N0205",
                            format!("semantic value `{name}` is observed more than once"),
                            obs.span,
                        ));
                    }
                    observations.push(*value_id);
                }
            }
        }

        modules.push(SemanticHir {
            id,
            name: decl.name.clone(),
            contract,
            values,
            ops,
            observations,
            span: decl.span,
        });
    }
    modules.sort_by_key(|module| module.id);
    Ok(modules)
}

fn resolve_semantic_values(
    names: &[String],
    table: &HashMap<String, (SemanticValueId, Span)>,
    span: Span,
) -> Result<Vec<SemanticValueId>, Diagnostic> {
    names
        .iter()
        .map(|name| {
            table.get(name).map(|(id, _)| *id).ok_or_else(|| {
                Diagnostic::new("N0206", format!("unknown semantic value `{name}`"), span)
            })
        })
        .collect()
}

fn canonicalize_attrs(attrs: &[ast::Attr]) -> Result<Vec<CanonicalAttr>, Diagnostic> {
    let mut seen: HashMap<&str, Span> = HashMap::new();
    let mut out = Vec::with_capacity(attrs.len());
    for attr in attrs {
        if let Some(previous) = seen.insert(attr.name.as_str(), attr.span) {
            return Err(duplicate(
                "N0301",
                "attribute",
                &attr.name,
                attr.span,
                previous,
            ));
        }
        out.push(CanonicalAttr {
            name: attr.name.clone(),
            value: lower_attr_value(&attr.value),
            span: attr.span,
        });
    }
    out.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(out)
}

fn lower_attr_value(value: &ast::AttrValue) -> HirAttrValue {
    match value {
        ast::AttrValue::Number(number) => HirAttrValue::Number(number.text.clone()),
        ast::AttrValue::Bool(value, _) => HirAttrValue::Bool(*value),
        ast::AttrValue::String(value, _) => HirAttrValue::String(value.clone()),
        ast::AttrValue::Name(value, _) => HirAttrValue::Name(value.clone()),
        ast::AttrValue::List(values, _) => {
            HirAttrValue::List(values.iter().map(lower_attr_value).collect())
        }
    }
}

fn lower_action_summary(
    summary: Option<&ast::ActionSummaryDecl>,
    semantic_ops: &HashMap<&str, (SemanticOpId, Span)>,
) -> Result<Option<ActionSummaryHir>, Diagnostic> {
    let Some(summary) = summary else {
        return Ok(None);
    };

    let lowered = match &summary.kind {
        ast::ActionSummaryKind::Exact { ops } => ActionSummaryHir::Exact {
            ops: resolve_summary_ops(ops, semantic_ops)?,
            span: summary.span,
        },
        ast::ActionSummaryKind::Stutter => ActionSummaryHir::Stutter { span: summary.span },
        ast::ActionSummaryKind::ByRule { rule, ops, attrs } => ActionSummaryHir::ByRule {
            rule: rule.name.clone(),
            ops: resolve_summary_ops(ops, semantic_ops)?,
            attrs: canonicalize_attrs(attrs)?,
            span: summary.span,
        },
    };

    Ok(Some(lowered))
}

fn resolve_summary_ops(
    refs: &[ast::SpannedName],
    semantic_ops: &HashMap<&str, (SemanticOpId, Span)>,
) -> Result<Vec<SemanticOpId>, Diagnostic> {
    refs.iter()
        .map(|reference| {
            semantic_ops
                .get(reference.name.as_str())
                .map(|(id, _)| *id)
                .ok_or_else(|| {
                    Diagnostic::new(
                        "N0419",
                        format!("unknown semantic summary occurrence `{}`", reference.name),
                        reference.span,
                    )
                })
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
fn lower_executions(
    source: &SourceFile,
    names: &TopLevelNames,
    constants: &HashMap<String, i128>,
    semantic_modules: &[SemanticHir],
) -> Result<Vec<ExecutionHir>, Diagnostic> {
    let semantic_by_id: HashMap<_, _> = semantic_modules
        .iter()
        .map(|module| (module.id, module))
        .collect();
    let mut modules = Vec::new();

    for top in &source.decls {
        let TopLevelDecl::Execution(decl) = top else {
            continue;
        };
        let id = *names
            .executions
            .get(&decl.name)
            .expect("collected execution module");
        let target = *names.semantics.get(&decl.target).ok_or_else(|| {
            Diagnostic::new(
                "N0401",
                format!("unknown semantic target `{}`", decl.target),
                decl.span,
            )
        })?;
        let semantic = semantic_by_id
            .get(&target)
            .expect("semantic target lowered");

        let semantic_values: HashMap<_, _> = semantic
            .values
            .iter()
            .map(|v| (v.name.as_str(), (v.id, v.role, v.span)))
            .collect();
        let semantic_ops: HashMap<_, _> = semantic
            .ops
            .iter()
            .map(|o| (o.name.as_str(), (o.id, o.span)))
            .collect();
        let observation_set: HashSet<_> = semantic.observations.iter().copied().collect();

        let mut exec_value_names: HashMap<String, (ExecValueId, Span)> = HashMap::new();
        let mut exec_values = Vec::new();
        for value in &decl.exec_values {
            let value_id = ExecValueId(exec_values.len() as u32);
            if let Some((_, previous)) =
                exec_value_names.insert(value.name.clone(), (value_id, value.span))
            {
                return Err(duplicate(
                    "N0402",
                    "execution value",
                    &value.name,
                    value.span,
                    previous,
                ));
            }
            exec_values.push(ExecValueHir {
                id: value_id,
                name: value.name.clone(),
                signature: lower_tensor_type(&value.ty, constants)?,
                span: value.span,
            });
        }

        let mut slot_names: HashMap<String, (SlotId, Span)> = HashMap::new();
        let mut slots = Vec::new();
        for slot in &decl.slots {
            let slot_id = SlotId(slots.len() as u32);
            if let Some((_, previous)) = slot_names.insert(slot.name.clone(), (slot_id, slot.span))
            {
                return Err(duplicate("N0403", "slot", &slot.name, slot.span, previous));
            }
            slots.push(SlotHir {
                id: slot_id,
                name: slot.name.clone(),
                signature: lower_tensor_type(&slot.ty, constants)?,
                span: slot.span,
            });
        }

        let mut encoder = Vec::new();
        for binding in &decl.encode {
            let (semantic_value, role, _) = semantic_values
                .get(binding.semantic_value.as_str())
                .copied()
                .ok_or_else(|| {
                    Diagnostic::new(
                        "N0404",
                        format!("unknown semantic source `{}`", binding.semantic_value),
                        binding.span,
                    )
                })?;
            let requested_kind: SourceKind = binding.source_kind.into();
            let role_ok = matches!(
                (requested_kind, role),
                (SourceKind::Input, SemanticRole::Input) | (SourceKind::Param, SemanticRole::Param)
            );
            if !role_ok {
                return Err(Diagnostic::new(
                    "N0405",
                    format!(
                        "encoder source kind does not match semantic role of `{}`",
                        binding.semantic_value
                    ),
                    binding.span,
                ));
            }
            let slot = resolve_slot(&binding.slot, &slot_names, binding.span)?;
            let exec_value =
                resolve_exec_value(&binding.exec_value, &exec_value_names, binding.span)?;
            encoder.push(EncodeBindingHir {
                source_kind: requested_kind,
                semantic_value,
                slot,
                exec_value,
                encoder: binding.encoder.clone(),
                span: binding.span,
            });
        }

        let mut action_names: HashMap<String, (ActionId, Span)> = HashMap::new();
        for action in &decl.actions {
            let action_id = ActionId(action_names.len() as u32);
            if let Some((_, previous)) =
                action_names.insert(action.name.clone(), (action_id, action.span))
            {
                return Err(duplicate(
                    "N0406",
                    "action",
                    &action.name,
                    action.span,
                    previous,
                ));
            }
        }

        let mut actions = Vec::new();
        for action in &decl.actions {
            let (action_id, _) = action_names
                .get(&action.name)
                .copied()
                .expect("action collected");
            let mut reads = Vec::new();
            let mut read_slots = HashSet::new();
            let mut readable_values = HashSet::new();
            for read in &action.reads {
                let slot = resolve_slot(&read.slot, &slot_names, read.span)?;
                let exec_value =
                    resolve_exec_value(&read.exec_value, &exec_value_names, read.span)?;
                if !read_slots.insert(slot) {
                    return Err(Diagnostic::new(
                        "N0407",
                        format!(
                            "action `{}` reads slot `{}` more than once",
                            action.name, read.slot
                        ),
                        read.span,
                    ));
                }
                readable_values.insert(exec_value);
                reads.push(ReadBindingHir {
                    slot,
                    exec_value,
                    span: read.span,
                });
            }

            let mut args = Vec::new();
            for arg in &action.call.args {
                let exec_value = resolve_exec_value(arg, &exec_value_names, action.call.span)?;
                if !readable_values.contains(&exec_value) {
                    return Err(Diagnostic::new("N0408", format!("call argument `{arg}` is not introduced by an explicit read in action `{}`", action.name), action.call.span));
                }
                args.push(exec_value);
            }

            let mut write_slots = HashSet::new();
            let mut results = Vec::new();
            for result in &action.call.results {
                let slot = resolve_slot(&result.slot, &slot_names, result.span)?;
                if !write_slots.insert(slot) {
                    return Err(Diagnostic::new(
                        "N0409",
                        format!(
                            "action `{}` writes slot `{}` more than once",
                            action.name, result.slot
                        ),
                        result.span,
                    ));
                }
                let exec_value =
                    resolve_exec_value(&result.exec_value, &exec_value_names, result.span)?;
                results.push(WriteBindingHir {
                    slot,
                    exec_value,
                    span: result.span,
                });
            }

            let provenance = action
                .provenance
                .iter()
                .map(|name| {
                    semantic_ops
                        .get(name.as_str())
                        .map(|(id, _)| *id)
                        .ok_or_else(|| {
                            Diagnostic::new(
                                "N0410",
                                format!("unknown semantic provenance occurrence `{name}`"),
                                action.span,
                            )
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let summary = lower_action_summary(action.summary.as_ref(), &semantic_ops)?;

            actions.push(ActionHir {
                id: action_id,
                name: action.name.clone(),
                mode: action.mode.clone(),
                reads,
                call: ExecutionCallHir {
                    callee: action.call.callee.clone(),
                    args,
                    attrs: canonicalize_attrs(&action.call.attrs)?,
                    results,
                    span: action.call.span,
                },
                provenance,
                summary,
                span: action.span,
            });
        }
        actions.sort_by_key(|action| action.id);

        let mut primitive_precedence = Vec::new();
        let mut edge_set = HashSet::new();
        for edge in &decl.precedence {
            let before = resolve_action(&edge.before, &action_names, edge.span)?;
            let after = resolve_action(&edge.after, &action_names, edge.span)?;
            if before == after {
                return Err(Diagnostic::new(
                    "N0411",
                    "self precedence edge is not permitted",
                    edge.span,
                ));
            }
            if edge_set.insert((before, after)) {
                primitive_precedence.push((before, after));
            }
        }

        let mut decoder = Vec::new();
        let mut decoded_outputs = HashSet::new();
        for binding in &decl.decode {
            let slot = resolve_slot(&binding.slot, &slot_names, binding.span)?;
            let exec_value =
                resolve_exec_value(&binding.exec_value, &exec_value_names, binding.span)?;
            let (output, _, _) = semantic_values
                .get(binding.output.as_str())
                .copied()
                .ok_or_else(|| {
                    Diagnostic::new(
                        "N0412",
                        format!("unknown semantic decoder output `{}`", binding.output),
                        binding.span,
                    )
                })?;
            if !observation_set.contains(&output) {
                return Err(Diagnostic::new(
                    "N0413",
                    format!(
                        "decoder target `{}` is not a declared semantic observation",
                        binding.output
                    ),
                    binding.span,
                ));
            }
            if !decoded_outputs.insert(output) {
                return Err(Diagnostic::new(
                    "N0414",
                    format!(
                        "semantic observation `{}` is decoded more than once",
                        binding.output
                    ),
                    binding.span,
                ));
            }
            decoder.push(DecodeBindingHir {
                slot,
                exec_value,
                output,
                decoder: binding.decoder.clone(),
                span: binding.span,
            });
        }
        if decoded_outputs.len() != observation_set.len() {
            return Err(Diagnostic::new(
                "N0415",
                format!(
                    "execution `{}` does not decode every semantic observation",
                    decl.name
                ),
                decl.span,
            ));
        }

        modules.push(ExecutionHir {
            id,
            name: decl.name.clone(),
            target,
            exec_values,
            slots,
            encoder,
            actions,
            primitive_precedence,
            decoder,
            span: decl.span,
        });
    }
    modules.sort_by_key(|module| module.id);
    Ok(modules)
}

fn resolve_slot(
    name: &str,
    table: &HashMap<String, (SlotId, Span)>,
    span: Span,
) -> Result<SlotId, Diagnostic> {
    table
        .get(name)
        .map(|(id, _)| *id)
        .ok_or_else(|| Diagnostic::new("N0416", format!("unknown slot `{name}`"), span))
}

fn resolve_exec_value(
    name: &str,
    table: &HashMap<String, (ExecValueId, Span)>,
    span: Span,
) -> Result<ExecValueId, Diagnostic> {
    table
        .get(name)
        .map(|(id, _)| *id)
        .ok_or_else(|| Diagnostic::new("N0417", format!("unknown execution value `{name}`"), span))
}

fn resolve_action(
    name: &str,
    table: &HashMap<String, (ActionId, Span)>,
    span: Span,
) -> Result<ActionId, Diagnostic> {
    table
        .get(name)
        .map(|(id, _)| *id)
        .ok_or_else(|| Diagnostic::new("N0418", format!("unknown action `{name}`"), span))
}

#[allow(clippy::too_many_lines)]
fn lower_size_literal(size: &ast::SizeLiteral) -> Result<u64, Diagnostic> {
    let amount = size
        .amount
        .parse::<u64>()
        .map_err(|_| Diagnostic::new("M2201", "byte count does not fit u64", size.span))?;
    let multiplier = match size.unit.as_str() {
        "B" => 1,
        "KiB" => 1_024,
        "MiB" => 1_048_576,
        "GiB" => 1_073_741_824,
        _ => {
            return Err(Diagnostic::new(
                "M1201",
                format!(
                    "invalid size unit `{}`; expected B, KiB, MiB, or GiB",
                    size.unit
                ),
                size.span,
            ));
        }
    };
    amount
        .checked_mul(multiplier)
        .ok_or_else(|| Diagnostic::new("M2201", "byte-unit conversion overflows u64", size.span))
}

#[derive(Clone, Debug, Default)]
struct AffineAccum {
    constant: i128,
    terms: BTreeMap<u32, i128>,
}

fn lower_dataflow_affine_expr(
    expr: &DimExpr,
    dimensions: &HashMap<&str, u32>,
    constants: &HashMap<String, i128>,
) -> Result<DataflowAffineExprHir, Diagnostic> {
    fn walk(
        expr: &DimExpr,
        dimensions: &HashMap<&str, u32>,
        constants: &HashMap<String, i128>,
    ) -> Result<AffineAccum, Diagnostic> {
        match expr {
            DimExpr::Integer(text, span) => Ok(AffineAccum {
                constant: text.parse().map_err(|_| {
                    Diagnostic::new("D0201", "invalid affine integer literal", *span)
                })?,
                terms: BTreeMap::new(),
            }),
            DimExpr::Name(name, span) => {
                if let Some(dimension) = dimensions.get(name.as_str()) {
                    let mut terms = BTreeMap::new();
                    terms.insert(*dimension, 1);
                    Ok(AffineAccum { constant: 0, terms })
                } else if let Some(value) = constants.get(name) {
                    Ok(AffineAccum {
                        constant: *value,
                        terms: BTreeMap::new(),
                    })
                } else {
                    Err(Diagnostic::new(
                        "D0202",
                        format!("unknown dataflow dimension or constant `{name}`"),
                        *span,
                    ))
                }
            }
            DimExpr::Add(left, right, span) | DimExpr::Sub(left, right, span) => {
                let mut left = walk(left, dimensions, constants)?;
                let right = walk(right, dimensions, constants)?;
                let sign = if matches!(expr, DimExpr::Add(..)) {
                    1
                } else {
                    -1
                };
                left.constant = left
                    .constant
                    .checked_add(sign * right.constant)
                    .ok_or_else(|| Diagnostic::new("D0203", "affine arithmetic overflow", *span))?;
                for (dimension, coefficient) in right.terms {
                    let term = sign * coefficient;
                    let entry = left.terms.entry(dimension).or_default();
                    *entry = entry.checked_add(term).ok_or_else(|| {
                        Diagnostic::new("D0203", "affine arithmetic overflow", *span)
                    })?;
                    if *entry == 0 {
                        left.terms.remove(&dimension);
                    }
                }
                Ok(left)
            }
            DimExpr::Mul(left, right, span) => {
                let left = walk(left, dimensions, constants)?;
                let right = walk(right, dimensions, constants)?;
                let (mut affine, scalar) = match (left.terms.is_empty(), right.terms.is_empty()) {
                    (true, _) => (right, left.constant),
                    (_, true) => (left, right.constant),
                    (false, false) => {
                        return Err(Diagnostic::new(
                            "D0204",
                            "dataflow maps must be affine; multiplication of two dimensions is nonlinear",
                            *span,
                        ));
                    }
                };
                affine.constant = affine
                    .constant
                    .checked_mul(scalar)
                    .ok_or_else(|| Diagnostic::new("D0203", "affine arithmetic overflow", *span))?;
                for coefficient in affine.terms.values_mut() {
                    *coefficient = coefficient.checked_mul(scalar).ok_or_else(|| {
                        Diagnostic::new("D0203", "affine arithmetic overflow", *span)
                    })?;
                }
                affine.terms.retain(|_, coefficient| *coefficient != 0);
                Ok(affine)
            }
            DimExpr::Group(inner, _) => walk(inner, dimensions, constants),
        }
    }

    let affine = walk(expr, dimensions, constants)?;
    let constant = i64::try_from(affine.constant)
        .map_err(|_| Diagnostic::new("D0203", "affine constant does not fit i64", expr.span()))?;
    let terms = affine
        .terms
        .into_iter()
        .map(|(dimension, coefficient)| {
            Ok(DataflowAffineTermHir {
                dimension,
                coefficient: i64::try_from(coefficient).map_err(|_| {
                    Diagnostic::new("D0203", "affine coefficient does not fit i64", expr.span())
                })?,
            })
        })
        .collect::<Result<_, Diagnostic>>()?;
    Ok(DataflowAffineExprHir { constant, terms })
}

#[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
fn lower_dataflows(
    source: &SourceFile,
    names: &TopLevelNames,
    constants: &HashMap<String, i128>,
    executions: &[ExecutionHir],
) -> Result<Vec<DataflowHir>, Diagnostic> {
    let mut dataflows = Vec::new();
    for top in &source.decls {
        let TopLevelDecl::Dataflow(decl) = top else {
            continue;
        };
        let execution_id = names
            .executions
            .get(&decl.execution)
            .copied()
            .ok_or_else(|| {
                Diagnostic::new(
                    "D0205",
                    format!("unknown dataflow execution `{}`", decl.execution),
                    decl.span,
                )
            })?;
        let execution = executions
            .iter()
            .find(|execution| execution.id == execution_id)
            .ok_or_else(|| Diagnostic::new("D0205", "execution HIR is missing", decl.span))?;
        if decl.accesses.is_empty() {
            return Err(Diagnostic::new(
                "D0217",
                "dataflow declaration must contain at least one access",
                decl.span,
            ));
        }
        let actions: HashMap<_, _> = execution
            .actions
            .iter()
            .map(|action| (action.name.as_str(), action))
            .collect();
        let values: HashMap<_, _> = execution
            .exec_values
            .iter()
            .map(|value| (value.name.as_str(), value))
            .collect();
        let mut lowered_accesses = Vec::new();
        let mut seen = HashSet::new();

        for access in &decl.accesses {
            let action = actions
                .get(access.action.name.as_str())
                .copied()
                .ok_or_else(|| {
                    Diagnostic::new(
                        "D0206",
                        format!("unknown dataflow action `{}`", access.action.name),
                        access.action.span,
                    )
                })?;
            let value = values
                .get(access.value.name.as_str())
                .copied()
                .ok_or_else(|| {
                    Diagnostic::new(
                        "D0207",
                        format!("unknown dataflow execution value `{}`", access.value.name),
                        access.value.span,
                    )
                })?;
            let kind = match access.kind {
                ast::DataflowAccessKind::Read => {
                    if !action.call.args.contains(&value.id) {
                        return Err(Diagnostic::new(
                            "D0208",
                            format!(
                                "action `{}` does not read execution value `{}`",
                                action.name, value.name
                            ),
                            access.span,
                        ));
                    }
                    DataflowAccessKindHir::Read
                }
                ast::DataflowAccessKind::Write => {
                    if !action
                        .call
                        .results
                        .iter()
                        .any(|result| result.exec_value == value.id)
                    {
                        return Err(Diagnostic::new(
                            "D0209",
                            format!(
                                "action `{}` does not write execution value `{}`",
                                action.name, value.name
                            ),
                            access.span,
                        ));
                    }
                    DataflowAccessKindHir::Write
                }
            };
            if !seen.insert((action.id, kind, value.id)) {
                return Err(Diagnostic::new(
                    "D0210",
                    "duplicate declared access for the same action, kind, and value",
                    access.span,
                ));
            }
            if access.domain.is_empty() {
                return Err(Diagnostic::new(
                    "D0211",
                    "declared access domain must contain at least one dimension",
                    access.span,
                ));
            }
            let mut domain_names = HashMap::new();
            let mut domain = Vec::new();
            for dimension in &access.domain {
                if domain_names
                    .insert(dimension.name.as_str(), domain.len() as u32)
                    .is_some()
                {
                    return Err(Diagnostic::new(
                        "D0212",
                        format!("duplicate dataflow dimension `{}`", dimension.name),
                        dimension.span,
                    ));
                }
                let extent = eval_dim_expr_closed(&dimension.extent, constants)?;
                if extent <= 0 || extent > i128::from(u64::MAX) {
                    return Err(Diagnostic::new(
                        "D0213",
                        format!("dataflow dimension extent must be positive and fit u64, found `{extent}`"),
                        dimension.extent.span(),
                    ));
                }
                domain.push(DataflowDomainDimensionHir {
                    name: dimension.name.clone(),
                    extent: u64::try_from(extent).expect("positive extent checked"),
                    span: dimension.span,
                });
            }
            if access.map.len() != value.signature.shape.len() {
                return Err(Diagnostic::new(
                    "D0214",
                    format!(
                        "dataflow map rank {} does not match value `{}` rank {}",
                        access.map.len(),
                        value.name,
                        value.signature.shape.len()
                    ),
                    access.span,
                ));
            }
            let map = access
                .map
                .iter()
                .map(|expr| lower_dataflow_affine_expr(expr, &domain_names, constants))
                .collect::<Result<Vec<_>, _>>()?;
            let subset = match access.subset {
                ast::DataflowSubset::Whole => DataflowSubsetHir::Whole,
                ast::DataflowSubset::ReindexImage => DataflowSubsetHir::ReindexImage,
            };
            let guard = match access.guard {
                ast::DataflowGuard::Always => DataflowGuardHir::Always,
                ast::DataflowGuard::InBounds => DataflowGuardHir::InBounds,
            };
            if subset == DataflowSubsetHir::Whole {
                let identity_map = domain.len() == value.signature.shape.len()
                    && domain.iter().map(|dimension| dimension.extent).eq(value
                        .signature
                        .shape
                        .iter()
                        .copied())
                    && map.iter().enumerate().all(|(index, expr)| {
                        expr.constant == 0
                            && expr.terms
                                == vec![DataflowAffineTermHir {
                                    dimension: index as u32,
                                    coefficient: 1,
                                }]
                    });
                if guard != DataflowGuardHir::Always || !identity_map {
                    return Err(Diagnostic::new(
                        "D0215",
                        "`subset whole` requires `guard always` and an identity map over the complete value shape",
                        access.span,
                    ));
                }
            } else if guard == DataflowGuardHir::Always {
                return Err(Diagnostic::new(
                    "D0216",
                    "`subset reindex_image` requires `guard in_bounds`",
                    access.span,
                ));
            }
            lowered_accesses.push(DataflowAccessHir {
                id: DataflowAccessHirId(lowered_accesses.len() as u32),
                action: action.id,
                kind,
                value: value.id,
                domain,
                map,
                subset,
                guard,
                identity: access.identity.name.clone(),
                span: access.span,
            });
        }
        dataflows.push(DataflowHir {
            id: *names
                .dataflows
                .get(&decl.name)
                .expect("dataflow name collected"),
            name: decl.name.clone(),
            execution: execution_id,
            accesses: lowered_accesses,
            span: decl.span,
        });
    }
    dataflows.sort_by_key(|dataflow| dataflow.id);
    Ok(dataflows)
}

#[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
fn lower_materializations(
    source: &SourceFile,
    names: &TopLevelNames,
    executions: &[ExecutionHir],
) -> Result<Vec<MaterializationPlanHir>, Diagnostic> {
    let mut plans = Vec::new();
    for top in &source.decls {
        let TopLevelDecl::Materialization(decl) = top else {
            continue;
        };
        let execution_id = names
            .executions
            .get(&decl.execution)
            .copied()
            .ok_or_else(|| {
                Diagnostic::new(
                    "M1002",
                    format!("unknown execution `{}`", decl.execution),
                    decl.span,
                )
            })?;
        let execution = executions
            .iter()
            .find(|item| item.id == execution_id)
            .ok_or_else(|| Diagnostic::new("M1002", "execution HIR is missing", decl.span))?;
        let action_ids: HashMap<_, _> = execution
            .actions
            .iter()
            .map(|action| (action.name.as_str(), action.id))
            .collect();
        let content_ids: HashMap<_, _> = execution
            .exec_values
            .iter()
            .map(|value| (value.name.as_str(), value.id))
            .collect();
        let mut local_names = HashMap::<String, Span>::new();
        let mut values = Vec::new();
        for value in &decl.values {
            if let Some(previous) = local_names.insert(value.name.clone(), value.span) {
                return Err(duplicate(
                    "M2101",
                    "materialization value",
                    &value.name,
                    value.span,
                    previous,
                ));
            }
            let content = content_ids
                .get(value.content.as_str())
                .copied()
                .ok_or_else(|| {
                    Diagnostic::new(
                        "M1003",
                        format!("unknown execution value `{}`", value.content),
                        value.span,
                    )
                })?;
            let source_value = value.kind == ast::MaterializationValueKind::Source;
            if source_value && value.producer.is_some() {
                return Err(Diagnostic::new(
                    "M2004",
                    format!(
                        "source materialization `{}` cannot have a producer",
                        value.name
                    ),
                    value.span,
                ));
            }
            if !source_value && value.producer.is_none() {
                return Err(Diagnostic::new(
                    "M2001",
                    format!(
                        "non-source materialization `{}` has no producer",
                        value.name
                    ),
                    value.span,
                ));
            }
            let producer = value
                .producer
                .as_ref()
                .map(|producer| {
                    action_ids
                        .get(producer.name.as_str())
                        .copied()
                        .ok_or_else(|| {
                            Diagnostic::new(
                                "M2005",
                                format!("unknown producer action `{}`", producer.name),
                                producer.span,
                            )
                        })
                })
                .transpose()?;
            let mut consumers = Vec::new();
            let mut seen_consumers = HashSet::new();
            for consumer in &value.consumers {
                let action = action_ids
                    .get(consumer.name.as_str())
                    .copied()
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "M2003",
                            format!("unknown consumer action `{}`", consumer.name),
                            consumer.span,
                        )
                    })?;
                if !seen_consumers.insert(action) {
                    return Err(Diagnostic::new(
                        "M2102",
                        format!("duplicate consumer `{}`", consumer.name),
                        consumer.span,
                    ));
                }
                consumers.push(action);
            }
            consumers.sort_unstable();
            values.push(MaterializationValueHir {
                id: MaterializationValueHirId(values.len() as u32),
                name: value.name.clone(),
                content,
                producer,
                consumers,
                footprint_bytes: lower_size_literal(&value.footprint)?,
                source: source_value,
                terminal_retained: value.retained,
                span: value.span,
            });
        }
        plans.push(MaterializationPlanHir {
            id: *names.materializations.get(&decl.name).ok_or_else(|| {
                Diagnostic::new(
                    "M1004",
                    "materialization plan name was not collected",
                    decl.span,
                )
            })?,
            name: decl.name.clone(),
            execution: execution_id,
            baseline_bytes: lower_size_literal(&decl.baseline)?,
            values,
            span: decl.span,
        });
    }
    plans.sort_by_key(|plan| plan.id);
    Ok(plans)
}

#[allow(clippy::too_many_lines)]
fn lower_parameter_sets(
    source: &SourceFile,
    names: &TopLevelNames,
    semantics: &[SemanticHir],
) -> Result<Vec<ParameterSetHir>, Diagnostic> {
    let semantic_by_id: HashMap<_, _> = semantics.iter().map(|item| (item.id, item)).collect();
    let mut out = Vec::new();

    for top in &source.decls {
        let TopLevelDecl::Parameters(decl) = top else {
            continue;
        };
        let id = *names
            .parameter_sets
            .get(&decl.name)
            .expect("parameter set collected");
        let target = *names.semantics.get(&decl.target).ok_or_else(|| {
            Diagnostic::new(
                "N0801",
                format!("unknown parameter-set target `{}`", decl.target),
                decl.span,
            )
        })?;
        let semantic = semantic_by_id.get(&target).copied().ok_or_else(|| {
            Diagnostic::new("N0802", "parameter-set target HIR is missing", decl.span)
        })?;
        let parameter_by_name: HashMap<_, _> = semantic
            .values
            .iter()
            .filter(|value| value.role == SemanticRole::Param)
            .map(|value| (value.name.as_str(), value))
            .collect();

        let mut seen = HashSet::new();
        let mut bindings = Vec::with_capacity(decl.bindings.len());
        for binding in &decl.bindings {
            let value = parameter_by_name
                .get(binding.parameter.as_str())
                .copied()
                .ok_or_else(|| {
                    Diagnostic::new(
                        "N0803",
                        format!(
                            "`{}` is not a parameter of semantic target `{}`",
                            binding.parameter, semantic.name
                        ),
                        binding.span,
                    )
                })?;
            if !seen.insert(value.id) {
                return Err(Diagnostic::new(
                    "N0804",
                    format!("parameter `{}` is bound more than once", binding.parameter),
                    binding.span,
                ));
            }
            if binding.encoding != "raw_le" {
                return Err(Diagnostic::new(
                    "N0805",
                    format!(
                        "parameter encoding `{}` is not supported by Core 0.1; expected `raw_le`",
                        binding.encoding
                    ),
                    binding.span,
                ));
            }
            if binding.sha256.len() != 64
                || !binding.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(Diagnostic::new(
                    "N0806",
                    "parameter sha256 must contain exactly 64 hexadecimal characters",
                    binding.span,
                ));
            }
            bindings.push(ParameterBindingHir {
                semantic_value: value.id,
                locator: binding.locator.clone(),
                encoding: binding.encoding.clone(),
                sha256: binding.sha256.to_ascii_lowercase(),
                span: binding.span,
            });
        }

        if seen.len() != parameter_by_name.len() {
            let missing = parameter_by_name
                .values()
                .filter(|value| !seen.contains(&value.id))
                .map(|value| value.name.clone())
                .collect::<Vec<_>>();
            return Err(Diagnostic::new(
                "N0807",
                format!(
                    "parameter set `{}` is incomplete; missing {}",
                    decl.name,
                    missing.join(", ")
                ),
                decl.span,
            ));
        }

        bindings.sort_by_key(|binding| binding.semantic_value);
        out.push(ParameterSetHir {
            id,
            name: decl.name.clone(),
            target,
            bindings,
            span: decl.span,
        });
    }

    out.sort_by_key(|item| item.id);
    Ok(out)
}

fn lower_domains(source: &SourceFile, names: &TopLevelNames) -> Result<Vec<DomainHir>, Diagnostic> {
    let mut out = Vec::new();
    for top in &source.decls {
        let TopLevelDecl::Domain(decl) = top else {
            continue;
        };
        let id = *names.domains.get(&decl.name).expect("domain collected");
        let target = *names.semantics.get(&decl.target).ok_or_else(|| {
            Diagnostic::new(
                "N0501",
                format!("unknown domain target `{}`", decl.target),
                decl.span,
            )
        })?;
        let spec = match &decl.spec {
            ast::DomainSpec::All => ResolvedDomainSpec::All,
            ast::DomainSpec::External(name) => ResolvedDomainSpec::External(name.clone()),
        };
        out.push(DomainHir {
            id,
            name: decl.name.clone(),
            target,
            spec,
            span: decl.span,
        });
    }
    out.sort_by_key(|item| item.id);
    Ok(out)
}

fn lower_discrepancies(
    source: &SourceFile,
    names: &TopLevelNames,
) -> Result<Vec<DiscrepancyHir>, Diagnostic> {
    let mut out = Vec::new();
    for top in &source.decls {
        let TopLevelDecl::Discrepancy(decl) = top else {
            continue;
        };
        let id = *names
            .discrepancies
            .get(&decl.name)
            .expect("discrepancy collected");
        let target = *names.semantics.get(&decl.target).ok_or_else(|| {
            Diagnostic::new(
                "N0601",
                format!("unknown discrepancy target `{}`", decl.target),
                decl.span,
            )
        })?;
        let spec = match &decl.spec {
            ast::DiscrepancySpec::Exact => ResolvedDiscrepancySpec::Exact,
            ast::DiscrepancySpec::External(name) => ResolvedDiscrepancySpec::External(name.clone()),
        };
        let mut seen = HashSet::new();
        let mut traits = Vec::new();
        for item in &decl.traits {
            let item: DiscrepancyTrait = (*item).into();
            if seen.insert(item) {
                traits.push(item);
            }
        }
        out.push(DiscrepancyHir {
            id,
            name: decl.name.clone(),
            target,
            spec,
            traits,
            span: decl.span,
        });
    }
    out.sort_by_key(|item| item.id);
    Ok(out)
}

#[allow(clippy::too_many_lines)]
fn lower_certifications(
    source: &SourceFile,
    names: &TopLevelNames,
    executions: &[ExecutionHir],
    parameter_sets: &[ParameterSetHir],
    domains: &[DomainHir],
    discrepancies: &[DiscrepancyHir],
) -> Result<Vec<CertifyHir>, Diagnostic> {
    let execution_by_id: HashMap<_, _> = executions.iter().map(|item| (item.id, item)).collect();
    let parameter_set_by_id: HashMap<_, _> =
        parameter_sets.iter().map(|item| (item.id, item)).collect();
    let domain_by_id: HashMap<_, _> = domains.iter().map(|item| (item.id, item)).collect();
    let discrepancy_by_id: HashMap<_, _> =
        discrepancies.iter().map(|item| (item.id, item)).collect();
    let mut out = Vec::new();

    for top in &source.decls {
        let TopLevelDecl::Certify(decl) = top else {
            continue;
        };
        let id = *names
            .certifications
            .get(&decl.name)
            .expect("certification collected");
        let execution = *names.executions.get(&decl.execution).ok_or_else(|| {
            Diagnostic::new(
                "N0701",
                format!("unknown execution `{}`", decl.execution),
                decl.span,
            )
        })?;
        let target = *names.semantics.get(&decl.target).ok_or_else(|| {
            Diagnostic::new(
                "N0702",
                format!("unknown semantic target `{}`", decl.target),
                decl.span,
            )
        })?;
        let parameters = decl
            .parameters
            .as_ref()
            .map(|name| {
                names.parameter_sets.get(name).copied().ok_or_else(|| {
                    Diagnostic::new(
                        "N0708",
                        format!("unknown parameter set `{name}`"),
                        decl.span,
                    )
                })
            })
            .transpose()?;
        let domain = *names.domains.get(&decl.domain).ok_or_else(|| {
            Diagnostic::new(
                "N0703",
                format!("unknown domain `{}`", decl.domain),
                decl.span,
            )
        })?;
        let discrepancy = *names.discrepancies.get(&decl.discrepancy).ok_or_else(|| {
            Diagnostic::new(
                "N0704",
                format!("unknown discrepancy `{}`", decl.discrepancy),
                decl.span,
            )
        })?;

        if execution_by_id
            .get(&execution)
            .is_some_and(|item| item.target != target)
        {
            return Err(Diagnostic::new(
                "N0705",
                "certification execution and semantic target disagree",
                decl.span,
            ));
        }
        if parameters.is_some_and(|id| {
            parameter_set_by_id
                .get(&id)
                .is_some_and(|item| item.target != target)
        }) {
            return Err(Diagnostic::new(
                "N0709",
                "certification parameter set belongs to a different semantic target",
                decl.span,
            ));
        }
        if domain_by_id
            .get(&domain)
            .is_some_and(|item| item.target != target)
        {
            return Err(Diagnostic::new(
                "N0706",
                "certification domain belongs to a different semantic target",
                decl.span,
            ));
        }
        if discrepancy_by_id
            .get(&discrepancy)
            .is_some_and(|item| item.target != target)
        {
            return Err(Diagnostic::new(
                "N0707",
                "certification discrepancy belongs to a different semantic target",
                decl.span,
            ));
        }

        let safety = match &decl.safety {
            ast::SafetyMethod::SlotAnalysis => SafetyMethodHir::SlotAnalysis,
            ast::SafetyMethod::External(name) => SafetyMethodHir::External(name.clone()),
        };
        let semantics = match &decl.semantics {
            ast::ProofMethod::Construction(name) => ProofMethodHir::Construction(name.clone()),
            ast::ProofMethod::TranslationValidation(name) => {
                ProofMethodHir::TranslationValidation(name.clone())
            }
            ast::ProofMethod::NumericalBound(name) => ProofMethodHir::NumericalBound(name.clone()),
            ast::ProofMethod::External(name) => ProofMethodHir::External(name.clone()),
        };
        out.push(CertifyHir {
            id,
            name: decl.name.clone(),
            execution,
            target,
            parameters,
            domain,
            discrepancy,
            tolerance: decl.tolerance.text.clone(),
            safety,
            semantics,
            span: decl.span,
        });
    }
    out.sort_by_key(|item| item.id);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary_source() -> &'static str {
        r"
            numerics exact {
                scalar = real;
                rounding = exact;
                fma = allowed;
                reassociation = allowed;
            }
            semantic S using exact {
                input x : tensor<f64, []>;
                value y : tensor<f64, []>;
                value z : tensor<f64, []>;
                op f = relu(x) -> y;
                op g = relu(y) -> z;
                observe z;
            }
            execution E for S {
                exec_value ex_x : tensor<f64, []>;
                exec_value ex_y : tensor<f64, []>;
                exec_value ex_z : tensor<f64, []>;
                exec_value ex_aux : tensor<f64, []>;
                slot sx : tensor<f64, []>;
                slot sy : tensor<f64, []>;
                slot sz : tensor<f64, []>;
                slot sa : tensor<f64, []>;
                encode { input x -> sx as ex_x using id; }
                action fusion using exact {
                    read sx as ex_x;
                    call fused(ex_x) -> (sy as ex_y);
                    implements [f];
                    summary exact [g, f, g];
                }
                action synchronization using exact {
                    call synchronize() -> ();
                    summary stutter;
                }
                action tile using exact {
                    read sx as ex_x;
                    call tile(ex_x; beta = 9) -> (sa as ex_aux);
                    summary by tile_add_partial [f] (index = 0, count = 2);
                }
                action legacy using exact {
                    read sy as ex_y;
                    call relu(ex_y) -> (sz as ex_z);
                    implements [g];
                }
                decode { sz as ex_z -> output z using id; }
            }
        "
    }

    #[test]
    fn lowers_projected_residual_example() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let ast = ritl_syntax::parse_source(source).expect("example parses");
        let hir = lower(&ast).expect("example lowers");

        assert_eq!(hir.semantic_modules.len(), 1);
        assert_eq!(hir.execution_modules.len(), 1);
        assert_eq!(hir.parameter_sets.len(), 1);
        assert_eq!(hir.parameter_sets[0].bindings.len(), 3);
        assert_eq!(hir.semantic_modules[0].values.len(), 10);
        assert_eq!(hir.semantic_modules[0].ops.len(), 6);
        assert_eq!(hir.execution_modules[0].actions.len(), 6);
        assert_eq!(hir.execution_modules[0].primitive_precedence.len(), 5);
    }

    #[test]
    fn rejects_constant_cycle() {
        let source = "const A = B; const B = A;";
        let ast = ritl_syntax::parse_source(source).expect("syntax parses");
        let error = lower(&ast).expect_err("cycle rejected");
        assert_eq!(error.code, "C0102");
    }

    #[test]
    fn rejects_implicit_execution_read() {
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
                encode { input x -> sx as ex_x using id; }
                action A using exact {
                    call relu(ex_x) -> (sy as ex_y);
                }
                decode { sy as ex_y -> output y using id; }
            }
        ";
        let ast = ritl_syntax::parse_source(source).expect("syntax parses");
        let error = lower(&ast).expect_err("implicit read rejected");
        assert_eq!(error.code, "N0408");
    }

    #[test]
    fn lowers_all_action_summary_variants_canonically() {
        let ast = ritl_syntax::parse_source(summary_source()).expect("summary source parses");
        let hir = lower(&ast).expect("summary source lowers");
        let actions = &hir.execution_modules[0].actions;

        assert_eq!(actions[0].provenance, vec![SemanticOpId(0)]);
        let Some(ActionSummaryHir::Exact { ops, .. }) = &actions[0].summary else {
            panic!("expected exact summary");
        };
        assert_eq!(
            ops,
            &vec![SemanticOpId(1), SemanticOpId(0), SemanticOpId(1)]
        );

        assert!(matches!(
            actions[1].summary,
            Some(ActionSummaryHir::Stutter { .. })
        ));

        let Some(ActionSummaryHir::ByRule {
            rule, ops, attrs, ..
        }) = &actions[2].summary
        else {
            panic!("expected registered summary");
        };
        assert_eq!(rule, "tile_add_partial");
        assert_eq!(ops, &vec![SemanticOpId(0)]);
        assert_eq!(
            attrs
                .iter()
                .map(|attr| attr.name.as_str())
                .collect::<Vec<_>>(),
            vec!["count", "index"]
        );
        assert_eq!(attrs[0].value, HirAttrValue::Number("2".to_owned()));
        assert_eq!(attrs[1].value, HirAttrValue::Number("0".to_owned()));

        assert_eq!(actions[2].call.attrs.len(), 1);
        assert_eq!(actions[2].call.attrs[0].name, "beta");
        assert!(actions[3].summary.is_none());
    }

    #[test]
    fn materialization_lowering_reports_required_negative_cases() {
        let base = include_str!("../../../examples/fork_join_exact.ritl");
        let cases = [
            ("materialization p for baseline { baseline 0 B; value ex_u as m produced_by Missing consumed_by [] size 1 B; }", "M2005"),
            ("materialization p for baseline { baseline 0 B; value ex_u as m produced_by F consumed_by [Missing] size 1 B; }", "M2003"),
            ("materialization p for baseline { baseline 0 B; source ex_x as m produced_by F size 1 B; }", "M2004"),
            ("materialization p for baseline { baseline 0 B; value ex_u as m consumed_by [] size 1 B; }", "M2001"),
            ("materialization p for baseline { baseline 0 B; source ex_x as m size 1 B; source ex_x as m size 1 B; }", "M2101"),
            ("materialization p for baseline { baseline 0 B; value ex_u as m produced_by F consumed_by [H,H] size 1 B; }", "M2102"),
            ("materialization p for baseline { baseline 0 MB; }", "M1201"),
            ("materialization p for baseline { baseline 18446744073709551615 GiB; }", "M2201"),
            ("materialization p for missing { baseline 0 B; }", "M1002"),
        ];
        for (suffix, expected) in cases {
            let source = format!("{base}\n{suffix}");
            let ast = ritl_syntax::parse_source(&source).expect("syntax");
            let error = lower(&ast).expect_err("must reject invalid materialization");
            assert_eq!(error.code, expected, "{error}");
        }
    }

    #[test]
    fn rejects_unknown_semantic_summary_occurrence_at_reference_span() {
        let source = summary_source().replacen("[g, f, g]", "[missing]", 1);
        let ast = ritl_syntax::parse_source(&source).expect("syntax parses");
        let error = lower(&ast).expect_err("unknown summary occurrence rejected");
        assert_eq!(error.code, "N0419");
        assert_eq!(&source[error.primary.start..error.primary.end], "missing");
    }

    #[test]
    fn rejects_duplicate_registered_summary_attributes() {
        let source = summary_source().replacen(
            "(index = 0, count = 2)",
            "(count = 2, index = 0, count = 3)",
            1,
        );
        let ast = ritl_syntax::parse_source(&source).expect("syntax parses");
        let error = lower(&ast).expect_err("duplicate summary attribute rejected");
        assert_eq!(error.code, "N0301");
        assert_eq!(&source[error.primary.start..error.primary.end], "count = 3");
        assert_eq!(error.secondary.len(), 1);
    }

    #[test]
    fn complete_hir_dump_supports_text_and_versioned_json() {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).expect("tiny CNN syntax parses");
        let hir = lower(&ast).expect("tiny CNN lowers to HIR");

        let text = dump_resolved_program(&hir, HirDumpFormat::Text).expect("text dump");
        assert!(text.contains("RITL HIR dump (schema ritl.hir/1)"));
        assert!(text.contains("name: \"TinyCnn\""));
        assert!(text.contains("name: \"layer_by_layer\""));
        assert!(text.contains("name: \"tiny_cnn_activations\""));

        let json = dump_resolved_program(&hir, HirDumpFormat::Json).expect("JSON dump");
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(value["schema"], HIR_DUMP_SCHEMA);
        assert_eq!(value["schema_version"], HIR_DUMP_SCHEMA_VERSION);
        assert_eq!(value["program"]["semantic_modules"][0]["name"], "TinyCnn");
        assert_eq!(
            value["program"]["execution_modules"][0]["actions"][0]["name"],
            "FeatureConv"
        );
        assert_eq!(
            value["program"]["materialization_plans"][0]["baseline_bytes"],
            2384
        );
        assert!(value["program"]["semantic_modules"][0]["span"]["start"].is_number());
    }

    #[test]
    fn lowers_declared_affine_dataflow_geometry() {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl");
        let ast = ritl_syntax::parse_source(source).expect("tiny CNN syntax parses");
        let hir = lower(&ast).expect("declared geometry lowers");
        let dataflow = &hir.dataflows[0];
        assert_eq!(dataflow.name, "tiny_cnn_feature_access");
        assert_eq!(dataflow.accesses[0].domain.len(), 8);
        assert_eq!(dataflow.accesses[0].map[2].terms.len(), 2);
        assert_eq!(dataflow.accesses[0].map[2].terms[0].dimension, 3);
        assert_eq!(dataflow.accesses[0].map[2].terms[1].dimension, 6);
    }

    #[test]
    fn rejects_nonlinear_declared_dataflow_map() {
        let source = include_str!("../../../examples/tiny_cnn_walkthrough.ritl")
            .replacen("ho + kh", "ho * kh", 1);
        let ast = ritl_syntax::parse_source(&source).expect("syntax parses");
        let error = lower(&ast).expect_err("nonlinear map rejected");
        assert_eq!(error.code, "D0204");
    }
}
