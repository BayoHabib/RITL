use std::cmp::Ordering;
use std::fmt;

use ritl_bounds::Rational;
use ritl_hash::Digest;

/// Exact signed rational used only for decoded numerical values. Resource
/// quantities continue to use the nonnegative `ritl_bounds::Rational` type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SignedRational {
    negative: bool,
    magnitude: Rational,
}

impl SignedRational {
    pub const ZERO: Self = Self {
        negative: false,
        magnitude: Rational::ZERO,
    };

    #[must_use]
    pub const fn positive(magnitude: Rational) -> Self {
        Self {
            negative: false,
            magnitude,
        }
    }

    #[must_use]
    pub const fn negative(magnitude: Rational) -> Self {
        Self {
            negative: !magnitude.is_zero(),
            magnitude,
        }
    }

    #[must_use]
    pub const fn from_integer(value: i128) -> Self {
        if value < 0 {
            Self::negative(Rational::from_integer(value.unsigned_abs()))
        } else {
            Self::positive(Rational::from_integer(value.unsigned_abs()))
        }
    }

    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.negative
    }

    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.magnitude.is_zero()
    }

    #[must_use]
    pub const fn magnitude(self) -> Rational {
        self.magnitude
    }

    #[must_use]
    pub const fn negated(self) -> Self {
        if self.is_zero() {
            Self::ZERO
        } else {
            Self {
                negative: !self.negative,
                magnitude: self.magnitude,
            }
        }
    }

    pub fn checked_add(self, other: Self) -> Result<Self, FloatingModelError> {
        if self.negative == other.negative {
            let magnitude = self
                .magnitude
                .checked_add(other.magnitude)
                .map_err(|_| FloatingModelError::ArithmeticOverflow)?;
            return Ok(if self.negative {
                Self::negative(magnitude)
            } else {
                Self::positive(magnitude)
            });
        }
        match self.magnitude.cmp(&other.magnitude) {
            Ordering::Equal => Ok(Self::ZERO),
            Ordering::Greater => {
                let magnitude = absolute_difference(self.magnitude, other.magnitude)?;
                Ok(if self.negative {
                    Self::negative(magnitude)
                } else {
                    Self::positive(magnitude)
                })
            }
            Ordering::Less => {
                let magnitude = absolute_difference(other.magnitude, self.magnitude)?;
                Ok(if other.negative {
                    Self::negative(magnitude)
                } else {
                    Self::positive(magnitude)
                })
            }
        }
    }

    pub fn checked_sub(self, other: Self) -> Result<Self, FloatingModelError> {
        self.checked_add(other.negated())
    }

    pub fn checked_mul(self, other: Self) -> Result<Self, FloatingModelError> {
        let magnitude = self
            .magnitude
            .checked_mul(other.magnitude)
            .map_err(|_| FloatingModelError::ArithmeticOverflow)?;
        Ok(if self.negative ^ other.negative {
            Self::negative(magnitude)
        } else {
            Self::positive(magnitude)
        })
    }
}

impl PartialOrd for SignedRational {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SignedRational {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.magnitude.cmp(&other.magnitude),
            (true, true) => other.magnitude.cmp(&self.magnitude),
        }
    }
}

impl fmt::Display for SignedRational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negative {
            write!(f, "-{}", self.magnitude)
        } else {
            write!(f, "{}", self.magnitude)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FloatingModelError {
    PrecisionTooSmall,
    ExponentOrder,
    ExponentOutsideFormat(i32),
    OneOutsideNormalRange,
    ArithmeticOverflow,
    ZeroDenominator,
    EnumerationLimit { requested: u128, maximum: u128 },
    OverflowPolicyRequired,
    RoundedValueMismatch,
    InvalidReachableEnvelope,
    MissingDomainProof,
}

impl fmt::Display for FloatingModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PrecisionTooSmall => f.write_str("Definition 7.12 requires p >= 2"),
            Self::ExponentOrder => f.write_str("Definition 7.12 requires emin <= emax"),
            Self::ExponentOutsideFormat(exponent) => {
                write!(f, "normal-binade exponent {exponent} is outside the format")
            }
            Self::OneOutsideNormalRange => {
                f.write_str("the format's declared normal exponent range does not contain 0")
            }
            Self::ArithmeticOverflow => f.write_str("exact binary-format arithmetic overflow"),
            Self::ZeroDenominator => f.write_str("exact rational denominator is zero"),
            Self::EnumerationLimit { requested, maximum } => write!(
                f,
                "finite-value enumeration requests {requested} positive values, limit is {maximum}"
            ),
            Self::OverflowPolicyRequired => {
                f.write_str("RN is undefined outside [-Omega, Omega]; select an overflow policy")
            }
            Self::RoundedValueMismatch => {
                f.write_str("submitted rounded value is not the declared nearest result")
            }
            Self::InvalidReachableEnvelope => {
                f.write_str("reachable-result envelope does not prove the selected local law")
            }
            Self::MissingDomainProof => {
                f.write_str("reachable-result envelope has no proof artifact")
            }
        }
    }
}

impl std::error::Error for FloatingModelError {}

/// Definition 7.12 and Equation 7.25, represented without enumerating the
/// potentially enormous finite value set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiniteBinarySystem {
    precision: u32,
    minimum_exponent: i32,
    maximum_exponent: i32,
    unit_roundoff: Rational,
    smallest_subnormal: Rational,
    smallest_normal: Rational,
    largest_finite: Rational,
}

impl FiniteBinarySystem {
    pub fn new(
        precision: u32,
        minimum_exponent: i32,
        maximum_exponent: i32,
    ) -> Result<Self, FloatingModelError> {
        if precision < 2 {
            return Err(FloatingModelError::PrecisionTooSmall);
        }
        if minimum_exponent > maximum_exponent {
            return Err(FloatingModelError::ExponentOrder);
        }
        let precision_i32 =
            i32::try_from(precision).map_err(|_| FloatingModelError::ArithmeticOverflow)?;
        let unit_roundoff = power_of_two(-precision_i32)?;
        let smallest_subnormal = power_of_two(
            minimum_exponent
                .checked_sub(precision_i32 - 1)
                .ok_or(FloatingModelError::ArithmeticOverflow)?,
        )?;
        let smallest_normal = power_of_two(minimum_exponent)?;
        let significand_numerator = checked_power_of_two(precision)?
            .checked_sub(1)
            .ok_or(FloatingModelError::ArithmeticOverflow)?;
        let significand_denominator = checked_power_of_two(precision - 1)?;
        let largest_significand = rational(significand_numerator, significand_denominator)?;
        let largest_finite = largest_significand
            .checked_mul(power_of_two(maximum_exponent)?)
            .map_err(|_| FloatingModelError::ArithmeticOverflow)?;
        Ok(Self {
            precision,
            minimum_exponent,
            maximum_exponent,
            unit_roundoff,
            smallest_subnormal,
            smallest_normal,
            largest_finite,
        })
    }

    #[must_use]
    pub const fn precision(self) -> u32 {
        self.precision
    }

    #[must_use]
    pub const fn minimum_exponent(self) -> i32 {
        self.minimum_exponent
    }

    #[must_use]
    pub const fn maximum_exponent(self) -> i32 {
        self.maximum_exponent
    }

    #[must_use]
    pub const fn unit_roundoff(self) -> Rational {
        self.unit_roundoff
    }

    #[must_use]
    pub const fn smallest_subnormal(self) -> Rational {
        self.smallest_subnormal
    }

    #[must_use]
    pub const fn smallest_normal(self) -> Rational {
        self.smallest_normal
    }

    #[must_use]
    pub const fn largest_finite(self) -> Rational {
        self.largest_finite
    }

    pub fn normal_spacing(self, exponent: i32) -> Result<Rational, FloatingModelError> {
        if exponent < self.minimum_exponent || exponent > self.maximum_exponent {
            return Err(FloatingModelError::ExponentOutsideFormat(exponent));
        }
        let precision =
            i32::try_from(self.precision).map_err(|_| FloatingModelError::ArithmeticOverflow)?;
        power_of_two(
            exponent
                .checked_sub(precision)
                .and_then(|value| value.checked_add(1))
                .ok_or(FloatingModelError::ArithmeticOverflow)?,
        )
    }

    pub fn gap_above_one(self) -> Result<Rational, FloatingModelError> {
        if self.minimum_exponent > 0 || self.maximum_exponent < 0 {
            return Err(FloatingModelError::OneOutsideNormalRange);
        }
        self.normal_spacing(0)
    }

    pub fn positive_subnormals(
        self,
        maximum_values: u128,
    ) -> Result<Vec<Rational>, FloatingModelError> {
        let count = checked_power_of_two(self.precision - 1)?
            .checked_sub(1)
            .ok_or(FloatingModelError::ArithmeticOverflow)?;
        check_enumeration_limit(count, maximum_values)?;
        (1..=count)
            .map(|coefficient| {
                self.smallest_subnormal
                    .checked_mul(Rational::from_integer(coefficient))
                    .map_err(|_| FloatingModelError::ArithmeticOverflow)
            })
            .collect()
    }

    fn positive_finite_values(
        self,
        maximum_values: u128,
    ) -> Result<Vec<Rational>, FloatingModelError> {
        let values_per_binade = checked_power_of_two(self.precision - 1)?;
        let binades = i128::from(self.maximum_exponent)
            .checked_sub(i128::from(self.minimum_exponent))
            .and_then(|value| value.checked_add(1))
            .ok_or(FloatingModelError::ArithmeticOverflow)?;
        let binades =
            u128::try_from(binades).map_err(|_| FloatingModelError::ArithmeticOverflow)?;
        let normal_count = values_per_binade
            .checked_mul(binades)
            .ok_or(FloatingModelError::ArithmeticOverflow)?;
        let subnormal_count = values_per_binade - 1;
        let total = normal_count
            .checked_add(subnormal_count)
            .ok_or(FloatingModelError::ArithmeticOverflow)?;
        check_enumeration_limit(total, maximum_values)?;
        let mut values = self.positive_subnormals(maximum_values)?;
        for exponent in self.minimum_exponent..=self.maximum_exponent {
            let base = power_of_two(exponent)?;
            let spacing = self.normal_spacing(exponent)?;
            for offset in 0..values_per_binade {
                let delta = spacing
                    .checked_mul(Rational::from_integer(offset))
                    .map_err(|_| FloatingModelError::ArithmeticOverflow)?;
                values.push(checked_add(base, delta)?);
            }
        }
        Ok(values)
    }

    /// The finite RN branch from Section 7.3.2. The caller chooses a finite
    /// enumeration ceiling explicitly; exceeding it is not approximated.
    pub fn round_to_nearest(
        self,
        exact: SignedRational,
        tie_rule: NearestTieRule,
        maximum_values: u128,
    ) -> Result<SignedRational, FloatingModelError> {
        if exact.magnitude() > self.largest_finite {
            return Err(FloatingModelError::OverflowPolicyRequired);
        }
        if exact.is_zero() {
            return Ok(SignedRational::ZERO);
        }
        let mut lower = Rational::ZERO;
        let mut lower_index = 0_usize;
        let mut upper = self.largest_finite;
        let mut upper_index = 0_usize;
        for (index, candidate) in self
            .positive_finite_values(maximum_values)?
            .into_iter()
            .enumerate()
        {
            let code_index = index + 1;
            if candidate <= exact.magnitude() {
                lower = candidate;
                lower_index = code_index;
            }
            if candidate >= exact.magnitude() {
                upper = candidate;
                upper_index = code_index;
                break;
            }
        }
        let lower_distance = absolute_difference(exact.magnitude(), lower)?;
        let upper_distance = absolute_difference(upper, exact.magnitude())?;
        let magnitude = if lower == upper {
            lower
        } else {
            match lower_distance.cmp(&upper_distance) {
                Ordering::Less => lower,
                Ordering::Greater => upper,
                Ordering::Equal => match tie_rule {
                    NearestTieRule::TowardZero => lower,
                    NearestTieRule::AwayFromZero => upper,
                    NearestTieRule::ToEven => {
                        if lower_index.is_multiple_of(2) {
                            lower
                        } else if upper_index.is_multiple_of(2) {
                            upper
                        } else {
                            return Err(FloatingModelError::RoundedValueMismatch);
                        }
                    }
                },
            }
        };
        Ok(if exact.is_negative() {
            SignedRational::negative(magnitude)
        } else {
            SignedRational::positive(magnitude)
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NearestTieRule {
    TowardZero,
    AwayFromZero,
    ToEven,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubnormalPolicy {
    GradualUnderflow,
    FlushToZero,
    Trap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverflowPolicy {
    SignedInfinity,
    Saturate,
    Trap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidOperationPolicy {
    NaN,
    Trap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DivisionByZeroPolicy {
    SignedInfinity,
    NaN,
    Trap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NaNPropagationPolicy {
    CanonicalNaN,
    PreservePayload,
    FirstOperandPayload,
    Trap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignedZeroPolicy {
    Preserve,
    CanonicalizePositive,
    Trap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExceptionalPolicies {
    pub subnormal_inputs: SubnormalPolicy,
    pub subnormal_results: SubnormalPolicy,
    pub overflow: OverflowPolicy,
    pub division_by_zero: DivisionByZeroPolicy,
    pub invalid_operation: InvalidOperationPolicy,
    pub nan_propagation: NaNPropagationPolicy,
    pub signed_zero: SignedZeroPolicy,
    pub exceptional_flags_observable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionalKind {
    Subnormal,
    Overflow,
    DivisionByZero,
    InvalidOperation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericalOutcome {
    Finite(SignedRational),
    PositiveInfinity,
    NegativeInfinity,
    NaN,
    Trap(ExceptionalKind),
}

#[must_use]
pub fn apply_subnormal_input_policy(
    system: FiniteBinarySystem,
    input: SignedRational,
    policy: SubnormalPolicy,
) -> NumericalOutcome {
    if input.is_zero() || input.magnitude() >= system.smallest_normal() {
        return NumericalOutcome::Finite(input);
    }
    match policy {
        SubnormalPolicy::GradualUnderflow => NumericalOutcome::Finite(input),
        SubnormalPolicy::FlushToZero => NumericalOutcome::Finite(SignedRational::ZERO),
        SubnormalPolicy::Trap => NumericalOutcome::Trap(ExceptionalKind::Subnormal),
    }
}

pub fn round_with_policy(
    system: FiniteBinarySystem,
    exact: SignedRational,
    tie_rule: NearestTieRule,
    policies: ExceptionalPolicies,
    maximum_values: u128,
) -> Result<NumericalOutcome, FloatingModelError> {
    if exact.magnitude() > system.largest_finite() {
        return Ok(match policies.overflow {
            OverflowPolicy::SignedInfinity if exact.is_negative() => {
                NumericalOutcome::NegativeInfinity
            }
            OverflowPolicy::SignedInfinity => NumericalOutcome::PositiveInfinity,
            OverflowPolicy::Saturate => NumericalOutcome::Finite(if exact.is_negative() {
                SignedRational::negative(system.largest_finite())
            } else {
                SignedRational::positive(system.largest_finite())
            }),
            OverflowPolicy::Trap => NumericalOutcome::Trap(ExceptionalKind::Overflow),
        });
    }
    let rounded = system.round_to_nearest(exact, tie_rule, maximum_values)?;
    let subnormal_result = !rounded.is_zero() && rounded.magnitude() < system.smallest_normal();
    if subnormal_result {
        return Ok(match policies.subnormal_results {
            SubnormalPolicy::GradualUnderflow => NumericalOutcome::Finite(rounded),
            SubnormalPolicy::FlushToZero => NumericalOutcome::Finite(SignedRational::ZERO),
            SubnormalPolicy::Trap => NumericalOutcome::Trap(ExceptionalKind::Subnormal),
        });
    }
    Ok(NumericalOutcome::Finite(rounded))
}

#[must_use]
pub const fn invalid_operation_outcome(policy: InvalidOperationPolicy) -> NumericalOutcome {
    match policy {
        InvalidOperationPolicy::NaN => NumericalOutcome::NaN,
        InvalidOperationPolicy::Trap => NumericalOutcome::Trap(ExceptionalKind::InvalidOperation),
    }
}

#[must_use]
pub const fn division_by_zero_outcome(
    negative: bool,
    policy: DivisionByZeroPolicy,
) -> NumericalOutcome {
    match policy {
        DivisionByZeroPolicy::SignedInfinity if negative => NumericalOutcome::NegativeInfinity,
        DivisionByZeroPolicy::SignedInfinity => NumericalOutcome::PositiveInfinity,
        DivisionByZeroPolicy::NaN => NumericalOutcome::NaN,
        DivisionByZeroPolicy::Trap => NumericalOutcome::Trap(ExceptionalKind::DivisionByZero),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LicensedLocalLaw {
    NormalRelative {
        relative_error_bound: Rational,
    },
    GradualUnderflowAbsolute {
        absolute_error_bound: Rational,
    },
    MixedFinite {
        relative_error_bound: Rational,
        absolute_error_bound: Rational,
    },
    FlushToZeroBranch,
    ExceptionalBranch(ExceptionalKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiniteRoundingCertificate {
    pub exact: SignedRational,
    pub rounded: SignedRational,
    pub absolute_error: Rational,
    pub relative_error: Option<Rational>,
    pub licensed_law: LicensedLocalLaw,
}

pub fn certify_finite_rounding(
    system: FiniteBinarySystem,
    exact: SignedRational,
    rounded: SignedRational,
    tie_rule: NearestTieRule,
    subnormal_policy: SubnormalPolicy,
    maximum_values: u128,
) -> Result<FiniteRoundingCertificate, FloatingModelError> {
    let NumericalOutcome::Finite(expected) = round_with_policy(
        system,
        exact,
        tie_rule,
        ExceptionalPolicies {
            subnormal_inputs: subnormal_policy,
            subnormal_results: subnormal_policy,
            overflow: OverflowPolicy::Trap,
            division_by_zero: DivisionByZeroPolicy::Trap,
            invalid_operation: InvalidOperationPolicy::Trap,
            nan_propagation: NaNPropagationPolicy::Trap,
            signed_zero: SignedZeroPolicy::Preserve,
            exceptional_flags_observable: false,
        },
        maximum_values,
    )?
    else {
        return Err(FloatingModelError::OverflowPolicyRequired);
    };
    if expected != rounded {
        return Err(FloatingModelError::RoundedValueMismatch);
    }
    let absolute_error = absolute_difference(exact.magnitude(), rounded.magnitude())?;
    let relative_error = if exact.is_zero() {
        None
    } else {
        Some(
            absolute_error
                .checked_div(exact.magnitude())
                .map_err(|_| FloatingModelError::ArithmeticOverflow)?,
        )
    };
    let licensed_law = if exact.magnitude() >= system.smallest_normal() {
        LicensedLocalLaw::NormalRelative {
            relative_error_bound: system.unit_roundoff(),
        }
    } else {
        match subnormal_policy {
            SubnormalPolicy::GradualUnderflow => LicensedLocalLaw::GradualUnderflowAbsolute {
                absolute_error_bound: half(system.smallest_subnormal())?,
            },
            SubnormalPolicy::FlushToZero => LicensedLocalLaw::FlushToZeroBranch,
            SubnormalPolicy::Trap => {
                LicensedLocalLaw::ExceptionalBranch(ExceptionalKind::Subnormal)
            }
        }
    };
    Ok(FiniteRoundingCertificate {
        exact,
        rounded,
        absolute_error,
        relative_error,
        licensed_law,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReachableResultEnvelope {
    Normal {
        minimum_absolute: Rational,
        maximum_absolute: Rational,
        proof_artifact: Digest,
    },
    Finite {
        maximum_absolute: Rational,
        proof_artifact: Digest,
    },
    Unproved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimitiveLawSelection {
    Certified(LicensedLocalLaw),
    OpenExceptionalBranches,
}

/// Section 7.3.3 gate: the multiplicative law is selected from exact reachable
/// primitive results, never from the stored result's format label alone.
pub fn select_primitive_local_law(
    system: FiniteBinarySystem,
    envelope: ReachableResultEnvelope,
    subnormal_policy: SubnormalPolicy,
) -> Result<PrimitiveLawSelection, FloatingModelError> {
    match envelope {
        ReachableResultEnvelope::Normal {
            minimum_absolute,
            maximum_absolute,
            proof_artifact,
        } => {
            if proof_artifact == Digest::ZERO {
                return Err(FloatingModelError::MissingDomainProof);
            }
            if minimum_absolute < system.smallest_normal()
                || maximum_absolute > system.largest_finite()
                || minimum_absolute > maximum_absolute
            {
                return Err(FloatingModelError::InvalidReachableEnvelope);
            }
            Ok(PrimitiveLawSelection::Certified(
                LicensedLocalLaw::NormalRelative {
                    relative_error_bound: system.unit_roundoff(),
                },
            ))
        }
        ReachableResultEnvelope::Finite {
            maximum_absolute,
            proof_artifact,
        } => {
            if proof_artifact == Digest::ZERO {
                return Err(FloatingModelError::MissingDomainProof);
            }
            if maximum_absolute > system.largest_finite() {
                return Err(FloatingModelError::InvalidReachableEnvelope);
            }
            if subnormal_policy == SubnormalPolicy::GradualUnderflow {
                Ok(PrimitiveLawSelection::Certified(
                    LicensedLocalLaw::MixedFinite {
                        relative_error_bound: system.unit_roundoff(),
                        absolute_error_bound: half(system.smallest_subnormal())?,
                    },
                ))
            } else {
                Ok(PrimitiveLawSelection::OpenExceptionalBranches)
            }
        }
        ReachableResultEnvelope::Unproved => Ok(PrimitiveLawSelection::OpenExceptionalBranches),
    }
}

fn checked_power_of_two(exponent: u32) -> Result<u128, FloatingModelError> {
    1_u128
        .checked_shl(exponent)
        .ok_or(FloatingModelError::ArithmeticOverflow)
}

fn power_of_two(exponent: i32) -> Result<Rational, FloatingModelError> {
    if exponent >= 0 {
        Ok(Rational::from_integer(checked_power_of_two(
            exponent.unsigned_abs(),
        )?))
    } else {
        rational(1, checked_power_of_two(exponent.unsigned_abs())?)
    }
}

fn rational(numerator: u128, denominator: u128) -> Result<Rational, FloatingModelError> {
    Rational::new(numerator, denominator).map_err(|error| match error {
        ritl_bounds::BoundsError::ZeroDenominator => FloatingModelError::ZeroDenominator,
        _ => FloatingModelError::ArithmeticOverflow,
    })
}

fn checked_add(left: Rational, right: Rational) -> Result<Rational, FloatingModelError> {
    left.checked_add(right)
        .map_err(|_| FloatingModelError::ArithmeticOverflow)
}

fn half(value: Rational) -> Result<Rational, FloatingModelError> {
    value
        .checked_mul(rational(1, 2)?)
        .map_err(|_| FloatingModelError::ArithmeticOverflow)
}

fn absolute_difference(left: Rational, right: Rational) -> Result<Rational, FloatingModelError> {
    let common = gcd(left.denominator(), right.denominator());
    let left_factor = right.denominator() / common;
    let right_factor = left.denominator() / common;
    let left_scaled = left
        .numerator()
        .checked_mul(left_factor)
        .ok_or(FloatingModelError::ArithmeticOverflow)?;
    let right_scaled = right
        .numerator()
        .checked_mul(right_factor)
        .ok_or(FloatingModelError::ArithmeticOverflow)?;
    let numerator = left_scaled.abs_diff(right_scaled);
    let denominator = left
        .denominator()
        .checked_mul(left_factor)
        .ok_or(FloatingModelError::ArithmeticOverflow)?;
    rational(numerator, denominator)
}

const fn gcd(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

fn check_enumeration_limit(requested: u128, maximum: u128) -> Result<(), FloatingModelError> {
    if requested > maximum {
        Err(FloatingModelError::EnumerationLimit { requested, maximum })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    const ENUMERATION_LIMIT: u128 = 1_000;

    fn ratio(numerator: u128, denominator: u128) -> Rational {
        Rational::new(numerator, denominator).expect("valid test rational")
    }

    fn toy() -> FiniteBinarySystem {
        FiniteBinarySystem::new(3, -2, 2).expect("Example 7.16 format")
    }

    fn toy_policies(subnormal: SubnormalPolicy) -> ExceptionalPolicies {
        ExceptionalPolicies {
            subnormal_inputs: subnormal,
            subnormal_results: subnormal,
            overflow: OverflowPolicy::SignedInfinity,
            division_by_zero: DivisionByZeroPolicy::SignedInfinity,
            invalid_operation: InvalidOperationPolicy::NaN,
            nan_propagation: NaNPropagationPolicy::CanonicalNaN,
            signed_zero: SignedZeroPolicy::Preserve,
            exceptional_flags_observable: false,
        }
    }

    #[test]
    fn example_seven_sixteen_scale_parameters_are_exact() {
        let system = toy();
        assert_eq!(system.unit_roundoff(), ratio(1, 8));
        assert_eq!(system.smallest_subnormal(), ratio(1, 16));
        assert_eq!(system.smallest_normal(), ratio(1, 4));
        assert_eq!(system.largest_finite(), Rational::from_integer(7));
        assert_eq!(system.gap_above_one().unwrap(), ratio(1, 4));
        assert_eq!(system.normal_spacing(-2).unwrap(), ratio(1, 16));
        assert_eq!(
            system.positive_subnormals(ENUMERATION_LIMIT).unwrap(),
            vec![ratio(1, 16), ratio(1, 8), ratio(3, 16)]
        );
    }

    #[test]
    fn normal_rounding_matches_equation_seven_thirty_six() {
        let system = toy();
        let exact = SignedRational::positive(ratio(17, 32));
        let rounded = system
            .round_to_nearest(exact, NearestTieRule::TowardZero, ENUMERATION_LIMIT)
            .unwrap();
        assert_eq!(rounded, SignedRational::positive(ratio(1, 2)));
        let certificate = certify_finite_rounding(
            system,
            exact,
            rounded,
            NearestTieRule::TowardZero,
            SubnormalPolicy::GradualUnderflow,
            ENUMERATION_LIMIT,
        )
        .unwrap();
        assert_eq!(certificate.absolute_error, ratio(1, 32));
        assert_eq!(certificate.relative_error, Some(ratio(1, 17)));
        assert_eq!(
            certificate.licensed_law,
            LicensedLocalLaw::NormalRelative {
                relative_error_bound: ratio(1, 8)
            }
        );
    }

    #[test]
    fn gradual_underflow_uses_absolute_not_small_relative_error() {
        let system = toy();
        let exact = SignedRational::positive(ratio(1, 40));
        let certificate = certify_finite_rounding(
            system,
            exact,
            SignedRational::ZERO,
            NearestTieRule::TowardZero,
            SubnormalPolicy::GradualUnderflow,
            ENUMERATION_LIMIT,
        )
        .unwrap();
        assert_eq!(certificate.absolute_error, ratio(1, 40));
        assert_eq!(certificate.relative_error, Some(Rational::from_integer(1)));
        assert_eq!(
            certificate.licensed_law,
            LicensedLocalLaw::GradualUnderflowAbsolute {
                absolute_error_bound: ratio(1, 32)
            }
        );
    }

    #[test]
    fn ftz_is_a_distinct_map_with_unit_relative_error() {
        let system = toy();
        let exact = SignedRational::positive(system.smallest_subnormal());
        let outcome = round_with_policy(
            system,
            exact,
            NearestTieRule::TowardZero,
            toy_policies(SubnormalPolicy::FlushToZero),
            ENUMERATION_LIMIT,
        )
        .unwrap();
        assert_eq!(outcome, NumericalOutcome::Finite(SignedRational::ZERO));
        let certificate = certify_finite_rounding(
            system,
            exact,
            SignedRational::ZERO,
            NearestTieRule::TowardZero,
            SubnormalPolicy::FlushToZero,
            ENUMERATION_LIMIT,
        )
        .unwrap();
        assert_eq!(certificate.relative_error, Some(Rational::from_integer(1)));
        assert_eq!(
            certificate.licensed_law,
            LicensedLocalLaw::FlushToZeroBranch
        );
        assert_eq!(
            apply_subnormal_input_policy(system, exact, SubnormalPolicy::FlushToZero),
            NumericalOutcome::Finite(SignedRational::ZERO)
        );
    }

    #[test]
    fn overflow_and_invalid_operations_follow_exc_not_delta() {
        let system = toy();
        assert_eq!(
            round_with_policy(
                system,
                SignedRational::from_integer(8),
                NearestTieRule::TowardZero,
                toy_policies(SubnormalPolicy::GradualUnderflow),
                ENUMERATION_LIMIT,
            )
            .unwrap(),
            NumericalOutcome::PositiveInfinity
        );
        assert_eq!(
            invalid_operation_outcome(InvalidOperationPolicy::NaN),
            NumericalOutcome::NaN
        );
        assert_eq!(
            division_by_zero_outcome(true, DivisionByZeroPolicy::SignedInfinity),
            NumericalOutcome::NegativeInfinity
        );
    }

    #[test]
    fn exact_smallest_subnormal_product_rounds_to_zero() {
        let system = toy();
        let product = system
            .smallest_subnormal()
            .checked_mul(system.smallest_subnormal())
            .unwrap();
        assert_eq!(product, ratio(1, 256));
        assert_eq!(
            system
                .round_to_nearest(
                    SignedRational::positive(product),
                    NearestTieRule::TowardZero,
                    ENUMERATION_LIMIT,
                )
                .unwrap(),
            SignedRational::ZERO
        );
    }

    #[test]
    fn proposition_seven_fifteen_rejects_a_global_relative_model() {
        let system = toy();
        let alpha_over_four = system
            .smallest_subnormal()
            .checked_mul(ratio(1, 4))
            .unwrap();
        let certificate = certify_finite_rounding(
            system,
            SignedRational::positive(alpha_over_four),
            SignedRational::ZERO,
            NearestTieRule::TowardZero,
            SubnormalPolicy::GradualUnderflow,
            ENUMERATION_LIMIT,
        )
        .unwrap();
        assert_eq!(certificate.relative_error, Some(Rational::from_integer(1)));
        assert!(certificate.relative_error.unwrap() > system.unit_roundoff());

        let twice_omega = system
            .largest_finite()
            .checked_mul(Rational::from_integer(2))
            .unwrap();
        let mut policies = toy_policies(SubnormalPolicy::GradualUnderflow);
        policies.overflow = OverflowPolicy::Saturate;
        assert_eq!(
            round_with_policy(
                system,
                SignedRational::positive(twice_omega),
                NearestTieRule::TowardZero,
                policies,
                ENUMERATION_LIMIT,
            )
            .unwrap(),
            NumericalOutcome::Finite(SignedRational::positive(system.largest_finite()))
        );
        assert!(ratio(1, 2) > system.unit_roundoff());
    }

    #[test]
    fn primitive_relative_law_requires_reachable_normal_proof() {
        let system = toy();
        let proof = sha256(b"reachable-normal-results");
        assert_eq!(
            select_primitive_local_law(
                system,
                ReachableResultEnvelope::Normal {
                    minimum_absolute: ratio(1, 4),
                    maximum_absolute: Rational::from_integer(7),
                    proof_artifact: proof,
                },
                SubnormalPolicy::GradualUnderflow,
            )
            .unwrap(),
            PrimitiveLawSelection::Certified(LicensedLocalLaw::NormalRelative {
                relative_error_bound: ratio(1, 8)
            })
        );
        assert_eq!(
            select_primitive_local_law(
                system,
                ReachableResultEnvelope::Unproved,
                SubnormalPolicy::GradualUnderflow,
            )
            .unwrap(),
            PrimitiveLawSelection::OpenExceptionalBranches
        );
    }

    #[test]
    fn finite_domain_selects_mixed_bound_only_for_gradual_underflow() {
        let system = toy();
        let envelope = ReachableResultEnvelope::Finite {
            maximum_absolute: Rational::from_integer(7),
            proof_artifact: sha256(b"reachable-finite-results"),
        };
        assert_eq!(
            select_primitive_local_law(system, envelope, SubnormalPolicy::GradualUnderflow)
                .unwrap(),
            PrimitiveLawSelection::Certified(LicensedLocalLaw::MixedFinite {
                relative_error_bound: ratio(1, 8),
                absolute_error_bound: ratio(1, 32),
            })
        );
        assert_eq!(
            select_primitive_local_law(system, envelope, SubnormalPolicy::FlushToZero).unwrap(),
            PrimitiveLawSelection::OpenExceptionalBranches
        );
    }

    #[test]
    fn enumeration_limit_is_explicit_not_an_approximation() {
        let system = FiniteBinarySystem::new(24, -10, 10).unwrap();
        assert!(matches!(
            system.round_to_nearest(
                SignedRational::positive(Rational::from_integer(1)),
                NearestTieRule::TowardZero,
                1_000,
            ),
            Err(FloatingModelError::EnumerationLimit { .. })
        ));
    }
}
