#![forbid(unsafe_code)]
#![allow(clippy::too_many_lines)]

use std::env;
use std::fs;
use std::num::NonZeroU64;
use std::path::Path;
use std::process::ExitCode;

use ritl_analysis::{ConfluenceResult, ProofStatus, SafetyFailure, TraceCount};
use ritl_proof::{CertificationResult, ExactProofCertificate};

fn main() -> ExitCode {
    const CLI_STACK_BYTES: usize = 32 * 1024 * 1024;
    let result = std::thread::Builder::new()
        .name("ritl-cli".to_owned())
        .stack_size(CLI_STACK_BYTES)
        .spawn(run)
        .expect("failed to start the RITL CLI worker")
        .join();
    let Ok(result) = result else {
        eprintln!("RITL CLI worker terminated unexpectedly");
        return ExitCode::FAILURE;
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let command = args.next().ok_or_else(usage)?;
    let standalone_options = args.collect::<Vec<_>>();
    match command.as_str() {
        "gemm-bound" => return run_gemm_bound(&standalone_options),
        "resource-time-bound" => return run_resource_time_bound(&standalone_options),
        "work-span-bound" => return run_work_span_bound(&standalone_options),
        "roofline-bound" => return run_roofline_bound(&standalone_options),
        "message-bound" => return run_message_bound(&standalone_options),
        "duplex-bound" => return run_duplex_bound(&standalone_options),
        "transformation-rebuild-map" => {
            return run_transformation_rebuild_map(&standalone_options);
        }
        "fusion-capacity" => return run_fusion_capacity(&standalone_options),
        "stencil-tiling" => return run_stencil_tiling(&standalone_options),
        "row-padding" => return run_row_padding(&standalone_options),
        "error-budget" => return run_error_budget(&standalone_options),
        "compose-error" => return run_compose_error(&standalone_options),
        "pareto-frontier" => return run_pareto_frontier(&standalone_options),
        "decision-sandwich" => return run_decision_sandwich(&standalone_options),
        "reduction-demand" => return run_reduction_demand(&standalone_options),
        "affine-record" => return run_affine_record(&standalone_options),
        "access-affine" => return run_access_affine(&standalone_options),
        "stencil-demand" => return run_stencil_demand(&standalone_options),
        "contraction-ledger" => return run_contraction_ledger(&standalone_options),
        "pointwise-work" => return run_pointwise_work(&standalone_options),
        "row-reduction" => return run_row_reduction(&standalone_options),
        "layernorm-demand" => return run_layernorm_demand(&standalone_options),
        "kernel-compose" => return run_kernel_compose(&standalone_options),
        "attention-demand" => return run_attention_demand(&standalone_options),
        "attention-online" => return run_attention_online(&standalone_options),
        "embedding-demand" => return run_embedding_demand(&standalone_options),
        "convolution-demand" => return run_convolution_demand(&standalone_options),
        "routing-demand" => return run_routing_demand(&standalone_options),
        "prebinding-audit" => return run_prebinding_audit(&standalone_options),
        "kernel-demand-status" => return run_kernel_demand_status(&standalone_options),
        "numerical-admission-status" => {
            return run_numerical_admission_status(&standalone_options);
        }
        "floating-format" => return run_floating_format(&standalone_options),
        "reduction-gamma" => return run_reduction_gamma(&standalone_options),
        "quantized-footprint" => return run_quantized_footprint(&standalone_options),
        "observation-bound" => return run_observation_bound(&standalone_options),
        "online-attention-bound" => return run_online_attention_bound(&standalone_options),
        "chapter7-closure" => return run_chapter7_closure(&standalone_options),
        "r2-closure" => return run_r2_closure(&standalone_options),
        "serving-lab-a" => return run_serving_lab_a(&standalone_options),
        _ => {}
    }
    let mut args = standalone_options.into_iter();
    let path = args.next().ok_or_else(usage)?;
    let options: Vec<String> = args.collect();
    let resource_command = matches!(
        command.as_str(),
        "dump-hir"
            | "dataflow-ir"
            | "dataflow-rewrite"
            | "fusion-candidate"
            | "fusion-resources"
            | "strategy-step"
            | "strategy-pipeline"
            | "strategy-space"
            | "strategy-candidates"
            | "strategy-feasibility"
            | "strategy-io-analysis"
            | "strategy-pareto-analysis"
            | "strategy-ranking-analysis"
            | "strategy-heuristic-search"
            | "onnx-runtime-binding"
            | "onnx-runtime-import-benchmark"
            | "onnx-runtime-strategy-binding"
            | "onnx-runtime-import-strategy-benchmark"
            | "onnx-runtime-strategy-campaign"
            | "onnx-runtime-r3-catalog"
            | "triton-registry"
            | "triton-lower-tiled-add"
            | "triton-import-compiler-report"
            | "triton-import-benchmark-report"
            | "triton-benchmark-campaign"
            | "materialization-ir"
            | "live-profile"
            | "memory-opt"
            | "memory-check"
            | "io-opt"
            | "io-partition-bound"
            | "reservation-profile"
            | "arena-allocate"
            | "hierarchy-check"
    );
    if !resource_command && !options.is_empty() {
        return Err(usage());
    }

    let source =
        fs::read_to_string(&path).map_err(|error| format!("failed to read `{path}`: {error}"))?;
    let file = ritl_syntax::parse_source(&source).map_err(|error| error.to_string())?;

    match command.as_str() {
        "parse" => {
            println!("parsed {} top-level declarations", file.decls.len());
            Ok(())
        }
        "dump-hir" => {
            validate_options(&options, &["--format"])?;
            let format_name = optional_option(&options, "--format")?.unwrap_or("text");
            let format = match format_name {
                "text" => ritl_hir::HirDumpFormat::Text,
                "json" => ritl_hir::HirDumpFormat::Json,
                _ => {
                    return Err(format!(
                        "unknown HIR dump format `{format_name}`; expected text or json"
                    ));
                }
            };
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let dump = ritl_hir::dump_resolved_program(&hir, format)
                .map_err(|error| format!("failed to serialize resolved HIR: {error}"))?;
            println!("{dump}");
            Ok(())
        }
        "hir" | "check-hir" => {
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            println!(
                "resolved HIR: {} semantic module(s), {} execution module(s), {} parameter set(s), {} certification claim(s)",
                hir.semantic_modules.len(),
                hir.execution_modules.len(),
                hir.parameter_sets.len(),
                hir.certifications.len()
            );
            Ok(())
        }
        "semantic-ir" => {
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            for graph in &semantics.graphs {
                println!(
                    "semantic `{}`: {} values, {} ops, {} direct dependencies, topo-order length {}",
                    graph.name,
                    graph.values.len(),
                    graph.ops.len(),
                    graph.direct_dependencies.len(),
                    graph.topological_order.len()
                );
            }
            Ok(())
        }
        "execution-ir" | "check" => {
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            let executions =
                ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
            for graph in &executions.graphs {
                println!(
                    "execution `{}`: {} actions, {} slots, {} primitive precedence edges",
                    graph.name,
                    graph.actions.len(),
                    graph.slots.len(),
                    graph.primitive_precedence.len()
                );
            }
            Ok(())
        }
        "dataflow-ir" => {
            validate_options(
                &options,
                &["--plan", "--format", "--geometry", "--declaration"],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let format = match optional_option(&options, "--format")?.unwrap_or("text") {
                "text" => ritl_dataflow::DataflowDumpFormat::Text,
                "json" => ritl_dataflow::DataflowDumpFormat::Json,
                "dot" => ritl_dataflow::DataflowDumpFormat::Dot,
                other => {
                    return Err(format!(
                        "unknown dataflow dump format `{other}`; expected text, json, or dot"
                    ));
                }
            };
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let dump = ritl_dataflow::dump_dataflow_graph(&dataflow, format)
                .map_err(|error| error.to_string())?;
            println!("{dump}");
            Ok(())
        }
        "strategy-space" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--name",
                    "--tile-counts",
                    "--max-choices",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let label = optional_option(&options, "--name")?.unwrap_or("initial logical search");
            let tiling_counts = optional_option(&options, "--tile-counts")?
                .unwrap_or("2,3")
                .split(',')
                .map(|count| {
                    count
                        .parse::<u64>()
                        .map_err(|_| "--tile-counts must contain u64 integers".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let max_choices = optional_option(&options, "--max-choices")?
                .unwrap_or("10000")
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--max-choices must be a positive usize integer".to_owned())?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let space = ritl_transform::enumerate_initial_strategy_choice_space(
                label,
                &dataflow,
                &tiling_counts,
                max_choices,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_strategy_choice_space(&space, &dataflow)
                .map_err(|error| error.to_string())?;
            println!("{}", ritl_transform::dump_strategy_choice_space(&space));
            Ok(())
        }
        "strategy-candidates" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--name",
                    "--tile-counts",
                    "--max-choices",
                    "--max-fiber-visits",
                    "--max-memory-states",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let label = optional_option(&options, "--name")?.unwrap_or("initial applied search");
            let tiling_counts = optional_option(&options, "--tile-counts")?
                .unwrap_or("2,3")
                .split(',')
                .map(|count| {
                    count
                        .parse::<u64>()
                        .map_err(|_| "--tile-counts must contain u64 integers".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let max_choices = optional_option(&options, "--max-choices")?
                .unwrap_or("10000")
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--max-choices must be a positive usize integer".to_owned())?;
            let max_fiber_visits = optional_option(&options, "--max-fiber-visits")?
                .map_or(Ok(1_000_000_u128), |value| {
                    parse_positive_u128(value, "--max-fiber-visits")
                })?;
            let max_memory_states = optional_option(&options, "--max-memory-states")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-memory-states must be positive".to_owned())
                },
            )?;
            let (_hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let execution = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let target = semantics
                .graph(execution.target)
                .ok_or_else(|| "strategy search semantic target is missing".to_owned())?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let choices = ritl_transform::enumerate_initial_strategy_choice_space(
                &format!("{label} proposals"),
                &dataflow,
                &tiling_counts,
                max_choices,
            )
            .map_err(|error| error.to_string())?;
            let candidates = ritl_transform::enumerate_applied_strategy_candidate_space(
                label,
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_strategy_candidate_space(
                &candidates,
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_transform::dump_strategy_candidate_space(&candidates)
            );
            Ok(())
        }
        "strategy-feasibility" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--name",
                    "--tile-counts",
                    "--max-choices",
                    "--max-fiber-visits",
                    "--max-memory-states",
                    "--sequential-logical-capacity-bytes",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let label = optional_option(&options, "--name")?.unwrap_or("initial feasibility");
            let tiling_counts = optional_option(&options, "--tile-counts")?
                .unwrap_or("2,3")
                .split(',')
                .map(|count| {
                    count
                        .parse::<u64>()
                        .map_err(|_| "--tile-counts must contain u64 integers".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let max_choices = optional_option(&options, "--max-choices")?
                .unwrap_or("10000")
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--max-choices must be a positive usize integer".to_owned())?;
            let max_fiber_visits = optional_option(&options, "--max-fiber-visits")?
                .map_or(Ok(1_000_000_u128), |value| {
                    parse_positive_u128(value, "--max-fiber-visits")
                })?;
            let max_memory_states = optional_option(&options, "--max-memory-states")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-memory-states must be positive".to_owned())
                },
            )?;
            let sequential_capacity =
                optional_option(&options, "--sequential-logical-capacity-bytes")?
                    .map(|value| {
                        value.parse::<u64>().map_err(|_| {
                            "--sequential-logical-capacity-bytes must be a u64 integer".to_owned()
                        })
                    })
                    .transpose()?;
            let (_hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let execution = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let target = semantics
                .graph(execution.target)
                .ok_or_else(|| "strategy search semantic target is missing".to_owned())?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let choices = ritl_transform::enumerate_initial_strategy_choice_space(
                &format!("{label} proposals"),
                &dataflow,
                &tiling_counts,
                max_choices,
            )
            .map_err(|error| error.to_string())?;
            let candidates = ritl_transform::enumerate_applied_strategy_candidate_space(
                &format!("{label} candidates"),
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            let policy = ritl_transform::define_strategy_feasibility_policy(
                &format!("{label} policy"),
                sequential_capacity,
            )
            .map_err(|error| error.to_string())?;
            let feasibility = ritl_transform::evaluate_strategy_feasibility_space(
                label,
                &candidates,
                &policy,
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_strategy_feasibility_space(
                &feasibility,
                &candidates,
                &policy,
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_transform::dump_strategy_feasibility_space(&feasibility)
            );
            Ok(())
        }
        "strategy-io-analysis"
        | "strategy-pareto-analysis"
        | "strategy-ranking-analysis"
        | "strategy-heuristic-search" => {
            let ranking_only_options = [
                "--model-weights",
                "--model-unit",
                "--empirical-scores",
                "--empirical-unit",
                "--empirical-samples",
                "--empirical-evidence",
            ];
            if !matches!(
                command.as_str(),
                "strategy-ranking-analysis" | "strategy-heuristic-search"
            ) && ranking_only_options
                .iter()
                .any(|option| options.iter().any(|argument| argument == option))
            {
                return Err(
                    "model and empirical options require strategy-ranking-analysis or strategy-heuristic-search".to_owned(),
                );
            }
            let heuristic_only_options = [
                "--heuristic-objective",
                "--heuristic-unit",
                "--heuristic-direction",
                "--heuristic-limit",
                "--heuristic-engine",
                "--heuristic-evidence",
                "--heuristic-scores",
            ];
            if command != "strategy-heuristic-search"
                && heuristic_only_options
                    .iter()
                    .any(|option| options.iter().any(|argument| argument == option))
            {
                return Err("heuristic options require strategy-heuristic-search".to_owned());
            }
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--name",
                    "--tile-counts",
                    "--max-choices",
                    "--max-fiber-visits",
                    "--max-memory-states",
                    "--sequential-logical-capacity-bytes",
                    "--io-fast-capacity-bytes",
                    "--io-max-states",
                    "--io-max-orders",
                    "--model-weights",
                    "--model-unit",
                    "--empirical-scores",
                    "--empirical-unit",
                    "--empirical-samples",
                    "--empirical-evidence",
                    "--heuristic-objective",
                    "--heuristic-unit",
                    "--heuristic-direction",
                    "--heuristic-limit",
                    "--heuristic-engine",
                    "--heuristic-evidence",
                    "--heuristic-scores",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let label = optional_option(&options, "--name")?.unwrap_or("initial I/O analysis");
            let tiling_counts = optional_option(&options, "--tile-counts")?
                .unwrap_or("2,3")
                .split(',')
                .map(|count| {
                    count
                        .parse::<u64>()
                        .map_err(|_| "--tile-counts must contain u64 integers".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let max_choices = optional_option(&options, "--max-choices")?
                .unwrap_or("10000")
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--max-choices must be a positive usize integer".to_owned())?;
            let max_fiber_visits = optional_option(&options, "--max-fiber-visits")?
                .map_or(Ok(1_000_000_u128), |value| {
                    parse_positive_u128(value, "--max-fiber-visits")
                })?;
            let max_memory_states = optional_option(&options, "--max-memory-states")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-memory-states must be positive".to_owned())
                },
            )?;
            let sequential_capacity =
                optional_option(&options, "--sequential-logical-capacity-bytes")?
                    .map(|value| {
                        value.parse::<u64>().map_err(|_| {
                            "--sequential-logical-capacity-bytes must be a u64 integer".to_owned()
                        })
                    })
                    .transpose()?;
            let io_fast_capacity = required_option(&options, "--io-fast-capacity-bytes")?
                .parse::<u64>()
                .map_err(|_| "--io-fast-capacity-bytes must be a u64 integer".to_owned())?;
            let io_max_states = optional_option(&options, "--io-max-states")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--io-max-states must be positive".to_owned())
                },
            )?;
            let io_max_orders = optional_option(&options, "--io-max-orders")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--io-max-orders must be positive".to_owned())
                },
            )?;
            let (_hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let execution = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let target = semantics
                .graph(execution.target)
                .ok_or_else(|| "strategy search semantic target is missing".to_owned())?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let choices = ritl_transform::enumerate_initial_strategy_choice_space(
                &format!("{label} proposals"),
                &dataflow,
                &tiling_counts,
                max_choices,
            )
            .map_err(|error| error.to_string())?;
            let candidates = ritl_transform::enumerate_applied_strategy_candidate_space(
                &format!("{label} candidates"),
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            let feasibility_policy = ritl_transform::define_strategy_feasibility_policy(
                &format!("{label} feasibility policy"),
                sequential_capacity,
            )
            .map_err(|error| error.to_string())?;
            let feasibility = ritl_transform::evaluate_strategy_feasibility_space(
                &format!("{label} feasibility"),
                &candidates,
                &feasibility_policy,
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            let io_policy = ritl_transform::define_strategy_io_policy(
                &format!("{label} policy"),
                io_fast_capacity,
                io_max_states,
                io_max_orders,
            )
            .map_err(|error| error.to_string())?;
            let io_space = ritl_transform::evaluate_strategy_io_space(
                label,
                &feasibility,
                &io_policy,
                &candidates,
                &feasibility_policy,
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_strategy_io_space(
                &io_space,
                &feasibility,
                &io_policy,
                &candidates,
                &feasibility_policy,
                &choices,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            if command == "strategy-io-analysis" {
                println!("{}", ritl_transform::dump_strategy_io_space(&io_space));
            } else {
                let pareto_policy = ritl_transform::define_strategy_pareto_policy(&format!(
                    "{label} Pareto policy"
                ))
                .map_err(|error| error.to_string())?;
                let pareto = ritl_transform::evaluate_strategy_pareto_space(
                    label,
                    &io_space,
                    &pareto_policy,
                    &feasibility,
                    &io_policy,
                    &candidates,
                    &feasibility_policy,
                    &choices,
                    execution,
                    &materialization,
                    &dataflow,
                    target,
                )
                .map_err(|error| error.to_string())?;
                ritl_transform::audit_strategy_pareto_space(
                    &pareto,
                    &io_space,
                    &pareto_policy,
                    &feasibility,
                    &io_policy,
                    &candidates,
                    &feasibility_policy,
                    &choices,
                    execution,
                    &materialization,
                    &dataflow,
                    target,
                )
                .map_err(|error| error.to_string())?;
                if matches!(
                    command.as_str(),
                    "strategy-ranking-analysis" | "strategy-heuristic-search"
                ) {
                    let model_weights = optional_option(&options, "--model-weights")?
                        .unwrap_or("1,1,1,1")
                        .split(',')
                        .map(|weight| {
                            weight.parse::<u64>().map_err(|_| {
                                "--model-weights must contain exactly four u64 integers".to_owned()
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    let [peak_weight, payload_weight, event_weight, io_weight] =
                        model_weights.as_slice()
                    else {
                        return Err(
                            "--model-weights must contain exactly four u64 integers".to_owned()
                        );
                    };
                    let ranking_policy = ritl_transform::define_strategy_ranking_policy(
                        &format!("{label} ranking policy"),
                        [*peak_weight, *payload_weight, *event_weight, *io_weight],
                        optional_option(&options, "--model-unit")?.unwrap_or("logical-score-unit"),
                    )
                    .map_err(|error| error.to_string())?;
                    let empirical_scores = optional_option(&options, "--empirical-scores")?;
                    let empirical_samples = optional_option(&options, "--empirical-samples")?;
                    let empirical_evidence = optional_option(&options, "--empirical-evidence")?;
                    let empirical_catalog = match (
                        empirical_scores,
                        empirical_samples,
                        empirical_evidence,
                    ) {
                        (None, None, None) => None,
                        (Some(scores), Some(samples), Some(commitment)) => {
                            let samples = samples
                                .parse::<u64>()
                                .ok()
                                .filter(|value| *value > 0)
                                .ok_or_else(|| {
                                    "--empirical-samples must be a positive u64 integer".to_owned()
                                })?;
                            let commitment =
                                ritl_hash::Digest::from_hex(commitment).map_err(|error| {
                                    format!("invalid --empirical-evidence: {error}")
                                })?;
                            let observations = scores
                                .split(',')
                                .map(|item| {
                                    let (entry_index, value) = item.split_once(':').ok_or_else(|| {
                                        "--empirical-scores must use entry-index:value pairs"
                                            .to_owned()
                                    })?;
                                    let entry_index = entry_index.parse::<usize>().map_err(|_| {
                                        "--empirical-scores entry indices must be usize integers"
                                            .to_owned()
                                    })?;
                                    let value = value.parse::<u128>().map_err(|_| {
                                        "--empirical-scores values must be u128 integers".to_owned()
                                    })?;
                                    let entry = pareto.entries().get(entry_index).ok_or_else(|| {
                                        format!(
                                            "--empirical-scores references missing entry {entry_index}"
                                        )
                                    })?;
                                    let step = match entry.outcome() {
                                        ritl_transform::StrategyParetoOutcome::Point {
                                            step, ..
                                        } => *step,
                                        ritl_transform::StrategyParetoOutcome::Ineligible {
                                            ..
                                        } => {
                                            return Err(format!(
                                                "--empirical-scores entry {entry_index} is ineligible"
                                            ));
                                        }
                                    };
                                    Ok((step, value))
                                })
                                .collect::<Result<Vec<_>, String>>()?;
                            Some(
                                ritl_transform::define_strategy_empirical_catalog(
                                    &format!("{label} empirical measurements"),
                                    optional_option(&options, "--empirical-unit")?
                                        .unwrap_or("nanoseconds"),
                                    samples,
                                    commitment,
                                    observations,
                                )
                                .map_err(|error| error.to_string())?,
                            )
                        }
                        _ => {
                            return Err("--empirical-scores, --empirical-samples, and --empirical-evidence must be provided together".to_owned());
                        }
                    };
                    if empirical_catalog.is_none()
                        && optional_option(&options, "--empirical-unit")?.is_some()
                    {
                        return Err(
                            "--empirical-unit requires an empirical score catalog".to_owned()
                        );
                    }
                    let ranking = ritl_transform::evaluate_strategy_ranking_space(
                        label,
                        &pareto,
                        &ranking_policy,
                        empirical_catalog.as_ref(),
                    )
                    .map_err(|error| error.to_string())?;
                    ritl_transform::audit_strategy_ranking_space(
                        &ranking,
                        &pareto,
                        &ranking_policy,
                        empirical_catalog.as_ref(),
                        &io_space,
                        &pareto_policy,
                        &feasibility,
                        &io_policy,
                        &candidates,
                        &feasibility_policy,
                        &choices,
                        execution,
                        &materialization,
                        &dataflow,
                        target,
                    )
                    .map_err(|error| error.to_string())?;
                    if command == "strategy-heuristic-search" {
                        let direction = match optional_option(&options, "--heuristic-direction")?
                            .unwrap_or("min")
                        {
                            "min" => ritl_transform::StrategyObjectiveDirection::Minimize,
                            "max" => ritl_transform::StrategyObjectiveDirection::Maximize,
                            _ => {
                                return Err(
                                    "--heuristic-direction must be `min` or `max`".to_owned()
                                );
                            }
                        };
                        let selection_limit = optional_option(&options, "--heuristic-limit")?
                            .unwrap_or("1")
                            .parse::<usize>()
                            .ok()
                            .filter(|limit| *limit > 0)
                            .ok_or_else(|| {
                                "--heuristic-limit must be a positive usize integer".to_owned()
                            })?;
                        let heuristic_policy = ritl_transform::define_strategy_heuristic_policy(
                            &format!("{label} heuristic policy"),
                            optional_option(&options, "--heuristic-objective")?
                                .unwrap_or("external-priority"),
                            optional_option(&options, "--heuristic-unit")?
                                .unwrap_or("priority-unit"),
                            direction,
                            selection_limit,
                        )
                        .map_err(|error| error.to_string())?;
                        let engine = required_option(&options, "--heuristic-engine")?;
                        let evidence = ritl_hash::Digest::from_hex(required_option(
                            &options,
                            "--heuristic-evidence",
                        )?)
                        .map_err(|error| format!("invalid --heuristic-evidence: {error}"))?;
                        let estimates = required_option(&options, "--heuristic-scores")?
                            .split(',')
                            .map(|item| {
                                let (entry_index, value) =
                                    item.split_once(':').ok_or_else(|| {
                                        "--heuristic-scores must use entry-index:value pairs"
                                            .to_owned()
                                    })?;
                                let entry_index = entry_index.parse::<usize>().map_err(|_| {
                                    "--heuristic-scores entry indices must be usize integers"
                                        .to_owned()
                                })?;
                                let value = value.parse::<u128>().map_err(|_| {
                                    "--heuristic-scores values must be u128 integers".to_owned()
                                })?;
                                let entry =
                                    ranking.entries().get(entry_index).ok_or_else(|| {
                                        format!(
                                        "--heuristic-scores references missing entry {entry_index}"
                                    )
                                    })?;
                                let step = match entry.outcome() {
                                    ritl_transform::StrategyRankingOutcome::Ranked(point) => {
                                        point.step()
                                    }
                                    ritl_transform::StrategyRankingOutcome::Ineligible {
                                        ..
                                    } => {
                                        return Err(format!(
                                            "--heuristic-scores entry {entry_index} is ineligible"
                                        ));
                                    }
                                };
                                Ok((step, value))
                            })
                            .collect::<Result<Vec<_>, String>>()?;
                        let proposal = ritl_transform::define_strategy_heuristic_proposal(
                            &format!("{label} heuristic proposal"),
                            &ranking,
                            &heuristic_policy,
                            engine,
                            evidence,
                            estimates,
                        )
                        .map_err(|error| error.to_string())?;
                        let heuristic = ritl_transform::evaluate_strategy_heuristic_space(
                            label,
                            &ranking,
                            &heuristic_policy,
                            &proposal,
                        )
                        .map_err(|error| error.to_string())?;
                        ritl_transform::audit_strategy_heuristic_space(
                            &heuristic,
                            &ranking,
                            &heuristic_policy,
                            &proposal,
                            &pareto,
                            &ranking_policy,
                            empirical_catalog.as_ref(),
                            &io_space,
                            &pareto_policy,
                            &feasibility,
                            &io_policy,
                            &candidates,
                            &feasibility_policy,
                            &choices,
                            execution,
                            &materialization,
                            &dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        println!(
                            "{}",
                            ritl_transform::dump_strategy_heuristic_space(&heuristic)
                        );
                    } else {
                        println!("{}", ritl_transform::dump_strategy_ranking_space(&ranking));
                    }
                } else {
                    println!("{}", ritl_transform::dump_strategy_pareto_space(&pareto));
                }
            }
            Ok(())
        }
        "onnx-runtime-binding" => {
            validate_options(&options, &["--execution", "--model", "--name", "--format"])?;
            let execution_name = required_option(&options, "--execution")?;
            let model_path = Path::new(required_option(&options, "--model")?);
            let label = optional_option(&options, "--name")?.unwrap_or("ONNX Runtime binding");
            let format = optional_option(&options, "--format")?.unwrap_or("text");
            if !matches!(format, "text" | "json") {
                return Err("--format must be text or json".to_owned());
            }
            let model_bytes = fs::read(model_path).map_err(|error| {
                format!(
                    "failed to read ONNX model `{}`: {error}",
                    model_path.display()
                )
            })?;
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            let executions =
                ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
            let execution = executions
                .graphs
                .iter()
                .find(|graph| graph.name == execution_name)
                .ok_or_else(|| format!("unknown execution `{execution_name}`"))?;
            let binding = ritl_backend_onnx::bind_execution_to_onnx(label, execution, &model_bytes)
                .map_err(|error| error.to_string())?;
            if format == "json" {
                println!(
                    "{{\"binding_id\":\"{}\",\"execution_fingerprint\":\"{}\",\"model_sha256\":\"{}\",\"model_byte_len\":{}}}",
                    binding.id(),
                    binding.execution_fingerprint(),
                    binding.model_sha256(),
                    binding.model_byte_len()
                );
            } else {
                println!("{}", ritl_backend_onnx::dump_onnx_runtime_binding(&binding));
            }
            Ok(())
        }
        "onnx-runtime-import-benchmark" => {
            validate_options(
                &options,
                &[
                    "--execution",
                    "--model",
                    "--report",
                    "--binding-name",
                    "--name",
                ],
            )?;
            let execution_name = required_option(&options, "--execution")?;
            let model_path = Path::new(required_option(&options, "--model")?);
            let report_path = Path::new(required_option(&options, "--report")?);
            let label = optional_option(&options, "--name")?.unwrap_or("ONNX Runtime benchmark");
            let binding_label =
                optional_option(&options, "--binding-name")?.unwrap_or("ONNX Runtime binding");
            let model_bytes = fs::read(model_path).map_err(|error| {
                format!(
                    "failed to read ONNX model `{}`: {error}",
                    model_path.display()
                )
            })?;
            let report_bytes = fs::read(report_path).map_err(|error| {
                format!(
                    "failed to read ONNX Runtime report `{}`: {error}",
                    report_path.display()
                )
            })?;
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            let executions =
                ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
            let execution = executions
                .graphs
                .iter()
                .find(|graph| graph.name == execution_name)
                .ok_or_else(|| format!("unknown execution `{execution_name}`"))?;
            let binding =
                ritl_backend_onnx::bind_execution_to_onnx(binding_label, execution, &model_bytes)
                    .map_err(|error| error.to_string())?;
            let report = ritl_backend_onnx::import_onnx_runtime_benchmark_report(
                label,
                &binding,
                &report_bytes,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_benchmark_report(
                &report,
                &binding,
                execution,
                &model_bytes,
                &report_bytes,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_backend_onnx::dump_onnx_runtime_benchmark_report(&report)
            );
            Ok(())
        }
        "onnx-runtime-strategy-binding" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--fuse",
                    "--step-name",
                    "--model",
                    "--name",
                    "--format",
                    "--max-fiber-visits",
                    "--max-memory-states",
                ],
            )?;
            let model_path = Path::new(required_option(&options, "--model")?);
            let model_bytes = fs::read(model_path).map_err(|error| {
                format!(
                    "failed to read ONNX strategy model `{}`: {error}",
                    model_path.display()
                )
            })?;
            let label = optional_option(&options, "--name")?
                .unwrap_or("ONNX Runtime fusion strategy binding");
            let format = optional_option(&options, "--format")?.unwrap_or("text");
            if !matches!(format, "text" | "json") {
                return Err("--format must be text or json".to_owned());
            }
            let built = construct_fusion_strategy(
                &file,
                &options,
                optional_option(&options, "--step-name")?.unwrap_or("fuse feature conv relu"),
            )?;
            let binding = ritl_backend_onnx::bind_fusion_strategy_to_onnx(
                label,
                &built.source_execution,
                &built.step,
                &model_bytes,
            )
            .map_err(|error| error.to_string())?;
            if format == "json" {
                println!(
                    "{{\"binding_id\":\"{}\",\"strategy_step_id\":\"{}\",\"execution_fingerprint\":\"{}\",\"model_sha256\":\"{}\",\"model_byte_len\":{}}}",
                    binding.id(),
                    binding.strategy_step(),
                    binding.realized_execution_fingerprint(),
                    binding.model_sha256(),
                    binding.model_byte_len()
                );
            } else {
                println!(
                    "{}",
                    ritl_backend_onnx::dump_onnx_runtime_strategy_binding(&binding)
                );
            }
            Ok(())
        }
        "onnx-runtime-import-strategy-benchmark" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--fuse",
                    "--step-name",
                    "--model",
                    "--report",
                    "--binding-name",
                    "--name",
                    "--max-fiber-visits",
                    "--max-memory-states",
                ],
            )?;
            let model_path = Path::new(required_option(&options, "--model")?);
            let report_path = Path::new(required_option(&options, "--report")?);
            let model_bytes = fs::read(model_path).map_err(|error| {
                format!(
                    "failed to read ONNX strategy model `{}`: {error}",
                    model_path.display()
                )
            })?;
            let report_bytes = fs::read(report_path).map_err(|error| {
                format!(
                    "failed to read ONNX strategy report `{}`: {error}",
                    report_path.display()
                )
            })?;
            let step_name =
                optional_option(&options, "--step-name")?.unwrap_or("fuse feature conv relu");
            let built = construct_fusion_strategy(&file, &options, step_name)?;
            let binding_label = optional_option(&options, "--binding-name")?
                .unwrap_or("ONNX Runtime fusion strategy binding");
            let report_label = optional_option(&options, "--name")?
                .unwrap_or("ONNX Runtime fusion strategy benchmark");
            let binding = ritl_backend_onnx::bind_fusion_strategy_to_onnx(
                binding_label,
                &built.source_execution,
                &built.step,
                &model_bytes,
            )
            .map_err(|error| error.to_string())?;
            let report = ritl_backend_onnx::import_onnx_runtime_strategy_benchmark_report(
                report_label,
                &binding,
                &report_bytes,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_strategy_benchmark_report(
                &report,
                &binding,
                &built.source_execution,
                &built.step,
                &model_bytes,
                &report_bytes,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_backend_onnx::dump_onnx_runtime_benchmark_report(&report)
            );
            Ok(())
        }
        "onnx-runtime-strategy-campaign" => {
            validate_options(
                &options,
                &[
                    "--execution",
                    "--baseline-model",
                    "--baseline-report",
                    "--baseline-binding-name",
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--fuse",
                    "--step-name",
                    "--strategy-model",
                    "--strategy-report",
                    "--strategy-binding-name",
                    "--name",
                    "--max-fiber-visits",
                    "--max-memory-states",
                ],
            )?;
            let campaign_label =
                optional_option(&options, "--name")?.unwrap_or("ONNX Runtime strategy campaign");
            let execution_name = required_option(&options, "--execution")?;
            let baseline_model_path = Path::new(required_option(&options, "--baseline-model")?);
            let baseline_report_path = Path::new(required_option(&options, "--baseline-report")?);
            let baseline_model_bytes = fs::read(baseline_model_path).map_err(|error| {
                format!(
                    "failed to read baseline ONNX model `{}`: {error}",
                    baseline_model_path.display()
                )
            })?;
            let baseline_report_bytes = fs::read(baseline_report_path).map_err(|error| {
                format!(
                    "failed to read baseline ONNX report `{}`: {error}",
                    baseline_report_path.display()
                )
            })?;
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            let executions =
                ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
            let baseline_execution = executions
                .graphs
                .iter()
                .find(|graph| graph.name == execution_name)
                .ok_or_else(|| format!("unknown execution `{execution_name}`"))?;
            let baseline_binding_label = optional_option(&options, "--baseline-binding-name")?
                .unwrap_or("ONNX Runtime binding");
            let baseline_binding = ritl_backend_onnx::bind_execution_to_onnx(
                baseline_binding_label,
                baseline_execution,
                &baseline_model_bytes,
            )
            .map_err(|error| error.to_string())?;
            let baseline_report_label = format!("{campaign_label} baseline");
            let baseline_report = ritl_backend_onnx::import_onnx_runtime_benchmark_report(
                &baseline_report_label,
                &baseline_binding,
                &baseline_report_bytes,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_benchmark_report(
                &baseline_report,
                &baseline_binding,
                baseline_execution,
                &baseline_model_bytes,
                &baseline_report_bytes,
            )
            .map_err(|error| error.to_string())?;

            let step_name =
                optional_option(&options, "--step-name")?.unwrap_or("fuse feature conv relu");
            let built = construct_fusion_strategy(&file, &options, step_name)?;
            let strategy_model_path = Path::new(required_option(&options, "--strategy-model")?);
            let strategy_report_path = Path::new(required_option(&options, "--strategy-report")?);
            let strategy_model_bytes = fs::read(strategy_model_path).map_err(|error| {
                format!(
                    "failed to read strategy ONNX model `{}`: {error}",
                    strategy_model_path.display()
                )
            })?;
            let strategy_report_bytes = fs::read(strategy_report_path).map_err(|error| {
                format!(
                    "failed to read strategy ONNX report `{}`: {error}",
                    strategy_report_path.display()
                )
            })?;
            let strategy_binding_label = optional_option(&options, "--strategy-binding-name")?
                .unwrap_or("ONNX Runtime fusion strategy binding");
            let strategy_binding = ritl_backend_onnx::bind_fusion_strategy_to_onnx(
                strategy_binding_label,
                &built.source_execution,
                &built.step,
                &strategy_model_bytes,
            )
            .map_err(|error| error.to_string())?;
            let strategy_report_label = format!("{campaign_label} fusion strategy");
            let strategy_report = ritl_backend_onnx::import_onnx_runtime_strategy_benchmark_report(
                &strategy_report_label,
                &strategy_binding,
                &strategy_report_bytes,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_strategy_benchmark_report(
                &strategy_report,
                &strategy_binding,
                &built.source_execution,
                &built.step,
                &strategy_model_bytes,
                &strategy_report_bytes,
            )
            .map_err(|error| error.to_string())?;
            let candidates = [
                ritl_backend_onnx::OnnxRuntimeCampaignCandidate {
                    subject: ritl_backend_onnx::OnnxRuntimeMeasuredSubject::BaselineExecution(
                        &baseline_binding,
                    ),
                    report: &baseline_report,
                },
                ritl_backend_onnx::OnnxRuntimeCampaignCandidate {
                    subject: ritl_backend_onnx::OnnxRuntimeMeasuredSubject::FusionStrategy(
                        &strategy_binding,
                    ),
                    report: &strategy_report,
                },
            ];
            let campaign = ritl_backend_onnx::build_onnx_runtime_strategy_campaign(
                campaign_label,
                &candidates,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_strategy_campaign(&campaign, &candidates)
                .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_backend_onnx::dump_onnx_runtime_strategy_campaign(&campaign)
            );
            Ok(())
        }
        "onnx-runtime-r3-catalog" => {
            validate_options(
                &options,
                &[
                    "--execution",
                    "--baseline-model",
                    "--baseline-report",
                    "--baseline-binding-name",
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--fuse",
                    "--step-name",
                    "--strategy-model",
                    "--strategy-report",
                    "--strategy-binding-name",
                    "--name",
                    "--tile-counts",
                    "--max-choices",
                    "--max-fiber-visits",
                    "--max-memory-states",
                    "--sequential-logical-capacity-bytes",
                    "--io-fast-capacity-bytes",
                    "--io-max-states",
                    "--io-max-orders",
                ],
            )?;
            let label =
                optional_option(&options, "--name")?.unwrap_or("ONNX Runtime R3 empirical bridge");
            let execution_name = required_option(&options, "--execution")?;
            let baseline_model_path = Path::new(required_option(&options, "--baseline-model")?);
            let baseline_report_path = Path::new(required_option(&options, "--baseline-report")?);
            let baseline_model_bytes = fs::read(baseline_model_path).map_err(|error| {
                format!(
                    "failed to read baseline ONNX model `{}`: {error}",
                    baseline_model_path.display()
                )
            })?;
            let baseline_report_bytes = fs::read(baseline_report_path).map_err(|error| {
                format!(
                    "failed to read baseline ONNX report `{}`: {error}",
                    baseline_report_path.display()
                )
            })?;
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            let executions =
                ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
            let baseline_execution = executions
                .graphs
                .iter()
                .find(|graph| graph.name == execution_name)
                .ok_or_else(|| format!("unknown execution `{execution_name}`"))?;
            let baseline_binding_label = optional_option(&options, "--baseline-binding-name")?
                .unwrap_or("ONNX Runtime binding");
            let baseline_binding = ritl_backend_onnx::bind_execution_to_onnx(
                baseline_binding_label,
                baseline_execution,
                &baseline_model_bytes,
            )
            .map_err(|error| error.to_string())?;
            let baseline_report = ritl_backend_onnx::import_onnx_runtime_benchmark_report(
                &format!("{label} baseline"),
                &baseline_binding,
                &baseline_report_bytes,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_benchmark_report(
                &baseline_report,
                &baseline_binding,
                baseline_execution,
                &baseline_model_bytes,
                &baseline_report_bytes,
            )
            .map_err(|error| error.to_string())?;

            let step_name = required_option(&options, "--step-name")?;
            let built = construct_fusion_strategy(&file, &options, step_name)?;
            let strategy_model_path = Path::new(required_option(&options, "--strategy-model")?);
            let strategy_report_path = Path::new(required_option(&options, "--strategy-report")?);
            let strategy_model_bytes = fs::read(strategy_model_path).map_err(|error| {
                format!(
                    "failed to read strategy ONNX model `{}`: {error}",
                    strategy_model_path.display()
                )
            })?;
            let strategy_report_bytes = fs::read(strategy_report_path).map_err(|error| {
                format!(
                    "failed to read strategy ONNX report `{}`: {error}",
                    strategy_report_path.display()
                )
            })?;
            let strategy_binding_label = optional_option(&options, "--strategy-binding-name")?
                .unwrap_or("ONNX Runtime fusion strategy binding");
            let strategy_binding = ritl_backend_onnx::bind_fusion_strategy_to_onnx(
                strategy_binding_label,
                &built.source_execution,
                &built.step,
                &strategy_model_bytes,
            )
            .map_err(|error| error.to_string())?;
            let strategy_report = ritl_backend_onnx::import_onnx_runtime_strategy_benchmark_report(
                &format!("{label} fusion strategy"),
                &strategy_binding,
                &strategy_report_bytes,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_strategy_benchmark_report(
                &strategy_report,
                &strategy_binding,
                &built.source_execution,
                &built.step,
                &strategy_model_bytes,
                &strategy_report_bytes,
            )
            .map_err(|error| error.to_string())?;
            let measured = [
                ritl_backend_onnx::OnnxRuntimeCampaignCandidate {
                    subject: ritl_backend_onnx::OnnxRuntimeMeasuredSubject::BaselineExecution(
                        &baseline_binding,
                    ),
                    report: &baseline_report,
                },
                ritl_backend_onnx::OnnxRuntimeCampaignCandidate {
                    subject: ritl_backend_onnx::OnnxRuntimeMeasuredSubject::FusionStrategy(
                        &strategy_binding,
                    ),
                    report: &strategy_report,
                },
            ];
            let campaign = ritl_backend_onnx::build_onnx_runtime_strategy_campaign(
                &format!("{label} campaign"),
                &measured,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_strategy_campaign(&campaign, &measured)
                .map_err(|error| error.to_string())?;
            let pareto = construct_strategy_pareto_space(&file, &options, label)?;
            let bridge = ritl_backend_onnx::build_onnx_runtime_r3_empirical_bridge(
                label, &campaign, &measured, &pareto,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_onnx::audit_onnx_runtime_r3_empirical_bridge(
                &bridge, &campaign, &measured, &pareto,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_backend_onnx::dump_onnx_runtime_r3_empirical_bridge(&bridge)
            );
            Ok(())
        }
        "triton-registry" => {
            validate_options(
                &options,
                &[
                    "--claim",
                    "--actions",
                    "--module",
                    "--entry",
                    "--source-sha256",
                    "--name",
                ],
            )?;
            let claim_name = required_option(&options, "--claim")?;
            let action_names = required_option(&options, "--actions")?
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>();
            if action_names.is_empty() {
                return Err("--actions must name at least one action".to_owned());
            }
            let module = required_option(&options, "--module")?;
            let entry_point = required_option(&options, "--entry")?;
            let source_commitment =
                ritl_hash::Digest::from_hex(required_option(&options, "--source-sha256")?)
                    .map_err(|error| format!("invalid --source-sha256: {error}"))?;
            let label = optional_option(&options, "--name")?.unwrap_or("Triton registry");
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            let executions =
                ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
            let base_dir = Path::new(&path).parent().unwrap_or_else(|| Path::new("."));
            let result = ritl_proof::check_all_certifications_with_artifacts(
                &hir,
                &semantics,
                &executions,
                base_dir,
            )
            .into_iter()
            .find(|(name, _)| name == claim_name)
            .ok_or_else(|| format!("unknown certification claim `{claim_name}`"))?
            .1;
            let certificate = match result {
                CertificationResult::Proved(certificate) => certificate,
                CertificationResult::DisprovedWithSafetyCounterexample(_) => {
                    return Err(format!(
                        "certification claim `{claim_name}` is disproved by safety"
                    ));
                }
                CertificationResult::Open(open) => {
                    return Err(format!(
                        "certification claim `{claim_name}` is open: {}",
                        open.reason
                    ));
                }
                CertificationResult::IllFormed(message) => {
                    return Err(format!(
                        "certification claim `{claim_name}` is ill-formed: {message}"
                    ));
                }
            };
            let execution = executions
                .graph(certificate.execution)
                .ok_or_else(|| "certified execution graph is missing".to_owned())?;
            let mut action_ids = Vec::with_capacity(action_names.len());
            for action_name in action_names {
                let action = execution
                    .actions
                    .iter()
                    .find(|action| action.name == action_name)
                    .ok_or_else(|| format!("unknown action `{action_name}`"))?;
                action_ids.push(action.id);
            }
            let target = ritl_backend_triton::define_triton_target(action_ids)
                .map_err(|error| error.to_string())?;
            let implementation = ritl_backend_triton::define_triton_implementation(
                &format!("{label} implementation"),
                module,
                entry_point,
                source_commitment,
            )
            .map_err(|error| error.to_string())?;
            let binding = ritl_backend_triton::bind_triton_implementation(
                &format!("{label} binding"),
                execution,
                &certificate,
                target,
                &implementation,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_triton::audit_triton_binding(&binding, execution, &certificate)
                .map_err(|error| error.to_string())?;
            let registry = ritl_backend_triton::build_triton_registry(label, &[binding])
                .map_err(|error| error.to_string())?;
            ritl_backend_triton::audit_triton_registry(&registry)
                .map_err(|error| error.to_string())?;
            println!("{}", ritl_backend_triton::dump_triton_registry(&registry));
            Ok(())
        }
        "triton-lower-tiled-add" => {
            validate_options(
                &options,
                &[
                    "--claim",
                    "--actions",
                    "--module",
                    "--entry",
                    "--block-size",
                    "--num-warps",
                    "--format",
                    "--output",
                    "--name",
                ],
            )?;
            let claim_name = required_option(&options, "--claim")?;
            let action_names = required_option(&options, "--actions")?
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>();
            if action_names.is_empty() {
                return Err("--actions must name at least one action".to_owned());
            }
            let module = required_option(&options, "--module")?;
            let entry_point = required_option(&options, "--entry")?;
            let block_size = optional_option(&options, "--block-size")?
                .unwrap_or("256")
                .parse::<u32>()
                .map_err(|_| "--block-size must be a u32 integer".to_owned())?;
            let num_warps = optional_option(&options, "--num-warps")?
                .unwrap_or("4")
                .parse::<u32>()
                .map_err(|_| "--num-warps must be a u32 integer".to_owned())?;
            let format = optional_option(&options, "--format")?.unwrap_or("summary");
            if !matches!(format, "summary" | "source" | "raw-source") {
                return Err("--format must be summary, source, or raw-source".to_owned());
            }
            let output_path = optional_option(&options, "--output")?;
            if output_path.is_some() && format != "raw-source" {
                return Err("--output requires --format raw-source".to_owned());
            }
            let label = optional_option(&options, "--name")?.unwrap_or("Triton tiled add");
            let (execution, certificate, lowering) = construct_tiled_add_lowering(
                &file,
                &path,
                &TiledAddLoweringRequest {
                    claim_name,
                    action_names: &action_names,
                    module,
                    entry_point,
                    block_size,
                    num_warps,
                    label,
                },
            )?;
            ritl_backend_triton::audit_triton_tile_add_lowering(
                &lowering,
                &execution,
                &certificate,
            )
            .map_err(|error| error.to_string())?;
            if format == "raw-source" {
                if let Some(output_path) = output_path {
                    fs::write(output_path, lowering.source().text().as_bytes()).map_err(
                        |error| {
                            format!("failed to write generated source `{output_path}`: {error}")
                        },
                    )?;
                    println!(
                        "wrote {} bytes to {output_path}; sha256={}",
                        lowering.source().text().len(),
                        lowering.source().source_sha256()
                    );
                } else {
                    print!("{}", lowering.source().text());
                }
            } else {
                println!(
                    "{}",
                    ritl_backend_triton::dump_triton_tile_add_lowering(
                        &lowering,
                        format == "source"
                    )
                );
            }
            Ok(())
        }
        "triton-import-compiler-report" => {
            validate_options(
                &options,
                &[
                    "--claim",
                    "--actions",
                    "--module",
                    "--entry",
                    "--block-size",
                    "--num-warps",
                    "--report",
                    "--name",
                ],
            )?;
            let claim_name = required_option(&options, "--claim")?;
            let action_names = required_option(&options, "--actions")?
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>();
            if action_names.is_empty() {
                return Err("--actions must name at least one action".to_owned());
            }
            let module = required_option(&options, "--module")?;
            let entry_point = required_option(&options, "--entry")?;
            let block_size = optional_option(&options, "--block-size")?
                .unwrap_or("256")
                .parse::<u32>()
                .map_err(|_| "--block-size must be a u32 integer".to_owned())?;
            let num_warps = optional_option(&options, "--num-warps")?
                .unwrap_or("4")
                .parse::<u32>()
                .map_err(|_| "--num-warps must be a u32 integer".to_owned())?;
            let report_path = Path::new(required_option(&options, "--report")?);
            let label = optional_option(&options, "--name")?.unwrap_or("Triton compiler report");
            let (execution, certificate, lowering) = construct_tiled_add_lowering(
                &file,
                &path,
                &TiledAddLoweringRequest {
                    claim_name,
                    action_names: &action_names,
                    module,
                    entry_point,
                    block_size,
                    num_warps,
                    label,
                },
            )?;
            let loaded = load_triton_compiler_report(report_path, label, &lowering)?;
            ritl_backend_triton::audit_triton_compiler_report(
                &loaded.report,
                &lowering,
                &execution,
                &certificate,
                &loaded.bytes,
                &loaded.payloads,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_backend_triton::dump_triton_compiler_report(&loaded.report)
            );
            Ok(())
        }
        "triton-import-benchmark-report" => {
            validate_options(
                &options,
                &[
                    "--claim",
                    "--actions",
                    "--module",
                    "--entry",
                    "--block-size",
                    "--num-warps",
                    "--compiler-report",
                    "--benchmark-report",
                    "--name",
                ],
            )?;
            let claim_name = required_option(&options, "--claim")?;
            let action_names = required_option(&options, "--actions")?
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>();
            if action_names.is_empty() {
                return Err("--actions must name at least one action".to_owned());
            }
            let module = required_option(&options, "--module")?;
            let entry_point = required_option(&options, "--entry")?;
            let block_size = optional_option(&options, "--block-size")?
                .unwrap_or("256")
                .parse::<u32>()
                .map_err(|_| "--block-size must be a u32 integer".to_owned())?;
            let num_warps = optional_option(&options, "--num-warps")?
                .unwrap_or("4")
                .parse::<u32>()
                .map_err(|_| "--num-warps must be a u32 integer".to_owned())?;
            let compiler_report_path = Path::new(required_option(&options, "--compiler-report")?);
            let benchmark_report_path = Path::new(required_option(&options, "--benchmark-report")?);
            let label = optional_option(&options, "--name")?.unwrap_or("Triton benchmark report");
            let (execution, certificate, lowering) = construct_tiled_add_lowering(
                &file,
                &path,
                &TiledAddLoweringRequest {
                    claim_name,
                    action_names: &action_names,
                    module,
                    entry_point,
                    block_size,
                    num_warps,
                    label,
                },
            )?;
            let loaded = load_triton_compiler_report(compiler_report_path, label, &lowering)?;
            let benchmark_bytes = fs::read(benchmark_report_path).map_err(|error| {
                format!(
                    "failed to read benchmark report `{}`: {error}",
                    benchmark_report_path.display()
                )
            })?;
            let report = ritl_backend_triton::import_triton_benchmark_report(
                label,
                &loaded.report,
                &lowering,
                &benchmark_bytes,
            )
            .map_err(|error| error.to_string())?;
            ritl_backend_triton::audit_triton_benchmark_report(
                &report,
                &loaded.report,
                &lowering,
                ritl_backend_triton::TritonBenchmarkAuditInputs {
                    execution: &execution,
                    certificate: &certificate,
                    compiler_report_bytes: &loaded.bytes,
                    compiler_payloads: &loaded.payloads,
                    benchmark_report_bytes: &benchmark_bytes,
                },
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_backend_triton::dump_triton_benchmark_report(&report)
            );
            Ok(())
        }
        "triton-benchmark-campaign" => {
            validate_options(
                &options,
                &[
                    "--claim",
                    "--actions",
                    "--module",
                    "--entry",
                    "--num-warps",
                    "--a-block-size",
                    "--a-compiler-report",
                    "--a-benchmark-report",
                    "--b-block-size",
                    "--b-compiler-report",
                    "--b-benchmark-report",
                    "--name",
                    "--campaign-name",
                ],
            )?;
            let claim_name = required_option(&options, "--claim")?;
            let action_names = required_option(&options, "--actions")?
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>();
            if action_names.is_empty() {
                return Err("--actions must name at least one action".to_owned());
            }
            let module = required_option(&options, "--module")?;
            let entry_point = required_option(&options, "--entry")?;
            let num_warps = optional_option(&options, "--num-warps")?
                .unwrap_or("4")
                .parse::<u32>()
                .map_err(|_| "--num-warps must be a u32 integer".to_owned())?;
            let a_block_size = required_option(&options, "--a-block-size")?
                .parse::<u32>()
                .map_err(|_| "--a-block-size must be a u32 integer".to_owned())?;
            let b_block_size = required_option(&options, "--b-block-size")?
                .parse::<u32>()
                .map_err(|_| "--b-block-size must be a u32 integer".to_owned())?;
            let lowering_label = optional_option(&options, "--name")?
                .unwrap_or("Triton benchmark campaign candidate");
            let campaign_label = optional_option(&options, "--campaign-name")?
                .unwrap_or("Triton benchmark campaign");

            let (a_execution, a_certificate, a_lowering) = construct_tiled_add_lowering(
                &file,
                &path,
                &TiledAddLoweringRequest {
                    claim_name,
                    action_names: &action_names,
                    module,
                    entry_point,
                    block_size: a_block_size,
                    num_warps,
                    label: lowering_label,
                },
            )?;
            let a_compiler = load_triton_compiler_report(
                Path::new(required_option(&options, "--a-compiler-report")?),
                lowering_label,
                &a_lowering,
            )?;
            let a_benchmark = load_and_audit_triton_benchmark_report(
                Path::new(required_option(&options, "--a-benchmark-report")?),
                lowering_label,
                &a_compiler,
                &a_lowering,
                &a_execution,
                &a_certificate,
            )?;

            let (b_execution, b_certificate, b_lowering) = construct_tiled_add_lowering(
                &file,
                &path,
                &TiledAddLoweringRequest {
                    claim_name,
                    action_names: &action_names,
                    module,
                    entry_point,
                    block_size: b_block_size,
                    num_warps,
                    label: lowering_label,
                },
            )?;
            let b_compiler = load_triton_compiler_report(
                Path::new(required_option(&options, "--b-compiler-report")?),
                lowering_label,
                &b_lowering,
            )?;
            let b_benchmark = load_and_audit_triton_benchmark_report(
                Path::new(required_option(&options, "--b-benchmark-report")?),
                lowering_label,
                &b_compiler,
                &b_lowering,
                &b_execution,
                &b_certificate,
            )?;

            let candidates = [
                ritl_backend_triton::TritonCampaignCandidate {
                    compiler_report: &a_compiler.report,
                    benchmark_report: &a_benchmark,
                },
                ritl_backend_triton::TritonCampaignCandidate {
                    compiler_report: &b_compiler.report,
                    benchmark_report: &b_benchmark,
                },
            ];
            let campaign =
                ritl_backend_triton::build_triton_benchmark_campaign(campaign_label, &candidates)
                    .map_err(|error| error.to_string())?;
            ritl_backend_triton::audit_triton_benchmark_campaign(&campaign, &candidates)
                .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_backend_triton::dump_triton_benchmark_campaign(&campaign)
            );
            Ok(())
        }
        "dataflow-rewrite" => {
            validate_options(
                &options,
                &["--plan", "--geometry", "--declaration", "--fuse", "--name"],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let fuse = required_option(&options, "--fuse")?;
            let parts = fuse.split(':').collect::<Vec<_>>();
            let [predecessor_name, successor_name, intermediate_name] = parts.as_slice() else {
                return Err("--fuse must be <predecessor>:<successor>:<intermediate>".to_owned());
            };
            let predecessor = dataflow
                .actions
                .iter()
                .find(|action| action.name == *predecessor_name)
                .map(|action| action.id)
                .ok_or_else(|| format!("unknown predecessor action `{predecessor_name}`"))?;
            let successor = dataflow
                .actions
                .iter()
                .find(|action| action.name == *successor_name)
                .map(|action| action.id)
                .ok_or_else(|| format!("unknown successor action `{successor_name}`"))?;
            let intermediate = dataflow
                .containers
                .iter()
                .find(|container| container.name == *intermediate_name)
                .map(|container| container.id)
                .ok_or_else(|| format!("unknown intermediate `{intermediate_name}`"))?;
            let transaction_name =
                optional_option(&options, "--name")?.unwrap_or("fusion proposal");
            let transaction = ritl_transform::propose_fusion_transaction(
                transaction_name,
                &dataflow,
                predecessor,
                successor,
                intermediate,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_rewrite_transaction(&transaction, &dataflow)
                .map_err(|error| error.to_string())?;
            println!("{}", ritl_transform::dump_rewrite_transaction(&transaction));
            Ok(())
        }
        "fusion-candidate" => {
            validate_options(
                &options,
                &["--plan", "--geometry", "--declaration", "--fuse", "--name"],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let (_hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let execution = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let (predecessor, successor, intermediate) =
                resolve_fusion_selection(&dataflow, required_option(&options, "--fuse")?)?;
            let transaction_name =
                optional_option(&options, "--name")?.unwrap_or("fusion candidate");
            let transaction = ritl_transform::propose_fusion_transaction(
                transaction_name,
                &dataflow,
                predecessor,
                successor,
                intermediate,
            )
            .map_err(|error| error.to_string())?;
            let target = semantics
                .graph(execution.target)
                .ok_or_else(|| "fusion semantic target is missing".to_owned())?;
            let candidate = ritl_transform::apply_conv2d_relu_fusion(
                &transaction,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_applied_fusion_candidate(
                &candidate,
                &transaction,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_transform::dump_applied_fusion_candidate(&candidate)
            );
            Ok(())
        }
        "fusion-resources" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--fuse",
                    "--name",
                    "--max-fiber-visits",
                    "--max-memory-states",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let (_hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let execution = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let (predecessor, successor, intermediate) =
                resolve_fusion_selection(&dataflow, required_option(&options, "--fuse")?)?;
            let transaction_name =
                optional_option(&options, "--name")?.unwrap_or("fusion resources");
            let transaction = ritl_transform::propose_fusion_transaction(
                transaction_name,
                &dataflow,
                predecessor,
                successor,
                intermediate,
            )
            .map_err(|error| error.to_string())?;
            let target = semantics
                .graph(execution.target)
                .ok_or_else(|| "fusion semantic target is missing".to_owned())?;
            let candidate = ritl_transform::apply_conv2d_relu_fusion(
                &transaction,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            let max_fiber_visits = optional_option(&options, "--max-fiber-visits")?
                .map_or(Ok(1_000_000_u128), |value| {
                    parse_positive_u128(value, "--max-fiber-visits")
                })?;
            let max_memory_states = optional_option(&options, "--max-memory-states")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-memory-states must be a positive integer".to_owned())
                },
            )?;
            let resources = ritl_transform::rebuild_fusion_machine_open_resources(
                &candidate,
                &transaction,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_fusion_machine_open_resources(
                &resources,
                &candidate,
                &transaction,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_transform::dump_fusion_machine_open_resources(&resources)
            );
            Ok(())
        }
        "strategy-step" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--fuse",
                    "--name",
                    "--max-fiber-visits",
                    "--max-memory-states",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let (_hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let execution = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let (predecessor, successor, intermediate) =
                resolve_fusion_selection(&dataflow, required_option(&options, "--fuse")?)?;
            let step_name = optional_option(&options, "--name")?.unwrap_or("fusion strategy step");
            let transaction = ritl_transform::propose_fusion_transaction(
                step_name,
                &dataflow,
                predecessor,
                successor,
                intermediate,
            )
            .map_err(|error| error.to_string())?;
            let target = semantics
                .graph(execution.target)
                .ok_or_else(|| "fusion semantic target is missing".to_owned())?;
            let candidate = ritl_transform::apply_conv2d_relu_fusion(
                &transaction,
                execution,
                &materialization,
                &dataflow,
                target,
            )
            .map_err(|error| error.to_string())?;
            let max_fiber_visits = optional_option(&options, "--max-fiber-visits")?
                .map_or(Ok(1_000_000_u128), |value| {
                    parse_positive_u128(value, "--max-fiber-visits")
                })?;
            let max_memory_states = optional_option(&options, "--max-memory-states")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-memory-states must be a positive integer".to_owned())
                },
            )?;
            let resources = ritl_transform::rebuild_fusion_machine_open_resources(
                &candidate,
                &transaction,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            let step = ritl_transform::compose_fusion_strategy_step(
                step_name,
                &transaction,
                &candidate,
                &resources,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            ritl_transform::audit_fusion_strategy_step(
                &step,
                execution,
                &materialization,
                &dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            println!("{}", ritl_transform::dump_fusion_strategy_step(&step));
            Ok(())
        }
        "strategy-pipeline" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--geometry",
                    "--declaration",
                    "--fusions",
                    "--steps",
                    "--name",
                    "--max-fiber-visits",
                    "--max-memory-states",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let geometry = optional_option(&options, "--geometry")?.unwrap_or("whole");
            let declaration_name = optional_option(&options, "--declaration")?;
            let pipeline_name =
                optional_option(&options, "--name")?.unwrap_or("fusion strategy pipeline");
            let fusion_specs = optional_option(&options, "--fusions")?;
            let heterogeneous_specs = optional_option(&options, "--steps")?;
            let step_specs = match (fusion_specs, heterogeneous_specs) {
                (Some(_), Some(_)) => {
                    return Err("use either --fusions or --steps, not both".to_owned())
                }
                (Some(specs), None) => specs
                    .split(';')
                    .filter(|spec| !spec.trim().is_empty())
                    .map(|spec| format!("fuse:{spec}"))
                    .collect::<Vec<_>>(),
                (None, Some(specs)) => specs
                    .split(';')
                    .filter(|spec| !spec.trim().is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
                (None, None) => {
                    return Err("strategy-pipeline requires --fusions or --steps".to_owned())
                }
            };
            if step_specs.is_empty() {
                return Err("strategy pipeline must contain at least one step".to_owned());
            }
            let (_hir, semantics, executions, initial_materialization) =
                build_materialization(&file, plan_name)?;
            let initial_execution = executions
                .graph(initial_materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?
                .clone();
            let initial_dataflow = build_dataflow(&file, plan_name, geometry, declaration_name)?;
            let target = semantics
                .graph(initial_execution.target)
                .ok_or_else(|| "fusion semantic target is missing".to_owned())?;
            let max_fiber_visits = optional_option(&options, "--max-fiber-visits")?
                .map_or(Ok(1_000_000_u128), |value| {
                    parse_positive_u128(value, "--max-fiber-visits")
                })?;
            let max_memory_states = optional_option(&options, "--max-memory-states")?.map_or(
                Ok(1_000_000_usize),
                |value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-memory-states must be a positive integer".to_owned())
                },
            )?;

            let mut current_execution = initial_execution.clone();
            let mut current_materialization = initial_materialization.clone();
            let mut current_dataflow = initial_dataflow.clone();
            let mut current_layout: Option<(
                ritl_transform::RewriteTransaction,
                ritl_transform::AppliedLayoutCandidate,
            )> = None;
            let mut current_placement: Option<(
                ritl_transform::RewriteTransaction,
                ritl_transform::AppliedPlacementCandidate,
            )> = None;
            let mut current_transfer: Option<(
                ritl_transform::RewriteTransaction,
                ritl_transform::AppliedTransferCandidate,
            )> = None;
            let mut current_partition: Option<(
                ritl_transform::RewriteTransaction,
                ritl_transform::AppliedPartitionTransferCandidate,
            )> = None;
            let mut current_partition_schedule: Option<(
                ritl_transform::RewriteTransaction,
                ritl_transform::AppliedPartitionScheduleCandidate,
            )> = None;
            let mut steps = Vec::with_capacity(step_specs.len());
            for (index, step_spec) in step_specs.iter().enumerate() {
                let step_name = format!("{pipeline_name} step {}", index + 1);
                let parts = step_spec.split(':').collect::<Vec<_>>();
                match parts.as_slice() {
                    ["fuse", predecessor, successor, intermediate] => {
                        let selection = format!("{predecessor}:{successor}:{intermediate}");
                        let (predecessor, successor, intermediate) =
                            resolve_fusion_selection(&current_dataflow, &selection)?;
                        let transaction = ritl_transform::propose_fusion_transaction(
                            &step_name,
                            &current_dataflow,
                            predecessor,
                            successor,
                            intermediate,
                        )
                        .map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_conv2d_relu_fusion(
                            &transaction,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let resources = ritl_transform::rebuild_fusion_machine_open_resources(
                            &candidate,
                            &transaction,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                            max_fiber_visits,
                            max_memory_states,
                        )
                        .map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_fusion_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                            max_fiber_visits,
                            max_memory_states,
                        )
                        .map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(ritl_transform::StrategyStep::Fusion(step));
                    }
                    ["tile", action_name, count] => {
                        let action = current_dataflow
                            .actions
                            .iter()
                            .find(|action| action.name == *action_name)
                            .map(|action| action.id)
                            .ok_or_else(|| format!("unknown tiled action `{action_name}`"))?;
                        let count = count
                            .parse::<u64>()
                            .ok()
                            .filter(|count| *count >= 2)
                            .ok_or_else(|| "tile count must be an integer at least 2".to_owned())?;
                        let transaction = ritl_transform::propose_add_tiling_transaction(
                            &step_name,
                            &current_dataflow,
                            action,
                            count,
                        )
                        .map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_add_tiling(
                            &transaction,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let resources = ritl_transform::rebuild_tiling_machine_open_resources(
                            &candidate,
                            &transaction,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                            max_fiber_visits,
                            max_memory_states,
                        )
                        .map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_tiling_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                            max_fiber_visits,
                            max_memory_states,
                        )
                        .map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(ritl_transform::StrategyStep::Tiling(step));
                    }
                    [
                        "remat",
                        producer_name,
                        retained_consumer_name,
                        rematerialized_consumer_name,
                        value_name,
                    ] => {
                        let resolve_action = |name: &str| {
                            current_dataflow
                                .actions
                                .iter()
                                .find(|action| action.name == name)
                                .map(|action| action.id)
                                .ok_or_else(|| format!("unknown rematerialization action `{name}`"))
                        };
                        let producer = resolve_action(producer_name)?;
                        let retained_consumer = resolve_action(retained_consumer_name)?;
                        let rematerialized_consumer =
                            resolve_action(rematerialized_consumer_name)?;
                        let value = current_dataflow
                            .containers
                            .iter()
                            .find(|container| container.name == *value_name)
                            .map(|container| container.id)
                            .ok_or_else(|| {
                                format!("unknown rematerialized value `{value_name}`")
                            })?;
                        let transaction =
                            ritl_transform::propose_rematerialization_transaction(
                                &step_name,
                                &current_dataflow,
                                producer,
                                retained_consumer,
                                rematerialized_consumer,
                                value,
                            )
                            .map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_rematerialization(
                            &transaction,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let resources =
                            ritl_transform::rebuild_rematerialization_machine_open_resources(
                                &candidate,
                                &transaction,
                                &current_execution,
                                &current_materialization,
                                &current_dataflow,
                                target,
                                max_fiber_visits,
                                max_memory_states,
                            )
                            .map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_rematerialization_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                            max_fiber_visits,
                            max_memory_states,
                        )
                        .map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(ritl_transform::StrategyStep::Rematerialization(step));
                    }
                    ["layout", value_name] => {
                        let value = current_dataflow
                            .containers
                            .iter()
                            .find(|container| container.name == *value_name)
                            .map(|container| container.id)
                            .ok_or_else(|| format!("unknown layout value `{value_name}`"))?;
                        let transaction = ritl_transform::propose_transpose_layout_transaction(
                            &step_name,
                            &current_dataflow,
                            value,
                        )
                        .map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_transpose_layout(
                            &transaction,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let resources = ritl_transform::rebuild_layout_machine_open_resources(
                            &candidate,
                            &transaction,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                            max_fiber_visits,
                            max_memory_states,
                        )
                        .map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_layout_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                            max_fiber_visits,
                            max_memory_states,
                        )
                        .map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(ritl_transform::StrategyStep::Layout(step));
                        current_layout = Some((transaction, candidate));
                    }
                    ["place", value_name, capacity_bytes, offset_bytes] => {
                        let (layout_transaction, layout) = current_layout.as_ref().ok_or_else(|| {
                            "placement requires a preceding layout step".to_owned()
                        })?;
                        let value = current_dataflow
                            .containers
                            .iter()
                            .find(|container| container.name == *value_name)
                            .map(|container| container.id)
                            .ok_or_else(|| format!("unknown placed value `{value_name}`"))?;
                        let capacity_bytes = capacity_bytes
                            .parse::<u64>()
                            .ok()
                            .filter(|capacity| *capacity > 0)
                            .ok_or_else(|| {
                                "placement capacity must be a positive byte count".to_owned()
                            })?;
                        let offset_bytes = offset_bytes.parse::<u64>().map_err(|_| {
                            "placement offset must be a non-negative byte count".to_owned()
                        })?;
                        let transaction = ritl_transform::propose_placement_transaction(
                            &step_name,
                            &current_dataflow,
                            value,
                            layout.id(),
                            capacity_bytes,
                            offset_bytes,
                        )
                        .map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_placement(
                            &transaction,
                            layout_transaction,
                            layout,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let resources =
                            ritl_transform::rebuild_placement_machine_open_resources(
                                &candidate,
                                &transaction,
                                layout_transaction,
                                layout,
                                &current_execution,
                                &current_materialization,
                                &current_dataflow,
                                target,
                            )
                            .map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_placement_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(step.into());
                        current_placement = Some((transaction, candidate));
                    }
                    ["transfer", value_name, capacity_bytes, offset_bytes] => {
                        let (placement_transaction, placement) =
                            current_placement.as_ref().ok_or_else(|| {
                                "transfer requires a preceding placement step".to_owned()
                            })?;
                        let value = current_dataflow
                            .containers
                            .iter()
                            .find(|container| container.name == *value_name)
                            .map(|container| container.id)
                            .ok_or_else(|| format!("unknown transferred value `{value_name}`"))?;
                        let capacity_bytes = capacity_bytes
                            .parse::<u64>()
                            .ok()
                            .filter(|capacity| *capacity > 0)
                            .ok_or_else(|| {
                                "transfer destination capacity must be a positive byte count"
                                    .to_owned()
                            })?;
                        let offset_bytes = offset_bytes.parse::<u64>().map_err(|_| {
                            "transfer destination offset must be a non-negative byte count"
                                .to_owned()
                        })?;
                        let transaction = ritl_transform::propose_transfer_transaction(
                            &step_name,
                            &current_dataflow,
                            value,
                            placement.id(),
                            capacity_bytes,
                            offset_bytes,
                        )
                        .map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_transfer(
                            &transaction,
                            placement_transaction,
                            placement,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let resources = ritl_transform::rebuild_transfer_machine_open_resources(
                            &candidate,
                            &transaction,
                            placement_transaction,
                            placement,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_transfer_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(step.into());
                        current_transfer = Some((transaction, candidate));
                    }
                    ["schedule-transfer"] => {
                        let (transfer_transaction, transfer) = current_transfer.as_ref()
                            .ok_or_else(|| "transfer scheduling requires a preceding complete-object transfer step".to_owned())?;
                        let value = transfer.source_placement().placement().container;
                        let transaction = ritl_transform::propose_transfer_schedule_transaction(
                            &step_name,
                            &current_dataflow,
                            value,
                            transfer.id(),
                        ).map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_transfer_schedule(
                            &transaction,
                            transfer_transaction,
                            transfer,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        ).map_err(|error| error.to_string())?;
                        let resources = ritl_transform::rebuild_transfer_schedule_resources(
                            &candidate,
                            &transaction,
                            transfer_transaction,
                            transfer,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        ).map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_transfer_schedule_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            transfer_transaction,
                            transfer,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        ).map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(step.into());
                    }
                    ["schedule-partition-transfer"] => {
                        let (partition_transaction, partition) = current_partition.as_ref()
                            .ok_or_else(|| "partition scheduling requires a preceding partition-transfer step".to_owned())?;
                        let value = partition.source_placement().placement().container;
                        let transaction = ritl_transform::propose_partition_transfer_schedule_transaction(
                            &step_name, &current_dataflow, value, partition.id(),
                        ).map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_partition_transfer_schedule(
                            &transaction, partition_transaction, partition, &current_execution,
                            &current_materialization, &current_dataflow, target,
                        ).map_err(|error| error.to_string())?;
                        let resources = ritl_transform::rebuild_partition_schedule_resources(
                            &candidate, &transaction, partition_transaction, partition,
                            &current_execution, &current_materialization, &current_dataflow, target,
                        ).map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_partition_schedule_strategy_step(
                            &step_name, &transaction, &candidate, &resources,
                            partition_transaction, partition, &current_execution,
                            &current_materialization, &current_dataflow, target,
                        ).map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(step.into());
                        current_partition_schedule = Some((transaction, candidate));
                    }
                    [
                        "model-partition-service",
                        startup_numerator,
                        startup_denominator,
                        payload_bytes,
                        time_units,
                        exclusive,
                    ] => {
                        let (schedule_transaction, schedule) = current_partition_schedule.as_ref()
                            .ok_or_else(|| "partition service modeling requires a preceding schedule-partition-transfer step".to_owned())?;
                        let parse_u64 = |text: &str, role: &str| text.parse::<u64>()
                            .map_err(|_| format!("partition service {role} must be a non-negative integer"));
                        let startup_numerator = parse_u64(startup_numerator, "startup numerator")?;
                        let startup_denominator = parse_u64(startup_denominator, "startup denominator")?;
                        let payload_bytes = parse_u64(payload_bytes, "payload bytes")?;
                        let time_units = parse_u64(time_units, "time units")?;
                        let exclusive = exclusive.parse::<bool>()
                            .map_err(|_| "partition service exclusive flag must be true or false".to_owned())?;
                        let value = schedule.source_partition().source_placement().placement().container;
                        let transaction = ritl_transform::propose_partition_service_model_transaction(
                            &step_name, &current_dataflow, value, schedule.id(), startup_numerator,
                            startup_denominator, payload_bytes, time_units, exclusive,
                        ).map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_partition_service_model(
                            &transaction, schedule_transaction, schedule, &current_execution,
                            &current_materialization, &current_dataflow, target,
                        ).map_err(|error| error.to_string())?;
                        let resources = ritl_transform::rebuild_partition_service_resources(
                            &candidate, &transaction, schedule_transaction, schedule,
                            &current_execution, &current_materialization, &current_dataflow, target,
                        ).map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_partition_service_strategy_step(
                            &step_name, &transaction, &candidate, &resources,
                            schedule_transaction, schedule, &current_execution,
                            &current_materialization, &current_dataflow, target,
                        ).map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(step.into());
                    }
                    [
                        "model-calibrated-partition-service",
                        calibration_label,
                        evidence_commitment,
                        sample_count,
                        link0,
                        link1,
                    ] => {
                        let (schedule_transaction, schedule) = current_partition_schedule
                            .as_ref()
                            .ok_or_else(|| "calibrated partition service modeling requires a preceding schedule-partition-transfer step".to_owned())?;
                        steps.push(build_calibrated_partition_service_step(
                            &step_name,
                            calibration_label,
                            evidence_commitment,
                            sample_count,
                            link0,
                            link1,
                            schedule_transaction,
                            schedule,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )?);
                    }
                    [
                        "model-calibrated-partition-service-path",
                        calibration_label,
                        evidence_commitment,
                        sample_count,
                        models,
                    ] => {
                        let (schedule_transaction, schedule) = current_partition_schedule
                            .as_ref()
                            .ok_or_else(|| "calibrated partition service modeling requires a preceding schedule-partition-transfer step".to_owned())?;
                        let model_specs = models.split('|').collect::<Vec<_>>();
                        steps.push(build_calibrated_partition_service_step_from_models(
                            &step_name,
                            calibration_label,
                            evidence_commitment,
                            sample_count,
                            &model_specs,
                            schedule_transaction,
                            schedule,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )?);
                    }
                    [
                        "partition-transfer",
                        value_name,
                        partition_count,
                        relay_capacity_bytes,
                        destination_capacity_bytes,
                    ] => {
                        let (placement_transaction, placement) =
                            current_placement.as_ref().ok_or_else(|| {
                                "partitioned transfer requires a preceding placement step"
                                    .to_owned()
                            })?;
                        let value = current_dataflow
                            .containers
                            .iter()
                            .find(|container| container.name == *value_name)
                            .map(|container| container.id)
                            .ok_or_else(|| format!("unknown partitioned value `{value_name}`"))?;
                        let partition_count = partition_count
                            .parse::<u64>()
                            .ok()
                            .filter(|count| *count >= 2)
                            .ok_or_else(|| {
                                "partition count must be an integer at least 2".to_owned()
                            })?;
                        let parse_capacity = |value: &str, role: &str| {
                            value
                                .parse::<u64>()
                                .ok()
                                .filter(|capacity| *capacity > 0)
                                .ok_or_else(|| {
                                    format!(
                                        "partition {role} capacity must be a positive byte count"
                                    )
                                })
                        };
                        let relay_capacity_bytes =
                            parse_capacity(relay_capacity_bytes, "relay")?;
                        let destination_capacity_bytes =
                            parse_capacity(destination_capacity_bytes, "destination")?;
                        let transaction =
                            ritl_transform::propose_partition_transfer_transaction(
                                &step_name,
                                &current_dataflow,
                                value,
                                placement.id(),
                                partition_count,
                                relay_capacity_bytes,
                                destination_capacity_bytes,
                            )
                            .map_err(|error| error.to_string())?;
                        let candidate = ritl_transform::apply_partition_transfer(
                            &transaction,
                            placement_transaction,
                            placement,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        let resources =
                            ritl_transform::rebuild_partition_transfer_machine_open_resources(
                                &candidate,
                                &transaction,
                                placement_transaction,
                                placement,
                                &current_execution,
                                &current_materialization,
                                &current_dataflow,
                                target,
                            )
                            .map_err(|error| error.to_string())?;
                        let step = ritl_transform::compose_partition_transfer_strategy_step(
                            &step_name,
                            &transaction,
                            &candidate,
                            &resources,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )
                        .map_err(|error| error.to_string())?;
                        current_execution = candidate.execution().clone();
                        current_materialization = candidate.materialization().clone();
                        current_dataflow = candidate.dataflow().clone();
                        steps.push(step.into());
                        current_partition = Some((transaction, candidate));
                    }
                    [
                        "partition-transfer-path",
                        value_name,
                        partition_count,
                        path_label,
                        destination_capacities,
                    ] => {
                        let (placement_transaction, placement) = current_placement
                            .as_ref()
                            .ok_or_else(|| "partitioned path transfer requires a preceding placement step".to_owned())?;
                        let built = build_partition_path_step(
                            &step_name,
                            value_name,
                            partition_count,
                            path_label,
                            destination_capacities,
                            placement_transaction,
                            placement,
                            &current_execution,
                            &current_materialization,
                            &current_dataflow,
                            target,
                        )?;
                        let built = *built;
                        current_execution = built.candidate.execution().clone();
                        current_materialization = built.candidate.materialization().clone();
                        current_dataflow = built.candidate.dataflow().clone();
                        steps.push(built.step);
                        current_partition = Some((built.transaction, built.candidate));
                    }
                    _ => {
                        return Err(
                            "--steps entries must be fuse:A:B:value, tile:Action:count, remat:Producer:RetainedConsumer:RematerializedConsumer:value, layout:value, place:value:capacity_bytes:offset_bytes, transfer:value:destination_capacity_bytes:destination_offset_bytes, schedule-transfer, partition-transfer:value:count:relay_capacity_bytes:destination_capacity_bytes, partition-transfer-path:value:count:label:destination_capacities, schedule-partition-transfer, model-partition-service:startup_numerator:startup_denominator:payload_bytes:time_units:exclusive, model-calibrated-partition-service:label:evidence_sha256:sample_count:link0_model:link1_model, or model-calibrated-partition-service-path:label:evidence_sha256:sample_count:model0|model1|... where each model is startup_numerator,startup_denominator,payload_bytes,time_units,exclusive".to_owned(),
                        )
                    }
                }
            }
            let pipeline = ritl_transform::compose_strategy_pipeline(pipeline_name, &steps)
                .map_err(|error| error.to_string())?;
            ritl_transform::audit_strategy_pipeline(
                &pipeline,
                &initial_execution,
                &initial_materialization,
                &initial_dataflow,
                target,
                max_fiber_visits,
                max_memory_states,
            )
            .map_err(|error| error.to_string())?;
            println!(
                "{}",
                ritl_transform::dump_fusion_strategy_pipeline(&pipeline)
            );
            Ok(())
        }
        "materialization-ir" => {
            validate_options(&options, &["--plan"])?;
            let plan_name = required_option(&options, "--plan")?;
            let (_, _, executions, ir) = build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(ir.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            println!("MATERIALIZATION: {}", ir.name);
            println!("execution: {}", graph.name);
            println!("model: sequential logical value-store");
            println!("baseline: {}", format_bytes(ir.baseline));
            for value in &ir.values {
                let producer = value.producer.map_or("source".to_owned(), |id| {
                    graph
                        .action(id)
                        .map_or("<unknown>".to_owned(), |a| a.name.clone())
                });
                let consumers = value
                    .consumers
                    .iter()
                    .map(|id| graph.action(*id).map_or("<unknown>", |a| a.name.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ");
                println!(
                    "  {}: id={}, producer={}, consumers=[{}], footprint={}, source={}, retain={}",
                    value.name,
                    value.id.0,
                    producer,
                    consumers,
                    format_bytes(value.footprint),
                    value.source,
                    value.terminal_retained
                );
            }
            Ok(())
        }
        "live-profile" => {
            validate_options(&options, &["--plan", "--execution", "--trace"])?;
            let plan_name = required_option(&options, "--plan")?;
            let execution_name = required_option(&options, "--execution")?;
            let trace_text = required_option(&options, "--trace")?;
            let (hir, semantics, executions, ir) = build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(ir.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            if graph.name != execution_name {
                return Err(format!(
                    "plan `{plan_name}` targets execution `{}`, not `{execution_name}`",
                    graph.name
                ));
            }
            require_core_certificate(&hir, &semantics, &executions, &path, ir.execution)?;
            let trace = parse_trace(graph, trace_text)?;
            let validated = ir
                .validate_trace(&trace)
                .map_err(|error| error.to_string())?;
            let profile = ir
                .trace_live_profile(&validated)
                .map_err(|error| error.to_string())?;
            println!("MATERIALIZATION: {}", ir.name);
            for (index, cut) in profile.cuts.iter().enumerate() {
                println!(
                    "cut {index}: logical_payload={}, baseline={}, total_declared={}, live={:?}",
                    format_bytes(cut.logical_payload),
                    format_bytes(cut.baseline),
                    format_bytes(cut.total_declared),
                    cut.values
                );
            }
            println!("logical peak: {}", format_bytes(profile.logical_peak));
            Ok(())
        }
        "memory-opt" => {
            validate_options(&options, &["--plan"])?;
            let plan_name = required_option(&options, "--plan")?;
            let (hir, semantics, executions, ir) = build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(ir.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let (core_id, candidate_id) =
                require_core_certificate(&hir, &semantics, &executions, &path, ir.execution)?;
            let lower = ir
                .local_payload_lower_bound()
                .map_err(|error| error.to_string())?;
            let optimum = ir
                .exact_sequential_optimum(1_000_000)
                .map_err(|error| error.to_string())?;
            let fingerprint = ritl_materialization::materialization_fingerprint(&ir, candidate_id);
            let certificate = ritl_materialization::certify_sequential_logical_memory(
                core_id,
                fingerprint,
                &lower,
                &optimum,
            )
            .map_err(|error| error.to_string())?;
            println!("MATERIALIZATION: {}", ir.name);
            println!("execution: {}", graph.name);
            println!("model: sequential logical value-store");
            println!("minimum logical peak: {}", format_bytes(optimum.optimum));
            println!("baseline: {}", format_bytes(optimum.baseline));
            println!(
                "total declared peak: {}",
                format_bytes(optimum.total_declared)
            );
            println!("local lower bound: {}", format_bytes(lower.value));
            println!(
                "gap: {}",
                format_bytes(ritl_materialization::Bytes(
                    optimum.optimum.0 - lower.value.0
                ))
            );
            println!(
                "optimal trace: {}",
                action_names(graph, &optimum.optimal_trace).join(" -> ")
            );
            println!("explored ideal states: {}", optimum.dp_states);
            println!("transition evaluations: {}", optimum.transition_evaluations);
            if let Some(witness) = optimum.witnesses.first() {
                println!(
                    "peak witness completed: {{{}}}",
                    action_names(graph, &witness.completed).join(", ")
                );
                let mut live_names = Vec::new();
                let mut terms = Vec::new();
                for id in &witness.live {
                    if let Some(value) = ir.values.get(id.0 as usize) {
                        live_names.push(value.name.as_str());
                        terms.push(format_bytes(value.footprint));
                    }
                }
                println!("peak witness live: {{{}}}", live_names.join(", "));
                println!(
                    "peak witness payload: {} = {}",
                    terms.join(" + "),
                    format_bytes(witness.logical_payload)
                );
            }
            println!("materialization fingerprint: {fingerprint}");
            println!("resource certificate id: {}", certificate.certificate_id);
            println!("status: Exact<Bytes> by DerivedProof");
            Ok(())
        }
        "memory-check" => {
            validate_options(&options, &["--plan", "--capacity"])?;
            let plan_name = required_option(&options, "--plan")?;
            let capacity = parse_capacity(required_option(&options, "--capacity")?)?;
            let (hir, semantics, executions, ir) = build_materialization(&file, plan_name)?;
            require_core_certificate(&hir, &semantics, &executions, &path, ir.execution)?;
            match ir
                .check_sequential_capacity(capacity, 1_000_000)
                .map_err(|error| error.to_string())?
            {
                ritl_materialization::SequentialCapacityResult::Feasible {
                    witness_trace,
                    certified_peak,
                    ..
                } => {
                    let graph = executions
                        .graph(ir.execution)
                        .ok_or_else(|| "execution missing".to_owned())?;
                    println!(
                        "FEASIBLE sequential logical capacity: {}",
                        format_bytes(capacity)
                    );
                    println!("certified logical peak: {}", format_bytes(certified_peak));
                    println!(
                        "witness trace: {}",
                        action_names(graph, &witness_trace).join(" -> ")
                    );
                    Ok(())
                }
                ritl_materialization::SequentialCapacityResult::Infeasible {
                    required_minimum,
                    ..
                } => Err(format!(
                    "INFEASIBLE sequential logical capacity {}; exact minimum is {}",
                    format_bytes(capacity),
                    format_bytes(required_minimum)
                )),
            }
        }
        "io-opt" => {
            validate_options(
                &options,
                &["--plan", "--capacity", "--model", "--max-states"],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let capacity = parse_capacity(required_option(&options, "--capacity")?)?;
            let model = match required_option(&options, "--model")? {
                "no-recomputation" => ritl_io::IoGameModel::NoRecomputation,
                "recomputation" => ritl_io::IoGameModel::Recomputation,
                other => {
                    return Err(format!(
                    "invalid I/O model `{other}`; expected `no-recomputation` or `recomputation`"
                ))
                }
            };
            let max_states =
                optional_option(&options, "--max-states")?.map_or(Ok(1_000_000usize), |text| {
                    text.parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-states must be a positive integer".to_owned())
                })?;
            let (hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let (core_certificate_id, candidate_fingerprint) = require_core_certificate(
                &hir,
                &semantics,
                &executions,
                &path,
                materialization.execution,
            )?;
            let materialization_fingerprint = ritl_materialization::materialization_fingerprint(
                &materialization,
                candidate_fingerprint,
            );
            let instance = ritl_io::IoInstance::from_materialization(graph, &materialization)
                .map_err(|error| error.to_string())?;
            let threshold = instance
                .atomic_capacity_threshold()
                .map_err(|error| error.to_string())?;
            let compulsory = instance
                .compulsory_traffic_lower_bound()
                .map_err(|error| error.to_string())?;
            let outcome = match model {
                ritl_io::IoGameModel::NoRecomputation => {
                    ritl_io::exact_io_no_recomputation(&instance, capacity, max_states)
                }
                ritl_io::IoGameModel::Recomputation => {
                    ritl_io::exact_io_with_recomputation(&instance, capacity, max_states)
                }
            }
            .map_err(|error| error.to_string())?;

            println!("I/O INSTANCE: {}", instance.name);
            println!("execution: {}", graph.name);
            println!("model: {}", io_model_name(model));
            println!("usable fast capacity: {}", format_bytes(capacity));
            println!("materialization fingerprint: {materialization_fingerprint}");
            println!(
                "boundary z0: D=[], F=[], B=[{}]",
                instance
                    .sources
                    .iter()
                    .map(|id| materialization_name(&materialization, *id))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            println!(
                "terminal boundary: D=all actions, required B=[{}]",
                instance
                    .observed
                    .iter()
                    .map(|id| materialization_name(&materialization, *id))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            println!(
                "atomic capacity threshold: {}",
                format_bytes(threshold.value)
            );
            println!(
                "compulsory traffic lower bound: {}",
                format_bytes(compulsory.value)
            );
            match outcome {
                ritl_io::ExactIoOutcome::Infeasible(certificate) => {
                    println!("I/O optimum: +infinity");
                    println!(
                        "infeasible: capacity {} is below atomic threshold {}",
                        format_bytes(certificate.capacity),
                        format_bytes(certificate.threshold.value)
                    );
                    println!("status: Exact<Infeasible> by DerivedProof");
                }
                ritl_io::ExactIoOutcome::Finite(result) => {
                    let certificate = ritl_io::certify_exact_io(
                        core_certificate_id,
                        materialization_fingerprint,
                        &result,
                    )
                    .map_err(|error| error.to_string())?;
                    println!("I/O optimum: {}", format_bytes(result.optimum.value));
                    println!(
                        "reachable state graph: {} states, {} legal edges",
                        result.graph.state_count, result.graph.edge_count
                    );
                    let witness = result
                        .optimum
                        .witnesses
                        .first()
                        .ok_or_else(|| "exact I/O result has no path witness".to_owned())?;
                    println!(
                        "witness payload: loads {} + stores {} = {}",
                        format_bytes(witness.load_payload),
                        format_bytes(witness.store_payload),
                        format_bytes(witness.total_payload)
                    );
                    for (index, step) in witness.steps.iter().enumerate() {
                        println!(
                            "  {index}: {} (cost {})",
                            io_move_name(&materialization, graph, &step.movement),
                            format_bytes(step.cost)
                        );
                    }
                    println!("I/O certificate id: {}", certificate.certificate_id);
                    println!("status: Exact<Bytes> by DerivedProof");
                }
            }
            Ok(())
        }
        "io-partition-bound" => {
            validate_options(&options, &["--plan", "--capacity", "--max-orders"])?;
            let plan_name = required_option(&options, "--plan")?;
            let capacity = parse_capacity(required_option(&options, "--capacity")?)?;
            let max_orders =
                optional_option(&options, "--max-orders")?.map_or(Ok(1_000_000usize), |text| {
                    text.parse::<usize>()
                        .ok()
                        .filter(|limit| *limit > 0)
                        .ok_or_else(|| "--max-orders must be a positive integer".to_owned())
                })?;
            let (hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let (_, candidate_fingerprint) = require_core_certificate(
                &hir,
                &semantics,
                &executions,
                &path,
                materialization.execution,
            )?;
            let materialization_fingerprint = ritl_materialization::materialization_fingerprint(
                &materialization,
                candidate_fingerprint,
            );
            let instance = ritl_io::IoInstance::from_materialization(graph, &materialization)
                .map_err(|error| error.to_string())?;
            let partition =
                ritl_io::global_weighted_partition_lower_bound(&instance, capacity, max_orders)
                    .map_err(|error| error.to_string())?;
            let combined = ritl_io::combined_io_lower_bound(&instance, capacity, max_orders)
                .map_err(|error| error.to_string())?;
            println!("I/O ANALYTICAL BOUND: {}", instance.name);
            println!("execution: {}", graph.name);
            println!("model: complete-object, no-recomputation, free-packing");
            println!("usable fast capacity: {}", format_bytes(capacity));
            println!("materialization fingerprint: {materialization_fingerprint}");
            println!(
                "evaluated linear extensions: {}",
                partition.evaluated_linear_extensions
            );
            println!(
                "evaluated contiguous action blocks: {}",
                partition.evaluated_action_blocks
            );
            println!(
                "weighted partition lower bound: {}",
                format_bytes(partition.lower_bound.value)
            );
            println!(
                "compulsory lower bound: {}",
                format_bytes(combined.compulsory)
            );
            println!(
                "combined lower bound (maximum, not sum): {}",
                format_bytes(combined.lower_bound.value)
            );
            if let Some(witness) = partition.lower_bound.witnesses.first() {
                println!(
                    "minimizing order: {}",
                    action_names(graph, &witness.minimizing_compute_order).join(" -> ")
                );
                for (index, block) in witness.maximizing_partition.blocks.iter().enumerate() {
                    let incoming = block
                        .boundary
                        .incoming
                        .iter()
                        .map(|id| materialization_name(&materialization, *id))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let outgoing = block
                        .boundary
                        .outgoing
                        .iter()
                        .map(|id| materialization_name(&materialization, *id))
                        .collect::<Vec<_>>()
                        .join(", ");
                    println!(
                        "  block {index}: actions=[{}], incoming=[{}] {}, outgoing=[{}] {}, contribution={}",
                        action_names(graph, &block.boundary.actions).join(", "),
                        incoming,
                        format_bytes(block.boundary.incoming_payload),
                        outgoing,
                        format_bytes(block.boundary.outgoing_payload),
                        format_bytes(block.contribution)
                    );
                }
            }
            println!("status: LowerBound<Bytes> by DerivedProof");
            Ok(())
        }
        "reservation-profile" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--starts",
                    "--durations",
                    "--policy",
                    "--workspace",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let (hir, semantics, executions, ir) = build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(ir.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            require_core_certificate(&hir, &semantics, &executions, &path, ir.execution)?;
            let schedule = parse_timed_schedule(
                graph,
                required_option(&options, "--starts")?,
                required_option(&options, "--durations")?,
            )?;
            let policy = parse_reservation_policy(required_option(&options, "--policy")?)?;
            let workspaces = optional_option(&options, "--workspace")?
                .map_or_else(|| Ok(Vec::new()), |text| parse_workspaces(graph, text))?;
            let profile =
                ritl_materialization::reservation_profile(&ir, &schedule, policy, &workspaces)
                    .map_err(|error| error.to_string())?;

            println!("RESERVATION PROFILE: {}", ir.name);
            println!("execution: {}", graph.name);
            println!("policy: {}", reservation_policy_name(&profile.policy));
            println!("makespan: {} abstract time units", schedule.makespan.0);
            println!("logical peak: {}", format_bytes(profile.logical_peak));
            println!(
                "reserved payload peak: {}",
                format_bytes(profile.reserved_payload_peak)
            );
            println!(
                "workspace-augmented peak: {}",
                format_bytes(profile.augmented_reserved_peak)
            );
            println!("baseline: {}", format_bytes(profile.baseline));
            println!(
                "total declared peak: {}",
                format_bytes(profile.total_declared_peak)
            );
            for event in &profile.events {
                let reserved = event
                    .reserved_values
                    .iter()
                    .map(|id| materialization_name(&ir, *id))
                    .collect::<Vec<_>>()
                    .join(", ");
                let active_workspaces = action_names(graph, &event.active_workspaces).join(", ");
                println!(
                    "  t={}: reserved=[{}], workspaces=[{}], payload={}, workspace={}, augmented={}",
                    event.time.0,
                    reserved,
                    active_workspaces,
                    format_bytes(event.reserved_payload),
                    format_bytes(event.workspace_payload),
                    format_bytes(event.augmented_payload)
                );
            }
            println!("status: Exact<Bytes> by DerivedProof");
            Ok(())
        }
        "arena-allocate" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--starts",
                    "--durations",
                    "--policy",
                    "--workspace",
                    "--alignment",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let (hir, semantics, executions, ir) = build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(ir.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            require_core_certificate(&hir, &semantics, &executions, &path, ir.execution)?;
            let schedule = parse_timed_schedule(
                graph,
                required_option(&options, "--starts")?,
                required_option(&options, "--durations")?,
            )?;
            let policy = parse_reservation_policy(required_option(&options, "--policy")?)?;
            let workspaces = optional_option(&options, "--workspace")?
                .map_or_else(|| Ok(Vec::new()), |text| parse_workspaces(graph, text))?;
            let profile =
                ritl_materialization::reservation_profile(&ir, &schedule, policy, &workspaces)
                    .map_err(|error| error.to_string())?;
            let alignments = optional_option(&options, "--alignment")?
                .map_or_else(|| Ok(Vec::new()), |text| parse_alignments(&ir, graph, text))?;
            let allocation =
                ritl_materialization::construct_fixed_address_allocation(&profile, &alignments)
                    .map_err(|error| error.to_string())?;

            println!("FIXED-ADDRESS ARENA: {}", ir.name);
            println!("execution: {}", graph.name);
            println!("policy: {}", reservation_policy_name(&profile.policy));
            println!(
                "reserved peak lower bound: {}",
                format_bytes(allocation.reserved_peak_lower_bound)
            );
            println!(
                "constructed arena footprint: {}",
                format_bytes(allocation.arena_footprint)
            );
            println!(
                "total declared capacity: {}",
                format_bytes(allocation.total_declared_capacity)
            );
            println!(
                "gap above reserved peak: {}",
                format_bytes(ritl_materialization::Bytes(
                    allocation.arena_footprint.0 - allocation.reserved_peak_lower_bound.0
                ))
            );
            for placement in &allocation.placements {
                println!(
                    "  {}: offset={}, size={}, alignment={} B",
                    reservation_label_name(&ir, graph, placement.label),
                    format_bytes(placement.offset),
                    format_bytes(placement.footprint),
                    placement.alignment
                );
            }
            println!(
                "status: {:?}<Bytes> by {:?}",
                allocation.mathematical_status, allocation.evidence_source
            );
            Ok(())
        }
        "hierarchy-check" => {
            validate_options(
                &options,
                &[
                    "--plan",
                    "--stores",
                    "--links",
                    "--affine",
                    "--placements",
                    "--starts",
                    "--durations",
                    "--transfers",
                    "--precedence",
                    "--initial",
                    "--observe",
                    "--observation-time",
                    "--episodes",
                    "--baseline",
                    "--workspace",
                    "--cut",
                ],
            )?;
            let plan_name = required_option(&options, "--plan")?;
            let (hir, semantics, executions, materialization) =
                build_materialization(&file, plan_name)?;
            let graph = executions
                .graph(materialization.execution)
                .ok_or_else(|| "materialization execution is missing".to_owned())?;
            let (core_certificate_id, candidate_fingerprint) = require_core_certificate(
                &hir,
                &semantics,
                &executions,
                &path,
                materialization.execution,
            )?;
            let hierarchy = parse_hierarchy(
                required_option(&options, "--stores")?,
                required_option(&options, "--links")?,
                optional_option(&options, "--affine")?,
            )?;
            let compute_placements = parse_compute_placements(
                graph,
                &hierarchy,
                required_option(&options, "--placements")?,
            )?;
            let compute_schedule = parse_timed_schedule(
                graph,
                required_option(&options, "--starts")?,
                required_option(&options, "--durations")?,
            )?;
            let (transfers, timed_transfers) = parse_transfers(
                &materialization,
                &hierarchy,
                required_option(&options, "--transfers")?,
            )?;
            let precedence = optional_option(&options, "--precedence")?.map_or_else(
                || Ok(Vec::new()),
                |text| parse_augmented_precedence(graph, &transfers, text),
            )?;
            let initial = optional_option(&options, "--initial")?.map_or_else(
                || Ok(Vec::new()),
                |text| parse_initial_placements(&materialization, &hierarchy, text),
            )?;
            let observations = optional_option(&options, "--observe")?.map_or_else(
                || Ok(Vec::new()),
                |text| parse_observations(&materialization, &hierarchy, text),
            )?;
            let placed = ritl_materialization::PlacedAugmentedExecution::new(
                format!("{plan_name}.hierarchy"),
                graph,
                &materialization,
                hierarchy,
                compute_placements,
                transfers,
                precedence,
                initial,
                observations,
            )
            .map_err(|error| error.to_string())?;
            let observation_time =
                parse_rational_time(required_option(&options, "--observation-time")?)?;
            let schedule = ritl_materialization::AugmentedTimedSchedule::new(
                &placed,
                compute_schedule,
                timed_transfers,
                observation_time,
            )
            .map_err(|error| error.to_string())?;
            let episodes = parse_replica_episodes(
                &materialization,
                graph,
                &placed,
                required_option(&options, "--episodes")?,
            )?;
            let residence = ritl_materialization::validate_residence_plan(
                &materialization,
                graph,
                &placed,
                &schedule,
                &episodes,
            )
            .map_err(|error| error.to_string())?;
            let baselines = optional_option(&options, "--baseline")?.map_or_else(
                || Ok(Vec::new()),
                |text| parse_store_baselines(&placed.hierarchy, text),
            )?;
            let workspaces = optional_option(&options, "--workspace")?
                .map_or_else(|| Ok(Vec::new()), |text| parse_workspaces(graph, text))?;
            let materialization_fingerprint = ritl_materialization::materialization_fingerprint(
                &materialization,
                candidate_fingerprint,
            );
            let hierarchy_fingerprint = ritl_materialization::hierarchy_plan_fingerprint(
                materialization_fingerprint,
                &placed,
                &schedule,
                &residence,
                &baselines,
                &workspaces,
            );
            let capacity = ritl_materialization::check_storewise_capacity(
                &materialization,
                graph,
                &placed,
                &schedule,
                &residence,
                &baselines,
                &workspaces,
            )
            .map_err(|error| error.to_string())?;
            let traffic = ritl_materialization::declared_link_traffic(&materialization, &placed)
                .map_err(|error| error.to_string())?;

            println!("HIERARCHY PLAN: {}", placed.name);
            println!("core certificate id: {core_certificate_id}");
            println!("materialization fingerprint: {materialization_fingerprint}");
            println!("hierarchy plan fingerprint: {hierarchy_fingerprint}");
            println!("local residence legality: PROVED");
            println!("makespan: {} abstract time units", schedule.makespan);
            for path in &residence.no_teleportation.paths {
                let stores = path
                    .stores
                    .iter()
                    .map(|store| hierarchy_store_name(&placed.hierarchy, *store))
                    .collect::<Vec<_>>()
                    .join(" -> ");
                let transfers = path
                    .transfers
                    .iter()
                    .map(|id| {
                        placed
                            .transfer(*id)
                            .map_or("<unknown-transfer>", |transfer| transfer.name.as_str())
                    })
                    .collect::<Vec<_>>()
                    .join(" -> ");
                println!(
                    "  no-teleportation {} for {}: stores=[{}], transfers=[{}]",
                    graph
                        .action(path.consumer)
                        .map_or("<unknown-action>", |action| action.name.as_str()),
                    materialization_name(&materialization, path.value),
                    stores,
                    transfers
                );
            }
            for profile in &capacity.profiles {
                println!(
                    "  store {}: peak={}, capacity={}, feasible={}",
                    hierarchy_store_name(&placed.hierarchy, profile.store),
                    format_bytes(profile.peak),
                    format_bytes(profile.capacity),
                    profile.peak <= profile.capacity
                );
            }
            println!(
                "aggregate peak={}, aggregate capacity={}, storewise feasible={}",
                format_bytes(capacity.aggregate_peak),
                format_bytes(capacity.aggregate_capacity),
                capacity.feasible
            );
            for link in &traffic.per_link {
                println!(
                    "  link {}: declared payload={}",
                    hierarchy_link_name(&placed.hierarchy, link.link),
                    format_bytes(link.payload)
                );
            }
            if optional_option(&options, "--affine")?.is_some() {
                let affine = ritl_materialization::validate_affine_transfer_schedule(
                    &materialization,
                    &placed,
                    &schedule,
                )
                .map_err(|error| error.to_string())?;
                for transfer in &affine.transfers {
                    println!(
                        "  affine duration {}: {}",
                        placed
                            .transfer(transfer.transfer)
                            .map_or("<unknown-transfer>", |item| item.name.as_str()),
                        transfer.duration
                    );
                }
                let timing = ritl_materialization::augmented_timing_lower_bound(
                    &materialization,
                    &placed,
                    &schedule,
                )
                .map_err(|error| error.to_string())?;
                println!(
                    "augmented timing lower bound: {} (critical path {}, exclusive-link workload {})",
                    timing.value, timing.critical_path, timing.maximum_exclusive_workload
                );
            }
            if let Some(cut_text) = optional_option(&options, "--cut")? {
                let cut_stores = parse_store_set(&placed.hierarchy, cut_text)?;
                let cut = ritl_materialization::store_cut_traffic_bound(
                    &materialization,
                    &placed,
                    &residence,
                    &cut_stores,
                    ritl_materialization::CompleteObjectCutAssumptions::declared(
                        ritl_analysis::EvidenceSource::TrustedDefinition,
                    ),
                )
                .map_err(|error| error.to_string())?;
                println!(
                    "cut: declared={}, lower_bound={}, gap={}",
                    format_bytes(cut.declared_traffic.value),
                    format_bytes(cut.lower_bound.value),
                    format_bytes(cut.gap)
                );
            }
            if capacity.feasible {
                println!("status: Exact storewise free-packing capacity by DerivedProof");
                Ok(())
            } else {
                let details = capacity
                    .overflows
                    .iter()
                    .map(|overflow| {
                        format!(
                            "{} at t={} exceeds by {}",
                            hierarchy_store_name(&placed.hierarchy, overflow.store),
                            overflow.time,
                            format_bytes(overflow.excess)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                Err(format!("INFEASIBLE storewise capacity: {details}"))
            }
        }
        "traces" => {
            let graph = build_single_execution(&file)?;
            let report = ritl_analysis::count_structural_traces(&graph);
            match report.count {
                TraceCount::Exact(count) => {
                    println!(
                        "execution `{}`: {count} structural trace(s), {} reachable ideal state(s) visited by DP",
                        graph.name, report.visited_ideals
                    );
                }
                TraceCount::Overflow => {
                    println!(
                        "execution `{}`: structural trace count exceeds u128, {} ideal state(s) visited by DP",
                        graph.name, report.visited_ideals
                    );
                }
            }
            Ok(())
        }
        "safety" => {
            let graph = build_single_execution(&file)?;
            match ritl_analysis::check_safety(&graph) {
                ProofStatus::Proved(certificate) => {
                    println!("PROVED SAFE: execution `{}`", graph.name);
                    println!(
                        "explored configurations: {}",
                        certificate.explored_configurations
                    );
                    println!(
                        "terminal configurations: {}",
                        certificate.terminal_configurations
                    );
                    Ok(())
                }
                ProofStatus::DisprovedWithCounterexample(witness) => {
                    println!("DISPROVED SAFE: execution `{}`", graph.name);
                    if witness.trace_prefix.is_empty() {
                        println!("counterexample prefix: <empty>");
                    } else {
                        let names = witness
                            .trace_prefix
                            .iter()
                            .map(|id| {
                                graph
                                    .action(*id)
                                    .map_or("<unknown>", |action| action.name.as_str())
                            })
                            .collect::<Vec<_>>();
                        println!("counterexample prefix: {}", names.join(" -> "));
                    }
                    match witness.failure {
                        SafetyFailure::MissingActionPrecondition {
                            action,
                            slot,
                            expected,
                            found,
                        } => {
                            let action_name = graph
                                .action(action)
                                .map_or("<unknown-action>", |a| a.name.as_str());
                            let found_name =
                                found.map_or("<uninitialized>", |id| graph.exec_value_name(id));
                            println!("failing action: {action_name}");
                            println!("slot: {}", graph.slot_name(slot));
                            println!("expected: {}", graph.exec_value_name(expected));
                            println!("found: {found_name}");
                        }
                        SafetyFailure::UndefinedDecoder {
                            slot,
                            expected,
                            found,
                        } => {
                            let found_name =
                                found.map_or("<uninitialized>", |id| graph.exec_value_name(id));
                            println!("decoder slot: {}", graph.slot_name(slot));
                            println!("expected: {}", graph.exec_value_name(expected));
                            println!("found: {found_name}");
                        }
                    }
                    Err("safety property disproved".to_owned())
                }
                ProofStatus::Open => Err(
                    "safety analysis returned open (unexpected for Core slot analysis)".to_owned(),
                ),
                ProofStatus::IllFormed => {
                    Err("safety analysis received an ill-formed execution".to_owned())
                }
            }
        }
        "confluence" => {
            let graph = build_single_execution(&file)?;
            match ritl_analysis::check_confluence_by_independence(&graph) {
                ConfluenceResult::Proved(certificate) => {
                    println!(
                        "PROVED CONFLUENT BY INDEPENDENCE: execution `{}`",
                        graph.name
                    );
                    println!(
                        "explored configurations: {}",
                        certificate.explored_configurations
                    );
                    println!(
                        "checked jointly enabled pairs: {}",
                        certificate.checked_joint_pairs
                    );
                    Ok(())
                }
                ConfluenceResult::Unsafe(witness) => {
                    println!(
                        "CONFLUENCE THEOREM NOT APPLICABLE: execution `{}` is unsafe",
                        graph.name
                    );
                    print_safety_witness(&graph, &witness);
                    Err("execution is unsafe".to_owned())
                }
                ConfluenceResult::Open(witness) => {
                    let left = graph
                        .action(witness.left)
                        .map_or("<unknown-action>", |a| a.name.as_str());
                    let right = graph
                        .action(witness.right)
                        .map_or("<unknown-action>", |a| a.name.as_str());
                    println!("OPEN CONFLUENCE: independence checker cannot certify `{left}` with `{right}`");
                    for conflict in witness.conflicts {
                        println!(
                            "slot {}: left(read={}, write={}), right(read={}, write={})",
                            graph.slot_name(conflict.slot),
                            conflict.left_reads,
                            conflict.left_writes,
                            conflict.right_reads,
                            conflict.right_writes
                        );
                    }
                    Err("confluence proof remains open".to_owned())
                }
                ConfluenceResult::IllFormed => {
                    Err("confluence analysis received an ill-formed execution".to_owned())
                }
            }
        }
        "liveness" => {
            let graph = build_single_execution(&file)?;
            match ritl_analysis::check_safety(&graph) {
                ProofStatus::Proved(_) => {}
                ProofStatus::DisprovedWithCounterexample(_) => {
                    return Err(
                        "logical liveness optimization requires a safe execution; `safety` is disproved"
                            .to_owned(),
                    );
                }
                ProofStatus::Open | ProofStatus::IllFormed => {
                    return Err(
                        "logical liveness optimization requires a proved Core safety prerequisite"
                            .to_owned(),
                    );
                }
            }
            let materialization = ritl_materialization::UncertifiedExecutionIncidenceModel::uncertified_dense_unpadded(&graph)
                .map_err(|error| error.to_string())?;
            let optimum = materialization
                .minimum_sequential_peak()
                .map_err(|error| error.to_string())?;
            let action_names = optimum
                .optimal_trace
                .iter()
                .map(|id| {
                    graph
                        .action(*id)
                        .map_or("<unknown-action>", |action| action.name.as_str())
                })
                .collect::<Vec<_>>();
            println!(
                "UNCERTIFIED LOGICAL-LIVENESS DEBUG: execution `{}`",
                graph.name
            );
            println!("model: auto-derived dense-unpadded completion-boundary debug helper");
            println!("materialized objects: {}", materialization.values.len());
            println!(
                "minimum sequential peak: {} byte(s)",
                optimum.peak_live_payload_bytes
            );
            println!(
                "local lower bound: {} byte(s)",
                optimum.local_lower_bound_bytes
            );
            println!("visited order ideals: {}", optimum.visited_ideals);
            println!("optimal trace: {}", action_names.join(" -> "));
            println!(
                "live payload by completion cut: {}",
                optimum
                    .live_payload_by_cut
                    .iter()
                    .map(u128::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            println!(
                "scope: logical payload only; excludes alignment, workspace, fragmentation, allocation, and external baseline"
            );
            Ok(())
        }
        "params" => {
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            if hir.parameter_sets.is_empty() {
                println!("no parameter sets declared");
                return Ok(());
            }
            let base_dir = Path::new(&path).parent().unwrap_or_else(|| Path::new("."));
            for set in &hir.parameter_sets {
                let verified =
                    ritl_params::verify_parameter_set(&hir, &semantics, set.id, base_dir)
                        .map_err(|error| error.to_string())?;
                println!("VERIFIED PARAMETERS: `{}`", set.name);
                println!("manifest sha256: {}", verified.manifest_hash);
                println!("bindings: {}", verified.bindings.len());
            }
            Ok(())
        }
        "certify" => {
            let hir = ritl_hir::lower(&file).map_err(|error| error.to_string())?;
            let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
            let executions =
                ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
            if hir.certifications.is_empty() {
                return Err("no certification claims found".to_owned());
            }

            let mut any_failure = false;
            let base_dir = Path::new(&path).parent().unwrap_or_else(|| Path::new("."));
            for (name, result) in ritl_proof::check_all_certifications_with_artifacts(
                &hir,
                &semantics,
                &executions,
                base_dir,
            ) {
                match result {
                    CertificationResult::Proved(certificate) => {
                        println!("PROVED EXACT REFINEMENT: `{name}`");
                        println!("epsilon: {}", certificate.epsilon);
                        match &certificate.proof {
                            ExactProofCertificate::DirectConstruction(construction) => {
                                println!("construction rule: {}", construction.construction_rule);
                                println!(
                                    "certified action/operator pairs: {}",
                                    construction.action_to_semantic.len()
                                );
                            }
                            ExactProofCertificate::WeakSimulation(simulation) => {
                                println!("construction rule: {}", simulation.construction_rule);
                                println!(
                                    "explored product states: {}",
                                    simulation.explored_product_states
                                );
                                println!(
                                    "checked weak transitions: {}",
                                    simulation.checked_weak_transitions
                                );
                                println!(
                                    "checked action summaries: {}",
                                    simulation.checked_action_summaries.len()
                                );
                                println!(
                                    "terminal decoder relations: {}",
                                    simulation.terminal_decoder_relations.len()
                                );
                            }
                        }
                        println!("target fingerprint: {}", certificate.target_fingerprint);
                        println!(
                            "candidate fingerprint: {}",
                            certificate.candidate_fingerprint
                        );
                        println!("claim fingerprint: {}", certificate.claim_fingerprint);
                        println!("certificate id: {}", certificate.certificate_id);
                    }
                    CertificationResult::DisprovedWithSafetyCounterexample(witness) => {
                        any_failure = true;
                        println!("DISPROVED REFINEMENT: `{name}` because safety fails");
                        if let Some(graph) = executions.graph(
                            hir.certifications
                                .iter()
                                .find(|claim| claim.name == name)
                                .expect("claim exists")
                                .execution,
                        ) {
                            print_safety_witness(graph, &witness);
                        }
                    }
                    CertificationResult::Open(open) => {
                        any_failure = true;
                        println!("OPEN REFINEMENT: `{name}`");
                        println!("reason: {}", open.reason);
                    }
                    CertificationResult::IllFormed(message) => {
                        any_failure = true;
                        println!("ILL-FORMED CERTIFICATION: `{name}`");
                        println!("reason: {message}");
                    }
                }
            }

            if any_failure {
                Err("one or more certification claims were not proved".to_owned())
            } else {
                Ok(())
            }
        }
        _ => Err(usage()),
    }
}

fn print_safety_witness(
    graph: &ritl_execution::ExecutionGraph,
    witness: &ritl_analysis::SafetyCounterexample,
) {
    if witness.trace_prefix.is_empty() {
        println!("counterexample prefix: <empty>");
    } else {
        let names = witness
            .trace_prefix
            .iter()
            .map(|id| {
                graph
                    .action(*id)
                    .map_or("<unknown>", |action| action.name.as_str())
            })
            .collect::<Vec<_>>();
        println!("counterexample prefix: {}", names.join(" -> "));
    }
    match &witness.failure {
        SafetyFailure::MissingActionPrecondition {
            action,
            slot,
            expected,
            found,
        } => {
            let action_name = graph
                .action(*action)
                .map_or("<unknown-action>", |a| a.name.as_str());
            let found_name = found.map_or("<uninitialized>", |id| graph.exec_value_name(id));
            println!("failing action: {action_name}");
            println!("slot: {}", graph.slot_name(*slot));
            println!("expected: {}", graph.exec_value_name(*expected));
            println!("found: {found_name}");
        }
        SafetyFailure::UndefinedDecoder {
            slot,
            expected,
            found,
        } => {
            let found_name = found.map_or("<uninitialized>", |id| graph.exec_value_name(id));
            println!("decoder slot: {}", graph.slot_name(*slot));
            println!("expected: {}", graph.exec_value_name(*expected));
            println!("found: {found_name}");
        }
    }
}

fn build_single_execution(
    file: &ritl_syntax::ast::SourceFile,
) -> Result<ritl_execution::ExecutionGraph, String> {
    let hir = ritl_hir::lower(file).map_err(|error| error.to_string())?;
    let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
    let executions = ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
    if executions.graphs.len() != 1 {
        return Err(format!(
            "command currently requires exactly one execution module, found {}",
            executions.graphs.len()
        ));
    }
    executions
        .graphs
        .into_iter()
        .next()
        .ok_or_else(|| "no execution module found".to_owned())
}

fn required_option<'a>(options: &'a [String], name: &str) -> Result<&'a str, String> {
    let mut found = None;
    let mut index = 0;
    while index < options.len() {
        let option = &options[index];
        let value = options
            .get(index + 1)
            .ok_or_else(|| format!("missing value after `{option}`"))?;
        if option == name {
            if found.is_some() {
                return Err(format!("duplicate option `{name}`"));
            }
            found = Some(value.as_str());
        }
        index += 2;
    }
    found.ok_or_else(|| format!("required option `{name}` is missing"))
}

fn optional_option<'a>(options: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    let mut found = None;
    let mut index = 0;
    while index < options.len() {
        let option = &options[index];
        let value = options
            .get(index + 1)
            .ok_or_else(|| format!("missing value after `{option}`"))?;
        if option == name {
            if found.is_some() {
                return Err(format!("duplicate option `{name}`"));
            }
            found = Some(value.as_str());
        }
        index += 2;
    }
    Ok(found)
}

fn validate_options(options: &[String], allowed: &[&str]) -> Result<(), String> {
    let (pairs, remainder) = options.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err("resource command options must be `--name value` pairs".to_owned());
    }
    for pair in pairs {
        if !allowed.contains(&pair[0].as_str()) {
            return Err(format!("unknown option `{}`", pair[0]));
        }
    }
    Ok(())
}

fn build_materialization(
    file: &ritl_syntax::ast::SourceFile,
    plan_name: &str,
) -> Result<
    (
        ritl_hir::ResolvedProgram,
        ritl_semantics::SemanticProgram,
        ritl_execution::ExecutionProgram,
        ritl_materialization::MaterializationIr,
    ),
    String,
> {
    let hir = ritl_hir::lower(file).map_err(|error| error.to_string())?;
    let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
    let executions = ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
    let plan = hir
        .materialization_plans
        .iter()
        .find(|plan| plan.name == plan_name)
        .ok_or_else(|| format!("unknown materialization plan `{plan_name}`"))?;
    let graph = executions
        .graph(plan.execution)
        .ok_or_else(|| "materialization execution graph is missing".to_owned())?;
    let ir = ritl_materialization::MaterializationIr::from_hir(plan, graph)
        .map_err(|error| error.to_string())?;
    Ok((hir, semantics, executions, ir))
}

fn build_dataflow(
    file: &ritl_syntax::ast::SourceFile,
    plan_name: &str,
    geometry: &str,
    declaration_name: Option<&str>,
) -> Result<ritl_dataflow::DataflowGraph, String> {
    let (hir, _, executions, materialization) = build_materialization(file, plan_name)?;
    let execution = executions
        .graph(materialization.execution)
        .ok_or_else(|| "materialization execution is missing".to_owned())?;
    match geometry {
        "whole" => {
            if declaration_name.is_some() {
                return Err("--declaration requires --geometry declared".to_owned());
            }
            ritl_dataflow::lower_whole_container_baseline(execution, &materialization)
        }
        "registered" => {
            if declaration_name.is_some() {
                return Err("--declaration requires --geometry declared".to_owned());
            }
            ritl_dataflow::lower_registered_kernel_geometry(execution, &materialization)
        }
        "declared" => {
            let declaration_name = declaration_name
                .ok_or_else(|| "--geometry declared requires --declaration <name>".to_owned())?;
            let declaration = hir
                .dataflows
                .iter()
                .find(|declaration| declaration.name == declaration_name)
                .ok_or_else(|| format!("unknown dataflow declaration `{declaration_name}`"))?;
            ritl_dataflow::lower_declared_geometry(execution, &materialization, declaration)
        }
        other => {
            return Err(format!(
                "unknown dataflow geometry `{other}`; expected whole, registered, or declared"
            ));
        }
    }
    .map_err(|error| error.to_string())
}

fn resolve_fusion_selection(
    dataflow: &ritl_dataflow::DataflowGraph,
    fuse: &str,
) -> Result<
    (
        ritl_hir::ActionId,
        ritl_hir::ActionId,
        ritl_dataflow::DataContainerId,
    ),
    String,
> {
    let parts = fuse.split(':').collect::<Vec<_>>();
    let [predecessor_name, successor_name, intermediate_name] = parts.as_slice() else {
        return Err("--fuse must be <predecessor>:<successor>:<intermediate>".to_owned());
    };
    let predecessor = dataflow
        .actions
        .iter()
        .find(|action| action.name == *predecessor_name)
        .map(|action| action.id)
        .ok_or_else(|| format!("unknown predecessor action `{predecessor_name}`"))?;
    let successor = dataflow
        .actions
        .iter()
        .find(|action| action.name == *successor_name)
        .map(|action| action.id)
        .ok_or_else(|| format!("unknown successor action `{successor_name}`"))?;
    let intermediate = dataflow
        .containers
        .iter()
        .find(|container| container.name == *intermediate_name)
        .map(|container| container.id)
        .ok_or_else(|| format!("unknown intermediate `{intermediate_name}`"))?;
    Ok((predecessor, successor, intermediate))
}

fn require_core_certificate(
    hir: &ritl_hir::ResolvedProgram,
    semantics: &ritl_semantics::SemanticProgram,
    executions: &ritl_execution::ExecutionProgram,
    source_path: &str,
    execution: ritl_hir::ExecutionModuleId,
) -> Result<(ritl_hash::Digest, ritl_hash::Digest), String> {
    let base_dir = Path::new(source_path)
        .parent()
        .unwrap_or_else(|| Path::new("."));
    for (name, result) in
        ritl_proof::check_all_certifications_with_artifacts(hir, semantics, executions, base_dir)
    {
        let compatible = hir
            .certifications
            .iter()
            .any(|claim| claim.name == name && claim.execution == execution);
        if compatible {
            if let CertificationResult::Proved(certificate) = result {
                return Ok((
                    certificate.certificate_id,
                    certificate.candidate_fingerprint,
                ));
            }
        }
    }
    Err(
        "certified resource result requires a compatible proved Core correctness certificate"
            .to_owned(),
    )
}

fn parse_trace(
    graph: &ritl_execution::ExecutionGraph,
    text: &str,
) -> Result<Vec<ritl_hir::ActionId>, String> {
    let normalized = text.replace("->", ",");
    normalized
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| {
            graph
                .actions
                .iter()
                .find(|action| action.name == name)
                .map(|action| action.id)
                .ok_or_else(|| format!("unknown trace action `{name}`"))
        })
        .collect()
}

fn parse_timed_schedule(
    graph: &ritl_execution::ExecutionGraph,
    starts_text: &str,
    durations_text: &str,
) -> Result<ritl_materialization::TimedSchedule, String> {
    let starts = parse_action_u64_map(graph, starts_text, "start")?
        .into_iter()
        .map(ritl_materialization::AbstractTime)
        .collect::<Vec<_>>();
    let durations = parse_action_u64_map(graph, durations_text, "duration")?
        .into_iter()
        .map(|units| {
            ritl_analysis::ActionDuration::new(units)
                .ok_or_else(|| "action durations must be strictly positive".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    ritl_materialization::TimedSchedule::from_starts_and_durations(graph, &starts, &durations)
        .map_err(|error| error.to_string())
}

fn parse_action_u64_map(
    graph: &ritl_execution::ExecutionGraph,
    text: &str,
    field: &str,
) -> Result<Vec<u64>, String> {
    let mut values = vec![None; graph.actions.len()];
    for assignment in comma_assignments(text)? {
        let (name, raw) = assignment;
        let action = graph
            .actions
            .iter()
            .find(|action| action.name == name)
            .ok_or_else(|| format!("unknown action `{name}` in {field} map"))?;
        let value = raw
            .parse::<u64>()
            .map_err(|_| format!("{field} for `{name}` must be a non-negative u64 integer"))?;
        let slot = values
            .get_mut(action.id.0 as usize)
            .ok_or_else(|| "execution action IDs are not dense".to_owned())?;
        if slot.replace(value).is_some() {
            return Err(format!("duplicate {field} for action `{name}`"));
        }
    }
    graph
        .actions
        .iter()
        .map(|action| {
            values[action.id.0 as usize]
                .ok_or_else(|| format!("missing {field} for action `{}`", action.name))
        })
        .collect()
}

fn comma_assignments(text: &str) -> Result<Vec<(&str, &str)>, String> {
    if text.trim().is_empty() {
        return Err("assignment list must not be empty".to_owned());
    }
    text.split(',')
        .map(str::trim)
        .map(|assignment| {
            let (name, value) = assignment
                .split_once('=')
                .ok_or_else(|| format!("invalid assignment `{assignment}`; expected name=value"))?;
            let name = name.trim();
            let value = value.trim();
            if name.is_empty() || value.is_empty() {
                return Err(format!(
                    "invalid assignment `{assignment}`; expected name=value"
                ));
            }
            Ok((name, value))
        })
        .collect()
}

fn parse_reservation_policy(text: &str) -> Result<ritl_materialization::ReservationPolicy, String> {
    match text {
        "completion" => Ok(ritl_materialization::ReservationPolicy::CompletionTime),
        "launch" => Ok(ritl_materialization::ReservationPolicy::LaunchTime),
        _ => Err(format!(
            "unknown reservation policy `{text}`; expected `completion` or `launch`"
        )),
    }
}

fn reservation_policy_name(policy: &ritl_materialization::ReservationPolicy) -> &'static str {
    match policy {
        ritl_materialization::ReservationPolicy::CompletionTime => "completion-time",
        ritl_materialization::ReservationPolicy::LaunchTime => "launch-time",
        ritl_materialization::ReservationPolicy::Explicit(_) => "explicit",
    }
}

fn parse_workspaces(
    graph: &ritl_execution::ExecutionGraph,
    text: &str,
) -> Result<Vec<ritl_materialization::WorkspaceRequirement>, String> {
    comma_assignments(text)?
        .into_iter()
        .map(|(name, raw)| {
            let action = graph
                .actions
                .iter()
                .find(|action| action.name == name)
                .ok_or_else(|| format!("unknown workspace action `{name}`"))?;
            Ok(ritl_materialization::WorkspaceRequirement {
                action: action.id,
                footprint: parse_capacity(raw)?,
            })
        })
        .collect()
}

fn parse_alignments(
    materialization: &ritl_materialization::MaterializationIr,
    graph: &ritl_execution::ExecutionGraph,
    text: &str,
) -> Result<Vec<ritl_materialization::AlignmentRequirement>, String> {
    comma_assignments(text)?
        .into_iter()
        .map(|(name, raw)| {
            let label = if let Some(action_name) = name.strip_prefix("workspace:") {
                let action = graph
                    .actions
                    .iter()
                    .find(|action| action.name == action_name)
                    .ok_or_else(|| format!("unknown workspace action `{action_name}`"))?;
                ritl_materialization::ReservationLabel::Workspace(action.id)
            } else {
                let value = materialization
                    .values
                    .iter()
                    .find(|value| value.name == name)
                    .ok_or_else(|| format!("unknown materialization `{name}`"))?;
                ritl_materialization::ReservationLabel::Materialization(value.id)
            };
            let bytes = raw
                .parse::<u64>()
                .map_err(|_| format!("alignment for `{name}` must be a positive u64 byte count"))?;
            Ok(ritl_materialization::AlignmentRequirement { label, bytes })
        })
        .collect()
}

fn materialization_name(
    materialization: &ritl_materialization::MaterializationIr,
    id: ritl_materialization::MaterializationId,
) -> &str {
    materialization
        .values
        .get(id.0 as usize)
        .filter(|value| value.id == id)
        .map_or("<unknown-materialization>", |value| value.name.as_str())
}

fn reservation_label_name<'a>(
    materialization: &'a ritl_materialization::MaterializationIr,
    graph: &'a ritl_execution::ExecutionGraph,
    label: ritl_materialization::ReservationLabel,
) -> String {
    match label {
        ritl_materialization::ReservationLabel::Materialization(id) => {
            materialization_name(materialization, id).to_owned()
        }
        ritl_materialization::ReservationLabel::Workspace(id) => format!(
            "workspace:{}",
            graph
                .action(id)
                .map_or("<unknown-action>", |action| action.name.as_str())
        ),
    }
}

fn parse_hierarchy(
    stores_text: &str,
    links_text: &str,
    affine_text: Option<&str>,
) -> Result<ritl_materialization::FiniteMemoryHierarchy, String> {
    let stores = comma_assignments(stores_text)?
        .into_iter()
        .enumerate()
        .map(|(index, (name, capacity))| {
            Ok(ritl_materialization::Store {
                id: ritl_materialization::StoreId(
                    u32::try_from(index).map_err(|_| "too many stores".to_owned())?,
                ),
                name: name.to_owned(),
                usable_capacity: parse_capacity(capacity)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut links = if links_text == "none" {
        Vec::new()
    } else {
        comma_assignments(links_text)?
            .into_iter()
            .enumerate()
            .map(|(index, (name, endpoints))| {
                let (source_name, destination_name) =
                    endpoints.split_once('>').ok_or_else(|| {
                        format!(
                            "invalid link `{name}={endpoints}`; expected LINK=SOURCE>DESTINATION"
                        )
                    })?;
                let source = hierarchy_store_id(&stores, source_name.trim())?;
                let destination = hierarchy_store_id(&stores, destination_name.trim())?;
                Ok(ritl_materialization::DirectedLink {
                    id: ritl_materialization::LinkId(
                        u32::try_from(index).map_err(|_| "too many links".to_owned())?,
                    ),
                    name: name.to_owned(),
                    source,
                    destination,
                    affine_model: None,
                })
            })
            .collect::<Result<Vec<_>, String>>()?
    };
    if let Some(text) = affine_text {
        for (link_name, model_text) in comma_assignments(text)? {
            let link = links
                .iter_mut()
                .find(|link| link.name == link_name)
                .ok_or_else(|| format!("unknown affine-model link `{link_name}`"))?;
            if link.affine_model.is_some() {
                return Err(format!("duplicate affine model for link `{link_name}`"));
            }
            let fields: Vec<_> = model_text.split('@').map(str::trim).collect();
            if fields.len() != 4 {
                return Err(format!(
                    "invalid affine model `{model_text}`; expected STARTUP@RATE_BYTES@TIME_UNITS@exclusive|shared"
                ));
            }
            let payload_bytes = fields[1]
                .parse::<u64>()
                .ok()
                .and_then(NonZeroU64::new)
                .ok_or_else(|| format!("payload rate for `{link_name}` must be positive"))?;
            let time_units = fields[2]
                .parse::<u64>()
                .ok()
                .and_then(NonZeroU64::new)
                .ok_or_else(|| format!("rate time units for `{link_name}` must be positive"))?;
            let exclusive = match fields[3] {
                "exclusive" => true,
                "shared" => false,
                mode => return Err(format!("invalid link mode `{mode}`")),
            };
            link.affine_model = Some(ritl_materialization::AffineIsolatedLinkModel {
                startup: parse_rational_time(fields[0])?,
                payload_bytes,
                time_units,
                exclusive,
                evidence_source: ritl_analysis::EvidenceSource::Assumption,
            });
        }
    }
    ritl_materialization::FiniteMemoryHierarchy::new(stores, links)
        .map_err(|error| error.to_string())
}

fn parse_compute_placements(
    graph: &ritl_execution::ExecutionGraph,
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    text: &str,
) -> Result<Vec<ritl_materialization::StoreId>, String> {
    let mut placements = vec![None; graph.actions.len()];
    for (action_name, store_name) in comma_assignments(text)? {
        let action = graph
            .actions
            .iter()
            .find(|action| action.name == action_name)
            .ok_or_else(|| format!("unknown placed action `{action_name}`"))?;
        let store = hierarchy_store_id(&hierarchy.stores, store_name)?;
        let slot = &mut placements[action.id.0 as usize];
        if slot.replace(store).is_some() {
            return Err(format!("duplicate placement for action `{action_name}`"));
        }
    }
    graph
        .actions
        .iter()
        .map(|action| {
            placements[action.id.0 as usize]
                .ok_or_else(|| format!("missing placement for action `{}`", action.name))
        })
        .collect()
}

fn parse_transfers(
    materialization: &ritl_materialization::MaterializationIr,
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    text: &str,
) -> Result<
    (
        Vec<ritl_materialization::TransferAction>,
        Vec<ritl_materialization::TimedTransfer>,
    ),
    String,
> {
    if text == "none" {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut transfers = Vec::new();
    let mut timed = Vec::new();
    for (index, (name, declaration)) in comma_assignments(text)?.into_iter().enumerate() {
        let fields: Vec<_> = declaration.split('@').map(str::trim).collect();
        if fields.len() != 4 {
            return Err(format!(
                "invalid transfer `{declaration}`; expected VALUE@LINK@START@COMPLETION"
            ));
        }
        let value = materialization_id(materialization, fields[0])?;
        let link = hierarchy
            .links
            .iter()
            .find(|link| link.name == fields[1])
            .map(|link| link.id)
            .ok_or_else(|| format!("unknown transfer link `{}`", fields[1]))?;
        let id = ritl_materialization::TransferId(
            u32::try_from(index).map_err(|_| "too many transfers".to_owned())?,
        );
        transfers.push(ritl_materialization::TransferAction {
            id,
            name: name.to_owned(),
            value,
            link,
        });
        timed.push(ritl_materialization::TimedTransfer {
            transfer: id,
            start: parse_rational_time(fields[2])?,
            completion: parse_rational_time(fields[3])?,
        });
    }
    Ok((transfers, timed))
}

fn parse_augmented_precedence(
    graph: &ritl_execution::ExecutionGraph,
    transfers: &[ritl_materialization::TransferAction],
    text: &str,
) -> Result<Vec<ritl_materialization::AugmentedPrecedenceEdge>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|edge| !edge.is_empty())
        .map(|edge| {
            let (before, after) = edge
                .split_once('<')
                .ok_or_else(|| format!("invalid precedence `{edge}`; expected BEFORE<AFTER"))?;
            Ok(ritl_materialization::AugmentedPrecedenceEdge {
                before: augmented_action_id(graph, transfers, before.trim())?,
                after: augmented_action_id(graph, transfers, after.trim())?,
            })
        })
        .collect()
}

fn parse_initial_placements(
    materialization: &ritl_materialization::MaterializationIr,
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    text: &str,
) -> Result<Vec<ritl_materialization::InitialReplicaPlacement>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            let (value_name, stores_text) = item.split_once('@').ok_or_else(|| {
                format!("invalid initial placement `{item}`; expected VALUE@STORE+STORE")
            })?;
            Ok(ritl_materialization::InitialReplicaPlacement {
                value: materialization_id(materialization, value_name.trim())?,
                stores: stores_text
                    .split('+')
                    .map(str::trim)
                    .map(|name| hierarchy_store_id(&hierarchy.stores, name))
                    .collect::<Result<Vec<_>, _>>()?,
            })
        })
        .collect()
}

fn parse_observations(
    materialization: &ritl_materialization::MaterializationIr,
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    text: &str,
) -> Result<Vec<ritl_materialization::ObservationPlacement>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            let (value_name, store_name) = item
                .split_once('@')
                .ok_or_else(|| format!("invalid observation `{item}`; expected VALUE@STORE"))?;
            Ok(ritl_materialization::ObservationPlacement {
                value: materialization_id(materialization, value_name.trim())?,
                store: hierarchy_store_id(&hierarchy.stores, store_name.trim())?,
            })
        })
        .collect()
}

fn parse_replica_episodes(
    materialization: &ritl_materialization::MaterializationIr,
    graph: &ritl_execution::ExecutionGraph,
    placed: &ritl_materialization::PlacedAugmentedExecution,
    text: &str,
) -> Result<Vec<ritl_materialization::ReplicaEpisode>, String> {
    text.split(';')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .enumerate()
        .map(|(index, item)| {
            let fields: Vec<_> = item.split('@').map(str::trim).collect();
            if fields.len() != 6 {
                return Err(format!(
                    "invalid replica episode `{item}`; expected VALUE@STORE@RESERVED@VALID@END@ORIGIN"
                ));
            }
            let released_at = if fields[4] == "retained" {
                ritl_materialization::ReplicaResidenceEnd::Retained
            } else {
                ritl_materialization::ReplicaResidenceEnd::Finite(parse_rational_time(fields[4])?)
            };
            let origin = if fields[5] == "initial" {
                ritl_materialization::ReplicaOrigin::Initial
            } else if let Some(name) = fields[5].strip_prefix("compute:") {
                let action = graph
                    .actions
                    .iter()
                    .find(|action| action.name == name)
                    .ok_or_else(|| format!("unknown compute origin `{name}`"))?;
                ritl_materialization::ReplicaOrigin::Compute(action.id)
            } else if let Some(name) = fields[5].strip_prefix("copy:") {
                let transfer = placed
                    .transfers
                    .iter()
                    .find(|transfer| transfer.name == name)
                    .ok_or_else(|| format!("unknown copy origin `{name}`"))?;
                ritl_materialization::ReplicaOrigin::Copy(transfer.id)
            } else {
                return Err(format!("invalid replica origin `{}`", fields[5]));
            };
            Ok(ritl_materialization::ReplicaEpisode {
                id: ritl_materialization::ReplicaEpisodeId(
                    u32::try_from(index).map_err(|_| "too many replica episodes".to_owned())?,
                ),
                value: materialization_id(materialization, fields[0])?,
                store: hierarchy_store_id(&placed.hierarchy.stores, fields[1])?,
                reserved_from: parse_rational_time(fields[2])?,
                valid_from: parse_rational_time(fields[3])?,
                released_at,
                origin,
            })
        })
        .collect()
}

fn parse_store_baselines(
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    text: &str,
) -> Result<Vec<ritl_materialization::StoreBaseline>, String> {
    comma_assignments(text)?
        .into_iter()
        .map(|(store_name, capacity)| {
            Ok(ritl_materialization::StoreBaseline {
                store: hierarchy_store_id(&hierarchy.stores, store_name)?,
                footprint: parse_capacity(capacity)?,
            })
        })
        .collect()
}

fn parse_store_set(
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    text: &str,
) -> Result<Vec<ritl_materialization::StoreId>, String> {
    text.split('+')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| hierarchy_store_id(&hierarchy.stores, name))
        .collect()
}

fn parse_rational_time(text: &str) -> Result<ritl_materialization::RationalTime, String> {
    let (numerator, denominator) = text.split_once('/').unwrap_or((text, "1"));
    let numerator = numerator
        .trim()
        .parse::<u64>()
        .map_err(|_| format!("invalid rational-time numerator `{numerator}`"))?;
    let denominator = denominator
        .trim()
        .parse::<u64>()
        .map_err(|_| format!("invalid rational-time denominator `{denominator}`"))?;
    ritl_materialization::RationalTime::new(numerator, denominator)
        .map_err(|error| error.to_string())
}

fn materialization_id(
    materialization: &ritl_materialization::MaterializationIr,
    name: &str,
) -> Result<ritl_materialization::MaterializationId, String> {
    materialization
        .values
        .iter()
        .find(|value| value.name == name)
        .map(|value| value.id)
        .ok_or_else(|| format!("unknown materialization `{name}`"))
}

fn hierarchy_store_id(
    stores: &[ritl_materialization::Store],
    name: &str,
) -> Result<ritl_materialization::StoreId, String> {
    stores
        .iter()
        .find(|store| store.name == name)
        .map(|store| store.id)
        .ok_or_else(|| format!("unknown store `{name}`"))
}

fn augmented_action_id(
    graph: &ritl_execution::ExecutionGraph,
    transfers: &[ritl_materialization::TransferAction],
    name: &str,
) -> Result<ritl_materialization::AugmentedActionId, String> {
    if let Some(action) = graph.actions.iter().find(|action| action.name == name) {
        return Ok(ritl_materialization::AugmentedActionId::Compute(action.id));
    }
    transfers
        .iter()
        .find(|transfer| transfer.name == name)
        .map(|transfer| ritl_materialization::AugmentedActionId::Transfer(transfer.id))
        .ok_or_else(|| format!("unknown augmented action `{name}`"))
}

fn hierarchy_store_name(
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    id: ritl_materialization::StoreId,
) -> &str {
    hierarchy
        .store(id)
        .map_or("<unknown-store>", |store| store.name.as_str())
}

fn hierarchy_link_name(
    hierarchy: &ritl_materialization::FiniteMemoryHierarchy,
    id: ritl_materialization::LinkId,
) -> &str {
    hierarchy
        .link(id)
        .map_or("<unknown-link>", |link| link.name.as_str())
}

fn action_names<'a>(
    graph: &'a ritl_execution::ExecutionGraph,
    trace: &[ritl_hir::ActionId],
) -> Vec<&'a str> {
    trace
        .iter()
        .map(|id| {
            graph
                .action(*id)
                .map_or("<unknown>", |action| action.name.as_str())
        })
        .collect()
}

fn parse_capacity(text: &str) -> Result<ritl_materialization::Bytes, String> {
    let mut parts = text.split_whitespace();
    let amount = parts
        .next()
        .ok_or_else(|| "capacity requires an integer and a binary unit".to_owned())?
        .parse::<u64>()
        .map_err(|_| "capacity amount must be a non-negative u64 integer".to_owned())?;
    let unit = parts
        .next()
        .ok_or_else(|| "capacity unit is missing".to_owned())?;
    if parts.next().is_some() {
        return Err("capacity has trailing tokens".to_owned());
    }
    let multiplier = match unit {
        "B" => 1,
        "KiB" => 1_024,
        "MiB" => 1_048_576,
        "GiB" => 1_073_741_824,
        _ => return Err(format!("invalid capacity unit `{unit}`")),
    };
    amount
        .checked_mul(multiplier)
        .map(ritl_materialization::Bytes)
        .ok_or_else(|| "capacity conversion overflows u64".to_owned())
}

fn format_bytes(bytes: ritl_materialization::Bytes) -> String {
    const GIB: u64 = 1_073_741_824;
    const MIB: u64 = 1_048_576;
    const KIB: u64 = 1_024;
    if bytes.0 == 0 {
        "0 B".to_owned()
    } else if bytes.0.is_multiple_of(GIB) {
        format!("{} GiB", bytes.0 / GIB)
    } else if bytes.0.is_multiple_of(MIB) {
        format!("{} MiB", bytes.0 / MIB)
    } else if bytes.0.is_multiple_of(KIB) {
        format!("{} KiB", bytes.0 / KIB)
    } else {
        format!("{} B", bytes.0)
    }
}

fn io_model_name(model: ritl_io::IoGameModel) -> &'static str {
    match model {
        ritl_io::IoGameModel::NoRecomputation => "no-recomputation",
        ritl_io::IoGameModel::Recomputation => "recomputation",
    }
}

fn io_move_name(
    materialization: &ritl_materialization::MaterializationIr,
    graph: &ritl_execution::ExecutionGraph,
    movement: &ritl_io::IoMove,
) -> String {
    match movement {
        ritl_io::IoMove::Load(value) => {
            format!("load {}", materialization_name(materialization, *value))
        }
        ritl_io::IoMove::Store(value) => {
            format!("store {}", materialization_name(materialization, *value))
        }
        ritl_io::IoMove::Drop(value) => {
            format!("drop {}", materialization_name(materialization, *value))
        }
        ritl_io::IoMove::Compute(action) => format!(
            "compute {}",
            graph
                .action(*action)
                .map_or("<unknown-action>", |action| action.name.as_str())
        ),
    }
}

fn run_gemm_bound(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--n", "--capacity-words", "--block-size"])?;
    let order = parse_positive_u64(required_option(options, "--n")?, "--n")?;
    let capacity = parse_positive_u64(
        required_option(options, "--capacity-words")?,
        "--capacity-words",
    )?;
    let block_size = optional_option(options, "--block-size")?
        .map_or_else(
            || ritl_io::recommended_gemm_block_size(order, capacity),
            |text| {
                parse_positive_u64(text, "--block-size").map_err(|_| {
                    ritl_io::AnalyticalIoError::InvalidBlockSize {
                        block_size: 0,
                        capacity,
                    }
                })
            },
        )
        .map_err(|error| error.to_string())?;
    let lower = ritl_io::classical_gemm_io_lower_bound(order, capacity)
        .map_err(|error| error.to_string())?;
    let upper = ritl_io::blocked_gemm_io_upper_bound(order, capacity, block_size)
        .map_err(|error| error.to_string())?;
    let witness = upper
        .declared_traffic
        .witnesses
        .first()
        .ok_or_else(|| "blocked GEMM construction has no witness".to_owned())?;
    println!("CLASSICAL GEMM I/O: n={order}, M={capacity} scalar words");
    println!("algorithm: classical scalar MAC, execute once");
    println!("boundary: empty fast store; A/B backing; C terminal backing");
    println!("compulsory lower term: {}", lower.compulsory_term);
    println!("geometric lower term: {}", lower.geometric_term);
    println!("certified lower bound: {}", lower.lower_bound.value);
    println!(
        "blocked construction r={block_size}, tiles={}",
        witness.tile_count
    );
    println!("blocked peak fast footprint: {}", witness.peak_fast_words);
    println!(
        "blocked exact traffic: A {} + B {} + C {} = {}",
        witness.a_load_words, witness.b_load_words, witness.c_store_words, witness.total_words
    );
    println!(
        "certified optimum interval: [{}, {}] scalar words",
        lower.lower_bound.value.0, upper.optimum_upper_bound.value.0
    );
    println!("lower role: LowerBound<Words> by DerivedProof");
    println!("construction role: Exact<Words> and UpperBound<Words> by DerivedProof");
    Ok(())
}

fn run_resource_time_bound(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &["--span", "--volumes", "--capacities", "--shared-support"],
    )?;
    let span = parse_bounds_time(required_option(options, "--span")?)?;
    let volumes = parse_rational_list(required_option(options, "--volumes")?, "--volumes")?;
    let actions = vec![ritl_bounds::ResourceAction {
        duration: ritl_bounds::Time::from_units(1),
        instantaneous_demand: volumes,
    }];
    let report = if let Some(support) = optional_option(options, "--shared-support")? {
        if optional_option(options, "--capacities")?.is_some() {
            return Err("choose either --capacities or --shared-support, not both".to_owned());
        }
        let facet = ritl_bounds::CapacityFacet {
            direction: vec![
                ritl_bounds::Rational::from_integer(1);
                actions[0].instantaneous_demand.len()
            ],
            support: parse_bounds_rational(support)?,
        };
        println!("capacity model: shared simplex/facet (sum service <= support)");
        ritl_bounds::coupled_resource_time_lower_bound(&actions, &[facet], span)
    } else {
        let capacities =
            parse_rational_list(required_option(options, "--capacities")?, "--capacities")?;
        println!("capacity model: independent box (overlap allowed)");
        ritl_bounds::independent_resource_time_lower_bound(&actions, &capacities, span)
    }
    .map_err(|error| error.to_string())?;
    println!(
        "mandatory resource-time volumes: {}",
        format_rational_list(&report.mandatory_volumes)
    );
    println!("critical span: {span}");
    println!(
        "certified makespan lower bound: {}",
        report.lower_bound.value
    );
    println!("status: LowerBound<Time> by DerivedProof; not a latency prediction");
    Ok(())
}

fn run_work_span_bound(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--work", "--span", "--processors"])?;
    let work = parse_positive_u128(required_option(options, "--work")?, "--work")?;
    let span = parse_positive_u64(required_option(options, "--span")?, "--span")?;
    let processors = NonZeroU64::new(parse_positive_u64(
        required_option(options, "--processors")?,
        "--processors",
    )?)
    .ok_or_else(|| "--processors must be positive".to_owned())?;
    let report = ritl_bounds::declared_work_span_bounds(work, span, processors)
        .map_err(|error| error.to_string())?;
    println!("WORK/SPAN: W={work}, L={span}, p={processors}");
    println!("average parallelism W/L: {}", report.average_parallelism);
    println!(
        "certified lower bound max(L,W/p): {}",
        report.lower_bound.value
    );
    println!(
        "Brent-Graham list-schedule upper bound: {}",
        report.list_schedule_upper_bound.value
    );
    println!("roles: LowerBound<Time> and UpperBound<Time> by DerivedProof");
    Ok(())
}

fn run_roofline_bound(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--operations",
            "--bytes",
            "--compute-rate",
            "--bandwidth-rate",
        ],
    )?;
    let operations =
        parse_positive_u128(required_option(options, "--operations")?, "--operations")?;
    let bytes = parse_positive_u128(required_option(options, "--bytes")?, "--bytes")?;
    let compute_rate = parse_positive_u128(
        required_option(options, "--compute-rate")?,
        "--compute-rate",
    )?;
    let bandwidth_rate = parse_positive_u128(
        required_option(options, "--bandwidth-rate")?,
        "--bandwidth-rate",
    )?;
    let report = ritl_bounds::roofline_service_envelope(
        ritl_bounds::Operations(operations),
        ritl_bounds::ByteCount(bytes),
        ritl_bounds::OperationRate::new(compute_rate, 1).map_err(|error| error.to_string())?,
        ritl_bounds::ByteRate::new(bandwidth_rate, 1).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    println!("ROOFLINE SERVICE ENVELOPE");
    println!("compute service F/Pi: {}", report.compute_service_time);
    println!("payload service Q/beta: {}", report.bandwidth_service_time);
    println!(
        "operational intensity F/Q: {}",
        report.operational_intensity
    );
    println!("ridge intensity Pi/beta: {}", report.ridge_intensity);
    println!(
        "certified time lower bound: {}",
        report.time_lower_bound.value
    );
    println!(
        "attained operation-rate upper bound: {}",
        report.attained_operation_rate_upper_bound.value
    );
    println!("status: service envelope only; no branch is claimed attainable");
    Ok(())
}

fn run_message_bound(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &["--payloads", "--startup", "--bandwidth-rate", "--lanes"],
    )?;
    let messages = parse_u128_list(required_option(options, "--payloads")?, "--payloads")?
        .into_iter()
        .map(ritl_bounds::ByteCount)
        .collect::<Vec<_>>();
    let startup = parse_bounds_time(required_option(options, "--startup")?)?;
    let rate = parse_positive_u128(
        required_option(options, "--bandwidth-rate")?,
        "--bandwidth-rate",
    )?;
    let lanes = NonZeroU64::new(parse_positive_u64(
        required_option(options, "--lanes")?,
        "--lanes",
    )?)
    .ok_or_else(|| "--lanes must be positive".to_owned())?;
    let report = ritl_bounds::affine_message_service_lower_bound(
        &messages,
        startup,
        ritl_bounds::ByteRate::new(rate, 1).map_err(|error| error.to_string())?,
        lanes,
    )
    .map_err(|error| error.to_string())?;
    println!("AFFINE MESSAGE SERVICE");
    println!(
        "messages: {}, payload: {} bytes",
        report.message_count, report.payload.0
    );
    println!("total occupied lane service: {}", report.total_lane_service);
    println!("service volume / lanes: {}", report.volume_per_lane);
    println!("longest indivisible message: {}", report.longest_message);
    println!(
        "certified makespan lower bound: {}",
        report.lower_bound.value
    );
    println!("startup role: occupied lane service, not propagation-only delay");
    Ok(())
}

fn run_duplex_bound(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--outbound",
            "--inbound",
            "--mode",
            "--outbound-rate",
            "--inbound-rate",
            "--aggregate-rate",
        ],
    )?;
    let outbound = parse_positive_u128(required_option(options, "--outbound")?, "--outbound")?;
    let inbound = parse_positive_u128(required_option(options, "--inbound")?, "--inbound")?;
    let mode = required_option(options, "--mode")?;
    let model = match mode {
        "full" => {
            if optional_option(options, "--aggregate-rate")?.is_some() {
                return Err("full-duplex mode does not accept --aggregate-rate".to_owned());
            }
            ritl_bounds::DuplexServiceModel::IndependentFullDuplex {
                outbound_rate: ritl_bounds::ByteRate::new(
                    parse_positive_u128(
                        required_option(options, "--outbound-rate")?,
                        "--outbound-rate",
                    )?,
                    1,
                )
                .map_err(|error| error.to_string())?,
                inbound_rate: ritl_bounds::ByteRate::new(
                    parse_positive_u128(
                        required_option(options, "--inbound-rate")?,
                        "--inbound-rate",
                    )?,
                    1,
                )
                .map_err(|error| error.to_string())?,
            }
        }
        "half" => {
            if optional_option(options, "--outbound-rate")?.is_some()
                || optional_option(options, "--inbound-rate")?.is_some()
            {
                return Err("half-duplex mode accepts only the shared --aggregate-rate".to_owned());
            }
            ritl_bounds::DuplexServiceModel::SharedHalfDuplex {
                aggregate_rate: ritl_bounds::ByteRate::new(
                    parse_positive_u128(
                        required_option(options, "--aggregate-rate")?,
                        "--aggregate-rate",
                    )?,
                    1,
                )
                .map_err(|error| error.to_string())?,
            }
        }
        _ => return Err("--mode must be `full` or `half`".to_owned()),
    };
    let lower = ritl_bounds::duplex_payload_lower_bound(
        ritl_bounds::ByteCount(outbound),
        ritl_bounds::ByteCount(inbound),
        model,
    )
    .map_err(|error| error.to_string())?;
    println!("DUPLEX SERVICE: mode={mode}, outbound={outbound}, inbound={inbound}");
    println!("certified makespan lower bound: {}", lower.value);
    println!(
        "combination law: {}",
        if mode == "full" {
            "maximum of independent directions"
        } else {
            "sum on one shared aggregate service"
        }
    );
    println!("status: LowerBound<Time> by DerivedProof");
    Ok(())
}

fn run_transformation_rebuild_map(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--classes"])?;
    let classes = required_option(options, "--classes")?
        .split(',')
        .map(|class| match class {
            "scheduling" => Ok(ritl_transform::TransformationClass::Scheduling),
            "structural" => Ok(ritl_transform::TransformationClass::Structural),
            "storage" => Ok(ritl_transform::TransformationClass::Storage),
            "placement-layout" => Ok(ritl_transform::TransformationClass::PlacementAndLayout),
            "numerical" => Ok(ritl_transform::TransformationClass::Numerical),
            _ => Err(format!(
                "unknown transformation class `{class}`; expected scheduling, structural, storage, placement-layout, or numerical"
            )),
        })
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    if classes.is_empty() {
        return Err("--classes must contain at least one transformation class".to_owned());
    }
    let required = ritl_transform::required_rebuild_components(&classes);
    println!("TRANSFORMATION REBUILD MAP");
    println!(
        "classes: {}",
        classes
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("required rebuilt fields:");
    for component in required {
        println!("  - {component}");
    }
    println!("rule: transformed resource claims need fresh derivation artifacts");
    Ok(())
}

fn run_fusion_capacity(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--input-bytes",
            "--intermediate-bytes",
            "--output-bytes",
            "--first-workspace",
            "--second-workspace",
            "--fused-workspace",
            "--capacity",
        ],
    )?;
    let parse = |name| parse_nonnegative_u128(required_option(options, name)?, name);
    let report = ritl_transform::analyze_fusion_capacity(
        parse("--input-bytes")?,
        parse("--intermediate-bytes")?,
        parse("--output-bytes")?,
        parse("--first-workspace")?,
        parse("--second-workspace")?,
        parse("--fused-workspace")?,
        parse("--capacity")?,
    )
    .map_err(|error| error.to_string())?;
    let effect = report.value;
    println!("FUSION CAPACITY EFFECT");
    println!("unfused peak: {} bytes", effect.unfused_peak);
    println!("fused peak: {} bytes", effect.fused_peak);
    println!("capacity: {} bytes", effect.capacity);
    println!("unfused feasible: {}", effect.unfused_feasible);
    println!("fused feasible: {}", effect.fused_feasible);
    println!("status: Exact capacity ledger; no unconditional time or memory improvement claim");
    Ok(())
}

fn run_stencil_tiling(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--outputs", "--tile-size", "--scalar-bytes"])?;
    let ledger = ritl_transform::stencil_tiling_exact_ledger(
        parse_positive_u128(required_option(options, "--outputs")?, "--outputs")?,
        parse_positive_u128(required_option(options, "--tile-size")?, "--tile-size")?,
        parse_positive_u128(
            required_option(options, "--scalar-bytes")?,
            "--scalar-bytes",
        )?,
    )
    .map_err(|error| error.to_string())?
    .value;
    println!("ONE-DIMENSIONAL STENCIL TILING");
    println!("tiles: {}", ledger.tile_count);
    println!("exact payload: {} bytes", ledger.payload_bytes);
    println!("exact messages: {}", ledger.message_count);
    println!("exact launches: {}", ledger.launch_count);
    println!("tile footprint: {} bytes", ledger.tile_footprint_bytes);
    println!("status: Exact plan ledger for the declared independent no-halo-retention plan");
    Ok(())
}

fn run_row_padding(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &["--rows", "--columns", "--element-bytes", "--alignment"],
    )?;
    let layout = ritl_transform::row_padded_layout(
        parse_positive_u128(required_option(options, "--rows")?, "--rows")?,
        parse_positive_u128(required_option(options, "--columns")?, "--columns")?,
        parse_positive_u128(
            required_option(options, "--element-bytes")?,
            "--element-bytes",
        )?,
        parse_positive_u128(required_option(options, "--alignment")?, "--alignment")?,
    )
    .map_err(|error| error.to_string())?
    .value;
    println!("ROW-PADDED PHYSICAL LAYOUT");
    println!("row stride: {} bytes", layout.row_stride_bytes);
    println!("footprint: {} bytes", layout.footprint_bytes);
    println!("padding: {} bytes", layout.padding_bytes);
    println!("status: Exact footprint ledger; alignment alone is not a time improvement proof");
    Ok(())
}

fn run_error_budget(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--etas", "--lipschitz", "--budget"])?;
    let errors = parse_rational_list(required_option(options, "--etas")?, "--etas")?;
    let lipschitz = parse_rational_list(required_option(options, "--lipschitz")?, "--lipschitz")?;
    let artifacts = |prefix: &str, count: usize| {
        (0..count)
            .map(|index| ritl_hash::sha256(format!("cli:{prefix}:{index}").as_bytes()))
            .collect::<Vec<_>>()
    };
    let evidence = ritl_transform::ReachableDomainEvidence {
        exact_reachable_domain: ritl_hash::sha256(b"cli:exact-reachable-domain"),
        transformed_reachable_domain: ritl_hash::sha256(b"cli:transformed-reachable-domain"),
        local_error_certificates: artifacts("eta", errors.len()),
        lipschitz_certificates: artifacts("lipschitz", lipschitz.len()),
        domains_cover_both_executions: true,
        norm_chain_compatible: true,
    };
    let bound = ritl_transform::propagate_numerical_error(&errors, &lipschitz, &evidence)
        .map_err(|error| error.to_string())?
        .value;
    let budget = parse_bounds_rational(required_option(options, "--budget")?)?;
    println!("NUMERICAL ERROR PROPAGATION");
    println!("certified upper bound: {bound}");
    println!("budget: {budget}");
    match ritl_transform::assess_numerical_budget(bound, budget) {
        ritl_transform::NumericalBudgetAssessment::Certified { .. } => {
            println!("assessment: certified within budget");
        }
        ritl_transform::NumericalBudgetAssessment::InsufficientCertificate { .. } => {
            println!("assessment: insufficient certificate; this is not an observed violation");
        }
    }
    println!("status: UpperBound<Rational> by DerivedProof");
    Ok(())
}

fn run_compose_error(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--initial", "--relative"])?;
    let initial = parse_bounds_rational(required_option(options, "--initial")?)?;
    let relative = parse_rational_list(required_option(options, "--relative")?, "--relative")?;
    let domain = cli_artifact("compose-domain");
    let mut previous = cli_artifact("execution-0");
    let steps = relative
        .iter()
        .enumerate()
        .map(|(index, bound)| {
            let transformed = cli_artifact(&format!("execution-{}", index + 1));
            let step = ritl_transform::RelativeDiscrepancyCertificate {
                reference_execution: previous,
                transformed_execution: transformed,
                domain,
                transformed_safe_on_domain: true,
                upper_bound: *bound,
                certificate_artifact: cli_artifact(&format!("relative-certificate-{index}")),
            };
            previous = transformed;
            step
        })
        .collect::<Vec<_>>();
    let result = ritl_transform::compose_transformation_error(
        cli_artifact("execution-0"),
        domain,
        initial,
        true,
        &steps,
        &ritl_transform::PseudometricEvidence {
            observable_space: cli_artifact("observable-space"),
            triangle_inequality_certified: true,
            certificate_artifact: cli_artifact("pseudometric-certificate"),
        },
    )
    .map_err(|error| error.to_string())?;
    println!("TRANSFORMATION ERROR COMPOSITION");
    println!("initial refinement bound: {initial}");
    println!("relative bounds: {}", format_rational_list(&relative));
    println!("composed bound: {}", result.value);
    println!("status: UpperBound<Rational> by DerivedProof; not an exact error identity");
    Ok(())
}

fn run_pareto_frontier(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--axes", "--vectors"])?;
    let axes = required_option(options, "--axes")?
        .split(',')
        .map(str::trim)
        .map(|name| {
            if name.is_empty() {
                Err("--axes contains an empty coordinate".to_owned())
            } else {
                Ok(ritl_transform::ResourceAxis {
                    name: name.to_owned(),
                    unit: "declared-unit".to_owned(),
                })
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    if axes.is_empty() {
        return Err("--axes must contain at least one coordinate".to_owned());
    }
    let declarations = cli_comparability_declarations();
    let declarations_id = declarations.fingerprint();
    let mut names = std::collections::BTreeMap::new();
    let nodes = required_option(options, "--vectors")?
        .split(';')
        .enumerate()
        .map(|(index, entry)| {
            let (name, raw_values) = entry
                .split_once(':')
                .ok_or_else(|| format!("invalid vector `{entry}`; expected name:v1,v2"))?;
            let name = name.trim();
            if name.is_empty() {
                return Err("Pareto node name must not be empty".to_owned());
            }
            let id = cli_artifact(&format!("pareto-node-{name}"));
            if names.insert(id, name.to_owned()).is_some() {
                return Err(format!("duplicate Pareto node `{name}`"));
            }
            let values = raw_values
                .split(',')
                .map(str::trim)
                .map(parse_bounds_rational)
                .collect::<Result<Vec<_>, _>>()?;
            if values.len() != axes.len() {
                return Err(format!(
                    "node `{name}` has {} values for {} axes",
                    values.len(),
                    axes.len()
                ));
            }
            Ok(ritl_transform::TransformationGraphNode {
                id,
                implementation_record: cli_artifact(&format!("pareto-record-{name}")),
                feasible_plan: cli_artifact(&format!("pareto-plan-{name}")),
                comparability_declarations: declarations_id,
                admissibility_artifact: cli_artifact(&format!("pareto-admissible-{name}")),
                feasibility_artifact: cli_artifact(&format!("pareto-feasible-{name}")),
                fully_specified_plan: true,
                resources: ritl_transform::JointExactResourceVector {
                    axes: axes.clone(),
                    values,
                    jointly_attained_derivation: cli_artifact(&format!(
                        "pareto-vector-{index}-{name}"
                    )),
                },
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let graph = ritl_transform::certify_transformation_graph(declarations, nodes, Vec::new())
        .map_err(|error| error.to_string())?
        .value;
    let result = ritl_transform::certify_safe_pareto_pruning(
        &graph,
        &ritl_transform::MonotoneObjectiveEvidence {
            objective: cli_artifact("pareto-monotone-objective"),
            coordinatewise_nondecreasing: true,
            monotonicity_artifact: cli_artifact("pareto-monotonicity-proof"),
        },
    )
    .map_err(|error| error.to_string())?
    .value;
    let display = |ids: &[ritl_hash::Digest]| {
        ids.iter()
            .map(|id| names.get(id).map_or("<unknown>", String::as_str))
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("CERTIFIED PARETO FRONTIER");
    println!("frontier: {}", display(&result.frontier));
    println!("dominated: {}", display(&result.dominated));
    println!("status: Exact pruning certificate for jointly attained comparable vectors");
    Ok(())
}

fn run_decision_sandwich(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--lower", "--upper", "--deadline", "--unit"])?;
    let lower_value = parse_bounds_rational(required_option(options, "--lower")?)?;
    let upper_text = required_option(options, "--upper")?;
    let upper_value = if upper_text == "none" || upper_text == "inf" {
        None
    } else {
        Some(parse_bounds_rational(upper_text)?)
    };
    let deadline = parse_bounds_rational(required_option(options, "--deadline")?)?;
    let unit = required_option(options, "--unit")?;
    if unit.trim().is_empty() {
        return Err("--unit must not be empty".to_owned());
    }
    let declarations = cli_comparability_declarations();
    let declarations_id = declarations.fingerprint();
    let node_id = cli_artifact("decision-node");
    let graph = ritl_transform::certify_transformation_graph(
        declarations,
        vec![ritl_transform::TransformationGraphNode {
            id: node_id,
            implementation_record: cli_artifact("decision-record"),
            feasible_plan: cli_artifact("decision-plan"),
            comparability_declarations: declarations_id,
            admissibility_artifact: cli_artifact("decision-admissible"),
            feasibility_artifact: cli_artifact("decision-feasible"),
            fully_specified_plan: true,
            resources: ritl_transform::JointExactResourceVector {
                axes: vec![ritl_transform::ResourceAxis {
                    name: "objective".to_owned(),
                    unit: unit.to_owned(),
                }],
                values: vec![upper_value.unwrap_or(lower_value)],
                jointly_attained_derivation: cli_artifact("decision-vector"),
            },
        }],
        Vec::new(),
    )
    .map_err(|error| error.to_string())?
    .value;
    let instance = ritl_transform::DeterministicDecisionInstance {
        semantic_and_numerical_contract: cli_artifact("decision-contract"),
        hardware_and_resource_model: cli_artifact("decision-hardware"),
        candidate_graph: graph.graph_fingerprint,
        hard_feasibility_constraints: cli_artifact("decision-constraints"),
        objective: ritl_transform::ObjectiveDeclaration {
            name: "declared objective".to_owned(),
            unit: unit.to_owned(),
            objective_artifact: cli_artifact("decision-objective"),
            coordinatewise_nondecreasing: true,
        },
        deadline,
        observation_boundary: cli_artifact("decision-boundary"),
        workload: cli_artifact("decision-workload"),
        accounting_conventions: cli_artifact("decision-accounting"),
    };
    let instance_id = instance.fingerprint();
    let lower = ritl_transform::CertifiedFamilyLowerBound {
        decision_instance: instance_id,
        objective: instance.objective.objective_artifact,
        value: lower_value,
        covers_whole_declared_family: true,
        derivation_artifact: cli_artifact("decision-lower-proof"),
    };
    let upper = upper_value.map_or(
        ritl_transform::ConstructedUpperEndpoint::NoConstructedPlan,
        |value| {
            ritl_transform::ConstructedUpperEndpoint::Finite(
                ritl_transform::ConstructedPlanObjective {
                    decision_instance: instance_id,
                    objective: instance.objective.objective_artifact,
                    graph_node: node_id,
                    value,
                    exact_plan_derivation: cli_artifact("decision-upper-proof"),
                    hard_constraints_satisfied_artifact: cli_artifact(
                        "decision-hard-constraints-proof",
                    ),
                },
            )
        },
    );
    let result = ritl_transform::certify_decision_sandwich(&instance, &graph, &lower, &upper)
        .map_err(|error| error.to_string())?;
    println!("DETERMINISTIC DECISION SANDWICH");
    println!("lower bound: {} {unit}", result.lower);
    println!(
        "constructed upper: {}",
        result
            .upper
            .map_or_else(|| "none".to_owned(), |value| format!("{value} {unit}"))
    );
    println!("deadline: {} {unit}", result.deadline);
    println!(
        "decision: {}",
        match result.outcome {
            ritl_transform::DeadlineOutcome::RejectDeclaredFamily => "reject declared family",
            ritl_transform::DeadlineOutcome::CertifyConstructedPlan => "certify constructed plan",
            ritl_transform::DeadlineOutcome::Undecided => "undecided",
        }
    );
    println!("optimum closed: {}", result.optimum_closed);
    if let Some(gap) = result.multiplicative_proof_gap {
        println!("multiplicative proof gap: {gap}");
    }
    println!("status: deterministic analytical certificate; no stochastic percentile claim");
    Ok(())
}

fn cli_artifact(name: &str) -> ritl_hash::Digest {
    ritl_hash::sha256(format!("ritl-cli:{name}").as_bytes())
}

fn cli_comparability_declarations() -> ritl_transform::ComparabilityDeclarations {
    ritl_transform::ComparabilityDeclarations {
        semantic_graph: cli_artifact("semantic-graph"),
        parameter_valuation: cli_artifact("parameter-valuation"),
        input_domain: cli_artifact("input-domain"),
        numerical_contract_and_budget: cli_artifact("numerical-contract-and-budget"),
        hardware_model: cli_artifact("hardware-model"),
        boundary_placements: cli_artifact("boundary-placements"),
        workload: cli_artifact("workload"),
        accounting_conventions: cli_artifact("accounting-conventions"),
    }
}

fn run_reduction_demand(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--n", "--scalar-bytes"])?;
    let input_count = parse_positive_u128(required_option(options, "--n")?, "--n")?;
    let scalar_bytes = parse_positive_u128(
        required_option(options, "--scalar-bytes")?,
        "--scalar-bytes",
    )?;
    let demands = ritl_kernel_demand::monoid_reduction_demands(input_count, scalar_bytes)
        .map_err(|error| error.to_string())?;
    println!("MACHINE-OPEN MONOID REDUCTION DEMAND");
    println!("n={input_count}, scalar width={scalar_bytes} bytes");
    println!("candidate | P | F_oplus | D_oplus | B_raw | Q_B | N_B | I_B");
    for result in &demands {
        let witness = result
            .witnesses
            .first()
            .ok_or_else(|| "reduction demand has no candidate witness".to_owned())?;
        let demand = &result.value;
        let intensity = ritl_kernel_demand::boundary_specific_intensity(demand)
            .map_err(|error| error.to_string())?;
        println!(
            "{} | {} | {} | {} | {} B | {} B | {} | {} op/B",
            witness.candidate,
            demand.persistent_parameter_count,
            demand.operation_multiset["monoid_apply"],
            demand.primitive_operation_dependency_depth,
            demand.raw_working_storage_bytes,
            demand.abstract_boundary_payload_bytes,
            demand.abstract_boundary_event_count,
            intensity
        );
    }
    let latency = ritl_kernel_demand::latency_ordering_from_machine_open_demands(
        demands
            .iter()
            .filter_map(|result| result.witnesses.first().map(|witness| witness.candidate))
            .collect(),
    );
    println!("latency ordering: OPEN ({})", latency.reason);
    println!("status: exact candidate-relative demand; no machine binding or prediction");
    Ok(())
}

fn run_affine_record(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--n", "--scalar-bytes"])?;
    let element_count = parse_positive_u128(required_option(options, "--n")?, "--n")?;
    let scalar_bytes = parse_positive_u128(
        required_option(options, "--scalar-bytes")?,
        "--scalar-bytes",
    )?;
    let extraction = ritl_kernel_demand::affine_kernel_record(element_count, scalar_bytes)
        .map_err(|error| error.to_string())?;
    let audit = ritl_kernel_demand::audit_kernel_demand_record(&extraction)
        .map_err(|error| error.to_string())?;
    println!("MACHINE-OPEN KERNEL DEMAND RECORD");
    println!(
        "normative source: Chapter 6, revision {}",
        ritl_kernel_demand::CHAPTER_6_COMPLETE_REVISION
    );
    println!("fixture: Exercise 6.3, y_i = alpha*x_i + z_i, n={element_count}");
    println!("augmented actions: {}", audit.action_count);
    println!("precedence edges: {}", audit.precedence_edge_count);
    println!(
        "typed work: multiply={}, add={}",
        audit.total_typed_work["multiply"], audit.total_typed_work["add"]
    );
    println!(
        "raw allocations: 4 individual words, {} byte(s) total; simultaneity witness retained",
        audit.raw_allocation_bytes
    );
    for (index, boundary) in extraction.record.abstract_boundaries.iter().enumerate() {
        let summary = &audit.boundary_summaries[&boundary.boundary];
        let name = if index == 0 { "parameter" } else { "data" };
        println!(
            "boundary {name}: {} logical byte(s), {} declared event(s)",
            summary.payload_bytes, summary.event_count
        );
    }
    println!(
        "field certificates: {} (status/unit/hypotheses/witness/provenance audited)",
        audit.certificate_entry_count
    );
    println!("record fingerprint: {}", audit.record_fingerprint);
    println!("contains machine supply: {}", audit.contains_machine_supply);
    println!(
        "status: complete candidate-relative Chapter 6 record; no machine binding or latency claim"
    );
    Ok(())
}

fn run_access_affine(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--batch",
            "--width",
            "--x-bytes",
            "--bias-bytes",
            "--y-bytes",
        ],
    )?;
    let batch = parse_positive_u128(required_option(options, "--batch")?, "--batch")?;
    let width = parse_positive_u128(required_option(options, "--width")?, "--width")?;
    let x_bytes = parse_positive_u128(required_option(options, "--x-bytes")?, "--x-bytes")?;
    let bias_bytes =
        parse_positive_u128(required_option(options, "--bias-bytes")?, "--bias-bytes")?;
    let y_bytes = parse_positive_u128(required_option(options, "--y-bytes")?, "--y-bytes")?;
    let ledger =
        ritl_kernel_demand::broadcast_affine_ledger(batch, width, x_bytes, bias_bytes, y_bytes)
            .map_err(|error| error.to_string())?
            .value;
    println!("FINITE ACCESS CALCULUS - BROADCAST AFFINE");
    println!("shape: B={batch}, H={width}");
    println!("object | role | references | distinct | multiplicity");
    println!(
        "X | read | {} | {} | 1",
        ledger.x_access.reference_count, ledger.x_access.distinct_element_count
    );
    println!(
        "beta | read | {} | {} | {}",
        ledger.bias_access.reference_count, ledger.bias_access.distinct_element_count, batch
    );
    println!(
        "Y | write | {} | {} | 1",
        ledger.y_access.reference_count, ledger.y_access.distinct_element_count
    );
    println!("typed work: add={}", ledger.typed_work["add"]);
    println!(
        "once-crossing logical payload: {} bytes",
        ledger.once_crossing_payload_bytes
    );
    println!("status: exact finite access identities; references do not imply traffic");
    Ok(())
}

fn run_stencil_demand(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--n", "--scalar-bytes"])?;
    let input_count = parse_positive_u128(required_option(options, "--n")?, "--n")?;
    let scalar_bytes = parse_positive_u128(
        required_option(options, "--scalar-bytes")?,
        "--scalar-bytes",
    )?;
    let ledgers = ritl_kernel_demand::sliding_stencil_ledgers(input_count, scalar_bytes)
        .map_err(|error| error.to_string())?;
    println!("MACHINE-OPEN SLIDING STENCIL DEMAND");
    println!("n={input_count}, scalar width={scalar_bytes} bytes");
    println!("candidate | input refs | distinct inputs | additions | payload | events | raw");
    for result in ledgers {
        let ledger = result.value;
        let name = match ledger.candidate {
            ritl_kernel_demand::StencilCandidate::SlidingWindow => "S: sliding window",
            ritl_kernel_demand::StencilCandidate::SeparateScalarLoads => "L: separate loads",
        };
        let raw = ledger
            .raw_working_storage_bytes
            .map_or_else(|| "not asserted".to_owned(), |bytes| format!("{bytes} B"));
        println!(
            "{name} | {} | {} | {} | {} B | {} | {raw}",
            ledger.input_references,
            ledger.distinct_input_elements,
            ledger.additions,
            ledger.boundary_payload_bytes,
            ledger.boundary_event_count
        );
    }
    println!("status: exact declared event plans; no cache or physical transaction claim");
    Ok(())
}

fn run_contraction_ledger(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--rows",
            "--reduction",
            "--columns",
            "--row-tile",
            "--reduction-tile",
            "--column-tile",
            "--scalar-bytes",
        ],
    )?;
    let shape = ritl_kernel_demand::DenseContractionShape {
        rows: parse_positive_u128(required_option(options, "--rows")?, "--rows")?,
        reduction: parse_positive_u128(required_option(options, "--reduction")?, "--reduction")?,
        columns: parse_positive_u128(required_option(options, "--columns")?, "--columns")?,
        scalar_bytes: parse_positive_u128(
            required_option(options, "--scalar-bytes")?,
            "--scalar-bytes",
        )?,
    };
    let tiles = ritl_kernel_demand::ContractionTiles {
        row_tile: parse_positive_u128(required_option(options, "--row-tile")?, "--row-tile")?,
        reduction_tile: parse_positive_u128(
            required_option(options, "--reduction-tile")?,
            "--reduction-tile",
        )?,
        column_tile: parse_positive_u128(
            required_option(options, "--column-tile")?,
            "--column-tile",
        )?,
    };
    let result = ritl_kernel_demand::tiled_contraction_ledgers(shape, tiles)
        .map_err(|error| error.to_string())?;
    let ledger = result.value;
    println!("MACHINE-OPEN TILED CONTRACTION LEDGERS");
    println!(
        "shape: R={}, D={}, H={}, scalar width={} bytes",
        shape.rows, shape.reduction, shape.columns, shape.scalar_bytes
    );
    println!(
        "tiles: r={}, d={}, h={} -> p={}, q={}, s={}",
        tiles.row_tile,
        tiles.reduction_tile,
        tiles.column_tile,
        ledger.row_tile_count,
        ledger.column_tile_count,
        ledger.reduction_tile_count
    );
    println!(
        "typed work: multiply={}, add={}",
        ledger.work.multiplications, ledger.work.additions
    );
    println!(
        "common raw working storage: {} bytes",
        ledger.raw_working_storage_bytes
    );
    println!("candidate | logical payload | declared events");
    println!(
        "O: output-stationary | {} B | {}",
        ledger.output_stationary.payload_bytes, ledger.output_stationary.event_count
    );
    println!(
        "G: weight-stationary groups | {} B | {}",
        ledger.weight_stationary.payload_bytes, ledger.weight_stationary.event_count
    );
    let difference = match ledger.payload_difference {
        ritl_kernel_demand::PayloadDifference::OutputStationaryLowerBy(bytes) => {
            format!("O uses {bytes} fewer payload bytes")
        }
        ritl_kernel_demand::PayloadDifference::Equal => "equal payload".to_owned(),
        ritl_kernel_demand::PayloadDifference::WeightStationaryLowerBy(bytes) => {
            format!("G uses {bytes} fewer payload bytes")
        }
    };
    println!("payload comparison: {difference}");
    println!(
        "payload/event Pareto relation: {:?}",
        ledger.movement_pareto_relation
    );
    println!("status: exact candidate-relative ledgers; no stationary-dataflow or latency theorem");
    Ok(())
}

fn run_pointwise_work(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--points", "--coordinate", "--per-point"])?;
    let points = parse_positive_u128(required_option(options, "--points")?, "--points")?;
    let coordinate = required_option(options, "--coordinate")?;
    let per_point =
        parse_nonnegative_u128(required_option(options, "--per-point")?, "--per-point")?;
    let result = ritl_kernel_demand::pointwise_typed_work(
        points,
        std::collections::BTreeMap::from([(coordinate.to_owned(), per_point)]),
    )
    .map_err(|error| error.to_string())?;
    println!("MACHINE-OPEN POINTWISE WORK");
    println!("output points: {points}");
    println!("coordinate: {coordinate}");
    println!("per point: {per_point}");
    println!("aggregate: {}", result.value.aggregate[coordinate]);
    println!("status: exact Equation 6.41 identity; no elapsed-time claim");
    Ok(())
}

fn run_row_reduction(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--rows",
            "--width",
            "--association",
            "--reassociation-permitted",
        ],
    )?;
    let rows = parse_positive_u128(required_option(options, "--rows")?, "--rows")?;
    let width = parse_positive_u128(required_option(options, "--width")?, "--width")?;
    let association_name = required_option(options, "--association")?;
    let association = match association_name {
        "left" => ritl_kernel_demand::ReductionAssociation::IncreasingLeftFold,
        "balanced" => ritl_kernel_demand::ReductionAssociation::OrderPreservingBalancedTree,
        _ => {
            return Err(format!(
                "unknown association `{association_name}`; expected left or balanced"
            ))
        }
    };
    let reassociation_permitted = parse_bool(
        required_option(options, "--reassociation-permitted")?,
        "--reassociation-permitted",
    )?;
    let demand =
        ritl_kernel_demand::row_reduction_demand(rows, width, association, reassociation_permitted)
            .map_err(|error| error.to_string())?
            .value;
    println!("MACHINE-OPEN ROW REDUCTION");
    println!("shape: R={rows}, D={width}");
    println!("association: {association_name}");
    println!("primitive applications: {}", demand.operation_count);
    println!("local primitive depth: {}", demand.local_primitive_depth);
    println!(
        "numerical reassociation permitted: {}",
        demand.association_permitted_by_numerical_contract
    );
    println!("elapsed time claimed: {}", demand.elapsed_time_claimed);
    Ok(())
}

fn run_layernorm_demand(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--rows", "--width", "--scalar-bytes"])?;
    let rows = parse_positive_u128(required_option(options, "--rows")?, "--rows")?;
    let width = parse_positive_u128(required_option(options, "--width")?, "--width")?;
    let scalar_bytes = parse_positive_u128(
        required_option(options, "--scalar-bytes")?,
        "--scalar-bytes",
    )?;
    let demand = ritl_kernel_demand::two_pass_layer_normalization_demand(rows, width, scalar_bytes)
        .map_err(|error| error.to_string())?
        .value;
    println!("MACHINE-OPEN TWO-PASS LAYER NORMALIZATION");
    println!("shape: R={rows}, D={width}, scalar width={scalar_bytes} bytes");
    println!(
        "typed work: add={}, subtract={}, multiply={}, rsqrt={}",
        demand.work.additions,
        demand.work.subtractions,
        demand.work.multiplications,
        demand.work.reciprocal_square_roots
    );
    println!(
        "X accesses: references={}, distinct={}",
        demand.accesses.input_references, demand.accesses.input_distinct_elements
    );
    println!("candidate | X payload | X events | retained row");
    for candidate in &demand.input_candidates {
        let (name, retained) = match candidate.candidate {
            ritl_kernel_demand::LayerNormalizationInputCandidate::RetainRow => (
                "Lrow",
                candidate
                    .retained_input_row_bytes
                    .map_or_else(|| "none".to_owned(), |bytes| format!("{bytes} B")),
            ),
            ritl_kernel_demand::LayerNormalizationInputCandidate::StreamThreePasses => {
                ("Lstream", "none".to_owned())
            }
        };
        println!(
            "{name} | {} B | {} | {retained}",
            candidate.input_payload_bytes, candidate.input_event_count
        );
    }
    println!("status: exact Equations 6.43-6.45; scalar-statistics storage remains open");
    Ok(())
}

fn run_kernel_compose(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--coordinate",
            "--work-a",
            "--work-b",
            "--forward-payload",
            "--reverse-payload",
            "--intermediate-bytes",
        ],
    )?;
    let coordinate = required_option(options, "--coordinate")?;
    let work_a = parse_nonnegative_u128(required_option(options, "--work-a")?, "--work-a")?;
    let work_b = parse_nonnegative_u128(required_option(options, "--work-b")?, "--work-b")?;
    let forward_payload = parse_positive_u128(
        required_option(options, "--forward-payload")?,
        "--forward-payload",
    )?;
    let reverse_payload = parse_positive_u128(
        required_option(options, "--reverse-payload")?,
        "--reverse-payload",
    )?;
    let intermediate = parse_positive_u128(
        required_option(options, "--intermediate-bytes")?,
        "--intermediate-bytes",
    )?;
    let result = ritl_kernel_demand::certify_materialized_fused_composition(
        &ritl_kernel_demand::MaterializedCompositionInputs {
            work_a: std::collections::BTreeMap::from([(coordinate.to_owned(), work_a)]),
            work_b: std::collections::BTreeMap::from([(coordinate.to_owned(), work_b)]),
            forward_payload_bytes: forward_payload,
            reverse_payload_bytes: reverse_payload,
            intermediate_payload_bytes: intermediate,
            refinement_certificate: cli_artifact("kernel-compose-refinement"),
            primitive_occurrence_certificate: cli_artifact("kernel-compose-occurrences"),
            numerical_order_certificate: cli_artifact("kernel-compose-numerical-order"),
        },
    )
    .map_err(|error| error.to_string())?;
    let ledger = result.value;
    println!("CERTIFIED MATERIALIZED-TO-FUSED COMPOSITION");
    println!("typed work {coordinate}: {}", ledger.fused_work[coordinate]);
    println!(
        "forward payload: {} B -> {} B",
        ledger.materialized_forward_payload_bytes, ledger.fused_forward_payload_bytes
    );
    println!(
        "reverse payload: {} B -> {} B",
        ledger.materialized_reverse_payload_bytes, ledger.fused_reverse_payload_bytes
    );
    println!(
        "eliminated directed payload: {} B",
        ledger.eliminated_payload_bytes
    );
    println!("fused raw peak: OPEN ({})", ledger.fused_raw_peak.reason);
    println!(
        "fused chain-demand set: OPEN ({})",
        ledger.fused_chain_demand_set.reason
    );
    println!(
        "contains machine binding: {}",
        ledger.contains_machine_binding
    );
    Ok(())
}

fn parse_attention_shape(options: &[String]) -> Result<ritl_kernel_demand::AttentionShape, String> {
    Ok(ritl_kernel_demand::AttentionShape {
        batch: parse_positive_u128(required_option(options, "--batch")?, "--batch")?,
        heads: parse_positive_u128(required_option(options, "--heads")?, "--heads")?,
        query_rows: parse_positive_u128(required_option(options, "--queries")?, "--queries")?,
        key_rows: parse_positive_u128(required_option(options, "--keys")?, "--keys")?,
        query_key_width: parse_positive_u128(
            required_option(options, "--query-key-width")?,
            "--query-key-width",
        )?,
        value_width: parse_positive_u128(
            required_option(options, "--value-width")?,
            "--value-width",
        )?,
        scalar_bytes: parse_positive_u128(
            required_option(options, "--scalar-bytes")?,
            "--scalar-bytes",
        )?,
    })
}

const ATTENTION_SHAPE_OPTIONS: [&str; 7] = [
    "--batch",
    "--heads",
    "--queries",
    "--keys",
    "--query-key-width",
    "--value-width",
    "--scalar-bytes",
];

fn run_attention_demand(options: &[String]) -> Result<(), String> {
    validate_options(options, &ATTENTION_SHAPE_OPTIONS)?;
    let shape = parse_attention_shape(options)?;
    let demand = ritl_kernel_demand::fixed_shape_attention_demand(shape)
        .map_err(|error| error.to_string())?
        .value;
    println!("MACHINE-OPEN FIXED-SHAPE ATTENTION");
    println!(
        "shape: B={}, H={}, m={}, n={}, d={}, dv={}, scalar width={} bytes",
        shape.batch,
        shape.heads,
        shape.query_rows,
        shape.key_rows,
        shape.query_key_width,
        shape.value_width,
        shape.scalar_bytes
    );
    println!("Ar={}, As={}", demand.attention_rows, demand.scores);
    println!(
        "typed work: multiply={}, add={}, subtract={}, max={}, exp={}, reciprocal={}",
        demand.work.multiplications,
        demand.work.additions,
        demand.work.subtractions,
        demand.work.maxima,
        demand.work.exponentials,
        demand.work.reciprocals
    );
    println!("candidate | external payload/events | intermediate payload/events | compute raw | intermediate raw");
    for candidate in [demand.materialized, demand.row_streaming] {
        let name = match candidate.candidate {
            ritl_kernel_demand::AttentionCandidate::Materialized => "Amat",
            ritl_kernel_demand::AttentionCandidate::RowStreaming => "Arow",
        };
        println!(
            "{name} | {} B/{} | {} B/{} | {} B | {} B",
            candidate.external.payload_bytes,
            candidate.external.event_count,
            candidate.score_probability.payload_bytes,
            candidate.score_probability.event_count,
            candidate.raw_peaks.compute_side_bytes,
            candidate.raw_peaks.intermediate_side_bytes
        );
    }
    println!(
        "Arow external-payload premium: {} B",
        demand.row_minus_materialized_external_payload_bytes
    );
    println!(
        "left-fold local primitive depth: {} (elapsed time claimed: {})",
        demand.local_left_fold_chain.primitive_depth,
        demand.local_left_fold_chain.elapsed_time_claimed
    );
    println!("status: exact Proposition 6.18 candidate ledgers; no machine binding");
    Ok(())
}

fn run_attention_online(options: &[String]) -> Result<(), String> {
    let mut allowed = ATTENTION_SHAPE_OPTIONS.to_vec();
    allowed.push("--blocks");
    validate_options(options, &allowed)?;
    let shape = parse_attention_shape(options)?;
    let block_sizes = parse_u128_list(required_option(options, "--blocks")?, "--blocks")?;
    let result = ritl_kernel_demand::online_attention_demand(
        shape,
        block_sizes,
        cli_artifact("attention-finite-scores"),
        cli_artifact("attention-exact-real-contract"),
    )
    .map_err(|error| error.to_string())?;
    let ledger = result.value;
    let invariant = result
        .witnesses
        .first()
        .ok_or_else(|| "online attention has no invariant witness".to_owned())?;
    println!("MACHINE-OPEN ONLINE ATTENTION");
    println!(
        "shape: B={}, H={}, m={}, n={}, d={}, dv={}, scalar width={} bytes",
        shape.batch,
        shape.heads,
        shape.query_rows,
        shape.key_rows,
        shape.query_key_width,
        shape.value_width,
        shape.scalar_bytes
    );
    println!(
        "blocks: count={}, largest={}, partition={:?}",
        ledger.block_count, ledger.largest_block, ledger.block_sizes
    );
    println!(
        "typed work: multiply={}, add={}, subtract={}, max={}, exp={}, reciprocal={}",
        ledger.work.multiplications,
        ledger.work.additions,
        ledger.work.subtractions,
        ledger.work.maxima,
        ledger.work.exponentials,
        ledger.work.reciprocals
    );
    println!(
        "external: {} B, {} events; intermediate: {} B, {} events",
        ledger.external.payload_bytes,
        ledger.external.event_count,
        ledger.score_probability.payload_bytes,
        ledger.score_probability.event_count
    );
    println!(
        "compute-side raw peak: {} B",
        ledger.raw_peaks.compute_side_bytes
    );
    println!(
        "real-arithmetic invariant: denominator positive={}",
        invariant.running_normalizer_strictly_positive
    );
    println!(
        "finite-precision equivalence claimed: {}",
        invariant.finite_precision_equivalence_claimed
    );
    println!("status: exact Equations 6.63-6.67 under declared assumptions; no latency claim");
    Ok(())
}

fn run_embedding_demand(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &["--table-rows", "--width", "--scalar-bytes", "--indices"],
    )?;
    let rows = parse_positive_u128(required_option(options, "--table-rows")?, "--table-rows")?;
    let width = parse_positive_u128(required_option(options, "--width")?, "--width")?;
    let scalar_bytes = parse_positive_u128(
        required_option(options, "--scalar-bytes")?,
        "--scalar-bytes",
    )?;
    let indices = parse_nonnegative_u128_list(required_option(options, "--indices")?, "--indices")?;
    let demand = ritl_kernel_demand::embedding_lookup_demand(rows, width, scalar_bytes, indices)
        .map_err(|error| error.to_string())?
        .value;
    println!("MACHINE-OPEN EMBEDDING LOOKUP");
    println!(
        "table rows={rows}, width={width}, frozen indices={:?}",
        demand.frozen_indices
    );
    println!(
        "references={}, distinct elements={}, unique rows={}",
        demand.reference_count, demand.distinct_element_count, demand.unique_referenced_rows
    );
    println!(
        "row occurrence multiplicities: {:?}",
        demand.row_occurrence_multiplicities
    );
    println!("candidate | table payload | events | retained rows");
    println!(
        "gather | {} B | {} | 0 B",
        demand.direct_gather.table_boundary_payload_bytes,
        demand.direct_gather.table_boundary_event_count
    );
    println!(
        "retain | {} B | {} | {} B",
        demand.retain_all.table_boundary_payload_bytes,
        demand.retain_all.table_boundary_event_count,
        demand.retain_all.retained_row_storage_bytes
    );
    println!(
        "shape-only unique-row bounds: [{},{}]",
        demand.shape_only_unique_row_bounds.0, demand.shape_only_unique_row_bounds.1
    );
    println!("status: exact frozen-index specialization; multiplicity is not a cache-miss count");
    Ok(())
}

fn run_convolution_demand(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--batch",
            "--input-channels",
            "--input-height",
            "--input-width",
            "--output-channels",
            "--output-height",
            "--output-width",
            "--kernel-height",
            "--kernel-width",
            "--stride-height",
            "--stride-width",
            "--dilation-height",
            "--dilation-width",
            "--input-bytes",
            "--max-fiber-visits",
        ],
    )?;
    let positive = |name| parse_positive_u128(required_option(options, name)?, name);
    let shape = ritl_kernel_demand::ConvolutionShape {
        batch: positive("--batch")?,
        input_channels: positive("--input-channels")?,
        input_height: positive("--input-height")?,
        input_width: positive("--input-width")?,
        output_channels: positive("--output-channels")?,
        output_height: positive("--output-height")?,
        output_width: positive("--output-width")?,
        kernel_height: positive("--kernel-height")?,
        kernel_width: positive("--kernel-width")?,
        stride_height: positive("--stride-height")?,
        stride_width: positive("--stride-width")?,
        dilation_height: positive("--dilation-height")?,
        dilation_width: positive("--dilation-width")?,
        input_scalar_bytes: positive("--input-bytes")?,
    };
    let max_fiber_visits = positive("--max-fiber-visits")?;
    let demand = ritl_kernel_demand::indexed_convolution_demand(shape, max_fiber_visits)
        .map_err(|error| error.to_string())?
        .value;
    println!("MACHINE-OPEN INDEXED CONVOLUTION");
    println!(
        "shape: B={}, Ci={}, Hi={}, Wi={}, Co={}, Ho={}, Wo={}, R={}, S={}",
        shape.batch,
        shape.input_channels,
        shape.input_height,
        shape.input_width,
        shape.output_channels,
        shape.output_height,
        shape.output_width,
        shape.kernel_height,
        shape.kernel_width
    );
    println!(
        "stride=({},{}), dilation=({},{}), kappa={}",
        shape.stride_height,
        shape.stride_width,
        shape.dilation_height,
        shape.dilation_width,
        demand.reduction_width
    );
    println!(
        "typed work: multiply={}, add={}",
        demand.multiplications, demand.additions
    );
    println!(
        "weights: references={}, distinct={}, multiplicity={}",
        demand.weight_references, demand.weight_distinct_elements, demand.weight_multiplicity
    );
    println!(
        "inputs: references={}, distinct={}, spatial fibers={:?}",
        demand.input_references, demand.input_distinct_elements, demand.spatial_input_multiplicity
    );
    println!("candidate | lowering payload | events | lowering raw");
    println!("indexed view | 0 B | 0 | 0 B");
    println!(
        "im2col | {} B | {} | {} B",
        demand.materialized_im2col.lowering_boundary_payload_bytes,
        demand.materialized_im2col.lowering_boundary_event_count,
        demand.materialized_im2col.raw_lowering_allocation_bytes
    );
    println!("status: exact indexed contraction; no uniform-reuse or padded-candidate assumption");
    Ok(())
}

fn run_routing_demand(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--tokens",
            "--experts",
            "--input-width",
            "--output-width",
            "--input-bytes",
            "--output-bytes",
            "--max-degree-entries",
            "--routes",
        ],
    )?;
    let positive = |name| parse_positive_u128(required_option(options, name)?, name);
    let routes = parse_fixed_routes(required_option(options, "--routes")?)?;
    let demand = ritl_kernel_demand::fixed_routing_demand(
        ritl_kernel_demand::FixedRoutingShape {
            token_count: positive("--tokens")?,
            expert_count: positive("--experts")?,
            input_width: positive("--input-width")?,
            output_width: positive("--output-width")?,
            input_scalar_bytes: positive("--input-bytes")?,
            output_scalar_bytes: positive("--output-bytes")?,
        },
        positive("--max-degree-entries")?,
        routes,
    )
    .map_err(|error| error.to_string())?
    .value;
    println!("MACHINE-OPEN FIXED ROUTING");
    println!(
        "routes={}, active tokens={}, active experts={}",
        demand.route_edge_count, demand.active_token_count, demand.active_expert_count
    );
    println!("token degrees: {:?}", demand.token_degrees);
    println!("expert loads: {:?}", demand.expert_loads);
    println!(
        "typed work: multiply={}, add={}",
        demand.multiplications, demand.additions
    );
    println!(
        "accesses: X references/distinct={}/{}, W references/distinct={}/{}",
        demand.input_references,
        demand.input_distinct_elements,
        demand.weight_references,
        demand.weight_distinct_elements
    );
    println!(
        "payload: dispatch={} B, return={} B; tokenwise events={}",
        demand.dispatch_payload_bytes, demand.return_payload_bytes, demand.tokenwise_event_count
    );
    let packed = demand
        .expert_packed_record
        .witnesses
        .first()
        .ok_or_else(|| "expert-packed projection has no obligation witness".to_owned())?;
    println!(
        "expert-packed event projection: {}; full record: OPEN ({})",
        packed.exact_event_count, demand.expert_packed_record.reason
    );
    println!(
        "topology claimed: {}; elapsed time claimed: {}",
        demand.topology_claimed, demand.elapsed_time_claimed
    );
    Ok(())
}

fn run_prebinding_audit(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--claim"])?;
    let claim_name = required_option(options, "--claim")?;
    let claim = match claim_name {
        "physical-traffic" => ritl_kernel_demand::PrebindingClaim::UniversalPhysicalLinkTraffic,
        "store-fit" => ritl_kernel_demand::PrebindingClaim::FitsEveryAdvertisedStore,
        "elapsed-span" => ritl_kernel_demand::PrebindingClaim::ElapsedSpanFromPrimitiveDepth,
        "equal-intensity-latency" => {
            ritl_kernel_demand::PrebindingClaim::EqualLatencyFromEqualIntensity
        }
        _ => {
            return Err(format!(
                "unknown prebinding claim `{claim_name}`; expected physical-traffic, store-fit, elapsed-span, or equal-intensity-latency"
            ));
        }
    };
    let audit = ritl_kernel_demand::audit_prebinding_claim(claim);
    println!("PREBINDING KERNEL CLAIM AUDIT");
    println!("claim: {claim_name}");
    println!("supported before machine binding: {}", audit.supported);
    println!("first missing binding: {}", audit.first_missing_binding);
    println!(
        "strongest machine-open statement: {}",
        audit.strongest_machine_open_statement
    );
    Ok(())
}

fn run_kernel_demand_status(options: &[String]) -> Result<(), String> {
    if !options.is_empty() {
        return Err("kernel-demand-status accepts no options".to_owned());
    }
    println!("KERNEL DEMAND RECORD STATUS");
    println!(
        "manuscript revision: {}",
        ritl_kernel_demand::CHAPTER_6_COMPLETE_REVISION
    );
    println!("status: FormalDefinitionImplemented");
    println!("implemented: Definitions 6.2-6.5, Equation 6.9 carrier, field certificate audit, finite access/event calculus, contractions, normalization, composition, fixed-shape attention, embedding, indexed convolution, and fixed routing");
    println!("machine-open restriction: capacities, rates, allocation quanta, physical routes, deadlines, and latency remain absent");
    println!("legacy: the revision 1.8 KernelDemandDraft remains explicitly SpecMissing and is not silently promoted");
    Ok(())
}

fn run_numerical_admission_status(options: &[String]) -> Result<(), String> {
    if !options.is_empty() {
        return Err("numerical-admission-status accepts no options".to_owned());
    }
    println!("NUMERICAL ADMISSION STATUS");
    println!(
        "manuscript revision: {}",
        ritl_numerics::CHAPTER_7_INTERFACE_REVISION
    );
    println!("milestone: 7G");
    println!("status: Chapter7ClosureAudited");
    println!("realization: Rep, Conv, Prim, Exc, Eval, Pack");
    println!("certificate states: certified, rejected, open");
    println!("rebuild closure: computed from the certified dependency manifest of the Chapter 6 extractor");
    println!(
        "loose bound above tolerance: open (not rejected without an actual-violation witness)"
    );
    println!("implemented numerical layer: finite binary geometry and domain-qualified rounding");
    println!("implemented compound layer: accumulation, reduction trees, FMA, and mixed precision");
    println!("implemented quantization layer: saturating affine codecs, rounding/clipping envelopes, symmetric minimax scales, block norm certificates, and exact structure-of-arrays footprints");
    println!("implemented stability layer: condition moduli, forward defects, backward radii, compatible reachable tubes, continuous observer propagation, and strict decision-boundary margins");
    println!("implemented specialization layer: structural reconstruction, fixed-mask pruning, deterministic best-k support, exact attention conditioning, and componentwise finite-precision online-attention recurrence");
    println!("exercise conformance: all 11 Section 7.8 dossiers have executable evidence");
    println!("API disposition: ready to freeze at the Chapter 7 boundary");
    println!("open boundary: general real-domain suprema remain proof-artifact inputs");
    println!("next boundaries: Chapter 5 machine binding and Chapter 8 stateful theory");
    Ok(())
}

fn run_chapter7_closure(options: &[String]) -> Result<(), String> {
    if !options.is_empty() {
        return Err("chapter7-closure accepts no options".to_owned());
    }
    let audit = ritl_numerics::audit_chapter7_closure();
    println!("CHAPTER 7 CLOSURE AUDIT");
    println!("manuscript revision: {}", audit.manuscript_revision);
    println!(
        "completed milestones: {}",
        audit.completed_milestones.join(", ")
    );
    for exercise in audit.exercises {
        let coverage = match exercise.coverage {
            ritl_numerics::ExerciseCoverageKind::ExactExecutable => "exact executable",
            ritl_numerics::ExerciseCoverageKind::StructuralAudit => "structural audit",
            ritl_numerics::ExerciseCoverageKind::CrossMilestoneDossier => "cross-milestone dossier",
        };
        println!(
            "exercise 7.{}: {} [{}; evidence: {}]",
            exercise.exercise, exercise.subject, coverage, exercise.evidence_test
        );
    }
    println!(
        "all eleven exercises covered: {}",
        audit.all_eleven_exercises_covered
    );
    println!(
        "numerical API ready to freeze: {}",
        audit.numerical_api_ready_to_freeze
    );
    for boundary in audit.external_open_boundaries {
        println!("open boundary: {boundary}");
    }
    println!("status: implementation audit, not a proof of unrestricted real-domain theorems");
    Ok(())
}

fn run_r2_closure(options: &[String]) -> Result<(), String> {
    if !options.is_empty() {
        return Err("r2-closure accepts no options".to_owned());
    }
    let audit = ritl_transform::audit_r2_closure().map_err(|error| error.to_string())?;
    println!("R2 STRATEGY CLOSURE AUDIT");
    println!("schema: {}", audit.schema);
    println!("id: {}", audit.id);
    println!(
        "completed milestones: {}",
        audit.completed_milestones.join(", ")
    );
    println!("frozen schema roles: {}", audit.schemas.len());
    for entry in audit.schemas {
        println!(
            "schema role: {} = {} [{}]",
            entry.artifact, entry.schema, entry.introduced
        );
    }
    println!("strategy rules: {}", audit.strategy_rules.len());
    for rule in audit.strategy_rules {
        println!(
            "strategy rule: {:?} [{}; positive: {}; rejects: {}]",
            rule.kind, rule.introduced, rule.positive_evidence, rule.rejected_boundary
        );
    }
    println!(
        "all strategy rules covered: {}",
        audit.all_strategy_rules_covered
    );
    println!("contract invariants: {}", audit.contract_invariants.len());
    for invariant in audit.contract_invariants {
        println!("invariant: {invariant}");
    }
    println!(
        "negative conformance classes: {}",
        audit.negative_conformance_cases.len()
    );
    for case in audit.negative_conformance_cases {
        println!("negative conformance: {case}");
    }
    println!("initial schemas frozen: {}", audit.initial_schemas_frozen);
    println!("ready for R3: {}", audit.ready_for_r3);
    for boundary in audit.external_open_boundaries {
        println!("open boundary: {boundary}");
    }
    println!("status: implementation contract audit, not a performance proof");
    Ok(())
}

fn serving_number(key: &str, value: &str) -> Result<u32, String> {
    value
        .parse::<u32>()
        .map_err(|_| format!("{key} requires unsigned 32-bit integers"))
}

fn serving_triple(key: &str, value: &str) -> Result<[u32; 3], String> {
    let parts = value.split(',').collect::<Vec<_>>();
    let [a, b, c] = parts.as_slice() else {
        return Err(format!("{key} requires three integers in A,B,C order"));
    };
    Ok([
        serving_number(key, a)?,
        serving_number(key, b)?,
        serving_number(key, c)?,
    ])
}

fn serving_config(options: &[String]) -> Result<ritl_serving::LaboratoryAConfig, String> {
    let mut config = ritl_serving::LaboratoryAConfig::default();
    if let Some(s) = optional_option(options, "--weights")? {
        config.weights = serving_triple("--weights", s)?;
    }
    if let Some(s) = optional_option(options, "--tokens")? {
        config.decode_tokens = serving_triple("--tokens", s)?;
    }
    if let Some(s) = optional_option(options, "--prefill-ticks")? {
        config.prefill_ticks = serving_number("--prefill-ticks", s)?;
    }
    if let Some(s) = optional_option(options, "--pair-ticks")? {
        config.paired_decode_ticks = serving_number("--pair-ticks", s)?;
    }
    Ok(config)
}

fn run_serving_lab_a(options: &[String]) -> Result<(), String> {
    if options == ["--help"] {
        println!("ritl serving-lab-a [--policy all|fcfs|pressure|rollout|dual-rollout|optimal|completion-optimal|estimated-completion] [--estimates A,B,C] [--weights A,B,C] [--tokens A,B,C] [--prefill-ticks N] [--pair-ticks N]");
        println!("Use --estimates only with --policy estimated-completion. Supply three predicted total token counts in 1..=32. --tokens sets the simulator truth.");
        println!("Defaults: weights 2,1,1; tokens 1,1,2 (each 1..=32); prefill A 3; pair 36; singleton 20. All inputs must be positive integers.");
        return Ok(());
    }
    validate_options(
        options,
        &[
            "--policy",
            "--weights",
            "--tokens",
            "--prefill-ticks",
            "--pair-ticks",
            "--estimates",
        ],
    )?;
    let selected = optional_option(options, "--policy")?.unwrap_or("all");
    if selected != "estimated-completion" && optional_option(options, "--estimates")?.is_some() {
        return Err("--estimates requires --policy estimated-completion".to_owned());
    }
    let policies = match selected {
        "estimated-completion" => {
            let estimates =
                serving_triple("--estimates", required_option(options, "--estimates")?)?;
            if estimates.iter().any(|n| !(1..=32).contains(n)) {
                return Err("--estimates requires three token counts in 1..=32".to_owned());
            }
            vec![ritl_serving::ServingPolicy::EstimatedCompletion { estimates }]
        }
        "all" => vec![
            ritl_serving::ServingPolicy::Fcfs,
            ritl_serving::ServingPolicy::GradientPressure,
            ritl_serving::ServingPolicy::FcfsOneStepRollout,
            ritl_serving::ServingPolicy::BellmanOptimal,
            ritl_serving::ServingPolicy::DualRollout,
            ritl_serving::ServingPolicy::CompletionOptimal,
        ],
        "fcfs" => vec![ritl_serving::ServingPolicy::Fcfs],
        "pressure" => vec![ritl_serving::ServingPolicy::GradientPressure],
        "rollout" => vec![ritl_serving::ServingPolicy::FcfsOneStepRollout],
        "dual-rollout" => vec![ritl_serving::ServingPolicy::DualRollout],
        "optimal" => vec![ritl_serving::ServingPolicy::BellmanOptimal],
        "completion-optimal" => vec![ritl_serving::ServingPolicy::CompletionOptimal],
        other => {
            return Err(format!(
                "unknown serving policy `{other}`; expected all, fcfs, pressure, rollout, dual-rollout, optimal, completion-optimal, or estimated-completion"
            ));
        }
    };
    let config = serving_config(options)?;
    let arena = config.build().map_err(|error| error.to_string())?;
    ritl_serving::audit_serving_arena(&arena).map_err(|error| error.to_string())?;
    println!("FINITE SERVING LABORATORY A");
    println!("arena: {}", arena.label());
    println!("arena id: {}", arena.id());
    println!("KV capacity: {} slots", arena.kv_capacity_slots());
    println!("objective: weighted completion time");
    if config != ritl_serving::LaboratoryAConfig::default() {
        println!("weights A/B/C: {:?}", config.weights);
        println!("decode tokens A/B/C: {:?}", config.decode_tokens);
        println!(
            "prefill A: {} ticks, pair: {} ticks, singleton: 20 ticks",
            config.prefill_ticks, config.paired_decode_ticks
        );
    }
    println!();
    for (index, policy) in policies.iter().copied().enumerate() {
        let run =
            ritl_serving::run_serving_policy(&arena, policy).map_err(|error| error.to_string())?;
        ritl_serving::audit_serving_policy_run(&run, &arena).map_err(|error| error.to_string())?;
        if index != 0 {
            println!();
        }
        print!("{}", ritl_serving::dump_serving_policy_run(&run, &arena));
    }
    Ok(())
}

fn run_floating_format(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--precision", "--emin", "--emax"])?;
    let precision = required_option(options, "--precision")?
        .parse::<u32>()
        .map_err(|_| "--precision must be a u32 integer".to_owned())?;
    let minimum_exponent = parse_i32(required_option(options, "--emin")?, "--emin")?;
    let maximum_exponent = parse_i32(required_option(options, "--emax")?, "--emax")?;
    let system =
        ritl_numerics::FiniteBinarySystem::new(precision, minimum_exponent, maximum_exponent)
            .map_err(|error| error.to_string())?;
    println!("FINITE BINARY VALUE SYSTEM");
    println!("p: {}", system.precision());
    println!(
        "normal exponents: {}..={}",
        system.minimum_exponent(),
        system.maximum_exponent()
    );
    println!("unit roundoff u: {}", system.unit_roundoff());
    println!("smallest subnormal alpha: {}", system.smallest_subnormal());
    println!("smallest normal nu: {}", system.smallest_normal());
    println!("largest finite Omega: {}", system.largest_finite());
    println!("exceptional semantics: not inferred from the finite value set");
    Ok(())
}

fn run_reduction_gamma(options: &[String]) -> Result<(), String> {
    validate_options(options, &["--terms", "--unit-roundoff", "--tree"])?;
    let terms_u128 = parse_positive_u128(required_option(options, "--terms")?, "--terms")?;
    let terms = usize::try_from(terms_u128)
        .map_err(|_| "--terms does not fit this platform's usize".to_owned())?;
    let unit_roundoff = parse_bounds_rational(required_option(options, "--unit-roundoff")?)?;
    let tree_name = required_option(options, "--tree")?;
    let tree = match tree_name {
        "sequential" => ritl_numerics::ReductionTree::sequential(terms),
        "balanced" => ritl_numerics::ReductionTree::balanced(terms),
        _ => return Err("--tree must be sequential or balanced".to_owned()),
    }
    .map_err(|error| error.to_string())?;
    let audit = ritl_numerics::audit_reduction_tree(&tree).map_err(|error| error.to_string())?;
    let gamma =
        ritl_numerics::accumulated_perturbation_coefficient(audit.rounded_height, unit_roundoff)
            .map_err(|error| error.to_string())?;
    println!("REDUCTION PERTURBATION COEFFICIENT");
    println!("tree: {tree_name}");
    println!("terms: {terms}");
    println!("internal additions: {}", audit.internal_additions);
    println!("rounded height: {}", audit.rounded_height);
    println!("unit roundoff: {unit_roundoff}");
    println!("gamma: {gamma}");
    println!("status: worst-case upper-bound coefficient, not measured error");
    Ok(())
}

fn run_quantized_footprint(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--elements",
            "--code-bits",
            "--block-size",
            "--scale-bytes",
            "--zero-point-bytes",
            "--scale-align",
            "--zero-align",
            "--buffer-align",
        ],
    )?;
    let request = ritl_numerics::StructureOfArraysFootprintRequest {
        element_count: parse_positive_u128(required_option(options, "--elements")?, "--elements")?,
        code_bits: parse_positive_u128(required_option(options, "--code-bits")?, "--code-bits")?,
        block_size: parse_positive_u128(required_option(options, "--block-size")?, "--block-size")?,
        scale_bytes: parse_positive_u128(
            required_option(options, "--scale-bytes")?,
            "--scale-bytes",
        )?,
        zero_point_bytes: parse_positive_u128(
            required_option(options, "--zero-point-bytes")?,
            "--zero-point-bytes",
        )?,
        scale_alignment: parse_positive_u128(
            required_option(options, "--scale-align")?,
            "--scale-align",
        )?,
        zero_point_alignment: parse_positive_u128(
            required_option(options, "--zero-align")?,
            "--zero-align",
        )?,
        buffer_alignment: parse_positive_u128(
            required_option(options, "--buffer-align")?,
            "--buffer-align",
        )?,
    };
    let footprint =
        ritl_numerics::structure_of_arrays_footprint(request).map_err(|error| error.to_string())?;
    println!("QUANTIZED STRUCTURE-OF-ARRAYS FOOTPRINT");
    println!("metadata records: {}", footprint.metadata_record_count);
    println!("dense codes: {} B", footprint.dense_code_bytes);
    println!("scale offset: {} B", footprint.scale_offset);
    println!("zero-point offset: {} B", footprint.zero_point_offset);
    println!("metadata payload: {} B", footprint.metadata_payload_bytes);
    println!("internal padding: {} B", footprint.internal_padding_bytes);
    println!("tail padding: {} B", footprint.tail_padding_bytes);
    println!("aligned total: {} B", footprint.total_bytes);
    println!(
        "whole-buffer boundary: payload={} B, events={}",
        footprint.whole_buffer_boundary.payload_bytes, footprint.whole_buffer_boundary.event_count
    );
    println!(
        "three-subrange boundary: payload={} B, events={}",
        footprint.three_subranges_boundary.payload_bytes,
        footprint.three_subranges_boundary.event_count
    );
    println!("status: exact layout identity; no latency or physical-route claim");
    Ok(())
}

fn run_observation_bound(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--representation",
            "--condition",
            "--algorithm",
            "--observer-lipschitz",
            "--observer-realization",
        ],
    )?;
    let representation_bound =
        parse_bounds_rational(required_option(options, "--representation")?)?;
    let condition_bound = parse_bounds_rational(required_option(options, "--condition")?)?;
    let algorithm_bound = parse_bounds_rational(required_option(options, "--algorithm")?)?;
    let observer_lipschitz =
        parse_bounds_rational(required_option(options, "--observer-lipschitz")?)?;
    let observer_realization =
        parse_bounds_rational(required_option(options, "--observer-realization")?)?;

    let input_domain = cli_artifact("observation-bound:D");
    let decoded_domain = cli_artifact("observation-bound:q(D)");
    let witness_region = cli_artifact("observation-bound:R");
    let output_tube = cli_artifact("observation-bound:T");
    let exact_problem = cli_artifact("observation-bound:F");
    let algorithm = cli_artifact("observation-bound:A");
    let input_norm = cli_artifact("observation-bound:X-norm");
    let output_norm = cli_artifact("observation-bound:Z-norm");
    let observation_metric = cli_artifact("observation-bound:Y-metric");
    let reference_observer = cli_artifact("observation-bound:Obs");
    let algorithm_image = cli_artifact("observation-bound:A(q(D))");
    let result = ritl_numerics::certify_forward_observation_bound(
        &ritl_numerics::RepresentationEnvelopeCertificate {
            codec: cli_artifact("observation-bound:q"),
            input_domain,
            decoded_domain,
            input_norm,
            upper_bound: representation_bound,
            proof_artifact: cli_artifact("observation-bound:representation-proof"),
        },
        &ritl_numerics::AbsoluteConditionModulusCertificate {
            exact_problem,
            region: witness_region,
            input_norm,
            output_norm,
            upper_bound: condition_bound,
            proof_artifact: cli_artifact("observation-bound:condition-proof"),
        },
        &ritl_numerics::UniformForwardDefectCertificate {
            algorithm,
            exact_problem,
            domain: decoded_domain,
            output_norm,
            upper_bound: algorithm_bound,
            proof_artifact: cli_artifact("observation-bound:algorithm-proof"),
        },
        &ritl_numerics::ObserverLipschitzCertificate {
            reference_observer,
            output_tube,
            state_norm: output_norm,
            observation_metric,
            upper_bound: observer_lipschitz,
            proof_artifact: cli_artifact("observation-bound:observer-lipschitz-proof"),
        },
        &ritl_numerics::ObserverRealizationDefectCertificate {
            realized_observer: cli_artifact("observation-bound:realized-observer"),
            reference_observer,
            realized_state_domain: algorithm_image,
            observation_metric,
            upper_bound: observer_realization,
            proof_artifact: cli_artifact("observation-bound:observer-realization-proof"),
        },
        &ritl_numerics::ObservationReachabilityEvidence {
            input_domain,
            decoded_domain,
            witness_region,
            output_tube,
            exact_input_image: cli_artifact("observation-bound:F(D)"),
            exact_decoded_image: cli_artifact("observation-bound:F(q(D))"),
            algorithm_decoded_image: algorithm_image,
            decoded_image_identity_proof: cli_artifact("observation-bound:qD-proof"),
            exact_input_image_identity_proof: cli_artifact("observation-bound:FD-proof"),
            exact_decoded_image_identity_proof: cli_artifact("observation-bound:FqD-proof"),
            algorithm_decoded_image_identity_proof: cli_artifact("observation-bound:AqD-proof"),
            input_in_witness_region_proof: cli_artifact("observation-bound:D-in-R"),
            decoded_in_witness_region_proof: cli_artifact("observation-bound:qD-in-R"),
            exact_input_in_tube_proof: cli_artifact("observation-bound:FD-in-T"),
            exact_decoded_in_tube_proof: cli_artifact("observation-bound:FqD-in-T"),
            algorithm_decoded_in_tube_proof: cli_artifact("observation-bound:AqD-in-T"),
        },
    )
    .map_err(|error| error.to_string())?;
    println!("REPRESENTATION-STABILITY-OBSERVATION BOUND");
    println!("representation eta_q: {representation_bound}");
    println!("condition K: {condition_bound}");
    println!("algorithm forward defect alpha: {algorithm_bound}");
    println!("observer Lipschitz L_obs: {observer_lipschitz}");
    println!("observer realization eta_obs: {observer_realization}");
    println!(
        "conditioned representation K*eta_q: {}",
        result.representation_contribution
    );
    println!("observation upper bound: {}", result.upper_bound);
    println!("status: exact rational UpperBound under the declared compatible reachable sets");
    Ok(())
}

fn run_online_attention_bound(options: &[String]) -> Result<(), String> {
    validate_options(
        options,
        &[
            "--blocks",
            "--row-length",
            "--local-errors",
            "--sensitivity",
            "--lambda",
            "--max-value",
            "--normalization-defect",
            "--score-error",
            "--value-error",
            "--observer-lipschitz",
            "--observer-realization",
        ],
    )?;
    let block_count_u128 = parse_positive_u128(required_option(options, "--blocks")?, "--blocks")?;
    let block_count = usize::try_from(block_count_u128)
        .map_err(|_| "--blocks does not fit this platform's usize".to_owned())?;
    let row_length_u128 =
        parse_positive_u128(required_option(options, "--row-length")?, "--row-length")?;
    let row_length = usize::try_from(row_length_u128)
        .map_err(|_| "--row-length does not fit this platform's usize".to_owned())?;
    let local_error = parse_component_error_vector(required_option(options, "--local-errors")?)?;
    let sensitivity =
        parse_component_sensitivity_matrix(required_option(options, "--sensitivity")?)?;
    let blocks = (0..block_count)
        .map(|index| ritl_numerics::OnlineBlockStabilityCertificate {
            exact_transition: cli_artifact(&format!("online-bound:Phi:{index}")),
            realized_transition: cli_artifact(&format!("online-bound:Phi-hat:{index}")),
            reachable_tube: cli_artifact(&format!("online-bound:tube:{index}")),
            local_error,
            sensitivity,
            tube_covers_exact_and_realized_proof: cli_artifact(&format!(
                "online-bound:tube-proof:{index}"
            )),
            finite_scores_proof: cli_artifact(&format!("online-bound:scores:{index}")),
            exponential_domain_proof: cli_artifact(&format!("online-bound:exp-domain:{index}")),
            exceptional_policy: cli_artifact("online-bound:exception-policy"),
            underflow_policy: cli_artifact("online-bound:underflow-policy"),
            local_error_proof: cli_artifact(&format!("online-bound:local-error:{index}")),
            sensitivity_proof: cli_artifact(&format!("online-bound:sensitivity:{index}")),
        })
        .collect::<Vec<_>>();
    let propagation = ritl_numerics::propagate_online_state_error(
        cli_artifact("online-bound:exact-initial"),
        cli_artifact("online-bound:realized-initial"),
        cli_artifact("online-bound:initial-agreement"),
        &blocks,
    )
    .map_err(|error| error.to_string())?;
    let maximum_value = parse_bounds_rational(required_option(options, "--max-value")?)?;
    let online = ritl_numerics::certify_online_attention_algorithm_defect(
        &propagation,
        &ritl_numerics::OnlineNormalizationEvidence {
            realized_normalizer_lower_bound: parse_bounds_rational(required_option(
                options, "--lambda",
            )?)?,
            maximum_realized_value_norm: maximum_value,
            final_normalization_defect: parse_bounds_rational(required_option(
                options,
                "--normalization-defect",
            )?)?,
            exact_online_invariant_proof: cli_artifact("online-bound:exact-invariant"),
            normalizer_lower_bound_proof: cli_artifact("online-bound:lambda-proof"),
            realized_value_bound_proof: cli_artifact("online-bound:value-bound"),
            final_normalization_defect_proof: cli_artifact("online-bound:normalization-defect"),
        },
    )
    .map_err(|error| error.to_string())?;
    let softmax = ritl_numerics::softmax_lipschitz_certificate(
        row_length,
        cli_artifact("online-bound:score-Linf"),
        cli_artifact("online-bound:probability-L1"),
        cli_artifact("online-bound:softmax-jacobian"),
    )
    .map_err(|error| error.to_string())?;
    let exact = ritl_numerics::certify_exact_attention_perturbation(
        &softmax,
        parse_bounds_rational(required_option(options, "--score-error")?)?,
        parse_bounds_rational(required_option(options, "--value-error")?)?,
        maximum_value,
        cli_artifact("online-bound:score-envelope"),
        cli_artifact("online-bound:value-envelope"),
        cli_artifact("online-bound:max-value"),
    )
    .map_err(|error| error.to_string())?;
    let observation = ritl_numerics::certify_online_attention_observation_bound(
        &exact,
        &online,
        parse_bounds_rational(required_option(options, "--observer-lipschitz")?)?,
        parse_bounds_rational(required_option(options, "--observer-realization")?)?,
        cli_artifact("online-bound:observer-lipschitz"),
        cli_artifact("online-bound:observer-realization"),
    )
    .map_err(|error| error.to_string())?;
    println!("FINITE-PRECISION ONLINE-ATTENTION CERTIFICATE");
    println!("blocks: {block_count}");
    println!(
        "terminal component envelope (m, l, o): {}",
        format_rational_list(&propagation.terminal_error)
    );
    println!("exact attention perturbation: {}", exact.upper_bound);
    println!("online algorithmic defect: {}", online.upper_bound);
    println!("observation upper bound: {}", observation.upper_bound);
    println!("status: exact rational UpperBound; no performance or resource-retention claim");
    Ok(())
}

fn parse_bounds_time(text: &str) -> Result<ritl_bounds::Time, String> {
    parse_bounds_rational(text).map(ritl_bounds::Time)
}

fn parse_bounds_rational(text: &str) -> Result<ritl_bounds::Rational, String> {
    let (numerator, denominator) = text.split_once('/').unwrap_or((text, "1"));
    let numerator = numerator
        .parse::<u128>()
        .map_err(|_| format!("`{text}` is not a nonnegative rational"))?;
    let denominator = denominator
        .parse::<u128>()
        .map_err(|_| format!("`{text}` is not a nonnegative rational"))?;
    ritl_bounds::Rational::new(numerator, denominator).map_err(|error| error.to_string())
}

fn parse_component_error_vector(text: &str) -> Result<ritl_numerics::ComponentErrorVector, String> {
    let values = parse_rational_list(text, "--local-errors")?;
    values
        .try_into()
        .map_err(|values: Vec<_>| format!("--local-errors needs 3 entries, found {}", values.len()))
}

fn parse_component_sensitivity_matrix(
    text: &str,
) -> Result<ritl_numerics::ComponentSensitivityMatrix, String> {
    let rows = text
        .split(';')
        .map(|row| parse_rational_list(row, "--sensitivity row"))
        .collect::<Result<Vec<_>, _>>()?;
    if rows.len() != 3 || rows.iter().any(|row| row.len() != 3) {
        return Err(
            "--sensitivity needs a 3x3 row-major matrix such as `1,0,0;1,1,0;2,0,1`".to_owned(),
        );
    }
    Ok([
        [rows[0][0], rows[0][1], rows[0][2]],
        [rows[1][0], rows[1][1], rows[1][2]],
        [rows[2][0], rows[2][1], rows[2][2]],
    ])
}

#[allow(clippy::too_many_arguments)]
struct BuiltPartitionPathStep {
    transaction: ritl_transform::RewriteTransaction,
    candidate: ritl_transform::AppliedPartitionTransferCandidate,
    step: ritl_transform::StrategyStep,
}

#[allow(clippy::too_many_arguments)]
fn build_partition_path_step(
    step_name: &str,
    value_name: &str,
    partition_count: &str,
    path_label: &str,
    destination_capacities: &str,
    placement_transaction: &ritl_transform::RewriteTransaction,
    placement: &ritl_transform::AppliedPlacementCandidate,
    execution: &ritl_execution::ExecutionGraph,
    materialization: &ritl_materialization::MaterializationIr,
    dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<Box<BuiltPartitionPathStep>, String> {
    let value = dataflow
        .containers
        .iter()
        .find(|container| container.name == value_name)
        .map(|container| container.id)
        .ok_or_else(|| format!("unknown partitioned value `{value_name}`"))?;
    let partition_count = partition_count
        .parse::<u64>()
        .ok()
        .filter(|count| *count >= 2)
        .ok_or_else(|| "partition count must be an integer at least 2".to_owned())?;
    let capacities = destination_capacities
        .split(',')
        .map(|capacity| {
            capacity
                .parse::<u64>()
                .ok()
                .filter(|capacity| *capacity > 0)
                .ok_or_else(|| "partition path capacities must be positive byte counts".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let path = ritl_transform::record_partition_physical_path(path_label, &capacities)
        .map_err(|error| error.to_string())?;
    let transaction = ritl_transform::propose_partition_path_transfer_transaction(
        step_name,
        dataflow,
        value,
        placement.id(),
        partition_count,
        path.id(),
    )
    .map_err(|error| error.to_string())?;
    let candidate = ritl_transform::apply_partition_path_transfer(
        &transaction,
        &path,
        placement_transaction,
        placement,
        execution,
        materialization,
        dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    let resources = ritl_transform::rebuild_partition_transfer_machine_open_resources(
        &candidate,
        &transaction,
        placement_transaction,
        placement,
        execution,
        materialization,
        dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    let step = ritl_transform::compose_partition_transfer_strategy_step(
        step_name,
        &transaction,
        &candidate,
        &resources,
        execution,
        materialization,
        dataflow,
        target,
    )
    .map(Into::into)
    .map_err(|error| error.to_string())?;
    Ok(Box::new(BuiltPartitionPathStep {
        transaction,
        candidate,
        step,
    }))
}

fn parse_link_service_calibration(
    text: &str,
    role: &str,
) -> Result<ritl_transform::LinkServiceCalibrationInput, String> {
    let fields = text.split(',').collect::<Vec<_>>();
    let [startup_numerator, startup_denominator, payload_bytes, time_units, exclusive] =
        fields.as_slice()
    else {
        return Err(format!(
            "{role} calibration must be startup_numerator,startup_denominator,payload_bytes,time_units,exclusive"
        ));
    };
    let parse_u64 = |value: &str, field: &str| {
        value
            .parse::<u64>()
            .map_err(|_| format!("{role} calibration {field} must be a non-negative integer"))
    };
    Ok(ritl_transform::LinkServiceCalibrationInput {
        startup_numerator: parse_u64(startup_numerator, "startup numerator")?,
        startup_denominator: parse_u64(startup_denominator, "startup denominator")?,
        payload_bytes: parse_u64(payload_bytes, "payload bytes")?,
        time_units: parse_u64(time_units, "time units")?,
        exclusive: exclusive
            .parse::<bool>()
            .map_err(|_| format!("{role} calibration exclusive flag must be true or false"))?,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_calibrated_partition_service_step(
    step_name: &str,
    calibration_label: &str,
    evidence_commitment: &str,
    sample_count: &str,
    link0: &str,
    link1: &str,
    schedule_transaction: &ritl_transform::RewriteTransaction,
    schedule: &ritl_transform::AppliedPartitionScheduleCandidate,
    execution: &ritl_execution::ExecutionGraph,
    materialization: &ritl_materialization::MaterializationIr,
    dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<ritl_transform::StrategyStep, String> {
    build_calibrated_partition_service_step_from_models(
        step_name,
        calibration_label,
        evidence_commitment,
        sample_count,
        &[link0, link1],
        schedule_transaction,
        schedule,
        execution,
        materialization,
        dataflow,
        target,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_calibrated_partition_service_step_from_models(
    step_name: &str,
    calibration_label: &str,
    evidence_commitment: &str,
    sample_count: &str,
    model_specs: &[&str],
    schedule_transaction: &ritl_transform::RewriteTransaction,
    schedule: &ritl_transform::AppliedPartitionScheduleCandidate,
    execution: &ritl_execution::ExecutionGraph,
    materialization: &ritl_materialization::MaterializationIr,
    dataflow: &ritl_dataflow::DataflowGraph,
    target: &ritl_semantics::SemanticGraph,
) -> Result<ritl_transform::StrategyStep, String> {
    let evidence_commitment = ritl_hash::Digest::from_hex(evidence_commitment)
        .map_err(|error| format!("invalid calibration evidence commitment: {error}"))?;
    let sample_count = sample_count
        .parse::<u64>()
        .ok()
        .filter(|count| *count > 0)
        .ok_or_else(|| "calibration sample count must be a positive integer".to_owned())?;
    let models = model_specs
        .iter()
        .enumerate()
        .map(|(index, spec)| parse_link_service_calibration(spec, &format!("link{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    let calibration = ritl_transform::record_partition_service_calibration(
        calibration_label,
        evidence_commitment,
        sample_count,
        &models,
    )
    .map_err(|error| error.to_string())?;
    let value = schedule
        .source_partition()
        .source_placement()
        .placement()
        .container;
    let transaction = ritl_transform::propose_calibrated_partition_service_model_transaction(
        step_name,
        dataflow,
        value,
        schedule.id(),
        calibration.id(),
    )
    .map_err(|error| error.to_string())?;
    let candidate = ritl_transform::apply_calibrated_partition_service_model(
        &transaction,
        &calibration,
        schedule_transaction,
        schedule,
        execution,
        materialization,
        dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    let resources = ritl_transform::rebuild_partition_service_resources(
        &candidate,
        &transaction,
        schedule_transaction,
        schedule,
        execution,
        materialization,
        dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    ritl_transform::compose_partition_service_strategy_step(
        step_name,
        &transaction,
        &candidate,
        &resources,
        schedule_transaction,
        schedule,
        execution,
        materialization,
        dataflow,
        target,
    )
    .map(Into::into)
    .map_err(|error| error.to_string())
}

fn parse_rational_list(text: &str, option: &str) -> Result<Vec<ritl_bounds::Rational>, String> {
    let values = text
        .split(',')
        .map(parse_bounds_rational)
        .collect::<Result<Vec<_>, _>>()?;
    if values.is_empty() {
        Err(format!("{option} must contain at least one value"))
    } else {
        Ok(values)
    }
}

fn parse_u128_list(text: &str, option: &str) -> Result<Vec<u128>, String> {
    let values = text
        .split(',')
        .map(|value| parse_positive_u128(value, option))
        .collect::<Result<Vec<_>, _>>()?;
    if values.is_empty() {
        Err(format!("{option} must contain at least one value"))
    } else {
        Ok(values)
    }
}

fn parse_nonnegative_u128_list(text: &str, option: &str) -> Result<Vec<u128>, String> {
    if text.is_empty() {
        return Err(format!("{option} must contain at least one value"));
    }
    text.split(',')
        .map(|value| parse_nonnegative_u128(value, option))
        .collect()
}

fn parse_fixed_routes(text: &str) -> Result<Vec<ritl_kernel_demand::FixedRoute>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    text.split(',')
        .enumerate()
        .map(|(position, edge)| {
            let (token, expert) = edge.split_once(':').ok_or_else(|| {
                format!("route {position} must use `token:expert`, found `{edge}`")
            })?;
            Ok(ritl_kernel_demand::FixedRoute {
                token: parse_nonnegative_u128(token, "--routes token")?,
                expert: parse_nonnegative_u128(expert, "--routes expert")?,
            })
        })
        .collect()
}

fn parse_positive_u128(text: &str, option: &str) -> Result<u128, String> {
    text.parse::<u128>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("{option} must be a positive u128 integer"))
}

fn parse_nonnegative_u128(text: &str, option: &str) -> Result<u128, String> {
    text.parse::<u128>()
        .map_err(|_| format!("{option} must be a nonnegative u128 integer"))
}

fn parse_i32(text: &str, option: &str) -> Result<i32, String> {
    text.parse::<i32>()
        .map_err(|_| format!("{option} must be an i32 integer"))
}

fn format_rational_list(values: &[ritl_bounds::Rational]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn parse_positive_u64(text: &str, option: &str) -> Result<u64, String> {
    text.parse::<u64>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("{option} must be a positive u64 integer"))
}

fn parse_bool(text: &str, option: &str) -> Result<bool, String> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("`{option}` must be true or false, found `{text}`")),
    }
}

fn construct_strategy_pareto_space(
    file: &ritl_syntax::ast::SourceFile,
    options: &[String],
    label: &str,
) -> Result<ritl_transform::StrategyParetoSpace, String> {
    let plan_name = required_option(options, "--plan")?;
    let geometry = optional_option(options, "--geometry")?.unwrap_or("whole");
    let declaration_name = optional_option(options, "--declaration")?;
    let tiling_counts = optional_option(options, "--tile-counts")?
        .unwrap_or("2,3")
        .split(',')
        .map(|count| {
            count
                .parse::<u64>()
                .map_err(|_| "--tile-counts must contain u64 integers".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let max_choices = optional_option(options, "--max-choices")?
        .unwrap_or("10000")
        .parse::<usize>()
        .ok()
        .filter(|limit| *limit > 0)
        .ok_or_else(|| "--max-choices must be a positive usize integer".to_owned())?;
    let max_fiber_visits = optional_option(options, "--max-fiber-visits")?
        .map_or(Ok(1_000_000_u128), |value| {
            parse_positive_u128(value, "--max-fiber-visits")
        })?;
    let max_memory_states =
        optional_option(options, "--max-memory-states")?.map_or(Ok(1_000_000_usize), |value| {
            value
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--max-memory-states must be positive".to_owned())
        })?;
    let sequential_capacity = optional_option(options, "--sequential-logical-capacity-bytes")?
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| "--sequential-logical-capacity-bytes must be a u64 integer".to_owned())
        })
        .transpose()?;
    let io_fast_capacity = required_option(options, "--io-fast-capacity-bytes")?
        .parse::<u64>()
        .map_err(|_| "--io-fast-capacity-bytes must be a u64 integer".to_owned())?;
    let io_max_states =
        optional_option(options, "--io-max-states")?.map_or(Ok(1_000_000_usize), |value| {
            value
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--io-max-states must be positive".to_owned())
        })?;
    let io_max_orders =
        optional_option(options, "--io-max-orders")?.map_or(Ok(1_000_000_usize), |value| {
            value
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--io-max-orders must be positive".to_owned())
        })?;
    let (_hir, semantics, executions, materialization) = build_materialization(file, plan_name)?;
    let execution = executions
        .graph(materialization.execution)
        .ok_or_else(|| "materialization execution is missing".to_owned())?;
    let target = semantics
        .graph(execution.target)
        .ok_or_else(|| "strategy search semantic target is missing".to_owned())?;
    let dataflow = build_dataflow(file, plan_name, geometry, declaration_name)?;
    let choices = ritl_transform::enumerate_initial_strategy_choice_space(
        &format!("{label} proposals"),
        &dataflow,
        &tiling_counts,
        max_choices,
    )
    .map_err(|error| error.to_string())?;
    ritl_transform::audit_strategy_choice_space(&choices, &dataflow)
        .map_err(|error| error.to_string())?;
    let candidates = ritl_transform::enumerate_applied_strategy_candidate_space(
        &format!("{label} candidates"),
        &choices,
        execution,
        &materialization,
        &dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )
    .map_err(|error| error.to_string())?;
    ritl_transform::audit_strategy_candidate_space(
        &candidates,
        &choices,
        execution,
        &materialization,
        &dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    let feasibility_policy = ritl_transform::define_strategy_feasibility_policy(
        &format!("{label} feasibility policy"),
        sequential_capacity,
    )
    .map_err(|error| error.to_string())?;
    let feasibility = ritl_transform::evaluate_strategy_feasibility_space(
        &format!("{label} feasibility"),
        &candidates,
        &feasibility_policy,
        &choices,
        execution,
        &materialization,
        &dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    let io_policy = ritl_transform::define_strategy_io_policy(
        &format!("{label} I/O policy"),
        io_fast_capacity,
        io_max_states,
        io_max_orders,
    )
    .map_err(|error| error.to_string())?;
    let io_space = ritl_transform::evaluate_strategy_io_space(
        &format!("{label} I/O"),
        &feasibility,
        &io_policy,
        &candidates,
        &feasibility_policy,
        &choices,
        execution,
        &materialization,
        &dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    ritl_transform::audit_strategy_io_space(
        &io_space,
        &feasibility,
        &io_policy,
        &candidates,
        &feasibility_policy,
        &choices,
        execution,
        &materialization,
        &dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    let pareto_policy =
        ritl_transform::define_strategy_pareto_policy(&format!("{label} Pareto policy"))
            .map_err(|error| error.to_string())?;
    let pareto = ritl_transform::evaluate_strategy_pareto_space(
        &format!("{label} Pareto"),
        &io_space,
        &pareto_policy,
        &feasibility,
        &io_policy,
        &candidates,
        &feasibility_policy,
        &choices,
        execution,
        &materialization,
        &dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    ritl_transform::audit_strategy_pareto_space(
        &pareto,
        &io_space,
        &pareto_policy,
        &feasibility,
        &io_policy,
        &candidates,
        &feasibility_policy,
        &choices,
        execution,
        &materialization,
        &dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    Ok(pareto)
}

struct BuiltFusionStrategy {
    source_execution: ritl_execution::ExecutionGraph,
    step: ritl_transform::FusionStrategyStep,
}

fn construct_fusion_strategy(
    file: &ritl_syntax::ast::SourceFile,
    options: &[String],
    step_name: &str,
) -> Result<BuiltFusionStrategy, String> {
    let plan_name = required_option(options, "--plan")?;
    let geometry = optional_option(options, "--geometry")?.unwrap_or("whole");
    let declaration_name = optional_option(options, "--declaration")?;
    let (_hir, semantics, executions, materialization) = build_materialization(file, plan_name)?;
    let source_execution = executions
        .graph(materialization.execution)
        .ok_or_else(|| "materialization execution is missing".to_owned())?
        .clone();
    let source_dataflow = build_dataflow(file, plan_name, geometry, declaration_name)?;
    let (predecessor, successor, intermediate) =
        resolve_fusion_selection(&source_dataflow, required_option(options, "--fuse")?)?;
    let transaction = ritl_transform::propose_fusion_transaction(
        step_name,
        &source_dataflow,
        predecessor,
        successor,
        intermediate,
    )
    .map_err(|error| error.to_string())?;
    let target = semantics
        .graph(source_execution.target)
        .ok_or_else(|| "fusion semantic target is missing".to_owned())?;
    let candidate = ritl_transform::apply_conv2d_relu_fusion(
        &transaction,
        &source_execution,
        &materialization,
        &source_dataflow,
        target,
    )
    .map_err(|error| error.to_string())?;
    let max_fiber_visits = optional_option(options, "--max-fiber-visits")?
        .map_or(Ok(1_000_000_u128), |value| {
            parse_positive_u128(value, "--max-fiber-visits")
        })?;
    let max_memory_states =
        optional_option(options, "--max-memory-states")?.map_or(Ok(1_000_000_usize), |value| {
            value
                .parse::<usize>()
                .ok()
                .filter(|limit| *limit > 0)
                .ok_or_else(|| "--max-memory-states must be a positive integer".to_owned())
        })?;
    let resources = ritl_transform::rebuild_fusion_machine_open_resources(
        &candidate,
        &transaction,
        &source_execution,
        &materialization,
        &source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )
    .map_err(|error| error.to_string())?;
    let step = ritl_transform::compose_fusion_strategy_step(
        step_name,
        &transaction,
        &candidate,
        &resources,
        &source_execution,
        &materialization,
        &source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )
    .map_err(|error| error.to_string())?;
    ritl_transform::audit_fusion_strategy_step(
        &step,
        &source_execution,
        &materialization,
        &source_dataflow,
        target,
        max_fiber_visits,
        max_memory_states,
    )
    .map_err(|error| error.to_string())?;
    Ok(BuiltFusionStrategy {
        source_execution,
        step,
    })
}

struct TiledAddLoweringRequest<'a> {
    claim_name: &'a str,
    action_names: &'a [&'a str],
    module: &'a str,
    entry_point: &'a str,
    block_size: u32,
    num_warps: u32,
    label: &'a str,
}

fn construct_tiled_add_lowering(
    file: &ritl_syntax::ast::SourceFile,
    source_path: &str,
    request: &TiledAddLoweringRequest<'_>,
) -> Result<
    (
        ritl_execution::ExecutionGraph,
        ritl_proof::ExactRefinementCertificate,
        ritl_backend_triton::TritonTileAddLowering,
    ),
    String,
> {
    let hir = ritl_hir::lower(file).map_err(|error| error.to_string())?;
    let semantics = ritl_semantics::lower(&hir).map_err(|error| error.to_string())?;
    let executions = ritl_execution::lower(&hir, &semantics).map_err(|error| error.to_string())?;
    let base_dir = Path::new(source_path)
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let result = ritl_proof::check_all_certifications_with_artifacts(
        &hir,
        &semantics,
        &executions,
        base_dir,
    )
    .into_iter()
    .find(|(name, _)| name == request.claim_name)
    .ok_or_else(|| format!("unknown certification claim `{}`", request.claim_name))?
    .1;
    let certificate = match result {
        CertificationResult::Proved(certificate) => certificate,
        CertificationResult::DisprovedWithSafetyCounterexample(_) => {
            return Err(format!(
                "certification claim `{}` is disproved by safety",
                request.claim_name
            ));
        }
        CertificationResult::Open(open) => {
            return Err(format!(
                "certification claim `{}` is open: {}",
                request.claim_name, open.reason
            ));
        }
        CertificationResult::IllFormed(message) => {
            return Err(format!(
                "certification claim `{}` is ill-formed: {message}",
                request.claim_name
            ));
        }
    };
    let execution = executions
        .graph(certificate.execution)
        .ok_or_else(|| "certified execution graph is missing".to_owned())?
        .clone();
    let mut action_ids = Vec::with_capacity(request.action_names.len());
    for action_name in request.action_names {
        let action = execution
            .actions
            .iter()
            .find(|action| action.name == *action_name)
            .ok_or_else(|| format!("unknown action `{action_name}`"))?;
        action_ids.push(action.id);
    }
    let target =
        ritl_backend_triton::define_triton_target(action_ids).map_err(|error| error.to_string())?;
    let policy = ritl_backend_triton::define_triton_tile_add_policy(
        &format!("{} policy", request.label),
        request.block_size,
        request.num_warps,
    )
    .map_err(|error| error.to_string())?;
    let lowering = ritl_backend_triton::lower_certified_tiled_add_to_triton(
        request.label,
        &execution,
        &certificate,
        target,
        &policy,
        request.module,
        request.entry_point,
    )
    .map_err(|error| error.to_string())?;
    Ok((execution, certificate, lowering))
}

struct LoadedTritonCompilerReport {
    bytes: Vec<u8>,
    payloads: Vec<ritl_backend_triton::TritonCompilerArtifactPayload>,
    report: ritl_backend_triton::TritonCompilerReport,
}

fn load_triton_compiler_report(
    report_path: &Path,
    label: &str,
    lowering: &ritl_backend_triton::TritonTileAddLowering,
) -> Result<LoadedTritonCompilerReport, String> {
    let bytes = fs::read(report_path).map_err(|error| {
        format!(
            "failed to read compiler report `{}`: {error}",
            report_path.display()
        )
    })?;
    let report_dir = report_path.parent().unwrap_or_else(|| Path::new("."));
    let artifact_files = ritl_backend_triton::triton_compiler_report_artifact_files(&bytes)
        .map_err(|error| error.to_string())?;
    let mut payloads = Vec::with_capacity(artifact_files.len());
    for artifact_file in artifact_files {
        let artifact_path = report_dir.join(&artifact_file);
        let artifact_bytes = fs::read(&artifact_path).map_err(|error| {
            format!(
                "failed to read compiler artifact `{}`: {error}",
                artifact_path.display()
            )
        })?;
        payloads.push(ritl_backend_triton::TritonCompilerArtifactPayload::new(
            artifact_file,
            artifact_bytes,
        ));
    }
    let report =
        ritl_backend_triton::import_triton_compiler_report(label, lowering, &bytes, &payloads)
            .map_err(|error| error.to_string())?;
    Ok(LoadedTritonCompilerReport {
        bytes,
        payloads,
        report,
    })
}

fn load_and_audit_triton_benchmark_report(
    report_path: &Path,
    label: &str,
    compiler: &LoadedTritonCompilerReport,
    lowering: &ritl_backend_triton::TritonTileAddLowering,
    execution: &ritl_execution::ExecutionGraph,
    certificate: &ritl_proof::ExactRefinementCertificate,
) -> Result<ritl_backend_triton::TritonBenchmarkReport, String> {
    let benchmark_bytes = fs::read(report_path).map_err(|error| {
        format!(
            "failed to read benchmark report `{}`: {error}",
            report_path.display()
        )
    })?;
    let report = ritl_backend_triton::import_triton_benchmark_report(
        label,
        &compiler.report,
        lowering,
        &benchmark_bytes,
    )
    .map_err(|error| error.to_string())?;
    ritl_backend_triton::audit_triton_benchmark_report(
        &report,
        &compiler.report,
        lowering,
        ritl_backend_triton::TritonBenchmarkAuditInputs {
            execution,
            certificate,
            compiler_report_bytes: &compiler.bytes,
            compiler_payloads: &compiler.payloads,
            benchmark_report_bytes: &benchmark_bytes,
        },
    )
    .map_err(|error| error.to_string())?;
    Ok(report)
}

fn usage() -> String {
    "usage: ritl <gemm-bound|resource-time-bound|work-span-bound|roofline-bound|message-bound|duplex-bound|transformation-rebuild-map|fusion-capacity|stencil-tiling|row-padding|error-budget|compose-error|pareto-frontier|decision-sandwich|reduction-demand|affine-record|access-affine|stencil-demand|contraction-ledger|pointwise-work|row-reduction|layernorm-demand|kernel-compose|attention-demand|attention-online|embedding-demand|convolution-demand|routing-demand|prebinding-audit|kernel-demand-status|numerical-admission-status|floating-format|reduction-gamma|quantized-footprint|observation-bound|online-attention-bound|chapter7-closure|r2-closure|serving-lab-a> [options] | ritl <parse|hir|check-hir|dump-hir|semantic-ir|execution-ir|dataflow-ir|strategy-space|strategy-candidates|strategy-feasibility|strategy-io-analysis|strategy-pareto-analysis|strategy-ranking-analysis|strategy-heuristic-search|onnx-runtime-binding|onnx-runtime-import-benchmark|onnx-runtime-strategy-binding|onnx-runtime-import-strategy-benchmark|onnx-runtime-strategy-campaign|onnx-runtime-r3-catalog|triton-registry|triton-lower-tiled-add|triton-import-compiler-report|triton-import-benchmark-report|triton-benchmark-campaign|dataflow-rewrite|fusion-candidate|fusion-resources|strategy-step|strategy-pipeline|check|traces|safety|confluence|liveness|params|certify|materialization-ir|live-profile|memory-opt|memory-check|io-opt|io-partition-bound|reservation-profile|arena-allocate|hierarchy-check> <file.ritl> [options]".to_owned()
}
