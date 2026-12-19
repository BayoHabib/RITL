use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ritl_bounds::Rational;
use ritl_hash::{CanonicalBytes, Digest};

use crate::{FiniteBinarySystem, FloatingModelError, NearestTieRule, SignedRational};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccumulationError {
    EmptyReduction,
    InvalidTreeNode(usize),
    SharedOrCyclicTreeNode(usize),
    UnreachableTreeNode,
    DuplicateLeaf(usize),
    NonContiguousLeaves,
    InputLength {
        expected: usize,
        found: usize,
    },
    GammaDomain {
        depth: u128,
        unit_roundoff: Rational,
    },
    LocalRadiusNotSmall(usize),
    ZeroReferenceResult,
    MissingProof(&'static str),
    ArithmeticOverflow,
    Floating(FloatingModelError),
}

impl fmt::Display for AccumulationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyReduction => f.write_str("a reduction tree needs at least one leaf"),
            Self::InvalidTreeNode(node) => write!(f, "reduction tree node {node} is invalid"),
            Self::SharedOrCyclicTreeNode(node) => write!(
                f,
                "reduction tree node {node} is shared or belongs to a cycle"
            ),
            Self::UnreachableTreeNode => {
                f.write_str("reduction tree contains an unreachable arena node")
            }
            Self::DuplicateLeaf(leaf) => write!(f, "reduction leaf {leaf} occurs more than once"),
            Self::NonContiguousLeaves => {
                f.write_str("reduction leaves must be exactly 0..n in input order")
            }
            Self::InputLength { expected, found } => {
                write!(f, "reduction expects {expected} inputs, found {found}")
            }
            Self::GammaDomain {
                depth,
                unit_roundoff,
            } => write!(
                f,
                "gamma_{depth}({unit_roundoff}) is unavailable because depth*u >= 1"
            ),
            Self::LocalRadiusNotSmall(index) => {
                write!(
                    f,
                    "local perturbation radius {index} is not smaller than one"
                )
            }
            Self::ZeroReferenceResult => {
                f.write_str("a relative condition number needs a nonzero reference result")
            }
            Self::MissingProof(name) => write!(f, "missing Chapter 7 proof: {name}"),
            Self::ArithmeticOverflow => f.write_str("exact accumulation arithmetic overflow"),
            Self::Floating(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for AccumulationError {}

impl From<FloatingModelError> for AccumulationError {
    fn from(value: FloatingModelError) -> Self {
        Self::Floating(value)
    }
}

/// Definition 7.17. Failure of `k*u < 1` is an unavailable certificate, not
/// a prediction about the computation.
pub fn accumulated_perturbation_coefficient(
    depth: u128,
    unit_roundoff: Rational,
) -> Result<Rational, AccumulationError> {
    if depth == 0 {
        return Ok(Rational::ZERO);
    }
    let product = unit_roundoff
        .checked_mul(Rational::from_integer(depth))
        .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    if product >= Rational::from_integer(1) {
        return Err(AccumulationError::GammaDomain {
            depth,
            unit_roundoff,
        });
    }
    product
        .checked_div(checked_sub(Rational::from_integer(1), product)?)
        .map_err(|_| AccumulationError::ArithmeticOverflow)
}

/// Heterogeneous part of Lemma 7.18: `product(1+b_j)-1`.
pub fn heterogeneous_perturbation_bound(
    local_radii: &[Rational],
) -> Result<Rational, AccumulationError> {
    let one = Rational::from_integer(1);
    let mut product = one;
    for (index, radius) in local_radii.iter().enumerate() {
        if *radius >= one {
            return Err(AccumulationError::LocalRadiusNotSmall(index));
        }
        product = product
            .checked_mul(
                one.checked_add(*radius)
                    .map_err(|_| AccumulationError::ArithmeticOverflow)?,
            )
            .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    }
    checked_sub(product, one)
}

/// One arena node of the tree itself, which is a numerical object in `Eval`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReductionNode {
    Leaf(usize),
    Add { left: usize, right: usize },
}

/// An arena representation avoids making host call-stack depth part of the
/// set of certifiable reduction trees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReductionTree {
    nodes: Vec<ReductionNode>,
    root: usize,
}

impl ReductionTree {
    pub fn sequential(leaf_count: usize) -> Result<Self, AccumulationError> {
        if leaf_count == 0 {
            return Err(AccumulationError::EmptyReduction);
        }
        let mut nodes = vec![ReductionNode::Leaf(0)];
        let mut root = 0_usize;
        for leaf in 1..leaf_count {
            let right = nodes.len();
            nodes.push(ReductionNode::Leaf(leaf));
            let add = nodes.len();
            nodes.push(ReductionNode::Add { left: root, right });
            root = add;
        }
        Ok(Self { nodes, root })
    }

    pub fn balanced(leaf_count: usize) -> Result<Self, AccumulationError> {
        if leaf_count == 0 {
            return Err(AccumulationError::EmptyReduction);
        }
        let mut nodes = Vec::with_capacity(leaf_count.saturating_mul(2).saturating_sub(1));
        let root = build_balanced(0, leaf_count, &mut nodes);
        Ok(Self { nodes, root })
    }

    pub fn from_nodes(nodes: Vec<ReductionNode>, root: usize) -> Result<Self, AccumulationError> {
        let tree = Self { nodes, root };
        audit_reduction_tree(&tree)?;
        Ok(tree)
    }

    #[must_use]
    pub fn nodes(&self) -> &[ReductionNode] {
        &self.nodes
    }

    #[must_use]
    pub const fn root(&self) -> usize {
        self.root
    }
}

fn build_balanced(start: usize, end: usize, nodes: &mut Vec<ReductionNode>) -> usize {
    if end - start == 1 {
        let node = nodes.len();
        nodes.push(ReductionNode::Leaf(start));
        return node;
    }
    let middle = start + (end - start) / 2;
    let left = build_balanced(start, middle, nodes);
    let right = build_balanced(middle, end, nodes);
    let node = nodes.len();
    nodes.push(ReductionNode::Add { left, right });
    node
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReductionTreeAudit {
    pub tree_fingerprint: Digest,
    pub leaf_depths: Vec<u128>,
    pub rounded_height: u128,
    pub internal_additions: usize,
}

pub fn audit_reduction_tree(tree: &ReductionTree) -> Result<ReductionTreeAudit, AccumulationError> {
    let mut depths = BTreeMap::new();
    let mut internal_additions = 0_usize;
    if tree.nodes.is_empty() || tree.root >= tree.nodes.len() {
        return Err(AccumulationError::InvalidTreeNode(tree.root));
    }
    let mut visited = BTreeSet::new();
    let mut pending = vec![(tree.root, 0_u128)];
    while let Some((node_index, depth)) = pending.pop() {
        if !visited.insert(node_index) {
            return Err(AccumulationError::SharedOrCyclicTreeNode(node_index));
        }
        let node = tree
            .nodes
            .get(node_index)
            .ok_or(AccumulationError::InvalidTreeNode(node_index))?;
        match node {
            ReductionNode::Leaf(leaf) => {
                if depths.insert(*leaf, depth).is_some() {
                    return Err(AccumulationError::DuplicateLeaf(*leaf));
                }
            }
            ReductionNode::Add { left, right } => {
                internal_additions = internal_additions
                    .checked_add(1)
                    .ok_or(AccumulationError::ArithmeticOverflow)?;
                let next = depth
                    .checked_add(1)
                    .ok_or(AccumulationError::ArithmeticOverflow)?;
                pending.push((*right, next));
                pending.push((*left, next));
            }
        }
    }
    if visited.len() != tree.nodes.len() {
        return Err(AccumulationError::UnreachableTreeNode);
    }
    if depths.is_empty() {
        return Err(AccumulationError::EmptyReduction);
    }
    let expected = (0..depths.len()).collect::<BTreeSet<_>>();
    if depths.keys().copied().collect::<BTreeSet<_>>() != expected {
        return Err(AccumulationError::NonContiguousLeaves);
    }
    let leaf_depths = depths.into_values().collect::<Vec<_>>();
    let rounded_height = leaf_depths.iter().copied().max().unwrap_or(0);
    Ok(ReductionTreeAudit {
        tree_fingerprint: reduction_tree_fingerprint(tree),
        leaf_depths,
        rounded_height,
        internal_additions,
    })
}

fn reduction_tree_fingerprint(tree: &ReductionTree) -> Digest {
    let mut bytes = CanonicalBytes::new("ritl.reduction-tree.r2.6.v1");
    let mut pending = vec![tree.root];
    let mut index = 0_usize;
    while let Some(node_index) = pending.pop() {
        let node = &tree.nodes[node_index];
        match node {
            ReductionNode::Leaf(leaf) => {
                bytes.field_str(&format!("node_{index}_kind"), "leaf");
                bytes.field_bytes(&format!("node_{index}_leaf"), &leaf.to_be_bytes());
            }
            ReductionNode::Add { left, right } => {
                bytes.field_str(&format!("node_{index}_kind"), "add");
                pending.push(*right);
                pending.push(*left);
            }
        }
        index += 1;
    }
    bytes.finish()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReductionDomainEvidence {
    pub internal_results_normal_or_zero: Digest,
    pub exact_zero_rounding: Digest,
    pub reference_sum_identity: Option<Digest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReductionErrorCertificate {
    pub tree: ReductionTreeAudit,
    pub unit_roundoff: Rational,
    pub gamma_height: Rational,
    pub sum_absolute_inputs: Rational,
    pub absolute_error_upper_bound: Rational,
    pub condition_number: Option<Rational>,
    pub relative_error_upper_bound: Option<Rational>,
    pub evidence: ReductionDomainEvidence,
}

/// Theorem 7.19 with optional Equation 7.44 relative form.
pub fn certify_reduction_error(
    tree: &ReductionTree,
    unit_roundoff: Rational,
    absolute_inputs: &[Rational],
    absolute_reference_sum: Option<Rational>,
    evidence: ReductionDomainEvidence,
) -> Result<ReductionErrorCertificate, AccumulationError> {
    require_proof(
        evidence.internal_results_normal_or_zero,
        "normal-or-zero internal reduction results",
    )?;
    require_proof(evidence.exact_zero_rounding, "exact zero rounding")?;
    let tree = audit_reduction_tree(tree)?;
    if absolute_inputs.len() != tree.leaf_depths.len() {
        return Err(AccumulationError::InputLength {
            expected: tree.leaf_depths.len(),
            found: absolute_inputs.len(),
        });
    }
    let gamma_height = accumulated_perturbation_coefficient(tree.rounded_height, unit_roundoff)?;
    let sum_absolute_inputs = checked_sum(absolute_inputs)?;
    let absolute_error_upper_bound = gamma_height
        .checked_mul(sum_absolute_inputs)
        .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    let (condition_number, relative_error_upper_bound) =
        if let Some(reference_sum) = absolute_reference_sum {
            require_proof(
                evidence.reference_sum_identity.unwrap_or(Digest::ZERO),
                "reference sum identity",
            )?;
            if reference_sum.is_zero() {
                return Err(AccumulationError::ZeroReferenceResult);
            }
            let condition = sum_absolute_inputs
                .checked_div(reference_sum)
                .map_err(|_| AccumulationError::ArithmeticOverflow)?;
            let relative = gamma_height
                .checked_mul(condition)
                .map_err(|_| AccumulationError::ArithmeticOverflow)?;
            (Some(condition), Some(relative))
        } else {
            (None, None)
        };
    Ok(ReductionErrorCertificate {
        tree,
        unit_roundoff,
        gamma_height,
        sum_absolute_inputs,
        absolute_error_upper_bound,
        condition_number,
        relative_error_upper_bound,
        evidence,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FmaDomainEvidence {
    pub separate_product_normal_or_zero: Digest,
    pub separate_sum_normal_or_zero: Digest,
    pub fused_combined_normal_or_zero: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeparateFmaBounds {
    pub unit_roundoff: Rational,
    pub separate_absolute_error_upper_bound: Rational,
    pub fused_absolute_error_upper_bound: Rational,
    pub evidence: FmaDomainEvidence,
}

/// Proposition 7.21. The separate realization carries two range obligations;
/// the fused realization carries the exact combined-result obligation.
pub fn separate_fma_local_bounds(
    unit_roundoff: Rational,
    absolute_product: Rational,
    absolute_combined_result: Rational,
    evidence: FmaDomainEvidence,
) -> Result<SeparateFmaBounds, AccumulationError> {
    require_proof(
        evidence.separate_product_normal_or_zero,
        "separate intermediate product normal or zero",
    )?;
    require_proof(
        evidence.separate_sum_normal_or_zero,
        "separate final sum normal or zero",
    )?;
    require_proof(
        evidence.fused_combined_normal_or_zero,
        "fused combined result normal or zero",
    )?;
    let one_plus_u = Rational::from_integer(1)
        .checked_add(unit_roundoff)
        .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    let first = unit_roundoff
        .checked_mul(absolute_combined_result)
        .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    let second = unit_roundoff
        .checked_mul(one_plus_u)
        .and_then(|value| value.checked_mul(absolute_product))
        .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    let separate = first
        .checked_add(second)
        .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    Ok(SeparateFmaBounds {
        unit_roundoff,
        separate_absolute_error_upper_bound: separate,
        fused_absolute_error_upper_bound: first,
        evidence,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeparateFmaEvaluation {
    pub exact_product: SignedRational,
    pub rounded_product: SignedRational,
    pub exact_combined_result: SignedRational,
    pub separate_result: SignedRational,
    pub fused_result: SignedRational,
}

pub fn evaluate_separate_and_fused(
    system: FiniteBinarySystem,
    a: SignedRational,
    b: SignedRational,
    c: SignedRational,
    tie_rule: NearestTieRule,
    maximum_values: u128,
) -> Result<SeparateFmaEvaluation, AccumulationError> {
    let exact_product = a.checked_mul(b)?;
    let rounded_product = system.round_to_nearest(exact_product, tie_rule, maximum_values)?;
    let separate_exact_sum = rounded_product.checked_add(c)?;
    let separate_result = system.round_to_nearest(separate_exact_sum, tie_rule, maximum_values)?;
    let exact_combined_result = exact_product.checked_add(c)?;
    let fused_result = system.round_to_nearest(exact_combined_result, tie_rule, maximum_values)?;
    Ok(SeparateFmaEvaluation {
        exact_product,
        rounded_product,
        exact_combined_result,
        separate_result,
        fused_result,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MixedPrecisionDomainEvidence {
    pub input_conversions_normal_or_zero: Digest,
    pub product_results_normal_or_zero: Digest,
    pub product_to_accumulator_exact: Digest,
    pub accumulator_results_normal_or_zero: Digest,
    pub output_conversion_normal_or_zero: Digest,
    pub absolute_product_sum_identity: Digest,
    pub reference_result_identity: Option<Digest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixedPrecisionDotProductCertificate {
    pub input_unit_roundoff: Rational,
    pub weight_unit_roundoff: Rational,
    pub product_unit_roundoff: Rational,
    pub accumulator_unit_roundoff: Rational,
    pub output_unit_roundoff: Rational,
    pub tree: ReductionTreeAudit,
    pub gamma_accumulator: Rational,
    pub epsilon_mix: Rational,
    pub sum_absolute_products: Rational,
    pub absolute_error_upper_bound: Rational,
    pub condition_number: Option<Rational>,
    pub relative_error_upper_bound: Option<Rational>,
    pub evidence: MixedPrecisionDomainEvidence,
}

/// Theorem 7.22 for the explicit product-then-tree realization. An FMA graph
/// must use a different derivation.
#[allow(clippy::too_many_arguments)]
pub fn certify_mixed_precision_dot_product(
    input_unit_roundoff: Rational,
    weight_unit_roundoff: Rational,
    product_unit_roundoff: Rational,
    accumulator_unit_roundoff: Rational,
    output_unit_roundoff: Rational,
    tree: &ReductionTree,
    sum_absolute_products: Rational,
    absolute_reference_result: Option<Rational>,
    evidence: MixedPrecisionDomainEvidence,
) -> Result<MixedPrecisionDotProductCertificate, AccumulationError> {
    for (artifact, name) in [
        (
            evidence.input_conversions_normal_or_zero,
            "input conversions normal or zero",
        ),
        (
            evidence.product_results_normal_or_zero,
            "product results normal or zero",
        ),
        (
            evidence.product_to_accumulator_exact,
            "exact product-to-accumulator embedding",
        ),
        (
            evidence.accumulator_results_normal_or_zero,
            "accumulator results normal or zero",
        ),
        (
            evidence.output_conversion_normal_or_zero,
            "output conversion normal or zero",
        ),
        (
            evidence.absolute_product_sum_identity,
            "sum of absolute products identity",
        ),
    ] {
        require_proof(artifact, name)?;
    }
    let tree = audit_reduction_tree(tree)?;
    let gamma_accumulator =
        accumulated_perturbation_coefficient(tree.rounded_height, accumulator_unit_roundoff)?;
    let epsilon_mix = heterogeneous_perturbation_bound(&[
        input_unit_roundoff,
        weight_unit_roundoff,
        product_unit_roundoff,
        gamma_accumulator,
        output_unit_roundoff,
    ])?;
    let absolute_error_upper_bound = epsilon_mix
        .checked_mul(sum_absolute_products)
        .map_err(|_| AccumulationError::ArithmeticOverflow)?;
    let (condition_number, relative_error_upper_bound) =
        if let Some(reference) = absolute_reference_result {
            require_proof(
                evidence.reference_result_identity.unwrap_or(Digest::ZERO),
                "dot-product reference result identity",
            )?;
            if reference.is_zero() {
                return Err(AccumulationError::ZeroReferenceResult);
            }
            let condition = sum_absolute_products
                .checked_div(reference)
                .map_err(|_| AccumulationError::ArithmeticOverflow)?;
            let relative = epsilon_mix
                .checked_mul(condition)
                .map_err(|_| AccumulationError::ArithmeticOverflow)?;
            (Some(condition), Some(relative))
        } else {
            (None, None)
        };
    Ok(MixedPrecisionDotProductCertificate {
        input_unit_roundoff,
        weight_unit_roundoff,
        product_unit_roundoff,
        accumulator_unit_roundoff,
        output_unit_roundoff,
        tree,
        gamma_accumulator,
        epsilon_mix,
        sum_absolute_products,
        absolute_error_upper_bound,
        condition_number,
        relative_error_upper_bound,
        evidence,
    })
}

fn require_proof(artifact: Digest, name: &'static str) -> Result<(), AccumulationError> {
    if artifact == Digest::ZERO {
        Err(AccumulationError::MissingProof(name))
    } else {
        Ok(())
    }
}

fn checked_sum(values: &[Rational]) -> Result<Rational, AccumulationError> {
    values.iter().try_fold(Rational::ZERO, |sum, value| {
        sum.checked_add(*value)
            .map_err(|_| AccumulationError::ArithmeticOverflow)
    })
}

fn checked_sub(left: Rational, right: Rational) -> Result<Rational, AccumulationError> {
    if right > left {
        return Err(AccumulationError::ArithmeticOverflow);
    }
    let common = gcd(left.denominator(), right.denominator());
    let left_factor = right.denominator() / common;
    let right_factor = left.denominator() / common;
    let left_scaled = left
        .numerator()
        .checked_mul(left_factor)
        .ok_or(AccumulationError::ArithmeticOverflow)?;
    let right_scaled = right
        .numerator()
        .checked_mul(right_factor)
        .ok_or(AccumulationError::ArithmeticOverflow)?;
    let numerator = left_scaled
        .checked_sub(right_scaled)
        .ok_or(AccumulationError::ArithmeticOverflow)?;
    let denominator = left
        .denominator()
        .checked_mul(left_factor)
        .ok_or(AccumulationError::ArithmeticOverflow)?;
    Rational::new(numerator, denominator).map_err(|_| AccumulationError::ArithmeticOverflow)
}

const fn gcd(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn ratio(numerator: u128, denominator: u128) -> Rational {
        Rational::new(numerator, denominator).unwrap()
    }

    fn h(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    fn reduction_evidence() -> ReductionDomainEvidence {
        ReductionDomainEvidence {
            internal_results_normal_or_zero: h("normal-or-zero"),
            exact_zero_rounding: h("exact-zero"),
            reference_sum_identity: Some(h("reference-sum")),
        }
    }

    fn fma_evidence() -> FmaDomainEvidence {
        FmaDomainEvidence {
            separate_product_normal_or_zero: h("separate-product"),
            separate_sum_normal_or_zero: h("separate-sum"),
            fused_combined_normal_or_zero: h("fused-combined"),
        }
    }

    fn mixed_evidence() -> MixedPrecisionDomainEvidence {
        MixedPrecisionDomainEvidence {
            input_conversions_normal_or_zero: h("inputs"),
            product_results_normal_or_zero: h("products"),
            product_to_accumulator_exact: h("product-embedding"),
            accumulator_results_normal_or_zero: h("accumulator"),
            output_conversion_normal_or_zero: h("output"),
            absolute_product_sum_identity: h("absolute-products"),
            reference_result_identity: Some(h("reference-result")),
        }
    }

    #[test]
    fn gamma_matches_example_seven_twenty() {
        let u = ratio(1, 2048);
        assert_eq!(
            accumulated_perturbation_coefficient(1023, u).unwrap(),
            ratio(1023, 1025)
        );
        assert_eq!(
            accumulated_perturbation_coefficient(10, u).unwrap(),
            ratio(10, 2038)
        );
        assert!(matches!(
            accumulated_perturbation_coefficient(2048, u),
            Err(AccumulationError::GammaDomain { .. })
        ));
    }

    #[test]
    fn sequential_and_balanced_trees_have_different_height() {
        let sequential = audit_reduction_tree(&ReductionTree::sequential(1024).unwrap()).unwrap();
        let balanced = audit_reduction_tree(&ReductionTree::balanced(1024).unwrap()).unwrap();
        assert_eq!(sequential.internal_additions, 1023);
        assert_eq!(balanced.internal_additions, 1023);
        assert_eq!(sequential.rounded_height, 1023);
        assert_eq!(balanced.rounded_height, 10);
        assert_ne!(sequential.tree_fingerprint, balanced.tree_fingerprint);
    }

    #[test]
    fn theorem_seven_nineteen_preserves_conditioning() {
        let tree = ReductionTree::balanced(4).unwrap();
        let certificate = certify_reduction_error(
            &tree,
            ratio(1, 16),
            &[ratio(1, 1), ratio(2, 1), ratio(3, 1), ratio(4, 1)],
            Some(ratio(2, 1)),
            reduction_evidence(),
        )
        .unwrap();
        assert_eq!(certificate.tree.rounded_height, 2);
        assert_eq!(certificate.gamma_height, ratio(1, 7));
        assert_eq!(certificate.sum_absolute_inputs, ratio(10, 1));
        assert_eq!(certificate.absolute_error_upper_bound, ratio(10, 7));
        assert_eq!(certificate.condition_number, Some(ratio(5, 1)));
        assert_eq!(certificate.relative_error_upper_bound, Some(ratio(5, 7)));
    }

    #[test]
    fn reduction_domain_proof_is_mandatory() {
        let error = certify_reduction_error(
            &ReductionTree::balanced(2).unwrap(),
            ratio(1, 16),
            &[ratio(1, 1), ratio(1, 1)],
            None,
            ReductionDomainEvidence {
                internal_results_normal_or_zero: Digest::ZERO,
                exact_zero_rounding: h("zero"),
                reference_sum_identity: None,
            },
        )
        .unwrap_err();
        assert!(matches!(error, AccumulationError::MissingProof(_)));
    }

    #[test]
    fn toy_reduction_order_changes_realized_value() {
        let system = FiniteBinarySystem::new(3, -2, 2).unwrap();
        let one = SignedRational::from_integer(1);
        let eighth = SignedRational::positive(ratio(1, 8));
        let minus_one = SignedRational::from_integer(-1);
        let left_first = system
            .round_to_nearest(
                one.checked_add(eighth).unwrap(),
                NearestTieRule::ToEven,
                1_000,
            )
            .unwrap();
        let left_result = system
            .round_to_nearest(
                left_first.checked_add(minus_one).unwrap(),
                NearestTieRule::ToEven,
                1_000,
            )
            .unwrap();
        let cancel_first = system
            .round_to_nearest(
                one.checked_add(minus_one).unwrap(),
                NearestTieRule::ToEven,
                1_000,
            )
            .unwrap();
        let cancel_result = system
            .round_to_nearest(
                cancel_first.checked_add(eighth).unwrap(),
                NearestTieRule::ToEven,
                1_000,
            )
            .unwrap();
        assert_eq!(left_result, SignedRational::ZERO);
        assert_eq!(cancel_result, eighth);
    }

    #[test]
    fn proposition_seven_twenty_one_bounds_keep_fma_distinct() {
        let bounds =
            separate_fma_local_bounds(ratio(1, 8), ratio(9, 4), ratio(1, 4), fma_evidence())
                .unwrap();
        assert_eq!(bounds.fused_absolute_error_upper_bound, ratio(1, 32));
        assert!(
            bounds.separate_absolute_error_upper_bound > bounds.fused_absolute_error_upper_bound
        );

        let evaluation = evaluate_separate_and_fused(
            FiniteBinarySystem::new(3, -2, 2).unwrap(),
            SignedRational::positive(ratio(3, 2)),
            SignedRational::positive(ratio(3, 2)),
            SignedRational::from_integer(-2),
            NearestTieRule::ToEven,
            1_000,
        )
        .unwrap();
        assert_eq!(
            evaluation.exact_product,
            SignedRational::positive(ratio(9, 4))
        );
        assert_eq!(evaluation.rounded_product, SignedRational::from_integer(2));
        assert_eq!(evaluation.separate_result, SignedRational::ZERO);
        assert_eq!(
            evaluation.fused_result,
            SignedRational::positive(ratio(1, 4))
        );
    }

    #[test]
    fn mixed_precision_matches_example_seven_twenty_three() {
        let tree = ReductionTree::balanced(1024).unwrap();
        let certificate = certify_mixed_precision_dot_product(
            ratio(1, 2048),
            ratio(1, 2048),
            ratio(1, 16_777_216),
            ratio(1, 16_777_216),
            ratio(1, 16_777_216),
            &tree,
            Rational::from_integer(50),
            Some(ratio(5, 2)),
            mixed_evidence(),
        )
        .unwrap();
        assert_eq!(certificate.tree.rounded_height, 10);
        assert_eq!(certificate.gamma_accumulator, ratio(5, 8_388_603));
        assert!(certificate.epsilon_mix > ratio(977, 1_000_000));
        assert!(certificate.epsilon_mix < ratio(978, 1_000_000));
        assert_eq!(
            certificate.condition_number,
            Some(Rational::from_integer(20))
        );
        assert!(certificate.absolute_error_upper_bound > ratio(48, 1_000));
        assert!(certificate.absolute_error_upper_bound < ratio(49, 1_000));
        assert!(certificate.relative_error_upper_bound.unwrap() > ratio(19, 1_000));
        assert!(certificate.relative_error_upper_bound.unwrap() < ratio(20, 1_000));
    }

    #[test]
    fn heterogeneous_bound_never_assumes_independence() {
        let bound =
            heterogeneous_perturbation_bound(&[ratio(1, 10), ratio(1, 20), ratio(1, 40)]).unwrap();
        assert_eq!(bound, ratio(1_471, 8_000));
    }
}
