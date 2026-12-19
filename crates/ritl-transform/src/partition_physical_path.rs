use std::fmt::{self, Write as _};

use ritl_hash::{CanonicalBytes, Digest};

pub const PARTITION_PHYSICAL_PATH_SCHEMA: &str = "ritl.partition-transfer.path/1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionPhysicalPath {
    schema: &'static str,
    id: Digest,
    label: String,
    destination_capacities: Vec<u64>,
}

impl PartitionPhysicalPath {
    #[must_use]
    pub const fn id(&self) -> Digest {
        self.id
    }
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
    #[must_use]
    pub fn destination_capacities(&self) -> &[u64] {
        &self.destination_capacities
    }
    #[must_use]
    pub fn hop_count(&self) -> usize {
        self.destination_capacities.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartitionPhysicalPathError {
    EmptyLabel,
    TooShort,
    ZeroCapacity { destination: usize },
    TooLong,
    StaleRecord,
}

impl fmt::Display for PartitionPhysicalPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "partition path label must not be empty"),
            Self::TooShort => write!(f, "partition path requires at least two links"),
            Self::ZeroCapacity { destination } => write!(
                f,
                "partition path destination {destination} has zero capacity"
            ),
            Self::TooLong => write!(f, "partition path exceeds the u32 identity domain"),
            Self::StaleRecord => write!(f, "partition physical path is not canonical"),
        }
    }
}

impl std::error::Error for PartitionPhysicalPathError {}

pub fn record_partition_physical_path(
    label: &str,
    destination_capacities: &[u64],
) -> Result<PartitionPhysicalPath, PartitionPhysicalPathError> {
    if label.trim().is_empty() {
        return Err(PartitionPhysicalPathError::EmptyLabel);
    }
    if destination_capacities.len() < 2 {
        return Err(PartitionPhysicalPathError::TooShort);
    }
    if destination_capacities.len() > u32::MAX as usize {
        return Err(PartitionPhysicalPathError::TooLong);
    }
    if let Some((destination, _)) = destination_capacities
        .iter()
        .enumerate()
        .find(|(_, capacity)| **capacity == 0)
    {
        return Err(PartitionPhysicalPathError::ZeroCapacity { destination });
    }
    let mut path = PartitionPhysicalPath {
        schema: PARTITION_PHYSICAL_PATH_SCHEMA,
        id: Digest::ZERO,
        label: label.trim().to_owned(),
        destination_capacities: destination_capacities.to_vec(),
    };
    path.id = fingerprint(&path);
    Ok(path)
}

pub fn audit_partition_physical_path(
    path: &PartitionPhysicalPath,
) -> Result<(), PartitionPhysicalPathError> {
    let expected = record_partition_physical_path(&path.label, &path.destination_capacities)?;
    if *path != expected || path.id != fingerprint(path) {
        return Err(PartitionPhysicalPathError::StaleRecord);
    }
    Ok(())
}

#[must_use]
pub fn dump_partition_physical_path(path: &PartitionPhysicalPath) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "PARTITION PHYSICAL PATH {}", path.label);
    let _ = writeln!(output, "schema: {}", path.schema);
    let _ = writeln!(output, "id: {}", path.id);
    let _ = writeln!(output, "links: {}", path.hop_count());
    let _ = writeln!(output, "stores: {}", path.hop_count() + 1);
    let _ = writeln!(
        output,
        "destination_capacities: {:?}",
        path.destination_capacities
    );
    output
}

fn fingerprint(path: &PartitionPhysicalPath) -> Digest {
    let mut bytes = CanonicalBytes::new(PARTITION_PHYSICAL_PATH_SCHEMA);
    bytes.field_str("label", &path.label);
    for (index, capacity) in path.destination_capacities.iter().enumerate() {
        bytes.field_u64(&format!("destination.{index}.capacity"), *capacity);
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arbitrary_path_is_content_addressed_and_auditable() {
        let path = record_partition_physical_path("three-hop", &[64, 96, 128]).unwrap();
        assert_eq!(path.hop_count(), 3);
        assert_ne!(path.id(), Digest::ZERO);
        audit_partition_physical_path(&path).unwrap();
        assert!(dump_partition_physical_path(&path).contains("stores: 4"));
    }
}
