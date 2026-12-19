#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc, clippy::too_many_lines)]

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use ritl_diagnostics::{Diagnostic, Span};
use ritl_hash::{sha256, CanonicalBytes, Digest};
use ritl_hir::{
    ParameterSetHir, ParameterSetId, ResolvedProgram, SemanticModuleId, SemanticValueId,
    TensorSignature,
};
use ritl_semantics::{SemanticGraph, SemanticProgram};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedParameterBinding {
    pub semantic_value: SemanticValueId,
    pub locator: PathBuf,
    pub encoding: String,
    pub digest: Digest,
    pub byte_len: u64,
    /// Canonical raw tensor bytes. Together with the semantic signature and
    /// `raw_le` decoding rule, these bytes instantiate the concrete parameter value.
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedParameterSet {
    pub id: ParameterSetId,
    pub target: SemanticModuleId,
    pub bindings: Vec<VerifiedParameterBinding>,
    pub manifest_hash: Digest,
}

impl VerifiedParameterSet {
    #[must_use]
    pub fn binding(&self, value: SemanticValueId) -> Option<&VerifiedParameterBinding> {
        self.bindings
            .iter()
            .find(|binding| binding.semantic_value == value)
    }
}

pub fn verify_parameter_set(
    hir: &ResolvedProgram,
    semantics: &SemanticProgram,
    set_id: ParameterSetId,
    base_dir: &Path,
) -> Result<VerifiedParameterSet, Diagnostic> {
    let set = hir
        .parameter_sets
        .iter()
        .find(|set| set.id == set_id)
        .ok_or_else(|| Diagnostic::new("A0101", "parameter set HIR is missing", Span::default()))?;
    let target = semantics.graph(set.target).ok_or_else(|| {
        Diagnostic::new(
            "A0102",
            "parameter-set semantic target is missing",
            set.span,
        )
    })?;
    verify_set_against_target(set, target, base_dir)
}

pub fn verify_set_against_target(
    set: &ParameterSetHir,
    target: &SemanticGraph,
    base_dir: &Path,
) -> Result<VerifiedParameterSet, Diagnostic> {
    if set.target != target.id {
        return Err(Diagnostic::new(
            "A0103",
            "parameter set and semantic graph refer to different targets",
            set.span,
        ));
    }

    let mut seen = HashSet::new();
    let mut bindings = Vec::with_capacity(set.bindings.len());
    for binding in &set.bindings {
        let semantic = target
            .values
            .iter()
            .find(|value| value.id == binding.semantic_value)
            .ok_or_else(|| {
                Diagnostic::new(
                    "A0104",
                    "parameter binding refers to an unknown semantic value",
                    binding.span,
                )
            })?;
        if !target.parameters.contains(&semantic.id) {
            return Err(Diagnostic::new(
                "A0105",
                format!("semantic value `{}` is not a parameter", semantic.name),
                binding.span,
            ));
        }
        if !seen.insert(semantic.id) {
            return Err(Diagnostic::new(
                "A0106",
                format!(
                    "semantic parameter `{}` is verified more than once",
                    semantic.name
                ),
                binding.span,
            ));
        }
        if binding.encoding != "raw_le" {
            return Err(Diagnostic::new(
                "A0107",
                format!("unsupported parameter encoding `{}`", binding.encoding),
                binding.span,
            ));
        }

        let expected_digest = Digest::from_hex(&binding.sha256).map_err(|error| {
            Diagnostic::new(
                "A0108",
                format!("invalid parameter sha256: {error}"),
                binding.span,
            )
        })?;
        let path = resolve_locator(base_dir, &binding.locator);
        let bytes = fs::read(&path).map_err(|error| {
            Diagnostic::new(
                "A0109",
                format!(
                    "failed to read parameter artifact `{}`: {error}",
                    path.display()
                ),
                binding.span,
            )
        })?;

        let expected_len = expected_raw_len(&semantic.signature, binding.span)?;
        let found_len = u64::try_from(bytes.len()).map_err(|_| {
            Diagnostic::new(
                "A0110",
                "parameter artifact length does not fit u64",
                binding.span,
            )
        })?;
        if found_len != expected_len {
            return Err(Diagnostic::new(
                "A0111",
                format!(
                    "parameter artifact `{}` has {found_len} bytes, expected {expected_len} for `{}`",
                    path.display(), semantic.name
                ),
                binding.span,
            ));
        }

        let actual_digest = sha256(&bytes);
        if actual_digest != expected_digest {
            return Err(Diagnostic::new(
                "A0112",
                format!(
                    "parameter artifact `{}` sha256 mismatch: expected {}, found {}",
                    path.display(),
                    expected_digest,
                    actual_digest
                ),
                binding.span,
            ));
        }

        bindings.push(VerifiedParameterBinding {
            semantic_value: semantic.id,
            locator: path,
            encoding: binding.encoding.clone(),
            digest: actual_digest,
            byte_len: found_len,
            payload: bytes,
        });
    }

    for parameter in &target.parameters {
        if !seen.contains(parameter) {
            return Err(Diagnostic::new(
                "A0113",
                format!(
                    "parameter set `{}` does not verify semantic parameter {parameter:?}",
                    set.name
                ),
                set.span,
            ));
        }
    }

    bindings.sort_by_key(|binding| binding.semantic_value);
    let manifest_hash = hash_verified_manifest(set.target, target, &bindings);
    Ok(VerifiedParameterSet {
        id: set.id,
        target: set.target,
        bindings,
        manifest_hash,
    })
}

#[must_use]
pub fn empty_parameter_manifest(target: SemanticModuleId) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.parameter-manifest.v1");
    canonical.field_u64("target", u64::from(target.0));
    canonical.field_u64("binding_count", 0);
    canonical.finish()
}

fn hash_verified_manifest(
    target_id: SemanticModuleId,
    target: &SemanticGraph,
    bindings: &[VerifiedParameterBinding],
) -> Digest {
    let mut canonical = CanonicalBytes::new("ritl.parameter-manifest.v1");
    canonical.field_u64("target", u64::from(target_id.0));
    canonical.field_u64("binding_count", bindings.len() as u64);
    for binding in bindings {
        canonical.field_u64("semantic_value", u64::from(binding.semantic_value.0));
        if let Some(value) = target
            .values
            .iter()
            .find(|value| value.id == binding.semantic_value)
        {
            canonical.field_str("element", &value.signature.element);
            canonical.field_u64("rank", value.signature.shape.len() as u64);
            for dim in &value.signature.shape {
                canonical.field_u64("dim", *dim);
            }
        }
        canonical.field_str("encoding", &binding.encoding);
        canonical.field_u64("byte_len", binding.byte_len);
        canonical.field_digest("payload_sha256", binding.digest);
    }
    canonical.finish()
}

fn resolve_locator(base_dir: &Path, locator: &str) -> PathBuf {
    let path = Path::new(locator);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    }
}

fn expected_raw_len(signature: &TensorSignature, span: Span) -> Result<u64, Diagnostic> {
    let width = element_width(&signature.element).ok_or_else(|| {
        Diagnostic::new(
            "A0114",
            format!(
                "`raw_le` has no registered width for element type `{}`",
                signature.element
            ),
            span,
        )
    })?;
    let count = signature.shape.iter().try_fold(1u64, |acc, dim| {
        acc.checked_mul(*dim)
            .ok_or_else(|| Diagnostic::new("A0115", "tensor element count overflows u64", span))
    })?;
    count
        .checked_mul(width)
        .ok_or_else(|| Diagnostic::new("A0116", "parameter byte length overflows u64", span))
}

fn element_width(element: &str) -> Option<u64> {
    match element {
        "i8" | "u8" => Some(1),
        "f16" | "fp16" | "bf16" | "i16" | "u16" => Some(2),
        "f32" | "fp32" | "i32" | "u32" => Some(4),
        "f64" | "fp64" | "i64" | "u64" => Some(8),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_projected_residual_zero_weight_artifacts() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let ast = ritl_syntax::parse_source(source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let semantics = ritl_semantics::lower(&hir).expect("Semantic IR builds");
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let verified = verify_parameter_set(&hir, &semantics, hir.parameter_sets[0].id, &base)
            .expect("parameter artifacts verify");
        assert_eq!(verified.bindings.len(), 3);
        assert_ne!(verified.manifest_hash, Digest::ZERO);
    }
    #[test]
    fn rejects_parameter_digest_mismatch() {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl").replacen(
            "250480ecefa3655c774b6a4e5d4eb16675ee4f181c2285c25020fac6e3aaf3b5",
            "0000000000000000000000000000000000000000000000000000000000000000",
            1,
        );
        let ast = ritl_syntax::parse_source(&source).expect("source parses");
        let hir = ritl_hir::lower(&ast).expect("HIR resolves");
        let semantics = ritl_semantics::lower(&hir).expect("Semantic IR builds");
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let error = verify_parameter_set(&hir, &semantics, hir.parameter_sets[0].id, &base)
            .expect_err("digest mismatch rejected");
        assert_eq!(error.code, "A0112");
    }
}
