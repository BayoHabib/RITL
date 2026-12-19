use ritl_diagnostics::Span;

pub type Name = String;

#[derive(Clone, Debug, PartialEq)]
pub struct SourceFile {
    pub decls: Vec<TopLevelDecl>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TopLevelDecl {
    Const(ConstDecl),
    Numerics(NumericsDecl),
    Semantic(SemanticDecl),
    Execution(ExecutionDecl),
    Dataflow(DataflowDecl),
    Materialization(MaterializationDecl),
    Parameters(ParameterSetDecl),
    Domain(DomainDecl),
    Discrepancy(DiscrepancyDecl),
    Certify(CertifyDecl),
}

#[derive(Clone, Debug, PartialEq)]
pub struct DataflowDecl {
    pub name: Name,
    pub execution: Name,
    pub accesses: Vec<DataflowAccessDecl>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataflowAccessKind {
    Read,
    Write,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataflowSubset {
    Whole,
    ReindexImage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataflowGuard {
    Always,
    InBounds,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DataflowDomainDimensionDecl {
    pub name: Name,
    pub extent: DimExpr,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DataflowAccessDecl {
    pub action: SpannedName,
    pub kind: DataflowAccessKind,
    pub value: SpannedName,
    pub domain: Vec<DataflowDomainDimensionDecl>,
    pub map: Vec<DimExpr>,
    pub subset: DataflowSubset,
    pub guard: DataflowGuard,
    pub identity: SpannedName,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaterializationDecl {
    pub name: Name,
    pub execution: Name,
    pub baseline: SizeLiteral,
    pub values: Vec<MaterializationValueDecl>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterializationValueKind {
    Source,
    Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaterializationValueDecl {
    pub kind: MaterializationValueKind,
    pub content: Name,
    pub name: Name,
    pub producer: Option<SpannedName>,
    pub consumers: Vec<SpannedName>,
    pub footprint: SizeLiteral,
    pub retained: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SizeLiteral {
    pub amount: String,
    pub unit: Name,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConstDecl {
    pub name: Name,
    pub value: DimExpr,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DimExpr {
    Integer(String, Span),
    Name(Name, Span),
    Add(Box<DimExpr>, Box<DimExpr>, Span),
    Sub(Box<DimExpr>, Box<DimExpr>, Span),
    Mul(Box<DimExpr>, Box<DimExpr>, Span),
    Group(Box<DimExpr>, Span),
}

impl DimExpr {
    #[must_use]
    pub fn span(&self) -> Span {
        match self {
            Self::Integer(_, span)
            | Self::Name(_, span)
            | Self::Add(_, _, span)
            | Self::Sub(_, _, span)
            | Self::Mul(_, _, span)
            | Self::Group(_, span) => *span,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TensorType {
    pub element: Name,
    pub shape: Vec<DimExpr>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NumericsDecl {
    pub name: Name,
    pub scalar: Name,
    pub rounding: Name,
    pub fma: Name,
    pub reassociation: Name,
    pub reduction: Option<ReductionDecl>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReductionDecl {
    pub order: Name,
    pub accumulator: Name,
    pub round_after_each_step: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SemanticDecl {
    pub name: Name,
    pub contract: Name,
    pub items: Vec<SemanticItem>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SemanticItem {
    Value(SemanticValueDecl),
    Op(SemanticOpDecl),
    Observe(ObserveDecl),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticRole {
    Input,
    Param,
    Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SemanticValueDecl {
    pub role: SemanticRole,
    pub name: Name,
    pub ty: TensorType,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SemanticOpDecl {
    pub name: Name,
    pub intrinsic: Name,
    pub inputs: Vec<Name>,
    pub attrs: Vec<Attr>,
    pub outputs: Vec<Name>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObserveDecl {
    pub values: Vec<Name>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExecutionDecl {
    pub name: Name,
    pub target: Name,
    pub exec_values: Vec<ExecValueDecl>,
    pub slots: Vec<SlotDecl>,
    pub encode: Vec<EncodeBinding>,
    pub actions: Vec<ActionDecl>,
    pub precedence: Vec<PrecedenceDecl>,
    pub decode: Vec<DecodeBinding>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExecValueDecl {
    pub name: Name,
    pub ty: TensorType,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotDecl {
    pub name: Name,
    pub ty: TensorType,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Input,
    Param,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EncodeBinding {
    pub source_kind: SourceKind,
    pub semantic_value: Name,
    pub slot: Name,
    pub exec_value: Name,
    pub encoder: Name,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionDecl {
    pub name: Name,
    pub mode: Name,
    pub reads: Vec<ReadStmt>,
    pub call: CallStmt,
    pub provenance: Vec<Name>,
    pub summary: Option<ActionSummaryDecl>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpannedName {
    pub name: Name,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionSummaryDecl {
    pub kind: ActionSummaryKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ActionSummaryKind {
    Exact {
        ops: Vec<SpannedName>,
    },
    Stutter,
    ByRule {
        rule: SpannedName,
        ops: Vec<SpannedName>,
        attrs: Vec<Attr>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReadStmt {
    pub slot: Name,
    pub exec_value: Name,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CallStmt {
    pub callee: Name,
    pub args: Vec<Name>,
    pub attrs: Vec<Attr>,
    pub results: Vec<ExecResult>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExecResult {
    pub slot: Name,
    pub exec_value: Name,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrecedenceDecl {
    pub before: Name,
    pub after: Name,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecodeBinding {
    pub slot: Name,
    pub exec_value: Name,
    pub output: Name,
    pub decoder: Name,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParameterSetDecl {
    pub name: Name,
    pub target: Name,
    pub bindings: Vec<ParameterBindingDecl>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParameterBindingDecl {
    pub parameter: Name,
    pub locator: String,
    pub encoding: Name,
    pub sha256: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DomainDecl {
    pub name: Name,
    pub target: Name,
    pub spec: DomainSpec,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DomainSpec {
    All,
    External(Name),
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiscrepancyDecl {
    pub name: Name,
    pub target: Name,
    pub spec: DiscrepancySpec,
    pub traits: Vec<DiscrepancyTrait>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DiscrepancySpec {
    Exact,
    External(Name),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscrepancyTrait {
    Reflexive,
    Separating,
    Symmetric,
    Triangle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CertifyDecl {
    pub name: Name,
    pub execution: Name,
    pub target: Name,
    pub parameters: Option<Name>,
    pub domain: Name,
    pub discrepancy: Name,
    pub tolerance: NumberLit,
    pub safety: SafetyMethod,
    pub semantics: ProofMethod,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SafetyMethod {
    SlotAnalysis,
    External(Name),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProofMethod {
    Construction(Name),
    TranslationValidation(Name),
    NumericalBound(Name),
    External(Name),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attr {
    pub name: Name,
    pub value: AttrValue,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AttrValue {
    Number(NumberLit),
    Bool(bool, Span),
    String(String, Span),
    Name(Name, Span),
    List(Vec<AttrValue>, Span),
}

impl AttrValue {
    #[must_use]
    pub fn span(&self) -> Span {
        match self {
            Self::Number(number) => number.span,
            Self::Bool(_, span)
            | Self::String(_, span)
            | Self::Name(_, span)
            | Self::List(_, span) => *span,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NumberLit {
    pub text: String,
    pub span: Span,
}
