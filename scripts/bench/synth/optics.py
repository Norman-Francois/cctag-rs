"""Optical rendering, projective tilt, radial distortion, blur, noise, and clutter."""

from __future__ import annotations

import math
import zlib
from typing import Any

import numpy as np
from numpy.typing import NDArray
from PIL import Image

from ..bank import marker_radii
from ..schema import ImageSpec, MarkerPlacement


def case_seed(case_id: str, base_seed: int) -> int:
    """Derive a deterministic per-case seed independent of other scenarios."""
    return base_seed + (zlib.crc32(case_id.encode("utf-8")) & 0x7FFF_FFFF)


def _build_plane_to_image_homography(
    cx: float,
    cy: float,
    tilt_deg: float,
    rot_deg: float,
    focal_px: float,
) -> NDArray[np.float64]:
    """Return 3x3 plane->image homography mapping `(0, 0, 1)` to `(cx, cy, 1)`."""
    alpha = math.radians(tilt_deg)
    phi = math.radians(rot_deg)
    ca, sa = math.cos(alpha), math.sin(alpha)
    cp, sp = math.cos(phi), math.sin(phi)

    h_tilt = np.array(
        [
            [1.0, 0.0, 0.0],
            [0.0, ca, 0.0],
            [0.0, -sa / max(focal_px, 1e-3), 1.0],
        ],
        dtype=np.float64,
    )
    h_rot = np.array(
        [
            [cp, -sp, cx],
            [sp, cp, cy],
            [0.0, 0.0, 1.0],
        ],
        dtype=np.float64,
    )
    return h_rot @ h_tilt


def _distort_point(
    x: float,
    y: float,
    width: int,
    height: int,
    k1: float,
) -> tuple[float, float]:
    if k1 == 0.0:
        return x, y
    cx0 = (width - 1) * 0.5
    cy0 = (height - 1) * 0.5
    norm = max(width, height) * 0.5
    xu = (x - cx0) / norm
    yu = (y - cy0) / norm
    factor = 1.0 + k1 * (xu * xu + yu * yu)
    return cx0 + xu * factor * norm, cy0 + yu * factor * norm


def _undistort_grid(
    x: NDArray[np.float64],
    y: NDArray[np.float64],
    width: int,
    height: int,
    k1: float,
) -> tuple[NDArray[np.float64], NDArray[np.float64]]:
    """Invert `x_d = x_u * (1 + k1 * r_u^2)` using fixed-point iterations."""
    if k1 == 0.0:
        return x, y
    cx0 = (width - 1) * 0.5
    cy0 = (height - 1) * 0.5
    norm = max(width, height) * 0.5
    xd = (x - cx0) / norm
    yd = (y - cy0) / norm
    xu = xd.copy()
    yu = yd.copy()
    for _ in range(8):
        r2 = np.minimum(xu * xu + yu * yu, 2.0)
        denom = np.maximum(1.0 + k1 * r2, 0.15)
        xu = xd / denom
        yu = yd / denom
    return cx0 + xu * norm, cy0 + yu * norm


def _projected_bbox(
    spec: MarkerPlacement,
    h_p2i: NDArray[np.float64],
    w_img: int,
    h_img: int,
    paint_quiet_disk: bool,
) -> tuple[int, int, int, int]:
    """Compute clipped pixel bounds covering projected corners and edge midpoints."""
    extent = spec.outer_radius * (spec.quiet_factor if paint_quiet_disk else 1.05)
    perimeter_pts = np.array(
        [
            [-extent, -extent, 1.0],
            [0.0, -extent, 1.0],
            [extent, -extent, 1.0],
            [extent, 0.0, 1.0],
            [extent, extent, 1.0],
            [0.0, extent, 1.0],
            [-extent, extent, 1.0],
            [-extent, 0.0, 1.0],
        ],
        dtype=np.float64,
    ).T
    proj = h_p2i @ perimeter_pts
    w_proj = np.maximum(proj[2], 1e-3)
    xs_c = proj[0] / w_proj
    ys_c = proj[1] / w_proj
    if spec.k1_distortion != 0.0:
        dist_pts = [
            _distort_point(float(px), float(py), w_img, h_img, spec.k1_distortion)
            for px, py in zip(xs_c, ys_c)
        ]
        xs_c = np.array([p[0] for p in dist_pts], dtype=np.float64)
        ys_c = np.array([p[1] for p in dist_pts], dtype=np.float64)

    pad = 4
    x0 = max(0, int(math.floor(float(np.min(xs_c)))) - pad)
    x1 = min(w_img, int(math.ceil(float(np.max(xs_c)))) + pad)
    y0 = max(0, int(math.floor(float(np.min(ys_c)))) - pad)
    y1 = min(h_img, int(math.ceil(float(np.max(ys_c)))) + pad)
    return x0, y0, x1, y1


def _paint_marker(
    canvas: NDArray[np.float32],
    spec: MarkerPlacement,
    signature: list[float],
    paint_quiet_disk: bool,
) -> tuple[float, float]:
    """Render one antialiased marker onto `canvas` and return exact GT center."""
    h_img, w_img = canvas.shape
    radii = marker_radii(signature, spec.outer_radius)
    focal_px = spec.perspective_depth * spec.outer_radius
    h_p2i = _build_plane_to_image_homography(
        spec.x,
        spec.y,
        spec.tilt_deg,
        spec.rot_deg,
        focal_px,
    )
    h_i2p = np.linalg.inv(h_p2i)

    x0, y0, x1, y1 = _projected_bbox(spec, h_p2i, w_img, h_img, paint_quiet_disk)
    if x1 <= x0 or y1 <= y0:
        return _distort_point(spec.x, spec.y, w_img, h_img, spec.k1_distortion)

    bw = x1 - x0
    bh = y1 - y0
    ss = 4 if max(bw, bh) > 800 else 8
    offsets = (np.arange(ss, dtype=np.float64) + 0.5) / ss - 0.5
    row_chunk = 64 if ss == 8 else 128

    occ_half = math.radians(spec.occlusion_deg * 0.5)
    occ_center = math.radians(spec.occlusion_angle_deg)
    occ_r_min = 0.35 * spec.outer_radius
    occ_r_max = 1.05 * spec.outer_radius
    quiet_r = spec.outer_radius * spec.quiet_factor
    mid_gray = 0.5 * (spec.low + spec.high)

    for cy0 in range(y0, y1, row_chunk):
        cy1 = min(y1, cy0 + row_chunk)
        ys_sub = (np.arange(cy0, cy1, dtype=np.float64)[:, None] + offsets[None, :]).reshape(-1)
        xs_sub = (np.arange(x0, x1, dtype=np.float64)[:, None] + offsets[None, :]).reshape(-1)
        gx, gy = np.meshgrid(xs_sub, ys_sub)

        if spec.k1_distortion != 0.0:
            gx, gy = _undistort_grid(gx, gy, w_img, h_img, spec.k1_distortion)

        w_plane = h_i2p[2, 0] * gx + h_i2p[2, 1] * gy + h_i2p[2, 2]
        valid = w_plane > 1e-4
        safe_w = np.where(valid, w_plane, 1.0)
        u = (h_i2p[0, 0] * gx + h_i2p[0, 1] * gy + h_i2p[0, 2]) / safe_w
        v = (h_i2p[1, 0] * gx + h_i2p[1, 1] * gy + h_i2p[1, 2]) / safe_w
        dist = np.hypot(u, v)

        color = np.full(dist.shape, spec.high, dtype=np.float32)
        for idx, r in enumerate(radii):
            color[dist <= r] = spec.low if (idx % 2 == 0) else spec.high

        if spec.occlusion_deg > 0.0:
            ang = np.arctan2(v, u)
            diff = (ang - occ_center + math.pi) % (2.0 * math.pi) - math.pi
            occ_mask = (dist >= occ_r_min) & (dist <= occ_r_max) & (np.abs(diff) <= occ_half)
            color[occ_mask] = mid_gray

        sub_h = cy1 - cy0
        if paint_quiet_disk:
            mask = valid & (dist <= quiet_r)
            existing = np.repeat(
                np.repeat(canvas[cy0:cy1, x0:x1][:, None, :, None], ss, axis=1),
                ss,
                axis=3,
            )
            blended = np.where(
                mask.reshape(sub_h, ss, bw, ss), color.reshape(sub_h, ss, bw, ss), existing
            )
            canvas[cy0:cy1, x0:x1] = blended.mean(axis=(1, 3))
        else:
            canvas[cy0:cy1, x0:x1] = color.reshape(sub_h, ss, bw, ss).mean(axis=(1, 3))

    return _distort_point(spec.x, spec.y, w_img, h_img, spec.k1_distortion)


def _gaussian_blur(img: NDArray[np.float32], sigma: float) -> NDArray[np.float32]:
    if sigma <= 0.0:
        return img
    radius = max(1, int(math.ceil(3.0 * sigma)))
    k = np.arange(-radius, radius + 1, dtype=np.float32)
    kernel = np.exp(-(k * k) / (2.0 * sigma * sigma))
    kernel /= float(np.sum(kernel))

    pad_x = np.pad(img, ((0, 0), (radius, radius)), mode="edge")
    out_x = np.zeros_like(img, dtype=np.float32)
    for i, w in enumerate(kernel):
        out_x += float(w) * pad_x[:, i : i + img.shape[1]]

    pad_y = np.pad(out_x, ((radius, radius), (0, 0)), mode="edge")
    out = np.zeros_like(img, dtype=np.float32)
    for i, w in enumerate(kernel):
        out += float(w) * pad_y[i : i + img.shape[0], :]
    return out


def _motion_blur(
    img: NDArray[np.float32],
    length: float,
    angle_deg: float,
) -> NDArray[np.float32]:
    if length <= 1.0:
        return img
    radius = int(math.ceil(length * 0.5)) + 2
    ksize = 2 * radius + 1
    kernel = np.zeros((ksize, ksize), dtype=np.float32)
    rad = math.radians(angle_deg)
    dx, dy = math.cos(rad), math.sin(rad)
    steps = max(int(math.ceil(length * 8.0)), 16)
    for t in np.linspace(-0.5 * length, 0.5 * length, steps):
        px = radius + dx * float(t)
        py = radius + dy * float(t)
        x0, y0 = int(math.floor(px)), int(math.floor(py))
        fx, fy = px - x0, py - y0
        for oy, wy in ((0, 1.0 - fy), (1, fy)):
            for ox, wx in ((0, 1.0 - fx), (1, fx)):
                yy, xx = y0 + oy, x0 + ox
                if 0 <= yy < ksize and 0 <= xx < ksize:
                    kernel[yy, xx] += float(wx * wy)
    kernel /= max(float(np.sum(kernel)), 1e-6)

    h, w = img.shape
    padded = np.pad(img, ((radius, radius), (radius, radius)), mode="edge")
    ph, pw = padded.shape
    fft_h = 1 << (ph + ksize - 2).bit_length()
    fft_w = 1 << (pw + ksize - 2).bit_length()
    k_fft = np.fft.rfft2(kernel, s=(fft_h, fft_w))
    p_fft = np.fft.rfft2(padded, s=(fft_h, fft_w))
    conv = np.fft.irfft2(p_fft * k_fft, s=(fft_h, fft_w))
    return conv[radius * 2 : radius * 2 + h, radius * 2 : radius * 2 + w].astype(np.float32)


def _make_background(
    width: int,
    height: int,
    kind: str,
    base_val: float,
    rng: np.random.Generator,
) -> NDArray[np.float32]:
    if kind == "solid":
        return np.full((height, width), base_val, dtype=np.float32)

    if kind == "texture":
        low_res = rng.uniform(40.0, 215.0, size=(max(8, height // 16), max(8, width // 16))).astype(
            np.float32
        )
        mid_res = rng.uniform(0.0, 1.0, size=(max(16, height // 4), max(16, width // 4))).astype(
            np.float32
        )
        low_img = np.asarray(
            Image.fromarray(low_res, mode="F").resize((width, height), Image.Resampling.BILINEAR),
            dtype=np.float32,
        )
        mid_img = np.asarray(
            Image.fromarray(mid_res, mode="F").resize((width, height), Image.Resampling.BILINEAR),
            dtype=np.float32,
        )
        fine = rng.normal(0.0, 14.0, size=(height, width)).astype(np.float32)
        return np.clip(0.70 * low_img + 55.0 * mid_img + fine, 0.0, 255.0)

    if kind == "checkerboard":
        yy, xx = np.indices((height, width))
        board = (((xx // 24) + (yy // 24)) % 2).astype(np.float32)
        return np.where(board > 0.5, 220.0, 35.0).astype(np.float32)

    if kind == "decoy_rings":
        canvas = np.full((height, width), 255.0, dtype=np.float32)
        centers = [(width * 0.3, height * 0.45), (width * 0.72, height * 0.55)]
        yy_f, xx_f = np.indices((height, width), dtype=np.float32)
        for idx, (cx, cy) in enumerate(centers):
            dist = np.hypot(xx_f - cx, yy_f - cy)
            # Uniform spacing (invalid for CCTag non-uniform codes) + only 4 ring boundaries.
            radii = [80.0, 62.0, 44.0, 26.0] if idx == 0 else [65.0, 50.0, 35.0, 20.0]
            for r_i, r in enumerate(radii):
                canvas[dist <= r] = 0.0 if (r_i % 2 == 0) else 255.0
        return canvas

    raise ValueError(f"unsupported background_kind: {kind}")


def render_image_spec(
    spec: ImageSpec,
    signatures: list[list[float]],
    base_seed: int,
) -> tuple[NDArray[np.uint8] | NDArray[np.uint16], list[dict[str, Any]]]:
    """Render one synthetic `ImageSpec` into an 8-bit/16-bit array plus GT markers."""
    effective_seed = (
        base_seed + spec.seed_offset
        if spec.seed_offset is not None
        else case_seed(spec.case_id, base_seed)
    )
    rng = np.random.default_rng(effective_seed)
    canvas = _make_background(
        spec.width, spec.height, spec.background_kind, spec.background_value, rng
    )
    paint_quiet = spec.background_kind != "solid" or len(spec.markers) > 1

    gt_markers: list[dict[str, Any]] = []
    for m in spec.markers:
        cx_gt, cy_gt = _paint_marker(canvas, m, signatures[m.id], paint_quiet_disk=paint_quiet)
        gt_markers.append(
            {
                "id": m.id,
                "x": cx_gt,
                "y": cy_gt,
                "outer_radius": m.outer_radius,
                "tilt_deg": m.tilt_deg,
                "occlusion_deg": m.occlusion_deg,
            }
        )

    if spec.vignette_strength > 0.0 or spec.gradient_strength > 0.0:
        yy, xx = np.indices((spec.height, spec.width), dtype=np.float32)
        xn = (xx - spec.width * 0.5) / max(spec.width * 0.5, 1.0)
        yn = (yy - spec.height * 0.5) / max(spec.height * 0.5, 1.0)
        r2 = 0.5 * (xn * xn + yn * yn)
        shade = (1.0 - spec.vignette_strength * r2) * (1.0 + spec.gradient_strength * xn)
        canvas = np.clip(canvas * shade, 0.0, 255.0)

    if spec.glare_strength > 0.0 and spec.markers:
        m0 = spec.markers[0]
        yy, xx = np.indices((spec.height, spec.width), dtype=np.float32)
        gx = m0.x + m0.outer_radius * 0.35
        gy = m0.y - m0.outer_radius * 0.30
        sigma_g = max(m0.outer_radius * 0.35, 8.0)
        spot = spec.glare_strength * np.exp(-((xx - gx) ** 2 + (yy - gy) ** 2) / (2.0 * sigma_g**2))
        canvas = np.clip(canvas + spot.astype(np.float32), 0.0, 255.0)

    if spec.sigma_blur > 0.0:
        canvas = _gaussian_blur(canvas, spec.sigma_blur)
    if spec.motion_blur_len > 1.0:
        canvas = _motion_blur(canvas, spec.motion_blur_len, spec.motion_blur_angle_deg)

    if spec.poisson_noise:
        canvas = rng.poisson(np.clip(canvas, 0.0, 255.0)).astype(np.float32)
    if spec.sigma_noise > 0.0:
        canvas = canvas + rng.normal(0.0, spec.sigma_noise, size=canvas.shape).astype(np.float32)

    img_u8 = np.clip(np.rint(canvas), 0.0, 255.0).astype(np.uint8)
    if spec.bit_depth == 16:
        # 12-bit dynamic range inside uint16 (mimics dark industrial/scientific TIFF/PNG captures).
        return ((img_u8.astype(np.uint16) * 4095) // 255).astype(np.uint16), gt_markers
    return img_u8, gt_markers
