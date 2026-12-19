#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::too_many_lines
)]

use std::cmp::Ordering;
use std::fmt;
use std::num::{NonZeroU128, NonZeroU64};

use ritl_analysis::{
    precedence_critical_path, ActionDuration, EvidenceSource, LowerBound, UpperBound,
};
use ritl_execution::ExecutionGraph;

/// Exact nonnegative rational used for dimensioned time and rate certificates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rational {
    numerator: u128,
    denominator: NonZeroU128,
}

impl Rational {
    pub const ZERO: Self = Self {
        numerator: 0,
        denominator: NonZeroU128::MIN,
    };

    #[must_use]
    pub const fn from_integer(value: u128) -> Self {
        Self {
            numerator: value,
            denominator: NonZeroU128::MIN,
        }
    }

    pub fn new(numerator: u128, denominator: u128) -> Result<Self, BoundsError> {
        let denominator = NonZeroU128::new(denominator).ok_or(BoundsError::ZeroDenominator)?;
        let divisor = gcd(numerator, denominator.get());
        Ok(Self {
            numerator: numerator / divisor,
            denominator: NonZeroU128::new(denominator.get() / divisor)
                .ok_or(BoundsError::ZeroDenominator)?,
        })
    }

    #[must_use]
    pub const fn numerator(self) -> u128 {
        self.numerator
    }

    #[must_use]
    pub const fn denominator(self) -> u128 {
        self.denominator.get()
    }

    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn checked_add(self, other: Self) -> Result<Self, BoundsError> {
        let common = gcd(self.denominator(), other.denominator());
        let left_factor = other.denominator() / common;
        let right_factor = self.denominator() / common;
        let left = self
            .numerator
            .checked_mul(left_factor)
            .ok_or(BoundsError::ArithmeticOverflow)?;
        let right = other
            .numerator
            .checked_mul(right_factor)
            .ok_or(BoundsError::ArithmeticOverflow)?;
        let numerator = left
            .checked_add(right)
            .ok_or(BoundsError::ArithmeticOverflow)?;
        let denominator = self
            .denominator()
            .checked_mul(left_factor)
            .ok_or(BoundsError::ArithmeticOverflow)?;
        Self::new(numerator, denominator)
    }

    pub fn checked_mul(self, other: Self) -> Result<Self, BoundsError> {
        let left_divisor = gcd(self.numerator, other.denominator());
        let right_divisor = gcd(other.numerator, self.denominator());
        let numerator = (self.numerator / left_divisor)
            .checked_mul(other.numerator / right_divisor)
            .ok_or(BoundsError::ArithmeticOverflow)?;
        let denominator = (self.denominator() / right_divisor)
            .checked_mul(other.denominator() / left_divisor)
            .ok_or(BoundsError::ArithmeticOverflow)?;
        Self::new(numerator, denominator)
    }

    pub fn checked_div(self, other: Self) -> Result<Self, BoundsError> {
        if other.is_zero() {
            return Err(BoundsError::DivisionByZero);
        }
        self.checked_mul(Self::new(other.denominator(), other.numerator)?)
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rational {
    fn cmp(&self, other: &Self) -> Ordering {
        compare_fractions(
            self.numerator,
            self.denominator(),
            other.numerator,
            other.denominator(),
        )
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.denominator() == 1 {
            write!(f, "{}", self.numerator)
        } else {
            write!(f, "{}/{}", self.numerator, self.denominator())
        }
    }
}

/// Exact nonnegative abstract time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(pub Rational);

impl Time {
    pub const ZERO: Self = Self(Rational::ZERO);

    #[must_use]
    pub const fn from_units(units: u128) -> Self {
        Self(Rational::from_integer(units))
    }

    pub fn new(numerator: u128, denominator: u128) -> Result<Self, BoundsError> {
        Rational::new(numerator, denominator).map(Self)
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Operations(pub u128);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteCount(pub u128);

/// Hard operation-rate envelope, expressed as operations per abstract time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationRate {
    operations: NonZeroU128,
    time_units: NonZeroU128,
}

impl OperationRate {
    pub fn new(operations: u128, time_units: u128) -> Result<Self, BoundsError> {
        Ok(Self {
            operations: NonZeroU128::new(operations).ok_or(BoundsError::ZeroRate)?,
            time_units: NonZeroU128::new(time_units).ok_or(BoundsError::ZeroRate)?,
        })
    }

    fn as_ratio(self) -> Result<Rational, BoundsError> {
        Rational::new(self.operations.get(), self.time_units.get())
    }

    fn service_time(self, work: Operations) -> Result<Time, BoundsError> {
        Time::new(
            work.0
                .checked_mul(self.time_units.get())
                .ok_or(BoundsError::ArithmeticOverflow)?,
            self.operations.get(),
        )
    }
}

/// Hard payload-rate envelope, expressed as bytes per abstract time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteRate {
    bytes: NonZeroU128,
    time_units: NonZeroU128,
}

impl ByteRate {
    pub fn new(bytes: u128, time_units: u128) -> Result<Self, BoundsError> {
        Ok(Self {
            bytes: NonZeroU128::new(bytes).ok_or(BoundsError::ZeroRate)?,
            time_units: NonZeroU128::new(time_units).ok_or(BoundsError::ZeroRate)?,
        })
    }

    fn as_ratio(self) -> Result<Rational, BoundsError> {
        Rational::new(self.bytes.get(), self.time_units.get())
    }

    /// Exact payload service time under this declared hard byte-rate envelope.
    pub fn service_time(self, payload: ByteCount) -> Result<Time, BoundsError> {
        Time::new(
            payload
                .0
                .checked_mul(self.time_units.get())
                .ok_or(BoundsError::ArithmeticOverflow)?,
            self.bytes.get(),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoundsError {
    ZeroDenominator,
    DivisionByZero,
    ArithmeticOverflow,
    ZeroRate,
    EmptyInstance,
    EmptyResourceSet,
    ZeroActionDuration { action: usize },
    DimensionMismatch { expected: usize, found: usize },
    ZeroCapacity { resource: usize },
    InfeasibleZeroSupport { facet: usize },
    InconsistentServiceDimensions,
    InvalidWorkSpan { work: u128, span: u64 },
    PrecedenceTiming(String),
}

impl fmt::Display for BoundsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "a rational denominator must be positive"),
            Self::DivisionByZero => write!(f, "division by zero in exact bound arithmetic"),
            Self::ArithmeticOverflow => write!(f, "exact bound arithmetic overflow"),
            Self::ZeroRate => write!(f, "a hard service rate must be positive"),
            Self::EmptyInstance => write!(f, "the timing instance is empty"),
            Self::EmptyResourceSet => write!(f, "the renewable-resource set is empty"),
            Self::ZeroActionDuration { action } => {
                write!(f, "renewable-resource action {action} has zero duration")
            }
            Self::DimensionMismatch { expected, found } => {
                write!(
                    f,
                    "resource dimension {found} does not match expected {expected}"
                )
            }
            Self::ZeroCapacity { resource } => {
                write!(f, "renewable resource {resource} has zero capacity")
            }
            Self::InfeasibleZeroSupport { facet } => write!(
                f,
                "capacity facet {facet} has zero support but positive mandatory volume"
            ),
            Self::InconsistentServiceDimensions => {
                write!(
                    f,
                    "joint-frontier plans use inconsistent service dimensions"
                )
            }
            Self::InvalidWorkSpan { work, span } => write!(
                f,
                "work/span declaration requires 0 < span <= work, found work={work}, span={span}"
            ),
            Self::PrecedenceTiming(message) => write!(f, "precedence timing failed: {message}"),
        }
    }
}

impl std::error::Error for BoundsError {}

/// One fixed-duration action and its instantaneous renewable-resource demand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceAction {
    pub duration: Time,
    pub instantaneous_demand: Vec<Rational>,
}

/// A certified nonnegative support direction for a coupled capacity region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapacityFacet {
    pub direction: Vec<Rational>,
    pub support: Rational,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceTimeWitness {
    CriticalSpan {
        span: Time,
    },
    IndependentResource {
        resource: usize,
        mandatory_volume: Rational,
        capacity: Rational,
    },
    CoupledCapacity {
        facet: usize,
        direction: Vec<Rational>,
        weighted_volume: Rational,
        support: Rational,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceTimeReport {
    pub mandatory_volumes: Vec<Rational>,
    pub lower_bound: LowerBound<Time, ResourceTimeWitness>,
}

fn mandatory_volumes(actions: &[ResourceAction]) -> Result<Vec<Rational>, BoundsError> {
    let dimensions = actions
        .first()
        .ok_or(BoundsError::EmptyInstance)?
        .instantaneous_demand
        .len();
    if dimensions == 0 {
        return Err(BoundsError::EmptyResourceSet);
    }
    let mut volumes = vec![Rational::ZERO; dimensions];
    for (action_index, action) in actions.iter().enumerate() {
        if action.duration == Time::ZERO {
            return Err(BoundsError::ZeroActionDuration {
                action: action_index,
            });
        }
        if action.instantaneous_demand.len() != dimensions {
            return Err(BoundsError::DimensionMismatch {
                expected: dimensions,
                found: action.instantaneous_demand.len(),
            });
        }
        for (volume, demand) in volumes.iter_mut().zip(&action.instantaneous_demand) {
            *volume = volume.checked_add(action.duration.0.checked_mul(*demand)?)?;
        }
    }
    Ok(volumes)
}

/// Equation (3.2.2): exact support-function reduction for independent boxes.
pub fn independent_resource_time_lower_bound(
    actions: &[ResourceAction],
    capacities: &[Rational],
    critical_span: Time,
) -> Result<ResourceTimeReport, BoundsError> {
    let volumes = mandatory_volumes(actions)?;
    if capacities.len() != volumes.len() {
        return Err(BoundsError::DimensionMismatch {
            expected: volumes.len(),
            found: capacities.len(),
        });
    }
    let mut value = critical_span;
    let mut witness = ResourceTimeWitness::CriticalSpan {
        span: critical_span,
    };
    for (resource, (&volume, &capacity)) in volumes.iter().zip(capacities).enumerate() {
        if capacity.is_zero() {
            return Err(BoundsError::ZeroCapacity { resource });
        }
        let candidate = Time(volume.checked_div(capacity)?);
        if candidate > value {
            value = candidate;
            witness = ResourceTimeWitness::IndependentResource {
                resource,
                mandatory_volume: volume,
                capacity,
            };
        }
    }
    Ok(ResourceTimeReport {
        mandatory_volumes: volumes,
        lower_bound: LowerBound {
            value,
            witnesses: vec![witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

/// Equation (3.2.1) evaluated on declared valid support directions.
///
/// The returned maximum is a universal lower bound. It is the full support
/// supremum only when the supplied directions characterize the capacity region.
pub fn coupled_resource_time_lower_bound(
    actions: &[ResourceAction],
    facets: &[CapacityFacet],
    critical_span: Time,
) -> Result<ResourceTimeReport, BoundsError> {
    let volumes = mandatory_volumes(actions)?;
    if facets.is_empty() {
        return Err(BoundsError::EmptyResourceSet);
    }
    let mut value = critical_span;
    let mut witness = ResourceTimeWitness::CriticalSpan {
        span: critical_span,
    };
    for (facet_index, facet) in facets.iter().enumerate() {
        if facet.direction.len() != volumes.len() {
            return Err(BoundsError::DimensionMismatch {
                expected: volumes.len(),
                found: facet.direction.len(),
            });
        }
        let mut weighted_volume = Rational::ZERO;
        for (&coefficient, &volume) in facet.direction.iter().zip(&volumes) {
            weighted_volume = weighted_volume.checked_add(coefficient.checked_mul(volume)?)?;
        }
        if facet.support.is_zero() {
            if !weighted_volume.is_zero() {
                return Err(BoundsError::InfeasibleZeroSupport { facet: facet_index });
            }
            continue;
        }
        let candidate = Time(weighted_volume.checked_div(facet.support)?);
        if candidate > value {
            value = candidate;
            witness = ResourceTimeWitness::CoupledCapacity {
                facet: facet_index,
                direction: facet.direction.clone(),
                weighted_volume,
                support: facet.support,
            };
        }
    }
    Ok(ResourceTimeReport {
        mandatory_volumes: volumes,
        lower_bound: LowerBound {
            value,
            witnesses: vec![witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageResidenceWitness {
    pub minimum_residence_volume: Rational,
    pub capacity: Rational,
}

/// Equation (3.2.3), deliberately separate from renewable action service.
pub fn storage_residence_lower_bound(
    minimum_residence_volume: Rational,
    capacity: Rational,
) -> Result<LowerBound<Time, StorageResidenceWitness>, BoundsError> {
    if capacity.is_zero() {
        return Err(BoundsError::ZeroCapacity { resource: 0 });
    }
    Ok(LowerBound {
        value: Time(minimum_residence_volume.checked_div(capacity)?),
        witnesses: vec![StorageResidenceWitness {
            minimum_residence_volume,
            capacity,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkSpanWitness {
    Span {
        critical_path: u64,
    },
    ProcessorVolume {
        work: u128,
        processors: u64,
    },
    BrentGraham {
        work: u128,
        span: u64,
        processors: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkSpanReport {
    pub work: u128,
    pub span: u64,
    pub average_parallelism: Rational,
    pub lower_bound: LowerBound<Time, WorkSpanWitness>,
    pub list_schedule_upper_bound: UpperBound<Time, WorkSpanWitness>,
}

/// Equations (3.2.4) and (3.2.6) for identical processors.
pub fn work_span_bounds(
    graph: &ExecutionGraph,
    durations: &[ActionDuration],
    processors: NonZeroU64,
) -> Result<WorkSpanReport, BoundsError> {
    let timing = precedence_critical_path(graph, durations)
        .map_err(|error| BoundsError::PrecedenceTiming(error.to_string()))?;
    let work = durations.iter().try_fold(0_u128, |sum, duration| {
        sum.checked_add(u128::from(duration.units()))
            .ok_or(BoundsError::ArithmeticOverflow)
    })?;
    let span = timing.critical_path.total;
    declared_work_span_bounds(work, span, processors)
}

/// Equations (3.2.4) and (3.2.6) from already certified work and span.
pub fn declared_work_span_bounds(
    work: u128,
    span: u64,
    processors: NonZeroU64,
) -> Result<WorkSpanReport, BoundsError> {
    if span == 0 || u128::from(span) > work {
        return Err(BoundsError::InvalidWorkSpan { work, span });
    }
    let processor_time = Time::new(work, u128::from(processors.get()))?;
    let span_time = Time::from_units(u128::from(span));
    let (lower_value, lower_witness) = if processor_time > span_time {
        (
            processor_time,
            WorkSpanWitness::ProcessorVolume {
                work,
                processors: processors.get(),
            },
        )
    } else {
        (
            span_time,
            WorkSpanWitness::Span {
                critical_path: span,
            },
        )
    };
    let noncritical_work = work
        .checked_sub(u128::from(span))
        .ok_or(BoundsError::ArithmeticOverflow)?;
    let list_value = Time(
        Rational::new(noncritical_work, u128::from(processors.get()))?
            .checked_add(Rational::from_integer(u128::from(span)))?,
    );
    Ok(WorkSpanReport {
        work,
        span,
        average_parallelism: Rational::new(work, u128::from(span))?,
        lower_bound: LowerBound {
            value: lower_value,
            witnesses: vec![lower_witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
        list_schedule_upper_bound: UpperBound {
            value: list_value,
            witnesses: vec![WorkSpanWitness::BrentGraham {
                work,
                span,
                processors: processors.get(),
            }],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanServiceCertificate {
    pub span: Time,
    pub service_times: Vec<Time>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JointFrontierWitness {
    pub plan: usize,
    pub normalized_times: Vec<Time>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentwiseWitness {
    pub minimizing_plans: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JointFrontierReport {
    pub joint_lower_bound: LowerBound<Time, JointFrontierWitness>,
    pub componentwise_relaxation: LowerBound<Time, ComponentwiseWitness>,
}

/// Equation (3.2.10), retaining compatible demands from the same plan.
pub fn joint_service_frontier(
    plans: &[PlanServiceCertificate],
) -> Result<JointFrontierReport, BoundsError> {
    let first = plans.first().ok_or(BoundsError::EmptyInstance)?;
    let dimensions = first.service_times.len() + 1;
    let mut vectors = Vec::with_capacity(plans.len());
    for plan in plans {
        if plan.service_times.len() + 1 != dimensions {
            return Err(BoundsError::InconsistentServiceDimensions);
        }
        let mut vector = Vec::with_capacity(dimensions);
        vector.push(plan.span);
        vector.extend(plan.service_times.iter().copied());
        vectors.push(vector);
    }
    let (joint_plan, joint_value) = vectors
        .iter()
        .enumerate()
        .map(|(index, vector)| (index, vector.iter().copied().max().unwrap_or(Time::ZERO)))
        .min_by_key(|(_, value)| *value)
        .ok_or(BoundsError::EmptyInstance)?;
    let mut component_minima = Vec::with_capacity(dimensions);
    let mut minimizing_plans = Vec::with_capacity(dimensions);
    for coordinate in 0..dimensions {
        let (plan, value) = vectors
            .iter()
            .enumerate()
            .map(|(index, vector)| (index, vector[coordinate]))
            .min_by_key(|(_, value)| *value)
            .ok_or(BoundsError::EmptyInstance)?;
        minimizing_plans.push(plan);
        component_minima.push(value);
    }
    let component_value = component_minima.iter().copied().max().unwrap_or(Time::ZERO);
    Ok(JointFrontierReport {
        joint_lower_bound: LowerBound {
            value: joint_value,
            witnesses: vec![JointFrontierWitness {
                plan: joint_plan,
                normalized_times: vectors[joint_plan].clone(),
            }],
            evidence_source: EvidenceSource::DerivedProof,
        },
        componentwise_relaxation: LowerBound {
            value: component_value,
            witnesses: vec![ComponentwiseWitness { minimizing_plans }],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RooflineTimeWitness {
    Compute {
        operations: Operations,
        cap: OperationRate,
    },
    Bandwidth {
        payload: ByteCount,
        cap: ByteRate,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RooflineRateWitness {
    ComputeCeiling,
    BandwidthIntensityCeiling,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RooflineReport {
    pub compute_service_time: Time,
    pub bandwidth_service_time: Time,
    pub operational_intensity: Rational,
    pub ridge_intensity: Rational,
    pub time_lower_bound: LowerBound<Time, RooflineTimeWitness>,
    pub attained_operation_rate_upper_bound: UpperBound<Rational, RooflineRateWitness>,
}

/// Proposition 3.22: service lower bound and rate envelope, not a latency prediction.
pub fn roofline_service_envelope(
    operations: Operations,
    payload: ByteCount,
    compute_cap: OperationRate,
    bandwidth_cap: ByteRate,
) -> Result<RooflineReport, BoundsError> {
    if operations.0 == 0 || payload.0 == 0 {
        return Err(BoundsError::EmptyInstance);
    }
    let compute_time = compute_cap.service_time(operations)?;
    let bandwidth_time = bandwidth_cap.service_time(payload)?;
    let intensity = Rational::new(operations.0, payload.0)?;
    let compute_rate = compute_cap.as_ratio()?;
    let bandwidth_intensity_rate = bandwidth_cap.as_ratio()?.checked_mul(intensity)?;
    let ridge = compute_rate.checked_div(bandwidth_cap.as_ratio()?)?;
    let (time_value, time_witness) = if compute_time >= bandwidth_time {
        (
            compute_time,
            RooflineTimeWitness::Compute {
                operations,
                cap: compute_cap,
            },
        )
    } else {
        (
            bandwidth_time,
            RooflineTimeWitness::Bandwidth {
                payload,
                cap: bandwidth_cap,
            },
        )
    };
    let (rate_value, rate_witness) = if compute_rate <= bandwidth_intensity_rate {
        (compute_rate, RooflineRateWitness::ComputeCeiling)
    } else {
        (
            bandwidth_intensity_rate,
            RooflineRateWitness::BandwidthIntensityCeiling,
        )
    };
    Ok(RooflineReport {
        compute_service_time: compute_time,
        bandwidth_service_time: bandwidth_time,
        operational_intensity: intensity,
        ridge_intensity: ridge,
        time_lower_bound: LowerBound {
            value: time_value,
            witnesses: vec![time_witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
        attained_operation_rate_upper_bound: UpperBound {
            value: rate_value,
            witnesses: vec![rate_witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageServiceWitness {
    TotalLaneVolume { total_service: Time, lanes: u64 },
    IndivisibleMessage { message: usize, service: Time },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageServiceReport {
    pub payload: ByteCount,
    pub message_count: usize,
    pub total_lane_service: Time,
    pub volume_per_lane: Time,
    pub longest_message: Time,
    pub lower_bound: LowerBound<Time, MessageServiceWitness>,
}

/// Proposition 3.23 for occupied startup on independent service lanes.
pub fn affine_message_service_lower_bound(
    messages: &[ByteCount],
    occupied_startup: Time,
    payload_rate: ByteRate,
    lanes: NonZeroU64,
) -> Result<MessageServiceReport, BoundsError> {
    if messages.is_empty() {
        return Err(BoundsError::EmptyInstance);
    }
    let mut payload = 0_u128;
    let mut total = Time::ZERO;
    let mut longest = Time::ZERO;
    let mut longest_index = 0;
    for (index, message) in messages.iter().copied().enumerate() {
        payload = payload
            .checked_add(message.0)
            .ok_or(BoundsError::ArithmeticOverflow)?;
        let service = Time(
            occupied_startup
                .0
                .checked_add(payload_rate.service_time(message)?.0)?,
        );
        total = Time(total.0.checked_add(service.0)?);
        if service > longest {
            longest = service;
            longest_index = index;
        }
    }
    let volume_per_lane = Time(
        total
            .0
            .checked_div(Rational::from_integer(u128::from(lanes.get())))?,
    );
    let (value, witness) = if volume_per_lane >= longest {
        (
            volume_per_lane,
            MessageServiceWitness::TotalLaneVolume {
                total_service: total,
                lanes: lanes.get(),
            },
        )
    } else {
        (
            longest,
            MessageServiceWitness::IndivisibleMessage {
                message: longest_index,
                service: longest,
            },
        )
    };
    Ok(MessageServiceReport {
        payload: ByteCount(payload),
        message_count: messages.len(),
        total_lane_service: total,
        volume_per_lane,
        longest_message: longest,
        lower_bound: LowerBound {
            value,
            witnesses: vec![witness],
            evidence_source: EvidenceSource::DerivedProof,
        },
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuplexServiceModel {
    IndependentFullDuplex {
        outbound_rate: ByteRate,
        inbound_rate: ByteRate,
    },
    SharedHalfDuplex {
        aggregate_rate: ByteRate,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DuplexWitness {
    IndependentDirection {
        outbound_service: Time,
        inbound_service: Time,
    },
    SharedAggregate {
        aggregate_payload: ByteCount,
        aggregate_service: Time,
    },
}

/// Keeps independent directions separate and sums payload only for a shared service.
pub fn duplex_payload_lower_bound(
    outbound: ByteCount,
    inbound: ByteCount,
    model: DuplexServiceModel,
) -> Result<LowerBound<Time, DuplexWitness>, BoundsError> {
    match model {
        DuplexServiceModel::IndependentFullDuplex {
            outbound_rate,
            inbound_rate,
        } => {
            let outbound_service = outbound_rate.service_time(outbound)?;
            let inbound_service = inbound_rate.service_time(inbound)?;
            Ok(LowerBound {
                value: outbound_service.max(inbound_service),
                witnesses: vec![DuplexWitness::IndependentDirection {
                    outbound_service,
                    inbound_service,
                }],
                evidence_source: EvidenceSource::DerivedProof,
            })
        }
        DuplexServiceModel::SharedHalfDuplex { aggregate_rate } => {
            let aggregate_payload = ByteCount(
                outbound
                    .0
                    .checked_add(inbound.0)
                    .ok_or(BoundsError::ArithmeticOverflow)?,
            );
            let aggregate_service = aggregate_rate.service_time(aggregate_payload)?;
            Ok(LowerBound {
                value: aggregate_service,
                witnesses: vec![DuplexWitness::SharedAggregate {
                    aggregate_payload,
                    aggregate_service,
                }],
                evidence_source: EvidenceSource::DerivedProof,
            })
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutBandwidthWitness {
    pub mandatory_payload: ByteCount,
    pub aggregate_rate: ByteRate,
}

/// Proposition 3.25 after a topology theorem has established mandatory cut payload.
pub fn cut_bandwidth_lower_bound(
    mandatory_payload: ByteCount,
    aggregate_rate: ByteRate,
) -> Result<LowerBound<Time, CutBandwidthWitness>, BoundsError> {
    Ok(LowerBound {
        value: aggregate_rate.service_time(mandatory_payload)?,
        witnesses: vec![CutBandwidthWitness {
            mandatory_payload,
            aggregate_rate,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThroughputWitness {
    pub operations_per_request: Operations,
    pub bytes_per_request: ByteCount,
    pub assumes_no_cross_request_reuse: bool,
}

/// Equation (3.2.24): deterministic completion-throughput upper bound.
pub fn no_reuse_throughput_upper_bound(
    operations_per_request: Operations,
    bytes_per_request: ByteCount,
    compute_cap: OperationRate,
    bandwidth_cap: ByteRate,
) -> Result<UpperBound<Rational, ThroughputWitness>, BoundsError> {
    if operations_per_request.0 == 0 || bytes_per_request.0 == 0 {
        return Err(BoundsError::EmptyInstance);
    }
    let compute = compute_cap
        .as_ratio()?
        .checked_div(Rational::from_integer(operations_per_request.0))?;
    let bandwidth = bandwidth_cap
        .as_ratio()?
        .checked_div(Rational::from_integer(bytes_per_request.0))?;
    Ok(UpperBound {
        value: compute.min(bandwidth),
        witnesses: vec![ThroughputWitness {
            operations_per_request,
            bytes_per_request,
            assumes_no_cross_request_reuse: true,
        }],
        evidence_source: EvidenceSource::DerivedProof,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineAssessment {
    Rejected { lower_bound: Time, deadline: Time },
    Undecided { lower_bound: Time, deadline: Time },
}

/// A lower bound can reject a deadline, but cannot certify it feasible.
#[must_use]
pub fn assess_deterministic_deadline(lower_bound: Time, deadline: Time) -> DeadlineAssessment {
    if lower_bound > deadline {
        DeadlineAssessment::Rejected {
            lower_bound,
            deadline,
        }
    } else {
        DeadlineAssessment::Undecided {
            lower_bound,
            deadline,
        }
    }
}

const fn gcd(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    if left == 0 {
        1
    } else {
        left
    }
}

fn compare_fractions(
    mut left_numerator: u128,
    mut left_denominator: u128,
    mut right_numerator: u128,
    mut right_denominator: u128,
) -> Ordering {
    let mut reversed = false;
    loop {
        let left_integer = left_numerator / left_denominator;
        let right_integer = right_numerator / right_denominator;
        let integer_order = left_integer.cmp(&right_integer);
        if integer_order != Ordering::Equal {
            return if reversed {
                integer_order.reverse()
            } else {
                integer_order
            };
        }
        let left_remainder = left_numerator % left_denominator;
        let right_remainder = right_numerator % right_denominator;
        let remainder_order = match (left_remainder == 0, right_remainder == 0) {
            (true, true) => return Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => {
                left_numerator = left_denominator;
                left_denominator = left_remainder;
                right_numerator = right_denominator;
                right_denominator = right_remainder;
                reversed = !reversed;
                continue;
            }
        };
        return if reversed {
            remainder_order.reverse()
        } else {
            remainder_order
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ratio(value: u128) -> Rational {
        Rational::from_integer(value)
    }

    fn action(duration: u128, demands: &[u128]) -> ResourceAction {
        ResourceAction {
            duration: Time::from_units(duration),
            instantaneous_demand: demands.iter().copied().map(ratio).collect(),
        }
    }

    #[test]
    fn resource_time_conservation_distinguishes_box_and_simplex() {
        let actions = vec![action(6, &[1, 0]), action(8, &[0, 1])];
        let independent =
            independent_resource_time_lower_bound(&actions, &[ratio(1), ratio(1)], Time::ZERO)
                .expect("valid independent resources");
        assert_eq!(independent.mandatory_volumes, vec![ratio(6), ratio(8)]);
        assert_eq!(independent.lower_bound.value, Time::from_units(8));

        let shared = coupled_resource_time_lower_bound(
            &actions,
            &[CapacityFacet {
                direction: vec![ratio(1), ratio(1)],
                support: ratio(1),
            }],
            Time::ZERO,
        )
        .expect("valid shared simplex");
        assert_eq!(shared.lower_bound.value, Time::from_units(14));
    }

    #[test]
    fn storage_residence_is_a_separate_bound() {
        let result =
            storage_residence_lower_bound(ratio(48), ratio(6)).expect("positive storage capacity");
        assert_eq!(result.value, Time::from_units(8));
    }

    fn residual_graph() -> ExecutionGraph {
        let source = include_str!("../../../examples/projected_residual_core_0_1.ritl");
        let file = ritl_syntax::parse_source(source).expect("valid source");
        let hir = ritl_hir::lower(&file).expect("valid HIR");
        let semantics = ritl_semantics::lower(&hir).expect("valid semantic IR");
        ritl_execution::lower(&hir, &semantics)
            .expect("valid execution IR")
            .graphs
            .into_iter()
            .next()
            .expect("one execution")
    }

    #[test]
    fn work_span_and_brent_graham_match_residual_example() {
        let graph = residual_graph();
        let durations = [4, 1, 5, 3, 1, 1]
            .map(|duration| ActionDuration::new(duration).expect("positive duration"));
        let report = work_span_bounds(
            &graph,
            &durations,
            NonZeroU64::new(2).expect("positive processors"),
        )
        .expect("valid work/span instance");
        assert_eq!(report.work, 15);
        assert_eq!(report.span, 12);
        assert_eq!(report.average_parallelism, Rational::new(5, 4).unwrap());
        assert_eq!(report.lower_bound.value, Time::from_units(12));
        assert_eq!(
            report.list_schedule_upper_bound.value,
            Time::new(27, 2).unwrap()
        );
    }

    #[test]
    fn joint_frontier_does_not_mix_incompatible_plans() {
        let report = joint_service_frontier(&[
            PlanServiceCertificate {
                span: Time::ZERO,
                service_times: vec![Time::from_units(10), Time::from_units(2)],
            },
            PlanServiceCertificate {
                span: Time::ZERO,
                service_times: vec![Time::from_units(4), Time::from_units(8)],
            },
        ])
        .expect("compatible frontier");
        assert_eq!(report.joint_lower_bound.value, Time::from_units(8));
        assert_eq!(report.componentwise_relaxation.value, Time::from_units(4));
    }

    #[test]
    fn roofline_returns_a_numerical_certificate_not_a_prediction() {
        let report = roofline_service_envelope(
            Operations(2_000),
            ByteCount(800),
            OperationRate::new(1_000, 1).unwrap(),
            ByteRate::new(200, 1).unwrap(),
        )
        .expect("valid Roofline inputs");
        assert_eq!(report.compute_service_time, Time::from_units(2));
        assert_eq!(report.bandwidth_service_time, Time::from_units(4));
        assert_eq!(report.operational_intensity, Rational::new(5, 2).unwrap());
        assert_eq!(report.ridge_intensity, Rational::from_integer(5));
        assert_eq!(report.time_lower_bound.value, Time::from_units(4));
        assert_eq!(
            report.attained_operation_rate_upper_bound.value,
            Rational::from_integer(500)
        );
    }

    #[test]
    fn startup_and_message_count_are_not_collapsed_into_payload() {
        let rate = ByteRate::new(16, 1).unwrap();
        let one = affine_message_service_lower_bound(
            &[ByteCount(64)],
            Time::new(1, 50).unwrap(),
            rate,
            NonZeroU64::MIN,
        )
        .unwrap();
        let many = affine_message_service_lower_bound(
            &vec![ByteCount(1); 64],
            Time::new(1, 50).unwrap(),
            rate,
            NonZeroU64::MIN,
        )
        .unwrap();
        assert_eq!(one.payload, many.payload);
        assert_eq!(one.total_lane_service, Time::new(201, 50).unwrap());
        assert_eq!(many.total_lane_service, Time::new(132, 25).unwrap());
        assert!(many.lower_bound.value > one.lower_bound.value);
    }

    #[test]
    fn multiple_lanes_keep_the_indivisible_message_bound() {
        let report = affine_message_service_lower_bound(
            &[ByteCount(100), ByteCount(1), ByteCount(1)],
            Time::from_units(1),
            ByteRate::new(10, 1).unwrap(),
            NonZeroU64::new(4).unwrap(),
        )
        .unwrap();
        assert_eq!(report.longest_message, Time::from_units(11));
        assert_eq!(report.lower_bound.value, Time::from_units(11));
    }

    #[test]
    fn full_duplex_and_shared_half_duplex_use_different_algebra() {
        let rate = ByteRate::new(1, 1).unwrap();
        let full = duplex_payload_lower_bound(
            ByteCount(6),
            ByteCount(8),
            DuplexServiceModel::IndependentFullDuplex {
                outbound_rate: rate,
                inbound_rate: rate,
            },
        )
        .unwrap();
        let half = duplex_payload_lower_bound(
            ByteCount(6),
            ByteCount(8),
            DuplexServiceModel::SharedHalfDuplex {
                aggregate_rate: rate,
            },
        )
        .unwrap();
        assert_eq!(full.value, Time::from_units(8));
        assert_eq!(half.value, Time::from_units(14));
    }

    #[test]
    fn mandatory_cut_payload_uses_the_aggregate_cut_cap() {
        let lower = cut_bandwidth_lower_bound(
            ByteCount(64),
            ByteRate::new(16, 1).expect("positive aggregate rate"),
        )
        .expect("valid cut certificate inputs");
        assert_eq!(lower.value, Time::from_units(4));
    }

    #[test]
    fn throughput_is_an_upper_bound_and_deadline_remains_undecided() {
        let throughput = no_reuse_throughput_upper_bound(
            Operations(100),
            ByteCount(20),
            OperationRate::new(1_000, 1).unwrap(),
            ByteRate::new(100, 1).unwrap(),
        )
        .unwrap();
        assert_eq!(throughput.value, Rational::from_integer(5));
        assert_eq!(
            assess_deterministic_deadline(Time::from_units(4), Time::from_units(5)),
            DeadlineAssessment::Undecided {
                lower_bound: Time::from_units(4),
                deadline: Time::from_units(5)
            }
        );
        assert!(matches!(
            assess_deterministic_deadline(Time::from_units(6), Time::from_units(5)),
            DeadlineAssessment::Rejected { .. }
        ));
    }

    #[test]
    fn zero_support_with_positive_volume_is_infeasible() {
        let error = coupled_resource_time_lower_bound(
            &[action(1, &[1])],
            &[CapacityFacet {
                direction: vec![ratio(1)],
                support: Rational::ZERO,
            }],
            Time::ZERO,
        )
        .expect_err("zero support cannot serve positive volume");
        assert_eq!(error, BoundsError::InfeasibleZeroSupport { facet: 0 });
    }

    #[test]
    fn exact_fraction_ordering_does_not_cross_multiply_into_overflow() {
        let almost_one = Rational::new(u128::MAX - 1, u128::MAX).unwrap();
        let one = Rational::from_integer(1);
        assert!(almost_one < one);
        assert!(Rational::new(u128::MAX, u128::MAX - 1).unwrap() > one);
    }

    #[test]
    fn renewable_actions_require_positive_duration() {
        let error = independent_resource_time_lower_bound(
            &[ResourceAction {
                duration: Time::ZERO,
                instantaneous_demand: vec![ratio(1)],
            }],
            &[ratio(1)],
            Time::ZERO,
        )
        .expect_err("definition 3.15 requires positive durations");
        assert_eq!(error, BoundsError::ZeroActionDuration { action: 0 });
    }
}
