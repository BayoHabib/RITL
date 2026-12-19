use std::fmt::{self, Write as _};
use std::num::NonZeroU64;

use ritl_analysis::EvidenceSource;
use ritl_hash::{CanonicalBytes, Digest};
use ritl_materialization::{AffineIsolatedLinkModel, LinkId, RationalTime};

pub const PARTITION_SERVICE_CALIBRATION_SCHEMA: &str =
    "ritl.partition-transfer.service.calibration/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkServiceCalibrationInput {
    pub startup_numerator: u64,
    pub startup_denominator: u64,
    pub payload_bytes: u64,
    pub time_units: u64,
    pub exclusive: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalibratedLinkService {
    pub link: LinkId,
    pub model: AffineIsolatedLinkModel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionServiceCalibration {
    schema: &'static str,
    id: Digest,
    label: String,
    evidence_commitment: Digest,
    sample_count: NonZeroU64,
    services: Vec<CalibratedLinkService>,
}

impl PartitionServiceCalibration {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
    #[must_use]
    pub const fn evidence_commitment(&self) -> Digest {
        self.evidence_commitment
    }
    #[must_use]
    pub const fn sample_count(&self) -> u64 {
        self.sample_count.get()
    }
    #[must_use]
    pub fn services(&self) -> &[CalibratedLinkService] {
        &self.services
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartitionServiceCalibrationError {
    EmptyLabel,
    MissingEvidenceCommitment,
    EmptyEvidence,
    EmptyServices,
    InvalidStartup { link: LinkId },
    InvalidRate { link: LinkId },
    TooManyLinks,
    StaleRecord,
}

impl fmt::Display for PartitionServiceCalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "calibration label must not be empty"),
            Self::MissingEvidenceCommitment => {
                write!(f, "calibration requires a nonzero evidence commitment")
            }
            Self::EmptyEvidence => write!(f, "calibration sample count must be positive"),
            Self::EmptyServices => write!(f, "calibration requires at least one link service"),
            Self::InvalidStartup { link } => {
                write!(f, "calibration for link {} has an invalid startup", link.0)
            }
            Self::InvalidRate { link } => {
                write!(f, "calibration for link {} has a nonpositive rate", link.0)
            }
            Self::TooManyLinks => write!(f, "calibration contains too many links"),
            Self::StaleRecord => write!(f, "partition service calibration is not canonical"),
        }
    }
}

impl std::error::Error for PartitionServiceCalibrationError {}

pub fn record_partition_service_calibration(
    label: &str,
    evidence_commitment: Digest,
    sample_count: u64,
    inputs: &[LinkServiceCalibrationInput],
) -> Result<PartitionServiceCalibration, PartitionServiceCalibrationError> {
    if label.trim().is_empty() {
        return Err(PartitionServiceCalibrationError::EmptyLabel);
    }
    if evidence_commitment == Digest::ZERO {
        return Err(PartitionServiceCalibrationError::MissingEvidenceCommitment);
    }
    let sample_count =
        NonZeroU64::new(sample_count).ok_or(PartitionServiceCalibrationError::EmptyEvidence)?;
    if inputs.is_empty() {
        return Err(PartitionServiceCalibrationError::EmptyServices);
    }
    let mut services = Vec::with_capacity(inputs.len());
    for (index, input) in inputs.iter().enumerate() {
        let link = LinkId(
            u32::try_from(index).map_err(|_| PartitionServiceCalibrationError::TooManyLinks)?,
        );
        let startup = RationalTime::new(input.startup_numerator, input.startup_denominator)
            .map_err(|_| PartitionServiceCalibrationError::InvalidStartup { link })?;
        let payload_bytes = NonZeroU64::new(input.payload_bytes)
            .ok_or(PartitionServiceCalibrationError::InvalidRate { link })?;
        let time_units = NonZeroU64::new(input.time_units)
            .ok_or(PartitionServiceCalibrationError::InvalidRate { link })?;
        services.push(CalibratedLinkService {
            link,
            model: AffineIsolatedLinkModel {
                startup,
                payload_bytes,
                time_units,
                exclusive: input.exclusive,
                evidence_source: EvidenceSource::Calibration,
            },
        });
    }
    let mut record = PartitionServiceCalibration {
        schema: PARTITION_SERVICE_CALIBRATION_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        evidence_commitment,
        sample_count,
        services,
    };
    record.id = fingerprint(&record);
    Ok(record)
}

pub fn audit_partition_service_calibration(
    record: &PartitionServiceCalibration,
) -> Result<(), PartitionServiceCalibrationError> {
    let inputs = record
        .services
        .iter()
        .enumerate()
        .map(|(index, service)| {
            if service.link.0 as usize != index
                || service.model.evidence_source != EvidenceSource::Calibration
            {
                return Err(PartitionServiceCalibrationError::StaleRecord);
            }
            Ok(LinkServiceCalibrationInput {
                startup_numerator: service.model.startup.numerator(),
                startup_denominator: service.model.startup.denominator(),
                payload_bytes: service.model.payload_bytes.get(),
                time_units: service.model.time_units.get(),
                exclusive: service.model.exclusive,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let expected = record_partition_service_calibration(
        &record.label,
        record.evidence_commitment,
        record.sample_count.get(),
        &inputs,
    )?;
    if *record != expected || record.id != fingerprint(record) {
        return Err(PartitionServiceCalibrationError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_partition_service_calibration(record: &PartitionServiceCalibration) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION SERVICE CALIBRATION {}", record.label);
    let _ = writeln!(output, "schema: {}", record.schema);
    let _ = writeln!(output, "id: {}", record.id);
    let _ = writeln!(
        output,
        "evidence_commitment: {}",
        record.evidence_commitment
    );
    let _ = writeln!(output, "sample_count: {}", record.sample_count);
    for service in &record.services {
        let _ = writeln!(
            output,
            "link{}: startup={}, rate={}B/{}t, exclusive={}",
            service.link.0,
            service.model.startup,
            service.model.payload_bytes,
            service.model.time_units,
            service.model.exclusive
        );
    }
    let _ = writeln!(output, "evidence_source: calibration");
    let _ = writeln!(output, "raw_measurements: external-by-commitment");
    output
}

fn fingerprint(record: &PartitionServiceCalibration) -> Digest {
    let mut bytes = CanonicalBytes::new(PARTITION_SERVICE_CALIBRATION_SCHEMA);
    bytes.field_str("label", &record.label);
    bytes.field_digest("evidence_commitment", record.evidence_commitment);
    bytes.field_u64("sample_count", record.sample_count.get());
    for service in &record.services {
        let prefix = format!("link.{}", service.link.0);
        bytes.field_u64(
            &format!("{prefix}.startup.n"),
            service.model.startup.numerator(),
        );
        bytes.field_u64(
            &format!("{prefix}.startup.d"),
            service.model.startup.denominator(),
        );
        bytes.field_u64(
            &format!("{prefix}.payload"),
            service.model.payload_bytes.get(),
        );
        bytes.field_u64(&format!("{prefix}.time"), service.model.time_units.get());
        bytes.field_bool(&format!("{prefix}.exclusive"), service.model.exclusive);
        bytes.field_str(&format!("{prefix}.evidence"), "calibration");
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritl_hash::sha256;

    fn valid_input() -> LinkServiceCalibrationInput {
        LinkServiceCalibrationInput {
            startup_numerator: 0,
            startup_denominator: 1,
            payload_bytes: 1,
            time_units: 1,
            exclusive: false,
        }
    }

    #[test]
    fn heterogeneous_calibration_is_content_addressed_and_auditable() {
        let record = record_partition_service_calibration(
            "two-link fixture",
            sha256(b"r2l synthetic calibration evidence"),
            32,
            &[
                LinkServiceCalibrationInput {
                    startup_numerator: 1,
                    startup_denominator: 2,
                    payload_bytes: 24,
                    time_units: 1,
                    exclusive: true,
                },
                LinkServiceCalibrationInput {
                    startup_numerator: 1,
                    startup_denominator: 4,
                    payload_bytes: 12,
                    time_units: 1,
                    exclusive: true,
                },
            ],
        )
        .unwrap();
        assert_ne!(record.id(), Digest::ZERO);
        assert_eq!(record.services().len(), 2);
        assert_ne!(record.services()[0].model, record.services()[1].model);
        assert_eq!(record.sample_count(), 32);
        assert!(dump_partition_service_calibration(&record)
            .contains("raw_measurements: external-by-commitment"));
        audit_partition_service_calibration(&record).unwrap();
    }

    #[test]
    fn calibration_rejects_missing_evidence_and_invalid_rates() {
        assert_eq!(
            record_partition_service_calibration("x", Digest::ZERO, 1, &[valid_input()]),
            Err(PartitionServiceCalibrationError::MissingEvidenceCommitment)
        );
        assert_eq!(
            record_partition_service_calibration("x", sha256(b"x"), 0, &[valid_input()]),
            Err(PartitionServiceCalibrationError::EmptyEvidence)
        );
        assert_eq!(
            record_partition_service_calibration(
                "x",
                sha256(b"x"),
                1,
                &[LinkServiceCalibrationInput {
                    payload_bytes: 0,
                    ..valid_input()
                }],
            ),
            Err(PartitionServiceCalibrationError::InvalidRate { link: LinkId(0) })
        );
    }
}
