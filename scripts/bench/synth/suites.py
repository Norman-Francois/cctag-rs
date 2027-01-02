"""Declarative synthetic benchmark suites (quick, calibrated sweeps, stress, scaling, FP)."""

from __future__ import annotations

import math

import numpy as np

from ..schema import ImageSpec, MarkerPlacement
from .optics import case_seed

_QUAD_FRACS = (
    (0.25, 0.25, 0.25, -0.25),
    (0.75, 0.25, -0.30, 0.20),
    (0.25, 0.75, -0.15, 0.30),
    (0.75, 0.75, 0.20, -0.20),
)


def _select_ids(n_crowns: int, mode: str) -> list[int]:
    if mode == "sample":
        return [0, 5, 20] if n_crowns == 3 else [0, 25, 63, 127]
    if mode == "critical":
        return [0, 5, 16, 20, 31] if n_crowns == 3 else [0, 25, 62, 63, 94, 95, 111, 126, 127]
    if mode == "all":
        return list(range(32 if n_crowns == 3 else 128))
    return [int(tok.strip()) for tok in mode.split(",") if tok.strip()]


def _sweep_ids_quad(n_crowns: int, ids_mode: str) -> list[int]:
    if ids_mode in {"sample", "critical", "all"}:
        # Use well-separated IDs so optical/geometric sweeps isolate detector limits.
        return [0, 5, 16, 20] if n_crowns == 3 else [0, 25, 42, 80]
    custom = _select_ids(n_crowns, ids_mode)
    return [custom[i % len(custom)] for i in range(4)]


def _recommended_layers(radius: float) -> int:
    if radius >= 220.0:
        return 6
    if radius >= 120.0:
        return 5
    return 4


def _sweep_grid_size(radius: float) -> int:
    # Ensure 2x2 grid spacing >= 2 * 1.35 * outer_radius so quiet zones never overlap.
    dim = int(math.ceil(radius * 5.6))
    return max(320, ((dim + 15) // 16) * 16)


def _sweep_quad_placements(
    width: int,
    height: int,
    marker_ids: list[int],
    outer_radius: float,
    *,
    tilt_deg: float = 0.0,
    rots: tuple[float, float, float, float] = (0.0, 45.0, 90.0, 135.0),
    occlusion_deg: float = 0.0,
    occ_angles: tuple[float, float, float, float] = (20.0, 110.0, 200.0, 290.0),
    low: float = 0.0,
    high: float = 255.0,
    quiet_factor: float = 1.30,
    k1_distortion: float = 0.0,
    centers: tuple[tuple[float, float], ...] | None = None,
) -> list[MarkerPlacement]:
    coords = (
        centers
        if centers is not None
        else tuple((fx * width + dx, fy * height + dy) for fx, fy, dx, dy in _QUAD_FRACS)
    )
    return [
        MarkerPlacement(
            id=marker_ids[idx],
            x=cx,
            y=cy,
            outer_radius=outer_radius,
            tilt_deg=tilt_deg,
            rot_deg=rots[idx],
            occlusion_deg=occlusion_deg,
            occlusion_angle_deg=occ_angles[idx],
            low=low,
            high=high,
            quiet_factor=quiet_factor,
            k1_distortion=k1_distortion,
        )
        for idx, (cx, cy) in enumerate(coords)
    ]


def _build_multi_marker_spec(
    case_id: str,
    width: int,
    height: int,
    n_crowns: int,
    count: int,
    base_seed: int,
    background_kind: str,
) -> ImageSpec:
    rng = np.random.default_rng(case_seed(case_id, base_seed))
    bank_len = 32 if n_crowns == 3 else 128
    placements: list[MarkerPlacement] = []
    cols = max(2, int(math.ceil(math.sqrt(count * width / max(height, 1)))))
    rows = max(1, int(math.ceil(count / cols)))
    cell_w, cell_h = width / cols, height / rows
    max_r = min(cell_w, cell_h) * 0.28
    min_r = max(24.0, min(max_r * 0.55, 45.0))

    idx = 0
    for r_i in range(rows):
        for c_i in range(cols):
            if idx >= count:
                break
            radius = float(rng.uniform(min_r, max(min_r + 1.0, max_r)))
            pad = radius * 1.35
            x_lo, x_hi = c_i * cell_w + pad, (c_i + 1) * cell_w - pad
            y_lo, y_hi = r_i * cell_h + pad, (r_i + 1) * cell_h - pad
            cx = float(rng.uniform(min(x_lo, x_hi), max(x_lo, x_hi)))
            cy = float(rng.uniform(min(y_lo, y_hi), max(y_lo, y_hi)))
            placements.append(
                MarkerPlacement(
                    id=int((idx * 17 + rng.integers(0, bank_len)) % bank_len),
                    x=cx,
                    y=cy,
                    outer_radius=radius,
                    tilt_deg=float(rng.uniform(0.0, 48.0)),
                    rot_deg=float(rng.uniform(0.0, 180.0)),
                    low=10.0,
                    high=245.0,
                )
            )
            idx += 1

    return ImageSpec(
        case_id=case_id,
        width=width,
        height=height,
        n_crowns=n_crowns,
        category="scaling",
        sweep="resolution_px",
        param_name="resolution",
        param_value=f"{width}x{height} ({count} markers)",
        markers=placements,
        background_kind=background_kind,
        background_value=245.0,
        recommended_layers=_recommended_layers(max_r),
    )


def _build_quick_specs(n_crowns: int, ids_mode: str, base_seed: int) -> list[ImageSpec]:
    tag = f"c{n_crowns}"
    anchor_id = 5 if n_crowns == 3 else 25
    specs = [
        ImageSpec(
            case_id=f"quick_ideal_{tag}_id{mid:03d}",
            width=256,
            height=256,
            n_crowns=n_crowns,
            category="quick",
            markers=[MarkerPlacement(id=mid, x=128.3, y=127.7, outer_radius=70.0)],
        )
        for mid in _select_ids(n_crowns, ids_mode)[:3]
    ]
    specs.extend(
        [
            ImageSpec(
                case_id=f"quick_tilt60_{tag}",
                width=320,
                height=320,
                n_crowns=n_crowns,
                category="quick",
                markers=[
                    MarkerPlacement(
                        id=anchor_id,
                        x=160.2,
                        y=159.8,
                        outer_radius=85.0,
                        tilt_deg=60.0,
                        rot_deg=25.0,
                    )
                ],
            ),
            ImageSpec(
                case_id=f"quick_motion8_{tag}",
                width=256,
                height=256,
                n_crowns=n_crowns,
                category="quick",
                markers=[MarkerPlacement(id=anchor_id, x=128.0, y=128.0, outer_radius=75.0)],
                motion_blur_len=8.0,
            ),
            ImageSpec(
                case_id=f"quick_noise18_{tag}",
                width=256,
                height=256,
                n_crowns=n_crowns,
                category="quick",
                markers=[MarkerPlacement(id=anchor_id, x=128.0, y=128.0, outer_radius=75.0)],
                sigma_noise=18.0,
            ),
            ImageSpec(
                case_id=f"quick_occ30_{tag}",
                width=256,
                height=256,
                n_crowns=n_crowns,
                category="quick",
                markers=[
                    MarkerPlacement(
                        id=anchor_id, x=128.0, y=128.0, outer_radius=75.0, occlusion_deg=30.0
                    )
                ],
            ),
            _build_multi_marker_spec(
                f"quick_1080p_{tag}", 1920, 1080, n_crowns, 6, base_seed, "solid"
            ),
        ]
    )
    return specs


def _build_geometric_sweeps(n_crowns: int, quad_ids: list[int]) -> list[ImageSpec]:
    tag = f"c{n_crowns}"
    specs: list[ImageSpec] = []

    for tilt in (0, 25, 50, 65, 75, 80, 82, 84):
        specs.append(
            ImageSpec(
                case_id=f"sweep_tilt_{tag}_{tilt:02d}deg",
                width=512,
                height=512,
                n_crowns=n_crowns,
                category="sweep_tilt",
                sweep="tilt_deg",
                param_name="tilt_deg",
                param_value=float(tilt),
                markers=_sweep_quad_placements(
                    512,
                    512,
                    quad_ids,
                    60.0,
                    tilt_deg=float(tilt),
                    rots=(12.0, 48.0, 83.0, 127.0),
                ),
            )
        )

    for radius in (12, 16, 18, 20, 24, 35, 70, 140, 260):
        dim = _sweep_grid_size(float(radius))
        specs.append(
            ImageSpec(
                case_id=f"sweep_radius_{tag}_r{radius:03d}",
                width=dim,
                height=dim,
                n_crowns=n_crowns,
                category="sweep_radius",
                sweep="outer_radius",
                param_name="outer_radius",
                param_value=float(radius),
                markers=_sweep_quad_placements(dim, dim, quad_ids, float(radius)),
                recommended_layers=_recommended_layers(float(radius)),
            )
        )

    for clip_frac in (0.0, 0.15, 0.30, 0.45, 0.55):
        r_out = 70.0
        d_edge = r_out * (1.0 - 2.0 * clip_frac)
        # Diagonal placement keeps adjacent border markers ~392 px apart.
        edge_centers = (
            (d_edge, 200.25),
            (640.0 - d_edge, 440.25),
            (440.25, d_edge),
            (200.25, 640.0 - d_edge),
        )
        specs.append(
            ImageSpec(
                case_id=f"sweep_clip_{tag}_{int(round(clip_frac * 100)):02d}pct",
                width=640,
                height=640,
                n_crowns=n_crowns,
                category="sweep_clipping",
                sweep="clip_fraction",
                param_name="clip_fraction",
                param_value=float(clip_frac),
                markers=_sweep_quad_placements(640, 640, quad_ids, r_out, centers=edge_centers),
            )
        )

    off_centers = (
        (576.0 * 0.30 + 0.25, 576.0 * 0.30 - 0.25),
        (576.0 * 0.70 - 0.25, 576.0 * 0.30 + 0.20),
        (576.0 * 0.30 - 0.20, 576.0 * 0.70 + 0.25),
        (576.0 * 0.70 + 0.20, 576.0 * 0.70 - 0.20),
    )
    for k1 in (0.0, -0.08, -0.16, -0.25, -0.35, -0.45):
        specs.append(
            ImageSpec(
                case_id=f"sweep_radial_{tag}_k{abs(k1):.2f}",
                width=576,
                height=576,
                n_crowns=n_crowns,
                category="sweep_radial_distortion",
                sweep="k1_distortion",
                param_name="k1_distortion",
                param_value=float(k1),
                markers=_sweep_quad_placements(
                    576,
                    576,
                    quad_ids,
                    55.0,
                    k1_distortion=float(k1),
                    centers=off_centers,
                ),
            )
        )

    return specs


def _build_photometric_sweeps(n_crowns: int, quad_ids: list[int]) -> list[ImageSpec]:
    tag = f"c{n_crowns}"
    specs: list[ImageSpec] = []

    for sigma_b in (0.0, 1.5, 3.0, 4.5, 6.0, 7.5):
        specs.append(
            ImageSpec(
                case_id=f"sweep_blur_{tag}_s{sigma_b:.1f}",
                width=512,
                height=512,
                n_crowns=n_crowns,
                category="sweep_gaussian_blur",
                sweep="sigma_blur",
                param_name="sigma_blur",
                param_value=float(sigma_b),
                markers=_sweep_quad_placements(512, 512, quad_ids, 55.0),
                sigma_blur=float(sigma_b),
            )
        )

    for m_len in (0, 4, 8, 14, 20, 28, 36):
        specs.append(
            ImageSpec(
                case_id=f"sweep_motion_{tag}_len{m_len:02d}",
                width=512,
                height=512,
                n_crowns=n_crowns,
                category="sweep_motion_blur",
                sweep="motion_blur_len",
                param_name="motion_blur_len",
                param_value=float(m_len),
                markers=_sweep_quad_placements(512, 512, quad_ids, 65.0),
                motion_blur_len=float(m_len),
            )
        )

    for sigma_n in (0, 15, 30, 45, 60, 80):
        specs.append(
            ImageSpec(
                case_id=f"sweep_noise_{tag}_s{sigma_n:02d}",
                width=512,
                height=512,
                n_crowns=n_crowns,
                category="sweep_noise",
                sweep="sigma_noise",
                param_name="sigma_noise",
                param_value=float(sigma_n),
                markers=_sweep_quad_placements(512, 512, quad_ids, 60.0, low=25.0, high=230.0),
                sigma_noise=float(sigma_n),
                background_value=230.0,
            )
        )

    for occ in (0, 45, 90, 135, 180, 225, 270):
        specs.append(
            ImageSpec(
                case_id=f"sweep_occ_{tag}_{occ:03d}deg",
                width=512,
                height=512,
                n_crowns=n_crowns,
                category="sweep_occlusion",
                sweep="occlusion_deg",
                param_name="occlusion_deg",
                param_value=float(occ),
                markers=_sweep_quad_placements(
                    512,
                    512,
                    quad_ids,
                    65.0,
                    occlusion_deg=float(occ),
                    occ_angles=(20.0, 110.0, 200.0, 290.0),
                ),
            )
        )

    for lo, hi in ((7, 247), (67, 187), (97, 157), (111, 143), (121, 133), (124, 130)):
        specs.append(
            ImageSpec(
                case_id=f"sweep_contrast_{tag}_{lo}_{hi}",
                width=512,
                height=512,
                n_crowns=n_crowns,
                category="sweep_contrast",
                sweep="contrast_span",
                param_name="contrast_span",
                param_value=float(hi - lo),
                markers=_sweep_quad_placements(
                    512, 512, quad_ids, 60.0, low=float(lo), high=float(hi)
                ),
                sigma_noise=3.0,
                background_value=float(hi),
            )
        )

    for margin in (0.0, 0.01, 0.03, 0.06, 0.12, 0.25):
        specs.append(
            ImageSpec(
                case_id=f"sweep_margin_{tag}_{int(round(margin * 100)):02d}",
                width=512,
                height=512,
                n_crowns=n_crowns,
                category="sweep_margin",
                sweep="margin_ratio",
                param_name="margin_ratio",
                param_value=float(margin),
                markers=_sweep_quad_placements(
                    512, 512, quad_ids, 65.0, quiet_factor=1.0 + float(margin)
                ),
                background_kind="solid",
                background_value=0.0,
            )
        )

    return specs


def _build_stress_specs(n_crowns: int) -> list[ImageSpec]:
    tag = f"c{n_crowns}"
    anchor_id = 5 if n_crowns == 3 else 25
    return [
        ImageSpec(
            case_id=f"stress_combined_hard_{tag}",
            width=320,
            height=320,
            n_crowns=n_crowns,
            category="stress",
            markers=[
                MarkerPlacement(
                    id=anchor_id,
                    x=160.3,
                    y=159.6,
                    outer_radius=85.0,
                    tilt_deg=52.0,
                    rot_deg=35.0,
                    low=35.0,
                    high=215.0,
                )
            ],
            sigma_blur=1.0,
            sigma_noise=12.0,
            vignette_strength=0.25,
            background_value=215.0,
        ),
        ImageSpec(
            case_id=f"stress_vignette_grad_{tag}",
            width=320,
            height=320,
            n_crowns=n_crowns,
            category="stress",
            markers=[
                MarkerPlacement(
                    id=anchor_id, x=160.0, y=160.0, outer_radius=85.0, low=15.0, high=235.0
                )
            ],
            vignette_strength=0.35,
            gradient_strength=0.25,
            poisson_noise=True,
            background_value=235.0,
        ),
        ImageSpec(
            case_id=f"stress_glare_{tag}",
            width=320,
            height=320,
            n_crowns=n_crowns,
            category="stress",
            markers=[MarkerPlacement(id=anchor_id, x=160.0, y=160.0, outer_radius=85.0)],
            glare_strength=170.0,
        ),
        ImageSpec(
            case_id=f"stress_textured_bg_{tag}",
            width=512,
            height=512,
            n_crowns=n_crowns,
            category="stress",
            markers=[
                MarkerPlacement(
                    id=anchor_id, x=256.4, y=255.6, outer_radius=90.0, tilt_deg=35.0, rot_deg=15.0
                )
            ],
            background_kind="texture",
        ),
        ImageSpec(
            case_id=f"stress_12bit_in_16bit_{tag}",
            width=320,
            height=320,
            n_crowns=n_crowns,
            category="stress",
            markers=[MarkerPlacement(id=anchor_id, x=160.0, y=160.0, outer_radius=85.0)],
            bit_depth=16,
        ),
    ]


def _build_scaling_specs(n_crowns: int, include_24mp: bool, base_seed: int) -> list[ImageSpec]:
    tag = f"c{n_crowns}"
    specs = [
        _build_multi_marker_spec(
            f"scaling_1080p_clean_{tag}", 1920, 1080, n_crowns, 12, base_seed, "solid"
        ),
        _build_multi_marker_spec(
            f"scaling_1080p_textured_{tag}", 1920, 1080, n_crowns, 12, base_seed, "texture"
        ),
        _build_multi_marker_spec(
            f"scaling_12mp_{tag}", 4000, 3000, n_crowns, 24, base_seed, "texture"
        ),
    ]
    if include_24mp:
        specs.append(
            _build_multi_marker_spec(
                f"scaling_24mp_{tag}", 6000, 4000, n_crowns, 36, base_seed, "texture"
            )
        )
    return specs


def _build_bank_coverage_specs(n_crowns: int, ids_mode: str) -> list[ImageSpec]:
    tag = f"c{n_crowns}"
    subset = "all" if ids_mode == "all" else "critical"
    return [
        ImageSpec(
            case_id=f"bank_{tag}_id{mid:03d}",
            width=288,
            height=288,
            n_crowns=n_crowns,
            category="bank_coverage",
            markers=[MarkerPlacement(id=mid, x=144.3, y=143.7, outer_radius=85.0)],
        )
        for mid in _select_ids(n_crowns, subset)
    ]


def _build_false_positive_specs(primary_crowns: int) -> list[ImageSpec]:
    return [
        ImageSpec(
            case_id=f"fp_negative_{kind}",
            width=512,
            height=512,
            n_crowns=primary_crowns,
            category="false_positives",
            markers=[],
            background_kind=kind,
        )
        for kind in ("texture", "checkerboard", "decoy_rings")
    ]


def build_suite_specs(
    suite: str,
    crowns_list: list[int],
    ids_mode: str,
    seed: int,
) -> list[ImageSpec]:
    """Build deterministic benchmark scenarios for the requested suite."""
    specs: list[ImageSpec] = []
    want_quick = suite == "quick"
    want_sweeps = suite in {"standard", "sweeps", "all"}
    want_stress = suite in {"standard", "stress", "all"}
    want_fp = suite in {"standard", "false-positives", "all"}
    want_scaling = suite in {"standard", "scaling", "all"}
    want_bank = suite in {"all", "bank-coverage"}

    for n_crowns in crowns_list:
        quad_ids = _sweep_ids_quad(n_crowns, ids_mode)
        if want_quick:
            specs.extend(_build_quick_specs(n_crowns, ids_mode, seed))
        if want_sweeps:
            specs.extend(_build_geometric_sweeps(n_crowns, quad_ids))
            specs.extend(_build_photometric_sweeps(n_crowns, quad_ids))
        if want_stress:
            specs.extend(_build_stress_specs(n_crowns))
        if want_scaling:
            specs.extend(_build_scaling_specs(n_crowns, suite in {"all", "scaling"}, seed))
        if want_bank:
            specs.extend(_build_bank_coverage_specs(n_crowns, ids_mode))

    if want_fp:
        specs.extend(_build_false_positive_specs(crowns_list[0]))

    return specs
