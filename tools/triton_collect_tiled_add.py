#!/usr/bin/env python3
"""Collect RITL R4C/R4D evidence for one generated tiled-add specialization.

This collector is deliberately outside the trusted Rust core. Its JSON and
artifact bytes must still be imported and audited by RITL before they become
R4C/R4D records.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import math
import platform
import re
import subprocess
import sys
from decimal import Decimal, ROUND_HALF_UP
from pathlib import Path
from typing import Any


COLLECTOR_SCHEMA = "ritl.tools.triton-collector/1"
COMPILER_SCHEMA = "ritl.external.triton.compiler-report/1"
BENCHMARK_SCHEMA = "ritl.external.triton.benchmark-report/1"
HEX_DIGEST = re.compile(r"[0-9a-f]{64}")
STAGE_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def _sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _canonical_json_bytes(value: Any) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("utf-8")


def _ms_samples_to_ns(samples: list[float]) -> list[int]:
    result = []
    for sample in samples:
        if not math.isfinite(sample) or sample <= 0:
            raise ValueError(f"invalid positive finite timing in milliseconds: {sample!r}")
        nanoseconds = int(
            (Decimal(str(sample)) * Decimal(1_000_000)).quantize(
                Decimal(1), rounding=ROUND_HALF_UP
            )
        )
        result.append(max(1, nanoseconds))
    if not result:
        raise ValueError("Triton returned no benchmark samples")
    return result


def _require_digest(value: str, option: str) -> str:
    if not HEX_DIGEST.fullmatch(value) or value == "0" * 64:
        raise ValueError(f"{option} must be a nonzero lowercase SHA-256 digest")
    return value


def _module_from_source(source: Path, module_name: str):
    spec = importlib.util.spec_from_file_location(module_name, source)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load generated module from {source}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _runtime(device_index: int):
    try:
        import torch
        import triton
    except ImportError as error:
        raise RuntimeError(f"missing runtime dependency: {error.name}") from error
    if platform.system() != "Linux":
        raise RuntimeError("official Triton collection requires Linux")
    if not torch.cuda.is_available():
        raise RuntimeError("PyTorch reports no CUDA/ROCm device")
    torch.cuda.set_device(device_index)
    target = triton.runtime.driver.active.get_current_target()
    if target.backend != "cuda":
        raise RuntimeError(
            f"collector version 1 supports the CUDA backend, found {target.backend}"
        )
    properties = torch.cuda.get_device_properties(device_index)
    capability = (int(properties.major), int(properties.minor))
    if capability < (8, 0):
        raise RuntimeError(
            f"NVIDIA compute capability {capability[0]}.{capability[1]} is below 8.0"
        )
    return torch, triton, target, properties


def _nvidia_field(field: str, device_index: int) -> str:
    command = [
        "nvidia-smi",
        f"--query-gpu={field}",
        "--format=csv,noheader,nounits",
        "-i",
        str(device_index),
    ]
    completed = subprocess.run(command, check=True, capture_output=True, text=True)
    value = completed.stdout.strip().splitlines()
    if len(value) != 1 or not value[0]:
        raise RuntimeError(f"nvidia-smi returned no unique {field}")
    return value[0].strip()


def _preflight() -> dict[str, Any]:
    checks: list[dict[str, Any]] = []

    def record(name: str, passed: bool, detail: str) -> None:
        checks.append({"name": name, "passed": passed, "detail": detail})

    record("host_os", platform.system() == "Linux", platform.system())
    triton_spec = importlib.util.find_spec("triton")
    torch_spec = importlib.util.find_spec("torch")
    record("triton_import", triton_spec is not None, "present" if triton_spec else "missing")
    record("torch_import", torch_spec is not None, "present" if torch_spec else "missing")
    if torch_spec is not None:
        import torch

        cuda_available = bool(torch.cuda.is_available())
        record("torch_device", cuda_available, f"torch={torch.__version__}")
        if cuda_available:
            properties = torch.cuda.get_device_properties(0)
            capability = (int(properties.major), int(properties.minor))
            record(
                "nvidia_compute_capability",
                capability >= (8, 0),
                f"{properties.name}; cc={capability[0]}.{capability[1]}",
            )
    try:
        device_name = _nvidia_field("name", 0)
        capability_text = _nvidia_field("compute_cap", 0)
        major, minor = (int(part) for part in capability_text.split(".", maxsplit=1))
        record(
            "nvidia_smi_compute_capability",
            (major, minor) >= (8, 0),
            f"{device_name}; cc={major}.{minor}",
        )
    except (FileNotFoundError, RuntimeError, subprocess.SubprocessError, ValueError) as error:
        record("nvidia_smi_compute_capability", False, f"unavailable: {error}")
    ready = all(check["passed"] for check in checks)
    return {"schema": COLLECTOR_SCHEMA, "ready": ready, "checks": checks}


def _dtype(torch, name: str):
    mapping = {
        "f16": torch.float16,
        "bf16": torch.bfloat16,
        "f32": torch.float32,
        "f64": torch.float64,
    }
    return mapping[name]


def _tensor_bytes(torch, tensor) -> bytes:
    return tensor.detach().contiguous().view(torch.uint8).numpy().tobytes()


def _inputs(torch, dtype_name: str, element_count: int, seed: int):
    generator = torch.Generator(device="cpu")
    generator.manual_seed(seed)
    dtype = _dtype(torch, dtype_name)
    return (
        torch.randn(element_count, dtype=dtype, generator=generator),
        torch.randn(element_count, dtype=dtype, generator=generator),
    )


def _launch(kernel, triton, x, y, output, element_count: int, block_size: int, num_warps: int):
    grid = (triton.cdiv(element_count, block_size),)
    kernel[grid](
        x,
        y,
        output,
        element_count,
        BLOCK_SIZE=block_size,
        num_warps=num_warps,
    )


def _compile(args):
    output_dir = args.output_dir.resolve()
    report_path = output_dir / "report.json"
    if report_path.exists() and not args.force:
        raise FileExistsError(f"refusing to overwrite {report_path}")
    torch, triton, target, properties = _runtime(args.device)
    source = args.source.resolve(strict=True)
    module = _module_from_source(source, "ritl_collected_tiled_add")
    kernel = getattr(module, args.entry, None)
    if kernel is None or not hasattr(kernel, "warmup"):
        raise RuntimeError(f"{args.entry!r} is not a Triton JIT kernel")
    x_cpu, y_cpu = _inputs(torch, args.dtype, args.element_count, args.seed)
    device = torch.device("cuda", args.device)
    x = x_cpu.to(device)
    y = y_cpu.to(device)
    output = torch.empty_like(x)
    grid = (triton.cdiv(args.element_count, args.block_size),)
    compiled = kernel.warmup(
        x,
        y,
        output,
        args.element_count,
        BLOCK_SIZE=args.block_size,
        num_warps=args.num_warps,
        grid=grid,
    )
    metadata = compiled.metadata
    pending_artifacts = []
    for stage, payload in sorted(compiled.asm.items()):
        if not STAGE_NAME.fullmatch(stage):
            continue
        payload_bytes = payload if isinstance(payload, bytes) else payload.encode("utf-8")
        if not payload_bytes:
            continue
        file_name = f"kernel.{stage}"
        artifact_path = output_dir / file_name
        if artifact_path.exists() and not args.force:
            raise FileExistsError(f"refusing to overwrite {artifact_path}")
        pending_artifacts.append((stage, file_name, artifact_path, payload_bytes))
    if not any(stage == "cubin" for stage, _, _, _ in pending_artifacts):
        raise RuntimeError("compiled CUDA kernel did not expose a cubin artifact")
    output_dir.mkdir(parents=True, exist_ok=True)
    artifacts = []
    for stage, file_name, artifact_path, payload_bytes in pending_artifacts:
        artifact_path.write_bytes(payload_bytes)
        artifacts.append(
            {
                "stage": stage,
                "file": file_name,
                "sha256": _sha256(payload_bytes),
                "byte_len": len(payload_bytes),
            }
        )
    report = {
        "schema": COMPILER_SCHEMA,
        "triton_version": triton.__version__,
        "python_version": platform.python_version(),
        "backend": target.backend,
        "target_arch": str(target.arch),
        "warp_size": int(target.warp_size),
        "driver_version": _nvidia_field("driver_version", args.device),
        "kernel_name": args.entry,
        "source_sha256": _sha256(source.read_bytes()),
        "block_size": args.block_size,
        "num_warps": args.num_warps,
        "num_stages": int(metadata.num_stages),
        "shared_memory_bytes": int(metadata.shared),
        "artifacts": artifacts,
    }
    report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report_path, properties.name


def _benchmark(args):
    output_dir = args.output_dir.resolve()
    report_path = output_dir / "report.json"
    if report_path.exists() and not args.force:
        raise FileExistsError(f"refusing to overwrite {report_path}")
    compiler_report_id = _require_digest(args.compiler_report_id, "--compiler-report-id")
    torch, triton, target, properties = _runtime(args.device)
    source = args.source.resolve(strict=True)
    collector_bytes = Path(__file__).resolve().read_bytes()
    module = _module_from_source(source, "ritl_benchmarked_tiled_add")
    kernel = getattr(module, args.entry, None)
    if kernel is None:
        raise RuntimeError(f"kernel {args.entry!r} is missing")
    x_cpu, y_cpu = _inputs(torch, args.dtype, args.element_count, args.seed)
    input_commitment = _sha256(
        b"ritl.triton.inputs/1\0"
        + args.dtype.encode("ascii")
        + args.element_count.to_bytes(8, "big")
        + _tensor_bytes(torch, x_cpu)
        + _tensor_bytes(torch, y_cpu)
    )
    device = torch.device("cuda", args.device)
    x = x_cpu.to(device)
    y = y_cpu.to(device)
    output = torch.empty_like(x)
    launch = lambda: _launch(
        kernel,
        triton,
        x,
        y,
        output,
        args.element_count,
        args.block_size,
        args.num_warps,
    )
    launch()
    torch.cuda.synchronize(args.device)
    expected = x_cpu + y_cpu
    observed = output.cpu()
    validation_passed = bool(torch.equal(observed, expected))
    validation_evidence = _sha256(
        b"ritl.triton.output-validation/1\0"
        + _tensor_bytes(torch, expected)
        + _tensor_bytes(torch, observed)
    )
    raw_ms = triton.testing.do_bench(
        launch,
        warmup=args.warmup_ms,
        rep=args.measurement_ms,
        return_mode="all",
    )
    samples_ns = _ms_samples_to_ns([float(sample) for sample in raw_ms])
    harness_config = {
        "schema": COLLECTOR_SCHEMA,
        "entry": args.entry,
        "dtype": args.dtype,
        "element_count": args.element_count,
        "seed": args.seed,
        "warmup_ms": args.warmup_ms,
        "measurement_ms": args.measurement_ms,
        "timer": "triton.testing.do_bench:return_mode=all",
        "synchronization": "triton-device-event-timing-and-synchronize",
    }
    harness_commitment = _sha256(
        b"ritl.triton.harness/1\0"
        + _sha256(collector_bytes).encode("ascii")
        + _canonical_json_bytes(harness_config)
    )
    report = {
        "schema": BENCHMARK_SCHEMA,
        "compiler_report_id": compiler_report_id,
        "device_name": properties.name,
        "device_uuid": _nvidia_field("uuid", args.device),
        "backend": target.backend,
        "target_arch": str(target.arch),
        "driver_version": _nvidia_field("driver_version", args.device),
        "host_os": platform.platform(),
        "host_arch": platform.machine(),
        "kernel_name": args.entry,
        "block_size": args.block_size,
        "num_warps": args.num_warps,
        "element_count": args.element_count,
        "input_sha256": input_commitment,
        "harness_sha256": harness_commitment,
        "timer": harness_config["timer"],
        "synchronization": harness_config["synchronization"],
        "warmup_duration_ms": args.warmup_ms,
        "measurement_duration_ms": args.measurement_ms,
        "samples_ns": samples_ns,
        "output_validation": {
            "status": "passed" if validation_passed else "failed",
            "method": "torch-cpu-exact-equality",
            "cases": 1,
            "evidence_sha256": validation_evidence,
        },
    }
    output_dir.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report_path, validation_passed, len(samples_ns)


def _positive(value: str) -> int:
    parsed = int(value)
    if parsed <= 0:
        raise argparse.ArgumentTypeError("value must be positive")
    return parsed


def _power_of_two(value: str) -> int:
    parsed = _positive(value)
    if parsed & (parsed - 1):
        raise argparse.ArgumentTypeError("value must be a power of two")
    return parsed


def _nonnegative(value: str) -> int:
    parsed = int(value)
    if parsed < 0:
        raise argparse.ArgumentTypeError("value must be nonnegative")
    return parsed


def _common(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--entry", default="tiled_add_kernel")
    parser.add_argument("--dtype", choices=("f16", "bf16", "f32", "f64"), required=True)
    parser.add_argument("--element-count", type=_positive, required=True)
    parser.add_argument("--block-size", type=_power_of_two, required=True)
    parser.add_argument("--num-warps", type=_power_of_two, required=True)
    parser.add_argument("--device", type=_nonnegative, default=0)
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--force", action="store_true")


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    subparsers.add_parser("preflight")
    subparsers.add_parser("self-test")
    compiler = subparsers.add_parser("compiler-report")
    _common(compiler)
    benchmark = subparsers.add_parser("benchmark-report")
    _common(benchmark)
    benchmark.add_argument("--compiler-report-id", required=True)
    benchmark.add_argument("--warmup-ms", type=_positive, default=25)
    benchmark.add_argument("--measurement-ms", type=_positive, default=100)
    return parser


def _self_test() -> None:
    assert _sha256(b"") == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    assert _canonical_json_bytes({"b": 2, "a": 1}) == b'{"a":1,"b":2}'
    assert _ms_samples_to_ns([0.001, 0.0015, 1.0]) == [1000, 1500, 1_000_000]
    try:
        _ms_samples_to_ns([0.0])
    except ValueError:
        pass
    else:
        raise AssertionError("zero timing was accepted")
    _require_digest("1" * 64, "test")


def main() -> int:
    args = _parser().parse_args()
    try:
        if args.command == "preflight":
            result = _preflight()
            print(json.dumps(result, indent=2))
            return 0 if result["ready"] else 2
        if args.command == "self-test":
            _self_test()
            print("RITL Triton collector self-test: ok")
            return 0
        if args.command == "compiler-report":
            report_path, device_name = _compile(args)
            print(f"compiler report: {report_path}")
            print(f"device: {device_name}")
            print("next: import this report with ritl triton-import-compiler-report")
            return 0
        report_path, validation_passed, sample_count = _benchmark(args)
        print(f"benchmark report: {report_path}")
        print(f"samples: {sample_count}")
        print(f"output validation: {'passed' if validation_passed else 'failed'}")
        return 0 if validation_passed else 3
    except Exception as error:  # The CLI boundary reports environment/tool failures.
        print(f"collector error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
