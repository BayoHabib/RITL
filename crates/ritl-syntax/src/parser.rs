use ritl_diagnostics::{Diagnostic, SourceId, Span};

#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::lexer::{lex, lex_with_source};
use crate::token::{Token, TokenKind};

/// Parses a complete source file using the default source identifier.
///
/// # Errors
///
/// Returns the first lexical or syntactic diagnostic encountered.
pub fn parse_source(source: &str) -> Result<SourceFile, Diagnostic> {
    let tokens = lex(source)?;
    Parser::new(tokens).parse_source_file()
}

/// Parses a complete source file while preserving the supplied source identifier.
///
/// # Errors
///
/// Returns the first lexical or syntactic diagnostic encountered.
pub fn parse_source_with_id(source_id: SourceId, source: &str) -> Result<SourceFile, Diagnostic> {
    let tokens = lex_with_source(source_id, source)?;
    Parser::new(tokens).parse_source_file()
}

struct Parser {
    source_id: SourceId,
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        let source_id = tokens
            .first()
            .map_or(SourceId(0), |token| token.span.source);
        Self {
            source_id,
            tokens,
            pos: 0,
        }
    }

    fn parse_source_file(mut self) -> Result<SourceFile, Diagnostic> {
        let mut decls = Vec::new();
        while !self.at_eof() {
            decls.push(self.parse_top_level_decl()?);
        }
        Ok(SourceFile { decls })
    }

    fn parse_top_level_decl(&mut self) -> Result<TopLevelDecl, Diagnostic> {
        match self.peek_ident() {
            Some("const") => self.parse_const_decl().map(TopLevelDecl::Const),
            Some("numerics") => self.parse_numerics_decl().map(TopLevelDecl::Numerics),
            Some("semantic") => self.parse_semantic_decl().map(TopLevelDecl::Semantic),
            Some("execution") => self.parse_execution_decl().map(TopLevelDecl::Execution),
            Some("dataflow") => self.parse_dataflow_decl().map(TopLevelDecl::Dataflow),
            Some("materialization") => self
                .parse_materialization_decl()
                .map(TopLevelDecl::Materialization),
            Some("parameters") => self
                .parse_parameter_set_decl()
                .map(TopLevelDecl::Parameters),
            Some("domain") => self.parse_domain_decl().map(TopLevelDecl::Domain),
            Some("discrepancy") => self.parse_discrepancy_decl().map(TopLevelDecl::Discrepancy),
            Some("certify") => self.parse_certify_decl().map(TopLevelDecl::Certify),
            Some(other) => Err(self.error_here(
                "P0100",
                format!("unexpected top-level declaration `{other}`"),
            )),
            None => Err(self.expected("top-level declaration")),
        }
    }

    fn parse_dataflow_decl(&mut self) -> Result<DataflowDecl, Diagnostic> {
        let start = self.expect_keyword("dataflow")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("for")?;
        let (execution, _) = self.expect_ident()?;
        self.expect_punct(Punct::LBrace)?;
        let mut accesses = Vec::new();
        while self.at_keyword("access") {
            accesses.push(self.parse_dataflow_access_decl()?);
        }
        let end = self.expect_punct(Punct::RBrace)?.end;
        Ok(DataflowDecl {
            name,
            execution,
            accesses,
            span: self.span(start, end),
        })
    }

    fn parse_dataflow_access_decl(&mut self) -> Result<DataflowAccessDecl, Diagnostic> {
        let start = self.expect_keyword("access")?.start;
        let (action, action_span) = self.expect_ident()?;
        let kind = if self.at_keyword("read") {
            self.bump();
            DataflowAccessKind::Read
        } else if self.at_keyword("write") {
            self.bump();
            DataflowAccessKind::Write
        } else {
            return Err(self.expected("`read` or `write`"));
        };
        let (value, value_span) = self.expect_ident()?;

        self.expect_keyword("domain")?;
        self.expect_punct(Punct::LBracket)?;
        let mut domain = Vec::new();
        if !self.at_punct(Punct::RBracket) {
            loop {
                let (name, name_span) = self.expect_ident()?;
                self.expect_punct(Punct::Eq)?;
                let extent = self.parse_dim_expr()?;
                domain.push(DataflowDomainDimensionDecl {
                    name,
                    span: name_span.join(extent.span()),
                    extent,
                });
                if self.consume_punct(Punct::Comma).is_none() {
                    break;
                }
            }
        }
        self.expect_punct(Punct::RBracket)?;

        self.expect_keyword("map")?;
        self.expect_punct(Punct::LBracket)?;
        let mut map = Vec::new();
        if !self.at_punct(Punct::RBracket) {
            map.push(self.parse_dim_expr()?);
            while self.consume_punct(Punct::Comma).is_some() {
                map.push(self.parse_dim_expr()?);
            }
        }
        self.expect_punct(Punct::RBracket)?;

        self.expect_keyword("subset")?;
        let subset = if self.at_keyword("whole") {
            self.bump();
            DataflowSubset::Whole
        } else if self.at_keyword("reindex_image") {
            self.bump();
            DataflowSubset::ReindexImage
        } else {
            return Err(self.expected("`whole` or `reindex_image`"));
        };

        self.expect_keyword("guard")?;
        let guard = if self.at_keyword("always") {
            self.bump();
            DataflowGuard::Always
        } else if self.at_keyword("in_bounds") {
            self.bump();
            DataflowGuard::InBounds
        } else {
            return Err(self.expected("`always` or `in_bounds`"));
        };

        self.expect_keyword("identity")?;
        let (identity, identity_span) = self.expect_ident()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(DataflowAccessDecl {
            action: SpannedName {
                name: action,
                span: action_span,
            },
            kind,
            value: SpannedName {
                name: value,
                span: value_span,
            },
            domain,
            map,
            subset,
            guard,
            identity: SpannedName {
                name: identity,
                span: identity_span,
            },
            span: self.span(start, end),
        })
    }

    fn parse_materialization_decl(&mut self) -> Result<MaterializationDecl, Diagnostic> {
        let start = self.expect_keyword("materialization")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("for")?;
        let (execution, _) = self.expect_ident()?;
        self.expect_punct(Punct::LBrace)?;
        self.expect_keyword("baseline")?;
        let baseline = self.parse_size_literal()?;
        self.expect_punct(Punct::Semicolon)?;
        let mut values = Vec::new();
        while self.at_keyword("source") || self.at_keyword("value") {
            values.push(self.parse_materialization_value_decl()?);
        }
        let end = self.expect_punct(Punct::RBrace)?.end;
        Ok(MaterializationDecl {
            name,
            execution,
            baseline,
            values,
            span: self.span(start, end),
        })
    }

    fn parse_materialization_value_decl(&mut self) -> Result<MaterializationValueDecl, Diagnostic> {
        let start = self.current_span().start;
        let kind = if self.at_keyword("source") {
            self.bump();
            MaterializationValueKind::Source
        } else {
            self.expect_keyword("value")?;
            MaterializationValueKind::Value
        };
        let (content, _) = self.expect_ident()?;
        self.expect_keyword("as")?;
        let (name, _) = self.expect_ident()?;
        let mut producer = None;
        let mut consumers = Vec::new();
        let mut footprint = None;
        let mut retained = false;
        while !self.at_punct(Punct::Semicolon) {
            match self.peek_ident() {
                Some("produced_by") => {
                    self.bump();
                    if producer.is_some() {
                        return Err(self.error_here("M1005", "duplicate `produced_by` clause"));
                    }
                    let (name, span) = self.expect_ident()?;
                    producer = Some(SpannedName { name, span });
                }
                Some("consumed_by") => {
                    self.bump();
                    self.expect_punct(Punct::LBracket)?;
                    if !self.at_punct(Punct::RBracket) {
                        let (name, span) = self.expect_ident()?;
                        consumers.push(SpannedName { name, span });
                        while self.consume_punct(Punct::Comma).is_some() {
                            let (name, span) = self.expect_ident()?;
                            consumers.push(SpannedName { name, span });
                        }
                    }
                    self.expect_punct(Punct::RBracket)?;
                }
                Some("size") => {
                    self.bump();
                    if footprint.is_some() {
                        return Err(self.error_here("M1006", "duplicate `size` clause"));
                    }
                    footprint = Some(self.parse_size_literal()?);
                }
                Some("retain") => {
                    self.bump();
                    if retained {
                        return Err(self.error_here("M1007", "duplicate `retain` clause"));
                    }
                    retained = true;
                }
                _ => return Err(self.expected("materialization value clause")),
            }
        }
        let end = self.expect_punct(Punct::Semicolon)?.end;
        let footprint = footprint.ok_or_else(|| {
            Diagnostic::new(
                "M1001",
                "materialization value requires a `size` clause",
                self.span(start, end),
            )
        })?;
        Ok(MaterializationValueDecl {
            kind,
            content,
            name,
            producer,
            consumers,
            footprint,
            retained,
            span: self.span(start, end),
        })
    }

    fn parse_size_literal(&mut self) -> Result<SizeLiteral, Diagnostic> {
        let token = self
            .consume_int()
            .ok_or_else(|| self.expected("non-negative integer byte count"))?;
        let TokenKind::Int(amount) = token.kind else {
            return Err(self.expected("non-negative integer byte count"));
        };
        let (unit, unit_span) = self.expect_ident()?;
        Ok(SizeLiteral {
            amount,
            unit,
            span: token.span.join(unit_span),
        })
    }

    fn parse_const_decl(&mut self) -> Result<ConstDecl, Diagnostic> {
        let start = self.expect_keyword("const")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_punct(Punct::Eq)?;
        let value = self.parse_dim_expr()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(ConstDecl {
            name,
            value,
            span: self.span(start, end),
        })
    }

    fn parse_dim_expr(&mut self) -> Result<DimExpr, Diagnostic> {
        self.parse_dim_sum()
    }

    fn parse_dim_sum(&mut self) -> Result<DimExpr, Diagnostic> {
        let mut lhs = self.parse_dim_product()?;
        loop {
            if self.consume_punct(Punct::Plus).is_some() {
                let rhs = self.parse_dim_product()?;
                let span = lhs.span().join(rhs.span());
                lhs = DimExpr::Add(Box::new(lhs), Box::new(rhs), span);
            } else if self.consume_punct(Punct::Minus).is_some() {
                let rhs = self.parse_dim_product()?;
                let span = lhs.span().join(rhs.span());
                lhs = DimExpr::Sub(Box::new(lhs), Box::new(rhs), span);
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_dim_product(&mut self) -> Result<DimExpr, Diagnostic> {
        let mut lhs = self.parse_dim_atom()?;
        while self.consume_punct(Punct::Star).is_some() {
            let rhs = self.parse_dim_atom()?;
            let span = lhs.span().join(rhs.span());
            lhs = DimExpr::Mul(Box::new(lhs), Box::new(rhs), span);
        }
        Ok(lhs)
    }

    fn parse_dim_atom(&mut self) -> Result<DimExpr, Diagnostic> {
        if let Some(token) = self.consume_int() {
            if let TokenKind::Int(text) = token.kind {
                return Ok(DimExpr::Integer(text, token.span));
            }
            unreachable!();
        }

        if matches!(self.peek_kind(), TokenKind::Ident(_)) {
            let (name, span) = self.expect_ident()?;
            return Ok(DimExpr::Name(name, span));
        }

        if let Some(open) = self.consume_punct(Punct::LParen) {
            let expr = self.parse_dim_expr()?;
            let close = self.expect_punct(Punct::RParen)?;
            return Ok(DimExpr::Group(
                Box::new(expr),
                self.span(open.start, close.end),
            ));
        }

        Err(self.expected("dimension expression"))
    }

    fn parse_tensor_type(&mut self) -> Result<TensorType, Diagnostic> {
        let start = self.expect_keyword("tensor")?.start;
        self.expect_punct(Punct::LAngle)?;
        let (element, _) = self.expect_ident()?;
        self.expect_punct(Punct::Comma)?;
        self.expect_punct(Punct::LBracket)?;
        let mut shape = Vec::new();
        if !self.at_punct(Punct::RBracket) {
            shape.push(self.parse_dim_expr()?);
            while self.consume_punct(Punct::Comma).is_some() {
                shape.push(self.parse_dim_expr()?);
            }
        }
        self.expect_punct(Punct::RBracket)?;
        let end = self.expect_punct(Punct::RAngle)?.end;
        Ok(TensorType {
            element,
            shape,
            span: self.span(start, end),
        })
    }

    fn parse_numerics_decl(&mut self) -> Result<NumericsDecl, Diagnostic> {
        let start = self.expect_keyword("numerics")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_punct(Punct::LBrace)?;

        self.expect_keyword("scalar")?;
        self.expect_punct(Punct::Eq)?;
        let (scalar, _) = self.expect_ident()?;
        self.expect_punct(Punct::Semicolon)?;

        self.expect_keyword("rounding")?;
        self.expect_punct(Punct::Eq)?;
        let (rounding, _) = self.expect_ident()?;
        self.expect_punct(Punct::Semicolon)?;

        self.expect_keyword("fma")?;
        self.expect_punct(Punct::Eq)?;
        let (fma, _) = self.expect_ident()?;
        self.expect_punct(Punct::Semicolon)?;

        self.expect_keyword("reassociation")?;
        self.expect_punct(Punct::Eq)?;
        let (reassociation, _) = self.expect_ident()?;
        self.expect_punct(Punct::Semicolon)?;

        let reduction = if self.at_keyword("reduction") {
            Some(self.parse_reduction_decl()?)
        } else {
            None
        };

        let end = self.expect_punct(Punct::RBrace)?.end;
        Ok(NumericsDecl {
            name,
            scalar,
            rounding,
            fma,
            reassociation,
            reduction,
            span: self.span(start, end),
        })
    }

    fn parse_reduction_decl(&mut self) -> Result<ReductionDecl, Diagnostic> {
        let start = self.expect_keyword("reduction")?.start;
        self.expect_punct(Punct::LBrace)?;

        self.expect_keyword("order")?;
        self.expect_punct(Punct::Eq)?;
        let (order, _) = self.expect_ident()?;
        self.expect_punct(Punct::Semicolon)?;

        self.expect_keyword("accumulator")?;
        self.expect_punct(Punct::Eq)?;
        let (accumulator, _) = self.expect_ident()?;
        self.expect_punct(Punct::Semicolon)?;

        self.expect_keyword("round_after_each_step")?;
        self.expect_punct(Punct::Eq)?;
        let round_after_each_step = self.parse_bool()?;
        self.expect_punct(Punct::Semicolon)?;

        let end = self.expect_punct(Punct::RBrace)?.end;
        Ok(ReductionDecl {
            order,
            accumulator,
            round_after_each_step,
            span: self.span(start, end),
        })
    }

    fn parse_semantic_decl(&mut self) -> Result<SemanticDecl, Diagnostic> {
        let start = self.expect_keyword("semantic")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("using")?;
        let (contract, _) = self.expect_ident()?;
        self.expect_punct(Punct::LBrace)?;

        let mut items = Vec::new();
        while !self.at_punct(Punct::RBrace) {
            match self.peek_ident() {
                Some("input" | "param" | "value") => {
                    items.push(SemanticItem::Value(self.parse_semantic_value_decl()?));
                }
                Some("op") => items.push(SemanticItem::Op(self.parse_semantic_op_decl()?)),
                Some("observe") => {
                    items.push(SemanticItem::Observe(self.parse_observe_decl()?));
                }
                Some(other) => {
                    return Err(
                        self.error_here("P0200", format!("unexpected semantic item `{other}`"))
                    );
                }
                None => return Err(self.expected("semantic item or `}`")),
            }
        }

        let end = self.expect_punct(Punct::RBrace)?.end;
        Ok(SemanticDecl {
            name,
            contract,
            items,
            span: self.span(start, end),
        })
    }

    fn parse_semantic_value_decl(&mut self) -> Result<SemanticValueDecl, Diagnostic> {
        let start = self.current_span().start;
        let role = match self.peek_ident() {
            Some("input") => {
                self.bump();
                SemanticRole::Input
            }
            Some("param") => {
                self.bump();
                SemanticRole::Param
            }
            Some("value") => {
                self.bump();
                SemanticRole::Value
            }
            _ => return Err(self.expected("`input`, `param`, or `value`")),
        };
        let (name, _) = self.expect_ident()?;
        self.expect_punct(Punct::Colon)?;
        let ty = self.parse_tensor_type()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(SemanticValueDecl {
            role,
            name,
            ty,
            span: self.span(start, end),
        })
    }

    fn parse_semantic_op_decl(&mut self) -> Result<SemanticOpDecl, Diagnostic> {
        let start = self.expect_keyword("op")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_punct(Punct::Eq)?;
        let (intrinsic, _) = self.expect_ident()?;
        self.expect_punct(Punct::LParen)?;
        let (inputs, attrs) = self.parse_call_interior()?;
        self.expect_punct(Punct::RParen)?;
        self.expect_punct(Punct::Arrow)?;
        let outputs = self.parse_value_result_list()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(SemanticOpDecl {
            name,
            intrinsic,
            inputs,
            attrs,
            outputs,
            span: self.span(start, end),
        })
    }

    fn parse_observe_decl(&mut self) -> Result<ObserveDecl, Diagnostic> {
        let start = self.expect_keyword("observe")?.start;
        let mut values = vec![self.expect_ident()?.0];
        while self.consume_punct(Punct::Comma).is_some() {
            values.push(self.expect_ident()?.0);
        }
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(ObserveDecl {
            values,
            span: self.span(start, end),
        })
    }

    fn parse_execution_decl(&mut self) -> Result<ExecutionDecl, Diagnostic> {
        let start = self.expect_keyword("execution")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("for")?;
        let (target, _) = self.expect_ident()?;
        self.expect_punct(Punct::LBrace)?;

        let mut exec_values = Vec::new();
        let mut slots = Vec::new();
        while self.at_keyword("exec_value") || self.at_keyword("slot") {
            if self.at_keyword("exec_value") {
                exec_values.push(self.parse_exec_value_decl()?);
            } else {
                slots.push(self.parse_slot_decl()?);
            }
        }

        let encode = self.parse_encode_block()?;

        let mut actions = Vec::new();
        let mut precedence = Vec::new();
        while self.at_keyword("action") || self.at_keyword("precedence") {
            if self.at_keyword("action") {
                actions.push(self.parse_action_decl()?);
            } else {
                precedence.push(self.parse_precedence_decl()?);
            }
        }

        let decode = self.parse_decode_block()?;
        let end = self.expect_punct(Punct::RBrace)?.end;

        Ok(ExecutionDecl {
            name,
            target,
            exec_values,
            slots,
            encode,
            actions,
            precedence,
            decode,
            span: self.span(start, end),
        })
    }

    fn parse_exec_value_decl(&mut self) -> Result<ExecValueDecl, Diagnostic> {
        let start = self.expect_keyword("exec_value")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_punct(Punct::Colon)?;
        let ty = self.parse_tensor_type()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(ExecValueDecl {
            name,
            ty,
            span: self.span(start, end),
        })
    }

    fn parse_slot_decl(&mut self) -> Result<SlotDecl, Diagnostic> {
        let start = self.expect_keyword("slot")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_punct(Punct::Colon)?;
        let ty = self.parse_tensor_type()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(SlotDecl {
            name,
            ty,
            span: self.span(start, end),
        })
    }

    fn parse_encode_block(&mut self) -> Result<Vec<EncodeBinding>, Diagnostic> {
        self.expect_keyword("encode")?;
        self.expect_punct(Punct::LBrace)?;
        let mut bindings = Vec::new();
        while !self.at_punct(Punct::RBrace) {
            bindings.push(self.parse_encode_binding()?);
        }
        self.expect_punct(Punct::RBrace)?;
        Ok(bindings)
    }

    fn parse_encode_binding(&mut self) -> Result<EncodeBinding, Diagnostic> {
        let start = self.current_span().start;
        let source_kind = match self.peek_ident() {
            Some("input") => {
                self.bump();
                SourceKind::Input
            }
            Some("param") => {
                self.bump();
                SourceKind::Param
            }
            _ => return Err(self.expected("`input` or `param`")),
        };
        let (semantic_value, _) = self.expect_ident()?;
        self.expect_punct(Punct::Arrow)?;
        let (slot, _) = self.expect_ident()?;
        self.expect_keyword("as")?;
        let (exec_value, _) = self.expect_ident()?;
        self.expect_keyword("using")?;
        let (encoder, _) = self.expect_ident()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(EncodeBinding {
            source_kind,
            semantic_value,
            slot,
            exec_value,
            encoder,
            span: self.span(start, end),
        })
    }

    fn parse_action_decl(&mut self) -> Result<ActionDecl, Diagnostic> {
        let start = self.expect_keyword("action")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("using")?;
        let (mode, _) = self.expect_ident()?;
        self.expect_punct(Punct::LBrace)?;

        let mut reads = Vec::new();
        while self.at_keyword("read") {
            reads.push(self.parse_read_stmt()?);
        }
        let call = self.parse_call_stmt()?;

        let mut provenance = Vec::new();
        let mut saw_implements = false;
        let mut summary = None;
        while self.at_keyword("implements") || self.at_keyword("summary") {
            if self.at_keyword("implements") {
                if saw_implements {
                    return Err(Diagnostic::new(
                        "P0101",
                        "an action may contain at most one `implements` statement",
                        self.current_span(),
                    ));
                }
                provenance = self.parse_implements_stmt()?;
                saw_implements = true;
            } else {
                if summary.is_some() {
                    return Err(Diagnostic::new(
                        "P0101",
                        "an action may contain at most one `summary` statement",
                        self.current_span(),
                    ));
                }
                summary = Some(self.parse_summary_stmt()?);
            }
        }
        let end = self.expect_punct(Punct::RBrace)?.end;

        Ok(ActionDecl {
            name,
            mode,
            reads,
            call,
            provenance,
            summary,
            span: self.span(start, end),
        })
    }

    fn parse_read_stmt(&mut self) -> Result<ReadStmt, Diagnostic> {
        let start = self.expect_keyword("read")?.start;
        let (slot, _) = self.expect_ident()?;
        self.expect_keyword("as")?;
        let (exec_value, _) = self.expect_ident()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(ReadStmt {
            slot,
            exec_value,
            span: self.span(start, end),
        })
    }

    fn parse_call_stmt(&mut self) -> Result<CallStmt, Diagnostic> {
        let start = self.expect_keyword("call")?.start;
        let (callee, _) = self.expect_ident()?;
        self.expect_punct(Punct::LParen)?;
        let (args, attrs) = self.parse_call_interior()?;
        self.expect_punct(Punct::RParen)?;
        self.expect_punct(Punct::Arrow)?;
        let results = self.parse_exec_result_list()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(CallStmt {
            callee,
            args,
            attrs,
            results,
            span: self.span(start, end),
        })
    }

    fn parse_call_interior(&mut self) -> Result<(Vec<Name>, Vec<Attr>), Diagnostic> {
        let mut args = Vec::new();
        let mut attrs = Vec::new();

        if !self.at_punct(Punct::RParen) && !self.at_punct(Punct::Semicolon) {
            args.push(self.expect_ident()?.0);
            while self.consume_punct(Punct::Comma).is_some() {
                args.push(self.expect_ident()?.0);
            }
        }

        if self.consume_punct(Punct::Semicolon).is_some() {
            if self.at_punct(Punct::RParen) {
                return Err(self.expected("attribute after `;`"));
            }
            attrs.push(self.parse_attr()?);
            while self.consume_punct(Punct::Comma).is_some() {
                attrs.push(self.parse_attr()?);
            }
        }

        Ok((args, attrs))
    }

    fn parse_attr(&mut self) -> Result<Attr, Diagnostic> {
        let start = self.current_span().start;
        let (name, _) = self.expect_ident()?;
        self.expect_punct(Punct::Eq)?;
        let value = self.parse_attr_value()?;
        Ok(Attr {
            name,
            span: self.span(start, value.span().end),
            value,
        })
    }

    fn parse_attr_value(&mut self) -> Result<AttrValue, Diagnostic> {
        if let Some(token) = self.consume_number() {
            let (TokenKind::Int(text) | TokenKind::Float(text)) = token.kind else {
                return Err(Diagnostic::new(
                    "P0101",
                    "expected number literal",
                    token.span,
                ));
            };
            return Ok(AttrValue::Number(NumberLit {
                text,
                span: token.span,
            }));
        }

        if self.at_keyword("true") || self.at_keyword("false") {
            let span = self.current_span();
            let value = self.parse_bool()?;
            return Ok(AttrValue::Bool(value, span));
        }

        if let Some(token) = self.consume_string() {
            if let TokenKind::String(value) = token.kind {
                return Ok(AttrValue::String(value, token.span));
            }
            unreachable!();
        }

        if let Some(open) = self.consume_punct(Punct::LBracket) {
            let mut values = Vec::new();
            if !self.at_punct(Punct::RBracket) {
                values.push(self.parse_attr_value()?);
                while self.consume_punct(Punct::Comma).is_some() {
                    values.push(self.parse_attr_value()?);
                }
            }
            let close = self.expect_punct(Punct::RBracket)?;
            return Ok(AttrValue::List(values, self.span(open.start, close.end)));
        }

        if matches!(self.peek_kind(), TokenKind::Ident(_)) {
            let (name, span) = self.expect_ident()?;
            return Ok(AttrValue::Name(name, span));
        }

        Err(self.expected("attribute value"))
    }

    fn parse_value_result_list(&mut self) -> Result<Vec<Name>, Diagnostic> {
        if self.consume_punct(Punct::LParen).is_some() {
            let mut outputs = Vec::new();
            if !self.at_punct(Punct::RParen) {
                outputs.push(self.expect_ident()?.0);
                while self.consume_punct(Punct::Comma).is_some() {
                    outputs.push(self.expect_ident()?.0);
                }
            }
            self.expect_punct(Punct::RParen)?;
            Ok(outputs)
        } else {
            Ok(vec![self.expect_ident()?.0])
        }
    }

    fn parse_exec_result_list(&mut self) -> Result<Vec<ExecResult>, Diagnostic> {
        self.expect_punct(Punct::LParen)?;
        let mut results = Vec::new();
        if !self.at_punct(Punct::RParen) {
            results.push(self.parse_exec_result()?);
            while self.consume_punct(Punct::Comma).is_some() {
                results.push(self.parse_exec_result()?);
            }
        }
        self.expect_punct(Punct::RParen)?;
        Ok(results)
    }

    fn parse_exec_result(&mut self) -> Result<ExecResult, Diagnostic> {
        let start = self.current_span().start;
        let (slot, _) = self.expect_ident()?;
        self.expect_keyword("as")?;
        let (exec_value, span) = self.expect_ident()?;
        Ok(ExecResult {
            slot,
            exec_value,
            span: self.span(start, span.end),
        })
    }

    fn parse_implements_stmt(&mut self) -> Result<Vec<Name>, Diagnostic> {
        self.expect_keyword("implements")?;
        self.expect_punct(Punct::LBracket)?;
        let mut names = Vec::new();
        if !self.at_punct(Punct::RBracket) {
            names.push(self.expect_ident()?.0);
            while self.consume_punct(Punct::Comma).is_some() {
                names.push(self.expect_ident()?.0);
            }
        }
        self.expect_punct(Punct::RBracket)?;
        self.expect_punct(Punct::Semicolon)?;
        Ok(names)
    }

    fn parse_summary_stmt(&mut self) -> Result<ActionSummaryDecl, Diagnostic> {
        let start = self.expect_keyword("summary")?.start;

        let kind = if self.at_keyword("exact") {
            self.bump();
            ActionSummaryKind::Exact {
                ops: self.parse_summary_op_list()?,
            }
        } else if self.at_keyword("stutter") {
            self.bump();
            ActionSummaryKind::Stutter
        } else if self.at_keyword("by") {
            self.bump();
            let (rule, rule_span) = self.expect_ident()?;
            let ops = self.parse_summary_op_list()?;
            self.expect_punct(Punct::LParen)?;

            let mut attrs = Vec::new();
            if !self.at_punct(Punct::RParen) {
                attrs.push(self.parse_attr()?);
                while self.consume_punct(Punct::Comma).is_some() {
                    attrs.push(self.parse_attr()?);
                }
            }
            self.expect_punct(Punct::RParen)?;

            ActionSummaryKind::ByRule {
                rule: SpannedName {
                    name: rule,
                    span: rule_span,
                },
                ops,
                attrs,
            }
        } else {
            return Err(self.expected("`exact`, `stutter`, or `by`"));
        };

        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(ActionSummaryDecl {
            kind,
            span: self.span(start, end),
        })
    }

    fn parse_summary_op_list(&mut self) -> Result<Vec<SpannedName>, Diagnostic> {
        self.expect_punct(Punct::LBracket)?;
        if self.at_punct(Punct::RBracket) {
            return Err(self.expected("semantic operator occurrence"));
        }

        let mut ops = Vec::new();
        loop {
            let (name, span) = self.expect_ident()?;
            ops.push(SpannedName { name, span });
            if self.consume_punct(Punct::Comma).is_none() {
                break;
            }
        }
        self.expect_punct(Punct::RBracket)?;
        Ok(ops)
    }

    fn parse_precedence_decl(&mut self) -> Result<PrecedenceDecl, Diagnostic> {
        let start = self.expect_keyword("precedence")?.start;
        let (before, _) = self.expect_ident()?;
        self.expect_punct(Punct::LAngle)?;
        let (after, _) = self.expect_ident()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(PrecedenceDecl {
            before,
            after,
            span: self.span(start, end),
        })
    }

    fn parse_decode_block(&mut self) -> Result<Vec<DecodeBinding>, Diagnostic> {
        self.expect_keyword("decode")?;
        self.expect_punct(Punct::LBrace)?;
        let mut bindings = Vec::new();
        while !self.at_punct(Punct::RBrace) {
            bindings.push(self.parse_decode_binding()?);
        }
        self.expect_punct(Punct::RBrace)?;
        Ok(bindings)
    }

    fn parse_decode_binding(&mut self) -> Result<DecodeBinding, Diagnostic> {
        let start = self.current_span().start;
        let (slot, _) = self.expect_ident()?;
        self.expect_keyword("as")?;
        let (exec_value, _) = self.expect_ident()?;
        self.expect_punct(Punct::Arrow)?;
        self.expect_keyword("output")?;
        let (output, _) = self.expect_ident()?;
        self.expect_keyword("using")?;
        let (decoder, _) = self.expect_ident()?;
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(DecodeBinding {
            slot,
            exec_value,
            output,
            decoder,
            span: self.span(start, end),
        })
    }

    fn parse_parameter_set_decl(&mut self) -> Result<ParameterSetDecl, Diagnostic> {
        let start = self.expect_keyword("parameters")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("for")?;
        let (target, _) = self.expect_ident()?;
        self.expect_punct(Punct::LBrace)?;

        let mut bindings = Vec::new();
        while !self.at_punct(Punct::RBrace) {
            let bind_start = self.expect_keyword("bind")?.start;
            let (parameter, _) = self.expect_ident()?;
            self.expect_punct(Punct::Eq)?;
            self.expect_keyword("external")?;
            let (locator, _) = self.expect_string()?;
            self.expect_keyword("encoding")?;
            let (encoding, _) = self.expect_ident()?;
            self.expect_keyword("sha256")?;
            let (sha256, _) = self.expect_string()?;
            let bind_end = self.expect_punct(Punct::Semicolon)?.end;
            bindings.push(ParameterBindingDecl {
                parameter,
                locator,
                encoding,
                sha256,
                span: self.span(bind_start, bind_end),
            });
        }

        let end = self.expect_punct(Punct::RBrace)?.end;
        Ok(ParameterSetDecl {
            name,
            target,
            bindings,
            span: self.span(start, end),
        })
    }

    fn parse_domain_decl(&mut self) -> Result<DomainDecl, Diagnostic> {
        let start = self.expect_keyword("domain")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("for")?;
        let (target, _) = self.expect_ident()?;
        self.expect_punct(Punct::Eq)?;
        let spec = if self.at_keyword("all") {
            self.bump();
            DomainSpec::All
        } else if self.at_keyword("external") {
            self.bump();
            DomainSpec::External(self.expect_ident()?.0)
        } else {
            return Err(self.expected("`all` or `external <name>`"));
        };
        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(DomainDecl {
            name,
            target,
            spec,
            span: self.span(start, end),
        })
    }

    fn parse_discrepancy_decl(&mut self) -> Result<DiscrepancyDecl, Diagnostic> {
        let start = self.expect_keyword("discrepancy")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("for")?;
        let (target, _) = self.expect_ident()?;
        self.expect_punct(Punct::Eq)?;
        let spec = if self.at_keyword("exact") {
            self.bump();
            DiscrepancySpec::Exact
        } else if self.at_keyword("external") {
            self.bump();
            DiscrepancySpec::External(self.expect_ident()?.0)
        } else {
            return Err(self.expected("`exact` or `external <name>`"));
        };

        let traits = if self.at_keyword("traits") {
            self.bump();
            self.expect_punct(Punct::LBracket)?;
            let mut traits = Vec::new();
            if !self.at_punct(Punct::RBracket) {
                traits.push(self.parse_discrepancy_trait()?);
                while self.consume_punct(Punct::Comma).is_some() {
                    traits.push(self.parse_discrepancy_trait()?);
                }
            }
            self.expect_punct(Punct::RBracket)?;
            traits
        } else {
            Vec::new()
        };

        let end = self.expect_punct(Punct::Semicolon)?.end;
        Ok(DiscrepancyDecl {
            name,
            target,
            spec,
            traits,
            span: self.span(start, end),
        })
    }

    fn parse_discrepancy_trait(&mut self) -> Result<DiscrepancyTrait, Diagnostic> {
        match self.peek_ident() {
            Some("reflexive") => {
                self.bump();
                Ok(DiscrepancyTrait::Reflexive)
            }
            Some("separating") => {
                self.bump();
                Ok(DiscrepancyTrait::Separating)
            }
            Some("symmetric") => {
                self.bump();
                Ok(DiscrepancyTrait::Symmetric)
            }
            Some("triangle") => {
                self.bump();
                Ok(DiscrepancyTrait::Triangle)
            }
            _ => Err(self.expected("discrepancy trait")),
        }
    }

    fn parse_certify_decl(&mut self) -> Result<CertifyDecl, Diagnostic> {
        let start = self.expect_keyword("certify")?.start;
        let (name, _) = self.expect_ident()?;
        self.expect_keyword("execution")?;
        let (execution, _) = self.expect_ident()?;
        self.expect_keyword("refines")?;
        let (target, _) = self.expect_ident()?;
        let parameters = if self.at_keyword("parameters") {
            self.bump();
            Some(self.expect_ident()?.0)
        } else {
            None
        };
        self.expect_keyword("on")?;
        let (domain, _) = self.expect_ident()?;
        self.expect_keyword("with")?;
        let (discrepancy, _) = self.expect_ident()?;
        self.expect_keyword("tolerance")?;
        let tolerance = self.parse_number_lit()?;
        self.expect_punct(Punct::LBrace)?;

        self.expect_keyword("safety")?;
        self.expect_keyword("by")?;
        let safety = self.parse_safety_method()?;
        self.expect_punct(Punct::Semicolon)?;

        self.expect_keyword("semantics")?;
        self.expect_keyword("by")?;
        let semantics = self.parse_proof_method()?;
        self.expect_punct(Punct::Semicolon)?;

        let end = self.expect_punct(Punct::RBrace)?.end;
        Ok(CertifyDecl {
            name,
            execution,
            target,
            parameters,
            domain,
            discrepancy,
            tolerance,
            safety,
            semantics,
            span: self.span(start, end),
        })
    }

    fn parse_safety_method(&mut self) -> Result<SafetyMethod, Diagnostic> {
        if self.at_keyword("slot_analysis") {
            self.bump();
            Ok(SafetyMethod::SlotAnalysis)
        } else if self.at_keyword("external") {
            self.bump();
            Ok(SafetyMethod::External(self.expect_ident()?.0))
        } else {
            Err(self.expected("safety method"))
        }
    }

    fn parse_proof_method(&mut self) -> Result<ProofMethod, Diagnostic> {
        match self.peek_ident() {
            Some("construction") => {
                self.bump();
                Ok(ProofMethod::Construction(self.expect_ident()?.0))
            }
            Some("translation_validation") => {
                self.bump();
                Ok(ProofMethod::TranslationValidation(self.expect_ident()?.0))
            }
            Some("numerical_bound") => {
                self.bump();
                Ok(ProofMethod::NumericalBound(self.expect_ident()?.0))
            }
            Some("external") => {
                self.bump();
                Ok(ProofMethod::External(self.expect_ident()?.0))
            }
            _ => Err(self.expected("proof method")),
        }
    }

    fn parse_number_lit(&mut self) -> Result<NumberLit, Diagnostic> {
        let token = self
            .consume_number()
            .ok_or_else(|| self.expected("number literal"))?;
        let (TokenKind::Int(text) | TokenKind::Float(text)) = token.kind else {
            return Err(Diagnostic::new(
                "P0101",
                "expected number literal",
                token.span,
            ));
        };
        Ok(NumberLit {
            text,
            span: token.span,
        })
    }

    fn parse_bool(&mut self) -> Result<bool, Diagnostic> {
        if self.at_keyword("true") {
            self.bump();
            Ok(true)
        } else if self.at_keyword("false") {
            self.bump();
            Ok(false)
        } else {
            Err(self.expected("boolean literal"))
        }
    }

    fn expect_keyword(&mut self, keyword: &str) -> Result<Span, Diagnostic> {
        if self.at_keyword(keyword) {
            Ok(self.bump().span)
        } else {
            Err(self.expected(format!("`{keyword}`")))
        }
    }

    fn at_keyword(&self, keyword: &str) -> bool {
        self.peek_ident() == Some(keyword)
    }

    fn expect_ident(&mut self) -> Result<(String, Span), Diagnostic> {
        let token = self.current().clone();
        match token.kind {
            TokenKind::Ident(value) => {
                self.pos += 1;
                Ok((value, token.span))
            }
            _ => Err(self.expected("identifier")),
        }
    }

    fn expect_string(&mut self) -> Result<(String, Span), Diagnostic> {
        let token = self.current().clone();
        match token.kind {
            TokenKind::String(value) => {
                self.pos += 1;
                Ok((value, token.span))
            }
            _ => Err(self.expected("string literal")),
        }
    }

    fn peek_ident(&self) -> Option<&str> {
        match &self.current().kind {
            TokenKind::Ident(value) => Some(value.as_str()),
            _ => None,
        }
    }

    fn consume_int(&mut self) -> Option<Token> {
        if matches!(&self.current().kind, TokenKind::Int(_)) {
            Some(self.bump())
        } else {
            None
        }
    }

    fn consume_number(&mut self) -> Option<Token> {
        if matches!(
            &self.current().kind,
            TokenKind::Int(_) | TokenKind::Float(_)
        ) {
            Some(self.bump())
        } else {
            None
        }
    }

    fn consume_string(&mut self) -> Option<Token> {
        if matches!(&self.current().kind, TokenKind::String(_)) {
            Some(self.bump())
        } else {
            None
        }
    }

    fn at_punct(&self, punct: Punct) -> bool {
        punct.matches(&self.current().kind)
    }

    fn consume_punct(&mut self, punct: Punct) -> Option<Span> {
        if self.at_punct(punct) {
            Some(self.bump().span)
        } else {
            None
        }
    }

    fn expect_punct(&mut self, punct: Punct) -> Result<Span, Diagnostic> {
        if self.at_punct(punct) {
            Ok(self.bump().span)
        } else {
            Err(self.expected(punct.name()))
        }
    }

    fn at_eof(&self) -> bool {
        matches!(&self.current().kind, TokenKind::Eof)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn current_span(&self) -> Span {
        self.current().span
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.current().kind
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        if !matches!(token.kind, TokenKind::Eof) {
            self.pos += 1;
        }
        token
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span::in_source(self.source_id, start, end)
    }

    fn expected(&self, expected: impl Into<String>) -> Diagnostic {
        let expected = expected.into();
        Diagnostic::new(
            "P0101",
            format!(
                "expected {expected}, found {}",
                self.current().kind.display_name()
            ),
            self.current_span(),
        )
    }

    fn error_here(&self, code: &'static str, message: impl Into<String>) -> Diagnostic {
        Diagnostic::new(code, message, self.current_span())
    }
}

#[derive(Clone, Copy)]
enum Punct {
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LParen,
    RParen,
    LAngle,
    RAngle,
    Comma,
    Semicolon,
    Colon,
    Eq,
    Plus,
    Minus,
    Star,
    Arrow,
}

impl Punct {
    fn matches(self, kind: &TokenKind) -> bool {
        match self {
            Self::LBrace => matches!(kind, TokenKind::LBrace),
            Self::RBrace => matches!(kind, TokenKind::RBrace),
            Self::LBracket => matches!(kind, TokenKind::LBracket),
            Self::RBracket => matches!(kind, TokenKind::RBracket),
            Self::LParen => matches!(kind, TokenKind::LParen),
            Self::RParen => matches!(kind, TokenKind::RParen),
            Self::LAngle => matches!(kind, TokenKind::LAngle),
            Self::RAngle => matches!(kind, TokenKind::RAngle),
            Self::Comma => matches!(kind, TokenKind::Comma),
            Self::Semicolon => matches!(kind, TokenKind::Semicolon),
            Self::Colon => matches!(kind, TokenKind::Colon),
            Self::Eq => matches!(kind, TokenKind::Eq),
            Self::Plus => matches!(kind, TokenKind::Plus),
            Self::Minus => matches!(kind, TokenKind::Minus),
            Self::Star => matches!(kind, TokenKind::Star),
            Self::Arrow => matches!(kind, TokenKind::Arrow),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::LBrace => "`{`",
            Self::RBrace => "`}`",
            Self::LBracket => "`[`",
            Self::RBracket => "`]`",
            Self::LParen => "`(`",
            Self::RParen => "`)`",
            Self::LAngle => "`<`",
            Self::RAngle => "`>`",
            Self::Comma => "`,`",
            Self::Semicolon => "`;`",
            Self::Colon => "`:`",
            Self::Eq => "`=`",
            Self::Plus => "`+`",
            Self::Minus => "`-`",
            Self::Star => "`*`",
            Self::Arrow => "`->`",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary_source() -> &'static str {
        r"
            numerics n {
                scalar = real;
                rounding = exact;
                fma = allowed;
                reassociation = allowed;
            }
            semantic S using n {
                input x : tensor<f64, []>;
                value y : tensor<f64, []>;
                value z : tensor<f64, []>;
                op f = relu(x) -> y;
                op g = relu(y) -> z;
                op summary = relu(z) -> z;
                observe z;
            }
            execution E for S {
                encode {}
                action fusion using exact {
                    call fused() -> ();
                    implements [f];
                    summary exact [f, g, f];
                }
                action synchronization using exact {
                    call synchronize() -> ();
                    summary stutter;
                    implements [];
                }
                action tile using exact {
                    call tile() -> ();
                    summary by tile_add_partial [summary] (index = 0, count = 2);
                }
                action legacy using exact {
                    call legacy() -> ();
                }
                decode {}
            }
        "
    }

    #[test]
    fn parses_projected_residual_conformance_program() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let file = parse_source(source).expect("projected residual should parse");
        assert_eq!(file.decls.len(), 13);
        assert!(file
            .decls
            .iter()
            .any(|decl| matches!(decl, TopLevelDecl::Semantic(_))));
        assert!(file
            .decls
            .iter()
            .any(|decl| matches!(decl, TopLevelDecl::Execution(_))));
        assert!(file
            .decls
            .iter()
            .any(|decl| matches!(decl, TopLevelDecl::Parameters(_))));
    }

    #[test]
    fn preserves_duplicate_semantic_arguments() {
        let source = r"
            numerics n {
                scalar = real;
                rounding = exact;
                fma = allowed;
                reassociation = allowed;
            }
            semantic M using n {
                input x : tensor<f64, []>;
                value y : tensor<f64, []>;
                op a = add(x, x) -> y;
                observe y;
            }
        ";
        let file = parse_source(source).expect("parse");
        let semantic = file
            .decls
            .iter()
            .find_map(|decl| match decl {
                TopLevelDecl::Semantic(value) => Some(value),
                _ => None,
            })
            .expect("semantic");
        let op = semantic
            .items
            .iter()
            .find_map(|item| match item {
                SemanticItem::Op(op) => Some(op),
                _ => None,
            })
            .expect("op");
        assert_eq!(op.inputs, vec!["x", "x"]);
    }

    #[test]
    fn reports_missing_semicolon() {
        let source = "const B = 1";
        let error = parse_source(source).expect_err("must fail");
        assert_eq!(error.code, "P0101");
    }

    #[test]
    fn parses_action_summary_variants_and_both_annotation_orders() {
        let source = summary_source();
        let file = parse_source(source).expect("summary forms should parse");
        let execution = file
            .decls
            .iter()
            .find_map(|decl| match decl {
                TopLevelDecl::Execution(execution) => Some(execution),
                _ => None,
            })
            .expect("execution");

        let fusion = &execution.actions[0];
        assert_eq!(fusion.provenance, vec!["f"]);
        let fusion_summary = fusion.summary.as_ref().expect("exact summary");
        assert_eq!(
            &source[fusion_summary.span.start..fusion_summary.span.end],
            "summary exact [f, g, f];"
        );
        let ActionSummaryKind::Exact { ops } = &fusion_summary.kind else {
            panic!("expected exact summary");
        };
        assert_eq!(
            ops.iter().map(|op| op.name.as_str()).collect::<Vec<_>>(),
            vec!["f", "g", "f"]
        );
        assert_eq!(&source[ops[1].span.start..ops[1].span.end], "g");

        let synchronization = &execution.actions[1];
        assert!(synchronization.provenance.is_empty());
        assert!(matches!(
            synchronization
                .summary
                .as_ref()
                .map(|summary| &summary.kind),
            Some(ActionSummaryKind::Stutter)
        ));

        let tile_summary = execution.actions[2]
            .summary
            .as_ref()
            .expect("registered summary");
        let ActionSummaryKind::ByRule { rule, ops, attrs } = &tile_summary.kind else {
            panic!("expected registered summary");
        };
        assert_eq!(rule.name, "tile_add_partial");
        assert_eq!(&source[rule.span.start..rule.span.end], "tile_add_partial");
        assert_eq!(ops[0].name, "summary");
        assert_eq!(
            attrs
                .iter()
                .map(|attr| attr.name.as_str())
                .collect::<Vec<_>>(),
            vec!["index", "count"]
        );

        assert!(execution.actions[3].summary.is_none());
    }

    #[test]
    fn rejects_empty_summary_operator_list() {
        let source = summary_source().replacen("[f, g, f]", "[]", 1);
        let error = parse_source(&source).expect_err("empty exact summary must fail");
        assert_eq!(error.code, "P0101");
        assert!(error.message.contains("semantic operator occurrence"));
    }

    #[test]
    fn parses_source_level_dataflow_geometry() {
        let source = r"
            dataflow tiles for E {
                access A read x
                    domain [i=4, j=8]
                    map [i, j + 1]
                    subset reindex_image
                    guard in_bounds
                    identity tiled_x;
            }
        ";
        let file = parse_source(source).expect("dataflow declaration parses");
        let TopLevelDecl::Dataflow(dataflow) = &file.decls[0] else {
            panic!("expected dataflow declaration");
        };
        assert_eq!(dataflow.name, "tiles");
        assert_eq!(dataflow.execution, "E");
        assert_eq!(dataflow.accesses[0].domain.len(), 2);
        assert_eq!(dataflow.accesses[0].map.len(), 2);
        assert_eq!(dataflow.accesses[0].identity.name, "tiled_x");
    }
}
