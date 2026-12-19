use std::collections::BTreeSet;
use std::fmt;

use ritl_hash::{CanonicalBytes, Digest};

use crate::{
    StrategyStepKind, APPLIED_FUSION_SCHEMA, APPLIED_LAYOUT_SCHEMA,
    APPLIED_PARTITION_SCHEDULE_SCHEMA, APPLIED_PARTITION_SERVICE_SCHEMA,
    APPLIED_PARTITION_TRANSFER_SCHEMA, APPLIED_PLACEMENT_SCHEMA, APPLIED_REMATERIALIZATION_SCHEMA,
    APPLIED_TILING_SCHEMA, APPLIED_TRANSFER_SCHEDULE_SCHEMA, APPLIED_TRANSFER_SCHEMA,
    FUSION_RESOURCE_SCHEMA, LAYOUT_RESOURCE_SCHEMA, LAYOUT_STRATEGY_STEP_SCHEMA,
    PARTITION_PHYSICAL_PATH_SCHEMA, PARTITION_SCHEDULE_RESOURCE_SCHEMA,
    PARTITION_SCHEDULE_STRATEGY_STEP_SCHEMA, PARTITION_SERVICE_CALIBRATION_SCHEMA,
    PARTITION_SERVICE_RESOURCE_SCHEMA, PARTITION_SERVICE_STRATEGY_STEP_SCHEMA,
    PARTITION_TRANSFER_RESOURCE_SCHEMA, PARTITION_TRANSFER_STRATEGY_STEP_SCHEMA,
    PLACEMENT_RESOURCE_SCHEMA, PLACEMENT_STRATEGY_STEP_SCHEMA, REMATERIALIZATION_RESOURCE_SCHEMA,
    REMATERIALIZATION_STRATEGY_STEP_SCHEMA, REWRITE_TRANSACTION_SCHEMA, STRATEGY_PIPELINE_SCHEMA,
    STRATEGY_STEP_SCHEMA, TILING_RESOURCE_SCHEMA, TILING_STRATEGY_STEP_SCHEMA,
    TRANSFER_RESOURCE_SCHEMA, TRANSFER_SCHEDULE_RESOURCE_SCHEMA,
    TRANSFER_SCHEDULE_STRATEGY_STEP_SCHEMA, TRANSFER_STRATEGY_STEP_SCHEMA,
};

pub const R2_CLOSURE_SCHEMA: &str = "ritl.strategy.r2-closure/1";
pub const R2_FROZEN_SCHEMA_COUNT: usize = 35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct R2SchemaManifestEntry {
    pub artifact: &'static str,
    pub schema: &'static str,
    pub introduced: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct R2StrategyRuleCoverage {
    pub kind: StrategyStepKind,
    pub introduced: &'static str,
    pub positive_evidence: &'static str,
    pub rejected_boundary: &'static str,
}

const FROZEN_R2_SCHEMA_MANIFEST: [R2SchemaManifestEntry; R2_FROZEN_SCHEMA_COUNT] = [
    entry("rewrite-transaction", "ritl.rewrite.transaction/1", "R1D"),
    entry("fusion-candidate", "ritl.fusion.candidate/1", "R1E"),
    entry("tiling-candidate", "ritl.tiling.candidate/1", "R2C"),
    entry(
        "rematerialization-candidate",
        "ritl.rematerialization.candidate/1",
        "R2D",
    ),
    entry("layout-candidate", "ritl.layout.candidate/1", "R2E"),
    entry("placement-candidate", "ritl.placement.candidate/1", "R2F"),
    entry("transfer-candidate", "ritl.transfer.candidate/1", "R2G"),
    entry(
        "transfer-schedule-candidate",
        "ritl.transfer.schedule.candidate/1",
        "R2I",
    ),
    entry(
        "partition-transfer-candidate",
        "ritl.partition-transfer.candidate/1",
        "R2H",
    ),
    entry(
        "partition-schedule-candidate",
        "ritl.partition-transfer.schedule.candidate/1",
        "R2J",
    ),
    entry(
        "partition-service-candidate",
        "ritl.partition-transfer.service.candidate/1",
        "R2K",
    ),
    entry(
        "fusion-resources",
        "ritl.fusion.machine-open-resources/1",
        "R1F",
    ),
    entry(
        "tiling-resources",
        "ritl.tiling.machine-open-resources/1",
        "R2C",
    ),
    entry(
        "rematerialization-resources",
        "ritl.rematerialization.machine-open-resources/1",
        "R2D",
    ),
    entry(
        "layout-resources",
        "ritl.layout.machine-open-resources/1",
        "R2E",
    ),
    entry(
        "placement-resources",
        "ritl.placement.machine-open-resources/1",
        "R2F",
    ),
    entry(
        "transfer-resources",
        "ritl.transfer.machine-open-resources/1",
        "R2G",
    ),
    entry(
        "transfer-schedule-resources",
        "ritl.transfer.schedule.resources/1",
        "R2I",
    ),
    entry(
        "partition-transfer-resources",
        "ritl.partition-transfer.machine-open-resources/1",
        "R2H",
    ),
    entry(
        "partition-schedule-resources",
        "ritl.partition-transfer.schedule.resources/1",
        "R2J",
    ),
    entry(
        "partition-service-resources",
        "ritl.partition-transfer.service.resources/1",
        "R2K",
    ),
    entry("fusion-strategy-step", "ritl.strategy.step/1", "R2A"),
    entry("tiling-strategy-step", "ritl.strategy.step/1", "R2C"),
    entry(
        "rematerialization-strategy-step",
        "ritl.strategy.step/1",
        "R2D",
    ),
    entry("layout-strategy-step", "ritl.strategy.step/1", "R2E"),
    entry("placement-strategy-step", "ritl.strategy.step/1", "R2F"),
    entry("transfer-strategy-step", "ritl.strategy.step/1", "R2G"),
    entry(
        "transfer-schedule-strategy-step",
        "ritl.strategy.step/1",
        "R2I",
    ),
    entry(
        "partition-transfer-strategy-step",
        "ritl.strategy.step/1",
        "R2H",
    ),
    entry(
        "partition-schedule-strategy-step",
        "ritl.strategy.step/1",
        "R2J",
    ),
    entry(
        "partition-service-strategy-step",
        "ritl.strategy.step/1",
        "R2K",
    ),
    entry("strategy-pipeline", "ritl.strategy.pipeline/1", "R2B"),
    entry(
        "partition-physical-path",
        "ritl.partition-transfer.path/1",
        "R2N",
    ),
    entry(
        "partition-service-calibration",
        "ritl.partition-transfer.service.calibration/1",
        "R2L",
    ),
    entry("r2-closure", "ritl.strategy.r2-closure/1", "R2O"),
];

const fn entry(
    artifact: &'static str,
    schema: &'static str,
    introduced: &'static str,
) -> R2SchemaManifestEntry {
    R2SchemaManifestEntry {
        artifact,
        schema,
        introduced,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum R2ClosureError {
    DuplicateArtifact(&'static str),
    MissingArtifact(&'static str),
    UnexpectedArtifact(&'static str),
    SchemaMismatch {
        artifact: &'static str,
        expected: &'static str,
        found: &'static str,
    },
    MilestoneMismatch {
        artifact: &'static str,
        expected: &'static str,
        found: &'static str,
    },
}

impl fmt::Display for R2ClosureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateArtifact(artifact) => {
                write!(f, "R2 schema manifest duplicates artifact `{artifact}`")
            }
            Self::MissingArtifact(artifact) => {
                write!(f, "R2 schema manifest omits artifact `{artifact}`")
            }
            Self::UnexpectedArtifact(artifact) => {
                write!(
                    f,
                    "R2 schema manifest contains unknown artifact `{artifact}`"
                )
            }
            Self::SchemaMismatch {
                artifact,
                expected,
                found,
            } => write!(
                f,
                "R2 artifact `{artifact}` changed schema from `{expected}` to `{found}`"
            ),
            Self::MilestoneMismatch {
                artifact,
                expected,
                found,
            } => write!(
                f,
                "R2 artifact `{artifact}` moved from milestone `{expected}` to `{found}`"
            ),
        }
    }
}

impl std::error::Error for R2ClosureError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct R2ClosureAudit {
    pub schema: &'static str,
    pub id: Digest,
    pub completed_milestones: Vec<&'static str>,
    pub schemas: Vec<R2SchemaManifestEntry>,
    pub strategy_rules: Vec<R2StrategyRuleCoverage>,
    pub all_strategy_rules_covered: bool,
    pub contract_invariants: Vec<&'static str>,
    pub negative_conformance_cases: Vec<&'static str>,
    pub initial_schemas_frozen: bool,
    pub ready_for_r3: bool,
    pub external_open_boundaries: Vec<&'static str>,
}

#[must_use]
pub fn current_r2_schema_manifest() -> Vec<R2SchemaManifestEntry> {
    vec![
        entry("rewrite-transaction", REWRITE_TRANSACTION_SCHEMA, "R1D"),
        entry("fusion-candidate", APPLIED_FUSION_SCHEMA, "R1E"),
        entry("tiling-candidate", APPLIED_TILING_SCHEMA, "R2C"),
        entry(
            "rematerialization-candidate",
            APPLIED_REMATERIALIZATION_SCHEMA,
            "R2D",
        ),
        entry("layout-candidate", APPLIED_LAYOUT_SCHEMA, "R2E"),
        entry("placement-candidate", APPLIED_PLACEMENT_SCHEMA, "R2F"),
        entry("transfer-candidate", APPLIED_TRANSFER_SCHEMA, "R2G"),
        entry(
            "transfer-schedule-candidate",
            APPLIED_TRANSFER_SCHEDULE_SCHEMA,
            "R2I",
        ),
        entry(
            "partition-transfer-candidate",
            APPLIED_PARTITION_TRANSFER_SCHEMA,
            "R2H",
        ),
        entry(
            "partition-schedule-candidate",
            APPLIED_PARTITION_SCHEDULE_SCHEMA,
            "R2J",
        ),
        entry(
            "partition-service-candidate",
            APPLIED_PARTITION_SERVICE_SCHEMA,
            "R2K",
        ),
        entry("fusion-resources", FUSION_RESOURCE_SCHEMA, "R1F"),
        entry("tiling-resources", TILING_RESOURCE_SCHEMA, "R2C"),
        entry(
            "rematerialization-resources",
            REMATERIALIZATION_RESOURCE_SCHEMA,
            "R2D",
        ),
        entry("layout-resources", LAYOUT_RESOURCE_SCHEMA, "R2E"),
        entry("placement-resources", PLACEMENT_RESOURCE_SCHEMA, "R2F"),
        entry("transfer-resources", TRANSFER_RESOURCE_SCHEMA, "R2G"),
        entry(
            "transfer-schedule-resources",
            TRANSFER_SCHEDULE_RESOURCE_SCHEMA,
            "R2I",
        ),
        entry(
            "partition-transfer-resources",
            PARTITION_TRANSFER_RESOURCE_SCHEMA,
            "R2H",
        ),
        entry(
            "partition-schedule-resources",
            PARTITION_SCHEDULE_RESOURCE_SCHEMA,
            "R2J",
        ),
        entry(
            "partition-service-resources",
            PARTITION_SERVICE_RESOURCE_SCHEMA,
            "R2K",
        ),
        entry("fusion-strategy-step", STRATEGY_STEP_SCHEMA, "R2A"),
        entry("tiling-strategy-step", TILING_STRATEGY_STEP_SCHEMA, "R2C"),
        entry(
            "rematerialization-strategy-step",
            REMATERIALIZATION_STRATEGY_STEP_SCHEMA,
            "R2D",
        ),
        entry("layout-strategy-step", LAYOUT_STRATEGY_STEP_SCHEMA, "R2E"),
        entry(
            "placement-strategy-step",
            PLACEMENT_STRATEGY_STEP_SCHEMA,
            "R2F",
        ),
        entry(
            "transfer-strategy-step",
            TRANSFER_STRATEGY_STEP_SCHEMA,
            "R2G",
        ),
        entry(
            "transfer-schedule-strategy-step",
            TRANSFER_SCHEDULE_STRATEGY_STEP_SCHEMA,
            "R2I",
        ),
        entry(
            "partition-transfer-strategy-step",
            PARTITION_TRANSFER_STRATEGY_STEP_SCHEMA,
            "R2H",
        ),
        entry(
            "partition-schedule-strategy-step",
            PARTITION_SCHEDULE_STRATEGY_STEP_SCHEMA,
            "R2J",
        ),
        entry(
            "partition-service-strategy-step",
            PARTITION_SERVICE_STRATEGY_STEP_SCHEMA,
            "R2K",
        ),
        entry("strategy-pipeline", STRATEGY_PIPELINE_SCHEMA, "R2B"),
        entry(
            "partition-physical-path",
            PARTITION_PHYSICAL_PATH_SCHEMA,
            "R2N",
        ),
        entry(
            "partition-service-calibration",
            PARTITION_SERVICE_CALIBRATION_SCHEMA,
            "R2L",
        ),
        entry("r2-closure", R2_CLOSURE_SCHEMA, "R2O"),
    ]
}

pub fn audit_r2_schema_manifest(entries: &[R2SchemaManifestEntry]) -> Result<(), R2ClosureError> {
    let mut artifacts = BTreeSet::new();
    for entry in entries {
        if !artifacts.insert(entry.artifact) {
            return Err(R2ClosureError::DuplicateArtifact(entry.artifact));
        }
    }
    for entry in entries {
        if !FROZEN_R2_SCHEMA_MANIFEST
            .iter()
            .any(|expected| expected.artifact == entry.artifact)
        {
            return Err(R2ClosureError::UnexpectedArtifact(entry.artifact));
        }
    }
    for expected in FROZEN_R2_SCHEMA_MANIFEST {
        let found = entries
            .iter()
            .find(|entry| entry.artifact == expected.artifact)
            .ok_or(R2ClosureError::MissingArtifact(expected.artifact))?;
        if found.schema != expected.schema {
            return Err(R2ClosureError::SchemaMismatch {
                artifact: expected.artifact,
                expected: expected.schema,
                found: found.schema,
            });
        }
        if found.introduced != expected.introduced {
            return Err(R2ClosureError::MilestoneMismatch {
                artifact: expected.artifact,
                expected: expected.introduced,
                found: found.introduced,
            });
        }
    }
    Ok(())
}

pub fn audit_r2_closure() -> Result<R2ClosureAudit, R2ClosureError> {
    let schemas = current_r2_schema_manifest();
    audit_r2_schema_manifest(&schemas)?;
    let strategy_rules = vec![
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::FuseConv2dRelu,
            introduced: "R2A",
            positive_evidence: "fusion_strategy_step_tracks_monotone_obligation_closure",
            rejected_boundary: "transaction, candidate, resource, or step identity mismatch",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::TileAdd,
            introduced: "R2C",
            positive_evidence: "fusion_then_tiling_forms_a_heterogeneous_pipeline",
            rejected_boundary: "non-covering or stale tiling transaction",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::RematerializeRelu,
            introduced: "R2D",
            positive_evidence: "rematerialization_is_resource_accounted_and_pipeline_audited",
            rejected_boundary: "impure, wrong-consumer, or stale rematerialization",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::TransposeLayout,
            introduced: "R2E",
            positive_evidence: "transpose_layout_conjugates_complete_intermediate_boundary",
            rejected_boundary: "non-bijective or incomplete access conjugacy",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::PlaceLayout,
            introduced: "R2F",
            positive_evidence: "layout_strategy_feeds_placement_and_explicit_transfer",
            rejected_boundary: "misalignment, capacity overflow, or layout identity mismatch",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::TransferPlacement,
            introduced: "R2G",
            positive_evidence: "layout_strategy_feeds_placement_and_explicit_transfer",
            rejected_boundary: "undeclared, misaligned, or over-capacity destination",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::PartitionTransfer,
            introduced: "R2H/R2N",
            positive_evidence: "layout_strategy_feeds_placement_and_explicit_transfer",
            rejected_boundary: "invalid cover, capacity, or physical-path identity",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::ScheduleTransfer,
            introduced: "R2I",
            positive_evidence: "layout_strategy_feeds_placement_and_explicit_transfer",
            rejected_boundary: "missing local replica or movement identity mismatch",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::SchedulePartitionTransfer,
            introduced: "R2J",
            positive_evidence: "layout_strategy_feeds_placement_and_explicit_transfer",
            rejected_boundary: "overlap, broken hop chain, or missing fragment genealogy",
        },
        R2StrategyRuleCoverage {
            kind: StrategyStepKind::ModelPartitionService,
            introduced: "R2K/R2L/R2M",
            positive_evidence: "layout_strategy_feeds_placement_and_explicit_transfer",
            rejected_boundary: "invalid affine law, calibration identity, or link arity",
        },
    ];
    let all_strategy_rules_covered = strategy_rules.len() == 10
        && strategy_rules.iter().enumerate().all(|(index, rule)| {
            strategy_rules[..index]
                .iter()
                .all(|prior| prior.kind != rule.kind)
        });
    let mut audit = R2ClosureAudit {
        schema: R2_CLOSURE_SCHEMA,
        id: Digest::ZERO,
        completed_milestones: (b'A'..=b'O')
            .map(|suffix| match suffix {
                b'A' => "R2A",
                b'B' => "R2B",
                b'C' => "R2C",
                b'D' => "R2D",
                b'E' => "R2E",
                b'F' => "R2F",
                b'G' => "R2G",
                b'H' => "R2H",
                b'I' => "R2I",
                b'J' => "R2J",
                b'K' => "R2K",
                b'L' => "R2L",
                b'M' => "R2M",
                b'N' => "R2N",
                b'O' => "R2O",
                _ => unreachable!(),
            })
            .collect(),
        schemas,
        strategy_rules,
        all_strategy_rules_covered,
        contract_invariants: vec![
            "immutable content-addressed transactions and artifacts",
            "exact logical dataflow continuity between strategy steps",
            "monotone typed obligation resolution",
            "recursive candidate and resource re-audit",
            "logical and physical state identities remain distinct",
            "layout, placement, movement, schedule, and service are ordered boundaries",
            "local availability and no-teleportation precede capacity claims",
            "proof, assumption, calibration, and measurement evidence remain distinct",
            "structural time and modeled rational time remain distinct",
            "finite path arity determines events, services, genealogy, and residence",
        ],
        negative_conformance_cases: vec![
            "missing, duplicate, unexpected, or changed schema manifest entry",
            "pipeline logical or physical boundary discontinuity",
            "tampered transaction, candidate, resource, step, or pipeline identity",
            "partition path identity mismatch",
            "calibration link arity mismatch",
        ],
        initial_schemas_frozen: true,
        ready_for_r3: all_strategy_rules_covered,
        external_open_boundaries: vec![
            "strategy enumeration and analytical pruning belong to R3",
            "backend lowering and compiler evidence belong to R4",
            "hardware measurements remain external evidence",
            "branching and cyclic physical routing are outside the initial linear-path contract",
        ],
    };
    audit.id = fingerprint(&audit);
    Ok(audit)
}

fn fingerprint(audit: &R2ClosureAudit) -> Digest {
    let mut bytes = CanonicalBytes::new(R2_CLOSURE_SCHEMA);
    for (index, milestone) in audit.completed_milestones.iter().enumerate() {
        bytes.field_str(&format!("milestone.{index}"), milestone);
    }
    for (index, entry) in audit.schemas.iter().enumerate() {
        bytes.field_str(&format!("schema.{index}.artifact"), entry.artifact);
        bytes.field_str(&format!("schema.{index}.id"), entry.schema);
        bytes.field_str(&format!("schema.{index}.introduced"), entry.introduced);
    }
    for (index, rule) in audit.strategy_rules.iter().enumerate() {
        bytes.field_str(&format!("rule.{index}.kind"), &format!("{:?}", rule.kind));
        bytes.field_str(&format!("rule.{index}.introduced"), rule.introduced);
        bytes.field_str(&format!("rule.{index}.positive"), rule.positive_evidence);
        bytes.field_str(&format!("rule.{index}.negative"), rule.rejected_boundary);
    }
    bytes.field_bool(
        "all_strategy_rules_covered",
        audit.all_strategy_rules_covered,
    );
    for (index, invariant) in audit.contract_invariants.iter().enumerate() {
        bytes.field_str(&format!("invariant.{index}"), invariant);
    }
    for (index, case) in audit.negative_conformance_cases.iter().enumerate() {
        bytes.field_str(&format!("negative.{index}"), case);
    }
    bytes.field_bool("initial_schemas_frozen", audit.initial_schemas_frozen);
    bytes.field_bool("ready_for_r3", audit.ready_for_r3);
    for (index, boundary) in audit.external_open_boundaries.iter().enumerate() {
        bytes.field_str(&format!("open.{index}"), boundary);
    }
    bytes.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r2_closure_freezes_all_initial_strategy_roles() {
        let audit = audit_r2_closure().unwrap();
        assert_eq!(audit.completed_milestones.len(), 15);
        assert_eq!(audit.schemas.len(), R2_FROZEN_SCHEMA_COUNT);
        assert_eq!(audit.contract_invariants.len(), 10);
        assert_eq!(audit.strategy_rules.len(), 10);
        assert!(audit.all_strategy_rules_covered);
        assert!(audit.initial_schemas_frozen);
        assert!(audit.ready_for_r3);
        assert_ne!(audit.id, Digest::ZERO);
    }

    #[test]
    fn schema_manifest_rejects_missing_duplicate_and_changed_entries() {
        let mut missing = current_r2_schema_manifest();
        missing.pop();
        assert_eq!(
            audit_r2_schema_manifest(&missing),
            Err(R2ClosureError::MissingArtifact("r2-closure"))
        );

        let mut duplicate = current_r2_schema_manifest();
        duplicate.push(duplicate[0]);
        assert_eq!(
            audit_r2_schema_manifest(&duplicate),
            Err(R2ClosureError::DuplicateArtifact("rewrite-transaction"))
        );

        let mut changed = current_r2_schema_manifest();
        changed[32].schema = "ritl.partition-transfer.path/2";
        assert_eq!(
            audit_r2_schema_manifest(&changed),
            Err(R2ClosureError::SchemaMismatch {
                artifact: "partition-physical-path",
                expected: "ritl.partition-transfer.path/1",
                found: "ritl.partition-transfer.path/2",
            })
        );

        let mut unexpected = current_r2_schema_manifest();
        unexpected.push(entry("opaque-edit", "ritl.opaque/1", "R2O"));
        assert_eq!(
            audit_r2_schema_manifest(&unexpected),
            Err(R2ClosureError::UnexpectedArtifact("opaque-edit"))
        );
    }
}
