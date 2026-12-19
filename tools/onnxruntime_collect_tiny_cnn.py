#!/usr/bin/env python3
"""Build and benchmark the RITL tiny-CNN ONNX boundary on CPU.

This collector is intentionally outside the trusted Rust core. Its JSON output
is imported only as finite execution and measurement evidence; it does not
prove that the ONNX graph refines the RITL execution graph.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import struct
import sys
import time
from pathlib import Path
from typing import Iterable

import numpy as np


REPORT_SCHEMA = "ritl.external.onnx-runtime.benchmark/1"
GRAPH_NAME = "ritl_tiny_cnn"
NUMERICAL_LOWERING = "f64-input-f32-compute-f64-output"
OPSET = 13
IR_VERSION = 8


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def checked_digest(value: str, option: str) -> str:
    text = value.strip().lower()
    if len(text) != 64 or any(char not in "0123456789abcdef" for char in text):
        raise ValueError(f"{option} must be a 64-character SHA-256 digest")
    if set(text) == {"0"}:
        raise ValueError(f"{option} must be nonzero")
    return text


def build_model(output: Path, realization: str) -> None:
    try:
        import onnx
        from onnx import TensorProto, helper
    except ImportError as error:
        raise RuntimeError("the `onnx` Python package is required to build the model") from error

    inputs = [
        helper.make_tensor_value_info("image", TensorProto.DOUBLE, [1, 1, 8, 8]),
        helper.make_tensor_value_info("Wfeature", TensorProto.DOUBLE, [2, 1, 3, 3]),
        helper.make_tensor_value_info("Wclass", TensorProto.DOUBLE, [3, 2, 6, 6]),
    ]
    outputs = [
        helper.make_tensor_value_info("logits", TensorProto.DOUBLE, [1, 3, 1, 1])
    ]
    nodes = [
        helper.make_node(
            "Cast", ["image"], ["image_f32"], name="CastImageToF32", to=TensorProto.FLOAT
        ),
        helper.make_node(
            "Cast",
            ["Wfeature"],
            ["Wfeature_f32"],
            name="CastFeatureWeightsToF32",
            to=TensorProto.FLOAT,
        ),
        helper.make_node(
            "Cast",
            ["Wclass"],
            ["Wclass_f32"],
            name="CastClassWeightsToF32",
            to=TensorProto.FLOAT,
        ),
    ]
    if realization == "baseline":
        nodes.extend(
            [
                helper.make_node(
                    "Conv",
                    ["image_f32", "Wfeature_f32"],
                    ["features_linear"],
                    name="FeatureConv",
                    strides=[1, 1],
                    pads=[0, 0, 0, 0],
                    dilations=[1, 1],
                    group=1,
                ),
                helper.make_node(
                    "Relu", ["features_linear"], ["features"], name="FeatureRelu"
                ),
            ]
        )
    else:
        nodes.append(
            helper.make_node(
                "FusedConv",
                ["image_f32", "Wfeature_f32"],
                ["features"],
                name="FusedFeatureConvRelu",
                domain="com.microsoft",
                strides=[1, 1],
                pads=[0, 0, 0, 0],
                dilations=[1, 1],
                group=1,
                activation="Relu",
            )
        )
    nodes.extend(
        [
        helper.make_node(
            "Conv",
            ["features", "Wclass_f32"],
            ["logits_f32"],
            name="ClassConv",
            strides=[1, 1],
            pads=[0, 0, 0, 0],
            dilations=[1, 1],
            group=1,
        ),
            helper.make_node(
                "Cast",
                ["logits_f32"],
                ["logits"],
                name="CastLogitsToF64",
                to=TensorProto.DOUBLE,
            ),
        ]
    )
    graph_name = GRAPH_NAME if realization == "baseline" else f"{GRAPH_NAME}_fused"
    opsets = [helper.make_opsetid("", OPSET)]
    if realization == "fused":
        opsets.append(helper.make_opsetid("com.microsoft", 1))
    graph = helper.make_graph(nodes, graph_name, inputs, outputs)
    model = helper.make_model(
        graph,
        producer_name="ritl-external-collector",
        producer_version="1",
        opset_imports=opsets,
    )
    model.ir_version = IR_VERSION
    metadata = model.metadata_props.add()
    metadata.key = "ritl.execution"
    metadata.value = "layer_by_layer"
    metadata = model.metadata_props.add()
    metadata.key = "ritl.translation_validation"
    metadata.value = "open"
    metadata = model.metadata_props.add()
    metadata.key = "ritl.numerical_lowering"
    metadata.value = NUMERICAL_LOWERING
    if realization == "fused":
        metadata = model.metadata_props.add()
        metadata.key = "ritl.realization"
        metadata.value = realization
    onnx.checker.check_model(model, full_check=True)
    payload = model.SerializeToString(deterministic=True)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(payload)
    print(
        json.dumps(
            {
                "model": str(output),
                "byte_len": len(payload),
                "sha256": sha256_bytes(payload),
                "graph": graph_name,
                "realization": realization,
                "ir_version": IR_VERSION,
                "opset": OPSET,
            },
            indent=2,
            sort_keys=True,
        )
    )


def deterministic_inputs() -> dict[str, np.ndarray]:
    image = (np.arange(64, dtype=np.float64).reshape(1, 1, 8, 8) - 31.5) / 32.0
    feature_index = np.arange(18, dtype=np.float64).reshape(2, 1, 3, 3)
    wfeature = ((feature_index % 7.0) - 3.0) / 17.0
    class_index = np.arange(216, dtype=np.float64).reshape(3, 2, 6, 6)
    wclass = ((class_index % 19.0) - 9.0) / 23.0
    return {
        "image": np.ascontiguousarray(image),
        "Wfeature": np.ascontiguousarray(wfeature),
        "Wclass": np.ascontiguousarray(wclass),
    }


def tensor_bundle_digest(tensors: Iterable[tuple[str, np.ndarray]]) -> str:
    digest = hashlib.sha256()
    digest.update(b"ritl.onnx-runtime.tensor-bundle/1\0")
    for name, tensor in tensors:
        name_bytes = name.encode("utf-8")
        dtype_bytes = tensor.dtype.str.encode("ascii")
        digest.update(struct.pack("<Q", len(name_bytes)))
        digest.update(name_bytes)
        digest.update(struct.pack("<Q", len(dtype_bytes)))
        digest.update(dtype_bytes)
        digest.update(struct.pack("<Q", tensor.ndim))
        for dimension in tensor.shape:
            digest.update(struct.pack("<Q", dimension))
        raw = tensor.tobytes(order="C")
        digest.update(struct.pack("<Q", len(raw)))
        digest.update(raw)
    return digest.hexdigest()


def conv2d_valid(source: np.ndarray, weights: np.ndarray) -> np.ndarray:
    batch, input_channels, input_height, input_width = source.shape
    output_channels, weight_channels, kernel_height, kernel_width = weights.shape
    if input_channels != weight_channels:
        raise ValueError("reference convolution channel mismatch")
    output_height = input_height - kernel_height + 1
    output_width = input_width - kernel_width + 1
    output = np.zeros(
        (batch, output_channels, output_height, output_width), dtype=np.float64
    )
    for n in range(batch):
        for co in range(output_channels):
            for ho in range(output_height):
                for wo in range(output_width):
                    accumulator = 0.0
                    for ci in range(input_channels):
                        for kh in range(kernel_height):
                            for kw in range(kernel_width):
                                accumulator += (
                                    source[n, ci, ho + kh, wo + kw]
                                    * weights[co, ci, kh, kw]
                                )
                    output[n, co, ho, wo] = accumulator
    return output


def reference_tiny_cnn(inputs: dict[str, np.ndarray]) -> np.ndarray:
    features_linear = conv2d_valid(inputs["image"], inputs["Wfeature"])
    features = np.maximum(features_linear, 0.0)
    return conv2d_valid(features, inputs["Wclass"])


def graph_optimization(ort: object, name: str) -> object:
    return {
        "disabled": ort.GraphOptimizationLevel.ORT_DISABLE_ALL,
        "basic": ort.GraphOptimizationLevel.ORT_ENABLE_BASIC,
        "extended": ort.GraphOptimizationLevel.ORT_ENABLE_EXTENDED,
        "all": ort.GraphOptimizationLevel.ORT_ENABLE_ALL,
    }[name]


def benchmark(args: argparse.Namespace) -> None:
    try:
        import onnx
        import onnxruntime as ort
    except ImportError as error:
        raise RuntimeError("both `onnx` and `onnxruntime` are required") from error

    model_path = args.model.resolve()
    model_bytes = model_path.read_bytes()
    model = onnx.load_model_from_string(model_bytes)
    onnx.checker.check_model(model, full_check=True)
    opsets = [entry.version for entry in model.opset_import if entry.domain in ("", "ai.onnx")]
    if len(opsets) != 1:
        raise RuntimeError("the collector expects exactly one default-domain ONNX opset")

    options = ort.SessionOptions()
    options.graph_optimization_level = graph_optimization(ort, args.optimization)
    options.execution_mode = (
        ort.ExecutionMode.ORT_SEQUENTIAL
        if args.execution_mode == "sequential"
        else ort.ExecutionMode.ORT_PARALLEL
    )
    options.intra_op_num_threads = args.intra_op_threads
    options.inter_op_num_threads = args.inter_op_threads
    options.enable_cpu_mem_arena = args.enable_cpu_mem_arena
    options.enable_mem_pattern = args.enable_mem_pattern

    optimized_path: Path | None = None
    if args.optimization != "disabled":
        optimized_path = (
            args.optimized_model.resolve()
            if args.optimized_model
            else model_path.with_name(f"{model_path.stem}.{args.optimization}.onnx")
        )
        optimized_path.parent.mkdir(parents=True, exist_ok=True)
        options.optimized_model_filepath = str(optimized_path)

    try:
        session = ort.InferenceSession(
            model_bytes,
            sess_options=options,
            providers=["CPUExecutionProvider"],
        )
    except Exception as error:
        raise RuntimeError(f"ONNX Runtime session creation failed: {error}") from error
    active_providers = session.get_providers()
    if active_providers != ["CPUExecutionProvider"]:
        raise RuntimeError(f"unexpected active providers: {active_providers}")

    inputs = deterministic_inputs()
    expected = reference_tiny_cnn(inputs)
    observed = np.asarray(session.run(["logits"], inputs)[0], dtype=np.float64)
    absolute_tolerance = args.absolute_tolerance
    relative_tolerance = args.relative_tolerance
    absolute_error = np.abs(observed - expected)
    relative_error = absolute_error / np.maximum(np.abs(expected), np.finfo(np.float64).tiny)
    maximum_absolute_error = float(np.max(absolute_error))
    maximum_relative_error = float(np.max(relative_error))
    passed = bool(
        np.allclose(
            observed,
            expected,
            atol=absolute_tolerance,
            rtol=relative_tolerance,
            equal_nan=False,
        )
    )
    if not passed:
        raise RuntimeError(
            "ONNX Runtime output differs from the independent NumPy reference: "
            f"max_abs={maximum_absolute_error}, max_rel={maximum_relative_error}"
        )

    validation_digest = tensor_bundle_digest(
        [("observed", observed), ("expected", expected)]
    )
    for _ in range(args.warmup_iterations):
        session.run(["logits"], inputs)
    samples_ns: list[int] = []
    for _ in range(args.samples):
        started = time.perf_counter_ns()
        session.run(["logits"], inputs)
        elapsed = time.perf_counter_ns() - started
        samples_ns.append(max(elapsed, 1))

    optimized_sha256 = None
    if optimized_path is not None:
        if not optimized_path.is_file():
            raise RuntimeError("ONNX Runtime did not emit the requested optimized model")
        optimized_sha256 = sha256_bytes(optimized_path.read_bytes())

    harness_sha256 = sha256_bytes(Path(__file__).resolve().read_bytes())
    cpu = platform.processor().strip() or os.environ.get("PROCESSOR_IDENTIFIER", "unknown-cpu")
    report = {
        "schema": REPORT_SCHEMA,
        "binding_id": checked_digest(args.binding_id, "--binding-id"),
        "execution_fingerprint": checked_digest(
            args.execution_fingerprint, "--execution-fingerprint"
        ),
        "model_sha256": sha256_bytes(model_bytes),
        "model_byte_len": len(model_bytes),
        "model_ir_version": int(model.ir_version),
        "opset": int(opsets[0]),
        "model_graph_name": model.graph.name,
        "numerical_lowering": NUMERICAL_LOWERING,
        "runtime_version": ort.__version__,
        "execution_provider": "CPUExecutionProvider",
        "available_providers": ort.get_available_providers(),
        "host_os": platform.platform(),
        "host_arch": platform.machine(),
        "cpu": cpu,
        "logical_processors": os.cpu_count() or 1,
        "graph_optimization_level": args.optimization,
        "optimized_model_sha256": optimized_sha256,
        "execution_mode": args.execution_mode,
        "intra_op_threads": args.intra_op_threads,
        "inter_op_threads": args.inter_op_threads,
        "enable_cpu_mem_arena": args.enable_cpu_mem_arena,
        "enable_mem_pattern": args.enable_mem_pattern,
        "input_sha256": tensor_bundle_digest(inputs.items()),
        "harness_sha256": harness_sha256,
        "timer": "perf_counter_ns",
        "warmup_iterations": args.warmup_iterations,
        "samples_ns": samples_ns,
        "profiling_enabled": False,
        "profile_sha256": None,
        "output_validation": {
            "status": "passed",
            "method": "independent-numpy-f64-direct-convolution",
            "cases": int(observed.size),
            "absolute_tolerance": absolute_tolerance,
            "relative_tolerance": relative_tolerance,
            "maximum_absolute_error": maximum_absolute_error,
            "maximum_relative_error": maximum_relative_error,
            "evidence_sha256": validation_digest,
        },
    }
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(
        json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(f"wrote {args.report}")
    print(f"model_sha256={report['model_sha256']}")
    print(f"input_sha256={report['input_sha256']}")
    print(f"samples={len(samples_ns)} min_ns={min(samples_ns)} max_ns={max(samples_ns)}")


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(description=__doc__)
    subparsers = root.add_subparsers(dest="command", required=True)

    model = subparsers.add_parser("build-model", help="build the deterministic tiny-CNN ONNX model")
    model.add_argument("--output", type=Path, required=True)
    model.add_argument("--realization", choices=["baseline", "fused"], default="baseline")
    model.set_defaults(handler=lambda args: build_model(args.output, args.realization))

    run = subparsers.add_parser("benchmark-report", help="execute and measure the model on the CPU EP")
    run.add_argument("--model", type=Path, required=True)
    run.add_argument("--binding-id", required=True)
    run.add_argument("--execution-fingerprint", required=True)
    run.add_argument("--report", type=Path, required=True)
    run.add_argument(
        "--optimization", choices=["disabled", "basic", "extended", "all"], default="disabled"
    )
    run.add_argument("--optimized-model", type=Path)
    run.add_argument("--execution-mode", choices=["sequential", "parallel"], default="sequential")
    run.add_argument("--intra-op-threads", type=int, default=1)
    run.add_argument("--inter-op-threads", type=int, default=1)
    run.add_argument("--warmup-iterations", type=int, default=20)
    run.add_argument("--samples", type=int, default=100)
    run.add_argument("--absolute-tolerance", type=float, default=1e-5)
    run.add_argument("--relative-tolerance", type=float, default=1e-5)
    run.add_argument(
        "--enable-cpu-mem-arena", action=argparse.BooleanOptionalAction, default=True
    )
    run.add_argument(
        "--enable-mem-pattern", action=argparse.BooleanOptionalAction, default=True
    )
    run.set_defaults(handler=benchmark)
    return root


def main() -> int:
    args = parser().parse_args()
    numeric_options = [
        ("--intra-op-threads", getattr(args, "intra_op_threads", 0), 0),
        ("--inter-op-threads", getattr(args, "inter_op_threads", 0), 0),
        ("--warmup-iterations", getattr(args, "warmup_iterations", 1), 1),
        ("--samples", getattr(args, "samples", 1), 1),
    ]
    for name, value, minimum in numeric_options:
        if value < minimum:
            raise ValueError(f"{name} must be at least {minimum}")
    args.handler(args)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
