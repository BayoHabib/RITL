use std::cmp::Ordering;
use std::fmt;

use ritl_bounds::Rational;
use ritl_hash::Digest;

use crate::SignedRational;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegerTieRule {
    TowardZero,
    AwayFromZero,
    ToEven,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnusedCodePatterns {
    pub count: u128,
    pub declaration: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuantizationError {
    InvalidCodeInterval,
    ZeroScale,
    ZeroRadius,
    ZeroSymmetricExtent,
    MissingUnusedPatternDeclaration,
    CodeOutsideInterval(i128),
    IntegerOutsideI128,
    InvalidCoordinateInterval(usize),
    EmptyCoordinateDomain,
    InvalidBlockPartition { block: usize, expected_start: usize },
    ZeroNormOrder,
    ZeroFootprintParameter(&'static str),
    ArithmeticOverflow,
}

impl fmt::Display for QuantizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCodeInterval => f.write_str("affine quantization requires qmin < qmax and qmin <= z0 <= qmax"),
            Self::ZeroScale => f.write_str("affine quantization requires a positive decoded scale"),
            Self::ZeroRadius => f.write_str("symmetric minimax quantization requires R > 0"),
            Self::ZeroSymmetricExtent => f.write_str("symmetric minimax quantization requires J >= 1"),
            Self::MissingUnusedPatternDeclaration => f.write_str("the unused-code-pattern count needs a nonzero declaration artifact"),
            Self::CodeOutsideInterval(code) => write!(f, "code {code} lies outside the declared quantizer interval"),
            Self::IntegerOutsideI128 => f.write_str("an exact rounded integer does not fit i128"),
            Self::InvalidCoordinateInterval(index) => write!(f, "coordinate interval {index} has lower > upper"),
            Self::EmptyCoordinateDomain => f.write_str("block quantization requires at least one coordinate"),
            Self::InvalidBlockPartition { block, expected_start } => write!(f, "block {block} does not continue the exact partition at coordinate {expected_start}"),
            Self::ZeroNormOrder => f.write_str("an Lp power certificate requires p >= 1"),
            Self::ZeroFootprintParameter(parameter) => write!(f, "footprint parameter `{parameter}` must be positive"),
            Self::ArithmeticOverflow => f.write_str("exact quantization arithmetic overflow"),
        }
    }
}

impl std::error::Error for QuantizationError {}

/// Definition 7.24: a saturating affine scalar quantizer. All fields that
/// affect decoding are part of the value; code width alone is insufficient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AffineQuantizer {
    minimum_code: i128,
    maximum_code: i128,
    scale: Rational,
    zero_point: i128,
    tie_rule: IntegerTieRule,
    unused_patterns: UnusedCodePatterns,
}

impl AffineQuantizer {
    pub fn new(
        minimum_code: i128,
        maximum_code: i128,
        scale: Rational,
        zero_point: i128,
        tie_rule: IntegerTieRule,
        unused_patterns: UnusedCodePatterns,
    ) -> Result<Self, QuantizationError> {
        if minimum_code >= maximum_code || zero_point < minimum_code || zero_point > maximum_code {
            return Err(QuantizationError::InvalidCodeInterval);
        }
        if scale.is_zero() {
            return Err(QuantizationError::ZeroScale);
        }
        if unused_patterns.declaration == Digest::ZERO {
            return Err(QuantizationError::MissingUnusedPatternDeclaration);
        }
        Ok(Self {
            minimum_code,
            maximum_code,
            scale,
            zero_point,
            tie_rule,
            unused_patterns,
        })
    }

    #[must_use]
    pub const fn minimum_code(self) -> i128 {
        self.minimum_code
    }

    #[must_use]
    pub const fn maximum_code(self) -> i128 {
        self.maximum_code
    }

    #[must_use]
    pub const fn scale(self) -> Rational {
        self.scale
    }

    #[must_use]
    pub const fn zero_point(self) -> i128 {
        self.zero_point
    }

    #[must_use]
    pub const fn tie_rule(self) -> IntegerTieRule {
        self.tie_rule
    }

    #[must_use]
    pub const fn unused_patterns(self) -> UnusedCodePatterns {
        self.unused_patterns
    }

    pub fn lower_endpoint(self) -> Result<SignedRational, QuantizationError> {
        scaled_integer_difference(self.scale, self.minimum_code, self.zero_point)
    }

    pub fn upper_endpoint(self) -> Result<SignedRational, QuantizationError> {
        scaled_integer_difference(self.scale, self.maximum_code, self.zero_point)
    }

    pub fn encode(self, value: SignedRational) -> Result<i128, QuantizationError> {
        let lower = self.lower_endpoint()?;
        let upper = self.upper_endpoint()?;
        if value < lower {
            return Ok(self.minimum_code);
        }
        if value > upper {
            return Ok(self.maximum_code);
        }

        let quotient = value
            .magnitude()
            .checked_div(self.scale)
            .map_err(|_| QuantizationError::ArithmeticOverflow)?;
        let magnitude = round_nonnegative(quotient, self.tie_rule)?;
        let rounded = if value.is_negative() {
            SignedRational::negative(Rational::from_integer(magnitude))
        } else {
            SignedRational::positive(Rational::from_integer(magnitude))
        };
        let translated = rounded
            .checked_add(SignedRational::from_integer(self.zero_point))
            .map_err(|_| QuantizationError::ArithmeticOverflow)?;
        let code = signed_integer_to_i128(translated)?;
        Ok(code.clamp(self.minimum_code, self.maximum_code))
    }

    pub fn decode(self, code: i128) -> Result<SignedRational, QuantizationError> {
        if code < self.minimum_code || code > self.maximum_code {
            return Err(QuantizationError::CodeOutsideInterval(code));
        }
        scaled_integer_difference(self.scale, code, self.zero_point)
    }

    pub fn quantize(self, value: SignedRational) -> Result<SignedRational, QuantizationError> {
        self.decode(self.encode(value)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantizationBranch {
    LowerClipping,
    InRangeRounding,
    UpperClipping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScalarQuantizationCertificate {
    pub encoded_code: i128,
    pub decoded_value: SignedRational,
    pub branch: QuantizationBranch,
    pub absolute_error: Rational,
    pub branch_upper_bound: Rational,
}

pub fn certify_scalar_quantization(
    quantizer: AffineQuantizer,
    value: SignedRational,
) -> Result<ScalarQuantizationCertificate, QuantizationError> {
    let lower = quantizer.lower_endpoint()?;
    let upper = quantizer.upper_endpoint()?;
    let branch = if value < lower {
        QuantizationBranch::LowerClipping
    } else if value > upper {
        QuantizationBranch::UpperClipping
    } else {
        QuantizationBranch::InRangeRounding
    };
    let encoded_code = quantizer.encode(value)?;
    let decoded_value = quantizer.decode(encoded_code)?;
    let absolute_error = absolute_signed_difference(value, decoded_value)?;
    let branch_upper_bound = match branch {
        QuantizationBranch::LowerClipping => absolute_signed_difference(lower, value)?,
        QuantizationBranch::UpperClipping => absolute_signed_difference(value, upper)?,
        QuantizationBranch::InRangeRounding => half(quantizer.scale())?,
    };
    debug_assert!(absolute_error <= branch_upper_bound);
    Ok(ScalarQuantizationCertificate {
        encoded_code,
        decoded_value,
        branch,
        absolute_error,
        branch_upper_bound,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UniformAffineErrorCertificate {
    pub rounding_bound: Rational,
    pub lower_clipping_bound: Rational,
    pub upper_clipping_bound: Rational,
    pub uniform_upper_bound: Rational,
}

pub fn certify_uniform_affine_error(
    quantizer: AffineQuantizer,
    domain_lower: SignedRational,
    domain_upper: SignedRational,
) -> Result<UniformAffineErrorCertificate, QuantizationError> {
    if domain_lower > domain_upper {
        return Err(QuantizationError::InvalidCoordinateInterval(0));
    }
    let rounding_bound = half(quantizer.scale())?;
    let lower_clipping_bound = positive_part(
        quantizer
            .lower_endpoint()?
            .checked_sub(domain_lower)
            .map_err(|_| QuantizationError::ArithmeticOverflow)?,
    );
    let upper_clipping_bound = positive_part(
        domain_upper
            .checked_sub(quantizer.upper_endpoint()?)
            .map_err(|_| QuantizationError::ArithmeticOverflow)?,
    );
    let uniform_upper_bound = rounding_bound
        .max(lower_clipping_bound)
        .max(upper_clipping_bound);
    Ok(UniformAffineErrorCertificate {
        rounding_bound,
        lower_clipping_bound,
        upper_clipping_bound,
        uniform_upper_bound,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SymmetricMinimaxSolution {
    pub decoded_radius: Rational,
    pub scale: Rational,
    pub uniform_error: Rational,
}

/// Proposition 7.26 for codes `{-J, ..., J}` on `[-R, R]`.
pub fn symmetric_minimax_solution(
    radius: Rational,
    symmetric_extent: u128,
) -> Result<SymmetricMinimaxSolution, QuantizationError> {
    if radius.is_zero() {
        return Err(QuantizationError::ZeroRadius);
    }
    if symmetric_extent == 0 {
        return Err(QuantizationError::ZeroSymmetricExtent);
    }
    let twice_extent = symmetric_extent
        .checked_mul(2)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let denominator = twice_extent
        .checked_add(1)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let decoded_radius = radius
        .checked_mul(Rational::from_integer(twice_extent))
        .and_then(|value| value.checked_div(Rational::from_integer(denominator)))
        .map_err(|_| QuantizationError::ArithmeticOverflow)?;
    let scale = radius
        .checked_mul(Rational::from_integer(2))
        .and_then(|value| value.checked_div(Rational::from_integer(denominator)))
        .map_err(|_| QuantizationError::ArithmeticOverflow)?;
    let uniform_error = radius
        .checked_div(Rational::from_integer(denominator))
        .map_err(|_| QuantizationError::ArithmeticOverflow)?;
    Ok(SymmetricMinimaxSolution {
        decoded_radius,
        scale,
        uniform_error,
    })
}

pub fn symmetric_uniform_distortion(
    radius: Rational,
    symmetric_extent: u128,
    decoded_radius: Rational,
) -> Result<Rational, QuantizationError> {
    if radius.is_zero() {
        return Err(QuantizationError::ZeroRadius);
    }
    if symmetric_extent == 0 {
        return Err(QuantizationError::ZeroSymmetricExtent);
    }
    if decoded_radius.is_zero() || decoded_radius > radius {
        return Err(QuantizationError::InvalidCoordinateInterval(0));
    }
    let rounding = decoded_radius
        .checked_div(Rational::from_integer(
            symmetric_extent
                .checked_mul(2)
                .ok_or(QuantizationError::ArithmeticOverflow)?,
        ))
        .map_err(|_| QuantizationError::ArithmeticOverflow)?;
    let clipping = nonnegative_difference(radius, decoded_radius)?;
    Ok(rounding.max(clipping))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoordinateInterval {
    pub lower: SignedRational,
    pub upper: SignedRational,
}

impl CoordinateInterval {
    pub fn new(lower: SignedRational, upper: SignedRational) -> Result<Self, QuantizationError> {
        if lower > upper {
            return Err(QuantizationError::InvalidCoordinateInterval(0));
        }
        Ok(Self { lower, upper })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContiguousQuantizationBlock {
    /// Inclusive coordinate index.
    pub start: usize,
    /// Exclusive coordinate index.
    pub end: usize,
    pub quantizer: AffineQuantizer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockQuantizationCertificate {
    pub coordinate_upper_bounds: Vec<Rational>,
    /// Exact statement `||e||_2^2 <= l2_squared_upper_bound`.
    pub l2_squared_upper_bound: Rational,
    pub linfinity_upper_bound: Rational,
}

pub fn certify_uniform_block_quantization(
    domains: &[CoordinateInterval],
    blocks: &[ContiguousQuantizationBlock],
) -> Result<BlockQuantizationCertificate, QuantizationError> {
    if domains.is_empty() {
        return Err(QuantizationError::EmptyCoordinateDomain);
    }
    validate_partition(domains.len(), blocks)?;
    let mut coordinate_upper_bounds = Vec::with_capacity(domains.len());
    for (block_index, block) in blocks.iter().enumerate() {
        for (coordinate, domain) in domains[block.start..block.end].iter().enumerate() {
            if domain.lower > domain.upper {
                return Err(QuantizationError::InvalidCoordinateInterval(
                    block.start + coordinate,
                ));
            }
            coordinate_upper_bounds.push(
                certify_uniform_affine_error(block.quantizer, domain.lower, domain.upper)?
                    .uniform_upper_bound,
            );
        }
        debug_assert_eq!(coordinate_upper_bounds.len(), blocks[block_index].end);
    }
    let l2_squared_upper_bound = lp_power_error_bound(&coordinate_upper_bounds, 2)?;
    let linfinity_upper_bound = coordinate_upper_bounds
        .iter()
        .copied()
        .max()
        .unwrap_or(Rational::ZERO);
    Ok(BlockQuantizationCertificate {
        coordinate_upper_bounds,
        l2_squared_upper_bound,
        linfinity_upper_bound,
    })
}

/// Exact radicand form of Theorem 7.27:
/// `||e||_p^p <= sum_i epsilon_i^p`.
pub fn lp_power_error_bound(
    coordinate_bounds: &[Rational],
    order: u32,
) -> Result<Rational, QuantizationError> {
    if order == 0 {
        return Err(QuantizationError::ZeroNormOrder);
    }
    coordinate_bounds
        .iter()
        .try_fold(Rational::ZERO, |sum, bound| {
            let mut power = Rational::from_integer(1);
            for _ in 0..order {
                power = power
                    .checked_mul(*bound)
                    .map_err(|_| QuantizationError::ArithmeticOverflow)?;
            }
            sum.checked_add(power)
                .map_err(|_| QuantizationError::ArithmeticOverflow)
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureOfArraysFootprintRequest {
    pub element_count: u128,
    pub code_bits: u128,
    pub block_size: u128,
    pub scale_bytes: u128,
    pub zero_point_bytes: u128,
    pub scale_alignment: u128,
    pub zero_point_alignment: u128,
    pub buffer_alignment: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundaryEventPlan {
    pub payload_bytes: u128,
    pub event_count: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureOfArraysFootprint {
    pub metadata_record_count: u128,
    pub dense_code_bytes: u128,
    pub scale_offset: u128,
    pub zero_point_offset: u128,
    pub metadata_payload_bytes: u128,
    pub internal_padding_bytes: u128,
    pub tail_padding_bytes: u128,
    pub total_bytes: u128,
    pub whole_buffer_boundary: BoundaryEventPlan,
    pub three_subranges_boundary: BoundaryEventPlan,
}

/// Proposition 7.29. A zero-point byte width of zero is rejected because
/// omitting zero points is a different two-array physical layout.
pub fn structure_of_arrays_footprint(
    request: StructureOfArraysFootprintRequest,
) -> Result<StructureOfArraysFootprint, QuantizationError> {
    for (name, value) in [
        ("element_count", request.element_count),
        ("code_bits", request.code_bits),
        ("block_size", request.block_size),
        ("scale_bytes", request.scale_bytes),
        ("zero_point_bytes", request.zero_point_bytes),
        ("scale_alignment", request.scale_alignment),
        ("zero_point_alignment", request.zero_point_alignment),
        ("buffer_alignment", request.buffer_alignment),
    ] {
        if value == 0 {
            return Err(QuantizationError::ZeroFootprintParameter(name));
        }
    }
    let metadata_record_count = ceil_div(request.element_count, request.block_size)?;
    let code_bit_count = request
        .element_count
        .checked_mul(request.code_bits)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let dense_code_bytes = ceil_div(code_bit_count, 8)?;
    let scale_offset = align_up(dense_code_bytes, request.scale_alignment)?;
    let scale_payload = metadata_record_count
        .checked_mul(request.scale_bytes)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let after_scales = scale_offset
        .checked_add(scale_payload)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let zero_point_offset = align_up(after_scales, request.zero_point_alignment)?;
    let zero_point_payload = metadata_record_count
        .checked_mul(request.zero_point_bytes)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let after_zero_points = zero_point_offset
        .checked_add(zero_point_payload)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let total_bytes = align_up(after_zero_points, request.buffer_alignment)?;
    let metadata_payload_bytes = scale_payload
        .checked_add(zero_point_payload)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let first_padding = scale_offset - dense_code_bytes;
    let second_padding = zero_point_offset - after_scales;
    let internal_padding_bytes = first_padding
        .checked_add(second_padding)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let tail_padding_bytes = total_bytes - after_zero_points;
    let identity = dense_code_bytes
        .checked_add(metadata_payload_bytes)
        .and_then(|value| value.checked_add(internal_padding_bytes))
        .and_then(|value| value.checked_add(tail_padding_bytes))
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    debug_assert_eq!(identity, total_bytes);
    let three_subranges_payload = dense_code_bytes
        .checked_add(metadata_payload_bytes)
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    Ok(StructureOfArraysFootprint {
        metadata_record_count,
        dense_code_bytes,
        scale_offset,
        zero_point_offset,
        metadata_payload_bytes,
        internal_padding_bytes,
        tail_padding_bytes,
        total_bytes,
        whole_buffer_boundary: BoundaryEventPlan {
            payload_bytes: total_bytes,
            event_count: 1,
        },
        three_subranges_boundary: BoundaryEventPlan {
            payload_bytes: three_subranges_payload,
            event_count: 3,
        },
    })
}

fn validate_partition(
    coordinate_count: usize,
    blocks: &[ContiguousQuantizationBlock],
) -> Result<(), QuantizationError> {
    let mut expected_start = 0;
    for (index, block) in blocks.iter().enumerate() {
        if block.start != expected_start || block.end <= block.start || block.end > coordinate_count
        {
            return Err(QuantizationError::InvalidBlockPartition {
                block: index,
                expected_start,
            });
        }
        expected_start = block.end;
    }
    if expected_start != coordinate_count {
        return Err(QuantizationError::InvalidBlockPartition {
            block: blocks.len(),
            expected_start,
        });
    }
    Ok(())
}

fn round_nonnegative(value: Rational, tie_rule: IntegerTieRule) -> Result<u128, QuantizationError> {
    let integer = value.numerator() / value.denominator();
    let remainder = value.numerator() % value.denominator();
    let half_comparison = Rational::new(remainder, value.denominator())
        .map_err(|_| QuantizationError::ArithmeticOverflow)?
        .cmp(&Rational::new(1, 2).map_err(|_| QuantizationError::ArithmeticOverflow)?);
    let increment = match half_comparison {
        Ordering::Less => false,
        Ordering::Greater => true,
        Ordering::Equal => match tie_rule {
            IntegerTieRule::TowardZero => false,
            IntegerTieRule::AwayFromZero => true,
            IntegerTieRule::ToEven => integer % 2 == 1,
        },
    };
    if increment {
        integer
            .checked_add(1)
            .ok_or(QuantizationError::ArithmeticOverflow)
    } else {
        Ok(integer)
    }
}

fn signed_integer_to_i128(value: SignedRational) -> Result<i128, QuantizationError> {
    if value.magnitude().denominator() != 1 {
        return Err(QuantizationError::IntegerOutsideI128);
    }
    let magnitude = value.magnitude().numerator();
    if value.is_negative() {
        let minimum_magnitude = 1_u128 << 127;
        if magnitude == minimum_magnitude {
            Ok(i128::MIN)
        } else {
            let positive =
                i128::try_from(magnitude).map_err(|_| QuantizationError::IntegerOutsideI128)?;
            Ok(-positive)
        }
    } else {
        i128::try_from(magnitude).map_err(|_| QuantizationError::IntegerOutsideI128)
    }
}

fn scaled_integer_difference(
    scale: Rational,
    value: i128,
    zero_point: i128,
) -> Result<SignedRational, QuantizationError> {
    let magnitude = value.abs_diff(zero_point);
    let decoded = scale
        .checked_mul(Rational::from_integer(magnitude))
        .map_err(|_| QuantizationError::ArithmeticOverflow)?;
    Ok(if value < zero_point {
        SignedRational::negative(decoded)
    } else {
        SignedRational::positive(decoded)
    })
}

fn absolute_signed_difference(
    left: SignedRational,
    right: SignedRational,
) -> Result<Rational, QuantizationError> {
    left.checked_sub(right)
        .map(SignedRational::magnitude)
        .map_err(|_| QuantizationError::ArithmeticOverflow)
}

fn positive_part(value: SignedRational) -> Rational {
    if value.is_negative() {
        Rational::ZERO
    } else {
        value.magnitude()
    }
}

fn half(value: Rational) -> Result<Rational, QuantizationError> {
    value
        .checked_div(Rational::from_integer(2))
        .map_err(|_| QuantizationError::ArithmeticOverflow)
}

fn nonnegative_difference(
    larger: Rational,
    smaller: Rational,
) -> Result<Rational, QuantizationError> {
    debug_assert!(larger >= smaller);
    let numerator = larger
        .numerator()
        .checked_mul(smaller.denominator())
        .and_then(|left| {
            smaller
                .numerator()
                .checked_mul(larger.denominator())
                .and_then(|right| left.checked_sub(right))
        })
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    let denominator = larger
        .denominator()
        .checked_mul(smaller.denominator())
        .ok_or(QuantizationError::ArithmeticOverflow)?;
    Rational::new(numerator, denominator).map_err(|_| QuantizationError::ArithmeticOverflow)
}

fn ceil_div(value: u128, divisor: u128) -> Result<u128, QuantizationError> {
    let quotient = value / divisor;
    if value.is_multiple_of(divisor) {
        Ok(quotient)
    } else {
        quotient
            .checked_add(1)
            .ok_or(QuantizationError::ArithmeticOverflow)
    }
}

fn align_up(value: u128, alignment: u128) -> Result<u128, QuantizationError> {
    ceil_div(value, alignment)?
        .checked_mul(alignment)
        .ok_or(QuantizationError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn r(numerator: u128, denominator: u128) -> Rational {
        Rational::new(numerator, denominator).expect("fixture rational")
    }

    fn declaration(name: &str) -> Digest {
        sha256(name.as_bytes())
    }

    fn symmetric_quantizer(radius: u128) -> AffineQuantizer {
        let solution = symmetric_minimax_solution(Rational::from_integer(radius), 7).unwrap();
        AffineQuantizer::new(
            -7,
            7,
            solution.scale,
            0,
            IntegerTieRule::ToEven,
            UnusedCodePatterns {
                count: 1,
                declaration: declaration("one unused four-bit pattern"),
            },
        )
        .unwrap()
    }

    #[test]
    fn affine_certificate_separates_rounding_and_clipping_branches() {
        let quantizer = AffineQuantizer::new(
            -2,
            2,
            Rational::from_integer(1),
            0,
            IntegerTieRule::ToEven,
            UnusedCodePatterns {
                count: 3,
                declaration: declaration("three patterns unused"),
            },
        )
        .unwrap();
        let rounded = certify_scalar_quantization(quantizer, SignedRational::positive(r(3, 2)))
            .expect("in-range point");
        assert_eq!(rounded.branch, QuantizationBranch::InRangeRounding);
        assert_eq!(rounded.encoded_code, 2);
        assert_eq!(rounded.absolute_error, r(1, 2));
        assert_eq!(rounded.branch_upper_bound, r(1, 2));
        assert_eq!(
            quantizer
                .encode(SignedRational::positive(r(1, 2)))
                .expect("ties-to-even"),
            0
        );

        let clipped = certify_scalar_quantization(
            quantizer,
            SignedRational::negative(Rational::from_integer(4)),
        )
        .expect("lower-clipped point");
        assert_eq!(clipped.branch, QuantizationBranch::LowerClipping);
        assert_eq!(clipped.encoded_code, -2);
        assert_eq!(clipped.absolute_error, Rational::from_integer(2));
        assert_eq!(clipped.branch_upper_bound, Rational::from_integer(2));

        let upper = certify_scalar_quantization(
            quantizer,
            SignedRational::positive(Rational::from_integer(5)),
        )
        .expect("upper-clipped point");
        assert_eq!(upper.branch, QuantizationBranch::UpperClipping);
        assert_eq!(upper.absolute_error, Rational::from_integer(3));
    }

    #[test]
    fn symmetric_minimax_matches_example_7_26() {
        let solution = symmetric_minimax_solution(Rational::from_integer(1), 7).unwrap();
        assert_eq!(solution.decoded_radius, r(14, 15));
        assert_eq!(solution.scale, r(2, 15));
        assert_eq!(solution.uniform_error, r(1, 15));
        assert_eq!(
            symmetric_uniform_distortion(Rational::from_integer(1), 7, Rational::from_integer(1))
                .unwrap(),
            r(1, 14)
        );
    }

    #[test]
    fn block_certificate_matches_example_7_28_without_host_floats() {
        let domains = [
            CoordinateInterval::new(
                SignedRational::from_integer(-1),
                SignedRational::from_integer(1),
            )
            .unwrap(),
            CoordinateInterval::new(
                SignedRational::from_integer(-1),
                SignedRational::from_integer(1),
            )
            .unwrap(),
            CoordinateInterval::new(
                SignedRational::from_integer(-4),
                SignedRational::from_integer(4),
            )
            .unwrap(),
            CoordinateInterval::new(
                SignedRational::from_integer(-4),
                SignedRational::from_integer(4),
            )
            .unwrap(),
        ];
        let blocks = [
            ContiguousQuantizationBlock {
                start: 0,
                end: 2,
                quantizer: symmetric_quantizer(1),
            },
            ContiguousQuantizationBlock {
                start: 2,
                end: 4,
                quantizer: symmetric_quantizer(4),
            },
        ];
        let certificate = certify_uniform_block_quantization(&domains, &blocks).unwrap();
        assert_eq!(
            certificate.coordinate_upper_bounds,
            vec![r(1, 15), r(1, 15), r(4, 15), r(4, 15)]
        );
        assert_eq!(certificate.l2_squared_upper_bound, r(34, 225));
        assert_eq!(certificate.linfinity_upper_bound, r(4, 15));

        let one_block = [ContiguousQuantizationBlock {
            start: 0,
            end: 4,
            quantizer: symmetric_quantizer(4),
        }];
        let one = certify_uniform_block_quantization(&domains, &one_block).unwrap();
        assert_eq!(one.coordinate_upper_bounds, vec![r(4, 15); 4]);
        assert_eq!(one.l2_squared_upper_bound, r(64, 225));
        assert_eq!(one.linfinity_upper_bound, certificate.linfinity_upper_bound);
    }

    #[test]
    fn malformed_block_partition_is_rejected() {
        let domains =
            [CoordinateInterval::new(SignedRational::ZERO, SignedRational::from_integer(1))
                .unwrap(); 2];
        let blocks = [ContiguousQuantizationBlock {
            start: 1,
            end: 2,
            quantizer: symmetric_quantizer(1),
        }];
        assert!(matches!(
            certify_uniform_block_quantization(&domains, &blocks),
            Err(QuantizationError::InvalidBlockPartition {
                expected_start: 0,
                ..
            })
        ));
    }

    #[test]
    fn structure_of_arrays_matches_example_7_30() {
        let request = |block_size| StructureOfArraysFootprintRequest {
            element_count: 4096,
            code_bits: 4,
            block_size,
            scale_bytes: 2,
            zero_point_bytes: 1,
            scale_alignment: 16,
            zero_point_alignment: 16,
            buffer_alignment: 256,
        };
        let per_tensor = structure_of_arrays_footprint(request(4096)).unwrap();
        assert_eq!(
            (
                per_tensor.metadata_record_count,
                per_tensor.dense_code_bytes,
                per_tensor.metadata_payload_bytes,
                per_tensor.internal_padding_bytes,
                per_tensor.tail_padding_bytes,
                per_tensor.total_bytes
            ),
            (1, 2048, 3, 14, 239, 2304)
        );
        let block_64 = structure_of_arrays_footprint(request(64)).unwrap();
        assert_eq!(
            (
                block_64.metadata_record_count,
                block_64.metadata_payload_bytes,
                block_64.internal_padding_bytes,
                block_64.tail_padding_bytes,
                block_64.total_bytes
            ),
            (64, 192, 0, 64, 2304)
        );
        let block_32 = structure_of_arrays_footprint(request(32)).unwrap();
        assert_eq!(
            (
                block_32.metadata_record_count,
                block_32.metadata_payload_bytes,
                block_32.internal_padding_bytes,
                block_32.tail_padding_bytes,
                block_32.total_bytes
            ),
            (128, 384, 0, 128, 2560)
        );
        assert_eq!(
            block_64.whole_buffer_boundary,
            BoundaryEventPlan {
                payload_bytes: 2304,
                event_count: 1
            }
        );
        assert_eq!(
            block_64.three_subranges_boundary,
            BoundaryEventPlan {
                payload_bytes: 2240,
                event_count: 3
            }
        );
    }

    #[test]
    fn omitted_zero_points_are_not_modeled_as_zero_byte_records() {
        let error = structure_of_arrays_footprint(StructureOfArraysFootprintRequest {
            element_count: 8,
            code_bits: 4,
            block_size: 8,
            scale_bytes: 2,
            zero_point_bytes: 0,
            scale_alignment: 1,
            zero_point_alignment: 1,
            buffer_alignment: 1,
        })
        .unwrap_err();
        assert_eq!(
            error,
            QuantizationError::ZeroFootprintParameter("zero_point_bytes")
        );
    }

    #[test]
    fn unused_patterns_need_an_explicit_declaration_even_when_none_are_unused() {
        let error = AffineQuantizer::new(
            0,
            255,
            Rational::from_integer(1),
            0,
            IntegerTieRule::ToEven,
            UnusedCodePatterns {
                count: 0,
                declaration: Digest::ZERO,
            },
        )
        .unwrap_err();
        assert_eq!(error, QuantizationError::MissingUnusedPatternDeclaration);
    }
}
