"""Shared domain dataclasses and typed report schemas for `scripts/bench`."""

from __future__ import annotations

from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, TypedDict


@dataclass(frozen=True)
class MarkerPlacement:
    """Single CCTag target placed in a synthetic image."""

    id: int
    x: float
    y: float
    outer_radius: float
    tilt_deg: float = 0.0
    rot_deg: float = 0.0
    perspective_depth: float = 4.5
    occlusion_deg: float = 0.0
    occlusion_angle_deg: float = 30.0
    low: float = 0.0
    high: float = 255.0
    quiet_factor: float = 1.30
    k1_distortion: float = 0.0


@dataclass(frozen=True)
class ImageSpec:
    """Full specification of one synthetic benchmark frame."""

    case_id: str
    width: int
    height: int
    n_crowns: int
    category: str
    sweep: str | None = None
    param_name: str | None = None
    param_value: float | str | None = None
    markers: list[MarkerPlacement] = field(default_factory=list)
    sigma_blur: float = 0.0
    motion_blur_len: float = 0.0
    motion_blur_angle_deg: float = 25.0
    sigma_noise: float = 0.0
    poisson_noise: bool = False
    vignette_strength: float = 0.0
    gradient_strength: float = 0.0
    glare_strength: float = 0.0
    background_kind: str = "solid"
    background_value: float = 255.0
    bit_depth: int = 8
    recommended_layers: int = 4
    seed_offset: int | None = None


@dataclass(frozen=True)
class InputItem:
    """Single benchmark image and its optional ground truth / parameters."""

    case_id: str
    path: Path
    n_crowns: int
    layers: int | None = None
    normalize_16bit: bool = False
    width: int | None = None
    height: int | None = None
    category: str = "dataset"
    sweep: str | None = None
    param_name: str | None = None
    param_value: float | str | None = None
    gt_markers: list[dict[str, Any]] | None = None


@dataclass(frozen=True)
class DetectedMarkerRecord:
    """Normalized detection record emitted by either Rust or C++."""

    id: int | None
    x: float
    y: float
    status: str
    raw_status: int | None = None
    pyramid_level: int | None = None
    quality: float | None = None
    outer_a: float | None = None
    outer_b: float | None = None
    outer_angle: float | None = None

    @property
    def is_reliable(self) -> bool:
        return self.status == "Reliable"


@dataclass
class EngineRun:
    """Collected timing, memory, and per-image detections for one detector configuration."""

    name: str
    mode: str
    wall_runs_ms: list[float] = field(default_factory=list)
    per_image_ms: dict[str, list[float]] = field(default_factory=lambda: defaultdict(list))
    peak_rss_kb: int | None = None
    detections: dict[str, list[DetectedMarkerRecord]] = field(default_factory=dict)
    errors: dict[str, str] = field(default_factory=dict)


@dataclass(frozen=True)
class MatchedPair:
    """Single matched pair between a reference detection/GT and a candidate detection."""

    marker_id: int | None
    ref_x: float
    ref_y: float
    cand_x: float
    cand_y: float
    dx: float
    dy: float
    dist: float
    pyramid_level: int | None
    same_id: bool


class FloatStats(TypedDict):
    """Descriptive summary statistics over a float sample."""

    count: int
    min: float | None
    median: float | None
    mean: float | None
    iqr: float | None
    p95: float | None
    max: float | None


class StatusCounts(TypedDict):
    """Counts of marker outcomes emitted on a single frame."""

    total: int
    Reliable: int
    Unidentified: int
    NoSelectedCuts: int
    Rejected: int
    Unknown: int


class ErrorCoordBundle(TypedDict):
    """Joint radial and signed Cartesian delta statistics."""

    dist: FloatStats
    dx: FloatStats
    dy: FloatStats


class GTSweepRow(TypedDict):
    """Aggregated ground-truth metrics at a single parameter sweep value."""

    n_crowns: int
    param_name: str | None
    param_value: float | str
    gt: int
    tp: int
    fp: int
    recall: float
    error_stats: FloatStats


class GTCategorySummary(TypedDict):
    """Ground-truth detection metrics aggregated per scenario category."""

    gt: int
    tp: int
    fp: int
    wrong_id: int
    fn: int
    recall: float
    precision: float
    error_stats: FloatStats


class GTPerImage(TypedDict):
    """Per-image ground-truth evaluation details."""

    gt_count: int
    reliable_count: int
    tp: int
    fp: int
    wrong_id: int
    fn: int
    recall: float
    precision: float
    error_stats: FloatStats
    status_counts: StatusCounts
    unmatched_gt: list[dict[str, Any]]
    extra_preds: list[dict[str, Any]]


class GTEvaluation(TypedDict):
    """Full ground-truth evaluation payload for one engine."""

    tolerance_px: float
    gt_markers: int
    tp: int
    fp: int
    wrong_id: int
    fn: int
    precision: float
    recall: float
    f1: float
    error_all: FloatStats
    error_level_0: FloatStats
    error_level_gt0: FloatStats
    by_category: dict[str, GTCategorySummary]
    sweeps: dict[str, list[GTSweepRow]]
    per_image: dict[str, GTPerImage]


class ABThresholdSummary(TypedDict):
    """Agreement counts and rates at a single center tolerance threshold."""

    matched: int
    recall_vs_cpp: float
    precision_vs_cpp: float


class ABPerImage(TypedDict):
    """Per-image Rust vs C++ agreement details."""

    cpp_reliable: int
    rust_reliable: int
    matched: int
    id_mismatches: int
    cpp_only: int
    rust_only: int
    delta_stats: FloatStats
    cpp_status_counts: StatusCounts
    rust_status_counts: StatusCounts
    pairs: list[dict[str, Any]]
    cpp_only_pts: list[dict[str, Any]]
    rust_only_pts: list[dict[str, Any]]


class ABDiscrepancy(TypedDict):
    """Summary entry for an image where Rust and C++ diverge."""

    case_id: str
    path: str
    cpp_reliable: int
    rust_reliable: int
    matched: int
    id_mismatches: int
    cpp_only: int
    rust_only: int
    max_delta_px: float
    details: dict[str, Any]


class ABParity(TypedDict):
    """Cross-engine A/B parity summary (`cctag-rs` vs `alicevision/CCTag`)."""

    tolerance_px: float
    cpp_reliable: int
    rust_reliable: int
    matched: int
    id_mismatches: int
    recall_vs_cpp: float
    precision_vs_cpp: float
    thresholds: dict[str, ABThresholdSummary]
    delta_all: ErrorCoordBundle
    delta_level_0: ErrorCoordBundle
    delta_level_gt0: ErrorCoordBundle
    discrepancies: list[ABDiscrepancy]
    per_image: dict[str, ABPerImage]


class EnginePerf(TypedDict):
    """Timing, throughput, and peak memory metrics for one engine."""

    name: str
    mode: str
    image_count: int
    error_count: int
    total_reliable: int
    total_mpix: float
    mpix_per_sec: float | None
    peak_rss_mb: float | None
    wall_total_ms: FloatStats
    per_image_median_ms: FloatStats
    per_image: dict[str, FloatStats]


class BaselineDiff(TypedDict):
    """Regression diff against a previously saved `results.json` baseline."""

    baseline_git_sha: str | None
    baseline_wall_median_ms: float | None
    current_wall_median_ms: float | None
    speedup_vs_baseline: float | None
    rss_delta_mb: float | None
    recall_delta: float | None
    precision_delta: float | None
    gt_median_error_delta_px: float | None


class EnvMetadata(TypedDict):
    """Host hardware, OS, and binary metadata recorded in reports."""

    platform: str
    machine: str
    cpu_model: str
    cpu_count: int | None
    python: str
    rustc: str | None
    git_sha: str | None
    rust_bin: str | None
    rust_version: str | None
    cpp_bin: str | None
    threads: int | str


class _OptionalBenchmarkFields(TypedDict, total=False):
    baseline_diff: BaselineDiff
    rust_in_process_perf: EnginePerf | None
    cpp_perf: EnginePerf | None
    rust_gt: GTEvaluation | None
    cpp_gt: GTEvaluation | None
    ab_parity: ABParity | None


class BenchmarkPayload(_OptionalBenchmarkFields):
    """Top-level JSON report schema emitted by `benchmark.py`."""

    schema_version: int
    environment: EnvMetadata
    rust_perf: EnginePerf
